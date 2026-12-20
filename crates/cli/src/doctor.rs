//! `deskpilot doctor`: what this machine offers DeskPilot, and what is missing.
//!
//! [`report`] only judges [`Facts`], so tests need no desktop. [`probe`] only
//! looks: it sends no input, watches nothing and shows nothing.

use serde_json::{Value, json};

/// What was found on this machine. `None` means "not checked here".
#[derive(Debug, Default, Clone)]
pub struct Facts {
    /// `linux`, `windows` and so on.
    pub os: String,
    /// `XDG_SESSION_TYPE`.
    pub session_type: Option<String>,
    /// `WAYLAND_DISPLAY` is set.
    pub wayland_display: bool,
    /// `DISPLAY` is set.
    pub display: bool,
    /// Whether the X server has XTEST, or why it could not be reached.
    pub x11: Option<Result<bool, String>>,
    /// Whether the accessibility bus answers.
    pub a11y: Option<Result<(), String>>,
    /// Whether a notification service is running or can be started.
    pub notifications: Option<Result<bool, String>>,
    /// Whether deskpilotd answers on its default socket or pipe.
    pub daemon: Option<bool>,
    /// Windows: whether UI Automation reaches the desktop.
    pub uia: Option<Result<(), String>>,
    /// Windows: whether this process runs as administrator.
    pub elevated: Option<Result<bool, String>>,
}

/// How bad one finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Detected and usable.
    Ok,
    /// Something to know; nothing to fix.
    Note,
    /// Works with less.
    Warn,
    /// DeskPilot cannot act until this is fixed.
    Blocker,
}

impl Status {
    fn label(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Note => "note",
            Status::Warn => "warn",
            Status::Blocker => "blocker",
        }
    }
}

/// One finding.
#[derive(Debug)]
pub struct Check {
    /// What was checked.
    pub name: &'static str,
    /// How bad it is.
    pub status: Status,
    /// What was found, and what to do about it.
    pub detail: String,
}

/// The verdict for this machine.
#[derive(Debug)]
pub struct Report {
    /// Operating system.
    pub os: String,
    /// `x11`, `wayland`, `desktop` (Windows) or `none`.
    pub session: &'static str,
    /// Findings in the order they matter.
    pub checks: Vec<Check>,
}

const TESTED: &str = "Everything above is detected, not tested. Tested so far: Kali X11 and Windows 11 driver observe and act, in test VMs only; the Windows daemon and ACTING banner passed one Windows 11 VM run, with limits (docs/benchmarks.md).";

impl Report {
    /// True when nothing blocks.
    pub fn ready(&self) -> bool {
        self.checks.iter().all(|c| c.status != Status::Blocker)
    }

    fn add(&mut self, name: &'static str, status: Status, detail: impl Into<String>) {
        let detail = detail.into();
        self.checks.push(Check {
            name,
            status,
            detail,
        });
    }

    /// For people.
    pub fn text(&self) -> String {
        let mut out = format!("os: {}, session: {}\n", self.os, self.session);
        for c in &self.checks {
            out += &format!("{:<7} {}: {}\n", c.status.label(), c.name, c.detail);
        }
        let verdict = if self.ready() { "ready" } else { "not ready" };
        out + &format!("{verdict}. {TESTED}\n")
    }

    /// For programs.
    pub fn json(&self) -> Value {
        let checks: Vec<Value> = self
            .checks
            .iter()
            .map(|c| json!({"name": c.name, "status": c.status.label(), "detail": c.detail}))
            .collect();
        json!({
            "os": self.os,
            "session": self.session,
            "ready": self.ready(),
            "checks": checks,
            "tested": TESTED,
        })
    }
}

fn is_wayland(facts: &Facts) -> bool {
    facts.wayland_display || facts.session_type.as_deref() == Some("wayland")
}

/// Judge the facts.
pub fn report(facts: &Facts) -> Report {
    let mut report = Report {
        os: facts.os.clone(),
        session: "none",
        checks: Vec::new(),
    };
    match facts.os.as_str() {
        "linux" => linux(facts, &mut report),
        "windows" => windows(facts, &mut report),
        _ => report.add("driver", Status::Blocker, "this system is not supported"),
    }
    report
}

fn linux(facts: &Facts, report: &mut Report) {
    // Wayland wins over DISPLAY: that DISPLAY is XWayland, which is never used.
    if is_wayland(facts) {
        report.session = "wayland";
        report.add(
            "session",
            Status::Blocker,
            "Wayland is not supported; log out and choose an X11 (Xorg) session",
        );
        return;
    }
    if !facts.display {
        report.add(
            "session",
            Status::Blocker,
            "DISPLAY is not set; run this inside a graphical X11 session",
        );
        return;
    }
    report.session = "x11";
    match facts.session_type.as_deref() {
        Some("x11") => report.add("session", Status::Ok, "X11"),
        other => report.add(
            "session",
            Status::Warn,
            format!("DISPLAY is set but XDG_SESSION_TYPE is {other:?}; assuming X11"),
        ),
    }
    match &facts.x11 {
        Some(Ok(true)) => report.add("x server", Status::Ok, "reachable, XTEST present"),
        Some(Ok(false)) => report.add(
            "x server",
            Status::Blocker,
            "no XTEST extension, so no input can be sent",
        ),
        Some(Err(e)) => report.add(
            "x server",
            Status::Blocker,
            format!("cannot connect: {e:?}"),
        ),
        None => {}
    }
    match &facts.a11y {
        Some(Ok(())) => report.add("accessibility", Status::Ok, "AT-SPI bus answers"),
        Some(Err(e)) => report.add(
            "accessibility",
            Status::Blocker,
            format!("no AT-SPI bus ({e:?}); install at-spi2-core, then log in again"),
        ),
        None => {}
    }
    match &facts.notifications {
        Some(Ok(true)) => report.add("notifications", Status::Ok, "service available"),
        Some(Ok(false)) => report.add(
            "notifications",
            Status::Warn,
            "no service; every action is refused, as the ACTING indicator cannot be shown",
        ),
        Some(Err(e)) => report.add(
            "notifications",
            Status::Warn,
            format!("cannot check ({e:?}); actions are refused if no notification can be shown"),
        ),
        None => {}
    }
    match facts.daemon {
        Some(true) => report.add("daemon", Status::Ok, "deskpilotd is listening"),
        Some(false) => report.add(
            "daemon",
            Status::Warn,
            "nothing on $XDG_RUNTIME_DIR/deskpilot.sock; start deskpilotd",
        ),
        None => report.add(
            "daemon",
            Status::Warn,
            "XDG_RUNTIME_DIR is not set; set it before starting deskpilotd (or pass --socket to deskpilot mcp)",
        ),
    }
    report.add(
        "x11 security",
        Status::Note,
        "any X11 client can read the screen and keys and fake input; DeskPilot cannot stop that",
    );
}

fn windows(facts: &Facts, report: &mut Report) {
    match &facts.uia {
        Some(Ok(())) => {
            report.session = "desktop";
            report.add("ui automation", Status::Ok, "desktop reachable");
        }
        Some(Err(e)) => report.add(
            "ui automation",
            Status::Blocker,
            format!("cannot reach the desktop: {e:?}"),
        ),
        None => report.add("ui automation", Status::Blocker, "not checked here"),
    }
    match &facts.elevated {
        Some(Ok(false)) => report.add(
            "elevation",
            Status::Note,
            "not elevated; windows run as administrator cannot be controlled",
        ),
        Some(Ok(true)) => report.add(
            "elevation",
            Status::Warn,
            "running as administrator; run deskpilotd as a normal user, or it can control administrator windows",
        ),
        Some(Err(e)) => report.add("elevation", Status::Warn, format!("cannot check: {e:?}")),
        None => {}
    }
    match facts.daemon {
        Some(true) => report.add("daemon", Status::Ok, "deskpilotd is listening"),
        Some(false) => report.add(
            "daemon",
            Status::Warn,
            "no deskpilotd of yours answers on the default pipe; start deskpilotd",
        ),
        None => report.add(
            "daemon",
            Status::Warn,
            "USERNAME is not set; set it before starting deskpilotd (or pass --socket to deskpilot mcp)",
        ),
    }
    report.add(
        "uac",
        Status::Note,
        "UAC prompts run on the secure desktop; DeskPilot will not control them",
    );
}

/// Look at this machine.
pub fn probe() -> Facts {
    let set = |name| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    let mut facts = Facts {
        os: std::env::consts::OS.into(),
        session_type: std::env::var("XDG_SESSION_TYPE").ok(),
        wayland_display: set("WAYLAND_DISPLAY"),
        display: set("DISPLAY"),
        ..Facts::default()
    };
    probe_desktop(&mut facts);
    facts
}

#[cfg(unix)]
fn probe_desktop(facts: &mut Facts) {
    // Under Wayland nothing is asked, so XWayland is never touched.
    if is_wayland(facts) {
        return;
    }
    if facts.display {
        facts.x11 = Some(driver_x11::probe_x11());
        facts.a11y = Some(driver_x11::probe_accessibility());
    }
    facts.notifications = Some(crate::notify::available().map_err(|e| e.to_string()));
    facts.daemon = std::env::var_os("XDG_RUNTIME_DIR").map(|dir| {
        let socket = std::path::Path::new(&dir).join("deskpilot.sock");
        std::os::unix::net::UnixStream::connect(socket).is_ok()
    });
}

#[cfg(windows)]
fn probe_desktop(facts: &mut Facts) {
    facts.uia = Some(driver_windows::probe_uia());
    facts.elevated = Some(driver_windows::probe_elevated());
    // Opening the pipe sends nothing; the daemon ignores a client that says nothing.
    facts.daemon = crate::endpoint::default_socket()
        .ok()
        .map(|name| mcp::connect(&name).is_ok_and(|p| driver_windows::check_server(&p).is_ok()));
}

#[cfg(not(any(unix, windows)))]
fn probe_desktop(_: &mut Facts) {}
