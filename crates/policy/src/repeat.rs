//! Refuses the fourth consecutive identical valid action, so a planner cannot loop.

use contract::{Action, ActionKind, Role};

/// The fourth identical action in a row is refused.
const LIMIT: u8 = 4;

/// The parts of an action that make two requests the same.
///
/// Fresh action, observation and element ids are ignored: a loop re-observes
/// and gets new ids. The expectation is left out too, because changing it does
/// not change what the agent asks the desktop to do.
#[derive(Debug, PartialEq, Eq)]
enum Signature {
    Action {
        app: String,
        pid: u32,
        handle: u64,
        role: Role,
        name: String,
        kind: ActionKind,
    },
    Switch {
        app: String,
    },
}

impl Signature {
    fn of(action: &Action) -> Self {
        Self::Action {
            app: action.window.app.clone(),
            pid: action.window.pid,
            handle: action.window.handle,
            role: action.target.role,
            name: action.target.name.clone(),
            kind: action.kind.clone(),
        }
    }

    fn switch(app: &str) -> Self {
        Self::Switch {
            app: app.to_owned(),
        }
    }
}

/// Counts consecutive identical actions for one policy.
#[derive(Debug, Default)]
pub(crate) struct RepeatGuard {
    last: Option<Signature>,
    count: u8,
}

impl RepeatGuard {
    /// Count `action`; true when it is the fourth or later identical one.
    pub(crate) fn blocks(&mut self, action: &Action) -> bool {
        self.count(Signature::of(action))
    }

    /// Count a switch to `app`; true when it is the fourth identical one in a row.
    pub(crate) fn blocks_switch(&mut self, app: &str) -> bool {
        self.count(Signature::switch(app))
    }

    fn count(&mut self, signature: Signature) -> bool {
        if self.last.as_ref() == Some(&signature) {
            self.count = self.count.saturating_add(1);
        } else {
            self.last = Some(signature);
            self.count = 1;
        }
        self.count >= LIMIT
    }
}
