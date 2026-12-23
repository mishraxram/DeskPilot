# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

No version tags have been published yet.

## [Unreleased]

### Added
- Rust Cargo workspace (`edition = "2024"`, `resolver = "3"`) with crates `contract`, `policy`, `core` (`agent_core`), `driver-mock`, `driver-x11`, `driver-windows`, `mcp`, `cli`, `evals`, and `xtask`.
- `contract` action types, mandatory `ObservationId`, `Element` path and bounds, `Role::Text` page-text handling with cleaning/redaction, and `AppScope` refusing terminals, `deskpilot*` apps, and (even when listed) system settings, password managers, banking apps and security tools by name. The default-deny list passed Kali and Windows 11 VM checks on 2026-12-23 (`docs/benchmarks.md`).
- `contract` roles `Submenu` and `TreeBranch` (with X11/Windows driver detection), so opening a submenu or expanding a tree branch is `Navigation` while leaf menu/tree entries stay `External` and ask. The role split passed Kali (Mousepad) and Windows 11 (Notepad menu, Explorer tree) VM checks on 2026-12-23 (`docs/benchmarks.md`).
- `policy::RiskRules` per-app high-impact word rules, set only by repeatable `deskpilotd --high-impact APP=WORD` flags: a case-insensitive substring match on the target element's name raises any action to `HighImpact`; rules never lower risk. VM checked in a Kali review-daemon run with `--high-impact mousepad=File` (2026-12-23).
- `policy` engine owning task id, action id counter, timeout, mode (`DryRun`, `Review`), a repeat guard that refuses the fourth consecutive identical valid action (`Reject::Repeated`) before prompting, and `ApprovedAction` private constructor, plus double-Esc kill switch and user-input pause (`Safety`). The repeat guard refused the 4th identical click in a Kali VM dry-run daemon run (2026-12-23).
- `policy`: user-input pause now lasts: after input outside an open approval prompt, `Act` asks before navigation steps and window switches too, and only a `yes` resumes auto-run; typing the answer at the terminal prompt is counted but does not pause. The lasting pause passed one Kali VM driver/policy probe with a real key (2026-12-23).
- `core` (`agent_core`) `step`/`step_on` loop with settle re-observation (up to 2 s), `Failed`/`Unknown` verdicts, and append-only JSONL `AuditLog` that omits typed text contents.
- `driver-x11` AT-SPI observation (including page text, headings, and captions) and AT-SPI/XTest actions (including Firefox tab clicks), active-window raise, own-pid refusal, and XInput2 input monitoring.
- `driver-x11` pointer click fallback: when an element has no AT-SPI click action, the driver clicks the middle of its fresh box with XTest after an AT-SPI hit test and an X11 check that the point is over the target's window, then puts the pointer back. Unit tested, checked under local Xvfb, and passed a Kali VM probe with a temporary GTK app (2026-12-23, `docs/benchmarks.md`); Windows has no pointer fallback yet.
- `driver-windows` UI Automation observation, action execution, input hooks, Esc-Esc and mouse pause, click-through topmost `ACTING` banner window, named-pipe server/client with owner verification, and static CRT linking (`+crt-static`) for clean Windows 11 systems.
- `mcp` stdio server exposing `observe`, `switch_window`, `click_element`, `type_text`, and `press_key`, forwarding one bounded JSON line per request to `deskpilotd` with no approval or config tools.
- `switch_window`: policy-gated focus-only window switching (`ApprovedSwitch`, `SwitchOutcome`; Guide/Dry Run stop, Review asks, Act runs; repeat-guarded), audited as `switch_window` with the app only, returning a fresh observation; driver support in mock, X11 (`_NET_CLIENT_LIST`), and Windows (`EnumWindows`); unit/mock tested and passed Kali and Windows 11 VM checks on 2026-12-23, both at driver level and through daemon/MCP in Review (`docs/benchmarks.md`).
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
