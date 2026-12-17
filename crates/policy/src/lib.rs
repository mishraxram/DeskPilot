//! The only path from a proposed action to a driver.

mod approve;
mod driver;
mod risk;

pub use approve::{Approval, ApprovedAction, Approver, Mode, Outcome, authorize};
pub use driver::{Driver, DriverError};
pub use risk::classify;
