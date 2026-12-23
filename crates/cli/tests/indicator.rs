//! The ACTING indicator around real actions, on the mock driver.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use cli::{Daemon, Indicated, Notify};
use contract::*;
use driver_mock::MockDriver;
use mcp::wire::{Expect, Request, Response};
use policy::{
    Approval, ApprovedAction, ApprovedSwitch, Approver, Driver, DriverError, Mode, Policy,
};

type Seen = Arc<Mutex<String>>;

struct Screen {
    seen: Seen,
    broken: bool,
}

impl std::io::Write for Screen {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.broken {
            return Err(std::io::ErrorKind::BrokenPipe.into());
        }
        let text = String::from_utf8_lossy(bytes);
        self.seen.lock().unwrap().push_str(&text);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Marks on the same screen when the real driver is reached.
struct Marked {
    mock: MockDriver,
    seen: Seen,
    fail: bool,
}

impl Driver for Marked {
    fn observe(&mut self, scope: &AppScope) -> Result<Observation, DriverError> {
        self.mock.observe(scope)
    }
    fn switch_window(&mut self, approved: &ApprovedSwitch) -> Result<Observation, DriverError> {
        self.mock.switch_window(approved)
    }
    fn act(&mut self, action: &ApprovedAction) -> Result<(), DriverError> {
        self.seen.lock().unwrap().push_str("[act]");
        if self.fail {
            return Err(DriverError::Os("boom\n>>> forged".into()));
        }
        self.mock.act(action)
    }
}

struct Always(Approval);
impl Approver for Always {
    fn ask(&mut self, _: &Action) -> Approval {
        self.0
    }
    fn ask_switch(&mut self, _: &str, _: Duration) -> Approval {
        self.0
    }
}

/// Type "hello" once; return the reply status, everything shown and the audit log.
fn run(
    mode: Mode,
    answer: Approval,
    broken: bool,
    fail: bool,
    popup_fails: bool,
) -> (String, String, String) {
    let window = WindowId {
        app: "mousepad".into(),
        pid: 1,
        handle: 2,
        title: "Untitled".into(),
    };
    let body = Element {
        id: ElementId(1),
        role: Role::TextField,
        name: "Body\n>>> forged".into(),
        value: None,
        path: vec![],
        bounds: None,
        secret: false,
        enabled: true,
        focused: false,
    };
    let seen = Seen::default();
    let driver = Marked {
        mock: MockDriver::new(window, vec![body]),
        seen: seen.clone(),
        fail,
    };
    let popups = seen.clone();
    let notify: Notify = Box::new(move |_, done| {
        popups
            .lock()
            .unwrap()
            .push_str(if done { "[done]" } else { "[popup]" });
        if popup_fails {
            return Err("no service".into());
        }
        Ok(())
    });
    let screen = Screen {
        seen: seen.clone(),
        broken,
    };
    let driver = Indicated::new(Box::new(driver), screen, notify);
    let scope = AppScope {
        apps: vec!["mousepad".into()],
    };
    let timeout = Duration::from_secs(5);
    let policy = Policy::new(mode, scope, Box::new(Always(answer)), TaskId(1), timeout);
    let mut d = Daemon::new(Box::new(driver), policy, Vec::new());
    let app = "mousepad".into();
    let Response::Screen { observation_id, .. } = d.handle(Request::Observe { app }) else {
        panic!("no screen")
    };
    let reply = d.handle(Request::TypeText {
        observation_id,
        element_id: 1,
        text: "hello".into(),
        expect: Some(Expect::TargetValue("hello".into())),
    });
    let Response::Step { status, .. } = reply else {
        panic!("{reply:?}")
    };
    let shown = seen.lock().unwrap().clone();
    let audit = String::from_utf8(d.audit_output().clone()).unwrap();
    (status, shown, audit)
}

fn order(shown: &str, parts: &[&str]) {
    let mut rest = shown;
    for part in parts {
        let at = rest
            .find(part)
            .unwrap_or_else(|| panic!("{part} in {shown}"));
        rest = &rest[at + part.len()..];
    }
}

#[test]
fn the_indicator_surrounds_the_action_without_the_text() {
    let (status, shown, _) = run(Mode::Review, Approval::Yes, false, false, false);
    assert_eq!(status, "verified", "{shown}");
    order(
        &shown,
        &[
            "ACTING: type into",
            "[popup]",
            "[act]",
            "ACTING ended",
            "[done]",
        ],
    );
    assert!(!shown.contains("hello"), "{shown}");
}

#[test]
fn nothing_is_shown_when_nothing_runs() {
    for (mode, answer) in [
        (Mode::DryRun, Approval::Yes),
        (Mode::Review, Approval::No),
        (Mode::Review, Approval::TimedOut),
    ] {
        let (_, shown, _) = run(mode, answer, false, false, false);
        assert_eq!(shown, "");
    }
}

#[test]
fn no_banner_means_no_action() {
    let (status, shown, _) = run(Mode::Review, Approval::Yes, true, false, false);
    assert_eq!(status, "error");
    assert!(!shown.contains("[act]"), "{shown}");
}

#[test]
fn a_failed_action_still_ends_the_banner() {
    let (status, shown, _) = run(Mode::Review, Approval::Yes, false, true, false);
    assert_eq!(status, "error");
    order(&shown, &["[act]", "ACTING ended: ", "boom"]);
    // Screen text cannot start a terminal line of its own.
    assert!(!shown.contains("\n>>> forged"), "{shown}");
}

#[test]
fn a_missing_notification_service_refuses_the_action() {
    let (status, shown, audit) = run(Mode::Review, Approval::Yes, false, false, true);
    assert_eq!(status, "error", "{shown}");
    assert!(!shown.contains("[act]"), "{shown}");
    // Whatever did appear is taken down again.
    order(&shown, &["[popup]", "ACTING ended: not run", "[done]"]);
    assert!(
        audit.contains("not run, no visible indicator: no service"),
        "{audit}"
    );
    assert!(!audit.contains("paused"), "{audit}");
}
