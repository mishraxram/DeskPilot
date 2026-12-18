//! What a client and the daemon say to each other, and the MCP server.

mod server;
pub mod wire;

#[cfg(windows)]
pub use server::connect;
pub use server::serve_stdio;
