//! Shared types for one observe-and-act step, and the checks every driver applies.

mod action;
mod check;
mod screen;
mod secret;

pub use action::{Action, ActionId, ActionKind, Expectation, Key, RiskClass, Target, TaskId};
pub use check::{Reject, check_target};
pub use screen::{
    AppScope, Element, ElementId, Observation, ObservationId, PathStep, Rect, Role, WindowId,
};
pub use secret::{is_secret_name, is_secret_value};
