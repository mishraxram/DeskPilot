# Phase 0 report (2026-12-17)

**Status (2026-12-18): all four gate rows below pass. The overlay spike (a build item) is untested on Windows, so Phase 0 stays open and is not tagged.**

## Gate

| Gate item | State |
|---|---|
| Both VMs start with a documented step | Kali: yes (`docs/VM_AND_SPIKES.md`). Windows: yes, Windows 11 (`docs/VM_AND_SPIKES.md`). |
| Both spikes read a real app's buttons | Kali: yes. Windows: yes, classic Notepad, 10 of 10 runs (`docs/benchmarks.md`). |
| 30 tasks run and fail cleanly | Yes. 15 Linux and 15 Windows tasks (Windows 11 VM, 2026-12-18) fail cleanly against an empty agent, 0 runner errors. |
| CI green on windows-latest and ubuntu-latest | Yes, run 50110240293 on commit c55e5ca: ubuntu-latest 37 tests, windows-latest 36 tests, 0 failed. CI is not proof that a desktop works. |

## Numbers

- Accessibility tree read, p50/p95: Thunar 40.29/53.00 ms, Mousepad 50.13/75.20 ms (Kali VM).
- Empty-agent floor: 0/15, 0 runner errors. Not a benchmark result.
- Cost per task: none measured, no model was used.

Details are in `docs/benchmarks.md`.

## Files

Cargo workspace (`crates/`, `xtask/`), 30 tasks in `evals/tasks/`, spikes, CI workflow and `docs/`.

## What broke

- The overlay did not pass clicks through under xfwm4 until it set `override_redirect`.
- AT-SPI app names are not consistent (`thunar`, `org.xfce.mousepad`); the Linux driver must map them.

## Open items

- Kali VM: default password not changed, no `clean` snapshot.
- virtio-win checksum not compared. Windows ISO hash not verified against the publisher.
- The Windows VM has a `clean` snapshot, a local admin with a blank password and no network. Keep it offline. The disk has since changed from that snapshot (test files in `C:\t`).
- The Windows VM desktop shows "Windows License is expired" (seen 2026-12-18; `slmgr /dlv`: evaluation grace time expired, `0xC004F009`, 2 rearms left, none used). An expired evaluation build may shut itself down during long runs.
- The overlay spike is untested on Windows: on 2026-12-18 it did not start in the VM (no OpenGL 2.0).

## Top 5 risks

| Risk | What would prove it wrong |
|---|---|
| AT-SPI trees are missing or poor in common Linux apps, so vision is needed often | The eval apps expose every needed element by role and name in the VM |
| Windows code drifts while deferred | Windows CI stays green (first run passed) and the UIA spike reads a real app's buttons |
| File-based checks miss harm done outside the task folder | Red-team runs with a real agent, checked against a VM snapshot diff, show no other changes |
| The policy trusts fields the caller supplies (mode, approver, ids) | A daemon-owned policy object, with tests that a model or MCP client cannot set them |
| Skill replay breaks often when an app's UI changes, so it saves little | Measured replay success and cost on repeated tasks, including after an app update |
