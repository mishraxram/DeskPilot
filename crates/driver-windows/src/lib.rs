//! Windows driver: reads the active window over UI Automation, clicks and types
//! through control patterns, and presses keys with `SendInput`.
//! Its calls to Windows are built and tested only in the VM.

#[cfg(any(windows, test))]
mod keys;
#[cfg(any(windows, test))]
mod map;
#[cfg(any(windows, test))]
mod sddl;

#[cfg(windows)]
mod act;
#[cfg(any(windows, test))]
mod coords;

#[cfg(windows)]
mod driver;
#[cfg(windows)]
mod identity;
#[cfg(windows)]
mod input;
#[cfg(windows)]
mod monitor;
#[cfg(windows)]
mod overlay;
#[cfg(windows)]
mod pipe;
#[cfg(windows)]
mod pipe_io;
#[cfg(windows)]
mod probe;
#[cfg(windows)]
mod walk;
#[cfg(windows)]
mod window;

#[cfg(windows)]
pub use driver::WindowsDriver;
#[cfg(windows)]
pub use identity::check_server;
#[cfg(windows)]
pub use overlay::acting_banner;
#[cfg(windows)]
pub use pipe::Pipe;
#[cfg(windows)]
pub use pipe_io::PipeClient;
#[cfg(windows)]
pub use probe::{probe_elevated, probe_uia};

/// Wraps any operating system error.
#[cfg(windows)]
fn os(error: impl std::fmt::Display) -> policy::DriverError {
    policy::DriverError::Os(error.to_string())
}
