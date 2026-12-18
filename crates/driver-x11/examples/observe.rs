//! VM check: `observe <app> [runs]` prints the active window's elements and read times.

#[cfg(unix)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::time::Instant;

    use contract::AppScope;
    use driver_x11::X11Driver;
    use policy::{Driver, Safety};

    let mut args = std::env::args().skip(1);
    let app = args.next().ok_or("usage: observe <app> [runs]")?;
    let runs: usize = args.next().map_or(Ok(1), |text| text.parse())?;
    let scope = AppScope { apps: vec![app] };
    let mut driver = X11Driver::new(Safety::default(), || {})?;
    // Time to click the window that should be read.
    std::thread::sleep(std::time::Duration::from_secs(3));
    let mut times = Vec::new();
    for run in 0..runs.max(1) {
        let start = Instant::now();
        let seen = driver.observe(&scope)?;
        times.push(start.elapsed());
        if run == 0 {
            println!("{:?} truncated: {}", seen.window, seen.truncated);
            for element in &seen.elements {
                println!("{element:?}");
            }
            println!("elements: {}", seen.elements.len());
        }
    }
    times.sort();
    let rank = |percent: usize| times[(times.len() * percent).div_ceil(100) - 1];
    println!(
        "runs: {}, p50: {:?}, p95: {:?}",
        times.len(),
        rank(50),
        rank(95)
    );
    Ok(())
}

#[cfg(not(unix))]
fn main() {}
