//! Prints what the Windows driver sees, and how long each read took.
//! Usage: win_observe <app.exe> [wait-seconds] [runs]

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use contract::AppScope;
    use driver_windows::WindowsDriver;
    use policy::{Driver, Safety};
    use std::time::{Duration, Instant};

    let mut args = std::env::args().skip(1);
    let app = args
        .next()
        .ok_or("usage: win_observe <app.exe> [wait-seconds] [runs]")?;
    let wait: u64 = args.next().map_or(Ok(0), |s| s.parse())?;
    let runs: usize = args.next().map_or(Ok(1), |s| s.parse())?;
    // Time to bring the app to the front.
    std::thread::sleep(Duration::from_secs(wait));
    let mut driver = WindowsDriver::new(Safety::default(), || {})?;
    let scope = AppScope { apps: vec![app] };
    let mut times = Vec::new();
    let mut last = None;
    for _ in 0..runs.max(1) {
        let start = Instant::now();
        last = Some(driver.observe(&scope)?);
        times.push(start.elapsed());
    }
    if let Some(seen) = last {
        for e in &seen.elements {
            println!(
                "{:?} {:?} value={:?} {:?}",
                e.role, e.name, e.value, e.bounds
            );
        }
        println!(
            "elements={} truncated={}",
            seen.elements.len(),
            seen.truncated
        );
    }
    times.sort();
    let at = |percent: usize| times[(times.len() * percent).div_ceil(100) - 1];
    println!("runs={} p50={:?} p95={:?}", times.len(), at(50), at(95));
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    println!("win_observe runs on Windows only");
}
