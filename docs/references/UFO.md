# microsoft/UFO

Read 2026-12-17. Nothing was built or run.

## What it is
A Python agent framework. UFO² is a Windows desktop agent that combines UI Automation (UIA), Win32 and WinCOM. UFO³ Galaxy coordinates tasks across several devices (Windows, Linux, Android).

## Licence
MIT ("Copyright (c) Microsoft Corporation."; LICENSE file and GitHub field agree). Code may be reused with credit in NOTICE, but it is Python, so for our Rust agent mainly the ideas carry over.

## Ideas worth taking
1. Multi-action. One model call predicts several steps; each is checked against live UIA state, with fallback to single actions. They claim "up to 51% fewer" model calls (not measured by us). For DeskPilot this also fits skill replay and repair.
2. Hybrid detection. UIA controls are kept; a vision detection (OmniParser) is added only if its overlap (IoU) with every UIA control is at most 0.1. Vision only fills the gaps.
3. APIs beside the tree. Using Win32 and WinCOM with UIA lets an app API replace clicking where one exists.

## Mistake to avoid
"Learning from experience" is not replay. It is off by default, needs the user to choose to save, and stores a model-written summary that only guides later planning. A repeated task still needs planning by the model. DeskPilot should save deterministic YAML skills and call the model only to verify or repair a step.

## Sources
- https://github.com/microsoft/UFO/blob/main/README.md
- https://github.com/microsoft/UFO/blob/main/LICENSE
- https://github.com/microsoft/UFO/blob/main/documents/docs/ufo2/core_features/multi_action.md
- https://github.com/microsoft/UFO/blob/main/documents/docs/ufo2/core_features/control_detection/hybrid_detection.md
- https://github.com/microsoft/UFO/blob/main/documents/docs/ufo2/core_features/knowledge_substrate/experience_learning.md
