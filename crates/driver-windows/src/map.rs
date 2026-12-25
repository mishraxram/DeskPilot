//! Turns UI Automation control types into contract roles. Plain code with no
//! Windows calls, so its tests run on every OS.

use contract::{PathStep, Rect, Role, has_card_number, is_secret_name};

/// Control type ids start here; the names below follow in id order.
const FIRST_ID: i32 = 50000;
const NAMES: [&str; 34] = [
    "Button",
    "Calendar",
    "CheckBox",
    "ComboBox",
    "Edit",
    "Hyperlink",
    "Image",
    "ListItem",
    "List",
    "Menu",
    "MenuBar",
    "MenuItem",
    "ProgressBar",
    "RadioButton",
    "ScrollBar",
    "Slider",
    "Spinner",
    "StatusBar",
    "Tab",
    "TabItem",
    "Text",
    "ToolBar",
    "ToolTip",
    "Tree",
    "TreeItem",
    "Custom",
    "Group",
    "Thumb",
    "DataGrid",
    "DataItem",
    "Document",
    "SplitButton",
    "Window",
    "Pane",
];

/// The UI Automation name of a control type id, used in element paths.
pub(crate) fn type_name(id: i32) -> &'static str {
    id.checked_sub(FIRST_ID)
        .and_then(|i| usize::try_from(i).ok())
        .and_then(|i| NAMES.get(i).copied())
        .unwrap_or("Unknown")
}

/// The contract role of a control, or None when it is not something to show.
/// `editable` is true when the control has a value that can be written.
/// `expandable` is true when a menu entry opens a submenu or a tree item has children.
pub(crate) fn role(id: i32, editable: bool, expandable: bool) -> Option<Role> {
    match type_name(id) {
        "Button" | "SplitButton" => Some(Role::Button),
        "CheckBox" | "RadioButton" => Some(Role::CheckBox),
        "Edit" | "Spinner" => Some(Role::TextField),
        "ComboBox" if editable => Some(Role::TextField),
        // A read-only document is page text, not a control.
        "Document" if editable => Some(Role::TextField),
        "Hyperlink" => Some(Role::Link),
        // A text run is data to read, never a target.
        "Text" => Some(Role::Text),
        // Menu and MenuBar are containers; only MenuItem can be acted on.
        "MenuItem" if expandable => Some(Role::Submenu),
        "MenuItem" => Some(Role::MenuItem),
        "Menu" | "MenuBar" => None,
        "TabItem" => Some(Role::Tab),
        "TreeItem" if expandable => Some(Role::TreeBranch),
        "TreeItem" => Some(Role::TreeItem),
        "ComboBox" | "ListItem" | "DataItem" | "Image" => Some(Role::Unknown),
        _ => None,
    }
}

/// An unnamed image, menu container or text run tells the planner nothing.
pub(crate) fn keep(role: Role, name: &str) -> bool {
    !(name.is_empty()
        && matches!(
            role,
            Role::Unknown | Role::MenuItem | Role::Submenu | Role::Text
        ))
}

/// True when a control, or the words it shows, must never be read.
pub(crate) fn is_secret(is_password: bool, kind: i32, name: &str) -> bool {
    // A card number is only expected in a page's own words, not in a control's label.
    let text_like = matches!(type_name(kind), "Text" | "Document");
    is_password || is_secret_name(name) || (text_like && has_card_number(name))
}

/// True when nothing under the control may be read: a password field, or a node
/// named like a secret. A window or top-level read-only document title names no
/// field, so `titled` nodes stay open. Nested documents (iframes) stay strict.
/// `path` includes the node's own step at the end, when it is not the root.
pub(crate) fn hides(
    is_password: bool,
    kind: i32,
    path: &[PathStep],
    may_edit: bool,
    secret: bool,
) -> bool {
    let in_doc = path
        .split_last()
        .is_some_and(|(_, ancestors)| ancestors.iter().any(|s| s.role == "Document"));
    let top_doc = type_name(kind) == "Document" && !may_edit && !in_doc;
    let titled = path.is_empty() || top_doc;
    is_password || (!titled && secret)
}

/// Screen box of a control; None when it has no area.
pub(crate) fn bounds(x: i32, y: i32, width: i32, height: i32) -> Option<Rect> {
    let (width, height) = (u32::try_from(width).ok()?, u32::try_from(height).ok()?);
    (width > 0 && height > 0).then_some(Rect {
        x,
        y,
        width,
        height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_types_map_to_roles() {
        assert_eq!(role(50000, false, false), Some(Role::Button));
        assert_eq!(role(50004, false, false), Some(Role::TextField));
        assert_eq!(role(50011, false, false), Some(Role::MenuItem));
        assert_eq!(role(50011, false, true), Some(Role::Submenu));
        assert_eq!(role(50009, false, false), None);
        assert_eq!(role(50010, false, false), None);
        assert_eq!(role(50019, false, false), Some(Role::Tab));
        assert_eq!(role(50024, false, false), Some(Role::TreeItem));
        assert_eq!(role(50024, false, true), Some(Role::TreeBranch));
        assert_eq!(role(50030, true, false), Some(Role::TextField));
        assert_eq!(role(50030, false, false), None);
        assert_eq!(role(50020, false, false), Some(Role::Text));
        assert_eq!(role(1, false, false), None);
        assert_eq!(type_name(50033), "Pane");
        assert_eq!(type_name(49999), "Unknown");
    }

    #[test]
    fn empty_boxes_and_nameless_containers_are_dropped() {
        assert_eq!(bounds(1, 2, 0, 5), None);
        assert_eq!(bounds(1, 2, -3, 5), None);
        assert!(bounds(-8, -8, 3, 5).is_some());
        assert!(!keep(Role::MenuItem, ""));
        assert!(!keep(Role::Submenu, ""));
        assert!(keep(Role::Submenu, "Edit"));
        assert!(keep(Role::Button, ""));
        assert!(!keep(Role::Text, ""));
    }

    #[test]
    fn secret_nodes_and_secret_text_are_flagged() {
        assert!(is_secret(true, 50020, ""));
        assert!(is_secret(false, 50026, "Password"));
        assert!(is_secret(false, 50020, "Code sent to 4111 1111 1111 1111"));
        assert!(!is_secret(false, 50020, "Order 1234 saved"));
    }

    #[test]
    fn a_secret_group_hides_what_is_inside_but_a_window_title_does_not() {
        let step = |role: &str| PathStep {
            role: role.into(),
            name: String::new(),
            index: 0,
        };
        let top_doc = [step("Document")];
        let nested_doc = [step("Document"), step("Document")];
        let group_in_doc = [step("Document"), step("Group")];
        let pane_in_win = [step("Pane")];
        assert!(hides(false, 50026, &group_in_doc, false, true));
        assert!(hides(false, 50033, &pane_in_win, false, true));
        assert!(hides(true, 50032, &[], false, true));
        assert!(hides(false, 50030, &top_doc, true, true));
        // A nested Document (iframe) named like a secret stays hidden.
        assert!(hides(false, 50030, &nested_doc, false, true));
        assert!(!hides(false, 50026, &group_in_doc, false, false));
        assert!(!hides(false, 50032, &[], false, true));
        assert!(!hides(false, 50030, &top_doc, false, true));
    }
}
