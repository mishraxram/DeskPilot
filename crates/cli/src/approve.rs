//! Asking the user in the daemon's own terminal.

use std::io::Write;
use std::sync::mpsc::{Receiver, RecvTimeoutError};

use agent_core::AuditLog;
use contract::Action;
use policy::{Approval, Approver};

/// Asks on a terminal. Only the exact word `yes` approves.
pub struct TerminalApprover<W: Write> {
    lines: Receiver<String>,
    out: W,
}

impl<W: Write> TerminalApprover<W> {
    /// `lines` delivers what the user types; `out` shows the question.
    pub fn new(lines: Receiver<String>, out: W) -> Self {
        Self { lines, out }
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
}

impl<W: Write> Approver for TerminalApprover<W> {
    fn ask(&mut self, action: &Action) -> Approval {
        // Anything typed before the question is not an answer to it.
        while self.lines.try_recv().is_ok() {}
        if self.show(action).is_err() {
            return Approval::No;
        }
        match self.lines.recv_timeout(action.timeout) {
            Ok(line) if line == "yes" => {
                // No visible indicator, no action.
                match writeln!(self.out, ">>> ACTING <<<") {
                    Ok(()) => Approval::Yes,
                    Err(_) => Approval::No,
                }
            }
            Ok(_) | Err(RecvTimeoutError::Disconnected) => Approval::No,
            Err(RecvTimeoutError::Timeout) => Approval::TimedOut,
        }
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
}
