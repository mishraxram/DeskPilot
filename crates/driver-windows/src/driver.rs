//! The Driver trait on Windows.

use contract::{AppScope, Observation, ObservationId, Reject};
use policy::{ApprovedAction, Driver, DriverError, Safety};
use uiautomation::UIAutomation;

use crate::{monitor, os, walk, window};

/// Hosts every store app, Settings among them, so its name says nothing
/// about what is on screen.
// shortcut: refuses all store apps, read the hosted app's own process when one is needed.
const APP_HOST: &str = "applicationframehost.exe";

/// The driver for one Windows desktop session. It can only read so far.
pub struct WindowsDriver {
    ui: UIAutomation,
    observations: u64,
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
        let (elements, truncated) = walk::read(&self.ui, root)?;
        // The tree read takes time; a focus switch during it makes the result wrong.
        if window::foreground_handle()? != window.handle {
            return Err(Reject::WindowChanged.into());
        }
        self.observations += 1;
        Ok(Observation {
            id: ObservationId(self.observations),
            window,
            elements,
            truncated,
        })
    }

    fn act(&mut self, _action: &ApprovedAction) -> Result<(), DriverError> {
        Err(DriverError::Os(
            "acting is not built yet on Windows".to_owned(),
        ))
    }
}
