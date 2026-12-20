//! `cargo xtask dist`: release binaries and their `SHA256SUMS-<os>` in `target/dist`.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs, io};

use sha2::{Digest, Sha256};

const BINS: [&str; 2] = ["deskpilot", "deskpilotd"];

/// Builds the binaries, copies them into `target/dist` and writes their checksums.
pub fn dist() -> ExitCode {
    // In a tag build the tag must name the version we are building.
    let version = env!("CARGO_PKG_VERSION");
    if env::var("GITHUB_REF_TYPE").is_ok_and(|kind| kind == "tag") {
        let tag = env::var("GITHUB_REF_NAME").unwrap_or_default();
        if tag != format!("v{version}") {
            eprintln!("tag {tag} does not match version {version}");
            return ExitCode::FAILURE;
        }
    }
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let status = Command::new(cargo)
        .args(["build", "--release", "--locked", "-p", "cli"])
        .status();
    if !status.is_ok_and(|s| s.success()) {
        eprintln!("failed: cargo build");
        return ExitCode::FAILURE;
    }
    let target = env::var_os("CARGO_TARGET_DIR").map_or_else(|| "target".into(), PathBuf::from);
    match collect(&target) {
        Ok(out) => {
            println!("wrote {}", out.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn collect(target: &Path) -> io::Result<PathBuf> {
    let out = target.join("dist");
    fs::create_dir_all(&out)?;
    let mut sums = String::new();
    for bin in BINS {
        let built = format!("{bin}{}", env::consts::EXE_SUFFIX);
        let name = format!(
            "{bin}-{}-{}{}",
            env::consts::OS,
            env::consts::ARCH,
            env::consts::EXE_SUFFIX
        );
        let built = target.join("release").join(built);
        // fs::copy keeps the executable bit.
        fs::copy(&built, out.join(&name))?;
        let bytes = fs::read(built)?;
        if needs_vc_runtime(&bytes) {
            return Err(io::Error::other(format!(
                "{name} imports VCRUNTIME140.dll, so it will not start on a clean Windows"
            )));
        }
        sums.push_str(&sum_line(&bytes, &name));
    }
    // One file per OS, so the release job can join them without overwriting.
    fs::write(out.join(format!("SHA256SUMS-{}", env::consts::OS)), sums)?;
    Ok(out)
}

/// True if the file names the Visual C++ runtime DLL, as a PE import table does.
fn needs_vc_runtime(bytes: &[u8]) -> bool {
    let dll = b"vcruntime140";
    bytes
        .windows(dll.len())
        .any(|w| w.eq_ignore_ascii_case(dll))
}

/// One line in the format `sha256sum -c` reads.
fn sum_line(bytes: &[u8], name: &str) -> String {
    let hex: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("{hex}  {name}\n")
}

#[cfg(test)]
mod tests {
    #[test]
    fn needs_vc_runtime_ignores_case() {
        assert!(super::needs_vc_runtime(b"..VCRUNTIME140.dll\0"));
        assert!(!super::needs_vc_runtime(b"KERNEL32.dll\0"));
    }

    #[test]
    fn sum_line_matches_the_known_digest_of_abc() {
        assert_eq!(
            super::sum_line(b"abc", "f"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  f\n"
        );
    }
}
