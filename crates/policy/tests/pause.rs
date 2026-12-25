//! Pause on user input: once the user takes over, Act asks until they approve.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use contract::*;
use policy::*;

const TIMEOUT: Duration = Duration::from_secs(5);

struct Answer {
    answer: Approval,
    asked: Rc<Cell<u32>>,
    safety: Option<Safety>,
}

impl Approver for Answer {
    fn ask(&mut self, _: &Action) -> Approval {
        self.asked.set(self.asked.get() + 1);
        if let Some(safety) = &self.safety {
            // The policy keeps the prompt open while it waits for the answer.
            assert!(safety.in_prompt());
            safety.user_input();
            assert!(!safety.is_paused());
        }
        self.answer
    }
    fn ask_switch(&mut self, _: &str, _: Duration) -> Approval {
        self.asked.set(self.asked.get() + 1);
        if let Some(safety) = &self.safety {
            assert!(safety.in_prompt());
            safety.user_input();
            assert!(!safety.is_paused());
        }
        self.answer
    }
}

fn policy(mode: Mode, answer: Approval) -> (Policy, Rc<Cell<u32>>, Safety) {
    let asked = Rc::new(Cell::new(0));
    let safety = Safety::default();
    let user = Box::new(Answer {
        answer,
        asked: asked.clone(),
        safety: None,
    });
    let scope = AppScope {
        apps: vec!["mail".into()],
    };
    let policy = Policy::new(mode, scope, user, TaskId(1), TIMEOUT).guarded(safety.clone());
    (policy, asked, safety)
}

fn screen(role: Role, name: &str) -> Observation {
    let element = Element {
        id: ElementId(1),
        role,
        name: name.into(),
        value: None,
        path: vec![],
        bounds: None,
        secret: false,
        enabled: true,
        focused: true,
    };
    Observation {
        id: ObservationId(7),
        window: WindowId {
            app: "mail".into(),
            pid: 1,
            handle: 2,
            title: "Inbox".into(),
        },
        elements: vec![element],
        truncated: false,
    }
}

fn click(seen: &Observation) -> Proposal {
    Proposal {
        window: seen.window.clone(),
        observation_id: seen.id,
        kind: ActionKind::Click,
        target: Target {
            id: seen.elements[0].id,
            role: seen.elements[0].role,
            name: seen.elements[0].name.clone(),
        },
        expect: Expectation::Present(Role::Button, "OK".into()),
    }
}

#[test]
fn input_pauses_act_navigation_until_an_approval() {
    let seen = screen(Role::Tab, "Inbox");
    let (mut p, asked, safety) = policy(Mode::Act, Approval::Yes);
    let out = p.authorize(click(&seen), &seen).unwrap();
    assert!(matches!(out, Outcome::Run(_)), "{out:?}");
    assert_eq!(asked.get(), 0);

    safety.user_input();
    assert!(safety.is_paused());
    let out = p.authorize(click(&seen), &seen).unwrap();
    assert!(matches!(out, Outcome::Run(_)), "{out:?}");
    assert_eq!(asked.get(), 1);
    assert!(!safety.is_paused());

    let out = p.authorize(click(&seen), &seen).unwrap();
    assert!(matches!(out, Outcome::Run(_)), "{out:?}");
    assert_eq!(asked.get(), 1);
}

#[test]
fn a_denial_keeps_the_pause() {
    let seen = screen(Role::Tab, "Inbox");
    let (mut p, asked, safety) = policy(Mode::Act, Approval::No);
    safety.user_input();
    for _ in 0..2 {
        let out = p.authorize(click(&seen), &seen).unwrap();
        assert!(matches!(out, Outcome::Denied(Approval::No)), "{out:?}");
        assert!(safety.is_paused());
    }
    assert_eq!(asked.get(), 2);
}

#[test]
fn pause_forces_a_switch_to_ask() {
    let (mut p, asked, safety) = policy(Mode::Act, Approval::Yes);
    assert!(matches!(
        p.authorize_switch("mail").unwrap(),
        SwitchOutcome::Run(_)
    ));
    assert_eq!(asked.get(), 0);

    safety.user_input();
    assert!(matches!(
        p.authorize_switch("mail").unwrap(),
        SwitchOutcome::Run(_)
    ));
    assert_eq!(asked.get(), 1);
    assert!(!safety.is_paused());

    assert!(matches!(
        p.authorize_switch("mail").unwrap(),
        SwitchOutcome::Run(_)
    ));
    assert_eq!(asked.get(), 1);
}

#[test]
fn input_while_a_prompt_is_open_does_not_pause() {
    let seen = screen(Role::Button, "Send");
    let asked = Rc::new(Cell::new(0));
    let safety = Safety::default();
    let user = Box::new(Answer {
        answer: Approval::Yes,
        asked: asked.clone(),
        safety: Some(safety.clone()),
    });
    let scope = AppScope {
        apps: vec!["mail".into()],
    };
    let mut p = Policy::new(Mode::Review, scope, user, TaskId(1), TIMEOUT).guarded(safety.clone());
    let out = p.authorize(click(&seen), &seen).unwrap();
    let Outcome::Run(approved) = out else {
        panic!("{out:?}");
    };
    assert_eq!(asked.get(), 1);
    assert_eq!(safety.inputs(), 1);
    assert!(!safety.is_paused());
    assert!(!safety.in_prompt());
    // The answer's input was counted, but the policy took its snapshot after it.
    assert!(approved.check_interrupt().is_ok());

    // A switch asks the same way.
    let out = p.authorize_switch("mail").unwrap();
    assert!(matches!(out, SwitchOutcome::Run(_)), "{out:?}");
    assert_eq!(asked.get(), 2);
    assert_eq!(safety.inputs(), 2);
    assert!(!safety.is_paused());
    assert!(!safety.in_prompt());
}

#[test]
fn a_no_typed_at_the_prompt_does_not_pause_later_steps() {
    let button = screen(Role::Button, "Send");
    let asked = Rc::new(Cell::new(0));
    let safety = Safety::default();
    let user = Box::new(Answer {
        answer: Approval::No,
        asked: asked.clone(),
        safety: Some(safety.clone()),
    });
    let scope = AppScope {
        apps: vec!["mail".into()],
    };
    let mut p = Policy::new(Mode::Act, scope, user, TaskId(1), TIMEOUT).guarded(safety.clone());
    // An external click asks in Act even while not paused.
    let out = p.authorize(click(&button), &button).unwrap();
    assert!(matches!(out, Outcome::Denied(Approval::No)), "{out:?}");
    assert_eq!(asked.get(), 1);
    assert_eq!(safety.inputs(), 1);
    assert!(!safety.is_paused());
    assert!(!safety.in_prompt());

    // So the next navigation step still runs without asking.
    let tab = screen(Role::Tab, "Inbox");
    let out = p.authorize(click(&tab), &tab).unwrap();
    assert!(matches!(out, Outcome::Run(_)), "{out:?}");
    assert_eq!(asked.get(), 1);
}

#[test]
fn input_after_approval_refuses_the_action_and_pauses_the_next() {
    let seen = screen(Role::Tab, "Inbox");
    let (mut p, asked, safety) = policy(Mode::Act, Approval::Yes);
    let out = p.authorize(click(&seen), &seen).unwrap();
    let Outcome::Run(approved) = out else {
        panic!("{out:?}");
    };
    safety.user_input();
    assert_eq!(approved.check_interrupt().unwrap_err(), Reject::UserInput);
    assert!(safety.is_paused());

    let out = p.authorize(click(&seen), &seen).unwrap();
    assert!(matches!(out, Outcome::Run(_)), "{out:?}");
    assert_eq!(asked.get(), 1);
    assert!(!safety.is_paused());
}
