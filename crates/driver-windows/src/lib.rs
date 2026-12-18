//! Windows driver: reads the active window over UI Automation. It cannot act yet.
//! Its calls to Windows are built and tested only in the VM.

#[cfg(any(windows, test))]
mod map;

#[cfg(windows)]
mod driver;
#[cfg(windows)]
mod monitor;
#[cfg(windows)]
mod walk;
#[cfg(windows)]
mod window;

#[cfg(windows)]
pub use driver::WindowsDriver;

/// Wraps any operating system error.
#[cfg(windows)]
fn os(error: impl std::fmt::Display) -> policy::DriverError {
    policy::DriverError::Os(error.to_string())
}
