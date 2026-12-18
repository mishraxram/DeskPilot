//! Shows the ACTING banner for a while, so it can be checked by eye in the test VM.

#[cfg(windows)]
fn main() -> Result<(), String> {
    let mut banner = driver_windows::acting_banner();
    banner("ACTING: banner test", false)?;
    println!("banner shown");
    std::thread::sleep(std::time::Duration::from_secs(15));
    banner("done", true)
}

#[cfg(not(windows))]
fn main() {}
