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
    /// Report what this machine can do. Exits 1 if something blocks DeskPilot.
    Doctor {
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
}

fn main() -> anyhow::Result<()> {
    match Cli::parse().command {
        Command::Mcp { socket } => mcp(socket),
        Command::Doctor { json } => {
            let report = cli::doctor::report(&cli::doctor::probe());
            if json {
                println!("{}", report.json());
            } else {
                print!("{}", report.text());
            }
            if !report.ready() {
                std::process::exit(1);
            }
            Ok(())
        }
    }
}

#[cfg(unix)]
fn mcp(socket: Option<PathBuf>) -> anyhow::Result<()> {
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
fn mcp(_socket: Option<PathBuf>) -> anyhow::Result<()> {
    anyhow::bail!("deskpilot mcp runs on Linux only so far; see docs/ROADMAP.md")
}
