# OpenAdapt (OpenAdaptAI/OpenAdapt)

## What it is
A Python project that turns a human or agent demonstration into a repeatable desktop or web
workflow. Compiled replays run without model calls. It checks important actions and signs
receipts. The GitHub page showed 1933 stars on 2026-12-17.

## Licence
MIT (LICENSE file and GitHub licence field). Code may be reused with credit in NOTICE.

## 3 ideas worth taking
1. Check element identity before every click. Record role, name, ancestry, window and process.
   Re-read them just before input. Refuse if they changed, if a twin exists in the window,
   or if the element tree was cut short.
2. Read back after each write and record how it was checked (for example same screen,
   reopened, or system of record). A write-ahead log, keyed by run and task, lets a restart
   skip saves that were already verified. An uncertain save is held and not retried.
3. Compile a successful run into a replay with no model calls. Limit repair: clicks are never
   repaired, and a repaired fill selector is kept only if the whole run ends verified.
   Their own claim, not measured by us: 219 model calls down to 10 on a paired run of
   36 tasks, and 0 calls on warm replays.

## 1 mistake to avoid
The quick replay path can change real data with no gate. The README says: "`flow replay`
performs every recorded action, including real saves. Use a test or staging copy; it does not
ask for approval or check the saved record." The safer checked path is a separate command.
In DeskPilot, every replay path must go through the same policy and approval code.

## Sources
- https://github.com/OpenAdaptAI/OpenAdapt
- https://github.com/OpenAdaptAI/OpenAdapt/blob/HEAD/README.md
- https://github.com/OpenAdaptAI/OpenAdapt/blob/HEAD/LICENSE
- https://github.com/OpenAdaptAI/OpenAdapt/blob/HEAD/CAPABILITIES.md
