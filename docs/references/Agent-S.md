# Agent-S (simular-ai/Agent-S)

Studied 2026-12-17 by reading web files only. Nothing was run or installed.

## What it is
A Python computer-use agent framework. Versions S1, S2, S2.5 and S3 live side by side.
It looks at screenshots, asks a model for the next step, and acts with pyautogui.

## Licence
Apache-2.0 (LICENSE file and GitHub licence field). Code may be reused with credit in NOTICE.

## 3 ideas worth taking
1. A separate reflection step (S3) reviews the run so far, to catch loops and failed actions.
   For DeskPilot: check in code first; call a model only when code cannot decide.
2. Check the model's output format before anything runs, and ask again if it is wrong.
   For DeskPilot: strict action types in crates/contract, rejected before the driver.
3. Two kinds of memory (S2): whole-task lessons and subtask steps, found by embedding similarity.
   For DeskPilot: a hint for picking a saved skill. The skill itself stays exact YAML.

Small extra: S3 keeps all text history but only the latest 8 images, which saves cost.

## 1 mistake to avoid
S3's local environment runs model-written bash and Python directly on the host.
We saw no sandbox, allowlist or confirmation in that file, only a warning in a docstring.
DeskPilot: no free shell for the model in v0.1; policy lives in code.

Also seen: an unreadable plan silently becomes a short wait. Report such errors instead.

## Source URLs
- https://github.com/simular-ai/Agent-S
- https://github.com/simular-ai/Agent-S/blob/main/LICENSE
- https://github.com/simular-ai/Agent-S/blob/main/gui_agents/s3/agents/worker.py
- https://github.com/simular-ai/Agent-S/blob/main/gui_agents/s3/agents/grounding.py
- https://github.com/simular-ai/Agent-S/blob/main/gui_agents/s3/utils/local_env.py
- https://github.com/simular-ai/Agent-S/blob/main/gui_agents/s2/core/knowledge.py
