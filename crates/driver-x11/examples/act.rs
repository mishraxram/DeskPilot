//! VM check: `act <app> <menu> <terminal-app> <pointer-button>` types into the
//! app's text field, clicks one menu, then clicks a button named `<pointer-button>`.
//!
//! Pick a button the app draws itself with no AT-SPI action for the last step,
//! or it takes the AT-SPI action and does not exercise the pointer fallback.
//! A person runs it inside the test VM and answers every approval. It never
//! approves anything itself, and it stops unless `DESKPILOT_VM=1` is set on a
//! QEMU machine.

#[cfg(unix)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::io::BufRead;
    use std::thread::sleep;
    use std::time::{Duration, Instant};

    use contract::{Action, ActionKind, AppScope, Expectation, Observation, Role, Target};
    use contract::{TaskId, WindowId};
    use driver_x11::X11Driver;
    use policy::{Approval, Approver, Driver, Mode, Outcome, Policy, Proposal, Safety};

    /// Time the user gets to click the app window again.
    const REFOCUS: Duration = Duration::from_secs(5);

    /// Asks the person at the terminal. Only the word "yes" allows.
    struct Terminal;

    impl Approver for Terminal {
        fn ask(&mut self, action: &Action) -> Approval {
            println!(
                "APPROVE? {action:#?}\ntype yes within {:?}:",
                action.timeout
            );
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
            println!("APPROVE? switch window to {app:?} within {timeout:?}:");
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

    let product = std::fs::read_to_string("/sys/class/dmi/id/sys_vendor").unwrap_or_default();
    if std::env::var("DESKPILOT_VM").as_deref() != Ok("1") || !product.contains("QEMU") {
        return Err("real input: run only in the test VM, with DESKPILOT_VM=1".into());
    }
    let mut args = std::env::args().skip(1);
    let (Some(app), Some(menu), Some(terminal), Some(pointer)) =
        (args.next(), args.next(), args.next(), args.next())
    else {
        return Err("usage: act <app> <menu> <terminal-app> <pointer-button>".into());
    };

    let scope = AppScope { apps: vec![app] };
    let safety = Safety::default();
    let mut driver = X11Driver::new(safety.clone(), || println!("stopped by Esc Esc"))?;
    // The terminal running this is still the active window.
    let apps = vec![terminal];
    let refused = driver.observe(&AppScope { apps }).err();
    println!("0. terminal in scope; expect OutOfScope: {refused:?}");
    let timeout = Duration::from_secs(30);
    let mut policy = Policy::new(
        Mode::Review,
        scope.clone(),
        Box::new(Terminal),
        TaskId(1),
        timeout,
    )
    .guarded(safety);

    // Observe, propose one step on the first element of `role`, ask, then act.
    let mut step = |role: Role,
                    name: Option<&str>,
                    kind: ActionKind,
                    expect: Expectation,
                    forge: fn(&mut Observation)|
     -> Result<(), Box<dyn std::error::Error>> {
        println!("click the app window now");
        sleep(REFOCUS);
        let mut seen = driver.observe(&scope)?;
        forge(&mut seen);
        let element = seen
            .elements
            .iter()
            .find(|e| e.role == role && name.is_none_or(|n| e.name == n))
            .ok_or("element not found")?;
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
        let Outcome::Run(approved) = policy.authorize(proposal, &seen)? else {
            println!("not run");
            return Ok(());
        };
        // No click here: touching the mouse now would pause the agent.
        println!("driver: {:?}", driver.act(&approved));
        Ok(())
    };

    let text = "hello भेजें";
    let typed = || ActionKind::TypeText(text.to_string());
    let shows = || Expectation::TargetValue(text.to_string());

    println!("1. type; expect Ok");
    step(Role::TextField, None, typed(), shows(), |_| {})?;
    println!("2. click menu; expect Ok; check by eye that the menu opened");
    let open = Expectation::Present(Role::Submenu, menu.clone());
    step(Role::Submenu, Some(&menu), ActionKind::Click, open, |_| {})?;
    println!("3. forged role; expect TargetMismatch (press Escape first)");
    // Picked by the forged role; the driver's own observation still says menu item.
    step(
        Role::Button,
        Some(&menu),
        ActionKind::Click,
        shows(),
        |seen| {
            for element in &mut seen.elements {
                if element.role == Role::Submenu {
                    element.role = Role::Button;
                }
            }
        },
    )
    .unwrap_or_else(|error| println!("{error}"));
    println!("4. forged window; expect WindowChanged");
    step(Role::TextField, None, typed(), shows(), |seen| {
        seen.window = WindowId {
            handle: seen.window.handle + 1,
            ..seen.window.clone()
        };
    })?;
    println!("5. click button {pointer:?}; expect Ok; check by eye that it worked");
    let present = Expectation::Present(Role::Button, pointer.clone());
    step(
        Role::Button,
        Some(&pointer),
        ActionKind::Click,
        present,
        |_| {},
    )?;

    let seen = driver.observe(&scope)?;
    let held = seen
        .elements
        .iter()
        .any(|e| e.value.as_deref() == Some(text));
    // False can also mean the tree walk did not report the field's value.
    println!("text verified: {held}");
    Ok(())
}

#[cfg(not(unix))]
fn main() {}
