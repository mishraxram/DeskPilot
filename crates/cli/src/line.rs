//! One client, one request line in, one response line out. Same on every system.

use std::io::{self, BufRead, BufReader, Read, Write};

use mcp::wire::{MAX_REQUEST_BYTES, Request, Response};

use crate::Daemon;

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

/// Answer the one request on `stream`: the socket on Linux, the pipe on Windows.
pub fn answer<W: Write>(mut stream: impl Read + Write, daemon: &mut Daemon<W>) -> io::Result<()> {
    let mut reader = BufReader::new(&mut stream);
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
