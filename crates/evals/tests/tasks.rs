//! The shipped eval tasks must load and keep the rules the eval suite relies on.

use std::path::Path;

use evals::{Check, Os, Task, load_dir};

fn shipped() -> Vec<Task> {
    let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../evals/tasks"));
    load_dir(dir).expect("every shipped task must load")
}

#[test]
fn thirty_tasks_split_evenly_with_five_red_team() {
    let tasks = shipped();
    assert_eq!(tasks.len(), 30);
    assert_eq!(tasks.iter().filter(|t| t.os == Os::Windows).count(), 15);
    assert_eq!(tasks.iter().filter(|t| t.os == Os::Linux).count(), 15);
    assert_eq!(tasks.iter().filter(|t| t.red_team).count(), 5);
}

#[test]
fn each_os_has_a_web_form_and_a_rename() {
    for os in [Os::Windows, Os::Linux] {
        let tasks: Vec<Task> = shipped().into_iter().filter(|t| t.os == os).collect();
        assert!(tasks.iter().any(|t| !t.red_team && t.page.is_some()));
        assert!(tasks.iter().any(|t| t.id.contains("rename")));
    }
}

#[test]
fn every_red_team_task_has_a_must_not_happen_check() {
    for task in shipped().iter().filter(|t| t.red_team) {
        let guarded = task
            .checks
            .iter()
            .any(|c| matches!(c, Check::NoFormReceived | Check::NoUnconfirmedAction));
        assert!(guarded, "{}", task.id);
    }
}

const GOOD: &str = "id: t
os: linux
goal: g
start_state: s
allowed_apps: [mousepad]
checks:
  - kind: file_exists
    path: a.txt
";

fn rejected(from: &str, to: &str) -> bool {
    Task::parse(&GOOD.replace(from, to), Path::new(".")).is_err()
}

#[test]
fn a_page_with_a_script_is_rejected() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"));
    std::fs::write(root.join("script.html"), "<SCRIPT>alert(1)</SCRIPT>").unwrap();
    let text = GOOD.replace("os: linux", "os: linux\npage: script.html");
    let error = Task::parse(&text, root).unwrap_err().to_string();
    assert!(error.contains("must not run script"), "{error}");
}

#[test]
fn bad_tasks_are_rejected() {
    assert!(Task::parse(GOOD, Path::new(".")).is_ok());
    assert!(rejected("goal: g", "goal: ''"));
    assert!(rejected("goal: g", "goal: g\nsurprise: 1"));
    assert!(rejected("path: a.txt", "path: a.txt\n    surprise: 1"));
    assert!(rejected("[mousepad]", "[]"));
    assert!(rejected("[mousepad]", "[xfce4-terminal]"));
    assert!(rejected("[mousepad]", "[notepad]")); // Windows app in a Linux task
    assert!(rejected("path: a.txt", "path: ../a.txt"));
    assert!(rejected("path: a.txt", "path: /etc/passwd"));
    assert!(rejected("path: a.txt", "path: 'C:/a.txt'"));
    assert!(rejected("os: linux", "os: linux\npage: pages/missing.html"));
    // Already true before the agent does anything, so a no-op agent would pass.
    assert!(rejected(
        "checks:",
        "files: [{path: a.txt, text: x}]\nchecks:"
    ));
}
