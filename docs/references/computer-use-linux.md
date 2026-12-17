# agent-sh/computer-use-linux

Read 2026-12-17. Nothing was built or run.

## What it is
A Rust MCP server and CLI for controlling Linux desktops: AT-SPI trees, screenshots, window targeting and input, across GNOME, KDE, Hyprland, niri, COSMIC, i3, Sway, wlroots and X11.

## Licence
MIT ("Copyright (c) 2026 Avi Fenesh"; LICENSE file and GitHub field agree). Code may be reused with credit in NOTICE.

## Ideas worth taking
1. Snapshot ids. Each tree has a `snapshot_id`; a call with a stale one is refused before any window is raised or input is sent.
2. Small trees. Tree detail levels and a byte limit keep results short, and `get_tree_page` searches the cached snapshot without reading the desktop again. The README claims one sequence fell from about 404 KB to about 41 KB (their number, not measured by us).
3. Act and verify in one call. Changing tools can return a new screenshot and tree; `set_value` reads the value back (password fields stay unverified). The README also warns that X11 XTEST can type the wrong symbols on non-US layouts while reporting success, so our X11 driver should re-read text before Enter or submit.

Also useful: `doctor` returns one JSON readiness report with blockers and the next step.

## Mistake to avoid
The snapshot id is optional. Without it, an element index resolves against the latest tree, which may not be the one the model saw. `element_identifier` is not checked against a snapshot at all. In DeskPilot, `observation_id` must be mandatory on every action.

## Sources
- https://github.com/agent-sh/computer-use-linux/blob/main/README.md
- https://github.com/agent-sh/computer-use-linux/blob/main/LICENSE
