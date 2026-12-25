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
        /// Daemon socket. Default: $XDG_RUNTIME_DIR/deskpilot.sock, or
        /// \\.\pipe\deskpilot-%USERNAME% on Windows.
        #[arg(long)]
        socket: Option<PathBuf>,
    },
    /// Report what this machine can do. Exits 1 if something blocks DeskPilot.
    Doctor {
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
        /// Ping each configured model and test voice input.
        #[arg(long)]
        ping: bool,
        /// Write a default deskpilot.toml and exit.
        #[arg(long)]
        init: bool,
    },
}

fn main() -> anyhow::Result<()> {
    match Cli::parse().command {
        Command::Mcp { socket } => {
            let socket = socket.map_or_else(cli::default_socket, Ok)?;
            // On Windows another user can take the pipe's name first. The Linux
            // socket sits in $XDG_RUNTIME_DIR, which only this user can enter.
            #[cfg(windows)]
            let trust = driver_windows::check_server;
            #[cfg(unix)]
            let trust = |_: &std::os::unix::net::UnixStream| Ok(());
            Ok(mcp::serve_stdio(socket, trust)?)
        }
        Command::Doctor { json, ping, init } => {
            // The machine report is sync; the model pings are async, so this
            // command owns a small runtime.
            let runtime = tokio::runtime::Runtime::new()?;
            // --init writes a config and is useful even on a machine the report
            // blocks, so it runs before the report decides the exit code.
            if init {
                runtime.block_on(cli::doctor::run_model_checks(ping, init))?;
                return Ok(());
            }
            let report = cli::doctor::report(&cli::doctor::probe());
            if json {
                println!("{}", report.json());
            } else {
                print!("{}", report.text());
            }
            if !report.ready() {
                std::process::exit(1);
            }
            // Model checks are additive: a failing model is a warning, not a
            // blocked machine, so it does not override the report's exit code.
            runtime.block_on(cli::doctor::run_model_checks(ping, init))?;
            Ok(())
        }
    }
}
