//! Command line client.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

/// DeskPilot desktop agent.
#[derive(Parser)]
#[command(name = "deskpilot", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Serve MCP on stdin and stdout, forwarding to a running deskpilotd.
    Mcp {
        /// Daemon socket. Default: $XDG_RUNTIME_DIR/deskpilot.sock.
        #[arg(long)]
        socket: Option<PathBuf>,
    },
}

#[cfg(unix)]
fn main() -> anyhow::Result<()> {
    let Command::Mcp { socket } = Cli::parse().command;
    let socket = match socket {
        Some(path) => path,
        None => {
            let runtime = std::env::var_os("XDG_RUNTIME_DIR")
                .ok_or_else(|| anyhow::anyhow!("XDG_RUNTIME_DIR is not set; pass --socket"))?;
            PathBuf::from(runtime).join("deskpilot.sock")
        }
    };
    Ok(mcp::serve_stdio(socket)?)
}

#[cfg(not(unix))]
fn main() -> anyhow::Result<()> {
    Cli::parse();
    anyhow::bail!("deskpilot mcp runs on Linux only so far; see docs/ROADMAP.md")
}
