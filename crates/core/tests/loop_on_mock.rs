//! The loop against the fake screen, including hostile changes mid-step.

mod common;

use agent_core::{StepError, StepResult, step, step_on};
use common::{approve, click_send, element, mock, policy, scope, type_to};
use contract::*;
use driver_mock::MockDriver;
use policy::*;

#[test]
fn typed_text_is_verified() {
    let mut driver = mock();
    let result = step(&mut driver, &mut policy(Mode::Review), type_to);
    assert!(matches!(result, Ok(StepResult::Verified)), "{result:?}");
}

#[test]
fn default_mode_performs_nothing() {
    let mut driver = mock();
    let result = step(&mut driver, &mut policy(Mode::default()), click_send);
    assert!(matches!(
        result,
        Ok(StepResult::NotRun(o)) if matches!(*o, Outcome::ShowPlan(_))
    ));
    assert!(driver.performed.is_empty());
}

#[test]
fn missing_result_is_an_error_after_one_try() {
    let mut driver = mock();
    let result = step(&mut driver, &mut policy(Mode::Act), click_send);
    assert!(matches!(result, Err(StepError::Failed)), "{result:?}");
    assert_eq!(driver.performed.len(), 1);
}

#[test]
fn click_that_shows_the_result_is_verified() {
    let mut driver = mock();
    driver.on_click = vec![element(3, Role::Unknown, "Sent")];
    let result = step(&mut driver, &mut policy(Mode::Act), click_send);
    assert!(matches!(result, Ok(StepResult::Verified)), "{result:?}");
}

#[test]
fn a_result_that_was_already_there_is_not_verified() {
    let mut driver = mock();
    driver.elements.push(element(3, Role::Unknown, "Sent"));
    let result = step(&mut driver, &mut policy(Mode::Act), click_send);
    assert!(matches!(result, Err(StepError::Unknown)), "{result:?}");
}

/// The window is read once, then reading fails.
struct LosesScreen(MockDriver, u32);
impl Driver for LosesScreen {
    fn observe(&mut self, scope: &AppScope) -> Result<Observation, DriverError> {
        self.1 += 1;
        if self.1 > 1 {
            return Err(Reject::OutOfScope.into());
        }
        self.0.observe(scope)
    }
    fn switch_window(&mut self, approved: &ApprovedSwitch) -> Result<Observation, DriverError> {
        self.0.switch_window(approved)
    }
    fn act(&mut self, approved: &ApprovedAction) -> Result<(), DriverError> {
        self.0.act(approved)
    }
}

#[test]
fn a_failed_read_after_acting_does_not_look_like_a_refusal() {
    let mut driver = LosesScreen(mock(), 0);
    let result = step(&mut driver, &mut policy(Mode::Act), click_send);
    assert!(
        matches!(result, Err(StepError::AfterAction(_))),
        "{result:?}"
    );
    assert_eq!(driver.0.performed.len(), 1);
}

/// The first read after acting fails, as when the accessibility tree lags
/// behind the window title.
struct LagsOnce(MockDriver, u32);
impl Driver for LagsOnce {
    fn observe(&mut self, scope: &AppScope) -> Result<Observation, DriverError> {
        self.1 += 1;
        if self.1 == 2 {
            return Err(DriverError::Os("window not ready".into()));
        }
        self.0.observe(scope)
    }
    fn switch_window(&mut self, approved: &ApprovedSwitch) -> Result<Observation, DriverError> {
        self.0.switch_window(approved)
    }
    fn act(&mut self, approved: &ApprovedAction) -> Result<(), DriverError> {
        self.0.act(approved)
    }
}

#[test]
fn a_late_screen_is_read_again_without_acting_again() {
    let mut driver = LagsOnce(mock(), 0);
    driver.0.on_click = vec![element(3, Role::Unknown, "Sent")];
    let result = step(&mut driver, &mut policy(Mode::Act), click_send);
    assert!(matches!(result, Ok(StepResult::Verified)), "{result:?}");
    assert_eq!(driver.0.performed.len(), 1);
}

/// Esc Esc lands while the action is running.
struct StopsWhileActing(MockDriver, Safety, u32);
impl Driver for StopsWhileActing {
    fn observe(&mut self, scope: &AppScope) -> Result<Observation, DriverError> {
        self.2 += 1;
        self.0.observe(scope)
    }
    fn switch_window(&mut self, approved: &ApprovedSwitch) -> Result<Observation, DriverError> {
        self.0.switch_window(approved)
    }
    fn act(&mut self, approved: &ApprovedAction) -> Result<(), DriverError> {
        self.0.act(approved)?;
        self.1.stop();
        Ok(())
    }
}

#[test]
fn nothing_is_read_after_a_stop() {
    let safety = Safety::default();
    let mut policy = policy(Mode::Act).guarded(safety.clone());
    let mut driver = StopsWhileActing(mock(), safety, 0);
    let result = step(&mut driver, &mut policy, click_send);
    assert!(
        matches!(result, Err(StepError::AfterAction(_))),
        "{result:?}"
    );
    assert_eq!(driver.2, 1, "only the read before acting");
}

#[test]
fn driver_refuses_a_second_action_from_an_old_observation() {
    let mut driver = mock();
    let seen = driver.observe(&scope()).unwrap();
    let mut policy = policy(Mode::Act);
    let first = approve(&mut policy, &seen, click_send(&seen));
    let second = approve(&mut policy, &seen, click_send(&seen));
    driver.act(&first).unwrap();
    assert!(matches!(
        driver.act(&second),
        Err(DriverError::Rejected(Reject::Stale))
    ));
    assert_eq!(driver.performed.len(), 1);
}

/// The first element list is cut short.
struct CutList(MockDriver, u32);
impl Driver for CutList {
    fn observe(&mut self, scope: &AppScope) -> Result<Observation, DriverError> {
        self.1 += 1;
        let mut seen = self.0.observe(scope)?;
        seen.truncated = self.1 == 1;
        Ok(seen)
    }
    fn switch_window(&mut self, approved: &ApprovedSwitch) -> Result<Observation, DriverError> {
        self.0.switch_window(approved)
    }
    fn act(&mut self, approved: &ApprovedAction) -> Result<(), DriverError> {
        self.0.act(approved)
    }
}

#[test]
fn a_cut_list_before_acting_cannot_prove_a_new_result() {
    let mut driver = CutList(mock(), 0);
    let result = step(&mut driver, &mut policy(Mode::Act), click_send);
    assert!(matches!(result, Err(StepError::Unknown)), "{result:?}");
}

#[test]
fn a_step_runs_on_the_observation_the_caller_holds() {
    let mut driver = mock();
    let seen = driver.observe(&scope()).unwrap();
    let proposal = type_to(&seen);
    let result = step_on(&mut driver, &mut policy(Mode::Act), &seen, proposal);
    assert!(matches!(result, Ok(StepResult::Verified)), "{result:?}");
}

#[test]
fn a_held_observation_that_was_replaced_is_refused() {
    let mut driver = mock();
    let old = driver.observe(&scope()).unwrap();
    driver.observe(&scope()).unwrap();
    let proposal = click_send(&old);
    let result = step_on(&mut driver, &mut policy(Mode::Act), &old, proposal);
    assert!(
        matches!(
            result,
            Err(StepError::Driver(DriverError::Rejected(Reject::Stale)))
        ),
        "{result:?}"
    );
    assert!(driver.performed.is_empty());
}
