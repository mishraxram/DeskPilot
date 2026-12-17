# freefall (walidboulanouar/freefall)

Read on 2026-12-17 (web/API only, nothing run). Commit 8fc22dd.

## What it is
A voice and screen agent. Python "brain" plans, a client executes. macOS comes first (Swift app);
Windows and Linux are only previews. Works with many models, has an MCP server, streams the whole screen by default.

## Licence
MIT (LICENSE file and GitHub licence field). Code reuse is allowed with credit in NOTICE.

## Ideas worth taking
1. Instant commands that skip the model
- Their way: fixed phrases ("scroll down") map straight to commands, through the same safety gate and mode.
- Failure it fixes: a model call costs time and money for a trivial step.
- Our redesign: match skills and simple commands before calling the planner. Policy still checks them.
- Axis: cost and speed per task.
2. Numbered element commands (`press #N`, `type #N "text"`)
- Their way: act on an accessibility element. Plain typing is risk-checked locally; a pixel click waits for a safety model.
- Failure it fixes: pixel targets are hard to judge and slow to clear.
- Our redesign: element targets (role + name + id) get a rule-based risk check in code; vision clicks get the stricter path.
- Axis: speed, success rate.
3. Offline speed and success bench
- Their way: simulated app, per-stage clocks, p50/p95; a planner qualifies only if it passes every safety check.
- Failure it fixes: speed and safety claims with no way to reproduce them.
- Our redesign: same rule in crates/evals with the mock driver and mock model.
- Axis: measured speed and success. (Their numbers are their claims; we did not check them.)

## Mistake to avoid
Settings can turn confirmations off (quit/close still ask). DeskPilot keeps the gate in code for
send, post, delete, pay and install, with no setting that switches it off.
## Sources
- https://github.com/walidboulanouar/freefall/blob/8fc22dd0255aebf05d1aa777dd2920ebdcdd472a/README.md
- https://github.com/walidboulanouar/freefall/blob/8fc22dd0255aebf05d1aa777dd2920ebdcdd472a/LICENSE
- https://github.com/walidboulanouar/freefall/blob/8fc22dd0255aebf05d1aa777dd2920ebdcdd472a/BENCHMARKS.md
