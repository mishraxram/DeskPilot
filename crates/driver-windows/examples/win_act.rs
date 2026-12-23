//! Drives the Windows driver through the policy against a test app. Every approval is read
//! from stdin (a person, or the test script in the disposable VM). It never approves anything
//! itself, and it stops unless `DESKPILOT_VM=1` is set on a QEMU machine.
//!
//! `win_act <app.exe> [wait-seconds]`. The app needs a "Press me" button that adds a
//! "Clicked" button, a "Note" field and a "Password" field.

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use contract::{Action, ActionKind, AppScope, Expectation, Key, Role, Target, TaskId};
    use driver_windows::WindowsDriver;
    use policy::{Approval, Approver, Driver, Mode, Outcome, Policy, Proposal, Safety};
    use std::io::{BufRead, Write};
    use std::thread::sleep;
    use std::time::{Duration, Instant};

    /// Only the word "yes" allows.
    struct Stdin;

    impl Approver for Stdin {
        fn ask(&mut self, action: &Action) -> Approval {
            println!("APPROVE? {:?} on {:?}", action.kind, action.target.name);
            let start = Instant::now();
            let mut line = String::new();
            let read = std::io::stdin().lock().read_line(&mut line);
            if start.elapsed() > action.timeout {
                Approval::TimedOut
            } else if read.is_ok() && line.trim() == "yes" {
                Approval::Yes
            } else {
                Approval::No
            }
        }
        fn ask_switch(&mut self, app: &str, timeout: Duration) -> Approval {
            println!("APPROVE? switch window to {app:?}");
            let start = Instant::now();
            let mut line = String::new();
            let read = std::io::stdin().lock().read_line(&mut line);
            if start.elapsed() > timeout {
                Approval::TimedOut
            } else if read.is_ok() && line.trim() == "yes" {
                Approval::Yes
            } else {
                Approval::No
            }
        }
    }

    let bios = std::process::Command::new("reg")
        .args(["query", r"HKLM\HARDWARE\DESCRIPTION\System\BIOS"])
        .args(["/v", "SystemManufacturer"])
        .output()?;
    let qemu = String::from_utf8_lossy(&bios.stdout).contains("QEMU");
    if std::env::var("DESKPILOT_VM").as_deref() != Ok("1") || !qemu {
        return Err("real input: run only in the test VM, with DESKPILOT_VM=1".into());
    }
    let mut args = std::env::args().skip(1);
    let app = args
        .next()
        .ok_or("usage: win_act <app.exe> [wait-seconds]")?;
    let wait = args.next().map_or(Ok(5), |w| w.parse())?;
    // The key that started this program must land before the monitor listens.
    sleep(Duration::from_secs(wait));

    let scope = AppScope { apps: vec![app] };
    let safety = Safety::default();
    let mut driver = WindowsDriver::new(safety.clone(), || println!("stopped by Esc Esc"))?;
    let timeout = Duration::from_secs(30);
    let mut policy = Policy::new(
        Mode::Review,
        scope.clone(),
        Box::new(Stdin),
        TaskId(1),
        timeout,
    )
    .guarded(safety);

    // Observe, propose one step, ask, then act. `between` runs after the approval.
    let mut step = |driver: &mut WindowsDriver,
                    (role, name): (Role, &str),
                    kind: ActionKind,
                    between: &dyn Fn(&mut WindowsDriver),
                    twice: bool|
     -> Option<Duration> {
        let seen = match driver.observe(&scope) {
            Ok(seen) => seen,
            Err(error) => {
                println!("observe: {error:?}");
                return None;
            }
        };
        let Some(element) = seen
            .elements
            .iter()
            .find(|e| e.role == role && e.name == name)
        else {
            println!("element not found: {name}");
            return None;
        };
        let expect = match &kind {
            ActionKind::TypeText(text) => Expectation::TargetValue(text.clone()),
            _ => Expectation::Present(role, name.to_string()),
        };
        let proposal = Proposal {
            window: seen.window.clone(),
            observation_id: seen.id,
            kind,
            target: Target {
                id: element.id,
                role: element.role,
                name: element.name.clone(),
            },
            expect,
        };
        let approved = match policy.authorize(proposal, &seen) {
            Ok(Outcome::Run(approved)) => approved,
            other => {
                println!("not run: {other:?}");
                return None;
            }
        };
        between(driver);
        let start = Instant::now();
        let result = driver.act(&approved);
        let took = start.elapsed();
        println!("driver: {result:?} in {took:?}");
        if twice {
            println!("again, expect Duplicate: {:?}", driver.act(&approved));
        }
        result.is_ok().then_some(took)
    };

    // The value of the first element with this name, after a fresh look.
    let look = |driver: &mut WindowsDriver, name: &str| {
        sleep(Duration::from_millis(500));
        driver.observe(&scope).ok().and_then(|seen| {
            let found = seen.elements.into_iter().find(|e| e.name == name);
            found.map(|e| e.value.unwrap_or_default())
        })
    };
    let send = |what: &str| {
        println!("SEND {what}");
        let _ = std::io::stdout().flush();
        sleep(Duration::from_secs(8));
    };
    let button = (Role::Button, "Press me");
    let note = (Role::TextField, "Note");
    let text = "hello भेजें";
    let typed = || ActionKind::TypeText(text.to_string());
    let tab = || ActionKind::PressKey {
        key: Key::Tab,
        ctrl: false,
        alt: false,
        shift: false,
    };

    println!("1. click; expect Ok, then Duplicate, and a Clicked button");
    step(&mut driver, button, ActionKind::Click, &|_| {}, true);
    println!(
        "   Clicked present: {}",
        look(&mut driver, "Clicked").is_some()
    );
    println!("2. type; expect Ok and the same text back");
    step(&mut driver, note, typed(), &|_| {}, false);
    println!("   Note = {:?}", look(&mut driver, "Note"));
    println!("3. Tab; expect Ok");
    step(&mut driver, note, tab(), &|_| {}, false);
    println!("4. type into Password; expect not run");
    let password = (Role::TextField, "Password");
    step(&mut driver, password, typed(), &|_| {}, false);
    println!("5. look again before acting; expect Stale");
    let again = |d: &mut WindowsDriver| drop(d.observe(&scope));
    step(&mut driver, button, ActionKind::Click, &again, false);

    println!("6. timing");
    for (label, target, kind) in [
        ("click", button, ActionKind::Click),
        ("type", note, typed()),
    ] {
        let mut took: Vec<Duration> = (0..10)
            .filter_map(|_| step(&mut driver, target, kind.clone(), &|_| {}, false))
            .collect();
        took.sort();
        if let (Some(p50), Some(p95)) = (took.get(took.len() / 2), took.last()) {
            println!("TIMING {label}: n={} p50={p50:?} p95={p95:?}", took.len());
        }
    }

    println!("7. real mouse moves after approval; expect UserInput");
    let mouse = |_: &mut WindowsDriver| send("mouse");
    step(&mut driver, button, ActionKind::Click, &mouse, false);
    println!("8. Esc Esc after approval; expect Stopped");
    let escape = |_: &mut WindowsDriver| send("escape");
    step(&mut driver, button, ActionKind::Click, &escape, false);
    println!("DONE");
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    println!("win_act runs on Windows only");
}
