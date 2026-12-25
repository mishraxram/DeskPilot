//! User per-app words that raise an action to HighImpact.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use contract::*;
use policy::*;

const TIMEOUT: Duration = Duration::from_secs(5);

struct Answer(Approval, Rc<Cell<u32>>);
impl Approver for Answer {
    fn ask(&mut self, _: &Action) -> Approval {
        self.1.set(self.1.get() + 1);
        self.0
    }
    fn ask_switch(&mut self, _: &str, _: Duration) -> Approval {
        self.0
    }
}

fn screen(app: &str, role: Role, name: &str) -> Observation {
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
            app: app.into(),
            pid: 1,
            handle: 2,
            title: "Window".into(),
        },
        elements: vec![element],
        truncated: false,
    }
}

fn target(seen: &Observation) -> Target {
    Target {
        id: seen.elements[0].id,
        role: seen.elements[0].role,
        name: seen.elements[0].name.clone(),
    }
}

fn click(seen: &Observation) -> Proposal {
    Proposal {
        window: seen.window.clone(),
        observation_id: seen.id,
        kind: ActionKind::Click,
        target: target(seen),
        expect: Expectation::Present(Role::Button, "OK".into()),
    }
}

fn type_text(seen: &Observation, text: &str) -> Proposal {
    Proposal {
        window: seen.window.clone(),
        observation_id: seen.id,
        kind: ActionKind::TypeText(text.into()),
        target: target(seen),
        expect: Expectation::TargetValue(text.into()),
    }
}

fn press_tab(seen: &Observation) -> Proposal {
    Proposal {
        window: seen.window.clone(),
        observation_id: seen.id,
        kind: ActionKind::PressKey {
            key: Key::Tab,
            ctrl: false,
            alt: false,
            shift: false,
        },
        target: target(seen),
        expect: Expectation::Present(Role::Button, "OK".into()),
    }
}

fn risk_rules(words: &[(&str, &str)]) -> RiskRules {
    let mut rules = RiskRules::default();
    for (app, word) in words {
        rules.add(app, word);
    }
    rules
}

fn policy(
    mode: Mode,
    apps: &[&str],
    rules: RiskRules,
    answer: Approval,
) -> (Policy, Rc<Cell<u32>>) {
    let asked = Rc::new(Cell::new(0));
    let scope = AppScope {
        apps: apps.iter().map(|app| (*app).to_owned()).collect(),
    };
    let user = Box::new(Answer(answer, asked.clone()));
    let policy = Policy::new(mode, scope, user, TaskId(1), TIMEOUT).with_rules(rules);
    (policy, asked)
}

fn run(policy: &mut Policy, proposal: Proposal, seen: &Observation) -> Action {
    match policy.authorize(proposal, seen).unwrap() {
        Outcome::Run(approved) => approved.action().clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_rule_raises_low_risk_actions_and_asks_in_act() {
    let rules = risk_rules(&[("mail", "  Delete "), ("mail", "Pay")]);
    let clicks = [
        (Role::Tab, "Delete"),
        (Role::Tab, "delete file"),
        (Role::CheckBox, "Pay now"),
        (Role::Button, "Delete all"),
    ];
    for (role, name) in clicks {
        let seen = screen("mail", role, name);
        let (mut p, asked) = policy(Mode::Act, &["mail"], rules.clone(), Approval::Yes);
        let action = run(&mut p, click(&seen), &seen);
        assert_eq!(action.risk, RiskClass::HighImpact, "{role:?} {name}");
        assert_eq!(asked.get(), 1, "{role:?} {name}");
    }

    let seen = screen("mail", Role::TextField, "Delete reason");
    let (mut p, asked) = policy(Mode::Act, &["mail"], rules.clone(), Approval::Yes);
    let action = run(&mut p, type_text(&seen, "x"), &seen);
    assert_eq!(action.risk, RiskClass::HighImpact);
    let action = run(&mut p, press_tab(&seen), &seen);
    assert_eq!(action.risk, RiskClass::HighImpact);
    assert_eq!(asked.get(), 2);
}

#[test]
fn a_rule_is_per_app_and_cannot_lower_risk() {
    let rules = risk_rules(&[("mail", "delete"), ("notes.exe", "Archive")]);
    let seen = screen("mail", Role::Tab, "Delete");
    let (mut other, asked) = policy(
        Mode::Act,
        &["mail", "notes.exe"],
        rules.clone(),
        Approval::Yes,
    );
    let notes = screen("notes.exe", Role::Tab, "Delete");
    let action = run(&mut other, click(&notes), &notes);
    assert_eq!(action.risk, RiskClass::Navigation);
    assert_eq!(asked.get(), 0);

    // Notes' own rule applies to its own app.
    let archived = screen("notes.exe", Role::Tab, "Archive");
    let action = run(&mut other, click(&archived), &archived);
    assert_eq!(action.risk, RiskClass::HighImpact);
    assert_eq!(asked.get(), 1);

    // A denied prompt still counts, and the base External role is raised, not lowered.
    let (mut p, asked) = policy(Mode::Act, &["mail"], rules, Approval::No);
    assert!(matches!(
        p.authorize(click(&seen), &seen).unwrap(),
        Outcome::Denied(Approval::No)
    ));
    assert_eq!(asked.get(), 1);

    let button = screen("mail", Role::Button, "Delete");
    let (mut p, asked) = policy(
        Mode::Act,
        &["mail"],
        risk_rules(&[("mail", "Delete")]),
        Approval::Yes,
    );
    let action = run(&mut p, click(&button), &button);
    assert_eq!(action.risk, RiskClass::HighImpact);
    assert_eq!(asked.get(), 1);
}

#[test]
fn rule_app_names_ignore_case_and_exe_and_blank_words_do_nothing() {
    let rules = risk_rules(&[("Mail.EXE", "Send"), ("mail", "   "), ("", "Delete")]);
    let seen = screen("mail.exe", Role::Tab, "Send now");
    let (mut p, asked) = policy(Mode::Act, &["mail.exe"], rules, Approval::Yes);
    let action = run(&mut p, click(&seen), &seen);
    assert_eq!(action.risk, RiskClass::HighImpact);
    assert_eq!(asked.get(), 1);

    let rules = risk_rules(&[("mail", "   "), ("", "Delete")]);
    let seen = screen("mail", Role::Tab, "Delete");
    let (mut p, asked) = policy(Mode::Act, &["mail"], rules, Approval::Yes);
    let action = run(&mut p, click(&seen), &seen);
    assert_eq!(action.risk, RiskClass::Navigation);
    assert_eq!(asked.get(), 0);
}

#[test]
fn rules_show_up_in_review_and_dry_run_plans() {
    let rules = risk_rules(&[("mail", "Delete")]);
    let seen = screen("mail", Role::Tab, "Delete");
    for (mode, questions) in [(Mode::Review, 1), (Mode::DryRun, 0), (Mode::Guide, 0)] {
        let (mut p, asked) = policy(mode, &["mail"], rules.clone(), Approval::Yes);
        let out = p.authorize(click(&seen), &seen).unwrap();
        let risk = match out {
            Outcome::Run(approved) => approved.action().risk,
            Outcome::Highlight(action) | Outcome::ShowPlan(action) => action.risk,
            Outcome::Denied(_) => panic!("denied in {mode:?}"),
        };
        assert_eq!(risk, RiskClass::HighImpact, "{mode:?}");
        assert_eq!(asked.get(), questions, "{mode:?}");
    }
}
