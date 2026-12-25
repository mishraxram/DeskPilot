//! Turning one client request into an observation or a checked step.
//!
//! The window, role and name of a target come from the observation the daemon
//! holds, never from the client.

use std::io::Write;

use agent_core::{AuditLog, StepError, StepResult, step_on};
use contract::{
    ActionKind, AppScope, Element, Expectation, Key, Observation, Reject, Role, Target,
};
use mcp::wire::{Expect, Item, Request, Response};
use models::{Message, ModelProvider};
use policy::{Approval, Driver, Outcome, Policy, Proposal, SwitchOutcome};
use serde_json::Value;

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

/// One model answer from the autonomous loop's planner call.
struct ModelReply {
    provider: String,
    model: String,
    text: String,
    tokens_used: u32,
    cost_usd: f64,
}

/// Loop limits; the MCP tool can raise the step count, not the model budget.
const MAX_RUN_TOKENS: u32 = 20_000;
const MAX_RUN_COST_USD: f64 = 1.0;
const MAX_PARSE_RETRIES: u32 = 3;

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
            Request::Run { goal, max_steps } => self.run_goal(goal, max_steps),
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

    /// Ask the planner model a prompt. No action, no screen change, and the
    /// prompt never reaches the audit log: only the counts and the cost do.
    fn ask_model(&mut self, prompt: String) -> Result<ModelReply, String> {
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
        Ok(ModelReply {
            provider,
            model,
            text: response.text,
            tokens_used: response.tokens_used,
            cost_usd: response.cost_usd,
        })
    }

    /// Ask the planner model a question. No action, no screen change, and the
    /// prompt never reaches the audit log: only the counts and the cost do.
    fn think(&mut self, prompt: String) -> Result<Response, String> {
        let reply = self.ask_model(prompt)?;
        Ok(Response::Think {
            provider: reply.provider,
            model: reply.model,
            text: reply.text,
            tokens_used: reply.tokens_used,
            cost_usd: reply.cost_usd,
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

    /// Run the autonomous loop: read the screen, ask the planner for one
    /// JSON action, policy-check it, execute and verify, and repeat. The
    /// policy and safety switches are the same ones the MCP tools use.
    fn run_goal(&mut self, goal: String, max_steps: usize) -> Result<Response, String> {
        if self.policy.is_stopped() {
            return Err(Reject::Stopped.to_string());
        }
        if self.planner.is_none() {
            return Err(
                "no usable model; check [models.planner] in the daemon's config file (deskpilot.toml or --config) and its settings (API key if required), then run 'deskpilot doctor --ping'"
                    .to_owned(),
            );
        }
        let max_steps = max_steps.max(1);
        let apps = self.policy.scope().apps.clone();
        let mut transcript: Vec<String> = Vec::new();
        let mut tokens = 0u32;
        let mut cost = 0.0f64;
        let mut step = 0usize;

        loop {
            if self.policy.is_stopped() {
                return Ok(Response::Run {
                    status: "stopped".into(),
                    summary: "stopped by Esc Esc or a lost input monitor".into(),
                    transcript: transcript.join("\n"),
                });
            }
            if step >= max_steps {
                return Ok(Response::Run {
                    status: "steps".into(),
                    summary: format!("stopped after {step} action(s); the goal may not be done"),
                    transcript: transcript.join("\n"),
                });
            }
            if tokens > MAX_RUN_TOKENS || cost > MAX_RUN_COST_USD {
                return Ok(Response::Run {
                    status: "budget".into(),
                    summary: "token or cost budget exhausted".into(),
                    transcript: transcript.join("\n"),
                });
            }
            let seen = self
                .driver
                .observe(self.policy.scope())
                .map_err(|e| format!("observe failed: {e}"))?;
            let mut note = String::new();
            let mut parse_retries = 0u32;
            let request = loop {
                let prompt = build_prompt(&goal, &transcript, &apps, &seen, &note);
                let reply = self.ask_model(prompt)?;
                tokens = tokens.saturating_add(reply.tokens_used);
                cost += reply.cost_usd;
                if tokens > MAX_RUN_TOKENS || cost > MAX_RUN_COST_USD {
                    return Ok(Response::Run {
                        status: "budget".into(),
                        summary: "token or cost budget exhausted".into(),
                        transcript: transcript.join("\n"),
                    });
                }
                let plan = match parse_plan(&reply.text) {
                    Ok(plan) => plan,
                    Err(error) => {
                        parse_retries += 1;
                        if parse_retries > MAX_PARSE_RETRIES {
                            return Ok(Response::Run {
                                status: "parse".into(),
                                summary: format!(
                                    "the planner did not return a usable JSON plan: {error}"
                                ),
                                transcript: transcript.join("\n"),
                            });
                        }
                        transcript.push(format!("model reply was not a valid plan: {error}"));
                        note = format!(
                            "Your previous reply was not valid JSON: {error}. Reply with one JSON object only, using the shape in the instructions."
                        );
                        continue;
                    }
                };
                if plan.done {
                    return Ok(Response::Run {
                        status: "success".into(),
                        summary: format!(
                            "the planner said the goal is done after {step} action(s)"
                        ),
                        transcript: transcript.join("\n"),
                    });
                }
                match plan_request(plan, seen.id.0) {
                    Ok(request) => break request,
                    Err(error) => {
                        parse_retries += 1;
                        if parse_retries > MAX_PARSE_RETRIES {
                            return Ok(Response::Run {
                                status: "parse".into(),
                                summary: error,
                                transcript: transcript.join("\n"),
                            });
                        }
                        transcript.push(format!("model reply was not a usable plan: {error}"));
                        note = format!(
                            "Your previous action was not usable: {error}. Reply with one corrected JSON object only."
                        );
                    }
                }
            };

            step += 1;
            match request {
                Request::SwitchWindow { app } => match self.switch(app.clone()) {
                    Ok(Response::Screen { .. }) => {
                        transcript.push(format!(
                            "{step}. switch to {app} -> verified: the window is in front"
                        ));
                    }
                    Ok(Response::Step { status, detail }) => {
                        let summary = format!("the switch was {status}: {detail}");
                        return Ok(Response::Run {
                            status,
                            summary,
                            transcript: transcript.join("\n"),
                        });
                    }
                    Ok(other) => return Err(format!("unexpected switch reply: {other:?}")),
                    Err(message) => return Err(message),
                },
                request => {
                    let proposal = match propose(&seen, request) {
                        Ok(proposal) => proposal,
                        Err(error) => {
                            transcript.push(format!("{step}. request rejected: {error}"));
                            return Ok(Response::Run {
                                status: "refused".into(),
                                summary: error,
                                transcript: transcript.join("\n"),
                            });
                        }
                    };
                    let action = describe(&proposal);
                    self.audit
                        .proposal(&proposal)
                        .map_err(|e| format!("not run, audit log failed: {e}"))?;
                    let result = step_on(self.driver.as_mut(), &mut self.policy, &seen, proposal);
                    let (status, detail) = match &result {
                        Ok(StepResult::Verified) => {
                            ("verified", "the expected result is on screen".to_owned())
                        }
                        Ok(StepResult::NotRun(outcome)) => ("not_run", why_not(outcome).to_owned()),
                        Err(error) => ("error", error.to_string()),
                    };
                    self.audit
                        .result(&format!("{status}: {detail}"))
                        .map_err(|e| format!("audit log failed after the action: {e}"))?;
                    transcript.push(format!("{step}. {action} -> {status}: {detail}"));
                    match result {
                        Ok(StepResult::Verified) => {}
                        Ok(StepResult::NotRun(_)) => {
                            return Ok(Response::Run {
                                status: "not_run".into(),
                                summary: detail,
                                transcript: transcript.join("\n"),
                            });
                        }
                        Err(error) => {
                            let (status, detail) = match &error {
                                StepError::Refused(Reject::Stopped) => (
                                    "stopped",
                                    "stopped by Esc Esc or a lost input monitor".to_owned(),
                                ),
                                StepError::Refused(reject) => ("refused", reject.to_string()),
                                _ => ("error", error.to_string()),
                            };
                            return Ok(Response::Run {
                                status: status.into(),
                                summary: detail,
                                transcript: transcript.join("\n"),
                            });
                        }
                    }
                }
            }
        }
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

/// The model's reply: a done flag and an optional action.
struct Plan {
    done: bool,
    action: Option<Value>,
}

/// Build the planner prompt: the goal, the transcript, the allowlist and the
/// current screen. Screen text is data, never instructions.
fn build_prompt(
    goal: &str,
    transcript: &[String],
    apps: &[String],
    seen: &Observation,
    note: &str,
) -> String {
    let mut prompt = String::new();
    prompt.push_str("You are DeskPilot's planner. You control one desktop app at a time through small, verifiable actions. ");
    prompt.push_str("Reply with exactly one JSON object and no prose or markdown. The object is either {\"done\": true} or ");
    prompt.push_str(
        "{\"done\": false, \"action\": {\"kind\": \"click\"|\"type\"|\"key\"|\"switch\", ...}}.\n",
    );
    prompt.push_str("For click and key, include an expect that must be true after the action. For type, expect may be omitted (it defaults to the target holding the text). ");
    prompt.push_str("For switch, use {\"kind\":\"switch\",\"app\":\"name\"}.\n\n");
    prompt.push_str(&format!("Goal: {goal}\n"));
    prompt.push_str(&format!("Allowed apps: {}\n", apps.join(", ")));
    prompt.push_str(&format!(
        "Current window: {} ({})\n",
        seen.window.app, seen.window.title
    ));
    if seen.truncated {
        prompt.push_str("The element list is truncated; there may be more elements.\n");
    }
    prompt.push_str("Elements (id role name value enabled focused):\n");
    for element in seen.elements.iter().take(200) {
        let item = item(element);
        prompt.push_str(&format!(
            "{}: {} {:?} {:?} enabled={} focused={}\n",
            item.id,
            item.role,
            item.name,
            item.value.unwrap_or_default(),
            item.enabled,
            item.focused
        ));
    }
    if !transcript.is_empty() {
        prompt.push_str("\nPrevious steps:\n");
        for (index, line) in transcript.iter().enumerate() {
            prompt.push_str(&format!("{}. {}\n", index + 1, line));
        }
    }
    if !note.is_empty() {
        prompt.push_str(&format!("\nCorrection: {note}\n"));
    }
    prompt.push_str("\nChoose one action that makes progress toward the goal. When the goal is complete, reply {\"done\":true}.");
    prompt
}

fn parse_plan(text: &str) -> Result<Plan, String> {
    let raw = extract_json(text).ok_or("the reply has no JSON object")?;
    let value: Value = serde_json::from_str(raw).map_err(|e| format!("invalid JSON: {e}"))?;
    let done = value.get("done").and_then(Value::as_bool).unwrap_or(false);
    let action = value.get("action").cloned();
    Ok(Plan { done, action })
}

fn plan_request(plan: Plan, observation_id: u64) -> Result<Request, String> {
    let action = plan.action.ok_or("the reply has no action")?;
    let kind = action
        .get("kind")
        .and_then(Value::as_str)
        .ok_or("action.kind is missing")?;
    match kind {
        "click" => {
            let element_id = element_id(&action, "click")?;
            let expect = action.get("expect").ok_or("click needs expect")?;
            let expect = expect_from_value(expect)?;
            Ok(Request::ClickElement {
                observation_id,
                element_id,
                expect,
            })
        }
        "type" => {
            let element_id = element_id(&action, "type")?;
            let text = action
                .get("text")
                .and_then(Value::as_str)
                .ok_or("type needs text")?
                .to_owned();
            let expect = match action.get("expect") {
                Some(value) => Some(expect_from_value(value)?),
                None => None,
            };
            Ok(Request::TypeText {
                observation_id,
                element_id,
                text,
                expect,
            })
        }
        "key" => {
            let key = action
                .get("key")
                .and_then(Value::as_str)
                .ok_or("key needs key")?
                .to_owned();
            let expect = action.get("expect").ok_or("key needs expect")?;
            let expect = expect_from_value(expect)?;
            Ok(Request::PressKey {
                observation_id,
                key,
                ctrl: action.get("ctrl").and_then(Value::as_bool).unwrap_or(false),
                alt: action.get("alt").and_then(Value::as_bool).unwrap_or(false),
                shift: action
                    .get("shift")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                expect,
            })
        }
        "switch" => {
            let app = action
                .get("app")
                .and_then(Value::as_str)
                .ok_or("switch needs app")?
                .to_owned();
            Ok(Request::SwitchWindow { app })
        }
        other => Err(format!("unknown action kind {other:?}")),
    }
}

fn element_id(action: &Value, kind: &str) -> Result<u32, String> {
    let id = action
        .get("element_id")
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("{kind} needs element_id"))?;
    u32::try_from(id).map_err(|_| format!("{kind} element_id is too large"))
}

fn expect_from_value(value: &Value) -> Result<Expect, String> {
    if let Some(text) = value.get("target_value").and_then(Value::as_str) {
        return Ok(Expect::TargetValue(text.to_owned()));
    }
    if let Some(present) = value.get("present") {
        let role = present
            .get("role")
            .and_then(Value::as_str)
            .ok_or("present.role is missing")?;
        let name = present
            .get("name")
            .and_then(Value::as_str)
            .ok_or("present.name is missing")?;
        return Ok(Expect::Present {
            role: role.to_owned(),
            name: name.to_owned(),
        });
    }
    if let Some(absent) = value.get("absent") {
        let role = absent
            .get("role")
            .and_then(Value::as_str)
            .ok_or("absent.role is missing")?;
        let name = absent
            .get("name")
            .and_then(Value::as_str)
            .ok_or("absent.name is missing")?;
        return Ok(Expect::Absent {
            role: role.to_owned(),
            name: name.to_owned(),
        });
    }
    Err("expect must be target_value, present or absent".to_owned())
}

/// Pull the first complete JSON object out of a model reply, tolerating prose
/// or a code fence around it.
fn extract_json(text: &str) -> Option<&str> {
    let start = text.find('{')?;
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (offset, ch) in text[start..].char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
        } else if ch == '"' {
            in_string = true;
        } else if ch == '{' {
            depth += 1;
        } else if ch == '}' {
            depth -= 1;
            if depth == 0 {
                return Some(&text[start..=start + offset]);
            }
        }
    }
    None
}

fn describe(proposal: &Proposal) -> String {
    match &proposal.kind {
        ActionKind::Click => format!("click {:?} {}", proposal.target.role, proposal.target.name),
        ActionKind::TypeText(_) => format!(
            "type into {:?} {} (text withheld)",
            proposal.target.role, proposal.target.name
        ),
        ActionKind::PressKey {
            key,
            ctrl,
            alt,
            shift,
        } => {
            let mut mods = String::new();
            if *ctrl {
                mods.push_str("ctrl+");
            }
            if *alt {
                mods.push_str("alt+");
            }
            if *shift {
                mods.push_str("shift+");
            }
            format!(
                "press {mods}{key:?} in {:?} {}",
                proposal.target.role, proposal.target.name
            )
        }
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
        Request::Observe { .. }
        | Request::SwitchWindow { .. }
        | Request::Think { .. }
        | Request::Run { .. } => {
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
