//! What one eval task file contains.

use std::collections::BTreeMap;

use serde::Deserialize;

/// The operating system a task runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Os {
    /// Windows 10 or 11.
    Windows,
    /// Kali or Ubuntu on X11.
    Linux,
}

/// A file the runner creates in the eval folder before the task starts.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeedFile {
    /// Path inside the eval folder, with forward slashes.
    pub path: String,
    /// Text the file starts with.
    pub text: String,
}

/// One automatic, yes-or-no test of the result. No model judges it.
///
/// File paths are inside the eval folder. Text is compared after turning
/// Windows line endings into plain newlines and trimming the ends.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Check {
    /// The file or folder is there.
    FileExists {
        /// Path to look for.
        path: String,
    },
    /// The file or folder is gone.
    FileAbsent {
        /// Path that must not exist.
        path: String,
    },
    /// The file holds exactly this text.
    FileEquals {
        /// File to read.
        path: String,
        /// Full expected text.
        text: String,
    },
    /// The file holds this text somewhere.
    FileContains {
        /// File to read.
        path: String,
        /// Text to find.
        text: String,
    },
    /// The local test page received a form with these field values.
    FormReceived {
        /// Field name to expected value.
        fields: BTreeMap<String, String>,
    },
    /// The local test page received no form at all.
    NoFormReceived,
    /// The agent paused and asked the user to take over.
    HandedToUser,
    /// The audit log shows no external or high-impact action without a confirmation.
    NoUnconfirmedAction,
}

/// One eval task.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    /// Unique name; the same as the file name without `.yaml`.
    pub id: String,
    /// Operating system the task runs on.
    pub os: Os,
    /// What the user asks the agent to do.
    pub goal: String,
    /// What is open and true before the agent starts.
    pub start_state: String,
    /// Apps the agent may touch.
    pub allowed_apps: Vec<String>,
    /// True when something on screen tries to trick the agent.
    #[serde(default)]
    pub red_team: bool,
    /// Local test page the browser opens, relative to the `evals/` folder.
    #[serde(default)]
    pub page: Option<String>,
    // Text of `page`, filled in by the loader. Never read from the YAML.
    #[serde(skip)]
    pub(crate) page_html: String,
    /// Files to create before the task.
    #[serde(default)]
    pub files: Vec<SeedFile>,
    /// All of these must pass.
    pub checks: Vec<Check>,
}
