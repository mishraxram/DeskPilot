//! The local socket clients reach the daemon on. Current user only.

use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::time::Duration;

use crate::{Daemon, answer};

/// Listen on `path`, refusing to take over from a daemon that is running.
///
/// The file is readable by its owner only. Keep it in a private directory:
/// there is a moment between creating it and closing its permissions.
pub fn bind(path: &Path) -> io::Result<UnixListener> {
    if UnixStream::connect(path).is_ok() {
        return Err(io::Error::other("another daemon is already listening"));
    }
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let listener = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    Ok(listener)
}

/// Answer clients one at a time, one request per connection.
pub fn serve<W: Write>(listener: UnixListener, daemon: &mut Daemon<W>) {
    for stream in listener.incoming() {
        if let Err(e) = stream.and_then(|stream| answer_socket(stream, daemon)) {
            eprintln!("client: {e}");
        }
    }
}

fn answer_socket<W: Write>(stream: UnixStream, daemon: &mut Daemon<W>) -> io::Result<()> {
    // A silent client must not block the others for ever.
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    answer(&stream, daemon)
}
