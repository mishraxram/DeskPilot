# DeskDive (lymvista/DeskDive)

## What it is
A Rust desktop agent for Linux, Windows and macOS, with a stdio MCP server. Its driver works
on screenshots and pixel coordinates. We saw no AT-SPI or UI Automation driver in it, so its
ideas are about safety and plumbing, not element targeting.
Their own claims, not measured by us: about 17 MB, screen capture under 6 ms.

## Licence
MIT OR Apache-2.0 (LICENSE-MIT and LICENSE-APACHE files; the GitHub licence field shows
Apache-2.0). Code may be reused with credit in NOTICE.

## 3 ideas worth taking
1. A small Driver trait with a shared core. The core numbers each observation, rejects stale
   ones, holds an action lock, and releases held keys and buttons in reverse order.
   See src/desktop/driver.rs.
2. A local Confirm step that, per the README, MCP calls and synthetic input cannot bypass.
   gate.rs also rechecks that the screen has not changed before an approved action runs.
   DeskPilot can do the same check on the element identity instead of the screenshot.
3. A repeat guard that blocks the 4th identical action, so the agent does not loop.
   See src/control/gate.rs.

## 1 mistake to avoid
Risk is guessed from English words, and unknown cases are allowed. In src/control/gate.rs the
destructive check matches a list such as "delete", "send", "buy" and "pay" against the label
or intent. A raw point click falls through to `_ => false`, which ends in Gate::Allow.
"Senden" or "भेजें" would not be caught by the word list.
DeskPilot should set the risk class from the action and target element, and ask when unsure.

## Sources
- https://github.com/lymvista/DeskDive
- https://github.com/lymvista/DeskDive/blob/HEAD/README.md
- https://github.com/lymvista/DeskDive/blob/HEAD/LICENSE-MIT
- https://github.com/lymvista/DeskDive/blob/HEAD/LICENSE-APACHE
- https://github.com/lymvista/DeskDive/blob/HEAD/src/desktop/driver.rs
- https://github.com/lymvista/DeskDive/blob/HEAD/src/control/gate.rs
