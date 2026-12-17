//! The smallest agent loop: observe, check, act, verify. Never retries.

use contract::{Action, AppScope, Expectation, Observation, Reject};
use policy::{Approver, Driver, DriverError, Mode, Outcome, authorize};
use thiserror::Error;

/// Why a step failed.
#[derive(Debug, Error)]
pub enum StepError {
    /// The policy refused the action.
    #[error("policy refused: {0}")]
    Refused(#[from] Reject),
    /// The driver failed or refused.
    #[error(transparent)]
    Driver(#[from] DriverError),
    /// The action ran, then the screen could not be read. Do not repeat it.
    #[error("action ran but could not be verified: {0}")]
    AfterAction(DriverError),
    /// The action ran but the screen does not show the expected result.
    #[error("expected result not seen")]
    NotVerified,
}

/// How a step ended without an error.
#[derive(Debug)]
pub enum StepResult {
    /// The action ran and the result was seen.
    Verified,
    /// Nothing ran: highlight, plan or denial.
    NotRun(Box<Outcome>),
}

/// Run one step. `propose` stands in for the planner.
pub fn step(
    driver: &mut dyn Driver,
    scope: &AppScope,
    mode: Mode,
    approver: &mut dyn Approver,
    propose: impl FnOnce(&Observation) -> Action,
) -> Result<StepResult, StepError> {
    let seen = driver.observe(scope)?;
    let approved = match authorize(propose(&seen), &seen, scope, mode, approver)? {
        Outcome::Run(approved) => approved,
        other => return Ok(StepResult::NotRun(Box::new(other))),
    };
    driver.act(&approved)?;
    let after = driver.observe(scope).map_err(StepError::AfterAction)?;
    let action = approved.action();
    // A result that was already there proves nothing about this action.
    // A cut list may have hidden the result, except for the target's own value.
    let unknown = seen.truncated && !matches!(action.expect, Expectation::TargetValue(_));
    if !unknown && !holds(action, &seen) && holds(action, &after) {
        Ok(StepResult::Verified)
    } else {
        Err(StepError::NotVerified)
    }
}

/// True when `screen` shows the result the action expects.
fn holds(action: &Action, screen: &Observation) -> bool {
    if screen.window.app != action.window.app {
        return false;
    }
    let mut elements = screen.elements.iter();
    match &action.expect {
        Expectation::TargetValue(text) => elements.any(|e| {
            e.role == action.target.role
                && e.name == action.target.name
                && e.value.as_ref() == Some(text)
        }),
        Expectation::Present(role, name) => elements.any(|e| e.role == *role && e.name == *name),
        // A cut list cannot prove that something is gone.
        Expectation::Absent(role, name) => {
            !screen.truncated && !elements.any(|e| e.role == *role && e.name == *name)
        }
    }
}
