# Installing DeskPilot

Complete installation guide for Linux and Windows.

## Table of Contents

- [System Requirements](#system-requirements)
- [Linux Installation](#linux-installation)
- [Windows Installation](#windows-installation)
- [Verifying Installation](#verifying-installation)
- [Building from Source](#building-from-source)
- [Uninstalling](#uninstalling)

## System Requirements

### Linux

- **OS:** Ubuntu 22.04+, Debian 11+, Kali Linux 2023+, or any X11 distribution
- **Desktop:** X11 (Xorg) session — Wayland is not supported yet
- **RAM:** 512 MB minimum, 1 GB recommended
- **Disk:** 50 MB for binaries, 200 MB for build artifacts
- **Accessibility:** AT-SPI2 (usually pre-installed on GNOME, KDE, Xfce)

### Windows

- **OS:** Windows 10 (version 1903+) or Windows 11
- **Desktop:** Any (no special requirements)
- **RAM:** 512 MB minimum, 1 GB recommended
- **Disk:** 50 MB for binaries, 200 MB for build artifacts
- **Accessibility:** UI Automation (built into Windows)

## Linux Installation

### Option 1: Download Pre-built Binary (Recommended)

1. **Download the binary:**
   ```bash
   wget https://github.com/mishraxram/DeskPilot/releases/download/v0.1.0/deskpilot-linux-x86_64
   wget https://github.com/mishraxram/DeskPilot/releases/download/v0.1.0/deskpilotd-linux-x86_64
   ```

2. **Verify the download:**
   ```bash
   wget https://github.com/mishraxram/DeskPilot/releases/download/v0.1.0/SHA256SUMS
   sha256sum -c SHA256SUMS
   ```

3. **Make executable:**
   ```bash
   chmod +x deskpilot-linux-x86_64
   chmod +x deskpilotd-linux-x86_64
   ```

4. **Install (optional):**
   ```bash
   sudo cp deskpilot-linux-x86_64 /usr/local/bin/deskpilot
   sudo cp deskpilotd-linux-x86_64 /usr/local/bin/deskpilotd
   ```

### Option 2: Build from Source

See [Building from Source](#building-from-source) below.

## Windows Installation

### Option 1: Download Pre-built Binaries (Recommended)

1. **Download the binaries:**
   - `deskpilot-windows-x86_64.exe`
   - `deskpilotd-windows-x86_64.exe`

2. **Verify the download:**
   ```powershell
   # Download SHA256SUMS
   Invoke-WebRequest -Uri "https://github.com/mishraxram/DeskPilot/releases/download/v0.1.0/SHA256SUMS" -OutFile "SHA256SUMS"
   
   # Verify
   Get-Content SHA256SUMS | ForEach-Object {
       $hash, $file = $_ -split '\s+'
       $actual = (Get-FileHash $file.TrimStart('*').Trim() -Algorithm SHA256).Hash.ToLower()
       if ($actual -eq $hash) { Write-Host "$file : OK" } else { Write-Host "$file : FAILED" }
   }
   ```

3. **Run:**
   ```powershell
   .\deskpilot.exe doctor
   .\deskpilotd.exe --mode dry-run --app notepad
   ```

### Option 2: Build from Source

See [Building from Source](#building-from-source) below.

## Verifying Installation

### Check Your System

```bash
./deskpilot doctor
```

**Expected output (Linux X11):**
```
os: linux, session: x11
atspi: ok
xtest: ok
xinput: ok
notifications: ok
ready. Everything above is detected, not tested.
```

**Expected output (Windows):**
```
os: windows
uiautomation: ok
input_hooks: ok
banner_window: ok
ready. Everything above is detected, not tested.
```

### Test the Daemon

```bash
./deskpilotd --mode dry-run --app mousepad --app thunar
```

**Expected:** Daemon starts and waits for MCP client connections.

### Test MCP Server

```bash
echo '{"jsonrpc":"2.0","id":1,"method":"observe","params":{"app":"mousepad"}}' | ./deskpilot mcp
```

**Expected:** JSON response with observation data (if Mousepad is running).

## Building from Source

### Prerequisites

**Linux:**
```bash
# Ubuntu/Debian
sudo apt install build-essential pkg-config libdbus-1-dev

# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source $HOME/.cargo/env
```

**Windows:**
1. Install [Rust](https://rustup.rs/)
2. Install [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with "Desktop development with C++"

### Build Steps

```bash
# Clone the repository
git clone https://github.com/mishraxram/DeskPilot.git
cd DeskPilot

# Build release binaries
cargo build --release -p cli

# Binaries are in target/release/
ls target/release/deskpilot*
```

### Build Options

**Debug build (faster compilation, slower runtime):**
```bash
cargo build -p cli
```

**Single crate (faster, only CLI):**
```bash
cargo build --release -p cli
```

**With tests:**
```bash
cargo test --workspace
```

## Uninstalling

### Linux

```bash
# If installed to /usr/local/bin
sudo rm /usr/local/bin/deskpilot
sudo rm /usr/local/bin/deskpilotd

# Remove audit logs (optional)
rm deskpilot-audit.jsonl
```

### Windows

1. Delete `deskpilot.exe` and `deskpilotd.exe`
2. Remove audit logs (optional): `del deskpilot-audit.jsonl`

## Troubleshooting Installation

### Linux: "Wayland is not supported"

**Problem:** You're running a Wayland session.

**Solution:**
1. Log out
2. At the login screen, click the gear icon
3. Choose "X11 Session" or "Xorg"
4. Log back in

### Linux: "AT-SPI not found"

**Problem:** Accessibility APIs not installed.

**Solution:**
```bash
# Ubuntu/Debian
sudo apt install at-spi2-core

# Fedora
sudo dnf install at-spi2-core

# Arch
sudo pacman -S at-spi2-core
```

### Windows: "UI Automation not available"

**Problem:** UI Automation not initialized.

**Solution:** Restart your computer, or run:
```powershell
# Check Windows version
winver
```

Make sure you're on Windows 10 version 1903+ or Windows 11.

### Build Error: "failed to connect to the display"

**Problem:** No X11 display available (headless server).

**Solution:** DeskPilot requires a desktop session. Use a machine with a GUI, or run in a VM with a desktop.

## Next Steps

- Read the [Quick Start Guide](QUICKSTART.md)
- Check [Architecture](README.md#architecture)
- Review [Security](docs/THREAT_MODEL.md)
- Explore [Examples](evals/tasks/)

---

**Need help?** Open an [issue](https://github.com/mishraxram/DeskPilot/issues) or start a [discussion](https://github.com/mishraxram/DeskPilot/discussions).