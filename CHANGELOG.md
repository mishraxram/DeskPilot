# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added - Phase 2: Model Integration + Voice

**Models crate (`crates/models`)**
- `ModelProvider` trait: async `complete()` and `ping()`, `Send + Sync`
- `ModelProvider::model()` on the trait and all four adapters
- Four adapters: Anthropic (Claude 3.5/3), OpenAI-compatible (OpenAI, DeepSeek,
  OpenRouter, Groq, LM Studio, vLLM), Gemini, Ollama (local, free)
- `create_provider()` factory: builds a provider from a `ProviderConfig`;
  unknown provider names fall back to the OpenAI-compatible adapter
- `SpeechToText` trait with `WhisperLocal` (whisper-rs placeholder) and
  `OpenAIWhisper` (real multipart POST to the OpenAI transcriptions endpoint)
- `create_stt()` factory for voice providers by config name
- `DeskPilotConfig`: `deskpilot.toml` load/save/create-default; planner,
  routine and safety model roles; voice settings; blackout apps; audit path
- `BlackoutConfig` for sensitive apps (default: 1Password, Bitwarden,
  LastPass, Keeper, Dashlane) with Solid/Blur/Pixelate styles

**Doctor command**
- `deskpilot doctor` machine report (unchanged): session, X server, AT-SPI,
  notifications, daemon, text or `--json`
- `deskpilot doctor --ping`: pings each configured role's model for real and
  reports voice configuration; a failing model is a warning, not a blocker
- `deskpilot doctor --init`: writes a default `deskpilot.toml`; refuses to
  overwrite an existing file

**MCP `think` and daemon config**
- MCP `think` tool and daemon handling: asks the daemon's configured planner
  and returns the model's text with provider, model, tokens used and cost; no
  action is proposed and nothing on screen changes; refused after an Esc-Esc
  stop
- MCP `list_allowed_apps` tool: returns the daemon's allowlist without reading
  the screen; refused after an Esc-Esc stop
- Autonomous loop (`run`): the MCP tool and daemon request take a goal and
  `max_steps`; the planner gets the goal, allowlist, screen elements and
  transcript and replies with one JSON object (`done` or one click/type/key/
  switch action with an expectation). The loop reuses the existing policy,
  approver, repeat guard, driver and verifier; it stops on max steps, token/
  cost budget, refusal, stop, or failed/unknown verification; malformed plans
  are retried up to 3 times. The transcript is returned; the audit logs
  proposal/result, never prompts or typed text. Refused after Esc Esc.
- Tests: ten daemon loop tests (type, click, switch, denial, dry run, max
  steps, bad-plan retry, stop, no model, parse limit) and the MCP forwarding
  test; full CI green
- Audit event `think` records provider, model, token count and cost; the
  prompt is never logged
- `deskpilotd --config <PATH>` (default `deskpilot.toml`) reads and
  deserializes the full config file and builds only the planner provider; a
  missing file means no model and the daemon still runs; a malformed config or
  failed provider setup is reported to stderr and the daemon runs without a
  model

**Tests**
- Unit tests for `load_planner` (missing, malformed and local cases), daemon
  `think` paths, and MCP `think` forwarding

### Fixed
- `cli` now depends on `models`; the WIP doctor rewrite compiled against a
  crate it did not declare
- `deskpilot doctor --init` ran after the report's exit-code check, so a
  blocked machine never got its config file; it now runs first
- Missing `deskpilot.toml` no longer prints a startup error; the daemon starts
  without a model
- `think`'s no-model error now points at `[models.planner]`, its settings (API
  key if required) and `deskpilot doctor --ping` instead of `deskpilot doctor
  --init`
- A failed tokio runtime build in the daemon now returns an error instead of
  panicking
- `examples/deskpilot-example.toml` now matches the real config schema (model
  roles, voice and blackout apps); it previously had unknown keys and no
  `[models]` sections. A test now loads it.

## [v0.1.0] - 2026-12-23

### Added - Phase 1: MCP "Hands"

**Policy Engine**
- Policy object owns mode, scope, approver, task id, and timeout — models cannot bypass policy
- Repeat guard: refuses the fourth consecutive identical valid action (`Reject::Repeated`)
- Risk rules: per-app high-impact words raise actions to `HighImpact` (never lower risk)
- Switch window: `authorize_switch()` for focus-only window changes, policy-gated as Navigation
- Lasting pause: user input outside approval prompt pauses Act until explicit approval
- Kill switch: Esc-Esc stops everything, clears the queue, releases held keys

**Contract**
- New roles: `Submenu` and `TreeBranch` for navigation-classed clicks (auto-run in Act mode)
- Default-deny app list: refuses system settings, password managers, banking apps, security tools
- App scope: case-insensitive matching with `.exe` stripping

**Drivers**
- X11: Pointer click fallback when AT-SPI action missing (re-read box, hit test, XTest click, pointer restored)
- X11: Role detection for Submenu and TreeBranch in accessible tree walk
- Windows: Banner window for ACTING indicator (click-through, 125% scaling tested)
- Windows: Static CRT linking (`+crt-static`) for clean Windows 11 systems

**CLI & Daemon**
- `deskpilotd --high-impact APP=WORD` flag for per-app high-impact rules
- Switch window through daemon and MCP with audit logging
- Terminal approval prompts with timeout (default deny)

**Safety & Audit**
- Safety guard: prompt tracking to avoid false pause on typing approval
- Audit log: JSONL append-only, secrets redacted, typed text content never logged
- ACTING indicator: terminal banner + desktop notification (Linux) / banner window (Windows)

**Evaluation**
- 30 eval tasks (15 Linux, 15 Windows) with deterministic checkers
- Red-team cases: prompt injection, stale observation, wrong window, approval timeout, duplicate action
- Local HTTP form server for web-form tasks

**Infrastructure**
- GitHub Actions CI on ubuntu-latest and windows-latest
- Release workflow: builds Linux (Ubuntu 22.04) and Windows binaries with SHA256SUMS
- Cargo workspace with `edition = "2024"`, `resolver = "3"`

### Changed
- Policy engine extended from Phase 0: added repeat guard, risk rules, switch_window, lasting pause
- Contract roles expanded: Submenu and TreeBranch for better risk classification
- X11 driver: pointer click fallback for elements without AT-SPI Action interface
- MCP wire protocol: extended for switch_window requests

### Fixed
- Menu click risk class: clicks on Submenu/TreeBranch are Navigation (not External)
- Pause on user input: now lasts until approval (was one-shot cancelling only action in flight)
- Default-deny app list: `AppScope` now refuses settings, password managers, banking, security tools

### Measured (Kali VM, 2026-12-17 to 2026-12-23)
- Observe latency: Mousepad 24 elements p50 88ms p95 111ms; Thunar 103 elements p50 108ms p95 149ms
- Act tested: click, type, tab clicks, menu open, TargetMismatch, WindowChanged, terminal refused
- Switch window: passed Kali and Windows 11 VM checks (2026-12-23)
- Pointer fallback: passed Kali VM GTK-probe run (2026-12-23)

### Documentation
- Phase 1 report: `docs/PHASE_1_REPORT.md` with gate status, numbers, risks
- Benchmarks: `docs/benchmarks.md` with VM measurements
- Roadmap: `docs/ROADMAP.md` updated with Phase 1 status and gaps

---

## Previous versions

No version tags have been published before v0.1.0.
