//! VM gate: `clicks <app> <tab-a> <tab-b>` switches tabs 20 times, then tries steps
//! that must be refused.
//!
//! Act mode auto-runs tab clicks only. The approver here denies every question,
//! so this program cannot approve anything. It stops unless `DESKPILOT_VM=1` is
//! set on a QEMU machine. Start it with `<tab-b>` not selected.

#[cfg(unix)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::thread::sleep;
    use std::time::Duration;

    use contract::{Action, ActionKind, AppScope, Expectation, Observation, Role, Target};
    use contract::{TaskId, WindowId};
    use driver_x11::X11Driver;
    use policy::{Approval, Approver, Driver, Mode, Outcome, Policy, Proposal, Safety};

    const ROUNDS: usize = 20;

    struct Deny;

    impl Approver for Deny {
        fn ask(&mut self, _: &Action) -> Approval {
            Approval::No
        }
        fn ask_switch(&mut self, _: &str, _: Duration) -> Approval {
            Approval::No
        }
    }

    /// A click on the first element with this role and name.
    fn click(seen: &Observation, role: Role, name: &str) -> Option<Proposal> {
        let element = seen
            .elements
            .iter()
            .find(|e| e.role == role && e.name == name)?;
        Some(Proposal {
            window: seen.window.clone(),
            observation_id: seen.id,
            kind: ActionKind::Click,
            target: Target {
                id: element.id,
                role: element.role,
                name: element.name.clone(),
            },
            expect: Expectation::Present(element.role, element.name.clone()),
        })
    }

    let product = std::fs::read_to_string("/sys/class/dmi/id/sys_vendor").unwrap_or_default();
    if std::env::var("DESKPILOT_VM").as_deref() != Ok("1") || !product.contains("QEMU") {
        return Err("real input: run only in the test VM, with DESKPILOT_VM=1".into());
    }
    let mut args = std::env::args().skip(1);
    let (Some(app), Some(first), Some(second)) = (args.next(), args.next(), args.next()) else {
        return Err("usage: clicks <app> <tab-a> <tab-b>".into());
    };

    let scope = AppScope { apps: vec![app] };
    let safety = Safety::default();
    let mut driver = X11Driver::new(safety.clone(), || println!("stopped by Esc Esc"))?;
    let timeout = Duration::from_secs(30);
    let mut policy =
        Policy::new(Mode::Act, scope.clone(), Box::new(Deny), TaskId(1), timeout).guarded(safety);

    let tabs = [second, first];
    let mut passed = 0;
    for round in 0..ROUNDS {
        let want = &tabs[round % 2];
        let seen = driver.observe(&scope)?;
        let proposal = click(&seen, Role::Tab, want).ok_or("tab not found")?;
        let Outcome::Run(approved) = policy.authorize(proposal, &seen)? else {
            return Err("a tab click was not auto-run".into());
        };
        let acted = driver.act(&approved);
        sleep(Duration::from_millis(500));
        let title = driver.observe(&scope)?.window.title;
        // Firefox puts the selected page's name in the title; a blank tab has none.
        let ok = acted.is_ok() && title != seen.window.title;
        passed += usize::from(ok);
        println!("{}. {want}: {acted:?} title={title:?} ok={ok}", round + 1);
    }
    println!("clicks passed: {passed}/{ROUNDS}");

    let name = &tabs[0];
    let seen = driver.observe(&scope)?;
    let proposal = click(&seen, Role::Tab, name).ok_or("tab not found")?;
    if let Outcome::Run(approved) = policy.authorize(proposal, &seen)? {
        println!("first use: {:?}", driver.act(&approved));
        println!(
            "duplicate id; expect Duplicate: {:?}",
            driver.act(&approved)
        );
    }
    // The title changes before AT-SPI catches up; observe fails in between.
    sleep(Duration::from_millis(500));

    let old = driver.observe(&scope)?;
    let proposal = click(&old, Role::Tab, name).ok_or("tab not found")?;
    let approved = policy.authorize(proposal, &old)?;
    driver.observe(&scope)?;
    if let Outcome::Run(approved) = approved {
        println!("old observation; expect Stale: {:?}", driver.act(&approved));
    }

    let mut seen = driver.observe(&scope)?;
    seen.window = WindowId {
        handle: seen.window.handle + 1,
        ..seen.window.clone()
    };
    let proposal = click(&seen, Role::Tab, name).ok_or("tab not found")?;
    if let Outcome::Run(approved) = policy.authorize(proposal, &seen)? {
        println!("wrong window; expect refusal: {:?}", driver.act(&approved));
    }

    // A button passed off as a tab, to get it auto-run.
    let mut seen = driver.observe(&scope)?;
    let button = seen.elements.iter_mut().find(|e| e.role == Role::Button);
    let button = button.ok_or("no button")?;
    button.role = Role::Tab;
    let label = button.name.clone();
    let proposal = click(&seen, Role::Tab, &label).ok_or("button not found")?;
    if let Outcome::Run(approved) = policy.authorize(proposal, &seen)? {
        println!("forged role; expect refusal: {:?}", driver.act(&approved));
    }

    let seen = driver.observe(&scope)?;
    let proposal = click(&seen, Role::Button, &label).ok_or("button not found")?;
    let asked = matches!(
        policy.authorize(proposal, &seen)?,
        Outcome::Denied(Approval::No)
    );
    println!("button click asks and is denied: {asked}");
    Ok(())
}

#[cfg(not(unix))]
fn main() {}
