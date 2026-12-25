//! Turning one client request into an observation or a checked step.
//!
//! The window, role and name of a target come from the observation the daemon
//! holds, never from the client.

use std::io::Write;

use agent_core::{AuditLog, StepResult, step_on};
use contract::{
    ActionKind, AppScope, Element, Expectation, Key, Observation, Reject, Role, Target,
};
use mcp::wire::{Expect, Item, Request, Response};
use models::{Message, ModelProvider};
use policy::{Approval, Driver, Outcome, Policy, Proposal, SwitchOutcome};

/// Everything one daemon owns.
pub struct Daemon<W: Write> {
    driver: Box<dyn Driver>,
    policy: Policy,
    audit: AuditLog<W>,
    held: Option<Observation>,
    /// The planner model, when `deskpilot.toml` configured one.
    planner: Option<Box<dyn ModelProvider>>,
    /// Runs the async model calls; built lazily so a daemon with no model
    /// never pays for a runtime.
    runtime: Option<tokio::runtime::Runtime>,
}

impl<W: Write> Daemon<W> {
    /// `audit` receives one JSON line per proposal and per result.
    pub fn new(driver: Box<dyn Driver>, policy: Policy, audit: W) -> Self {
        Self {
            driver,
            policy,
            audit: AuditLog::new(audit),
            held: None,
            planner: None,
            runtime: None,
        }
    }

    /// Give the daemon a planner model for `think` requests.
    pub fn with_planner(mut self, planner: Box<dyn ModelProvider>) -> Self {
        self.planner = Some(planner);
        self
    }

    /// Where the audit lines went.
    pub fn audit_output(&self) -> &W {
        self.audit.output()
    }

    /// Answer one request.
    pub fn handle(&mut self, request: Request) -> Response {
        let answer = match request {
            Request::Observe { app } => self.observe(app),
            Request::SwitchWindow { app } => self.switch(app),
            Request::Think { prompt } => self.think(prompt),
            Request::AllowedApps => self.allowed_apps(),
            other => self.act(other),
        };
        answer.unwrap_or_else(|message| Response::Error { message })
    }

    fn observe(&mut self, app: String) -> Result<Response, String> {
        self.held = None;
        if self.policy.is_stopped() {
            return Err(Reject::Stopped.to_string());
        }
        self.allow(&app)?;
        let wanted = AppScope { apps: vec![app] };
        let seen = self
            .driver
            .observe(&wanted)
            .map_err(|e| format!("{e} (is the app's window in front?)"))?;
        Ok(self.screen(seen))
    }

    /// Ask the planner model a question. No action, no screen change, and the
    /// prompt never reaches the audit log: only the counts and the cost do.
    fn think(&mut self, prompt: String) -> Result<Response, String> {
        if self.policy.is_stopped() {
            return Err(Reject::Stopped.to_string());
        }
        let Some(planner) = self.planner.as_ref() else {
            return Err(
                "no usable model; check [models.planner] in the daemon's config file (deskpilot.toml or --config) and its settings (API key if required), then run 'deskpilot doctor --ping'"
                    .to_owned(),
            );
        };
        let provider = planner.name().to_owned();
        let model = planner.model().to_owned();
        let messages = vec![Message {
            role: "user".into(),
            content: prompt,
        }];
        if self.runtime.is_none() {
            let built = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| format!("cannot start model runtime: {e}"))?;
            self.runtime = Some(built);
        }
        let Some(runtime) = self.runtime.as_ref() else {
            return Err("model runtime is unavailable".to_owned());
        };
        let response = runtime
            .block_on(planner.complete(&messages))
            .map_err(|e| format!("model call failed: {e:#}"))?;
        // The prompt is not logged: only the counts and the cost are. A failed
        // log line does not take the answer down with it.
        let _ = self
            .audit
            .think(&provider, &model, response.tokens_used, response.cost_usd);
        Ok(Response::Think {
            provider,
            model,
            text: response.text,
            tokens_used: response.tokens_used,
            cost_usd: response.cost_usd,
        })
    }

    /// The allowed application names, read-only. No screen is read.
    fn allowed_apps(&self) -> Result<Response, String> {
        if self.policy.is_stopped() {
            return Err(Reject::Stopped.to_string());
        }
        Ok(Response::AllowedApps {
            apps: self.policy.scope().apps.clone(),
        })
    }

    /// True when `app` is on the task allowlist; otherwise list what is.
    fn allow(&self, app: &str) -> Result<(), String> {
        if self.policy.scope().allows(app) {
            return Ok(());
        }
        // The client cannot list apps, so a wrong name is how it learns them.
        let scope = self.policy.scope();
        let names = scope.apps.iter().map(String::as_str);
        let apps: Vec<&str> = names.filter(|a| scope.allows(a)).collect();
        let apps = if apps.is_empty() {
            "none".into()
        } else {
            apps.join(", ")
        };
        Err(format!("{}; allowed apps: {apps}", Reject::OutOfScope))
    }

    fn screen(&mut self, seen: Observation) -> Response {
        let reply = Response::Screen {
            observation_id: seen.id.0,
            app: seen.window.app.clone(),
            title: seen.window.title.clone(),
            truncated: seen.truncated,
            elements: seen.elements.iter().map(item).collect(),
        };
        self.held = Some(seen);
        reply
    }

    fn switch(&mut self, app: String) -> Result<Response, String> {
        self.allow(&app)?;
        self.audit
            .switch(&app)
            .map_err(|e| format!("not run, audit log failed: {e}"))?;
        let outcome = match self.policy.authorize_switch(&app) {
            Ok(outcome) => outcome,
            Err(reject) => return Ok(self.step_error(reject.to_string())),
        };
        match outcome {
            SwitchOutcome::Run(approved) => match self.driver.switch_window(&approved) {
                Ok(seen) => {
                    let detail = format!("verified: switched to {:?}", seen.window.app);
                    let reply = self.screen(seen);
                    if let Err(e) = self.audit.result(&detail) {
                        return Err(format!("switched, but audit log failed: {e}"));
                    }
                    Ok(reply)
                }
                Err(error) => Ok(self.step_error(error.to_string())),
            },
            SwitchOutcome::Denied(answer) => {
                let detail = why_denied(answer);
                self.not_run(detail)
            }
            SwitchOutcome::ShowPlan => self.not_run("dry run: nothing was done"),
            SwitchOutcome::Highlight => self.not_run("guide mode: nothing was done"),
        }
    }

    fn not_run(&mut self, detail: &str) -> Result<Response, String> {
        self.log_result(&format!("not_run: {detail}"))?;
        Ok(Response::Step {
            status: "not_run".into(),
            detail: detail.into(),
        })
    }

    /// Log a failed step and report it like `act` does.
    fn step_error(&mut self, detail: String) -> Response {
        let mut detail = detail;
        if let Err(e) = self.audit.result(&format!("error: {detail}")) {
            detail = format!("{detail}; audit log failed: {e}");
        }
        Response::Step {
            status: "error".into(),
            detail,
        }
    }

    fn log_result(&mut self, detail: &str) -> Result<(), String> {
        self.audit
            .result(detail)
            .map_err(|e| format!("not run, audit log failed: {e}"))
    }

    fn act(&mut self, request: Request) -> Result<Response, String> {
        let seen = self.held.take().ok_or("observe first")?;
        let proposal = match propose(&seen, request) {
            Ok(proposal) => proposal,
            Err(message) => {
                self.held = Some(seen);
                return Err(message);
            }
        };
        self.audit
            .proposal(&proposal)
            .map_err(|e| format!("not run, audit log failed: {e}"))?;
        let result = step_on(self.driver.as_mut(), &mut self.policy, &seen, proposal);
        let (status, detail) = match &result {
            Ok(StepResult::Verified) => ("verified", "the expected result is on screen".into()),
            Ok(StepResult::NotRun(outcome)) => ("not_run", why_not(outcome).into()),
            Err(error) => ("error", error.to_string()),
        };
        // After an action the screen has changed, so the old ids are dead.
        if matches!(result, Ok(StepResult::NotRun(_))) {
            self.held = Some(seen);
        }
        let mut detail: String = detail;
        if let Err(e) = self.audit.result(&format!("{status}: {detail}")) {
            detail = format!("{detail}; audit log failed: {e}");
        }
        Ok(Response::Step {
            status: status.into(),
            detail,
        })
    }
}

fn why_not(outcome: &Outcome) -> &'static str {
    match outcome {
        Outcome::Denied(answer) => why_denied(*answer),
        Outcome::ShowPlan(_) => "dry run: nothing was done",
        Outcome::Highlight(_) => "guide mode: nothing was done",
        Outcome::Run(_) => "not run",
    }
}

fn why_denied(answer: Approval) -> &'static str {
    match answer {
        Approval::TimedOut => "no answer from the user in time",
        Approval::Stopped => "stopped by Esc Esc or a lost input monitor",
        Approval::Yes | Approval::No => "the user said no",
    }
}

fn item(element: &Element) -> Item {
    Item {
        id: element.id.0,
        role: format!("{:?}", element.role),
        name: element.name.clone(),
        value: element.value.clone().filter(|_| !element.secret),
        enabled: element.enabled,
        focused: element.focused,
    }
}

fn propose(seen: &Observation, request: Request) -> Result<Proposal, String> {
    let (observation_id, element_id, kind, expect) = match request {
        Request::AllowedApps => {
            return Err("allowed_apps is read-only and not an action".to_owned());
        }
        Request::Observe { .. } | Request::SwitchWindow { .. } | Request::Think { .. } => {
            return Err("not an action".into());
        }
        Request::ClickElement {
            observation_id,
            element_id,
            expect,
        } => (
            observation_id,
            Some(element_id),
            ActionKind::Click,
            convert(expect)?,
        ),
        Request::TypeText {
            observation_id,
            element_id,
            text,
            expect,
        } => {
            let expect = match expect {
                Some(expect) => convert(expect)?,
                None => Expectation::TargetValue(text.clone()),
            };
            (
                observation_id,
                Some(element_id),
                ActionKind::TypeText(text),
                expect,
            )
        }
        Request::PressKey {
            observation_id,
            key,
            ctrl,
            alt,
            shift,
            expect,
        } => {
            let key = parse_key(&key)?;
            let kind = ActionKind::PressKey {
                key,
                ctrl,
                alt,
                shift,
            };
            (observation_id, None, kind, convert(expect)?)
        }
    };
    if observation_id != seen.id.0 {
        return Err(Reject::Stale.to_string());
    }
    let element = match element_id {
        Some(id) => seen
            .elements
            .iter()
            .find(|e| e.id.0 == id)
            .ok_or_else(|| Reject::UnknownElement.to_string())?,
        None => seen
            .elements
            .iter()
            .find(|e| e.focused)
            .ok_or_else(|| Reject::NotFocused.to_string())?,
    };
    Ok(Proposal {
        window: seen.window.clone(),
        observation_id: seen.id,
        kind,
        target: Target {
            id: element.id,
            role: element.role,
            name: element.name.clone(),
        },
        expect,
    })
}

fn convert(expect: Expect) -> Result<Expectation, String> {
    Ok(match expect {
        Expect::TargetValue(text) => Expectation::TargetValue(text),
        Expect::Present { role, name } => Expectation::Present(parse_role(&role)?, name),
        Expect::Absent { role, name } => Expectation::Absent(parse_role(&role)?, name),
    })
}

fn parse_role(text: &str) -> Result<Role, String> {
    use Role::*;
    [
        Button, TextField, Text, Link, MenuItem, Submenu, TreeItem, TreeBranch, Tab, CheckBox,
        Unknown,
    ]
    .into_iter()
    .find(|role| format!("{role:?}") == text)
    .ok_or_else(|| format!("unknown role {text:?}"))
}

fn parse_key(text: &str) -> Result<Key, String> {
    let mut chars = text.chars();
    Ok(match text {
        "tab" => Key::Tab,
        "escape" => Key::Escape,
        "arrow" => Key::Arrow,
        "enter" => Key::Enter,
        "delete" => Key::Delete,
        _ => match (chars.next(), chars.next()) {
            (Some(c), None) => Key::Char(c),
            _ => return Err(format!("unknown key {text:?}")),
        },
    })
}
