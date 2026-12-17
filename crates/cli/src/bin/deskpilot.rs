//! Command line client. No commands exist yet.

use clap::Parser;

/// DeskPilot desktop agent. No commands are built yet.
#[derive(Parser)]
#[command(version)]
struct Cli {}

fn main() {
    Cli::parse();
}
