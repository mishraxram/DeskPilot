//! The one trait both operating systems implement.

use contract::{AppScope, Observation, Reject};
use thiserror::Error;

use crate::approve::{ApprovedAction, ApprovedSwitch};

/// Why a driver could not observe or act.
#[derive(Debug, Error)]
pub enum DriverError {
    /// The request was refused before touching anything.
    #[error("rejected: {0}")]
    Rejected(#[from] Reject),
    /// Nothing on screen could say the agent is about to act, so it did not.
    #[error("not run, no visible indicator: {0}")]
    NoIndicator(String),
    /// The operating system call failed.
    #[error("operating system error: {0}")]
    Os(String),
}

/// What every OS driver must do.
pub trait Driver {
    /// Read the active window as a list of elements.
    fn observe(&mut self, scope: &AppScope) -> Result<Observation, DriverError>;
    /// Bring the approved app's window to the front and read it fresh.
    fn switch_window(&mut self, approved: &ApprovedSwitch) -> Result<Observation, DriverError>;
    /// Perform one approved action, or refuse it.
    ///
    /// The target's role and name must match the driver's own last
    /// observation: the policy rated the risk from the one it was handed.
    fn act(&mut self, action: &ApprovedAction) -> Result<(), DriverError>;
}
