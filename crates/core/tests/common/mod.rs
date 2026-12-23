//! Fake screen and actions shared by the loop tests.
// Each test file builds on its own and uses only some of these.
#![allow(dead_code)]

use std::time::Duration;

use contract::*;
use driver_mock::MockDriver;
use policy::*;

pub struct Yes;
impl Approver for Yes {
    fn ask(&mut self, _: &Action) -> Approval {
        Approval::Yes
    }
    fn ask_switch(&mut self, _: &str, _: Duration) -> Approval {
        Approval::Yes
    }
}

pub fn element(id: u32, role: Role, name: &str) -> Element {
    Element {
        id: ElementId(id),
        role,
        name: name.into(),
        value: None,
        path: vec![],
        bounds: None,
        secret: false,
        enabled: true,
        focused: false,
    }
}

pub fn mock() -> MockDriver {
    let window = WindowId {
        app: "mail".into(),
        pid: 1,
        handle: 2,
        title: "Compose".into(),
    };
    MockDriver::new(
        window,
        vec![
            element(1, Role::TextField, "To"),
            element(2, Role::Button, "Send"),
        ],
    )
}

pub fn scope() -> AppScope {
    AppScope {
        apps: vec!["mail".into()],
    }
}

/// A policy for app "mail" whose user always says yes.
pub fn policy(mode: Mode) -> Policy {
    let timeout = Duration::from_secs(5);
    Policy::new(mode, scope(), Box::new(Yes), TaskId(1), timeout)
}

/// Approve a proposal that must be allowed to run.
pub fn approve(policy: &mut Policy, seen: &Observation, proposal: Proposal) -> ApprovedAction {
    let out = policy.authorize(proposal, seen).unwrap();
    let Outcome::Run(approved) = out else {
        panic!("{out:?}")
    };
    approved
}

pub fn action(seen: &Observation, index: usize, kind: ActionKind, expect: Expectation) -> Proposal {
    let target = &seen.elements[index];
    Proposal {
        window: seen.window.clone(),
        observation_id: seen.id,
        kind,
        target: Target {
            id: target.id,
            role: target.role,
            name: target.name.clone(),
        },
        expect,
    }
}

pub fn type_to(seen: &Observation) -> Proposal {
    let text = "a@b.c".to_string();
    action(
        seen,
        0,
        ActionKind::TypeText(text.clone()),
        Expectation::TargetValue(text),
    )
}

pub fn click_send(seen: &Observation) -> Proposal {
    action(
        seen,
        1,
        ActionKind::Click,
        Expectation::Present(Role::Unknown, "Sent".into()),
    )
}
