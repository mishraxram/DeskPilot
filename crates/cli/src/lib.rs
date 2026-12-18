//! The daemon behind `deskpilotd`: it owns the policy, the driver and the log.

mod approve;
pub mod doctor;
mod endpoint;
mod indicate;
mod line;
#[cfg(unix)]
mod notify;
mod serve;
#[cfg(unix)]
mod socket;

pub use approve::{Audited, TerminalApprover};
pub use endpoint::default_socket;
pub use indicate::{Indicated, Notify};
pub use line::{answer, read_request};
#[cfg(unix)]
pub use notify::desktop_notify;
pub use serve::Daemon;
#[cfg(unix)]
pub use socket::{bind, serve};
