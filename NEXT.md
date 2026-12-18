# Next

At most 3 active tasks.

1. Phase 1, Linux first. `driver-x11` observe is measured in the Kali VM (`docs/benchmarks.md`). `path` and `bounds` are done on Linux. The `Policy` object is done (callers send a `Proposal`). `act` passed one Kali VM run on 2026-12-18 (`docs/benchmarks.md`): text verified, menu seen open, `TargetMismatch`, `WindowChanged`, terminal refused. Approvals were typed by Claude on the owner's instruction, so no human gate is proven. The own-pid refusal passed one VM run the same day; a separate `deskpilot*` UI process is covered only by the unit-tested name rule. Next: plan the next Phase 1 step. Windows is deferred (`docs/ROADMAP.md`).
2. Phase 0 stays open until the Windows gate items pass (`docs/PHASE_0_REPORT.md`). Before a clean Kali snapshot, the owner changes the VM default password.
Known gap: a menu click is classed `External` (should be low-risk navigation; causes extra confirmations).
Other known gaps in the code are listed under "Phase 0 simplifications" in `docs/ARCHITECTURE.md`.
