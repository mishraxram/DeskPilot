//! Watches the real keyboard and mouse: Esc twice stops, any other input pauses.
//!
//! Low-level hooks on their own thread. Injected events (ours and other tools')
//! are skipped. A key code is compared with Esc and dropped, never stored.

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::sync::mpsc;

use policy::{DoubleEsc, DriverError, Safety};
use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, KBDLLHOOKSTRUCT, LLKHF_INJECTED, LLMHF_INJECTED, MSG,
    MSLLHOOKSTRUCT, SetWindowsHookExW, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_SYSKEYDOWN,
};

use crate::os;

/// What the hook callbacks need. They run on the monitor thread only.
struct State {
    safety: Safety,
    on_stop: Box<dyn Fn()>,
    esc: DoubleEsc,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Stops everything if the monitor thread ends for any reason.
struct StopOnExit(Safety);

impl Drop for StopOnExit {
    fn drop(&mut self) {
        self.0.stop();
    }
}

/// Starts watching. Fails if input cannot be watched: no monitor, no driver.
// shortcut: Windows silently removes a hook that answers too slowly and gives no
// way to ask; re-check the hooks here if on_stop ever does slow work.
pub(crate) fn start(
    safety: Safety,
    on_stop: impl Fn() + Send + 'static,
) -> Result<(), DriverError> {
    let (ready, installed) = mpsc::channel();
    let watch = move || {
        let _stop = StopOnExit(safety.clone());
        STATE.set(Some(State {
            safety,
            on_stop: Box::new(on_stop),
            esc: DoubleEsc::default(),
        }));
        let hooked = install();
        let failed = hooked.is_err();
        if ready.send(hooked).is_err() || failed {
            return;
        }
        let mut message = MSG::default();
        // Hook callbacks run inside GetMessageW; no message is ever posted here.
        // SAFETY: `message` is a valid place for Windows to write one message.
        while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {}
    };
    std::thread::Builder::new()
        .name("input-monitor".into())
        .spawn(watch)
        .map_err(os)?;
    installed.recv().map_err(os)?.map_err(os)
}

/// Installs both hooks on this thread. They go away when the thread ends.
fn install() -> windows::core::Result<()> {
    // SAFETY: the callbacks have the signature Windows expects and live as long
    // as the program; the module handle is this program's own.
    unsafe {
        let module = Some(HINSTANCE(GetModuleHandleW(None)?.0));
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), module, 0)?;
        SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module, 0)?;
    }
    Ok(())
}

/// One real input event: pause, and stop if it completes Esc Esc.
fn real_input(key: Option<(bool, u32)>) {
    STATE.with_borrow_mut(|state| {
        let Some(state) = state else { return };
        state.safety.user_input();
        if let Some((escape, time)) = key
            && state.esc.key(escape, time)
        {
            state.safety.stop();
            (state.on_stop)();
        }
    });
}

unsafe extern "system" fn keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let down = wparam.0 == WM_KEYDOWN as usize || wparam.0 == WM_SYSKEYDOWN as usize;
    if code >= 0 && down {
        // SAFETY: for a keyboard hook with code >= 0, Windows passes a pointer
        // to a KBDLLHOOKSTRUCT that is valid during this call.
        let event = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if event.flags.0 & LLKHF_INJECTED.0 == 0 {
            real_input(Some((event.vkCode == u32::from(VK_ESCAPE.0), event.time)));
        }
    }
    // SAFETY: passes the event on unchanged; input is never swallowed.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        // SAFETY: for a mouse hook with code >= 0, Windows passes a pointer to
        // an MSLLHOOKSTRUCT that is valid during this call.
        let event = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        if event.flags & LLMHF_INJECTED == 0 {
            real_input(None);
        }
    }
    // SAFETY: passes the event on unchanged; input is never swallowed.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}
