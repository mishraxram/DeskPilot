//! The ACTING banner window: always on top, click-through, never takes focus.

#![allow(unsafe_code)]

use std::sync::mpsc;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE,
    DT_VCENTER, DrawTextW, EndPaint, InvalidateRect, PAINTSTRUCT, SetBkMode, SetTextColor,
    TRANSPARENT, UpdateWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW,
    GetSystemMetrics, GetWindowTextW, IsWindowVisible, LWA_ALPHA, MSG, RegisterClassW, SM_CXSCREEN,
    SW_HIDE, SW_SHOWNOACTIVATE, SetLayeredWindowAttributes, SetWindowDisplayAffinity,
    SetWindowTextW, ShowWindow, WDA_EXCLUDEFROMCAPTURE, WM_PAINT, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{HSTRING, w};

const HEIGHT: i32 = 40;
/// Colours are 0x00BBGGRR: a dark red bar with white text.
const BAR: COLORREF = COLORREF(0x0000_00B0);
const TEXT: COLORREF = COLORREF(0x00FF_FFFF);

/// What `acting_banner` hands back: call it with the banner text, and `true` when done.
type Banner = Box<dyn FnMut(&str, bool) -> Result<(), String>>;

/// Builds the ACTING banner and returns the function that shows it (`done` false) and hides it
/// (`done` true). That function returns an error when the window could not be made or does not
/// become visible.
// shortcut: top of the primary monitor only, one unscaled line; use per-monitor windows and a
// DPI-sized font if people miss it.
pub fn acting_banner() -> Banner {
    match start() {
        Ok(window) => Box::new(move |text, done| set(window, text, done)),
        Err(error) => Box::new(move |_, _| Err(error.clone())),
    }
}

/// Starts the thread that owns the window and returns the window handle as a number, because a
/// handle cannot be sent between threads.
fn start() -> Result<isize, String> {
    let (ready, made) = mpsc::channel();
    let run = move || {
        let window = create().map(|window| window.0 as isize);
        let failed = window.is_err();
        if ready.send(window.map_err(|e| e.to_string())).is_err() || failed {
            return;
        }
        let mut message = MSG::default();
        // SAFETY: `message` is a valid place for Windows to write the next message of this
        // thread, and it is handed back unchanged to be dispatched.
        while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
            unsafe { DispatchMessageW(&message) };
        }
    };
    std::thread::Builder::new()
        .name("acting-banner".into())
        .spawn(run)
        .map_err(|e| e.to_string())?;
    made.recv().map_err(|e| e.to_string())?
}

/// Makes the hidden banner window on the calling thread.
fn create() -> windows::core::Result<HWND> {
    let name = w!("DeskPilotActing");
    // SAFETY: the class name is a static string, `paint` has the signature Windows expects, and
    // every other pointer passed here is empty.
    unsafe {
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = WNDCLASSW {
            lpfnWndProc: Some(paint),
            hInstance: instance,
            lpszClassName: name,
            hbrBackground: CreateSolidBrush(BAR),
            ..Default::default()
        };
        // A failed registration makes CreateWindowExW fail below, which reports the error.
        RegisterClassW(&class);
        let window = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            name,
            name,
            WS_POPUP,
            0,
            0,
            GetSystemMetrics(SM_CXSCREEN),
            HEIGHT,
            None,
            None,
            Some(instance),
            None,
        )?;
        // A layered window stays invisible until its opacity is set.
        SetLayeredWindowAttributes(window, COLORREF(0), 230, LWA_ALPHA)?;
        // Keeps the banner out of screenshots. Older Windows cannot, and then we carry on,
        // because a banner in a picture is better than no banner.
        if let Err(e) = SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE) {
            eprintln!("deskpilot: the ACTING banner will show up in screenshots: {e}");
        }
        Ok(window)
    }
}

/// Shows the banner with `text`, or hides it when `done`. It is never activated: taking the
/// foreground would make the driver reject every action.
fn set(window: isize, text: &str, done: bool) -> Result<(), String> {
    let window = HWND(window as *mut core::ffi::c_void);
    // SAFETY: the handle comes from `create`, and its thread lives as long as the process. Windows
    // checks handles itself, so a destroyed window only makes these calls fail.
    unsafe {
        if done {
            let _ = ShowWindow(window, SW_HIDE);
            return Ok(());
        }
        SetWindowTextW(window, &HSTRING::from(text)).map_err(|e| e.to_string())?;
        let _ = InvalidateRect(Some(window), None, true);
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        // Paint now, before the action starts.
        let _ = UpdateWindow(window);
        if !IsWindowVisible(window).as_bool() {
            return Err("the ACTING banner window is not visible".to_owned());
        }
    }
    Ok(())
}

/// The window procedure: draws the window's title as white text over the class background.
unsafe extern "system" fn paint(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: Windows calls this with the handle of our own window. Every pointer passed on points
    // to a local that outlives the call, and the text length is what Windows says it wrote.
    unsafe {
        if message != WM_PAINT {
            return DefWindowProcW(window, message, w, l);
        }
        let mut paint = PAINTSTRUCT::default();
        let context = BeginPaint(window, &mut paint);
        let mut area = RECT::default();
        let _ = GetClientRect(window, &mut area);
        let mut text = [0_u16; 512];
        let length = GetWindowTextW(window, &mut text).max(0) as usize;
        SetBkMode(context, TRANSPARENT);
        SetTextColor(context, TEXT);
        DrawTextW(
            context,
            &mut text[..length],
            &mut area,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        let _ = EndPaint(window, &paint);
    }
    LRESULT(0)
}
