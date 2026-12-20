# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

No version tags have been published yet.

## [Unreleased]

### Added
- Rust Cargo workspace (`edition = "2024"`, `resolver = "3"`) with crates `contract`, `policy`, `core` (`agent_core`), `driver-mock`, `driver-x11`, `driver-windows`, `mcp`, `cli`, `evals`, and `xtask`.
- `contract` action types, mandatory `ObservationId`, `Element` path and bounds, `Role::Text` page-text handling with cleaning/redaction, and `AppScope` refusing terminals and `deskpilot*` apps.
- `policy` engine owning task id, action id counter, timeout, mode (`DryRun`, `Review`), and `ApprovedAction` private constructor, plus double-Esc kill switch and user-input pause (`Safety`).
- `core` (`agent_core`) `step`/`step_on` loop with settle re-observation (up to 2 s), `Failed`/`Unknown` verdicts, and append-only JSONL `AuditLog` that omits typed text contents.
- `driver-x11` AT-SPI observation (including page text, headings, and captions) and AT-SPI/XTest actions (including Firefox tab clicks), active-window raise, own-pid refusal, and XInput2 input monitoring.
- `driver-windows` UI Automation observation, action execution, input hooks, Esc-Esc and mouse pause, click-through topmost `ACTING` banner window, named-pipe server/client with owner verification, and static CRT linking (`+crt-static`) for clean Windows 11 systems.
- `mcp` stdio server exposing `observe`, `click_element`, `type_text`, and `press_key`, forwarding one bounded JSON line per request to `deskpilotd` with no approval or config tools.
- `cli` binaries: `deskpilot` (`mcp`, `doctor [--json]`) and `deskpilotd` (`--mode`, `--app`, `--timeout-secs`, `--audit`) with terminal approval, `Indicated` ACTING banner/notification wrapper, and out-of-scope allowed-apps error reporting.
- `evals` suite with 30 YAML tasks (15 Linux, 15 Windows), local HTTP form server, and audit-log unconfirmed-action checker.
- `xtask` build automation (`cargo xtask ci`, `cargo xtask dist`, `cargo xtask eval --os <linux|windows>`).
- GitHub Actions CI (`ubuntu-latest`, `windows-latest`), draft release workflow (`ubuntu-22.04`, `windows-latest`, `SHA256SUMS`), Dependabot config, issue forms, and PR template.
- Project governance and documentation: `README.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, `LICENSE-MIT`, `LICENSE-APACHE`, `.editorconfig`, and `docs/` design, threat model, platform matrix, roadmap, and VM benchmark records.

### Fixed
- `driver-x11` and `driver-windows`: stop descending into subtrees whose accessible node is named like a secret (such as a password or API key group).
- `cli`: fail closed (`DriverError::NoIndicator`) when the ACTING banner or notification cannot be shown; escape screen text in terminal banners and D-Bus notifications.
- `cli`: audit approval prompts ended by Esc-Esc or lost input monitors as `Stopped` rather than `No`, and return immediately if stopped before the prompt opens.
- `cli`: fix `deskpilot doctor` missing-env warning so it no longer instructs users to pass a nonexistent `--socket` flag to `deskpilotd`.
- `driver-windows`: time out silent named-pipe clients after 5 s and verify the daemon's user before sending requests.
