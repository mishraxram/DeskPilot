//! Runs one task: fresh folder, seed files, agent, checks.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use crate::check::{Outcome, judge};
use crate::serve::PageServer;
use crate::{Task, inside_folder};

/// The result of one task.
#[derive(Debug, Clone)]
pub struct TaskReport {
    /// Id of the task.
    pub id: String,
    /// Why each failing check failed.
    pub failures: Vec<String>,
    /// Set when the runner itself broke, so the task was never judged.
    pub error: Option<String>,
}

impl TaskReport {
    /// True when the task was judged and every check passed.
    pub fn passed(&self) -> bool {
        self.error.is_none() && self.failures.is_empty()
    }
}

/// Runs one task in `root/<task id>`. That folder is deleted first, so
/// nothing from an earlier run can pass a check.
///
/// A task with a page gets its own local server while the agent runs, and the
/// agent is handed its address. Only that server says which forms were sent.
pub fn run_task(
    task: &Task,
    root: &Path,
    agent: impl FnOnce(&Task, &Path, Option<&str>) -> Outcome,
) -> TaskReport {
    let mut report = TaskReport {
        id: task.id.clone(),
        failures: Vec::new(),
        error: None,
    };
    let dir = root.join(&task.id);
    if let Err(e) = prepare(task, &dir) {
        report.error = Some(format!("cannot set up {}: {e}", dir.display()));
        return report;
    }
    let server = match task.page.as_ref() {
        Some(_) => PageServer::start(task.page_html.clone()).map(Some),
        None => Ok(None),
    };
    let server = match server {
        Ok(server) => server,
        Err(e) => {
            report.error = Some(format!("cannot start the page server: {e}"));
            return report;
        }
    };
    let outcome = agent(task, &dir, server.as_ref().map(|s| s.url.as_str()));
    let forms = match server.map(PageServer::finish).transpose() {
        Ok(forms) => forms.unwrap_or_default(),
        Err(e) => {
            report.error = Some(e.to_string());
            return report;
        }
    };
    report.failures = task
        .checks
        .iter()
        .filter_map(|check| judge(check, &dir, &outcome, &forms).err())
        .collect();
    report
}

fn prepare(task: &Task, dir: &Path) -> io::Result<()> {
    // The id names the folder we delete, so it must not point anywhere else.
    if !inside_folder(&task.id) {
        return Err(io::Error::new(ErrorKind::InvalidInput, "unsafe task id"));
    }
    match fs::remove_dir_all(dir) {
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    fs::create_dir_all(dir)?;
    for file in &task.files {
        let path = dir.join(&file.path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, &file.text)?;
    }
    Ok(())
}
