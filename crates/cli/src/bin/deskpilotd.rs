//! The daemon: it owns the policy and the driver, and asks you to approve.

#[cfg(unix)]
fn main() -> anyhow::Result<()> {
    daemon::run()
}

#[cfg(not(unix))]
fn main() -> anyhow::Result<()> {
    anyhow::bail!("deskpilotd runs on Linux only so far; see docs/ROADMAP.md")
}

#[cfg(unix)]
mod daemon {
    use std::fs::{File, OpenOptions};
    use std::io::BufRead;
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::PathBuf;
    use std::sync::mpsc;
    use std::time::Duration;

    use anyhow::Context;
    use clap::{Parser, ValueEnum};
    use cli::{Audited, Daemon, Indicated, TerminalApprover, desktop_notify};
    use contract::{AppScope, TaskId};
    use policy::{Mode, Policy, Safety};

    #[derive(Parser)]
    #[command(name = "deskpilotd", version, about = "DeskPilot daemon")]
    struct Args {
        /// dry-run only shows plans; review asks here before each action.
        #[arg(long, value_enum, default_value = "dry-run")]
        mode: CliMode,
        /// An app the client may see and use. Repeat for more.
        #[arg(long = "app", required = true)]
        apps: Vec<String>,
        /// Seconds to wait for your answer. No answer means no.
        #[arg(long, default_value_t = 60, value_parser = clap::value_parser!(u64).range(1..=600))]
        timeout_secs: u64,
        /// Where the JSONL audit log is appended.
        #[arg(long, default_value = "deskpilot-audit.jsonl")]
        audit: PathBuf,
    }

    #[derive(Clone, Copy, ValueEnum)]
    enum CliMode {
        DryRun,
        Review,
    }

    pub fn run() -> anyhow::Result<()> {
        let args = Args::parse();
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")
            .context("XDG_RUNTIME_DIR is not set; no safe place for the socket")?;
        let socket = PathBuf::from(runtime).join("deskpilot.sock");
        let listener = cli::bind(&socket).with_context(|| format!("{}", socket.display()))?;
        let audit = open_log(&args.audit)?;

        let (send, lines) = mpsc::channel();
        let stopped = send.clone();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    return;
                }
            }
        });
        let approver = TerminalApprover::new(lines, std::io::stdout());
        let approver = Audited::new(Box::new(approver), audit.try_clone()?);
        let mode = match args.mode {
            CliMode::DryRun => Mode::DryRun,
            CliMode::Review => Mode::Review,
        };
        let scope = AppScope { apps: args.apps };
        let timeout = Duration::from_secs(args.timeout_secs);
        // Old ids from an earlier run must not be accepted as this one's.
        let task = TaskId(u64::from(std::process::id()));
        // One value: the driver's monitor raises it, the policy and approvals read it.
        let safety = Safety::default();
        let policy = Policy::new(mode, scope, Box::new(approver), task, timeout);
        let policy = policy.guarded(safety.clone());

        // Any line but "yes" refuses, so an open question ends at once on a stop.
        let driver = driver_x11::X11Driver::new(safety, move || {
            println!("\nstopped by Esc Esc: restart deskpilotd to go on");
            let _ = stopped.send("stop".to_owned());
        })?;
        let driver = Indicated::new(Box::new(driver), std::io::stdout(), desktop_notify());
        let mut daemon = Daemon::new(Box::new(driver), policy, audit);
        println!("listening on {}", socket.display());
        cli::serve(listener, &mut daemon);
        Ok(())
    }

    fn open_log(path: &PathBuf) -> anyhow::Result<File> {
        OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(path)
            .with_context(|| format!("audit log {}", path.display()))
    }
}
