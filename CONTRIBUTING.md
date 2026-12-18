# Contributing

## Ground rules
- Everything is Rust. No Python, JS/TS or shell scripts in the repo; build steps go in `cargo xtask`.
- Safety rules are code, not prompts. A change that weakens a gate needs the owner's agreement first.
- A feature ships for Windows and Kali together, or `docs/ROADMAP.md` says why not.
- Do not publish a number you did not measure.
- Try agent actions only inside a test VM, never on your own desktop.

## Workflow
1. Branch from `main`. Do not push to it directly without the owner's agreement.
2. Write the test first for `core`, `contract`, `policy` and drivers. Keep a diff under about 400 lines.
3. Run `cargo xtask ci` (format check, clippy with warnings denied, tests). Unit tests need no API key.
4. Commit as `area: summary`, for example `policy: deny on approval timeout`.
5. Fill in the pull request template, including "Rust notes".

## Releases
Set the version in `Cargo.toml`, then push a matching `v<version>` tag. The `release` workflow builds Linux
binaries with `SHA256SUMS` and creates a **draft** release for the owner to publish. Windows binaries are added
when the Windows driver exists.

## Licence
`Cargo.toml` declares `MIT OR Apache-2.0`. The licence files are not in the repository yet.
