//! The daemon's request handling and terminal approval, on the mock driver.

use std::collections::VecDeque;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cli::{Audited, Daemon, TerminalApprover};
use contract::*;
use driver_mock::MockDriver;
use mcp::wire::{Expect, Request, Response};
use policy::{
    Approval, ApprovedAction, ApprovedSwitch, Approver, Driver, DriverError, Mode, Outcome, Policy,
    Proposal, Safety,
};

fn element(id: u32, role: Role, name: &str) -> Element {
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

fn mock(app: &str) -> MockDriver {
    let window = WindowId {
        app: app.into(),
        pid: 1,
        handle: 2,
        title: "Untitled".into(),
    };
    MockDriver::new(window, vec![element(1, Role::TextField, "Body")])
}

/// Another window takes over between the approval and the action.
struct Switched(MockDriver);
impl Driver for Switched {
    fn observe(&mut self, scope: &AppScope) -> Result<Observation, DriverError> {
        self.0.observe(scope)
    }
    fn switch_window(&mut self, approved: &ApprovedSwitch) -> Result<Observation, DriverError> {
        self.0.switch_window(approved)
    }
    fn act(&mut self, action: &ApprovedAction) -> Result<(), DriverError> {
        self.0.window.handle = 9;
        self.0.act(action)
    }
}

#[test]
fn nothing_is_read_after_a_stop() {
    let scope = AppScope {
        apps: vec!["mousepad".into()],
    };
    let timeout = Duration::from_secs(5);
    let safety = Safety::default();
    let yes = Box::new(Always(Approval::Yes));
    let policy = Policy::new(Mode::Review, scope, yes, TaskId(1), timeout).guarded(safety.clone());
    let mut d = Daemon::new(Box::new(mock("mousepad")), policy, Vec::new());
    observe(&mut d);
    safety.stop();
    let reply = d.handle(Request::Observe {
        app: "mousepad".into(),
    });
    let Response::Error { message } = reply else {
        panic!("{reply:?}")
    };
    assert_eq!(message, Reject::Stopped.to_string());
}

#[test]
fn allowed_apps_returns_the_scope_without_reading_the_screen() {
    let scope = AppScope {
        apps: vec!["mousepad".into(), "firefox".into()],
    };
    let timeout = Duration::from_secs(5);
    let yes = Box::new(Always(Approval::Yes));
    let policy = Policy::new(Mode::Review, scope, yes, TaskId(1), timeout);
    let mut d = Daemon::new(Box::new(mock("mousepad")), policy, Vec::new());

    match d.handle(Request::AllowedApps) {
        Response::AllowedApps { apps } => {
            assert_eq!(
                apps,
                vec![String::from("mousepad"), String::from("firefox")]
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn allowed_apps_is_refused_after_a_stop() {
    let scope = AppScope {
        apps: vec!["mousepad".into()],
    };
    let timeout = Duration::from_secs(5);
    let safety = Safety::default();
    let yes = Box::new(Always(Approval::Yes));
    let policy = Policy::new(Mode::Review, scope, yes, TaskId(1), timeout).guarded(safety.clone());
    let mut d = Daemon::new(Box::new(mock("mousepad")), policy, Vec::new());
    safety.stop();

    let reply = d.handle(Request::AllowedApps);
    let Response::Error { message } = reply else {
        panic!("{reply:?}")
    };
    assert_eq!(message, Reject::Stopped.to_string());
}

#[test]
fn a_changed_window_is_rejected() {
    let scope = AppScope {
        apps: vec!["mousepad".into()],
    };
    let timeout = Duration::from_secs(5);
    let yes = Box::new(Always(Approval::Yes));
    let policy = Policy::new(Mode::Review, scope, yes, TaskId(1), timeout);
    let driver = Box::new(Switched(mock("mousepad")));
    let mut d = Daemon::new(driver, policy, Vec::new());
    let seen = observe(&mut d);
    let (state, detail) = status(d.handle(type_text(seen)));
    assert_eq!(state, "error", "{detail}");
    assert!(detail.contains("window"), "{detail}");
}

/// Answers the same thing every time.
struct Always(Approval);
impl Approver for Always {
    fn ask(&mut self, _: &Action) -> Approval {
        self.0
    }
    fn ask_switch(&mut self, _: &str, _: Duration) -> Approval {
        self.0
    }
}

fn daemon(mode: Mode, driver: MockDriver, answer: Approval) -> Daemon<Vec<u8>> {
    let scope = AppScope {
        apps: vec!["mousepad".into()],
    };
    let timeout = Duration::from_secs(5);
    let policy = Policy::new(mode, scope, Box::new(Always(answer)), TaskId(1), timeout);
    Daemon::new(Box::new(driver), policy, Vec::new())
}

fn two_apps() -> MockDriver {
    let mut driver = mock("mousepad");
    let window = WindowId {
        app: "firefox".into(),
        pid: 3,
        handle: 4,
        title: "Form".into(),
    };
    driver
        .windows
        .push((window, vec![element(1, Role::TextField, "Body")]));
    driver
}

fn switch_daemon(mode: Mode, driver: MockDriver, answer: Approval) -> Daemon<Vec<u8>> {
    let scope = AppScope {
        apps: vec!["mousepad".into(), "firefox".into()],
    };
    let timeout = Duration::from_secs(5);
    let policy = Policy::new(mode, scope, Box::new(Always(answer)), TaskId(1), timeout);
    Daemon::new(Box::new(driver), policy, Vec::new())
}

fn observe(daemon: &mut Daemon<Vec<u8>>) -> u64 {
    let reply = daemon.handle(Request::Observe {
        app: "mousepad".into(),
    });
    let Response::Screen { observation_id, .. } = reply else {
        panic!("{reply:?}")
    };
    observation_id
}

fn type_text(observation_id: u64) -> Request {
    Request::TypeText {
        observation_id,
        element_id: 1,
        text: "hello".into(),
        expect: None,
    }
}

fn status(reply: Response) -> (String, String) {
    match reply {
        Response::Step { status, detail } => (status, detail),
        Response::Error { message } => ("refused".into(), message),
        other => panic!("{other:?}"),
    }
}

fn audit(daemon: &Daemon<Vec<u8>>) -> String {
    String::from_utf8(daemon.audit_output().clone()).unwrap()
}

#[test]
fn approved_text_is_typed_verified_and_logged_without_the_text() {
    let mut d = daemon(Mode::Review, mock("mousepad"), Approval::Yes);
    let seen = observe(&mut d);
    let (state, detail) = status(d.handle(type_text(seen)));
    assert_eq!(state, "verified", "{detail}");
    let log = audit(&d);
    assert!(log.contains("verified"), "{log}");
    assert!(!log.contains("hello"), "{log}");
}

#[test]
fn dry_run_and_timeout_run_nothing() {
    for (mode, answer) in [
        (Mode::DryRun, Approval::Yes),
        (Mode::Review, Approval::TimedOut),
    ] {
        let mut d = daemon(mode, mock("mousepad"), answer);
        let seen = observe(&mut d);
        assert_eq!(status(d.handle(type_text(seen))).0, "not_run");
        // The field is still empty.
        let reply = d.handle(Request::Observe {
            app: "mousepad".into(),
        });
        let Response::Screen { elements, .. } = reply else {
            panic!("{reply:?}")
        };
        assert_eq!(elements[0].value, None);
    }
}

#[test]
fn an_old_observation_id_is_rejected() {
    let mut d = daemon(Mode::Review, mock("mousepad"), Approval::Yes);
    let old = observe(&mut d);
    let new = observe(&mut d);
    assert_ne!(old, new);
    assert_eq!(status(d.handle(type_text(old))).0, "refused");
}

#[test]
fn an_app_outside_the_scope_is_never_read() {
    let mut d = daemon(Mode::Review, mock("keepassxc"), Approval::Yes);
    for app in ["keepassxc", "mousepad"] {
        let reply = d.handle(Request::Observe { app: app.into() });
        assert!(matches!(reply, Response::Error { .. }), "{reply:?}");
    }
}

#[test]
fn an_out_of_scope_error_lists_only_apps_that_can_be_used() {
    let scope = AppScope {
        apps: vec![
            "mousepad".into(),
            "xterm".into(),
            "keepassxc".into(),
            "wireshark".into(),
        ],
    };
    let approver = Box::new(Always(Approval::Yes));
    let timeout = Duration::from_secs(5);
    let policy = Policy::new(Mode::Review, scope, approver, TaskId(1), timeout);
    let mut d = Daemon::new(Box::new(mock("mousepad")), policy, Vec::new());
    for app in ["keepassxc", "wireshark"] {
        let reply = d.handle(Request::Observe { app: app.into() });
        let Response::Error { message } = reply else {
            panic!("{reply:?}");
        };
        assert_eq!(message, "app is out of scope; allowed apps: mousepad");
    }
    let reply = d.handle(Request::Observe {
        app: "firefox".into(),
    });
    let Response::Error { message } = reply else {
        panic!("{reply:?}");
    };
    assert_eq!(message, "app is out of scope; allowed apps: mousepad");
}

#[test]
fn press_key_needs_a_focused_element() {
    let mut d = daemon(Mode::Review, mock("mousepad"), Approval::Yes);
    let observation_id = observe(&mut d);
    let reply = d.handle(Request::PressKey {
        observation_id,
        key: "enter".into(),
        ctrl: false,
        alt: false,
        shift: false,
        expect: Expect::TargetValue("x".into()),
    });
    assert_eq!(status(reply).0, "refused");
}

#[test]
fn expect_can_match_page_text() {
    let window = WindowId {
        app: "mousepad".into(),
        pid: 1,
        handle: 2,
        title: "Form".into(),
    };
    let mut driver = MockDriver::new(window, vec![element(0, Role::Button, "Submit")]);
    driver.on_click = vec![element(1, Role::Text, "Saved")];
    let mut d = daemon(Mode::Review, driver, Approval::Yes);
    let observation_id = observe(&mut d);
    let reply = d.handle(Request::ClickElement {
        observation_id,
        element_id: 0,
        expect: Expect::Present {
            role: "Text".into(),
            name: "Saved".into(),
        },
    });
    assert_eq!(status(reply).0, "verified");
}

/// An action as the policy would hand it to the approver.
fn action(timeout: Duration) -> Action {
    Action {
        action_id: ActionId(1),
        task_id: TaskId(1),
        window: WindowId {
            app: "mousepad".into(),
            pid: 1,
            handle: 2,
            title: "Untitled".into(),
        },
        observation_id: ObservationId(1),
        kind: ActionKind::TypeText("a\nyes".into()),
        target: Target {
            id: ElementId(1),
            role: Role::TextField,
            name: "Body".into(),
        },
        risk: RiskClass::ReversibleEdit,
        timeout,
        expect: Expectation::TargetValue("a\nyes".into()),
    }
}

/// Ask after typing `early`, then answer with `late` once the prompt is up.
fn ask(early: &[&str], late: Option<&'static str>) -> Approval {
    ask_then(early, late, false)
}

/// Like `ask`; with `esc_esc` the stop is raised while the prompt is up.
fn ask_then(early: &[&str], late: Option<&'static str>, esc_esc: bool) -> Approval {
    let safety = Safety::default();
    let (send, lines) = mpsc::channel();
    for line in early {
        send.send(line.to_string()).unwrap();
    }
    let screen = Screen {
        send: send.clone(),
        late,
        esc_esc: esc_esc.then(|| safety.clone()),
    };
    let mut approver = TerminalApprover::new(lines, screen, safety);
    approver.ask(&action(Duration::from_millis(50)))
}

#[test]
fn a_stop_before_the_prompt_waits_for_nothing() {
    let safety = Safety::default();
    safety.stop();
    let (_send, lines) = mpsc::channel();
    let mut approver = TerminalApprover::new(lines, Vec::new(), safety);
    let start = std::time::Instant::now();
    let answer = approver.ask(&action(Duration::from_secs(10)));
    assert_eq!(answer, Approval::Stopped);
    assert!(start.elapsed() < Duration::from_secs(5));
}

/// A terminal whose user types only after something was shown.
struct Screen {
    send: Sender<String>,
    late: Option<&'static str>,
    esc_esc: Option<Safety>,
}
impl std::io::Write for Screen {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        // Same order as the driver monitor: raise the stop, then end the prompt.
        if let Some(safety) = self.esc_esc.take() {
            safety.stop();
        }
        if let Some(line) = self.late.take() {
            self.send.send(line.to_string()).unwrap();
        }
        Ok(())
    }
}

#[test]
fn only_an_exact_yes_typed_after_the_prompt_approves() {
    assert_eq!(ask(&[], Some("yes")), Approval::Yes);
    for other in ["y", "YES", "yes please", ""] {
        assert_eq!(ask(&[], Some(other)), Approval::No, "{other:?}");
    }
    // Typed before the question: thrown away.
    assert_eq!(ask(&["yes"], None), Approval::TimedOut);
}

#[test]
fn typing_the_answer_does_not_pause_the_next_step() {
    for (typed, expected_yes) in [("yes", true), ("no", false)] {
        let safety = Safety::default();
        let (send, lines) = mpsc::channel();
        struct Typing {
            send: Sender<String>,
            safety: Safety,
            typed: &'static str,
        }
        impl std::io::Write for Typing {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                // The policy keeps the prompt open while the approver asks.
                assert!(self.safety.in_prompt());
                assert!(!self.safety.is_paused());
                self.safety.user_input();
                assert!(!self.safety.is_paused());
                self.send.send(self.typed.to_owned()).unwrap();
                Ok(())
            }
        }
        let screen = Typing {
            send,
            safety: safety.clone(),
            typed,
        };
        let approver = Box::new(TerminalApprover::new(lines, screen, safety.clone()));
        let scope = AppScope {
            apps: vec!["mousepad".into()],
        };
        let mut policy = Policy::new(
            Mode::Act,
            scope,
            approver,
            TaskId(1),
            Duration::from_millis(50),
        )
        .guarded(safety.clone());
        let seen = Observation {
            id: ObservationId(1),
            window: WindowId {
                app: "mousepad".into(),
                pid: 1,
                handle: 2,
                title: "Untitled".into(),
            },
            elements: vec![element(1, Role::Button, "Send")],
            truncated: false,
        };
        let proposal = Proposal {
            window: seen.window.clone(),
            observation_id: seen.id,
            kind: ActionKind::Click,
            target: Target {
                id: ElementId(1),
                role: Role::Button,
                name: "Send".into(),
            },
            expect: Expectation::Present(Role::Button, "Send".into()),
        };
        let outcome = policy.authorize(proposal, &seen).unwrap();
        if expected_yes {
            assert!(matches!(outcome, Outcome::Run(_)), "{typed:?} {outcome:?}");
        } else {
            assert!(
                matches!(outcome, Outcome::Denied(Approval::No)),
                "{typed:?} {outcome:?}"
            );
        }
        assert_eq!(safety.inputs(), 1, "{typed:?}");
        assert!(!safety.is_paused(), "{typed:?}");
        assert!(!safety.in_prompt(), "{typed:?}");
    }
}

#[test]
fn a_prompt_ended_by_esc_esc_is_not_a_no() {
    assert_eq!(ask_then(&[], Some("stop"), true), Approval::Stopped);
    // A stop beats a late "no answer" too.
    assert_eq!(ask_then(&[], None, true), Approval::Stopped);
    // The user typing "stop" is still only a no.
    assert_eq!(ask(&[], Some("stop")), Approval::No);

    let mut d = daemon(Mode::Review, mock("mousepad"), Approval::Stopped);
    let seen = observe(&mut d);
    let (state, detail) = status(d.handle(type_text(seen)));
    assert_eq!(state, "not_run");
    assert_eq!(detail, "stopped by Esc Esc or a lost input monitor");
}

#[test]
fn an_answer_that_cannot_be_logged_is_a_no() {
    struct Full;
    impl std::io::Write for Full {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("disk full"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut approver = Audited::new(Box::new(Always(Approval::Yes)), Full);
    assert_eq!(approver.ask(&action(Duration::from_secs(1))), Approval::No);
    assert_eq!(
        approver.ask_switch("mousepad", Duration::from_secs(1)),
        Approval::No
    );
}

#[test]
fn switch_window_asks_and_returns_a_fresh_observation() {
    let mut d = switch_daemon(Mode::Review, two_apps(), Approval::Yes);
    let reply = d.handle(Request::SwitchWindow {
        app: "firefox".into(),
    });
    let Response::Screen {
        observation_id,
        app,
        elements,
        ..
    } = reply
    else {
        panic!("{reply:?}")
    };
    assert_eq!(app, "firefox");
    assert_eq!(elements[0].name, "Body");
    let reply = d.handle(Request::TypeText {
        observation_id,
        element_id: 1,
        text: "hello".into(),
        expect: Some(Expect::TargetValue("hello".into())),
    });
    let (state, detail) = status(reply);
    assert_eq!(state, "verified", "{detail}");
    let log = audit(&d);
    assert!(log.contains("\"kind\":\"switch_window\""), "{log}");
    assert!(log.contains("\"app\":\"firefox\""), "{log}");
    assert!(log.contains("verified: switched"), "{log}");
}

#[test]
fn switch_window_is_not_run_without_approval() {
    for (mode, answer) in [
        (Mode::Guide, Approval::Yes),
        (Mode::DryRun, Approval::Yes),
        (Mode::Review, Approval::No),
        (Mode::Review, Approval::TimedOut),
    ] {
        let mut d = switch_daemon(mode, two_apps(), answer);
        let reply = d.handle(Request::SwitchWindow {
            app: "firefox".into(),
        });
        let (state, _) = status(reply);
        assert_eq!(state, "not_run", "{mode:?} {answer:?}");
        let reply = d.handle(Request::Observe {
            app: "mousepad".into(),
        });
        assert!(
            matches!(&reply, Response::Screen { app, .. } if app == "mousepad"),
            "{reply:?}"
        );
        assert!(audit(&d).contains("not_run"), "{mode:?}");
    }
}

#[test]
fn switch_window_out_of_scope_lists_allowed_apps_and_is_not_logged() {
    let mut d = daemon(Mode::Review, mock("mousepad"), Approval::Yes);
    let reply = d.handle(Request::SwitchWindow {
        app: "keepassxc".into(),
    });
    let Response::Error { message } = reply else {
        panic!("{reply:?}")
    };
    assert_eq!(message, "app is out of scope; allowed apps: mousepad");
    assert!(!audit(&d).contains("switch_window"), "{}", audit(&d));
}

#[test]
fn switch_window_refuses_its_own_process_window() {
    let mut driver = two_apps();
    driver.window.pid = std::process::id();
    let mut d = switch_daemon(Mode::Act, driver, Approval::Yes);
    let reply = d.handle(Request::SwitchWindow {
        app: "mousepad".into(),
    });
    let (state, detail) = status(reply);
    assert_eq!(state, "error", "{detail}");
    assert!(detail.contains("out of scope"), "{detail}");
    assert!(audit(&d).contains("error:"), "{}", audit(&d));
}

/// A fake model that answers without a network call.
struct FakeModel {
    answer: String,
}

#[async_trait::async_trait]
impl models::ModelProvider for FakeModel {
    fn name(&self) -> &str {
        "fake"
    }
    fn model(&self) -> &str {
        "fake-model-1"
    }
    fn abilities(&self) -> models::ModelAbilities {
        models::ModelAbilities {
            images: false,
            tool_calls: false,
            context_tokens: 4096,
            cost_per_1k_input: 0.0,
            cost_per_1k_output: 0.0,
        }
    }
    async fn complete(&self, _: &[models::Message]) -> anyhow::Result<models::Response> {
        Ok(models::Response {
            text: self.answer.clone(),
            tool_calls: vec![],
            tokens_used: 10,
            cost_usd: 0.001,
        })
    }
    async fn ping(&self) -> anyhow::Result<()> {
        Ok(())
    }
}

fn model_daemon(mode: Mode, driver: MockDriver, answer: Approval) -> Daemon<Vec<u8>> {
    let scope = AppScope {
        apps: vec!["mousepad".into()],
    };
    let timeout = Duration::from_secs(5);
    let policy = Policy::new(mode, scope, Box::new(Always(answer)), TaskId(1), timeout);
    Daemon::new(Box::new(driver), policy, Vec::new()).with_planner(Box::new(FakeModel {
        answer: "Use the File menu".into(),
    }))
}

/// A model that answers from a script, one JSON reply per call.
struct ScriptedModel {
    script: Arc<Mutex<VecDeque<String>>>,
}

#[async_trait::async_trait]
impl models::ModelProvider for ScriptedModel {
    fn name(&self) -> &str {
        "scripted"
    }
    fn model(&self) -> &str {
        "scripted-model"
    }
    fn abilities(&self) -> models::ModelAbilities {
        models::ModelAbilities {
            images: false,
            tool_calls: false,
            context_tokens: 4096,
            cost_per_1k_input: 0.0,
            cost_per_1k_output: 0.0,
        }
    }
    async fn complete(&self, _: &[models::Message]) -> anyhow::Result<models::Response> {
        let text = self
            .script
            .lock()
            .unwrap()
            .pop_front()
            .expect("script exhausted")
            .clone();
        Ok(models::Response {
            text,
            tool_calls: vec![],
            tokens_used: 10,
            cost_usd: 0.001,
        })
    }
    async fn ping(&self) -> anyhow::Result<()> {
        Ok(())
    }
}

fn run_daemon(
    mode: Mode,
    driver: MockDriver,
    answer: Approval,
    answers: Vec<String>,
) -> Daemon<Vec<u8>> {
    let scope = AppScope {
        apps: vec!["mousepad".into()],
    };
    let timeout = Duration::from_secs(5);
    let policy = Policy::new(mode, scope, Box::new(Always(answer)), TaskId(1), timeout);
    let script = Arc::new(Mutex::new(answers.into_iter().collect::<VecDeque<_>>()));
    Daemon::new(Box::new(driver), policy, Vec::new())
        .with_planner(Box::new(ScriptedModel { script }))
}

fn scripted_switch_daemon(
    mode: Mode,
    driver: MockDriver,
    answer: Approval,
    answers: Vec<String>,
) -> Daemon<Vec<u8>> {
    let scope = AppScope {
        apps: vec!["mousepad".into(), "firefox".into()],
    };
    let timeout = Duration::from_secs(5);
    let policy = Policy::new(mode, scope, Box::new(Always(answer)), TaskId(1), timeout);
    let script = Arc::new(Mutex::new(answers.into_iter().collect::<VecDeque<_>>()));
    Daemon::new(Box::new(driver), policy, Vec::new())
        .with_planner(Box::new(ScriptedModel { script }))
}

#[test]
fn think_returns_the_models_answer_and_logs_only_counts() {
    let mut d = model_daemon(Mode::Review, mock("mousepad"), Approval::Yes);
    let reply = d.handle(Request::Think {
        prompt: "How do I save a file?".into(),
    });
    let Response::Think {
        provider,
        model,
        text,
        tokens_used,
        cost_usd,
    } = reply
    else {
        panic!("{reply:?}")
    };
    assert_eq!(provider, "fake");
    assert_eq!(model, "fake-model-1");
    assert_eq!(text, "Use the File menu");
    assert_eq!(tokens_used, 10);
    assert!((cost_usd - 0.001).abs() < 1e-9);
    // The prompt never reaches the audit log: only counts and cost.
    let log = audit(&d);
    assert!(log.contains("\"event\":\"think\""), "{log}");
    assert!(log.contains("\"provider\":\"fake\""), "{log}");
    assert!(log.contains("\"model\":\"fake-model-1\""), "{log}");
    assert!(!log.contains("How do I save"), "{log}");
}

#[test]
fn think_without_a_model_says_so() {
    let mut d = daemon(Mode::Review, mock("mousepad"), Approval::Yes);
    let reply = d.handle(Request::Think {
        prompt: "anything".into(),
    });
    let Response::Error { message } = reply else {
        panic!("{reply:?}")
    };
    assert!(message.contains("no usable model"), "{message}");
    assert!(message.contains("[models.planner]"), "{message}");
    assert!(message.contains("--config"), "{message}");
    assert!(message.contains("(API key if required)"), "{message}");
    assert!(message.contains("doctor --ping"), "{message}");
    assert!(!message.contains("--init"), "{message}");
}

#[test]
fn think_after_a_stop_is_refused() {
    let scope = AppScope {
        apps: vec!["mousepad".into()],
    };
    let timeout = Duration::from_secs(5);
    let safety = Safety::default();
    let policy = Policy::new(
        Mode::Review,
        scope,
        Box::new(Always(Approval::Yes)),
        TaskId(1),
        timeout,
    )
    .guarded(safety.clone());
    let mut d = Daemon::new(Box::new(mock("mousepad")), policy, Vec::new()).with_planner(Box::new(
        FakeModel {
            answer: "ok".into(),
        },
    ));
    safety.stop();
    let reply = d.handle(Request::Think {
        prompt: "anything".into(),
    });
    let Response::Error { message } = reply else {
        panic!("{reply:?}")
    };
    assert_eq!(message, Reject::Stopped.to_string());
}

#[test]
fn think_does_not_change_the_screen_or_the_held_observation() {
    let mut d = model_daemon(Mode::Review, mock("mousepad"), Approval::Yes);
    let observation_id = observe(&mut d);
    let reply = d.handle(Request::Think {
        prompt: "plan something".into(),
    });
    assert!(matches!(reply, Response::Think { .. }), "{reply:?}");
    // The held observation is untouched: an action after `think` still works.
    let (state, detail) = status(d.handle(type_text(observation_id)));
    assert_eq!(state, "verified", "{detail}");
}

#[test]
fn autonomous_loop_types_then_finishes() {
    let mut d = run_daemon(
        Mode::Review,
        mock("mousepad"),
        Approval::Yes,
        vec![
            r#"{"done":false,"action":{"kind":"type","element_id":1,"text":"hello","expect":{"target_value":"hello"}}}"#.into(),
            r#"{"done":true}"#.into(),
        ],
    );
    let reply = d.handle(Request::Run {
        goal: "fill the form".into(),
        max_steps: 5,
    });
    let Response::Run {
        status,
        summary,
        transcript,
    } = reply
    else {
        panic!("{reply:?}")
    };
    assert_eq!(status, "success");
    assert!(summary.contains("1 action"), "{summary}");
    assert!(
        transcript.contains("type into TextField Body"),
        "{transcript}"
    );
    assert!(transcript.contains("verified"), "{transcript}");
    let log = audit(&d);
    assert!(log.contains("\"event\":\"think\""), "{log}");
    assert!(log.contains("\"event\":\"proposal\""), "{log}");
    assert!(log.contains("\"event\":\"result\""), "{log}");
    // The prompt and the typed text never reach the audit log.
    assert!(!log.contains("hello"), "{log}");
    assert!(!log.contains("fill the form"), "{log}");
}

#[test]
fn autonomous_loop_stops_at_max_steps() {
    let mut d = run_daemon(
        Mode::Review,
        mock("mousepad"),
        Approval::Yes,
        vec![
            r#"{"done":false,"action":{"kind":"type","element_id":1,"text":"one"}}"#.into(),
            r#"{"done":false,"action":{"kind":"type","element_id":1,"text":"two"}}"#.into(),
            r#"{"done":true}"#.into(),
        ],
    );
    let reply = d.handle(Request::Run {
        goal: "fill the form".into(),
        max_steps: 1,
    });
    let Response::Run {
        status, transcript, ..
    } = reply
    else {
        panic!("{reply:?}")
    };
    assert_eq!(status, "steps");
    assert_eq!(transcript.lines().count(), 1);
    assert!(transcript.contains("verified"), "{transcript}");
}

#[test]
fn autonomous_loop_retries_a_bad_plan() {
    let mut d = run_daemon(
        Mode::Review,
        mock("mousepad"),
        Approval::Yes,
        vec![
            "I cannot help with that.".into(),
            r#"{"done":false,"action":{"kind":"type","element_id":1,"text":"hello","expect":{"target_value":"hello"}}}"#.into(),
            r#"{"done":true}"#.into(),
        ],
    );
    let reply = d.handle(Request::Run {
        goal: "fill the form".into(),
        max_steps: 5,
    });
    let Response::Run {
        status, transcript, ..
    } = reply
    else {
        panic!("{reply:?}")
    };
    assert_eq!(status, "success");
    assert!(transcript.contains("not a valid plan"), "{transcript}");
    assert!(
        transcript.contains("type into TextField Body"),
        "{transcript}"
    );
}

#[test]
fn autonomous_loop_stops_when_the_user_says_no() {
    let mut d = run_daemon(
        Mode::Review,
        mock("mousepad"),
        Approval::No,
        vec![
            r#"{"done":false,"action":{"kind":"type","element_id":1,"text":"hello","expect":{"target_value":"hello"}}}"#.into(),
            r#"{"done":true}"#.into(),
        ],
    );
    let reply = d.handle(Request::Run {
        goal: "fill the form".into(),
        max_steps: 5,
    });
    let Response::Run {
        status, transcript, ..
    } = reply
    else {
        panic!("{reply:?}")
    };
    assert_eq!(status, "not_run");
    assert!(transcript.contains("not_run"), "{transcript}");
    // Nothing was typed.
    let reply = d.handle(Request::Observe {
        app: "mousepad".into(),
    });
    let Response::Screen { elements, .. } = reply else {
        panic!("{reply:?}")
    };
    assert_eq!(elements[0].value, None);
}

#[test]
fn autonomous_loop_clicks_and_checks_the_result() {
    let mut driver = mock("mousepad");
    driver.on_click = vec![element(2, Role::Button, "Saved")];
    let mut d = run_daemon(
        Mode::Review,
        driver,
        Approval::Yes,
        vec![
            r#"{"done":false,"action":{"kind":"click","element_id":1,"expect":{"present":{"role":"Button","name":"Saved"}}}}"#.into(),
            r#"{"done":true}"#.into(),
        ],
    );
    let reply = d.handle(Request::Run {
        goal: "save the form".into(),
        max_steps: 5,
    });
    let Response::Run {
        status, transcript, ..
    } = reply
    else {
        panic!("{reply:?}")
    };
    assert_eq!(status, "success");
    assert!(transcript.contains("click TextField Body"), "{transcript}");
    assert!(transcript.contains("verified"), "{transcript}");
}

#[test]
fn autonomous_loop_switches_apps() {
    let mut d = scripted_switch_daemon(
        Mode::Review,
        two_apps(),
        Approval::Yes,
        vec![
            r#"{"done":false,"action":{"kind":"switch","app":"firefox"}}"#.into(),
            r#"{"done":true}"#.into(),
        ],
    );
    let reply = d.handle(Request::Run {
        goal: "work in firefox".into(),
        max_steps: 5,
    });
    let Response::Run {
        status, transcript, ..
    } = reply
    else {
        panic!("{reply:?}")
    };
    assert_eq!(status, "success");
    assert!(transcript.contains("switch to firefox"), "{transcript}");
}

#[test]
fn autonomous_loop_refuses_after_a_stop() {
    let scope = AppScope {
        apps: vec!["mousepad".into()],
    };
    let timeout = Duration::from_secs(5);
    let safety = Safety::default();
    let policy = Policy::new(
        Mode::Review,
        scope,
        Box::new(Always(Approval::Yes)),
        TaskId(1),
        timeout,
    )
    .guarded(safety.clone());
    safety.stop();
    let script = Arc::new(Mutex::new(VecDeque::from([r#"{"done":true}"#.to_string()])));
    let mut d = Daemon::new(Box::new(mock("mousepad")), policy, Vec::new())
        .with_planner(Box::new(ScriptedModel { script }));
    let reply = d.handle(Request::Run {
        goal: "fill the form".into(),
        max_steps: 5,
    });
    let Response::Error { message } = reply else {
        panic!("{reply:?}")
    };
    assert_eq!(message, Reject::Stopped.to_string());
}

#[test]
fn autonomous_loop_without_a_model_says_so() {
    let mut d = daemon(Mode::Review, mock("mousepad"), Approval::Yes);
    let reply = d.handle(Request::Run {
        goal: "fill the form".into(),
        max_steps: 5,
    });
    let Response::Error { message } = reply else {
        panic!("{reply:?}")
    };
    assert!(message.contains("no usable model"), "{message}");
}

#[test]
fn autonomous_loop_dry_run_executes_nothing() {
    let mut d = run_daemon(
        Mode::DryRun,
        mock("mousepad"),
        Approval::Yes,
        vec![
            r#"{"done":false,"action":{"kind":"type","element_id":1,"text":"hello","expect":{"target_value":"hello"}}}"#.into(),
            r#"{"done":true}"#.into(),
        ],
    );
    let reply = d.handle(Request::Run {
        goal: "fill the form".into(),
        max_steps: 5,
    });
    let Response::Run {
        status, transcript, ..
    } = reply
    else {
        panic!("{reply:?}")
    };
    assert_eq!(status, "not_run");
    assert!(transcript.contains("dry run"), "{transcript}");
    let reply = d.handle(Request::Observe {
        app: "mousepad".into(),
    });
    let Response::Screen { elements, .. } = reply else {
        panic!("{reply:?}")
    };
    assert_eq!(elements[0].value, None);
}

#[test]
fn autonomous_loop_gives_up_after_bad_plans() {
    let mut d = run_daemon(
        Mode::Review,
        mock("mousepad"),
        Approval::Yes,
        vec!["not json".into(); 4],
    );
    let reply = d.handle(Request::Run {
        goal: "fill the form".into(),
        max_steps: 5,
    });
    let Response::Run { status, .. } = reply else {
        panic!("{reply:?}")
    };
    assert_eq!(status, "parse");
}
