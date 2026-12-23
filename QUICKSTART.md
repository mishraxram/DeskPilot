# DeskPilot Quick Start Guide

Get DeskPilot running in 5 minutes.

## What is DeskPilot?

DeskPilot is a desktop agent that performs real tasks in real applications on Linux (X11) and Windows 10/11. It uses accessibility APIs to understand your desktop and takes actions with your approval.

## Prerequisites

### Linux (X11)
- X11 session (not Wayland)
- Mousepad, Thunar, or Firefox installed
- Rust toolchain (for building from source)

### Windows
- Windows 10 or 11
- Notepad, Explorer, or Chrome installed
- Rust toolchain (for building from source)

## Installation

### Option 1: Download Pre-built Binaries (Recommended)

1. Go to [Releases](https://github.com/mishraxram/DeskPilot/releases/tag/v0.1.0)
2. Download the binary for your platform:
   - **Linux:** `deskpilot-linux-x86_64`
   - **Windows:** `deskpilot-windows-x86_64.exe` and `deskpilotd-windows-x86_64.exe`
3. Verify the download with SHA256SUMS
4. Make the Linux binary executable: `chmod +x deskpilot-linux-x86_64`

### Option 2: Build from Source

```bash
git clone https://github.com/mishraxram/DeskPilot.git
cd DeskPilot
cargo build --release -p cli
```

Binaries will be in `target/release/`:
- `deskpilot` (or `deskpilot.exe` on Windows)
- `deskpilotd` (or `deskpilotd.exe` on Windows)

## Quick Start (5 minutes)

### Step 1: Check Your System

```bash
./deskpilot doctor
```

This checks:
- Your desktop session (X11 on Linux, any on Windows)
- Accessibility APIs (AT-SPI on Linux, UI Automation on Windows)
- Input capabilities (mouse, keyboard)

**Expected output:**
```
os: linux, session: x11
atspi: ok
xtest: ok
xinput: ok
notifications: ok
ready. Everything above is detected, not tested.
```

### Step 2: Start the Daemon

Open a terminal and start the daemon in **dry-run mode** (safe, no actions):

```bash
./deskpilotd --mode dry-run --app mousepad --app thunar
```

**What this does:**
- Allows the agent to see Mousepad and Thunar
- Shows the plan for each action but doesn't execute it
- Logs everything to `deskpilot-audit.jsonl`

### Step 3: Try Your First Task (Optional)

In another terminal, use an MCP client (like Claude Code) to connect:

```bash
# Example: Ask the agent to observe Mousepad
echo '{"jsonrpc":"2.0","id":1,"method":"observe","params":{"app":"mousepad"}}' | ./deskpilot mcp
```

Or use Claude Code with the DeskPilot MCP server configured.

### Step 4: Switch to Review Mode (Real Actions)

When you're ready for real actions:

```bash
./deskpilotd --mode review --app mousepad --app thunar --timeout-secs 60
```

**What changes:**
- Agent asks for your approval before each action
- You have 60 seconds to approve (default) or it denies
- Press `Esc` twice to stop everything

## Example Tasks

### Task 1: Create a Note in Mousepad

**Goal:** Create a new note with text "Buy milk"

**Prompt to MCP client:**
```
Create a file note.txt in the current folder with the text "Buy milk" using Mousepad.
```

**What happens:**
1. Agent observes Mousepad
2. Plans: type "Buy milk", save as "note.txt"
3. Asks for approval (in review mode)
4. Executes actions
5. Verifies the file exists

### Task 2: Rename a File in Thunar

**Goal:** Rename "draft.txt" to "report-final.txt"

**Prompt to MCP client:**
```
Rename draft.txt to report-final.txt using Thunar.
```

**What happens:**
1. Agent observes Thunar
2. Plans: select file, press F2, type new name
3. Asks for approval
4. Executes actions
5. Verifies the file was renamed

## Configuration

### Custom High-Impact Rules

Mark certain words as high-impact for an app:

```bash
./deskpilotd --mode review \
  --app mousepad \
  --high-impact mousepad=Delete \
  --high-impact mousepad=Close
```

This raises actions on elements containing "Delete" or "Close" to high-impact risk.

### Custom Audit Log Location

```bash
./deskpilotd --mode review --app mousepad --audit /var/log/deskpilot.jsonl
```

### Custom Approval Timeout

```bash
./deskpilotd --mode review --app mousepad --timeout-secs 120
```

Agent waits 2 minutes for your approval (default: 60 seconds).

## Safety Features

### Kill Switch
Press **Esc twice** to stop everything immediately.

### Pause on Input
Any mouse or keyboard input pauses the agent until you approve the next action.

### Approval Timeout
If you don't approve within the timeout (default 60s), the action is denied.

### Audit Log
Every action is logged to `deskpilot-audit.jsonl` (JSONL format, secrets redacted).

## Troubleshooting

### "Wayland is not supported"

**Problem:** You're running a Wayland session.

**Solution:** Log out and choose "X11 Session" or "Xorg" at the login screen.

### "No window found for app"

**Problem:** The app isn't running or isn't in the foreground.

**Solution:** Open the app first (e.g., `mousepad &` or `thunar &`).

### "Element has no action"

**Problem:** The accessibility tree doesn't expose a clickable action.

**Solution:** On X11, DeskPilot falls back to pointer clicks. On Windows, try a different app with better UI Automation coverage.

### Agent keeps asking for approval

**Problem:** You're in `review` mode (ask before each action).

**Solution:** Use `--mode act` for automatic low-risk actions (still asks for high-impact actions).

## Next Steps

- Read the [Architecture Guide](README.md#architecture)
- Check [Benchmarks](docs/benchmarks.md) for measured performance
- Review the [Threat Model](docs/THREAT_MODEL.md) for security details
- Explore [Eval Tasks](evals/tasks/) for example use cases

## Getting Help

- **Issues:** [GitHub Issues](https://github.com/mishraxram/DeskPilot/issues)
- **Discussions:** [GitHub Discussions](https://github.com/mishraxram/DeskPilot/discussions)
- **Documentation:** [docs/](docs/)

---

**Ready to use DeskPilot? Start with `./deskpilot doctor` to check your system!**