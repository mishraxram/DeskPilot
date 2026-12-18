# DeskPilot

[![ci](https://github.com/mishraxram/DeskPilot/actions/workflows/ci.yml/badge.svg)](https://github.com/mishraxram/DeskPilot/actions/workflows/ci.yml)

A desktop agent, written in Rust, for real tasks in real apps on Linux (X11) and Windows.

**Status: early development, not ready for daily use.** It runs on Kali X11 in a test VM. On Windows 11 the
driver can read the screen and act (tested in a VM). The Windows daemon, `deskpilot mcp` and the ACTING banner passed VM runs
(observe, click, type, key press; approvals typed by the test agent, so no human gate is proven; limits in `docs/benchmarks.md`).

## Goals
- Act on elements by role and name, with pixels only as a last resort
- Keep the policy in code between the model and the desktop
- Check the result of every step
- Make repeated tasks cheap, and support a local mode

## How it works
```
MCP client -> deskpilot mcp -> deskpilotd (policy, approval, audit) -> driver -> app
```

## What has been tested
On Kali X11: reading the accessibility tree (Mousepad, Thunar), click and type (Mousepad), and typing through
MCP with a human approving in the terminal. See [`docs/PLATFORM_MATRIX.md`](docs/PLATFORM_MATRIX.md) and
[`docs/benchmarks.md`](docs/benchmarks.md) for how often and under which conditions.

Esc twice stops the daemon from acting (tested in the Kali and Windows 11 VMs). Your own input pauses it
(built for both; so far only mouse input is tested, on Windows, in a VM).

While it acts, the daemon shows an ACTING banner in its terminal and a desktop notification (on Windows a small
on-screen banner instead, tested in a VM). If it cannot be shown, the action is not run.

Not built yet: the on-screen overlay, the vision fallback and skills.

## Try it (test VM only)
Needs a Linux X11 session with AT-SPI running. On Windows the same commands passed VM runs (limits in `docs/benchmarks.md`).

```sh
cargo build --release -p cli
./target/release/deskpilotd --mode review --app mousepad
```

Then add `deskpilot mcp` as a stdio MCP server in your client. The default mode is `dry-run`, which changes nothing.

## Safety
External and high-impact actions need your confirmation, and no answer means no. Every action is written to a
local audit log. Read [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md) before trusting it with anything.

## Documents
[Architecture](docs/ARCHITECTURE.md) · [Roadmap](docs/ROADMAP.md) · [Contributing](CONTRIBUTING.md) ·
[Security](SECURITY.md)
