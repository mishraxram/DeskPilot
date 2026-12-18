//! Where the daemon listens: a Unix socket on Linux, a named pipe on Windows.

use std::path::PathBuf;

use anyhow::Context;

/// The current user's default socket, `$XDG_RUNTIME_DIR/deskpilot.sock`.
#[cfg(unix)]
pub fn default_socket() -> anyhow::Result<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .context("XDG_RUNTIME_DIR is not set; no safe place for the socket")?;
    Ok(PathBuf::from(runtime).join("deskpilot.sock"))
}

/// The current user's default pipe, `\\.\pipe\deskpilot-%USERNAME%`.
#[cfg(windows)]
pub fn default_socket() -> anyhow::Result<PathBuf> {
    let user = std::env::var("USERNAME").context("USERNAME is not set; no pipe name")?;
    Ok(format!(r"\\.\pipe\deskpilot-{user}").into())
}
