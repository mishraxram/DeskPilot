//! Spike: print the buttons of one running app through AT-SPI and time it. Read only.
//!
//! Run it only inside the Kali VM: `x11-tree <app-name> [runs]`.

#[cfg(unix)]
mod linux;

#[cfg(unix)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    futures_lite::future::block_on(linux::run())
}

#[cfg(not(unix))]
fn main() {
    eprintln!("x11-tree works only on Linux");
}
