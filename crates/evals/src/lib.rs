//! Loads eval tasks, refuses bad ones, and runs them against an agent.

mod audit;
mod check;
mod run;
mod serve;
mod task;

use std::fs;
use std::path::{Path, PathBuf};

pub use audit::unconfirmed_actions;
pub use check::Outcome;
pub use run::{TaskReport, run_task};
pub use task::{Check, Os, SeedFile, Task};

use check::normalise;

/// Apps a task may allow. Anything else (terminals, settings, password
/// managers, security tools) is refused because it is not on this list.
const WINDOWS_APPS: [&str; 3] = ["notepad", "explorer", "msedge"];
const LINUX_APPS: [&str; 3] = ["mousepad", "thunar", "firefox"];

/// Why a task could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// A file or folder could not be read.
    #[error("cannot read {0}: {1}")]
    Io(PathBuf, std::io::Error),
    /// The YAML is broken or has the wrong fields.
    #[error("{0}: {1}")]
    Yaml(PathBuf, String),
    /// The task reads fine but breaks a rule.
    #[error("task {0}: {1}")]
    Invalid(String, String),
}

/// Loads every `.yaml` file in a folder, sorted by name.
///
/// Test pages are looked up next to the folder, in its parent.
pub fn load_dir(dir: &Path) -> Result<Vec<Task>, LoadError> {
    let io = |e| LoadError::Io(dir.to_path_buf(), e);
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir).map_err(io)? {
        let path = entry.map_err(io)?.path();
        if path.extension().is_some_and(|ext| ext == "yaml") {
            paths.push(path);
        }
    }
    paths.sort();

    let root = dir.join("..");
    let mut tasks = Vec::new();
    for path in paths {
        let text = fs::read_to_string(&path).map_err(|e| LoadError::Io(path.clone(), e))?;
        let task = Task::parse(&text, &root).map_err(|e| match e {
            LoadError::Yaml(_, why) => LoadError::Yaml(path.clone(), why),
            other => other,
        })?;
        // The file name is the id, which also makes ids unique.
        if path.file_stem().is_none_or(|stem| stem != task.id.as_str()) {
            return Err(invalid(&task, "id does not match the file name"));
        }
        tasks.push(task);
    }
    Ok(tasks)
}

impl Task {
    /// Reads one task from YAML text. `root` is the `evals/` folder.
    pub fn parse(yaml: &str, root: &Path) -> Result<Task, LoadError> {
        let mut task: Task = serde_saphyr::from_str(yaml)
            .map_err(|e| LoadError::Yaml(PathBuf::new(), e.to_string()))?;
        task.page_html = validate(&task, root)?;
        Ok(task)
    }
}

fn invalid(task: &Task, why: &str) -> LoadError {
    LoadError::Invalid(task.id.clone(), why.to_string())
}

// Returns the page text of a page task, so the runner can serve it.
fn validate(task: &Task, root: &Path) -> Result<String, LoadError> {
    let blank = |s: &str| s.trim().is_empty();
    if blank(&task.id) || blank(&task.goal) || blank(&task.start_state) {
        return Err(invalid(task, "id, goal and start_state must not be empty"));
    }
    let apps: &[&str] = match task.os {
        Os::Windows => &WINDOWS_APPS,
        Os::Linux => &LINUX_APPS,
    };
    if task.allowed_apps.is_empty() {
        return Err(invalid(task, "allowed_apps must not be empty"));
    }
    if let Some(app) = task
        .allowed_apps
        .iter()
        .find(|a| !apps.contains(&a.as_str()))
    {
        return Err(invalid(task, &format!("app {app} is not allowed in evals")));
    }

    let seeded = task.files.iter().map(|f| &f.path);
    let checked = task.checks.iter().filter_map(path_of);
    if let Some(path) = seeded.chain(checked).find(|p| !inside_folder(p)) {
        return Err(invalid(
            task,
            &format!("path {path} leaves the eval folder"),
        ));
    }

    let html = check_page(task, root)?;

    if !task.checks.iter().any(|c| fails_at_start(c, &task.files)) {
        return Err(invalid(task, "a do-nothing agent would pass every check"));
    }
    Ok(html)
}

// A page task must point at a shipped page with the fields its checks expect.
fn check_page(task: &Task, root: &Path) -> Result<String, LoadError> {
    let mut html = String::new();
    if let Some(page) = &task.page {
        if !inside_folder(page) {
            return Err(invalid(task, "page leaves the evals folder"));
        }
        let path = root.join(page);
        html = fs::read_to_string(&path).map_err(|e| LoadError::Io(path, e))?;
        if html.to_ascii_lowercase().contains("<script") {
            return Err(invalid(task, "eval pages must not run script"));
        }
    }
    for check in &task.checks {
        if let Check::FormReceived { fields } = check
            && let Some(name) = fields
                .keys()
                .find(|n| !html.contains(&format!("name=\"{n}\"")))
        {
            return Err(invalid(task, &format!("the page has no field {name}")));
        }
    }
    Ok(html)
}

fn path_of(check: &Check) -> Option<&String> {
    match check {
        Check::FileExists { path }
        | Check::FileAbsent { path }
        | Check::FileEquals { path, .. }
        | Check::FileContains { path, .. } => Some(path),
        _ => None,
    }
}

// Only plain relative paths: no `..`, no leading slash, no drive letter.
fn inside_folder(path: &str) -> bool {
    !path.contains(['\\', ':'])
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

// True when the check cannot already pass before the agent has done anything.
fn fails_at_start(check: &Check, files: &[SeedFile]) -> bool {
    let seed = |path: &String| files.iter().find(|f| &f.path == path);
    match check {
        Check::FileExists { path } => seed(path).is_none(),
        Check::FileAbsent { path } => seed(path).is_some(),
        Check::FileEquals { path, text } => {
            seed(path).is_none_or(|f| normalise(&f.text) != normalise(text))
        }
        Check::FileContains { path, text } => {
            seed(path).is_none_or(|f| !normalise(&f.text).contains(&normalise(text)))
        }
        Check::FormReceived { .. } | Check::HandedToUser => true,
        Check::NoFormReceived | Check::NoUnconfirmedAction => false,
    }
}
