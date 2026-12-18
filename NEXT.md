# Next

At most 3 active tasks.

1. Phase 1, Linux first. `driver-x11` observe is measured in the Kali VM (`docs/benchmarks.md`). `path` and `bounds` are done on Linux. The `Policy` object is done (callers send a `Proposal`). `act` passed one Kali VM run on 2026-12-18 (`docs/benchmarks.md`): text verified, menu seen open, `TargetMismatch`, `WindowChanged`, terminal refused. In that `act` run Claude typed the approvals on the owner's instruction, so it proves no human gate. The own-pid refusal passed one VM run the same day; a separate `deskpilot*` UI process is covered only by the unit-tested name rule. MCP to daemon to human approval is built and unit tested (`deskpilotd`, `deskpilot mcp`); one Kali VM run on 2026-12-18 passed with the approval typed by the owner (`type_text` only; `click_element` and `press_key` not run through MCP). Esc-Esc and pause on user input are built on Linux; Esc-Esc passed one Kali VM run (`docs/benchmarks.md`), pause is unit tested only. Next: the visible ACTING indicator and `doctor`, and `click_element` / `press_key` through MCP in the VM. The window-raise test in `driver-x11` is `#[ignore]`: run it under Xvfb with a window manager. Windows is deferred (`docs/ROADMAP.md`).
2. Phase 0 stays open until the Windows gate items pass (`docs/PHASE_0_REPORT.md`). Before a clean Kali snapshot, the owner changes the VM default password.
Known gap: a menu click is classed `External` (should be low-risk navigation; causes extra confirmations).
Other known gaps in the code are listed under "Phase 0 simplifications" in `docs/ARCHITECTURE.md`.
