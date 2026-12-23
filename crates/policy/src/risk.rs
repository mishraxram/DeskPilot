//! Base risk from action kind and element role. Element names are never trusted here.

use contract::{ActionKind, Key, RiskClass, Role};

/// Risk class of doing `kind` to an element with `role`. Anything not listed asks.
pub fn classify(kind: &ActionKind, role: Role) -> RiskClass {
    if matches!(role, Role::Unknown | Role::Text) {
        return RiskClass::External;
    }
    match kind {
        // Opening a tab, submenu or tree branch only moves through the app; everything else acts.
        ActionKind::Click => match role {
            Role::Tab | Role::Submenu | Role::TreeBranch => RiskClass::Navigation,
            Role::CheckBox => RiskClass::ReversibleEdit,
            _ => RiskClass::External,
        },
        // A newline or other control character can submit a form.
        ActionKind::TypeText(text) => {
            let line_break = |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
            if role == Role::TextField && !text.chars().any(line_break) {
                RiskClass::ReversibleEdit
            } else {
                RiskClass::External
            }
        }
        ActionKind::PressKey {
            key,
            ctrl,
            alt,
            shift,
        } => {
            let safe = match key {
                Key::Tab => true,
                Key::Escape | Key::Arrow => !shift,
                Key::Enter | Key::Delete | Key::Char(_) => false,
            };
            if safe && !ctrl && !alt {
                RiskClass::Navigation
            } else {
                RiskClass::External
            }
        }
    }
}
