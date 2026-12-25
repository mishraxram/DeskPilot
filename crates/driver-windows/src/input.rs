//! Sends key presses to whatever has the keyboard focus, with `SendInput`.

#![allow(unsafe_code)]

use contract::{Key, Reject};
use policy::DriverError;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEINPUT, SendInput, VIRTUAL_KEY, VkKeyScanW,
};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

use crate::keys;

/// Presses one chord. `check` runs before each key goes down.
pub(crate) fn press(
    key: Key,
    ctrl: bool,
    alt: bool,
    shift: bool,
    check: impl Fn() -> Result<(), Reject>,
) -> Result<(), DriverError> {
    let codes = keys::codes(key, ctrl, alt, shift, scan).ok_or(Reject::Malformed)?;
    keys::chord(&codes, || check().map_err(DriverError::from), send)
}

/// Clicks one screen position and puts the pointer back.
///
/// Used by the pointer fallback when a control has no click pattern. The
/// cursor is restored even when the click fails; a failed restore after a
/// successful click is ignored, the same known limitation as the X11 fallback.
pub(crate) fn click_at(
    x: i32,
    y: i32,
    check: impl Fn() -> Result<(), Reject>,
) -> Result<(), DriverError> {
    check().map_err(DriverError::from)?;
    let mut previous = POINT { x: 0, y: 0 };
    // SAFETY: writes to a caller-owned POINT; no pointers from the UI thread.
    unsafe { GetCursorPos(&mut previous) }
        .map_err(|e| DriverError::Os(format!("GetCursorPos: {e}")))?;

    let click = || -> Result<(), DriverError> {
        check().map_err(DriverError::from)?;
        // SAFETY: two fully set up mouse events, with the size Windows expects.
        let sent = unsafe {
            SendInput(
                &[
                    mouse_input(MOUSEEVENTF_LEFTDOWN),
                    mouse_input(MOUSEEVENTF_LEFTUP),
                ],
                size_of::<INPUT>() as i32,
            )
        };
        if sent == 2 {
            Ok(())
        } else {
            Err(DriverError::Os(
                "Windows did not accept the click".to_owned(),
            ))
        }
    };

    let result = (|| -> Result<(), DriverError> {
        // SAFETY: plain screen coordinates; no window handle is passed.
        unsafe { SetCursorPos(x, y) }.map_err(|e| DriverError::Os(format!("SetCursorPos: {e}")))?;
        click()
    })();

    let _ = unsafe { SetCursorPos(previous.x, previous.y) };
    result
}

fn mouse_input(flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// The key that types `c` on the current layout.
fn scan(c: char) -> Option<(u16, bool)> {
    let unit = u16::try_from(u32::from(c)).ok()?;
    // SAFETY: takes a plain number and only reads the keyboard layout.
    keys::from_scan(unsafe { VkKeyScanW(unit) })
}

/// Puts one key down or up.
fn send(code: u16, down: bool) -> Result<(), DriverError> {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if code == keys::DELETE {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    let event = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(code),
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    // SAFETY: one fully set up keyboard event, with the size Windows expects.
    let sent = unsafe { SendInput(&[event], size_of::<INPUT>() as i32) };
    if sent == 1 {
        Ok(())
    } else {
        // An elevated app in front also ends up here.
        Err(DriverError::Os("Windows did not accept the key".to_owned()))
    }
}
