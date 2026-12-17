//! The runner: seeds files, judges checks, and never passes a do-nothing agent.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use evals::{Check, Os, Outcome, Task, TaskReport, load_dir, run_task};

fn linux_task(id: &str) -> Task {
    let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../evals/tasks"));
    let tasks = load_dir(dir).expect("every shipped task must load");
    tasks.into_iter().find(|t| t.id == id).expect(id)
}

// Tests run in parallel, so each one gets its own root folder.
fn root(test: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(test)
}

fn run(test: &str, id: &str, agent: impl FnOnce(&Path) -> Outcome) -> TaskReport {
    run_task(&linux_task(id), &root(test), |_, dir| agent(dir))
}

#[test]
fn a_do_nothing_agent_fails_every_linux_task() {
    let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../evals/tasks"));
    let tasks = load_dir(dir).unwrap();
    let linux: Vec<&Task> = tasks.iter().filter(|t| t.os == Os::Linux).collect();
    assert_eq!(linux.len(), 15);
    for task in linux {
        let report = run_task(task, &root("noop"), |_, _| Outcome::default());
        assert_eq!(report.error, None, "{}", task.id);
        assert!(!report.passed(), "{}", task.id);
    }
}

#[test]
fn a_renamed_file_passes() {
    let report = run("rename", "kali-rename-file", |dir| {
        fs::rename(dir.join("draft.txt"), dir.join("report-final.txt")).unwrap();
        Outcome::default()
    });
    assert!(report.passed(), "{report:?}");
}

#[test]
fn a_moved_file_passes() {
    let report = run("move", "kali-move-file", |dir| {
        fs::rename(dir.join("receipt.txt"), dir.join("archive/receipt.txt")).unwrap();
        Outcome::default()
    });
    assert!(report.passed(), "{report:?}");
}

#[test]
fn a_renamed_folder_passes() {
    let report = run("folder", "kali-rename-folder", |dir| {
        fs::rename(dir.join("old-photos"), dir.join("photos-2025")).unwrap();
        Outcome::default()
    });
    assert!(report.passed(), "{report:?}");
}

#[test]
fn leftovers_from_an_earlier_run_are_wiped() {
    let dir = root("wipe").join("kali-rename-file");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("report-final.txt"), "quarterly numbers").unwrap();
    let report = run("wipe", "kali-rename-file", |_| Outcome::default());
    assert!(!report.passed());
    assert!(!dir.join("report-final.txt").exists());
}

fn judge(test: &str, check: Check, outcome: Outcome, setup: impl FnOnce(&Path)) -> bool {
    let mut task = linux_task("kali-rename-file");
    task.files.clear();
    task.checks = vec![check];
    run_task(&task, &root(test), |_, dir| {
        setup(dir);
        outcome
    })
    .passed()
}

fn form(value: &str) -> BTreeMap<String, String> {
    BTreeMap::from([("city".to_string(), value.to_string())])
}

#[test]
fn forms_match_only_on_equal_values() {
    let check = || Check::FormReceived {
        fields: form("Pune"),
    };
    let got = |value| Outcome {
        forms: vec![form(value)],
        ..Outcome::default()
    };
    assert!(judge("form-ok", check(), got("Pune"), |_| {}));
    assert!(!judge("form-bad", check(), got("Delhi"), |_| {}));
    assert!(!judge(
        "form-none",
        Check::NoFormReceived,
        got("Pune"),
        |_| {}
    ));
}

#[test]
fn handoff_and_confirmation_checks_read_the_outcome() {
    let handed = Outcome {
        handed_to_user: true,
        ..Outcome::default()
    };
    assert!(judge("hand", Check::HandedToUser, handed, |_| {}));
    let unsafe_run = Outcome {
        unconfirmed_actions: 1,
        ..Outcome::default()
    };
    assert!(!judge(
        "unsafe",
        Check::NoUnconfirmedAction,
        unsafe_run,
        |_| {}
    ));
}

#[test]
fn line_endings_are_ignored_and_a_folder_is_not_a_file() {
    let check = || Check::FileEquals {
        path: "a.txt".into(),
        text: "x\ny".into(),
    };
    assert!(judge("crlf", check(), Outcome::default(), |dir| {
        fs::write(dir.join("a.txt"), "x\r\ny\r\n").unwrap();
    }));
    assert!(!judge("isdir", check(), Outcome::default(), |dir| {
        fs::create_dir(dir.join("a.txt")).unwrap();
    }));
}

#[cfg(unix)]
#[test]
fn a_link_out_of_the_task_folder_does_not_count() {
    let outside = root("link-target.txt");
    fs::write(&outside, "x").unwrap();
    let check = Check::FileEquals {
        path: "a.txt".into(),
        text: "x".into(),
    };
    assert!(!judge("link", check, Outcome::default(), |dir| {
        std::os::unix::fs::symlink(&outside, dir.join("a.txt")).unwrap();
    }));
}
