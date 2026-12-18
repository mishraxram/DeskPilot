//! Turns UI Automation control types into contract roles. Plain code with no
//! Windows calls, so its tests run on every OS.

use contract::{Rect, Role};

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
pub(crate) fn role(id: i32, editable: bool) -> Option<Role> {
    match type_name(id) {
        "Button" | "SplitButton" => Some(Role::Button),
        "CheckBox" | "RadioButton" => Some(Role::CheckBox),
        "Edit" | "Spinner" => Some(Role::TextField),
        "ComboBox" if editable => Some(Role::TextField),
        // A read-only document is page text, not a control.
        "Document" if editable => Some(Role::TextField),
        "Hyperlink" => Some(Role::Link),
        "Menu" | "MenuBar" | "MenuItem" => Some(Role::MenuItem),
        "TabItem" => Some(Role::Tab),
        "TreeItem" => Some(Role::TreeItem),
        "ComboBox" | "ListItem" | "DataItem" | "Image" => Some(Role::Unknown),
        _ => None,
    }
}

/// An unnamed image or menu container tells the planner nothing.
pub(crate) fn keep(role: Role, name: &str) -> bool {
    !(name.is_empty() && matches!(role, Role::Unknown | Role::MenuItem))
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
        assert_eq!(role(50000, false), Some(Role::Button));
        assert_eq!(role(50004, false), Some(Role::TextField));
        assert_eq!(role(50011, false), Some(Role::MenuItem));
        assert_eq!(role(50019, false), Some(Role::Tab));
        assert_eq!(role(50030, true), Some(Role::TextField));
        assert_eq!(role(50030, false), None);
        assert_eq!(role(50020, false), None);
        assert_eq!(role(1, false), None);
        assert_eq!(type_name(50033), "Pane");
        assert_eq!(type_name(49999), "Unknown");
    }

    #[test]
    fn empty_boxes_and_nameless_containers_are_dropped() {
        assert_eq!(bounds(1, 2, 0, 5), None);
        assert_eq!(bounds(1, 2, -3, 5), None);
        assert!(bounds(-8, -8, 3, 5).is_some());
        assert!(!keep(Role::MenuItem, ""));
        assert!(keep(Role::Button, ""));
    }
}
