//! The Driver trait on Windows.

use std::collections::HashSet;

use contract::{ActionId, AppScope, Observation, ObservationId, Reject};
use policy::{ApprovedAction, Driver, DriverError, Safety};
use uiautomation::UIAutomation;

use crate::{act, monitor, os, walk, window};

/// Hosts every store app, Settings among them, so its name says nothing
/// about what is on screen.
// shortcut: refuses all store apps, read the hosted app's own process when one is needed.
pub(crate) const APP_HOST: &str = "applicationframehost.exe";

/// The driver for one Windows desktop session.
pub struct WindowsDriver {
    pub(crate) ui: UIAutomation,
    observations: u64,
    /// What the planner last saw; every action is checked against it.
    pub(crate) last: Option<Observation>,
    /// Action ids already used, so none can run twice.
    pub(crate) spent: HashSet<ActionId>,
}

impl WindowsDriver {
    /// Connects to UI Automation and starts watching real input. Esc twice
    /// stops `safety` and calls `on_stop`; any other input pauses it.
    pub fn new(safety: Safety, on_stop: impl Fn() + Send + 'static) -> Result<Self, DriverError> {
        window::use_real_pixels();
        monitor::start(safety, on_stop)?;
        Ok(Self {
            ui: UIAutomation::new().map_err(os)?,
            observations: 0,
            last: None,
            spent: HashSet::new(),
        })
    }
}

impl Driver for WindowsDriver {
    fn observe(&mut self, scope: &AppScope) -> Result<Observation, DriverError> {
        let (window, root) = window::active(&self.ui)?;
        // Checked before the tree is read: out-of-scope apps are never looked into.
        if !scope.allows(&window.app) || window.app == APP_HOST || window.pid == std::process::id()
        {
            return Err(Reject::OutOfScope.into());
        }
        let tree = walk::read(&self.ui, root)?;
        // The tree read takes time; a focus switch during it makes the result wrong.
        if window::foreground_handle()? != window.handle {
            return Err(Reject::WindowChanged.into());
        }
        self.observations += 1;
        let seen = Observation {
            id: ObservationId(self.observations),
            window,
            elements: tree.elements,
            truncated: tree.truncated,
        };
        self.last = Some(seen.clone());
        Ok(seen)
    }

    fn act(&mut self, approved: &ApprovedAction) -> Result<(), DriverError> {
        act::perform(self, approved)
    }
}
