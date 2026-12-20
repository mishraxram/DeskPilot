//! Prints how much user input the pause monitor has counted. Read-only: it
//! keeps a number, never which key. `inputs <seconds>`, run it in the test VM.

#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let seconds: u64 = std::env::args()
        .nth(1)
        .ok_or("usage: inputs <seconds>")?
        .parse()?;
    let safety = policy::Safety::default();
    let on_stop = || println!("stopped by Esc Esc");
    let _driver = driver_x11::X11Driver::new(safety.clone(), on_stop)?;
    for second in 1..=seconds {
        std::thread::sleep(std::time::Duration::from_secs(1));
        println!(
            "t={second} inputs={} stopped={}",
            safety.inputs(),
            safety.is_stopped()
        );
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn main() {}
