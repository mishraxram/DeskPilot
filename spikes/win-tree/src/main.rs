//! Spike: print the buttons of one window through UI Automation and time it. Read only.
//!
//! Run it only inside the Windows VM: `win-tree <part-of-window-title> [runs]`.

#[cfg(windows)]
mod windows;

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    windows::run()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("win-tree works only on Windows");
}
