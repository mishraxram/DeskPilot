//! Pure rules that turn AT-SPI facts into contract elements.

use atspi::{Role as AtRole, State, StateSet};
use contract::{PathStep, Rect, Role};

/// The contract role of a node, or None when the node is not something to show.
pub(crate) fn role(role: AtRole, states: StateSet) -> Option<Role> {
    if !states.contains(State::Showing) {
        return None;
    }
    Some(match role {
        AtRole::Button | AtRole::ToggleButton | AtRole::PushButtonMenu => Role::Button,
        AtRole::Entry | AtRole::PasswordText | AtRole::SpinButton => Role::TextField,
        AtRole::Text if states.contains(State::Editable) => Role::TextField,
        // Everything else that carries words is page text: data to read, never a target.
        AtRole::Text
        | AtRole::Label
        | AtRole::Static
        | AtRole::Paragraph
        | AtRole::Alert
        | AtRole::Heading
        | AtRole::Caption
        | AtRole::Comment
        | AtRole::Notification
        | AtRole::InfoBar => Role::Text,
        AtRole::Link => Role::Link,
        // A menu opens a submenu; menu items perform an action.
        AtRole::Menu => Role::Submenu,
        AtRole::MenuItem | AtRole::CheckMenuItem | AtRole::RadioMenuItem => Role::MenuItem,
        // A tree item that can open holds children; the rest perform an action.
        AtRole::TreeItem if states.contains(State::Expandable) => Role::TreeBranch,
        AtRole::TreeItem => Role::TreeItem,
        AtRole::PageTab => Role::Tab,
        AtRole::CheckBox | AtRole::RadioButton => Role::CheckBox,
        // File and list entries: needed to pick a file, no closer role yet.
        AtRole::ListItem | AtRole::TableCell | AtRole::Icon => Role::Unknown,
        _ => return None,
    })
}

/// False for an entry that has no name to pick it by: an empty cell, menu slot or text run.
pub(crate) fn keep(role: Role, name: &str) -> bool {
    !(name.is_empty()
        && matches!(
            role,
            Role::Unknown | Role::MenuItem | Role::Submenu | Role::Text
        ))
}

/// What may be read under a node: nothing at all when the node is secret.
pub(crate) fn inside<T>(secret: bool, children: Vec<T>) -> Vec<T> {
    match secret {
        true => Vec::new(),
        false => children,
    }
}

/// True when nothing under the node may be read: a password field, or a node named
/// like a secret. A window or top-level page title names no field, so `titled` nodes
/// stay open. Nested documents (iframes) stay strict. `ancestors` excludes this node.
pub(crate) fn hides(role: AtRole, ancestors: &[PathStep], name: &str) -> bool {
    let is_doc = matches!(role, AtRole::DocumentWeb | AtRole::DocumentFrame);
    let in_doc = ancestors
        .iter()
        .any(|s| s.role == AtRole::DocumentWeb.name() || s.role == AtRole::DocumentFrame.name());
    let titled = ancestors.is_empty() || (is_doc && !in_doc);
    role == AtRole::PasswordText || (!titled && is_secret(role, name))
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
    contract::is_secret_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn showing() -> StateSet {
        StateSet::new(State::Showing)
    }

    #[test]
    fn a_secret_group_hides_what_is_inside() {
        let doc = [PathStep {
            role: AtRole::DocumentWeb.name().into(),
            name: String::new(),
            index: 0,
        }];
        assert!(hides(AtRole::Panel, &doc, "Password"));
        assert!(hides(AtRole::DocumentWeb, &doc, "Password"));
        assert!(hides(AtRole::PasswordText, &[], ""));
        assert!(!hides(AtRole::Panel, &doc, "Search"));
        assert!(!hides(AtRole::Frame, &[], "Reset your password"));
        assert!(!hides(AtRole::DocumentWeb, &[], "Reset your password"));
    }

    #[test]
    fn hidden_nodes_are_dropped() {
        assert_eq!(role(AtRole::Button, StateSet::empty()), None);
        assert_eq!(role(AtRole::Button, showing()), Some(Role::Button));
    }

    #[test]
    fn only_editable_text_is_a_field() {
        assert_eq!(role(AtRole::Text, showing()), Some(Role::Text));
        let editable = showing() | StateSet::new(State::Editable);
        assert_eq!(role(AtRole::Text, editable), Some(Role::TextField));
    }

    #[test]
    fn page_text_is_listed_as_text() {
        for kind in [
            AtRole::Label,
            AtRole::Static,
            AtRole::Paragraph,
            AtRole::Alert,
            AtRole::Heading,
            AtRole::Caption,
            AtRole::Comment,
            AtRole::Notification,
            AtRole::InfoBar,
        ] {
            assert_eq!(role(kind, showing()), Some(Role::Text));
        }
        assert!(!keep(Role::Text, ""));
    }

    #[test]
    fn nothing_inside_a_secret_node_is_read() {
        assert!(inside(true, vec!["4821"]).is_empty());
        assert_eq!(inside(false, vec!["Saved"]), ["Saved"]);
    }

    #[test]
    fn layout_nodes_are_dropped() {
        assert_eq!(role(AtRole::Panel, showing()), None);
    }

    #[test]
    fn menu_bar_entries_open_submenus() {
        assert_eq!(role(AtRole::Menu, showing()), Some(Role::Submenu));
        for leaf in [
            AtRole::MenuItem,
            AtRole::CheckMenuItem,
            AtRole::RadioMenuItem,
        ] {
            assert_eq!(role(leaf, showing()), Some(Role::MenuItem));
        }
    }

    #[test]
    fn tree_items_that_can_expand_are_branches() {
        assert_eq!(role(AtRole::TreeItem, showing()), Some(Role::TreeItem));
        let branch = showing() | StateSet::new(State::Expandable);
        assert_eq!(role(AtRole::TreeItem, branch), Some(Role::TreeBranch));
        assert!(!keep(Role::Submenu, ""));
        assert!(keep(Role::Submenu, "Edit"));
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
