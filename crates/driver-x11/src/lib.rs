//! Linux X11 driver: reads the active window over AT-SPI and acts with XTEST.
#![cfg(unix)]

mod act;
mod keys;
mod map;
mod monitor;
mod probe;
mod walk;
mod window;

pub use probe::{probe_accessibility, probe_x11};

use std::collections::HashSet;

use atspi::{AccessibilityConnection, ObjectRefOwned};
use contract::{ActionId, AppScope, Observation, ObservationId, Reject};
use futures_lite::future::block_on;
use policy::{ApprovedAction, ApprovedSwitch, Driver, DriverError, Safety};

/// The driver for one X11 desktop session.
pub struct X11Driver {
    bus: AccessibilityConnection,
    x11: window::X11,
    observations: u64,
    /// What `act` is checked against, with each element's live node.
    last: Option<(Observation, Vec<ObjectRefOwned>)>,
    spent: HashSet<ActionId>,
}

impl X11Driver {
    /// Connects to the X server and the accessibility bus, and starts watching the
    /// keyboard and mouse. `safety` must be the one the policy is guarded by.
    pub fn new(safety: Safety, on_stop: impl Fn() + Send + 'static) -> Result<Self, DriverError> {
        monitor::start(safety, on_stop)?;
        Ok(Self {
            bus: block_on(AccessibilityConnection::new()).map_err(os)?,
            x11: window::X11::connect()?,
            observations: 0,
            last: None,
            spent: HashSet::new(),
        })
    }
}

impl Driver for X11Driver {
    fn observe(&mut self, scope: &AppScope) -> Result<Observation, DriverError> {
        let window = self.x11.active_window()?;
        // Checked before the tree is read: out-of-scope apps are never looked into.
        if !scope.allows(&window.app) || window.pid == std::process::id() {
            return Err(Reject::OutOfScope.into());
        }
        let (elements, truncated, nodes) = block_on(walk::read(self.bus.connection(), &window))?;
        // The tree read takes time; a focus switch during it makes the result wrong.
        if self.x11.active_window()?.handle != window.handle {
            return Err(Reject::WindowChanged.into());
        }
        self.observations += 1;
        let observation = Observation {
            id: ObservationId(self.observations),
            window,
            elements,
            truncated,
        };
        self.last = Some((observation.clone(), nodes));
        Ok(observation)
    }

    fn switch_window(&mut self, approved: &ApprovedSwitch) -> Result<Observation, DriverError> {
        if !self.spent.insert(approved.action_id()) {
            return Err(Reject::Duplicate.into());
        }
        approved.check_interrupt()?;
        let target = self.x11.window_for_app(approved.app())?;
        approved.check_interrupt()?;
        self.x11.activate(target.handle)?;
        let scope = AppScope {
            apps: vec![approved.app().to_owned()],
        };
        let seen = self.observe(&scope)?;
        if seen.window.handle != target.handle || seen.window.pid != target.pid {
            return Err(Reject::WindowChanged.into());
        }
        approved.check_interrupt()?;
        Ok(seen)
    }

    fn act(&mut self, action: &ApprovedAction) -> Result<(), DriverError> {
        self.perform(action)
    }
}

/// Wraps any operating system error.
fn os(error: impl std::fmt::Display) -> DriverError {
    DriverError::Os(error.to_string())
}
