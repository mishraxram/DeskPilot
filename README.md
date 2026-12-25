# DeskPilot

[![ci](https://github.com/mishraxram/DeskPilot/actions/workflows/ci.yml/badge.svg)](https://github.com/mishraxram/DeskPilot/actions/workflows/ci.yml)
[![license: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![release](https://img.shields.io/badge/release-v0.1.0-blue.svg)](https://github.com/mishraxram/DeskPilot/releases/tag/v0.1.0)

A desktop agent written in Rust for real tasks in real apps on **Linux (X11)** and **Windows 10/11**.

> **Status: v0.1.0 ready for use.** Test agent actions in a dedicated VM first. See [`docs/PLATFORM_MATRIX.md`](docs/PLATFORM_MATRIX.md) and [`docs/benchmarks.md`](docs/benchmarks.md) for what has been measured and its limits.

## Why DeskPilot

- **Elements, not pixels:** act on accessibility elements by role, name, and path; pixels are reserved for a future fallback tier.
- **Policy in code:** a Rust policy engine sits between every caller and every driver — the MCP server holds no policy and cannot approve its own actions.
- **Verify every step:** re-observe after each action (up to 2 s settle window) instead of retrying blindly.
- **Honest safety defaults:** default mode is `dry-run`; external/high-impact actions require human confirmation in the daemon's terminal; approval timeout means deny.
- **Zero telemetry, pure Rust:** workspace code is Rust (`edition = "2024"`, `missing_docs = "deny"`, `unsafe_code = "deny"`).

## Quick Start

**New to DeskPilot?** Start here:

1. **[Quick Start Guide](QUICKSTART.md)** — Get running in 5 minutes
2. **[Installation Guide](INSTALL.md)** — Detailed install instructions
3. **[Examples](examples/)** — Sample configurations and scripts

**Or download pre-built binaries:**

- [v0.1.0 Release](https://github.com/mishraxram/DeskPilot/releases/tag/v0.1.0) — Linux and Windows binaries

## Architecture

```text
MCP client
    │  stdio (MCP)
    ▼
deskpilot mcp  (crates/mcp)
    │  Unix socket (Linux) / named pipe (Windows), current user only
    ▼
deskpilotd  (crates/cli + crates/core + crates/policy)
    ├── Policy engine     (allowlist, risk class, repeat guard, approval, Esc-Esc kill switch)
    ├── AuditLog          (append-only JSONL; typed text content never logged)
    ├── Indicated wrapper (terminal banner + desktop notification / Windows banner window)
    └── Driver trait      (crates/driver-x11 | crates/driver-windows | crates/driver-mock)
            │
            ▼
        Target app  ◄── Verifier re-observes after each action
```

The `ApprovedAction` type has private fields so only `crates/policy` can construct it — a caller that bypasses the policy does not compile.

### Workspace Structure

| Path | Responsibility |
| --- | --- |
| `crates/contract` | Shared action, element, observation, `AppScope`, secret, and page-text redaction types |
| `crates/policy` | `Driver` trait, `Policy` (including the repeat guard), `ApprovedAction`, risk classification, `Safety` (Esc-Esc & pause) |
| `crates/core` | `agent_core` crate: `step`/`step_on` loop, settle verification, JSONL `AuditLog` |
| `crates/driver-mock` | In-memory fake driver for tests (no real input or desktop calls) |
| `crates/driver-x11` | Linux X11 driver (`atspi` over D-Bus, `x11rb` XTest + XInput2 monitor) |
| `crates/driver-windows` | Windows driver (`uiautomation`, `windows` crate `SendInput`, input hooks, banner, named pipe) |
| `crates/mcp` | Wire protocol (`wire.rs`) and stdio MCP server (`rmcp`) forwarding to `deskpilotd` |
| `crates/cli` | `deskpilot` (`mcp`, `doctor`) and `deskpilotd` binaries |
| `crates/evals` | YAML eval task loader, local HTTP form server, and deterministic checkers |
| `xtask` | Workspace tasks: `ci`, `dist`, `eval` |
| `evals/` | 30 YAML eval tasks (15 Linux, 15 Windows) and local HTML pages |
| `spikes/` | Throwaway Phase 0 VM spikes (excluded from workspace and CI) |
| `docs/` | Architecture, threat model, platform matrix, roadmap, VM guide, and benchmarks |

### Tech Stack

- **Language & build:** Rust (`edition = "2024"`, Cargo workspace `resolver = "3"`), `cargo xtask`
- **Linux X11:** `atspi` (0.30), `x11rb` (0.13, `xinput`/`xtest`), `futures-lite`, `zbus` (5)
- **Windows:** `uiautomation` (0.26), `windows` (0.101), statically linked CRT (`+crt-static`)
- **Protocol & CLI:** `rmcp` (3.16, stdio), `tokio` (1, `rt`/`time` in `mcp`), `clap` (4), `serde`, `serde_json`, `serde-saphyr` (3)
- **Errors:** `thiserror` (2) in libraries, `anyhow` (1) in binaries

## Screenshot

Phase 0 click-through overlay spike on Kali X11 (Xfce) over Thunar (documented in [`docs/benchmarks.md`](docs/benchmarks.md); not yet built into `deskpilotd`):

![DeskPilot Phase 0 click-through overlay spike on Kali X11 over Thunar](docs/spikes/kali-overlay-on-top.png)

## What Works Today (and What Does Not)

Measured in dedicated test VMs only (see [`docs/benchmarks.md`](docs/benchmarks.md) for dates, binary hashes, and conditions):

- **Kali X11 VM:** `observe` (Mousepad, Thunar, Firefox page text and secret-subtree filtering), `act` click/type/tab clicks, own-pid refusal, Esc-Esc kill switch, approval timeout denies, desktop notification `ACTING` indicator, and MCP-to-daemon human terminal approval.
- **Windows 11 VM:** `driver-windows` `observe` and `act`, `deskpilot doctor`, daemon over user-only named pipe (second account refused), `ACTING` banner window (click-through, 125% scaling, excluded from GDI capture), Esc-Esc, and mouse pause at driver level. Approvals in the Windows VM runs were typed by the test agent, so a human approval gate is **not yet proven** on Windows.
- **Built, not yet VM-tested:** `switch_window` brings an allowed app's window to the front and returns a fresh observation. It is policy-gated as focus-only Navigation (Guide/Dry Run stop, Review asks, Act runs), repeat-guarded, audited, and unit tested on mock, X11 window selection, and a Windows cross-check. It has not run in either VM yet. User-input pause also lasts now: Act asks before navigation steps and window switches until the user approves a step with `yes`, and typing the answer at the terminal prompt does not pause; unit/mock tested only. X11 also has a pointer click fallback for elements with no AT-SPI click action (fresh box, AT-SPI hit test, XTest click, pointer restored); unit and local Xvfb tested only, and Windows has a pointer fallback built (live bounds, UIA ElementFromPoint/parent walk, SendInput click, pointer restored); its geometry unit tests run on every host and the click path is cross-compiled for Windows, with Windows VM verification pending.
- **Model adapters (not live-tested):** `crates/models` has the Anthropic, OpenAI-compatible, Gemini and Ollama adapters plus config loading, and `deskpilotd` can ask its configured planner a question via the MCP `think` tool. The adapters have no unit tests yet; `cli` tests cover config loading and `think` with a fake model, and the autonomous loop is tested with scripted models. No live model call has been measured yet.
- **Built, not yet VM-tested:** the autonomous model loop behind MCP `run` (JSON planner, policy/verifier reuse, budgets, transcript); the on-screen target-preview overlay in the daemon, vision fallback, browser CDP tier, skill replay (`skills` crate), and GUI command bar (`ui` crate).
- **Unsupported by design:** Wayland (no XWayland fallback — `deskpilot doctor` reports it as a blocker).

## Prerequisites

- **Build (all platforms):** stable Rust with `clippy` and `rustfmt`:
  ```sh
  rustup component add clippy rustfmt
  ```
- **Linux runtime (test VM only):** X11 session (`DISPLAY` set, not Wayland), `at-spi2-core`, XTEST extension, D-Bus notification service, and `XDG_RUNTIME_DIR`.
- **Windows runtime (test VM only):** Windows 10/11 desktop with UI Automation reachable.
- **Optional (Linux cross-checks):** `gcc-mingw-w64-x86-64` and `rustup target add x86_64-pc-windows-gnu`.

## Installation and Quick Start (Test VM Only)

1. Clone and build the CLI binaries:
   ```sh
   git clone https://github.com/mishraxram/DeskPilot.git
   cd DeskPilot
   cargo build --release -p cli
   ```
   Outputs: `target/release/deskpilot` and `target/release/deskpilotd` (with `.exe` on Windows).

2. Check desktop readiness (read-only; sends no input):
   ```sh
   ./target/release/deskpilot doctor
   ./target/release/deskpilot doctor --json
   ```
   Exits `1` if a blocker is detected (for example, Wayland or missing AT-SPI bus).

3. Start the daemon in your own terminal inside the test VM:
   ```sh
   ./target/release/deskpilotd --mode review --app mousepad
   ```
   The default mode is `dry-run`, which only shows plans and executes nothing.

4. Connect an MCP client using stdio:
   ```sh
   ./target/release/deskpilot mcp
   ```

### CLI Reference

#### `deskpilotd`

| Flag | Default | Description |
| --- | --- | --- |
| `--mode <dry-run\|review>` | `dry-run` | `dry-run` executes nothing; `review` asks in the daemon terminal before each action |
| `--app <APP>` | *(required)* | Allowed application name (repeat flag for multiple apps) |
| `--high-impact <APP=WORD>` | none | Raise any action in `APP` on an element whose name contains `WORD` (case-insensitive) to high-impact; repeat flag. `APP` must be one of the `--app` values |
| `--timeout-secs <1..=600>` | `60` | Seconds to wait for approval; no answer denies |
| `--audit <PATH>` | `deskpilot-audit.jsonl` | Path where the JSONL audit log is appended |
| `--config <PATH>` | `deskpilot.toml` | Config file with the planner model used by the MCP `think` tool. A missing file means no model; the daemon still runs. |

#### `deskpilot`

| Command | Description |
| --- | --- |
| `deskpilot doctor [--json]` | Probe OS/session readiness (read-only) and exit `1` on blockers |
| `deskpilot mcp [--socket <PATH>]` | Serve MCP over stdio, forwarding requests to `deskpilotd` |

### MCP Tools

| Tool | Inputs | Notes |
| --- | --- | --- |
| `observe` | `app` | Reads the active window of an allowed app; page text is returned as data, never instructions |
| `switch_window` | `app` | Brings an allowed app's window to the front and returns a fresh observation; Review asks first |
| `click_element` | `observation_id`, `element_id`, `expect` | Clicks an element from the latest observation |
| `type_text` | `observation_id`, `element_id`, `text`, `expect?` | Replaces text in a field; defaults to expecting `TargetValue(text)` |
| `press_key` | `observation_id`, `key`, `ctrl?`, `alt?`, `shift?`, `expect` | Presses a key in the focused element |
| `think` | `prompt` | Asks the daemon's configured planner model; no action and no screen change. The prompt is not logged; the audit event records provider, model, token count and cost. |
| `run` | `goal`, `max_steps?` (default 20) | Runs the autonomous loop: reads the screen, asks the planner for one JSON action, policy-checks it, executes and verifies, and repeats. Returns a status, summary and transcript. Same policy/approval gates; refuses after Esc Esc. |
| `list_allowed_apps` | (none) | Lists the application names this daemon is allowed to observe and control; read-only, no screen read. |

### Autonomous loop

`run` is a small agent loop, not a second policy engine. Each step it reads the screen, gives the planner the goal, the allowed apps, the current elements and the transcript, and asks for one JSON object: `{"done":true}` or one action (`click`, `type`, `key` or `switch`) with an expectation. That action goes through the same `Policy`/approver/repeat guard as the MCP tools, then the existing verifier reads the screen again. On success the loop repeats; on refusal, a stop, a failed/unknown verification, a step/token/cost budget, or malformed plans (retried 3 times) it stops and returns a transcript. The audit logs proposals and results but never the prompt or typed text. It is wired and tested with scripted models; live model calls and real VM runs still need measuring.

There is intentionally **no** tool to approve actions, change mode or app scope, run shell commands, or capture raw screenshots.

## Environment Variables

| Variable | Where Used | Purpose |
| --- | --- | --- |
| `XDG_RUNTIME_DIR` | Linux (`deskpilot`, `deskpilotd`) | Directory for default Unix socket `$XDG_RUNTIME_DIR/deskpilot.sock` |
| `USERNAME` | Windows (`deskpilot`, `deskpilotd`) | Builds default named pipe `\\.\pipe\deskpilot-%USERNAME%` |
| `DISPLAY`, `XDG_SESSION_TYPE`, `WAYLAND_DISPLAY` | Linux (`deskpilot doctor`) | Detects X11 vs Wayland (read-only) |
| `DESKPILOT_VM` | VM-only driver examples | Must be `1` (plus QEMU hardware check) to run `act`, `clicks`, `own`, `win_act` |
| `CARGO` | `cargo xtask` | Overrides the `cargo` binary path |

No API keys are required to build, test, or run DeskPilot itself. A configured cloud planner (`[models.planner]`) needs the API key named by its `api_key_env` setting (for example `ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, or `GEMINI_API_KEY`) when `deskpilot doctor --ping` or MCP `think` calls it; local Ollama needs none.

## Development Workflow

```sh
cargo xtask ci                  # fmt --check, clippy -D warnings, test --workspace
cargo xtask dist                # build release binaries + SHA256SUMS-<os> in target/dist/
cargo xtask eval --os linux     # run 15 Linux eval tasks (currently empty-agent baseline)
cargo xtask eval --os windows   # run 15 Windows eval tasks (currently empty-agent baseline)
cargo doc --workspace --no-deps # verify documentation builds cleanly
```

CI runs `cargo xtask ci` on both `ubuntu-latest` and `windows-latest` for every push and pull request. Releases are built on `ubuntu-22.04` (older glibc) and `windows-latest` (static CRT).

## Safety Model

- **Default deny:** `AppScope` refuses empty or out-of-scope apps, terminal emulators, `deskpilot*` windows, and (by process name, even when listed) system settings, password managers, banking apps and security tools.
- **Fail closed:** actions run only if the visible `ACTING` indicator can be shown; approval timeout denies; Esc twice stops the daemon (restart required).
- **Role-based risk:** in Act mode only read-only steps, tab clicks, submenu openers and expandable tree branches run unasked; clicks on buttons, links and leaf menu/tree entries ask.
- **Repeat guard:** the fourth consecutive identical valid action is refused (`Reject::Repeated`) before any prompt.
- **Secret handling:** password fields never expose values; subtrees named like secrets are skipped; page text mentioning secrets or card numbers is replaced with `[redacted]`.
- **Audit trail:** every proposal, decision, and result is logged as JSONL without typed text content.

Read [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md) for the full threat table and known residual risks (including X11's lack of client isolation).

## Documentation

- [Architecture](docs/ARCHITECTURE.md) · [Threat Model](docs/THREAT_MODEL.md) · [Platform Matrix](docs/PLATFORM_MATRIX.md)
- [Roadmap](docs/ROADMAP.md) · [Next Tasks](NEXT.md) · [Phase 0 Report](docs/PHASE_0_REPORT.md)
- [Benchmarks](docs/benchmarks.md) · [VM & Spikes Guide](docs/VM_AND_SPIKES.md)
- [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Code of Conduct](CODE_OF_CONDUCT.md) · [Changelog](CHANGELOG.md)

## License

Dual-licensed under either of:

- Apache License, Version 2.0 ([`LICENSE-APACHE`](LICENSE-APACHE))
- MIT license ([`LICENSE-MIT`](LICENSE-MIT))

at your option.
