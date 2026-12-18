//! Pure rules that turn AT-SPI facts into contract elements.

use atspi::{Role as AtRole, State, StateSet};
use contract::{Rect, Role};

/// Words in a field name that mean its text must never be read.
const SECRET_WORDS: [&str; 8] = [
    "password",
    "passcode",
    "passphrase",
    "otp",
    "pin",
    "cvv",
    "cvc",
    "card number",
];

/// The contract role of a node, or None when the node is not something to show.
pub(crate) fn role(role: AtRole, states: StateSet) -> Option<Role> {
    if !states.contains(State::Showing) {
        return None;
    }
    Some(match role {
        AtRole::Button | AtRole::ToggleButton | AtRole::PushButtonMenu => Role::Button,
        AtRole::Entry | AtRole::PasswordText | AtRole::SpinButton => Role::TextField,
        AtRole::Text if states.contains(State::Editable) => Role::TextField,
        AtRole::Link => Role::Link,
        AtRole::Menu | AtRole::MenuItem | AtRole::CheckMenuItem | AtRole::RadioMenuItem => {
            Role::MenuItem
        }
        AtRole::TreeItem => Role::TreeItem,
        AtRole::PageTab => Role::Tab,
        AtRole::CheckBox | AtRole::RadioButton => Role::CheckBox,
        // File and list entries: needed to pick a file, no closer role yet.
        AtRole::ListItem | AtRole::TableCell | AtRole::Icon => Role::Unknown,
        _ => return None,
    })
}

/// False for an entry that has no name to pick it by: an empty cell or menu slot.
pub(crate) fn keep(role: Role, name: &str) -> bool {
    !(name.is_empty() && matches!(role, Role::Unknown | Role::MenuItem))
}

/// The screen box, or None when AT-SPI reports no real size or place.
pub(crate) fn bounds((x, y, width, height): (i32, i32, i32, i32)) -> Option<Rect> {
    if width <= 0 || height <= 0 || x == i32::MIN || y == i32::MIN {
        return None;
    }
    Some(Rect {
        x,
        y,
        width: width.unsigned_abs(),
        height: height.unsigned_abs(),
    })
}

/// True for password, OTP, PIN and card fields.
pub(crate) fn is_secret(role: AtRole, name: &str) -> bool {
    if role == AtRole::PasswordText {
        return true;
    }
    let name = name.to_lowercase();
    // Whole words only, so "pin" does not match "Spinner".
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).collect();
    let spaced = format!(" {} ", words.join(" "));
    SECRET_WORDS
        .iter()
        .any(|word| spaced.contains(&format!(" {word} ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn showing() -> StateSet {
        StateSet::new(State::Showing)
    }

    #[test]
    fn hidden_nodes_are_dropped() {
        assert_eq!(role(AtRole::Button, StateSet::empty()), None);
        assert_eq!(role(AtRole::Button, showing()), Some(Role::Button));
    }

    #[test]
    fn only_editable_text_is_a_field() {
        assert_eq!(role(AtRole::Text, showing()), None);
        let editable = showing() | StateSet::new(State::Editable);
        assert_eq!(role(AtRole::Text, editable), Some(Role::TextField));
    }

    #[test]
    fn layout_nodes_are_dropped() {
        assert_eq!(role(AtRole::Panel, showing()), None);
    }

    #[test]
    fn menu_bar_entries_are_menu_items() {
        assert_eq!(role(AtRole::Menu, showing()), Some(Role::MenuItem));
    }

    #[test]
    fn unnamed_rows_and_menu_items_are_noise() {
        assert!(!keep(Role::Unknown, ""));
        assert!(!keep(Role::MenuItem, ""));
        assert!(keep(Role::Unknown, "Desktop"));
        assert!(keep(Role::TextField, ""));
        assert!(keep(Role::Button, ""));
    }

    #[test]
    fn a_box_without_size_is_no_box() {
        assert_eq!(bounds((-1, -1, -1, -1)), None);
        assert_eq!(bounds((0, 0, 0, 0)), None);
        assert_eq!(bounds((5, 5, 10, 0)), None);
        // GTK reports this position for rows scrolled out of view.
        assert_eq!(bounds((i32::MIN, i32::MIN, 10, 2)), None);
        let real = Rect {
            x: -4,
            y: 7,
            width: 10,
            height: 2,
        };
        assert_eq!(bounds((-4, 7, 10, 2)), Some(real));
    }

    #[test]
    fn password_role_is_secret_without_a_name() {
        assert!(is_secret(AtRole::PasswordText, ""));
    }

    #[test]
    fn secret_names_match_whole_words() {
        for name in ["Password:", "Enter OTP", "Card number", "CVV", "UPI PIN"] {
            assert!(is_secret(AtRole::Entry, name), "{name}");
        }
        for name in ["Spinner", "Search", "Pinned tabs", "File name"] {
            assert!(!is_secret(AtRole::Entry, name), "{name}");
        }
    }
}
