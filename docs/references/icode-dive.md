# icode-dive (icodehq/icode-dive)

Read on 2026-12-17 (web/API only, nothing run). Commit 9fe3508.

## What it is
Open-source alternative to OpenAI Skydive: voice-first computer use, Electron UI plus Go sidecar.
One cloud realtime model calls tools on Windows, Linux and macOS. Uses coordinates; we saw no element tree.

## Licence
Apache-2.0 (LICENSE file and GitHub licence field). Code reuse is allowed with credit in NOTICE.

## Ideas worth taking
1. Reject stale observations
- Their way: refuse an action if the window id, window rect, DPI scale or frame window changed.
- Failure it fixes: clicking where a target used to be.
- Our redesign: same checks in the drivers, plus element id expiry and duplicate action id.
- Axis: success rate, safety.
2. Unknown tool counts as a side effect
- Their way: only a short list of read-only tools skips policy; everything else is a side effect.
- Failure it fixes: a new tool slips past the gate because nobody classified it.
- Our redesign: risk class is a required enum in the contract; missing or unknown means high-impact.
- Axis: safety.
3. Loop guards
- Their way: action limit, minimum gap between actions, stop on repeated clicks or no change (per architecture.md).
- Failure it fixes: blind retries that burn tokens.
- Our redesign: limits in the core loop, driven by the verifier result instead of frames only.
- Axis: cost per task.

## Mistake to avoid
In `auto` mode, sensitivity is judged only for `press` key combos (Win, Alt+F4, Ctrl+Shift+Esc).
A click or typed text on a Send, Delete or Buy control runs with no approval. Bad JSON input also
counts as not sensitive. (Default mode `review` asks for every side effect.) We must judge risk from the target element and its effect, and fail closed on bad input.

## Sources
- https://github.com/icodehq/icode-dive/blob/9fe35080fc6fa192961ab084f5cf2057c2afc971/README.md
- https://github.com/icodehq/icode-dive/blob/9fe35080fc6fa192961ab084f5cf2057c2afc971/LICENSE
- https://github.com/icodehq/icode-dive/blob/9fe35080fc6fa192961ab084f5cf2057c2afc971/docs/architecture.md
- https://github.com/icodehq/icode-dive/blob/9fe35080fc6fa192961ab084f5cf2057c2afc971/sidecar/internal/policy/policy.go (`IsSideEffect`, `Evaluate`, `sensitiveReason`)
- https://github.com/icodehq/icode-dive/blob/9fe35080fc6fa192961ab084f5cf2057c2afc971/sidecar/internal/live/tool_bridge.go (the call to `Evaluate`)
- https://github.com/icodehq/icode-dive/blob/9fe35080fc6fa192961ab084f5cf2057c2afc971/sidecar/internal/tools/actions.go (`validateActiveObservation`)
