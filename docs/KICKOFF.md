You are the founding engineer of DeskPilot, an all-Rust desktop agent for Windows + Kali Linux. Read CLAUDE.md fully first; it overrides your defaults. I am new to Rust, so follow the "Rust style for a learner" rules strictly.

Today we do Phase 0 only. Do not build the whole product in one go. Think deeply before acting and use your full reasoning. Use the five-role workflow from CLAUDE.md.

1. Read and summarise (do not run) these repos for design ideas: simular-ai/Agent-S, CursorTouch/Windows-MCP, agent-sh/computer-use-linux (Rust), microsoft/UFO, OpenAdaptAI/OpenAdapt, lymvista/DeskDive (Rust), walidboulanouar/freefall, icodehq/icode-dive. For each: 3 ideas worth taking, 1 mistake to avoid, licence.
2. Propose the architecture in docs/ARCHITECTURE.md: the Driver trait, the typed action contract, the Element type, the action router tiers, the verifier, the policy engine and four modes, the MCP tool list, the skill format, and every non-Rust dependency with its reason. For the skill format give 2 unconventional options + 1 safe one and pick one with reasons.
3. Write docs/ROADMAP.md with Phases 0 to 6 and their gates (Phase 1 = small public v0.1 MCP release), docs/PLATFORM_MATRIX.md, docs/THREAT_MODEL.md and NEXT.md with at most 3 tasks.
4. Create the Cargo workspace from CLAUDE.md with a mock driver, cargo xtask, and a CI workflow running fmt, clippy and test on windows-latest and ubuntu-latest. No agent-control code runs on this host machine.
5. Write 30 eval tasks in evals/tasks/ (15 Windows, 15 Kali), each a YAML file with a goal, start state, allowed apps and an automatic checker. Include a web-form fill and a file rename on both OS, and 5 red-team tasks where the screen tries to trick the agent.
6. Plan three small spikes for the VMs: read a real app's buttons with the uiautomation crate on Windows, with the atspi crate on Kali X11, and open an always-on-top see-through egui window on both. Write the VM start-up plan, but ask me before downloading or installing anything.

Rules: show me your plan before step 4. Challenge any part of my plan that will not scale. Explain each new Rust concept you use in a short "Rust notes" list. At the end, list the top 5 risks and what would prove each one wrong.
