//! Kill switch and pause, from the policy through to a driver.

use std::time::Duration;

use contract::*;
use driver_mock::MockDriver;
use policy::*;

/// Says yes, and runs `during` while the question is open.
struct Yes(Safety, fn(&Safety));
impl Approver for Yes {
    fn ask(&mut self, _: &Action) -> Approval {
        (self.1)(&self.0);
        Approval::Yes
    }
    fn ask_switch(&mut self, _: &str, _: Duration) -> Approval {
        Approval::Yes
    }
}

fn setup(mode: Mode, during: fn(&Safety)) -> (MockDriver, Policy, Safety) {
    let window = WindowId {
        app: "mail".into(),
        pid: 1,
        handle: 2,
        title: "Inbox".into(),
    };
    let field = Element {
        id: ElementId(1),
        role: Role::TextField,
        name: "Note".into(),
        value: None,
        path: vec![],
        bounds: None,
        secret: false,
        enabled: true,
        focused: true,
    };
    let safety = Safety::default();
    let scope = AppScope {
        apps: vec!["mail".into()],
    };
    let user = Box::new(Yes(safety.clone(), during));
    let policy =
        Policy::new(mode, scope, user, TaskId(1), Duration::from_secs(5)).guarded(safety.clone());
    (MockDriver::new(window, vec![field]), policy, safety)
}

/// Allow one typing step, run `after`, then hand it to the driver.
fn run(mode: Mode, during: fn(&Safety), after: fn(&Safety)) -> (Result<(), String>, usize) {
    let (mut driver, mut policy, safety) = setup(mode, during);
    let seen = driver.observe(policy.scope()).unwrap();
    let proposal = Proposal {
        window: seen.window.clone(),
        observation_id: seen.id,
        kind: ActionKind::TypeText("hi".into()),
        target: Target {
            id: ElementId(1),
            role: Role::TextField,
            name: "Note".into(),
        },
        expect: Expectation::TargetValue("hi".into()),
    };
    let result = match policy.authorize(proposal, &seen) {
        Ok(Outcome::Run(approved)) => {
            after(&safety);
            driver.act(&approved).map_err(|e| match e {
                DriverError::Rejected(reason) => reason.to_string(),
                other => other.to_string(),
            })
        }
        Ok(other) => Err(format!("{other:?}")),
        Err(e) => Err(e.to_string()),
    };
    (result, driver.performed.len())
}

fn nothing(_: &Safety) {}

#[test]
fn input_while_answering_is_ignored() {
    let (result, performed) = run(Mode::Review, Safety::user_input, nothing);
    assert_eq!((result, performed), (Ok(()), 1));
}

#[test]
fn input_after_approval_pauses() {
    for mode in [Mode::Review, Mode::Act] {
        // Typing is asked about in both modes.
        let (result, performed) = run(mode, nothing, Safety::user_input);
        assert_eq!(result, Err(Reject::UserInput.to_string()));
        assert_eq!(performed, 0);
    }
}

#[test]
fn stop_refuses_before_during_and_after_the_question() {
    let stopped = Err(Reject::Stopped.to_string());
    assert_eq!(
        run(Mode::Review, Safety::stop, nothing),
        (stopped.clone(), 0)
    );
    assert_eq!(
        run(Mode::Review, nothing, Safety::stop),
        (stopped.clone(), 0)
    );
    let (_, mut policy, safety) = setup(Mode::Review, |_| panic!("asked while stopped"));
    safety.stop();
    let (mut driver, _, _) = setup(Mode::Review, nothing);
    let seen = driver.observe(policy.scope()).unwrap();
    let proposal = Proposal {
        window: seen.window.clone(),
        observation_id: seen.id,
        kind: ActionKind::Click,
        target: Target {
            id: ElementId(1),
            role: Role::TextField,
            name: "Note".into(),
        },
        expect: Expectation::Present(Role::Button, "OK".into()),
    };
    assert_eq!(
        policy.authorize(proposal, &seen).err(),
        Some(Reject::Stopped)
    );
}
