//! Risk table and mode rules.

use std::time::Duration;

use contract::*;
use policy::*;

struct Answer(Approval, u32);
impl Approver for Answer {
    fn ask(&mut self, _: &Action) -> Approval {
        self.1 += 1;
        self.0
    }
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

fn click(seen: &Observation) -> Action {
    Action {
        action_id: ActionId(1),
        task_id: TaskId(1),
        window: seen.window.clone(),
        observation_id: seen.id,
        kind: ActionKind::Click,
        target: Target {
            id: ElementId(1),
            role: seen.elements[0].role,
            name: seen.elements[0].name.clone(),
        },
        risk: RiskClass::ReadOnly,
        timeout: Duration::from_secs(5),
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
    assert_eq!(classify(&ActionKind::Click, Unknown), RiskClass::External);
    assert_eq!(
        classify(&press(Key::Tab, false, false), Unknown),
        RiskClass::External
    );
}

#[test]
fn send_in_any_language_asks_even_if_caller_says_read_only() {
    for name in ["Send", "Senden", "भेजें"] {
        let seen = screen(Role::Button, name, false);
        let mut user = Answer(Approval::Yes, 0);
        let out = authorize(click(&seen), &seen, &scope(), Mode::Act, &mut user).unwrap();
        let Outcome::Run(approved) = out else {
            panic!("{out:?}")
        };
        assert_eq!(approved.action().risk, RiskClass::External);
        assert_eq!(user.1, 1);
    }
}

#[test]
fn no_answer_and_timeout_deny() {
    let seen = screen(Role::Button, "Send", false);
    for answer in [Approval::No, Approval::TimedOut] {
        let out = authorize(
            click(&seen),
            &seen,
            &scope(),
            Mode::Act,
            &mut Answer(answer, 0),
        );
        assert!(matches!(out, Ok(Outcome::Denied(a)) if a == answer));
    }
}

#[test]
fn default_mode_and_guide_never_approve() {
    let seen = screen(Role::Button, "Send", false);
    let mut user = Answer(Approval::Yes, 0);
    let dry = authorize(click(&seen), &seen, &scope(), Mode::default(), &mut user);
    assert!(matches!(dry, Ok(Outcome::ShowPlan(_))));
    let guide = authorize(click(&seen), &seen, &scope(), Mode::Guide, &mut user);
    assert!(matches!(guide, Ok(Outcome::Highlight(_))));
    assert_eq!(user.1, 0);
}

#[test]
fn review_asks_for_navigation_and_act_does_not() {
    let seen = screen(Role::Tab, "Sent", false);
    let mut user = Answer(Approval::Yes, 0);
    authorize(click(&seen), &seen, &scope(), Mode::Act, &mut user).unwrap();
    assert_eq!(user.1, 0);
    authorize(click(&seen), &seen, &scope(), Mode::Review, &mut user).unwrap();
    assert_eq!(user.1, 1);
}

#[test]
fn act_asks_before_a_reversible_edit() {
    let seen = screen(Role::CheckBox, "Subscribe", false);
    let mut user = Answer(Approval::Yes, 0);
    authorize(click(&seen), &seen, &scope(), Mode::Act, &mut user).unwrap();
    assert_eq!(user.1, 1);
}

#[test]
fn a_key_press_needs_the_focused_element() {
    let mut seen = screen(Role::TextField, "To", false);
    seen.elements[0].focused = false;
    let mut action = click(&seen);
    action.kind = press(Key::Tab, false, false);
    let mut user = Answer(Approval::Yes, 0);
    let out = authorize(action, &seen, &scope(), Mode::Act, &mut user);
    assert_eq!(out.unwrap_err(), Reject::NotFocused);
}

#[test]
fn bad_requests_are_refused() {
    let seen = screen(Role::Button, "Send", false);
    let refuse = |action: Action, seen: &Observation, scope: &AppScope| {
        authorize(
            action,
            seen,
            scope,
            Mode::Act,
            &mut Answer(Approval::Yes, 0),
        )
        .unwrap_err()
    };
    let good = click(&seen);
    let mut a = good.clone();
    a.observation_id = ObservationId(6);
    assert_eq!(refuse(a, &seen, &scope()), Reject::Stale);
    let mut a = good.clone();
    a.window.handle = 9;
    assert_eq!(refuse(a, &seen, &scope()), Reject::WindowChanged);
    let mut a = good.clone();
    a.target.id = ElementId(2);
    assert_eq!(refuse(a, &seen, &scope()), Reject::UnknownElement);
    let mut a = good.clone();
    a.target.name = "Cancel".into();
    assert_eq!(refuse(a, &seen, &scope()), Reject::TargetMismatch);
    let mut a = good.clone();
    a.timeout = Duration::ZERO;
    assert_eq!(refuse(a, &seen, &scope()), Reject::Malformed);
    let mut a = good.clone();
    a.kind = ActionKind::TypeText(String::new());
    assert_eq!(refuse(a, &seen, &scope()), Reject::Malformed);
    assert_eq!(
        refuse(good, &seen, &AppScope::default()),
        Reject::OutOfScope
    );
    let secret = screen(Role::TextField, "Password", true);
    assert_eq!(
        refuse(click(&secret), &secret, &scope()),
        Reject::SecretField
    );
}
