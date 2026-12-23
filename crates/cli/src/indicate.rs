//! The visible ACTING indicator around every real action.
//!
//! It wraps the driver, which is only reached for actions that really run, so
//! dry runs and policy refusals show nothing.

use std::io::Write;

use contract::{Action, ActionKind, AppScope, Observation};
use policy::{ApprovedAction, ApprovedSwitch, Driver, DriverError};

/// Shows a desktop notification: the text, and whether acting has ended.
pub type Notify = Box<dyn FnMut(&str, bool) -> Result<(), String>>;

/// A driver that says on the terminal and the desktop when it is acting.
pub struct Indicated<W: Write> {
    inner: Box<dyn Driver>,
    out: W,
    notify: Notify,
}

impl<W: Write> Indicated<W> {
    /// `out` gets the banner and `notify` shows it on the desktop. An action
    /// runs only if both worked; taking the banner down afterwards may fail.
    pub fn new(inner: Box<dyn Driver>, out: W, notify: Notify) -> Self {
        Self { inner, out, notify }
    }

    /// Show on both, even if one fails; report the first failure.
    // shortcut: a notifier that accepts and hides the message (do not disturb)
    // counts as shown; check what it really displays at the overlay tier.
    fn show(&mut self, text: &str, done: bool) -> Result<(), String> {
        let banner = writeln!(self.out, "\n>>> {text} <<<")
            .and_then(|()| self.out.flush())
            .map_err(|e| format!("terminal banner: {e}"));
        let popup = (self.notify)(text, done);
        banner.and(popup)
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

impl<W: Write> Indicated<W> {
    /// Show the banner around the driver call, and refuse if it cannot be shown.
    fn indicated<T>(
        &mut self,
        what: &str,
        run: impl FnOnce(&mut Self) -> Result<T, DriverError>,
    ) -> Result<T, DriverError> {
        let start = format!("ACTING: {what}");
        // No visible indicator, no action.
        if let Err(why) = self.show(&start, false) {
            // Take down whatever part of it did appear.
            if let Err(e) = self.show("ACTING ended: not run", true) {
                eprintln!("could not end the ACTING indicator: {e}");
            }
            return Err(DriverError::NoIndicator(why));
        }
        let result = run(self);
        let end = match &result {
            Ok(_) => "ACTING ended".to_owned(),
            // Driver errors can carry text from the app, so escape them too.
            Err(e) => format!("ACTING ended: {:?}", e.to_string()),
        };
        // The action is over either way; a lost end banner changes nothing.
        if let Err(e) = self.show(&end, true) {
            eprintln!("could not end the ACTING indicator: {e}");
        }
        result
    }
}

impl<W: Write> Driver for Indicated<W> {
    fn observe(&mut self, scope: &AppScope) -> Result<Observation, DriverError> {
        self.inner.observe(scope)
    }

    fn switch_window(&mut self, approved: &ApprovedSwitch) -> Result<Observation, DriverError> {
        let what = format!("switch window to {:?}", approved.app());
        self.indicated(&what, |this| this.inner.switch_window(approved))
    }

    fn act(&mut self, action: &ApprovedAction) -> Result<(), DriverError> {
        let what = describe(action.action());
        self.indicated(&what, |this| this.inner.act(action))
    }
}
