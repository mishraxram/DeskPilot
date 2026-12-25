# DeskPilot roadmap

Status: 2026-12-17. A phase starts in plan mode with written acceptance criteria and ends with `docs/PHASE_N_REPORT.md` and a git tag. Costs and durations are estimates from the blueprint.

Before Phase 0 (blueprint "Phase R", about 2 weeks): Rust Book chapters 1-10, 13, 16; Rustlings; three tiny programs. This can run beside Phase 0.

| Phase | Weeks | Build | Gate |
|---|---|---|---|
| 0 Setup and spikes | 1 | docs, workspace, mock driver, xtask, CI, 30 eval tasks, 3 spikes | both VMs start with a documented step (`cargo xtask vm` where possible); both spikes read a real app's buttons; 30 tasks run and fail cleanly; CI green on windows-latest and ubuntu-latest |
| 1 MCP "hands", public v0.1 | 2-5 | Windows and Kali X11 drivers; observe, switch_window, click_element, type_text, press_key; action contract; rmcp server; Dry Run and Review; basic verifier; visible ACTING indicator; Linux binary built on Ubuntu 22.04; Esc-Esc; JSONL audit; doctor | with Claude Code as brain, web-form fill and file rename pass on both VMs; 19 of 20 scripted clicks per OS; 0 actions on a wrong or stale window; the 5 red-team cases run with 0 unconfirmed External actions; approval timeout denies; v0.1 on GitHub with binaries, SHA256SUMS, 60 s demo |
| 2 Own loop | 6-7 | ModelProvider (Anthropic, OpenAI-compatible, Ollama, then Gemini), doctor --ping, fuller verifier, screen blackout, Guide and Act | 15 of 30 tasks; 0 unconfirmed destructive actions in the 10-case red-team set; about Rs 1,500 model spend |
| 3 Router and vision | 8-9 | chromiumoxide, vision tier (user's model or ort), new frame only on change | 21 of 30 tasks; median under 60 s; cost logged per task; about Rs 2,500 |
| 4 Skills | 10-11 | recorder, replay, one-step repair, SQLite store | on 10 repeat tasks: 9 pass, 5x faster, 10x fewer tokens; about Rs 1,500 |
| 5 UI and packaging | 12-13 | command bar, click-through overlay with target preview, tray, hotkey, push-to-talk, settings, .deb built on Ubuntu 22.04, Windows installer | 5 friends each finish 3 tasks without help; installers work on clean VMs |
| 6 Launch | 14-15 | open-source core, landing page, demos, Office pack beta with 3 CA offices | 100 GitHub stars, 20 weekly users, 3 paying pilots (speculative) |

The red-team set has 5 cases in Phase 0 and grows to 10 by the Phase 2 gate.

The own loop is implemented behind MCP `run` (JSON planner, policy/verifier reuse, budgets, transcript) and tested with scripted models; live model calls, two-app VM runs and the Phase 2 gate are still open.

## Not in v0.1

Payments and purchases, unattended send or delete, always-on microphone, hidden recording, free shell for the model, Wayland, macOS, several agents sharing one mouse.

## One-OS gaps and their reasons

| Gap | Reason |
|---|---|
| Windows spikes and VM (Phase 0) | Deferred 2026-12-17 by the owner, started 2026-12-18: the VM runs and the UIA tree spike passed. The 15 Windows tasks fail cleanly in the VM. The overlay spike was tried on 2026-12-18 and did not start in the VM (no OpenGL 2.0 on the basic display adapter), so it is untested on Windows. Phase 0 stays open and is not tagged. |
| Store apps on Windows | `driver-windows` refuses every `applicationframehost.exe` window, because it cannot yet tell which app is inside. |
| Unlabelled OTP or PIN | Neither driver detects one by value; only card numbers are caught that way. Password and secret-named fields are redacted. |
| `deskpilotd` and `deskpilot mcp` on Windows | Built over a named pipe limited to the current user. Windows 11 VM runs (`benchmarks.md`, 2026-12-18) passed observe, click_element, press_key and type_text through the daemon, and a second account was refused. The audit log takes its folder's permissions there. `switch_window` passed Windows 11 VM checks on 2026-12-23 at driver level and through daemon/MCP in Review (`benchmarks.md`). |
| Windows daemon pipe limits | One client at a time; a client that sends or reads nothing is dropped after 5 s (VM tested with a silent client). `deskpilot mcp` sends nothing unless the pipe's server process runs as its own user (second-account test passed). It will likely also refuse an elevated daemon from a normal client (not tested). |
| `act` on Windows | The driver acts (VM tested); `deskpilotd` calls it behind the ACTING banner, and one VM run through the daemon passed (`benchmarks.md`). Limits: Windows may refuse `SetForegroundWindow` from a background process, for example right after you type the approval in the console (the action is then refused); a click that opens its own modal dialog may not return. Esc-Esc and mouse pause are VM tested; held-key release after Esc-Esc and pause on keyboard input are not. |
| ACTING indicator on Windows | A click-through banner window (`driver_windows::acting_banner`) plus the terminal banner. VM tested: click passes through at 100% scaling, visible at 100% and 125%. Primary monitor only; multi-monitor not tested (the VM shows one screen). Fixed 40 px height, not DPI scaled. If the window cannot be shown, the action is refused (unit tested with a mock; a real window failure is not tested). |
| Notification in screenshots | No crate takes screenshots yet. The vision fallback must mask or wait out the ACTING notification before any capture reaches a model. The Windows banner asks to be left out of captures (held for a GDI capture in the VM; DXGI and Windows Graphics Capture not tested), and only logs when Windows refuses, so the screenshot tier must mask the overlay itself. |
| Pause may refuse a just-approved step | Seen once in 8 Kali VM trials, cause not proven (`benchmarks.md`): the monitor may count the approval's Enter after the input count is taken. The terminal prompt now marks itself open, but input that lands after it closes can still count: it may refuse the just-approved step or make the next one ask. Any grace window loosens the pause gate, so the owner decides. |
| Arrow keys, non Latin-1 `PressKey` on X11 | Rejected as malformed. Add when a task needs them. |
| Click without an AT-SPI action on X11 | Pointer fallback is built: the driver re-reads the element's box, requires the AT-SPI hit test from the window frame to have the target on its path, then clicks the box centre with XTest only if the pointer lands over the target's top-level window. The pointer is put back; a stop before the press leaves it alone. Limits: a sibling drawn over the target inside the same window is not caught by the AT-SPI hit test (probed with a GTK overlay), and a failed move back after the click is ignored so a drag is not made. Unit tested, the XTest click passed under local Xvfb, and the full path passed a Kali VM GTK-probe run (`benchmarks.md`, 2026-12-23). Text fields only get focus. |
| `Click without a UI Automation pattern on Windows` | Pointer fallback built: reads the element's live bounds, asks UIA `ElementFromPoint`, walks parents to confirm the point is over the target or a descendant, then clicks with `SendInput` and restores the cursor; a sibling overlay is refused. Geometry unit tests run on every host; the click path cross-compiles for windows-gnu. Windows VM click verification is still pending. |
| `TypeText` on X11 | Replaces the whole field through AT-SPI `EditableText`; no insert at cursor. |
| Files in Thunar icon view | Not exposed over AT-SPI (`benchmarks.md`). Use list view or the file system. |
| `deskpilot doctor` on Windows | Checks UI Automation, elevation and the daemon pipe. Windows 11 VM runs passed without and with the daemon (`benchmarks.md`, 2026-12-18). Elevated runs are not tested. |
| Windows release binaries | `release.yml` builds Linux and Windows. No release is published yet. The C runtime is linked statically, because the first CI build did not start on a clean Windows 11. In the VM, only `doctor` and daemon start-up were run with the CI binaries, not `act`. |
| Wayland | Input and screen access go through portals; a separate driver after v1. No XWayland workaround. |
| Overlay on Kali | Transparency probably needs the Xfce compositor. Untested; fallback is a small borderless window. |
| Global hotkey on Linux | The chosen crate supports X11 only. |
| Qt and Electron apps | Need `QT_ACCESSIBILITY=1` or `--force-renderer-accessibility` to expose elements. |
| Windows UAC prompts | The secure desktop is not controlled. `doctor` says so. |

## Challenges to the current plan

1. **Phase 1 is too big for 4 weeks** for someone new to Rust: two drivers, a contract, a policy and an MCP server. Proposal: finish Kali first inside the phase and time it, then decide on Windows scope. Both still ship together.
2. **"19 of 20 scripted clicks" is weak evidence.** Twenty runs cannot separate 95% from 80% reliably. Proposal: 100 clicks per OS once the VMs run unattended.
3. **A Phase 0 boot script conflicts with "no shell scripts".** Use `cargo xtask vm` or written manual steps.
4. **LLM-judged checkers will not scale.** Every eval task needs a deterministic checker (file exists, page reports the submitted values).
5. **Public web pages as test targets will break.** Web-form tasks should use a local page shipped in `evals/`.
6. **One mouse, one desktop:** eval time grows linearly with tasks. Plan for VM snapshots before the set grows past 30.
7. **Indian office wedge:** check whether Tally's XML/HTTP interface covers the tasks before any clicking work (not verified).
8. **The name "DeskPilot" is already used.** Keep it as a code name and choose a public name before launch.
