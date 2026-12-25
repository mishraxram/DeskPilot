# Contributing to DeskPilot

Thanks for your interest in contributing. Read the ground rules and safety model before opening a pull request.

## Ground Rules

- **Everything is Rust.** No Python, JS/TS, Go, or shell scripts in the repo; build steps belong in `cargo xtask`.
- **Safety rules are code, not prompts.** A change that weakens a safety gate needs the owner's agreement first.
- **Cross-platform parity.** A feature ships for Windows and Kali (X11) together, or [`docs/ROADMAP.md`](docs/ROADMAP.md) explains why not.
- **Honest measurements.** Do not publish a number you did not measure; record new benchmarks in [`docs/benchmarks.md`](docs/benchmarks.md) with date, OS, model (if any), and task set.
- **Test VMs only.** Try agent actions only inside a test VM, never on your own desktop.

## Prerequisites

- **Rust toolchain:** stable Rust with `rustfmt` and `clippy` (the workspace uses Rust `edition = "2024"` and `resolver = "3"`).
  ```sh
  rustup component add clippy rustfmt
  ```
- **Linux (runtime / VM only):** an X11 session (`XDG_SESSION_TYPE=x11`, `DISPLAY` set), `at-spi2-core`, XTEST extension, a D-Bus notification service, and `XDG_RUNTIME_DIR`. Wayland is intentionally unsupported.
- **Windows (runtime / VM only):** Windows 10/11 desktop with UI Automation reachable.
- **Cross-compilation (optional, Linux host):** `gcc-mingw-w64-x86-64` and `rustup target add x86_64-pc-windows-gnu` (used for spikes and compile-checking Windows code; see [`docs/VM_AND_SPIKES.md`](docs/VM_AND_SPIKES.md)).

No API key is required to build or run the test suite.

## Repository Layout

| Path | Role |
| --- | --- |
| `crates/contract` | Shared action, element, observation, scope, secret, and text-redaction types |
| `crates/policy` | `Driver` trait, `Policy`, `ApprovedAction`, risk classification, kill switch (`Safety`) |
| `crates/core` | `agent_core` crate: `step`/`step_on` loop, settle verification, JSONL `AuditLog` |
| `crates/driver-mock` | In-memory fake desktop for unit and integration tests |
| `crates/driver-x11` | Linux X11 driver (AT-SPI + XTest + XInput2 monitor) |
| `crates/driver-windows` | Windows driver (UI Automation + `SendInput` + input hooks + banner + named pipe) |
| `crates/mcp` | Wire protocol and stdio MCP server forwarding to `deskpilotd` |
| `crates/cli` | `deskpilot` (`mcp`, `doctor`) and `deskpilotd` binaries |
| `crates/evals` | Eval task loader, local HTTP form server, and deterministic checkers |
| `xtask` | Workspace tasks (`ci`, `dist`, `eval`) |
| `evals/` | 30 YAML eval tasks (15 Linux, 15 Windows) and local HTML pages |
| `spikes/` | Throwaway VM spikes excluded from the workspace and CI |
| `docs/` | Architecture, threat model, platform matrix, roadmap, VM guide, and benchmarks |

## Code Style and Safety Conventions

- Follow `.editorconfig` and `rustfmt` defaults.
- Workspace lints deny `missing_docs` and `unsafe_code` (every `pub` item needs a clear doc comment).
- Keep modules focused (one job per module, ~300 lines max).
- Prefer explicit, simple Rust over clever code; avoid custom macros and unnecessary lifetimes in public APIs.
- Use `thiserror` in libraries and `anyhow` in binaries.

## Development Workflow

1. **Branching & PR targets:**
   - `main` is protected for stable releases (updated via PRs from `develop`).
   - `develop` is the default integration branch. Create all feature, fix, and chore branches from `develop` and open PRs targeting `develop`.
   - Do not push directly to `main` or `develop`, and never auto-merge PRs.
2. **Testing requirements:**
   - Write tests first for `contract`, `policy`, `core`, and drivers.
   - Run the local CI suite before opening a PR:
     ```sh
     cargo xtask ci
     ```
     This runs:
     - `cargo fmt --all -- --check`
     - `cargo clippy --locked --workspace --all-targets -- -D warnings`
     - `cargo test --locked --workspace`
   - Both GitHub Actions CI checks (`check (ubuntu-latest)` and `check (windows-latest)`) must pass before merging.
3. **Optional checks:**
   ```sh
   cargo doc --workspace --no-deps
   cargo xtask eval --os linux
   cargo xtask eval --os windows
   ```
   `driver-x11` includes an `#[ignore]` window-raise test that requires Xvfb with a window manager.
4. **Meaningful-contribution review criteria:**
   - Solves a concrete issue, task, or bug; avoids speculative abstractions or unrelated drive-by edits.
   - Keeps diffs focused (under about 400 lines) with tests covering new behavior or regressions.
   - Preserves all safety gates (`crates/policy`) and Windows/Kali parity (or documents the gap in [`docs/ROADMAP.md`](docs/ROADMAP.md)).
5. Commit as `area: summary`, for example `policy: deny on approval timeout`.
6. Open a pull request targeting `develop` and fill in [`.github/PULL_REQUEST_TEMPLATE.md`](.github/PULL_REQUEST_TEMPLATE.md), including **Rust notes** (a 1-2 line explanation of each new Rust concept used).

## Security Issues

Do not report security bugs in public issues. Follow [`SECURITY.md`](SECURITY.md).

## Code of Conduct

Participation is governed by [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md).

## Releases

Set the version in `Cargo.toml`, then push a matching `v<version>` tag. The [`release`](.github/workflows/release.yml) workflow builds both Linux (`ubuntu-22.04` for older glibc compatibility) and Windows (`windows-latest`, statically linked CRT) binaries with `SHA256SUMS` and creates a **draft** release for the owner to publish.

## License

`Cargo.toml` declares `MIT OR Apache-2.0`. By contributing, you agree that your contributions are licensed under the same dual license. See [`LICENSE-MIT`](LICENSE-MIT) and [`LICENSE-APACHE`](LICENSE-APACHE).
