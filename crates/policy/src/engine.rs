//! The policy object the daemon owns: the settings a caller must not choose.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use contract::{
    Action, ActionId, ActionKind, AppScope, Expectation, Observation, ObservationId, Reject,
    RiskClass, Target, TaskId, WindowId,
};

use crate::approve::{
    Approver, Check, Mode, Outcome, SwitchOutcome, SwitchRequest, authorize, authorize_switch,
};
use crate::repeat::RepeatGuard;
use crate::rules::RiskRules;
use crate::stop::Safety;

/// Shared by every policy, because a driver remembers ids across tasks.
static NEXT_ACTION_ID: AtomicU64 = AtomicU64::new(1);

/// What a planner or MCP client may ask for.
///
/// The window and observation id are the ones the caller planned from, so an
/// old plan stays old.
#[derive(Debug, Clone)]
pub struct Proposal {
    /// Window the caller saw.
    pub window: WindowId,
    /// Observation the caller saw.
    pub observation_id: ObservationId,
    /// What to do.
    pub kind: ActionKind,
    /// What to do it to.
    pub target: Target,
    /// What the screen should show afterwards.
    pub expect: Expectation,
}

/// Mode, allowed apps, approver, task and timeout for one task.
///
/// Nothing here can be changed after `new`. The free function that takes
/// these as arguments is private:
///
/// ```compile_fail,E0432
/// use policy::authorize;
/// ```
pub struct Policy {
    mode: Mode,
    scope: AppScope,
    approver: Box<dyn Approver>,
    task_id: TaskId,
    timeout: Duration,
    safety: Safety,
    repeat: RepeatGuard,
    rules: RiskRules,
}

impl Policy {
    /// Build from the user's own settings, never from a caller's request.
    pub fn new(
        mode: Mode,
        scope: AppScope,
        approver: Box<dyn Approver>,
        task_id: TaskId,
        timeout: Duration,
    ) -> Self {
        Self {
            mode,
            scope,
            approver,
            task_id,
            timeout,
            safety: Safety::default(),
            repeat: RepeatGuard::default(),
            rules: RiskRules::default(),
        }
    }

    /// Obey this kill switch and pause. Without it nothing ever stops.
    pub fn guarded(mut self, safety: Safety) -> Self {
        self.safety = safety;
        self
    }

    /// Attach the user's per-app high-impact words.
    pub fn with_rules(mut self, rules: RiskRules) -> Self {
        self.rules = rules;
        self
    }

    /// True after Esc Esc: nothing more may be read or done.
    pub fn is_stopped(&self) -> bool {
        self.safety.is_stopped()
    }

    /// Apps this task may read and act on.
    pub fn scope(&self) -> &AppScope {
        &self.scope
    }

    /// Check a request to bring an allowed app's window to the front.
    pub fn authorize_switch(&mut self, app: &str) -> Result<SwitchOutcome, Reject> {
        let request = SwitchRequest {
            action_id: ActionId(NEXT_ACTION_ID.fetch_add(1, Ordering::Relaxed)),
            task_id: self.task_id,
            app,
            timeout: self.timeout,
        };
        let check = Check {
            scope: &self.scope,
            rules: &self.rules,
            mode: self.mode,
            safety: &self.safety,
        };
        authorize_switch(request, &check, self.approver.as_mut(), &mut self.repeat)
    }

    /// Stamp the proposal into an action, then check it and apply the mode.
    ///
    /// `seen` must come from the driver, never from the proposer.
    pub fn authorize(&mut self, proposal: Proposal, seen: &Observation) -> Result<Outcome, Reject> {
        let action = Action {
            action_id: ActionId(NEXT_ACTION_ID.fetch_add(1, Ordering::Relaxed)),
            task_id: self.task_id,
            window: proposal.window,
            observation_id: proposal.observation_id,
            kind: proposal.kind,
            target: proposal.target,
            // Set again from the element by the check below.
            risk: RiskClass::HighImpact,
            timeout: self.timeout,
            expect: proposal.expect,
        };
        let check = Check {
            scope: &self.scope,
            rules: &self.rules,
            mode: self.mode,
            safety: &self.safety,
        };
        authorize(
            action,
            seen,
            &check,
            self.approver.as_mut(),
            &mut self.repeat,
        )
    }
}
