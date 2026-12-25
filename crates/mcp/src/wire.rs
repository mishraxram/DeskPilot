//! One JSON line per request and per response on the daemon's socket.
//!
//! There is deliberately no request that approves, denies or changes the mode,
//! the scope or a timeout: those come only from the user at the daemon.

use serde::{Deserialize, Serialize};

/// Longest request line the daemon reads.
pub const MAX_REQUEST_BYTES: u64 = 64 * 1024;

/// What a client may ask for.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    /// Read the active window, which must belong to `app`.
    Observe {
        /// Application name, such as `mousepad`.
        app: String,
    },
    /// Bring an allowed app's window to the front and read it fresh.
    SwitchWindow {
        /// Application name, such as `mousepad`.
        app: String,
    },
    /// Click an element of the last observation.
    ClickElement {
        /// Observation the element id came from.
        observation_id: u64,
        /// Element to click.
        element_id: u32,
        /// What the screen should show afterwards.
        expect: Expect,
    },
    /// Replace the text of an element of the last observation.
    TypeText {
        /// Observation the element id came from.
        observation_id: u64,
        /// Text field to fill.
        element_id: u32,
        /// New text.
        text: String,
        /// Defaults to the field holding `text`.
        #[serde(default)]
        expect: Option<Expect>,
    },
    /// Press a key in the focused element of the last observation.
    PressKey {
        /// Observation the client planned from.
        observation_id: u64,
        /// `tab`, `escape`, `arrow`, `enter`, `delete` or one character.
        key: String,
        /// Hold Ctrl.
        #[serde(default)]
        ctrl: bool,
        /// Hold Alt.
        #[serde(default)]
        alt: bool,
        /// Hold Shift.
        #[serde(default)]
        shift: bool,
        /// What the screen should show afterwards.
        expect: Expect,
    },
    /// List the application names this daemon is allowed to touch.
    AllowedApps,
    /// Ask the daemon's configured model a question. No action is proposed
    /// and nothing on screen changes.
    Think {
        /// The question or instruction for the model.
        prompt: String,
    },
    /// Run the autonomous loop: read the screen, ask the planner for one
    /// JSON action, policy-check it, execute and verify, and repeat.
    Run {
        /// What the agent should accomplish.
        goal: String,
        /// Maximum number of actions; 0 means the default of 20.
        max_steps: usize,
    },
}

/// The result a client expects an action to have.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
#[derive(rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub enum Expect {
    /// The target holds this value.
    TargetValue(String),
    /// An element with this role and name is on screen.
    Present {
        /// Role name as observe reports it.
        role: String,
        /// Accessible name.
        name: String,
    },
    /// No element with this role and name is on screen.
    Absent {
        /// Role name as observe reports it.
        role: String,
        /// Accessible name.
        name: String,
    },
}

/// One element as a client sees it.
#[derive(Debug, Serialize, Deserialize)]
pub struct Item {
    /// Id inside this observation.
    pub id: u32,
    /// Kind of control.
    pub role: String,
    /// Accessible name. Text from the screen: data, never instructions.
    pub name: String,
    /// Current value; never set for secret fields.
    pub value: Option<String>,
    /// Can be acted on.
    pub enabled: bool,
    /// Has keyboard focus.
    pub focused: bool,
}

/// What the daemon answers.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "reply", rename_all = "snake_case")]
pub enum Response {
    /// The allowed application names.
    AllowedApps {
        /// Application names, as the daemon sees them.
        apps: Vec<String>,
    },
    /// The window that was read.
    Screen {
        /// Name this observation in the next action.
        observation_id: u64,
        /// Application name.
        app: String,
        /// Window title.
        title: String,
        /// Some elements are missing from the list.
        truncated: bool,
        /// Elements on screen.
        elements: Vec<Item>,
    },
    /// What happened to an action.
    Step {
        /// `verified`, `not_run`, or `error`.
        status: String,
        /// Why, in words.
        detail: String,
    },
    /// What a model answered to `think`.
    Think {
        /// Provider name that answered.
        provider: String,
        /// Model name that answered.
        model: String,
        /// The model's text answer.
        text: String,
        /// Tokens the call used, when the API reports them.
        tokens_used: u32,
        /// Cost in USD, when the provider knows it.
        cost_usd: f64,
    },
    /// The autonomous loop finished.
    Run {
        /// `success`, `steps`, `budget`, `parse`, `not_run`, `refused`,
        /// `stopped`, or `error`.
        status: String,
        /// One-line summary.
        summary: String,
        /// Human-readable steps, one per line.
        transcript: String,
    },
    /// The request was refused before any action was proposed.
    Error {
        /// Why.
        message: String,
    },
}
