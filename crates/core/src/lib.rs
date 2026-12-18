//! The smallest agent loop: observe, check, act, verify. Never retries.

mod audit;

pub use audit::AuditLog;

use contract::{Action, Expectation, Observation, Reject};
use policy::{Driver, DriverError, Outcome, Policy, Proposal};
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
    /// The action ran and the screen does not show the expected result.
    #[error("expected result not seen")]
    Failed,
    /// The action ran, but the screen cannot prove whether it worked.
    #[error("action ran, result unknown")]
    Unknown,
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
    policy: &mut Policy,
    propose: impl FnOnce(&Observation) -> Proposal,
) -> Result<StepResult, StepError> {
    let seen = driver.observe(policy.scope())?;
    let proposal = propose(&seen);
    step_on(driver, policy, &seen, proposal)
}

/// Run one step on an observation the caller already holds, as a remote
/// client does: it read the screen earlier and now names an element on it.
pub fn step_on(
    driver: &mut dyn Driver,
    policy: &mut Policy,
    seen: &Observation,
    proposal: Proposal,
) -> Result<StepResult, StepError> {
    let approved = match policy.authorize(proposal, seen)? {
        Outcome::Run(approved) => approved,
        other => return Ok(StepResult::NotRun(Box::new(other))),
    };
    driver.act(&approved)?;
    let after = driver
        .observe(policy.scope())
        .map_err(StepError::AfterAction)?;
    verdict(approved.action(), seen, &after)
}

/// Judge the screen after an action: verified, failed or unknown.
fn verdict(
    action: &Action,
    before: &Observation,
    after: &Observation,
) -> Result<StepResult, StepError> {
    // A cut list may have hidden the result, except for the target's own value.
    let hidden = before.truncated && !matches!(action.expect, Expectation::TargetValue(_));
    // A result that was already there proves nothing about this action.
    if after.window.app != action.window.app || hidden || holds(action, before) {
        Err(StepError::Unknown)
    } else if holds(action, after) {
        Ok(StepResult::Verified)
    } else if after.truncated {
        Err(StepError::Unknown)
    } else {
        Err(StepError::Failed)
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
