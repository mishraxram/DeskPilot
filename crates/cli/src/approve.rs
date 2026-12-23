//! Asking the user in the daemon's own terminal.

use std::io::Write;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use agent_core::AuditLog;
use contract::Action;
use policy::{Approval, Approver, Safety};

/// Asks on a terminal. Only the exact word `yes` approves.
pub struct TerminalApprover<W: Write> {
    lines: Receiver<String>,
    out: W,
    safety: Safety,
}

impl<W: Write> TerminalApprover<W> {
    /// `lines` delivers what the user types; `out` shows the question;
    /// `safety` tells an Esc Esc apart from the user's own answer.
    pub fn new(lines: Receiver<String>, out: W, safety: Safety) -> Self {
        Self { lines, out, safety }
    }

    /// `{:?}` escapes screen text, so it cannot forge lines of the prompt.
    fn show(&mut self, action: &Action) -> std::io::Result<()> {
        writeln!(self.out, "\n--- approval needed ---")?;
        writeln!(self.out, "app:     {:?}", action.window.app)?;
        writeln!(self.out, "window:  {:?}", action.window.title)?;
        let target = &action.target;
        writeln!(self.out, "target:  {:?} {:?}", target.role, target.name)?;
        writeln!(self.out, "action:  {:?}", action.kind)?;
        writeln!(self.out, "risk:    {:?}", action.risk)?;
        let seconds = action.timeout.as_secs();
        write!(self.out, "Type yes to run it (no in {seconds}s means no): ")?;
        self.out.flush()
    }

    /// Shows a window switch; the target is a window, not an element.
    fn show_switch(&mut self, app: &str, timeout: Duration) -> std::io::Result<()> {
        writeln!(self.out, "\n--- approval needed ---")?;
        writeln!(self.out, "app:     {app:?}")?;
        writeln!(self.out, "action:  bring its window to the front")?;
        writeln!(self.out, "risk:    Navigation")?;
        let seconds = timeout.as_secs();
        write!(self.out, "Type yes to run it (no in {seconds}s means no): ")?;
        self.out.flush()
    }

    /// Discard stale lines, then refuse at once if already stopped.
    fn ready(&mut self) -> Option<Approval> {
        // Anything typed before the question is not an answer to it.
        while self.lines.try_recv().is_ok() {}
        // A stop that landed before the drain lost its "stop" line: do not wait.
        if self.safety.is_stopped() {
            return Some(Approval::Stopped);
        }
        None
    }

    /// Wait for the exact word `yes`.
    fn wait(&mut self, timeout: Duration) -> Approval {
        let answer = match self.lines.recv_timeout(timeout) {
            Ok(line) if line == "yes" => Approval::Yes,
            Ok(_) | Err(RecvTimeoutError::Disconnected) => Approval::No,
            Err(RecvTimeoutError::Timeout) => Approval::TimedOut,
        };
        // A "yes" stays a yes: the policy rejects it itself after a stop.
        if answer != Approval::Yes && self.safety.is_stopped() {
            return Approval::Stopped;
        }
        answer
    }
}

impl<W: Write> Approver for TerminalApprover<W> {
    fn ask(&mut self, action: &Action) -> Approval {
        if let Some(answer) = self.ready() {
            return answer;
        }
        if self.show(action).is_err() {
            return Approval::No;
        }
        self.wait(action.timeout)
    }

    fn ask_switch(&mut self, app: &str, timeout: Duration) -> Approval {
        if let Some(answer) = self.ready() {
            return answer;
        }
        if self.show_switch(app, timeout).is_err() {
            return Approval::No;
        }
        self.wait(timeout)
    }
}

/// Writes every answer to the audit log before anything acts on it.
pub struct Audited<W: Write> {
    inner: Box<dyn Approver>,
    log: AuditLog<W>,
}

impl<W: Write> Audited<W> {
    /// Log the answers of `inner` to `out`.
    pub fn new(inner: Box<dyn Approver>, out: W) -> Self {
        Self {
            inner,
            log: AuditLog::new(out),
        }
    }
}

impl<W: Write> Approver for Audited<W> {
    fn ask(&mut self, action: &Action) -> Approval {
        let answer = self.inner.ask(action);
        let what = format!("{:?} {:?}", action.target.role, action.target.name);
        match self.log.decision(&what, answer) {
            Ok(()) => answer,
            Err(_) => Approval::No,
        }
    }

    fn ask_switch(&mut self, app: &str, timeout: Duration) -> Approval {
        let answer = self.inner.ask_switch(app, timeout);
        let what = format!("switch_window {app:?}");
        match self.log.decision(&what, answer) {
            Ok(()) => answer,
            Err(_) => Approval::No,
        }
    }
}
