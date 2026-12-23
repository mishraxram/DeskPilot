//! The foreground window and the program that owns it.
#![allow(unsafe_code)]

use contract::{Reject, WindowId};
use policy::DriverError;
use uiautomation::types::Handle;
use uiautomation::{UIAutomation, UIElement};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible,
    SetForegroundWindow,
};
use windows::core::{BOOL, PWSTR};

use crate::os;

/// Makes Windows report element boxes in real screen pixels.
pub(crate) fn use_real_pixels() {
    // SAFETY: takes a constant and changes only how this process sees coordinates.
    let set = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    // It fails only when the awareness was already chosen, which is fine.
    drop(set);
}

fn foreground() -> Result<HWND, DriverError> {
    // SAFETY: no arguments; returns a window handle or null.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return Err(DriverError::Os("no window is active".to_owned()));
    }
    Ok(hwnd)
}

/// Brings the window to the front; refuses if Windows will not.
pub(crate) fn activate(handle: u64) -> Result<(), DriverError> {
    let target = HWND(handle as usize as *mut core::ffi::c_void);
    for _ in 0..50 {
        if foreground_handle().is_ok_and(|now| now == handle) {
            return Ok(());
        }
        // shortcut: Windows may refuse this when another program is in front;
        // no thread-attach or fake Alt tricks, the action is refused instead.
        // SAFETY: an HWND that no longer names a window only makes this fail.
        let _ = unsafe { SetForegroundWindow(target) };
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    Err(Reject::WindowChanged.into())
}

/// Handle of the foreground window, as stored in `WindowId`.
pub(crate) fn foreground_handle() -> Result<u64, DriverError> {
    Ok(foreground()?.0 as usize as u64)
}

/// The foreground window and its UI Automation element.
pub(crate) fn active(ui: &UIAutomation) -> Result<(WindowId, UIElement), DriverError> {
    let hwnd = foreground()?;
    let element = ui.element_from_handle(Handle::from(hwnd)).map_err(os)?;
    let pid = element.get_process_id().map_err(os)?;
    let window = WindowId {
        app: exe_name(pid)?,
        pid,
        handle: hwnd.0 as usize as u64,
        title: element.get_name().map_err(os)?,
    };
    Ok((window, element))
}

/// A visible top-level window belonging to `app` and not to this process.
pub(crate) fn window_for_app(app: &str) -> Result<u64, DriverError> {
    let mut handles: Vec<HWND> = Vec::new();
    // SAFETY: Windows calls the callback synchronously; `handles` outlives the call.
    unsafe { EnumWindows(Some(collect_visible), LPARAM((&raw mut handles) as isize)) }
        .map_err(os)?;
    let own = std::process::id();
    let mut own_match = false;
    let mut found = None;
    for hwnd in handles {
        let mut pid = 0_u32;
        // SAFETY: `hwnd` came from EnumWindows and `pid` is a valid out pointer.
        let thread = unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
        if thread == 0 || pid == 0 {
            continue;
        }
        let Ok(name) = exe_name(pid) else {
            continue;
        };
        if name != app {
            continue;
        }
        if pid == own {
            own_match = true;
            continue;
        }
        if found.is_none() {
            found = Some(hwnd.0 as usize as u64);
        }
    }
    if own_match {
        return Err(Reject::OutOfScope.into());
    }
    found.ok_or_else(|| DriverError::Os(format!("no window found for app {app:?}")))
}

/// Collects visible top-level windows for `EnumWindows`.
unsafe extern "system" fn collect_visible(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` is the pointer passed by `window_for_app` for this whole call.
    let handles = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
    // SAFETY: `hwnd` came from EnumWindows; no pointer arguments are passed.
    if unsafe { IsWindowVisible(hwnd) }.as_bool() {
        handles.push(hwnd);
    }
    BOOL(1)
}

/// Lower-case file name of the program a process runs, such as `notepad.exe`.
fn exe_name(pid: u32) -> Result<String, DriverError> {
    // SAFETY: asks only for the right to query; the handle is closed below.
    let process: HANDLE =
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.map_err(os)?;
    let mut buffer = [0_u16; 1024];
    let mut len = 1024_u32;
    // SAFETY: `len` is the size of `buffer`, so Windows cannot write past it.
    let asked = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        )
    };
    // SAFETY: `process` was opened above and is not used again.
    let closed = unsafe { CloseHandle(process) };
    asked.map_err(os)?;
    closed.map_err(os)?;
    let path = String::from_utf16_lossy(buffer.get(..len as usize).unwrap_or_default());
    let name = path.rsplit('\\').next().unwrap_or_default();
    Ok(name.to_lowercase())
}
