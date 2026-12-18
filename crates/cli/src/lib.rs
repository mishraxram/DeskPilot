//! The daemon behind `deskpilotd`: it owns the policy, the driver and the log.

mod approve;
mod serve;
#[cfg(unix)]
mod socket;

pub use approve::{Audited, TerminalApprover};
pub use serve::Daemon;
#[cfg(unix)]
pub use socket::{bind, read_request, serve};
