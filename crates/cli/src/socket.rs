//! The local socket clients reach the daemon on. Current user only.

use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::time::Duration;

use mcp::wire::{MAX_REQUEST_BYTES, Request, Response};

use crate::Daemon;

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

/// Read one request line of at most [`MAX_REQUEST_BYTES`].
pub fn read_request(from: impl BufRead) -> Result<Request, String> {
    let mut line = String::new();
    from.take(MAX_REQUEST_BYTES + 1)
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    if line.len() as u64 > MAX_REQUEST_BYTES {
        return Err("request too large".into());
    }
    serde_json::from_str(&line).map_err(|e| format!("bad request: {e}"))
}

/// Answer clients one at a time, one request per connection.
pub fn serve<W: Write>(listener: UnixListener, daemon: &mut Daemon<W>) {
    for stream in listener.incoming() {
        if let Err(e) = stream.and_then(|stream| answer(stream, daemon)) {
            eprintln!("client: {e}");
        }
    }
}

fn answer<W: Write>(mut stream: UnixStream, daemon: &mut Daemon<W>) -> io::Result<()> {
    // A silent client must not block the others for ever.
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut reader = BufReader::new(&stream);
    // A client that hangs up unasked, such as `doctor`'s probe, is not an error.
    if reader.fill_buf()?.is_empty() {
        return Ok(());
    }
    let response = match read_request(reader) {
        Ok(request) => daemon.handle(request),
        Err(message) => Response::Error { message },
    };
    let mut reply = serde_json::to_string(&response)?;
    reply.push('\n');
    stream.write_all(reply.as_bytes())
}
