//! Read-only checks for `deskpilot doctor`. No input is sent and nothing is watched.

use atspi::AccessibilityConnection;
use futures_lite::future::block_on;
use x11rb::connection::RequestConnection;
use x11rb::protocol::xtest;

/// Whether the X server answers and has XTEST.
pub fn probe_x11() -> Result<bool, String> {
    let (connection, _) = x11rb::connect(None).map_err(|e| e.to_string())?;
    let found = connection
        .extension_information(xtest::X11_EXTENSION_NAME)
        .map_err(|e| e.to_string())?;
    Ok(found.is_some())
}

/// Whether the accessibility bus answers.
pub fn probe_accessibility() -> Result<(), String> {
    block_on(AccessibilityConnection::new())
        .map(drop)
        .map_err(|e| e.to_string())
}
