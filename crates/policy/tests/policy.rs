//! Risk table and mode rules.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use contract::*;
use policy::*;

struct Answer(Approval, Rc<Cell<u32>>);
impl Approver for Answer {
    fn ask(&mut self, _: &Action) -> Approval {
        self.1.set(self.1.get() + 1);
        self.0
    }
}

const TIMEOUT: Duration = Duration::from_secs(5);

/// A policy for app "mail" and a count of the questions it asked.
fn policy(mode: Mode, answer: Approval) -> (Policy, Rc<Cell<u32>>) {
    let asked = Rc::new(Cell::new(0));
    let user = Box::new(Answer(answer, asked.clone()));
    (Policy::new(mode, scope(), user, TaskId(1), TIMEOUT), asked)
}

fn window() -> WindowId {
    WindowId {
        app: "mail".into(),
        pid: 1,
        handle: 2,
        title: "Inbox".into(),
    }
}

fn screen(role: Role, name: &str, secret: bool) -> Observation {
    let element = Element {
        id: ElementId(1),
        role,
        name: name.into(),
        value: None,
        path: vec![],
        bounds: None,
        secret,
        enabled: true,
        focused: true,
    };
    Observation {
        id: ObservationId(7),
        window: window(),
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
            id: ElementId(1),
            role: seen.elements[0].role,
            name: seen.elements[0].name.clone(),
        },
        expect: Expectation::Present(Role::Button, "OK".into()),
    }
}

fn scope() -> AppScope {
    AppScope {
        apps: vec!["mail".into()],
    }
}

fn press(key: Key, ctrl: bool, shift: bool) -> ActionKind {
    ActionKind::PressKey {
        key,
        ctrl,
        alt: false,
        shift,
    }
}

#[test]
fn only_listed_cases_are_low_risk() {
    use Role::*;
    for key in [Key::Tab, Key::Escape, Key::Arrow] {
        assert_eq!(
            classify(&press(key, false, false), TextField),
            RiskClass::Navigation
        );
    }
    assert_eq!(
        classify(&press(Key::Tab, false, true), TextField),
        RiskClass::Navigation
    );
    for kind in [
        press(Key::Enter, false, false),
        press(Key::Delete, false, false),
        press(Key::Tab, true, false),
        press(Key::Arrow, false, true),
        press(Key::Char('a'), false, false),
        ActionKind::TypeText("hi\n".into()),
        ActionKind::TypeText("hi\u{2028}".into()),
    ] {
        assert_eq!(classify(&kind, TextField), RiskClass::External, "{kind:?}");
    }
    assert_eq!(
        classify(&ActionKind::TypeText("hi".into()), TextField),
        RiskClass::ReversibleEdit
    );
    for role in [Unknown, Text] {
        for kind in [
            ActionKind::Click,
            ActionKind::TypeText("hi".into()),
            press(Key::Tab, false, false),
        ] {
            assert_eq!(classify(&kind, role), RiskClass::External, "{kind:?}");
        }
    }
}

#[test]
fn send_in_any_language_asks() {
    for name in ["Send", "Senden", "भेजें"] {
        let seen = screen(Role::Button, name, false);
        let (mut policy, asked) = policy(Mode::Act, Approval::Yes);
        let out = policy.authorize(click(&seen), &seen).unwrap();
        let Outcome::Run(approved) = out else {
            panic!("{out:?}")
        };
        assert_eq!(approved.action().risk, RiskClass::External);
        assert_eq!(asked.get(), 1);
    }
}

#[test]
fn the_policy_stamps_task_timeout_and_unique_rising_ids() {
    let seen = screen(Role::Tab, "Sent", false);
    let mut ids = vec![];
    // Two policies: a driver remembers ids across tasks.
    for _ in 0..2 {
        let (mut policy, _) = policy(Mode::Act, Approval::Yes);
        for _ in 0..2 {
            let out = policy.authorize(click(&seen), &seen).unwrap();
            let Outcome::Run(approved) = out else {
                panic!("{out:?}")
            };
            assert_eq!(approved.action().task_id, TaskId(1));
            assert_eq!(approved.action().timeout, TIMEOUT);
            ids.push(approved.action().action_id.0);
        }
    }
    assert!(ids.windows(2).all(|w| w[0] < w[1]), "{ids:?}");
}

#[test]
fn no_answer_and_timeout_deny() {
    let seen = screen(Role::Button, "Send", false);
    for answer in [Approval::No, Approval::TimedOut, Approval::Stopped] {
        let out = policy(Mode::Act, answer).0.authorize(click(&seen), &seen);
        assert!(matches!(out, Ok(Outcome::Denied(a)) if a == answer));
    }
}

#[test]
fn default_mode_and_guide_never_approve() {
    let seen = screen(Role::Button, "Send", false);
    let (mut dry, asked_dry) = policy(Mode::default(), Approval::Yes);
    let out = dry.authorize(click(&seen), &seen);
    assert!(matches!(out, Ok(Outcome::ShowPlan(_))));
    let (mut guide, asked_guide) = policy(Mode::Guide, Approval::Yes);
    let out = guide.authorize(click(&seen), &seen);
    assert!(matches!(out, Ok(Outcome::Highlight(_))));
    assert_eq!(asked_dry.get() + asked_guide.get(), 0);
}

#[test]
fn review_asks_for_navigation_and_act_does_not() {
    for (role, name) in [(Role::Tab, "Sent"), (Role::Menu, "File")] {
        let seen = screen(role, name, false);
        for (mode, questions) in [(Mode::Act, 0), (Mode::Review, 1)] {
            let (mut policy, asked) = policy(mode, Approval::Yes);
            let out = policy.authorize(click(&seen), &seen).unwrap();
            let Outcome::Run(approved) = out else {
                panic!("{out:?}")
            };
            assert_eq!(approved.action().risk, RiskClass::Navigation, "{role:?}");
            assert_eq!(asked.get(), questions, "{role:?} {mode:?}");
        }
    }
}

#[test]
fn menu_items_always_ask_and_menu_swap_is_rejected() {
    for name in ["File", "Send", "Senden", "भेजें"] {
        let seen = screen(Role::MenuItem, name, false);
        for mode in [Mode::Act, Mode::Review] {
            let (mut policy, asked) = policy(mode, Approval::Yes);
            let out = policy.authorize(click(&seen), &seen).unwrap();
            let Outcome::Run(approved) = out else {
                panic!("{out:?}")
            };
            assert_eq!(approved.action().risk, RiskClass::External, "{name}");
            assert_eq!(asked.get(), 1, "{name} {mode:?}");
        }
    }
    assert_eq!(
        classify(&ActionKind::TypeText("hi".into()), Role::Menu),
        RiskClass::External
    );
    assert_eq!(
        classify(&press(Key::Enter, false, false), Role::Menu),
        RiskClass::External
    );
    let seen = screen(Role::MenuItem, "Delete", false);
    let mut forged = click(&seen);
    forged.target.role = Role::Menu;
    let err = policy(Mode::Act, Approval::Yes)
        .0
        .authorize(forged, &seen)
        .unwrap_err();
    assert_eq!(err, Reject::TargetMismatch);
}

#[test]
fn act_asks_before_a_reversible_edit() {
    let seen = screen(Role::CheckBox, "Subscribe", false);
    let (mut policy, asked) = policy(Mode::Act, Approval::Yes);
    policy.authorize(click(&seen), &seen).unwrap();
    assert_eq!(asked.get(), 1);
}

#[test]
fn a_key_press_needs_the_focused_element() {
    let mut seen = screen(Role::TextField, "To", false);
    seen.elements[0].focused = false;
    let mut proposal = click(&seen);
    proposal.kind = press(Key::Tab, false, false);
    let out = policy(Mode::Act, Approval::Yes)
        .0
        .authorize(proposal, &seen);
    assert_eq!(out.unwrap_err(), Reject::NotFocused);
}

#[test]
fn bad_requests_are_refused() {
    let seen = screen(Role::Button, "Send", false);
    let refuse = |proposal: Proposal, seen: &Observation| {
        policy(Mode::Act, Approval::Yes)
            .0
            .authorize(proposal, seen)
            .unwrap_err()
    };
    let good = click(&seen);
    let mut p = good.clone();
    p.observation_id = ObservationId(6);
    assert_eq!(refuse(p, &seen), Reject::Stale);
    let mut p = good.clone();
    p.window.handle = 9;
    assert_eq!(refuse(p, &seen), Reject::WindowChanged);
    let mut p = good.clone();
    p.target.id = ElementId(2);
    assert_eq!(refuse(p, &seen), Reject::UnknownElement);
    let mut p = good.clone();
    p.target.name = "Cancel".into();
    assert_eq!(refuse(p, &seen), Reject::TargetMismatch);
    let mut p = good.clone();
    p.kind = ActionKind::TypeText(String::new());
    assert_eq!(refuse(p, &seen), Reject::Malformed);
    let secret = screen(Role::TextField, "Password", true);
    assert_eq!(refuse(click(&secret), &secret), Reject::SecretField);
    let text = screen(Role::Text, "Saved", false);
    assert_eq!(refuse(click(&text), &text), Reject::Malformed);
}

#[test]
fn a_zero_timeout_or_an_empty_scope_refuses_everything() {
    let seen = screen(Role::Button, "Send", false);
    let yes = || Box::new(Answer(Approval::Yes, Rc::default()));
    let mut no_time = Policy::new(Mode::Act, scope(), yes(), TaskId(1), Duration::ZERO);
    let out = no_time.authorize(click(&seen), &seen);
    assert_eq!(out.unwrap_err(), Reject::Malformed);
    let none = AppScope::default();
    let mut no_apps = Policy::new(Mode::Act, none, yes(), TaskId(1), TIMEOUT);
    let out = no_apps.authorize(click(&seen), &seen);
    assert_eq!(out.unwrap_err(), Reject::OutOfScope);
}
