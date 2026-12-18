//! Which Windows key codes a key press means, and pressing them as one chord.

use contract::Key;

const TAB: u16 = 0x09;
const RETURN: u16 = 0x0D;
const SHIFT: u16 = 0x10;
const CONTROL: u16 = 0x11;
const MENU: u16 = 0x12;
const ESCAPE: u16 = 0x1B;
/// The only key here that Windows needs marked as "extended".
pub(crate) const DELETE: u16 = 0x2E;

/// Reads a `VkKeyScanW` answer: the key and whether it needs Shift. None if the
/// layout has no such character, or needs Ctrl, Alt or another state for it.
pub(crate) fn from_scan(answer: i16) -> Option<(u16, bool)> {
    let [key, state] = (answer as u16).to_le_bytes();
    (answer != -1 && state <= 1).then_some((u16::from(key), state == 1))
}

/// The codes to hold down, in order. None for a key with more than one meaning.
pub(crate) fn codes(
    key: Key,
    ctrl: bool,
    alt: bool,
    shift: bool,
    scan: impl Fn(char) -> Option<(u16, bool)>,
) -> Option<Vec<u16>> {
    let (main, needs_shift) = match key {
        Key::Tab => (TAB, false),
        Key::Enter => (RETURN, false),
        Key::Escape => (ESCAPE, false),
        Key::Delete => (DELETE, false),
        Key::Char(c) => scan(c)?,
        // Which arrow is not said.
        Key::Arrow => return None,
    };
    let held = [(ctrl, CONTROL), (alt, MENU), (shift || needs_shift, SHIFT)];
    let mut codes: Vec<u16> = held.iter().filter(|h| h.0).map(|h| h.1).collect();
    codes.push(main);
    Some(codes)
}

/// Presses `codes` in order and releases them in reverse. `check` runs before
/// each press; whatever was pressed is released even after a failure.
pub(crate) fn chord<E>(
    codes: &[u16],
    mut check: impl FnMut() -> Result<(), E>,
    mut send: impl FnMut(u16, bool) -> Result<(), E>,
) -> Result<(), E> {
    let mut pressed = Vec::new();
    let mut result = Ok(());
    for &code in codes {
        result = check().and_then(|()| {
            // Recorded first: a failed press may still have gone through.
            pressed.push(code);
            send(code, true)
        });
        if result.is_err() {
            break;
        }
    }
    for &code in pressed.iter().rev() {
        result = result.and(send(code, false));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_keys_with_one_meaning_have_codes() {
        let none = |_| None;
        assert_eq!(codes(Key::Arrow, false, false, false, none), None);
        assert_eq!(codes(Key::Char('é'), false, false, false, none), None);
        assert_eq!(
            codes(Key::Tab, true, false, false, none),
            Some(vec![CONTROL, TAB])
        );
    }

    #[test]
    fn a_shifted_symbol_asks_for_shift() {
        assert_eq!(from_scan(0x0131), Some((0x31, true)));
        assert_eq!(from_scan(0x0631), None);
        assert_eq!(from_scan(-1), None);
        let scan = |_| from_scan(0x0131);
        assert_eq!(
            codes(Key::Char('!'), false, false, false, scan),
            Some(vec![SHIFT, 0x31])
        );
    }

    #[test]
    fn a_stop_in_the_middle_of_a_chord_releases_what_was_pressed() {
        let mut checks = 0;
        let mut sent = Vec::new();
        let result = chord(
            &[CONTROL, SHIFT, TAB],
            || {
                checks += 1;
                if checks > 2 { Err("stopped") } else { Ok(()) }
            },
            |code, down| {
                sent.push((code, down));
                Ok(())
            },
        );
        assert_eq!(result, Err("stopped"));
        assert_eq!(
            sent,
            [
                (CONTROL, true),
                (SHIFT, true),
                (SHIFT, false),
                (CONTROL, false)
            ]
        );
    }
}
