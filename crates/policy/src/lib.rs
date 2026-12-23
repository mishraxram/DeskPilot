//! The only path from a proposed action to a driver.

mod approve;
mod driver;
mod engine;
mod esc;
mod repeat;
mod risk;
mod rules;
mod stop;

pub use approve::{
    Approval, ApprovedAction, ApprovedSwitch, Approver, Mode, Outcome, SwitchOutcome,
};
pub use driver::{Driver, DriverError};
pub use engine::{Policy, Proposal};
pub use esc::DoubleEsc;
pub use risk::classify;
pub use rules::RiskRules;
pub use stop::Safety;
