//! Checks shared by the policy and every driver.

use thiserror::Error;

use crate::action::{Action, ActionKind};
use crate::screen::{Element, Observation, Role};

/// Why an action was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Reject {
    /// Planned from an old observation.
    #[error("stale observation")]
    Stale,
    /// The active window is not the one the action was planned for.
    #[error("active window changed")]
    WindowChanged,
    /// The element id is not in the observation.
    #[error("element id expired")]
    UnknownElement,
    /// The element's role or name changed.
    #[error("target no longer matches")]
    TargetMismatch,
    /// A key press aimed at an element that does not have keyboard focus.
    #[error("target does not have keyboard focus")]
    NotFocused,
    /// Empty text, zero timeout, a disabled target or plain page text as a target.
    #[error("malformed action")]
    Malformed,
    /// Password, OTP or card field: the user must do it.
    #[error("secret field: hand control to the user")]
    SecretField,
    /// The same action id arrived twice.
    #[error("duplicate action id")]
    Duplicate,
    /// The same action arrived four times in a row.
    #[error("same action proposed four times in a row")]
    Repeated,
    /// The app is not on the task allowlist.
    #[error("app is out of scope")]
    OutOfScope,
    /// The kill switch is on, or the input monitor is gone.
    #[error("stopped by Esc Esc or a lost input monitor: restart deskpilotd")]
    Stopped,
    /// The user used the keyboard or mouse after this action was allowed.
    #[error("paused: the user touched the keyboard or mouse")]
    UserInput,
}

/// Check an action against the observation it claims to come from.
pub fn check_target(action: &Action, seen: &Observation) -> Result<Element, Reject> {
    if action.observation_id != seen.id {
        return Err(Reject::Stale);
    }
    if action.window != seen.window {
        return Err(Reject::WindowChanged);
    }
    let element = seen
        .elements
        .iter()
        .find(|e| e.id == action.target.id)
        .ok_or(Reject::UnknownElement)?;
    if element.role != action.target.role || element.name != action.target.name {
        return Err(Reject::TargetMismatch);
    }
    if element.secret {
        return Err(Reject::SecretField);
    }
    // Page text is there to read, never to act on.
    if element.role == Role::Text {
        return Err(Reject::Malformed);
    }
    // A key goes to the focused element, whatever the action claims.
    if matches!(action.kind, ActionKind::PressKey { .. }) && !element.focused {
        return Err(Reject::NotFocused);
    }
    let empty_text = matches!(&action.kind, ActionKind::TypeText(text) if text.is_empty());
    if empty_text || action.timeout.is_zero() || !element.enabled {
        return Err(Reject::Malformed);
    }
    Ok(element.clone())
}
