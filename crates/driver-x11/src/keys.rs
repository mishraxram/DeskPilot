//! Key presses over XTest. They go to whatever has the keyboard focus.

use contract::Key;
use policy::DriverError;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt, KEY_PRESS_EVENT, KEY_RELEASE_EVENT};
use x11rb::protocol::xtest::ConnectionExt as _;

use crate::os;
use crate::window::X11;

const SHIFT: u32 = 0xffe1;
const CONTROL: u32 = 0xffe3;
const ALT: u32 = 0xffe9;

/// The X symbol for a key; none for keys that cannot be pressed as asked.
fn keysym(key: Key) -> Option<u32> {
    match key {
        Key::Tab => Some(0xff09),
        Key::Enter => Some(0xff0d),
        Key::Escape => Some(0xff1b),
        Key::Delete => Some(0xffff),
        // The contract does not say which arrow.
        Key::Arrow => None,
        // Latin-1 symbols are their own code points.
        Key::Char(c) => Some(u32::from(c)).filter(|c| matches!(c, 0x20..=0x7e | 0xa0..=0xff)),
    }
}

/// Where `symbol` sits on the keyboard: its key code, and whether Shift is needed.
pub(crate) fn find(symbol: u32, symbols: &[u32], per_key: usize, first: u8) -> Option<(u8, bool)> {
    [false, true].into_iter().find_map(|shifted| {
        let column = usize::from(shifted);
        let row = symbols
            .chunks(per_key)
            .position(|row| row.get(column) == Some(&symbol))?;
        Some((first.checked_add(u8::try_from(row).ok()?)?, shifted))
    })
}

impl X11 {
    /// Presses one key with its modifiers, then releases everything it pressed.
    pub(crate) fn press(
        &self,
        key: Key,
        ctrl: bool,
        alt: bool,
        shift: bool,
        check: impl Fn() -> Result<(), contract::Reject>,
    ) -> Result<(), DriverError> {
        let setup = self.connection.setup();
        let count = setup.max_keycode - setup.min_keycode + 1;
        let cookie = self
            .connection
            .get_keyboard_mapping(setup.min_keycode, count);
        let map = cookie.map_err(os)?.reply().map_err(os)?;
        let code = |symbol| {
            let per_key = usize::from(map.keysyms_per_keycode);
            find(symbol, &map.keysyms, per_key, setup.min_keycode)
                .ok_or_else(|| DriverError::Os("the keyboard has no such key".into()))
        };
        let (main, needs_shift) = code(keysym(key).ok_or(contract::Reject::Malformed)?)?;
        let mut codes = Vec::new();
        for (wanted, symbol) in [(ctrl, CONTROL), (alt, ALT), (shift || needs_shift, SHIFT)] {
            if wanted {
                codes.push(code(symbol)?.0);
            }
        }
        codes.push(main);
        let send = |kind, detail| {
            let cookie = self
                .connection
                .xtest_fake_input(kind, detail, 0, self.root, 0, 0, 0);
            cookie.map_err(os)?.check().map_err(os)
        };
        chord(&codes, check, send)
    }
}

/// Presses `codes` in order, then releases every key it pressed, last first.
fn chord(
    codes: &[u8],
    check: impl Fn() -> Result<(), contract::Reject>,
    send: impl Fn(u8, u8) -> Result<(), DriverError>,
) -> Result<(), DriverError> {
    let mut pressed = Vec::new();
    let result = codes.iter().try_for_each(|&detail| {
        // A stop between two keys sends no further key.
        check()?;
        pressed.push(detail);
        send(KEY_PRESS_EVENT, detail)
    });
    // Every release is tried, so no key stays held after a failure.
    let mut released = Ok(());
    for detail in pressed.into_iter().rev() {
        released = released.and(send(KEY_RELEASE_EVENT, detail));
    }
    result.and(released)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_keys_with_one_meaning_have_a_symbol() {
        assert_eq!(keysym(Key::Enter), Some(0xff0d));
        assert_eq!(keysym(Key::Char('a')), Some(0x61));
        assert_eq!(keysym(Key::Arrow), None);
        assert_eq!(keysym(Key::Char('भ')), None);
    }

    #[test]
    fn a_stop_in_the_middle_of_a_chord_releases_what_was_pressed() {
        let checks = std::cell::Cell::new(0);
        let sent = std::cell::RefCell::new(Vec::new());
        let result = chord(
            &[37, 38],
            || {
                checks.set(checks.get() + 1);
                match checks.get() {
                    1 => Ok(()),
                    _ => Err(contract::Reject::Stopped),
                }
            },
            |kind, code| {
                sent.borrow_mut().push((kind, code));
                Ok(())
            },
        );
        assert!(result.is_err());
        assert_eq!(
            *sent.borrow(),
            [(KEY_PRESS_EVENT, 37), (KEY_RELEASE_EVENT, 37)]
        );
    }

    #[test]
    fn a_shifted_symbol_asks_for_shift() {
        // Two keys, two columns each: a/A and 1/!.
        let symbols = [0x61, 0x41, 0x31, 0x21];
        assert_eq!(find(0x61, &symbols, 2, 8), Some((8, false)));
        assert_eq!(find(0x21, &symbols, 2, 8), Some((9, true)));
        assert_eq!(find(0x62, &symbols, 2, 8), None);
    }
}
