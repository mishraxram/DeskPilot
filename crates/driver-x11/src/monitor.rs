//! Watches the real keyboard and mouse: Esc twice stops, any other input pauses.
//!
//! It reads XInput2 raw events on its own connection, so it also sees input while a
//! menu holds a grab. A key code is compared with Esc and dropped, never stored.

use std::collections::HashSet;

use policy::{DriverError, Safety};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{ConnectionExt as _, EventMask, XIEventMask};
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

use crate::{keys, os};

/// The longest gap between the two Esc presses, in X server milliseconds.
const DOUBLE_ESC_MS: u32 = 1000;
/// XInput's id for "every master device".
const ALL_MASTERS: u16 = 1;
const ESCAPE: u32 = 0xff1b;

/// Tells when Esc was pressed twice with no other key between.
#[derive(Default)]
struct DoubleEsc {
    first: Option<u32>,
}

impl DoubleEsc {
    fn key(&mut self, escape: bool, time: u32) -> bool {
        if !escape {
            self.first = None;
            return false;
        }
        let twice = self
            .first
            .is_some_and(|first| time.wrapping_sub(first) <= DOUBLE_ESC_MS);
        self.first = (!twice).then_some(time);
        twice
    }
}

/// XTEST devices carry injected input: our own, and other automation tools'.
fn is_injected(name: &[u8]) -> bool {
    name.ends_with(b"XTEST keyboard") || name.ends_with(b"XTEST pointer")
}

/// Stops everything if the monitor thread ends for any reason.
struct StopOnExit(Safety);

impl Drop for StopOnExit {
    fn drop(&mut self) {
        self.0.stop();
    }
}

/// Starts watching. Fails if input cannot be watched: no monitor, no driver.
pub(crate) fn start(
    safety: Safety,
    on_stop: impl Fn() + Send + 'static,
) -> Result<(), DriverError> {
    let (connection, screen) = x11rb::connect(None).map_err(os)?;
    let version = connection.xinput_xi_query_version(2, 2).map_err(os)?;
    let version = version.reply().map_err(os)?;
    // Before 2.1, raw events stop arriving while another client holds a grab.
    if (version.major_version, version.minor_version) < (2, 1) {
        return Err(DriverError::Os("XInput 2.1 or newer is needed".into()));
    }
    let devices = connection.xinput_xi_query_device(0u16).map_err(os)?;
    let injected: HashSet<u16> = devices
        .reply()
        .map_err(os)?
        .infos
        .iter()
        .filter(|info| is_injected(&info.name))
        .map(|info| info.deviceid)
        .collect();
    let escape = escape_code(&connection)?;
    let mask = XIEventMask::RAW_KEY_PRESS | XIEventMask::RAW_BUTTON_PRESS | XIEventMask::RAW_MOTION;
    let masks = [EventMask {
        deviceid: ALL_MASTERS,
        mask: vec![mask],
    }];
    let root = connection.setup().roots[screen].root;
    let cookie = connection.xinput_xi_select_events(root, &masks);
    cookie.map_err(os)?.check().map_err(os)?;

    let guard = StopOnExit(safety.clone());
    let watch = move || {
        let _guard = guard;
        let mut esc = DoubleEsc::default();
        while let Ok(event) = connection.wait_for_event() {
            let (source, key) = match event {
                Event::XinputRawKeyPress(e) => (e.sourceid, Some((e.detail, e.time))),
                Event::XinputRawButtonPress(e) => (e.sourceid, None),
                Event::XinputRawMotion(e) => (e.sourceid, None),
                _ => continue,
            };
            if injected.contains(&source) {
                continue;
            }
            safety.user_input();
            if let Some((code, time)) = key
                && esc.key(code == u32::from(escape), time)
            {
                safety.stop();
                on_stop();
            }
        }
    };
    std::thread::Builder::new()
        .name("input-monitor".into())
        .spawn(watch)
        .map_err(os)?;
    Ok(())
}

/// The key code that types Esc on this keyboard.
// shortcut: read once at start; a keyboard remapped while running needs a restart.
fn escape_code(connection: &RustConnection) -> Result<u8, DriverError> {
    let setup = connection.setup();
    let count = setup.max_keycode - setup.min_keycode + 1;
    let cookie = connection.get_keyboard_mapping(setup.min_keycode, count);
    let map = cookie.map_err(os)?.reply().map_err(os)?;
    let per_key = usize::from(map.keysyms_per_keycode);
    keys::find(ESCAPE, &map.keysyms, per_key, setup.min_keycode)
        .map(|(code, _)| code)
        .ok_or_else(|| DriverError::Os("the keyboard has no Esc key".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_quick_escapes_stop() {
        let mut esc = DoubleEsc::default();
        assert!(!esc.key(true, 100));
        assert!(esc.key(true, 100 + DOUBLE_ESC_MS));
        // The pair is used up.
        assert!(!esc.key(true, 1200));
    }

    #[test]
    fn slow_or_interrupted_escapes_do_not() {
        let mut esc = DoubleEsc::default();
        assert!(!esc.key(true, 100));
        assert!(!esc.key(true, 101 + DOUBLE_ESC_MS));
        assert!(!esc.key(false, 1200));
        assert!(!esc.key(true, 1300));
    }

    #[test]
    fn the_server_clock_may_wrap() {
        let mut esc = DoubleEsc::default();
        assert!(!esc.key(true, u32::MAX - 10));
        assert!(esc.key(true, 20));
    }

    #[test]
    fn only_xtest_devices_count_as_injected() {
        assert!(is_injected(b"Virtual core XTEST keyboard"));
        assert!(is_injected(b"Virtual core XTEST pointer"));
        assert!(!is_injected(b"AT Translated Set 2 keyboard"));
        assert!(!is_injected(b"QEMU USB Tablet"));
    }
}
