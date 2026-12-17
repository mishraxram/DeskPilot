//! `cargo xtask eval`: runs the eval tasks for one OS.

use std::path::Path;
use std::process::ExitCode;

use evals::{Os, Outcome, load_dir, run_task};

/// Prints one line per task. Fails only when tasks cannot load or be set up;
/// a failed task is a result, not an error.
pub fn eval(os: Os) -> ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let tasks = match load_dir(&root.join("evals/tasks")) {
        Ok(tasks) => tasks,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let runs = root.join("target/evals");
    let (mut total, mut passed, mut errors) = (0, 0, 0);
    for task in tasks.iter().filter(|t| t.os == os) {
        // No agent is connected yet, so this measures the empty baseline.
        let report = run_task(task, &runs, |_, _, _| Outcome::default());
        total += 1;
        if let Some(error) = &report.error {
            errors += 1;
            println!("ERROR {}: {error}", report.id);
        } else if report.passed() {
            passed += 1;
            println!("PASS  {}", report.id);
        } else {
            println!("FAIL  {}: {}", report.id, report.failures.join("; "));
        }
    }
    println!("empty-agent baseline: {total} tasks, {passed} passed, {errors} runner errors");
    if errors == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
