# VM start-up plan and Phase 0 spikes

Status: 2026-12-17. The Kali image matches its SHA256, boots, and both Kali spikes pass (numbers in
`docs/benchmarks.md`). The Windows ISO is downloaded (Windows 11 Enterprise **LTSC** evaluation, not
regular Enterprise). Windows was installed on 2026-12-18 and the tree spike passed; the overlay spike did not start there (no OpenGL 2.0). The virtio-win download
finished; its checksum is not yet compared. The Kali VM has no `clean` snapshot yet.

Windows ISO SHA256, computed locally and **not verified against the publisher**:
`67cec5865eaa037a72ddc633a717a10a2bed50778862267223ddb9c60ef5da68`.

## Host facts (checked 2026-12-17)

- 12 CPU threads with VT-x, 15 GB RAM, 269 GB free disk.
- QEMU 11.1.3 with the gtk and sdl displays, OVMF firmware and the `kvm_intel` module are present.
- `swtpm` (Windows 11 wants a TPM) and the MinGW compiler are installed.
- `/dev/kvm` is readable and writable by the current user (checked 2026-12-17, through a session ACL), so no group change is needed.
- 15 GB RAM is enough for one VM at a time, not both.

## Which VM tool

| Option | New installs | Snapshots | Scriptable from `cargo xtask` | Verdict |
|---|---|---|---|---|
| Plain QEMU/KVM | `swtpm` only | yes (qcow2) | yes, one command line | **pick** |
| libvirt + virt-manager | several packages and a service | yes | yes, through XML and `virsh` | easier first setup, more moving parts |
| VirtualBox | large, own kernel module | yes | yes | no |

VMs live in `~/vms/`, outside the repo. Networking is QEMU user mode, so a VM cannot be reached from the
LAN. Do not share your home folder with a VM; use one dedicated folder for moving binaries.

## Downloads (each needs your yes)

| What | From | Rough size (not verified) |
|---|---|---|
| Kali prebuilt QEMU image | kali.org, "Virtual Machines" | 3-4 GB |
| Windows 11 Enterprise evaluation ISO (time-limited) | Microsoft Evaluation Center | 6-7 GB |
| virtio-win driver ISO (optional) | Fedora virtio-win | under 1 GB |
| Crates `uiautomation`, `atspi`, `eframe` and their dependencies | crates.io | `eframe` pulls a large window and GL tree |

After fetching the crates, run `cargo tree` and report any `-sys` or `cc` crate before using them.

Verify each file against the publisher's SHA256 before booting it.

Installs: `sudo apt install swtpm gcc-mingw-w64-x86-64` and `rustup target add x86_64-pc-windows-gnu`.

## Start-up steps

1. Kali first. Unpack the image, boot it with 4 GB RAM and 4 CPUs, log in to an Xfce **X11** session,
   change the default password, update, take a snapshot named `clean`.
2. Windows 11: create a 64 GB qcow2 disk, start `swtpm`, boot the ISO with OVMF Secure Boot and 6 GB RAM,
   install, take a snapshot named `clean`.
3. Write the exact QEMU command lines here once they boot. Only then turn them into `cargo xtask vm`.

Kali command that boots (2026-12-17). The second drive shows `~/vms/share` to the guest, read-only:

```
qemu-system-x86_64 -name kali-test -machine q35 -enable-kvm -cpu host -smp 4 -m 4G \
  -drive file=$HOME/vms/kali/disk2/kali-linux-2026.3-qemu-amd64.qcow2,if=virtio,format=qcow2 \
  -drive file=fat:ro:$HOME/vms/share,format=raw,if=virtio,readonly=on \
  -nic user,model=virtio-net-pci -device virtio-vga -device usb-ehci -device usb-tablet -display gtk
```

Windows (run `swtpm` first; `vars.fd` is a copy of the OVMF Secure Boot vars file):

```
swtpm socket --tpm2 --tpmstate dir=$HOME/vms/windows/tpm --ctrl type=unixio,path=/tmp/swtpm.sock
qemu-system-x86_64 -enable-kvm -machine q35,smm=on -cpu host,hv_relaxed,hv_vapic,hv_spinlocks=0x1fff,hv_time -smp 6 -m 6G \
  -global driver=cfi.pflash01,property=secure,value=on \
  -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.secboot.fd \
  -drive if=pflash,format=raw,unit=1,file=$HOME/vms/windows/vars.fd \
  -chardev socket,id=chrtpm,path=/tmp/swtpm.sock -tpmdev emulator,id=tpm0,chardev=chrtpm -device tpm-tis,tpmdev=tpm0 \
  -drive if=none,id=d0,format=qcow2,file=$HOME/vms/windows/win.qcow2 -device ide-hd,drive=d0,bus=ide.0,bootindex=1 \
  -drive if=none,id=cd,media=cdrom,readonly=on,file=$HOME/vms/windows/<windows-11-eval>.iso -device ide-cd,drive=cd,bus=ide.1,bootindex=2 \
  -device qemu-xhci -device usb-tablet \
  -drive if=none,id=ans,format=raw,readonly=on,file=fat:$HOME/vms/windows/answer -device usb-storage,drive=ans,removable=on \
  -nic none -serial file:$HOME/vms/windows/serial.log -monitor unix:/tmp/win.mon,server,nowait -display gtk
```

Files go in by plugging a read-only copy of a folder in from the QEMU monitor. It is a snapshot, so plug
it in again after a rebuild:

```
drive_add 0 if=none,id=s2,format=raw,readonly=on,file=fat:ro:<home>/vms/share
device_add usb-storage,drive=s2,id=u2,removable=on
```

The guest sends output back with `> \\.\COM1`, which lands in `serial.log`.

## Spikes

The spikes are throwaway code in `spikes/`. The root `Cargo.toml` gets `exclude = ["spikes"]`, so CI
does not build their dependencies. They are built on the host and **run only inside the VMs**. They read and draw; they
send no clicks or keys. Confirm every crate API on docs.rs before writing it.

| Spike | Crate | Passes when | Record |
|---|---|---|---|
| Windows tree | `uiautomation` | prints role, name and rectangle of the buttons in a real app (Notepad); 10 runs in a row succeed | button count, time p50 and p95 |
| Kali X11 tree | `atspi` | the same for Mousepad (AT-SPI name `org.xfce.mousepad`) and Thunar; 10 runs in a row succeed | button count, time p50 and p95 |
| Overlay, both | `eframe` | a see-through window stays on top, and a click passes through to the app below | screenshot and yes/no per OS |

How to run, inside a VM only:

| Command | Needs |
|---|---|
| `x11-tree <app-name> [runs]` | an X11 session with the AT-SPI bus running; the app already open. A wrong name prints the names it can see |
| `win-tree <part-of-window-title> [runs]` | the app already open |
| `overlay [seconds]` | on Kali, a running compositor (Xfce has one); it closes itself after 60 seconds by default |

Checked on the Kali host on 2026-12-17: `x11-tree` and `overlay` build and pass clippy, and the one
`x11-tree` unit test passes. With the `x86_64-pc-windows-gnu` target,
`win-tree` and `overlay` also pass clippy and build release `.exe` files. `win-tree` passed in the Windows 11
VM on 2026-12-18 (`docs/benchmarks.md`); `overlay` did not start in that VM (no OpenGL 2.0), so it is untested on Windows.
The Kali runs are recorded in `docs/benchmarks.md`. On Linux `win-tree` is only a stub.

Binaries: Kali spikes build natively here. Windows spikes are cross-compiled with the GNU target. CI
keeps using MSVC, so a spike that passes is not proof that the MSVC build behaves the same.

## Top 5 risks, and what would prove each one wrong

| # | Risk | It is not a real risk if |
|---|---|---|
| 1 | Real apps expose too few elements in the accessibility tree, so the vision tier carries most tasks. | in both VMs, at least 90% of the controls that the 30 tasks need have a role and a usable name |
| 2 | Kali AT-SPI is too slow or flaky for step-by-step verification. | the Kali spike reads a window in under 500 ms at p95 over 100 runs with no failure **Disproven on Kali** (2026-12-17, `docs/benchmarks.md`); Windows 11 Notepad read measured 2026-12-18, too few runs to judge. |
| 3 | The click-through overlay does not work on Xfce X11. | the overlay spike passes on Kali with the default compositor **Disproven on Kali** (2026-12-17, `docs/benchmarks.md`); Windows not tested (the VM has no OpenGL 2.0). |
| 4 | Windows lags, because the host is Linux and Windows only runs in one VM and in CI. | the Windows spike passes in the VM and CI is green on `windows-latest` in the same week |
| 5 | Scope is too big for one person new to Rust (two drivers, policy, MCP in Phase 1). | the three spikes are done within one week and the first Kali driver `observe` within two |

The thresholds are proposed targets, not measurements.
