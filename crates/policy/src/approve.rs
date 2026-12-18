//! Modes, approval, and the only constructor of [`ApprovedAction`].

use contract::{Action, AppScope, Observation, Reject, RiskClass, check_target};

use crate::risk::classify;

/// How much the agent may do on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Highlight only.
    Guide,
    /// Show the plan; no side effects. New installs start here.
    #[default]
    DryRun,
    /// Ask before every side effect.
    Review,
    /// Run low-risk steps without asking.
    Act,
}

/// The user's answer to a confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Approval {
    /// Allowed.
    Yes,
    /// Refused.
    No,
    /// No answer in time; counts as a refusal.
    TimedOut,
}

/// Asks the user. The model and MCP clients must never implement this.
pub trait Approver {
    /// Show the exact action, target, window and content, then wait for an answer.
    fn ask(&mut self, action: &Action) -> Approval;
}

/// An action the policy let through.
///
/// Code outside this crate cannot build one:
///
/// ```compile_fail,E0451
/// fn skip_policy(action: contract::Action) -> policy::ApprovedAction {
///     policy::ApprovedAction { action }
/// }
/// ```
#[derive(Debug)]
pub struct ApprovedAction {
    action: Action,
}

impl ApprovedAction {
    /// The action to perform.
    pub fn action(&self) -> &Action {
        &self.action
    }
}

/// What the policy decided.
#[derive(Debug)]
pub enum Outcome {
    /// Hand this to the driver.
    Run(ApprovedAction),
    /// Guide mode: point at the target only.
    Highlight(Action),
    /// Dry Run mode: print the step only.
    ShowPlan(Action),
    /// The user said no or did not answer.
    Denied(Approval),
}

/// Check the action, set its risk and apply the mode.
pub(crate) fn authorize(
    mut action: Action,
    seen: &Observation,
    scope: &AppScope,
    mode: Mode,
    approver: &mut dyn Approver,
) -> Result<Outcome, Reject> {
    if !scope.allows(&seen.window.app) {
        return Err(Reject::OutOfScope);
    }
    let element = check_target(&action, seen)?;
    action.risk = classify(&action.kind, element.role);

    let run_now = match mode {
        _ if action.risk == RiskClass::ReadOnly => true,
        Mode::Guide => return Ok(Outcome::Highlight(action)),
        Mode::DryRun => return Ok(Outcome::ShowPlan(action)),
        Mode::Review => false,
        Mode::Act => action.risk == RiskClass::Navigation,
    };
    if !run_now {
        let answer = approver.ask(&action);
        if answer != Approval::Yes {
            return Ok(Outcome::Denied(answer));
        }
    }
    Ok(Outcome::Run(ApprovedAction { action }))
}
