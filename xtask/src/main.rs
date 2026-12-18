//! Build tasks: `cargo xtask ci`, `dist` and `eval --os <linux|windows>`.

mod dist;
mod eval;

use std::process::{Command, ExitCode};

use evals::Os;

const CI: [&[&str]; 3] = [
    &["fmt", "--all", "--", "--check"],
    &[
        "clippy",
        "--locked",
        "--workspace",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ],
    &["test", "--locked", "--workspace"],
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["ci"] => ci(),
        ["dist"] => dist::dist(),
        ["eval", "--os", "linux"] => eval::eval(Os::Linux),
        ["eval", "--os", "windows"] => eval::eval(Os::Windows),
        _ => {
            eprintln!(
                "usage: cargo xtask ci | cargo xtask dist | cargo xtask eval --os <linux|windows>"
            );
            ExitCode::FAILURE
        }
    }
}

fn ci() -> ExitCode {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    for args in CI {
        let status = Command::new(&cargo).args(args).status();
        if !status.is_ok_and(|s| s.success()) {
            eprintln!("failed: cargo {}", args.join(" "));
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
