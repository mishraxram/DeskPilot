//! Sends key presses to whatever has the keyboard focus, with `SendInput`.

#![allow(unsafe_code)]

use contract::{Key, Reject};
use policy::DriverError;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VkKeyScanW,
};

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
