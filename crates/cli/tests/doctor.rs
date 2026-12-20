//! `doctor` judges hand-built facts only, never the machine the test runs on.

use cli::doctor::{Facts, Report, Status, report};

/// A healthy Kali X11 session.
fn x11() -> Facts {
    Facts {
        os: "linux".into(),
        session_type: Some("x11".into()),
        display: true,
        x11: Some(Ok(true)),
        a11y: Some(Ok(())),
        notifications: Some(Ok(true)),
        daemon: Some(true),
        ..Facts::default()
    }
}

fn status(report: &Report, name: &str) -> Option<Status> {
    let check = report.checks.iter().find(|c| c.name == name)?;
    Some(check.status)
}

#[test]
fn healthy_x11_is_ready_and_still_states_the_x11_limit() {
    let report = report(&x11());
    assert!(report.ready());
    assert_eq!(report.session, "x11");
    assert_eq!(status(&report, "x11 security"), Some(Status::Note));
    assert!(report.text().contains("detected, not tested"));
}

#[test]
fn wayland_is_unsupported_even_with_xwayland_display() {
    let by_socket = Facts {
        wayland_display: true,
        ..x11()
    };
    let by_type = Facts {
        session_type: Some("wayland".into()),
        ..x11()
    };
    for facts in [by_socket, by_type] {
        let report = report(&facts);
        assert_eq!(report.session, "wayland");
        assert!(!report.ready());
        assert_eq!(status(&report, "session"), Some(Status::Blocker));
        // XWayland answers must not be reported as a working X server.
        assert_eq!(status(&report, "x server"), None);
    }
}

#[test]
fn display_without_session_type_counts_as_x11_with_a_warning() {
    let report = report(&Facts {
        session_type: None,
        ..x11()
    });
    assert_eq!(report.session, "x11");
    assert_eq!(status(&report, "session"), Some(Status::Warn));
    assert!(report.ready());
}

#[test]
fn no_display_blocks() {
    let report = report(&Facts {
        session_type: Some("tty".into()),
        display: false,
        x11: None,
        ..x11()
    });
    assert_eq!(report.session, "none");
    assert!(!report.ready());
}

#[test]
fn each_broken_requirement_blocks() {
    let broken = [
        Facts {
            x11: Some(Err("refused".into())),
            ..x11()
        },
        Facts {
            x11: Some(Ok(false)),
            ..x11()
        },
        Facts {
            a11y: Some(Err("no bus".into())),
            ..x11()
        },
    ];
    for facts in broken {
        assert!(!report(&facts).ready(), "{facts:?}");
    }
}

#[test]
fn no_notifier_or_daemon_only_warns() {
    let report = report(&Facts {
        notifications: Some(Ok(false)),
        daemon: Some(false),
        ..x11()
    });
    assert!(report.ready());
    assert_eq!(status(&report, "notifications"), Some(Status::Warn));
    assert_eq!(status(&report, "daemon"), Some(Status::Warn));
}

/// A healthy Windows desktop.
fn windows() -> Facts {
    Facts {
        os: "windows".into(),
        uia: Some(Ok(())),
        elevated: Some(Ok(false)),
        daemon: Some(true),
        ..Facts::default()
    }
}

#[test]
fn healthy_windows_is_ready_and_states_its_limits() {
    let report = report(&windows());
    assert!(report.ready());
    assert_eq!(report.session, "desktop");
    assert_eq!(status(&report, "ui automation"), Some(Status::Ok));
    assert_eq!(status(&report, "elevation"), Some(Status::Note));
    assert_eq!(status(&report, "uac"), Some(Status::Note));
}

#[test]
fn windows_without_ui_automation_is_not_ready() {
    for uia in [Some(Err("no desktop".into())), None] {
        let report = report(&Facts { uia, ..windows() });
        assert!(!report.ready());
        assert_eq!(status(&report, "ui automation"), Some(Status::Blocker));
    }
}

#[test]
fn elevated_or_unknown_elevation_and_no_daemon_only_warn() {
    for elevated in [Some(Ok(true)), Some(Err("denied".into()))] {
        let report = report(&Facts {
            elevated,
            daemon: Some(false),
            ..windows()
        });
        assert!(report.ready());
        assert_eq!(status(&report, "elevation"), Some(Status::Warn));
        assert_eq!(status(&report, "daemon"), Some(Status::Warn));
    }
}

#[test]
fn missing_runtime_env_warns_without_suggesting_daemon_socket_flag() {
    for facts in [
        Facts {
            daemon: None,
            ..x11()
        },
        Facts {
            daemon: None,
            ..windows()
        },
    ] {
        let report = report(&facts);
        assert!(report.ready());
        let check = report
            .checks
            .iter()
            .find(|c| c.name == "daemon")
            .expect("daemon check present");
        assert_eq!(check.status, Status::Warn);
        assert!(!check.detail.contains("--socket to deskpilotd"));
    }
}

#[test]
fn json_carries_the_verdict() {
    let json = report(&x11()).json();
    assert_eq!(json["ready"], true);
    assert_eq!(json["session"], "x11");
    assert!(json["checks"].as_array().is_some_and(|c| !c.is_empty()));
}
