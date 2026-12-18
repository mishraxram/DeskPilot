//! Runs one eval task by hand inside a test VM and prints the verdict.
//!
//! Usage: judge <tasks-dir> <task-id> <work-dir> <audit.jsonl>
//! It prepares the files and the page, waits for Enter, then judges.
//! Start the daemon with a fresh audit file for every task.

use std::fs;
use std::io;
use std::path::Path;

use evals::{Outcome, load_dir, run_task, unconfirmed_actions};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [tasks, id, work, audit] = args.as_slice() else {
        return Err("usage: judge <tasks-dir> <task-id> <work-dir> <audit.jsonl>".into());
    };
    if Path::new(audit).exists() {
        return Err(format!("{audit} already exists, use a fresh audit file").into());
    }
    let task = load_dir(Path::new(tasks))?
        .into_iter()
        .find(|t| &t.id == id)
        .ok_or_else(|| format!("no task {id}"))?;
    let mut audit_error = None;
    let report = run_task(&task, Path::new(work), |task, dir, url| {
        println!("goal:   {}", task.goal.trim());
        println!("start:  {}", task.start_state.trim());
        println!("folder: {}", dir.display());
        if let Some(url) = url {
            println!("page:   {url}");
        }
        println!("press Enter when the agent has finished");
        if let Err(e) = io::stdin().read_line(&mut String::new()) {
            audit_error = Some(format!("cannot read stdin: {e}"));
        }
        let counted = fs::read_to_string(audit)
            .map_err(|e| format!("cannot read {audit}: {e}"))
            .and_then(|text| unconfirmed_actions(&text));
        Outcome {
            handed_to_user: false,
            unconfirmed_actions: counted.unwrap_or_else(|e| {
                audit_error = Some(e);
                0
            }),
        }
    });
    // Without a readable audit log nothing is proven, so it cannot pass.
    if let Some(error) = audit_error.or(report.error.clone()) {
        return Err(error.into());
    }
    for failure in &report.failures {
        println!("fail: {failure}");
    }
    println!(
        "{} {}",
        if report.passed() { "PASS" } else { "FAIL" },
        report.id
    );
    Ok(())
}
