//! Modes, approval, and the only constructors of approved actions.

use std::time::Duration;

use contract::{Action, ActionId, AppScope, Observation, Reject, RiskClass, TaskId, check_target};

use crate::repeat::RepeatGuard;
use crate::risk::classify;
use crate::rules::RiskRules;
use crate::stop::Safety;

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
    /// Esc Esc or a lost input monitor ended the question; counts as a refusal.
    Stopped,
}

/// Asks the user. The model and MCP clients must never implement this.
pub trait Approver {
    /// Show the exact action, target, window and content, then wait for an answer.
    fn ask(&mut self, action: &Action) -> Approval;

    /// Show the app whose window will be brought to the front, then wait for an answer.
    fn ask_switch(&mut self, app: &str, timeout: Duration) -> Approval;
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
    safety: Safety,
    /// Input count when the action was allowed.
    inputs: u64,
}

impl ApprovedAction {
    /// The action to perform.
    pub fn action(&self) -> &Action {
        &self.action
    }

    /// Refuse if the user stopped the agent, or used the keyboard or mouse
    /// since this was allowed. Drivers call it right before sending input.
    pub fn check_interrupt(&self) -> Result<(), Reject> {
        if self.safety.is_stopped() {
            return Err(Reject::Stopped);
        }
        if self.safety.inputs() != self.inputs {
            return Err(Reject::UserInput);
        }
        Ok(())
    }
}

/// A window switch the policy let through.
///
/// Code outside this crate cannot build one:
///
/// ```compile_fail,E0451
/// fn skip_policy() -> policy::ApprovedSwitch {
///     policy::ApprovedSwitch { app: String::new() }
/// }
/// ```
#[derive(Debug)]
pub struct ApprovedSwitch {
    app: String,
    action_id: ActionId,
    task_id: TaskId,
    risk: RiskClass,
    timeout: Duration,
    safety: Safety,
    inputs: u64,
}

impl ApprovedSwitch {
    /// App whose window may be brought to the front.
    pub fn app(&self) -> &str {
        &self.app
    }
    /// Unique per request.
    pub fn action_id(&self) -> ActionId {
        self.action_id
    }
    /// Task it belongs to.
    pub fn task_id(&self) -> TaskId {
        self.task_id
    }
    /// How dangerous the switch is; always navigation.
    pub fn risk(&self) -> RiskClass {
        self.risk
    }
    /// Longest time the switch may take.
    pub fn timeout(&self) -> Duration {
        self.timeout
    }
    /// Refuse if the user stopped the agent, or used the keyboard or mouse
    /// since this was allowed. Drivers call it before raising the window.
    pub fn check_interrupt(&self) -> Result<(), Reject> {
        if self.safety.is_stopped() {
            return Err(Reject::Stopped);
        }
        if self.safety.inputs() != self.inputs {
            return Err(Reject::UserInput);
        }
        Ok(())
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
    /// The user said no, did not answer, or a stop ended the question.
    Denied(Approval),
}

/// What the policy decided about switching windows.
#[derive(Debug)]
pub enum SwitchOutcome {
    /// Hand this to the driver.
    Run(ApprovedSwitch),
    /// Guide mode: show which app would be raised only.
    Highlight,
    /// Dry Run mode: print the step only.
    ShowPlan,
    /// The user said no, did not answer, or a stop ended the question.
    Denied(Approval),
}

/// The policy's fixed settings for one check.
pub(crate) struct Check<'a> {
    pub(crate) scope: &'a AppScope,
    pub(crate) rules: &'a RiskRules,
    pub(crate) mode: Mode,
    pub(crate) safety: &'a Safety,
}

/// Facts stamped into a switch proposal by the policy.
pub(crate) struct SwitchRequest<'a> {
    pub(crate) action_id: ActionId,
    pub(crate) task_id: TaskId,
    pub(crate) app: &'a str,
    pub(crate) timeout: Duration,
}

/// Check the action, set its risk, count repeats and apply the mode.
pub(crate) fn authorize(
    mut action: Action,
    seen: &Observation,
    check: &Check<'_>,
    approver: &mut dyn Approver,
    repeat: &mut RepeatGuard,
) -> Result<Outcome, Reject> {
    if check.safety.is_stopped() {
        return Err(Reject::Stopped);
    }
    // For steps that run without a question.
    let mut inputs = check.safety.inputs();
    if !check.scope.allows(&seen.window.app) {
        return Err(Reject::OutOfScope);
    }
    let element = check_target(&action, seen)?;
    action.risk = classify(&action.kind, element.role);
    // User rules only raise risk, and match the target the driver saw.
    if check.rules.raises(&seen.window.app, &element.name) {
        action.risk = RiskClass::HighImpact;
    }
    if repeat.blocks(&action) {
        return Err(Reject::Repeated);
    }

    let run_now = match check.mode {
        _ if action.risk == RiskClass::ReadOnly => true,
        Mode::Guide => return Ok(Outcome::Highlight(action)),
        Mode::DryRun => return Ok(Outcome::ShowPlan(action)),
        Mode::Review => false,
        // After user input even navigation waits for the user's yes.
        Mode::Act => action.risk == RiskClass::Navigation && !check.safety.is_paused(),
    };
    if !run_now {
        let answer = {
            // Typing the answer is not the user taking over the desktop.
            let _prompt = check.safety.prompt();
            approver.ask(&action)
        };
        if answer != Approval::Yes {
            return Ok(Outcome::Denied(answer));
        }
        if check.safety.is_stopped() {
            return Err(Reject::Stopped);
        }
        // A yes is the user handing control back.
        check.safety.resume();
        // Typing the answer is user input too: count only what comes after it.
        inputs = check.safety.inputs();
    }
    Ok(Outcome::Run(ApprovedAction {
        action,
        safety: check.safety.clone(),
        inputs,
    }))
}

/// Check the switch, count repeats and apply the mode.
pub(crate) fn authorize_switch(
    request: SwitchRequest<'_>,
    check: &Check<'_>,
    approver: &mut dyn Approver,
    repeat: &mut RepeatGuard,
) -> Result<SwitchOutcome, Reject> {
    if check.safety.is_stopped() {
        return Err(Reject::Stopped);
    }
    if !check.scope.allows(request.app) {
        return Err(Reject::OutOfScope);
    }
    if request.timeout.is_zero() {
        return Err(Reject::Malformed);
    }
    if repeat.blocks_switch(request.app) {
        return Err(Reject::Repeated);
    }
    // Switching windows is focus-only navigation.
    let mut inputs = check.safety.inputs();
    let run_now = match check.mode {
        Mode::Guide => return Ok(SwitchOutcome::Highlight),
        Mode::DryRun => return Ok(SwitchOutcome::ShowPlan),
        Mode::Review => false,
        // After user input the switch waits for the user's yes too.
        Mode::Act => !check.safety.is_paused(),
    };
    if !run_now {
        let answer = {
            // Typing the answer is not the user taking over the desktop.
            let _prompt = check.safety.prompt();
            approver.ask_switch(request.app, request.timeout)
        };
        if answer != Approval::Yes {
            return Ok(SwitchOutcome::Denied(answer));
        }
        if check.safety.is_stopped() {
            return Err(Reject::Stopped);
        }
        // A yes is the user handing control back.
        check.safety.resume();
        // Typing the answer is user input too: count only what comes after it.
        inputs = check.safety.inputs();
    }
    Ok(SwitchOutcome::Run(ApprovedSwitch {
        app: request.app.to_owned(),
        action_id: request.action_id,
        task_id: request.task_id,
        risk: RiskClass::Navigation,
        timeout: request.timeout,
        safety: check.safety.clone(),
        inputs,
    }))
}
