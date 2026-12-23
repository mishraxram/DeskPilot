//! The daemon: it owns the policy and the driver, and asks you to approve.

fn main() -> anyhow::Result<()> {
    daemon::run()
}

mod daemon {
    use std::fs::{File, OpenOptions};
    use std::io::BufRead;
    use std::path::PathBuf;
    use std::sync::mpsc;
    use std::time::Duration;

    use anyhow::Context;
    use clap::{Parser, ValueEnum};
    use cli::{Audited, Daemon, Indicated, TerminalApprover};
    use contract::{AppScope, TaskId};
    use policy::{Mode, Policy, RiskRules, Safety};

    #[derive(Parser)]
    #[command(name = "deskpilotd", version, about = "DeskPilot daemon")]
    struct Args {
        /// dry-run only shows plans; review asks here before each action.
        #[arg(long, value_enum, default_value = "dry-run")]
        mode: CliMode,
        /// An app the client may see and use. Repeat for more.
        #[arg(long = "app", required = true)]
        apps: Vec<String>,
        /// Raise actions in APP on elements whose name contains WORD to high-impact
        /// (APP=WORD; repeat for more).
        #[arg(long = "high-impact", value_name = "APP=WORD")]
        high_impact: Vec<String>,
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
        let rules = parse_rules(&args.high_impact, &args.apps)?;
        let socket = cli::default_socket()?;
        #[cfg(unix)]
        let listener = cli::bind(&socket);
        #[cfg(windows)]
        let listener = driver_windows::Pipe::create(&socket.to_string_lossy());
        let listener = listener.with_context(|| format!("{}", socket.display()))?;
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
        // One value: the driver's monitor raises it, the policy and approvals read it.
        let safety = Safety::default();
        let approver = TerminalApprover::new(lines, std::io::stdout(), safety.clone());
        let approver = Audited::new(Box::new(approver), audit.try_clone()?);
        let mode = match args.mode {
            CliMode::DryRun => Mode::DryRun,
            CliMode::Review => Mode::Review,
        };
        let scope = AppScope { apps: args.apps };
        let timeout = Duration::from_secs(args.timeout_secs);
        // Old ids from an earlier run must not be accepted as this one's.
        let task = TaskId(u64::from(std::process::id()));
        let policy = Policy::new(mode, scope, Box::new(approver), task, timeout);
        let policy = policy.with_rules(rules).guarded(safety.clone());

        // Any line but "yes" refuses, so an open question ends at once on a stop.
        let on_stop = move || {
            println!("\nstopped by Esc Esc: restart deskpilotd to go on");
            let _ = stopped.send("stop".to_owned());
        };
        // The second half of each pair is the indicator on screen.
        #[cfg(unix)]
        let (driver, notify) = (
            driver_x11::X11Driver::new(safety, on_stop)?,
            cli::desktop_notify(),
        );
        #[cfg(windows)]
        let (driver, notify) = (
            driver_windows::WindowsDriver::new(safety, on_stop)?,
            driver_windows::acting_banner(),
        );
        let driver = Indicated::new(Box::new(driver), std::io::stdout(), notify);
        let mut daemon = Daemon::new(Box::new(driver), policy, audit);
        println!("listening on {}", socket.display());
        #[cfg(unix)]
        cli::serve(listener, &mut daemon);
        #[cfg(windows)]
        listener.serve(|client| cli::answer(client, &mut daemon))?;
        Ok(())
    }

    fn parse_rules(values: &[String], apps: &[String]) -> anyhow::Result<RiskRules> {
        let mut rules = RiskRules::default();
        for value in values {
            let Some((app, word)) = value.split_once('=') else {
                anyhow::bail!("--high-impact needs APP=WORD, got {value:?}");
            };
            let (app, word) = (app.trim(), word.trim());
            if app.is_empty() || word.is_empty() {
                anyhow::bail!("--high-impact needs a non-empty app and word, got {value:?}");
            }
            if !apps.iter().any(|allowed| plain(allowed) == plain(app)) {
                anyhow::bail!("--high-impact app {app:?} is not on --app");
            }
            rules.add(app, word);
        }
        Ok(rules)
    }

    /// Lowercase `app` with a trailing `.exe` removed.
    fn plain(app: &str) -> String {
        let lower = app.trim().to_lowercase();
        lower.strip_suffix(".exe").unwrap_or(&lower).to_owned()
    }

    fn open_log(path: &PathBuf) -> anyhow::Result<File> {
        let mut options = OpenOptions::new();
        options.append(true).create(true);
        // On Windows the file takes the permissions of its folder.
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options
            .open(path)
            .with_context(|| format!("audit log {}", path.display()))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn high_impact_flag_needs_an_allowed_app_and_a_word() {
            let apps = vec!["mousepad".to_owned(), "mshta.exe".to_owned()];
            let ok = vec![
                "mousepad=Delete".to_owned(),
                "MSHTA = Send now ".to_owned(),
                "mousepad.exe=Pay".to_owned(),
            ];
            assert!(parse_rules(&ok, &apps).is_ok());
            for bad in [
                "mousepad",
                "=Delete",
                "mousepad=",
                "other=Delete",
                "mousepad=  ",
            ] {
                let values = vec![bad.to_owned()];
                assert!(parse_rules(&values, &apps).is_err(), "{bad}");
            }
        }
    }
}
