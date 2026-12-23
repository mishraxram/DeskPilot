//! The audit log keeps what happened and never what was typed.

mod common;

use agent_core::AuditLog;
use common::{mock, scope, type_to};
use contract::*;
use policy::*;

/// Write one proposal, decision and result, then return the lines.
fn log_lines(proposal: Proposal) -> Vec<String> {
    let mut out = Vec::new();
    let mut log = AuditLog::new(&mut out);
    log.proposal(&proposal).unwrap();
    log.decision("click To", Approval::TimedOut).unwrap();
    log.result("denied").unwrap();
    let text = String::from_utf8(out).unwrap();
    text.lines().map(String::from).collect()
}

#[test]
fn one_json_line_per_event() {
    let seen = mock().observe(&scope()).unwrap();
    let lines = log_lines(type_to(&seen));
    assert_eq!(lines.len(), 3);
    for (line, event) in lines.iter().zip(["proposal", "decision", "result"]) {
        let value: serde_json::Value = serde_json::from_str(line).unwrap();
        assert_eq!(value["event"], event);
        assert!(value["ms"].as_u64().unwrap() > 0);
    }
    assert!(lines[1].contains("TimedOut"));
}

#[test]
fn typed_text_and_keys_are_not_logged() {
    let seen = mock().observe(&scope()).unwrap();
    let typed = log_lines(type_to(&seen)).join("\n");
    assert!(!typed.contains("a@b.c"), "{typed}");
    assert!(typed.contains("\"chars\":5"), "{typed}");

    let mut key = type_to(&seen);
    key.kind = ActionKind::PressKey {
        key: Key::Char('q'),
        ctrl: false,
        alt: false,
        shift: false,
    };
    key.expect = Expectation::TargetValue("zq".into());
    let pressed = log_lines(key).join("\n");
    assert!(!pressed.contains('q'), "{pressed}");
}

#[test]
fn a_window_switch_is_logged_without_target_fields() {
    let mut out = Vec::new();
    let mut log = AuditLog::new(&mut out);
    log.switch("firefox").unwrap();
    let text = String::from_utf8(out).unwrap();
    let value: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
    assert_eq!(value["event"], "proposal");
    assert_eq!(value["app"], "firefox");
    assert_eq!(value["action"]["kind"], "switch_window");
    assert!(value.get("element").is_none(), "{text}");
}
