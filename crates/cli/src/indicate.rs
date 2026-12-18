//! The visible ACTING indicator around every real action.
//!
//! It wraps the driver, which is only reached for actions that really run, so
//! dry runs and policy refusals show nothing.

use std::io::Write;

use contract::{Action, ActionKind, AppScope, Observation};
use policy::{ApprovedAction, Driver, DriverError};

/// Shows a desktop notification: the text, and whether acting has ended.
pub type Notify = Box<dyn FnMut(&str, bool) -> Result<(), String>>;

/// A driver that says on the terminal and the desktop when it is acting.
pub struct Indicated<W: Write> {
    inner: Box<dyn Driver>,
    out: W,
    notify: Notify,
}

impl<W: Write> Indicated<W> {
    /// `out` gets the banner; without it nothing runs. `notify` is best effort.
    pub fn new(inner: Box<dyn Driver>, out: W, notify: Notify) -> Self {
        Self { inner, out, notify }
    }

    fn show(&mut self, text: &str, done: bool) -> std::io::Result<()> {
        let banner = writeln!(self.out, "\n>>> {text} <<<").and_then(|()| self.out.flush());
        if banner.is_ok()
            && let Err(e) = (self.notify)(text, done)
        {
            eprintln!("no desktop notification: {e}");
        }
        banner
    }
}

/// What is being done to what. Never the typed text or the key.
/// `{:?}` escapes screen text, so it cannot forge lines of the terminal.
fn describe(action: &Action) -> String {
    let verb = match action.kind {
        ActionKind::Click => "click",
        ActionKind::TypeText(_) => "type into",
        ActionKind::PressKey { .. } => "press a key in",
    };
    let target = &action.target;
    let app = &action.window.app;
    format!("{verb} {:?} {:?} in {app:?}", target.role, target.name)
}

impl<W: Write> Driver for Indicated<W> {
    fn observe(&mut self, scope: &AppScope) -> Result<Observation, DriverError> {
        self.inner.observe(scope)
    }

    fn act(&mut self, action: &ApprovedAction) -> Result<(), DriverError> {
        let start = format!("ACTING: {}", describe(action.action()));
        // No visible indicator, no action.
        self.show(&start, false)
            .map_err(|e| DriverError::Os(format!("no visible indicator: {e}")))?;
        let result = self.inner.act(action);
        let end = match &result {
            Ok(()) => "ACTING ended".to_owned(),
            // Driver errors can carry text from the app, so escape them too.
            Err(e) => format!("ACTING ended: {:?}", e.to_string()),
        };
        // The action is over either way; a lost end banner changes nothing.
        let _ = self.show(&end, true);
        result
    }
}
