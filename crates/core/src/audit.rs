//! Append-only JSONL record of what was asked, decided and seen.
//! Typed text never goes in: only how many characters it had.

use std::io::{self, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use contract::{ActionKind, Key};
use policy::{Approval, Proposal};
use serde_json::{Value, json};

/// Writes one JSON object per line to `W`.
pub struct AuditLog<W: Write> {
    out: W,
}

impl<W: Write> AuditLog<W> {
    /// Log into `out`, which the caller opened for appending.
    pub fn new(out: W) -> Self {
        Self { out }
    }

    /// The writer the lines went to.
    pub fn output(&self) -> &W {
        &self.out
    }

    /// Record an action a client asked for.
    pub fn proposal(&mut self, proposal: &Proposal) -> io::Result<()> {
        let window = &proposal.window;
        self.line(json!({
            "event": "proposal",
            "app": window.app,
            "title": window.title,
            "observation": proposal.observation_id.0,
            "element": proposal.target.id.0,
            "role": format!("{:?}", proposal.target.role),
            "name": proposal.target.name,
            "action": describe(&proposal.kind),
        }))
    }

    /// Record a request to bring an app's window to the front.
    pub fn switch(&mut self, app: &str) -> io::Result<()> {
        self.line(json!({
            "event": "proposal",
            "app": app,
            "action": {"kind": "switch_window"},
        }))
    }

    /// Record the user's answer to an approval prompt.
    pub fn decision(&mut self, what: &str, answer: Approval) -> io::Result<()> {
        let answer = format!("{answer:?}");
        self.line(json!({"event": "decision", "for": what, "answer": answer}))
    }

    /// Record how the step ended. `outcome` must not contain typed text.
    pub fn result(&mut self, outcome: &str) -> io::Result<()> {
        self.line(json!({"event": "result", "outcome": outcome}))
    }

    /// Record a model call. The prompt is not logged: only counts and cost.
    pub fn think(
        &mut self,
        provider: &str,
        model: &str,
        tokens_used: u32,
        cost_usd: f64,
    ) -> io::Result<()> {
        self.line(json!({
            "event": "think",
            "provider": provider,
            "model": model,
            "tokens_used": tokens_used,
            "cost_usd": cost_usd,
        }))
    }

    fn line(&mut self, mut value: Value) -> io::Result<()> {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        value["ms"] = json!(since.map_or(0, |d| d.as_millis() as u64));
        // One write per line, so lines from two handles never interleave.
        self.out.write_all(format!("{value}\n").as_bytes())?;
        self.out.flush()
    }
}

/// The action without its content.
fn describe(kind: &ActionKind) -> Value {
    match kind {
        ActionKind::Click => json!({"kind": "click"}),
        ActionKind::TypeText(text) => {
            json!({"kind": "type_text", "chars": text.chars().count()})
        }
        ActionKind::PressKey {
            key,
            ctrl,
            alt,
            shift,
        } => {
            // A plain character key could spell a secret one press at a time.
            let key = match key {
                Key::Char(_) if !ctrl && !alt => "character".to_string(),
                other => format!("{other:?}"),
            };
            json!({"kind": "press_key", "key": key, "ctrl": ctrl, "alt": alt, "shift": shift})
        }
    }
}
