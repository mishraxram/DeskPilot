//! What `deskpilot doctor` looks at on Windows. Read only: no input is sent,
//! nothing is watched and nothing is shown.

#![allow(unsafe_code)]

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Whether UI Automation can reach the desktop, or why not.
pub fn probe_uia() -> Result<(), String> {
    let automation = uiautomation::UIAutomation::new().map_err(|e| e.to_string())?;
    automation.get_root_element().map_err(|e| e.to_string())?;
    Ok(())
}

/// Whether this process runs as administrator.
pub fn probe_elevated() -> Result<bool, String> {
    let mut token = HANDLE::default();
    // SAFETY: GetCurrentProcess gives a pseudo handle that needs no closing, and
    // `token` is a valid place to write.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }
        .map_err(|e| e.to_string())?;
    // SAFETY: the token is new and valid, and this is its only owner.
    let token = unsafe { OwnedHandle::from_raw_handle(token.0) };
    let mut elevation = TOKEN_ELEVATION::default();
    let size = size_of::<TOKEN_ELEVATION>() as u32;
    let mut len = 0;
    // SAFETY: `elevation` has room for the `size` bytes Windows is told about.
    unsafe {
        GetTokenInformation(
            HANDLE(token.as_raw_handle()),
            TokenElevation,
            Some((&raw mut elevation).cast()),
            size,
            &mut len,
        )
    }
    .map_err(|e| e.to_string())?;
    Ok(elevation.TokenIsElevated != 0)
}
