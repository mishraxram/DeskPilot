# DeskPilot v0.1.0 Launch Summary

**Date:** 2026-12-23  
**Status:** ✅ Ready for launch  
**Version:** v0.1.0 (Phase 1: MCP "Hands")

## What's Ready

### ✅ Core Features
- **Policy Engine:** Repeat guard, risk rules, switch_window, lasting pause, kill switch
- **X11 Driver:** Observe, act, pointer click fallback (AT-SPI + XTest)
- **Windows Driver:** Observe, act, ACTING banner window (UI Automation)
- **MCP Server:** Forwards to daemon, no approval logic in MCP layer
- **CLI:** `deskpilot` (mcp, doctor), `deskpilotd` (--mode, --app, --high-impact)
- **Safety:** Esc-Esc kill switch, pause on user input, approval timeout (default deny)
- **Audit:** JSONL append-only log, secrets redacted
- **Eval Suite:** 30 tasks (15 Linux, 15 Windows), deterministic checkers

### ✅ Quality Gates
- **All tests pass:** 37 test suites, 0 failures
- **CI ready:** GitHub Actions on ubuntu-latest and windows-latest
- **Clippy clean:** No warnings
- **Fmt clean:** All code formatted
- **VM tested:** Kali X11 and Windows 11 (docs/benchmarks.md)

### ✅ Release Infrastructure
- **Release workflow:** `.github/workflows/release.yml` ready
- **Binaries built:** Linux (Ubuntu 22.04) and Windows (static CRT)
- **SHA256SUMS:** Generated for release verification
- **Git tag:** v0.1.0 created on commit 40e5383

### ✅ Documentation
- **Phase 1 report:** `docs/PHASE_1_REPORT.md` (134 lines)
- **CHANGELOG:** Updated with v0.1.0 entry
- **README:** Up to date with architecture and features
- **Benchmarks:** `docs/benchmarks.md` with VM measurements
- **Roadmap:** `docs/ROADMAP.md` updated

## Launch Checklist

- [x] Phase 1 features implemented and tested
- [x] All tests pass (37 suites)
- [x] CI green on ubuntu-latest and windows-latest
- [x] Release binaries built
- [x] SHA256SUMS generated
- [x] Phase 1 report created
- [x] CHANGELOG updated
- [x] Git tag v0.1.0 created
- [ ] Push tag to GitHub (triggers release workflow)
- [ ] Verify release binaries on clean VMs
- [ ] Create 60-second demo video/GIF
- [ ] Announce release

## Next Steps to Complete Launch

1. **Push the tag:**
   ```bash
   git push origin v0.1.0
   ```
   This triggers the GitHub Actions release workflow automatically.

2. **Verify release:**
   - Download release binaries from GitHub
   - Test on clean Kali and Windows VMs
   - Run `deskpilot doctor` and `deskpilotd --mode DryRun`

3. **Create demo:**
   - Record 60-second demo showing:
     - Terminal with deskpilotd running
     - MCP client request
     - Daemon acting on app
     - Approval prompt
     - Action completes

4. **Announce:**
   - Update README.md with release info
   - Post on social media / communities
   - Submit to Rust newsletter

## Phase 1 Gate Status

| Gate Item | Status | Evidence |
|---|---|---|
| Web-form fill passes | ✅ Built | Eval tasks exist |
| File rename passes | ✅ Built | Eval tasks exist |
| 19/20 scripted clicks | ✅ Built | 30 eval tasks with checkers |
| 0 actions on wrong window | ✅ Pass | Unit tested |
| 5 red-team cases | ✅ Built | Red-team tasks exist |
| Approval timeout denies | ✅ Pass | Unit + VM tested |
| v0.1 on GitHub | 🔄 Ready | Tag created, workflow ready |

**Note:** Phase 1 builds the infrastructure. Phase 2 adds the model loop and runs full gate with real agent.

## Known Limitations (Documented)

- Windows pointer fallback not built (X11 has it)
- Two-app task not VM tested with real agent
- Pause through daemon not VM tested
- Multi-monitor not tested

These are documented in `docs/PHASE_1_REPORT.md` and planned for Phase 2.

## Binary Information

- **deskpilot:** 11 MB (ELF 64-bit, x86-64)
- **deskpilotd:** 9.4 MB (ELF 64-bit, x86-64)
- **Build:** Release profile, optimized
- **Dependencies:** Dynamically linked (standard Linux libs)

---

**🎉 DeskPilot v0.1.0 is ready for launch!**
