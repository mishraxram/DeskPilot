# DeskPilot platform matrix

Status: 2026-12-18. **Tested on Kali X11 in the test VM: `observe` (Mousepad, Thunar) and `act` click and type (Mousepad only, one run, see `benchmarks.md`), the refusal of a window owned by the driver's own process (one run), and MCP to daemon with a human terminal approval (`type_text` only, one run). On Windows 11 the driver's `observe` (classic Notepad, one secret-field page) and `act` (one HTA page, scripted approvals) are tested, see `benchmarks.md`; the Windows daemon (`observe`, `click_element`, `press_key`, `type_text`, named pipe, ACTING banner) passed VM runs, approvals typed by Claude, so no human gate is proven (`benchmarks.md`).**

Cells are `detected / tested`. "Detected" = what `deskpilot doctor` reports. It reports the session, X server and XTEST, AT-SPI, notifications and the daemon socket; rows it does not probe are not "detected" by it.
"Tested" = passed on a real desktop. CI and Xvfb runs do not count. `no` = not tested.
`plan` = planned (not all in v0.1; phases are in `ROADMAP.md`). `later` = after v1. `unsup` = doctor must report it as unsupported.

| Feature | Windows 10 | Windows 11 | Kali X11 | Ubuntu X11 | Wayland |
|---|---|---|---|---|---|
| Session and OS detection (doctor) | plan / no | plan / no | yes / no | yes / no | yes / no |
| observe (accessibility tree) | plan / no | plan / yes | plan / yes | plan / no | unsup / no |
| click_element | plan / no | plan / yes (driver, VM) | plan / yes | plan / no | unsup / no |
| type_text, press_key | plan / no | plan / yes (driver, VM; key: Tab) | plan / type yes, key no | plan / no | unsup / no |
| Stale and wrong-window reject | plan / no | plan / stale yes, window no | plan / window yes, stale no | plan / no | unsup / no |
| Acting indicator | plan / no | plan / yes | plan / notification yes, banner log only | plan / no | unsup / no |
| Terminal approval | plan / no | plan / yes (typed by Claude) | plan / yes | plan / no | unsup / no |
| Esc-Esc and pause on user input | plan / no | plan / Esc-Esc yes, mouse pause yes (driver, VM), keyboard pause no | plan / Esc-Esc yes, pause no | plan / no | unsup / no |
| Browser tier (CDP) | plan / no | plan / no | plan / no | plan / no | later / no |
| Screenshot and blackout | plan / no | plan / no | plan / no | plan / no | later / no |
| Click-through overlay | plan / no | plan / no | plan / no | plan / no | later / no |
| Global hotkey | plan / no | plan / no | plan / no | plan / no | unsup / no |

## Test lab

Planned VMs are Windows 11 and Kali only. Windows 10 and Ubuntu X11 have no planned VM, so they
will stay "not tested" until one is added. Building on Ubuntu 22.04 is not a desktop test.

## OS notes per feature

- **Linux tree:** AT-SPI must be running (`at-spi2-core`).
- **Qt apps (Linux):** need `QT_ACCESSIBILITY=1` to expose elements.
- **Electron apps:** need `--force-renderer-accessibility`. Without it the tree is thin or empty.
- **Custom-drawn apps:** expose few elements. They need the vision tier (Phase 3).
- **Linux typing:** XTEST can type wrong symbols on non-US layouts and still report success.
  The design reads text back before any submit.
- **X11 security:** any client can read the screen and keys and inject input. See `THREAT_MODEL.md`.
- **Overlay on Kali (Xfce):** transparency probably needs the compositor switched on.
  The fallback is a small borderless window.
- **Global hotkey on Linux:** the chosen crate covers X11 only.
- **Windows UAC:** prompts run on the secure desktop. DeskPilot must not control it; doctor says so.
- **Windows elevated apps:** input from a normal process is expected to be blocked (not verified here).
- **Wayland:** v0.1 has no driver. A later driver uses portals (`ashpd`). Never go through XWayland
  and never switch the session silently. Ubuntu's default session may be Wayland (not verified here).
