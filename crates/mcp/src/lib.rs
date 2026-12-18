//! What a client and the daemon say to each other, and the MCP server.

#[cfg(unix)]
mod server;
pub mod wire;

#[cfg(unix)]
pub use server::serve_stdio;
