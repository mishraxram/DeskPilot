//! The one trait both operating systems implement.

use contract::{AppScope, Observation, Reject};
use thiserror::Error;

use crate::approve::ApprovedAction;

/// Why a driver could not observe or act.
#[derive(Debug, Error)]
pub enum DriverError {
    /// The request was refused before touching anything.
    #[error("rejected: {0}")]
    Rejected(#[from] Reject),
    /// The operating system call failed.
    #[error("operating system error: {0}")]
    Os(String),
}

/// What every OS driver must do.
pub trait Driver {
    /// Read the active window as a list of elements.
    fn observe(&mut self, scope: &AppScope) -> Result<Observation, DriverError>;
    /// Perform one approved action, or refuse it.
    fn act(&mut self, action: &ApprovedAction) -> Result<(), DriverError>;
}
