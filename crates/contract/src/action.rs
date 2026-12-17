//! One state-changing request.

use std::time::Duration;

use crate::screen::{ElementId, ObservationId, Role, WindowId};

/// Id of one action, assigned by the daemon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ActionId(pub u64);

/// Id of one task, assigned by the daemon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskId(pub u64);

/// A keyboard key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Tab.
    Tab,
    /// Escape.
    Escape,
    /// Any of the four arrow keys.
    Arrow,
    /// Enter.
    Enter,
    /// Delete.
    Delete,
    /// A printable key.
    Char(char),
}

/// What to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionKind {
    /// Click the target.
    Click,
    /// Type this text into the target.
    TypeText(String),
    /// Press one key while the target has focus.
    PressKey {
        /// The key.
        key: Key,
        /// Ctrl held.
        ctrl: bool,
        /// Alt held.
        alt: bool,
        /// Shift held.
        shift: bool,
    },
}

/// The element an action is aimed at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// Element id from the observation.
    pub id: ElementId,
    /// Role seen at observation time.
    pub role: Role,
    /// Name seen at observation time.
    pub name: String,
}

/// How dangerous an action is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiskClass {
    /// Only reads.
    ReadOnly,
    /// Moves around without changing data.
    Navigation,
    /// A change that can be undone.
    ReversibleEdit,
    /// Sends, posts or submits something.
    External,
    /// Deletes, pays, installs or changes security.
    HighImpact,
}

/// What must be true on screen after the action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expectation {
    /// The target element now holds this text.
    TargetValue(String),
    /// An element with this role and name is on screen.
    Present(Role, String),
    /// No element with this role and name is on screen.
    Absent(Role, String),
}

/// One state-changing request.
#[derive(Debug, Clone)]
pub struct Action {
    /// Unique per request.
    pub action_id: ActionId,
    /// Task it belongs to.
    pub task_id: TaskId,
    /// Window it was planned for.
    pub window: WindowId,
    /// Observation it was planned from.
    pub observation_id: ObservationId,
    /// What to do.
    pub kind: ActionKind,
    /// What to do it to.
    pub target: Target,
    /// Set by the policy; a caller's value is overwritten.
    pub risk: RiskClass,
    /// Longest time the action may take.
    pub timeout: Duration,
    /// Result to check afterwards.
    pub expect: Expectation,
}
