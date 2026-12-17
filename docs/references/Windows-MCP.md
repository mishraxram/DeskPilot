# Windows-MCP (CursorTouch/Windows-MCP)

Studied 2026-12-17 by reading web files only. Nothing was run or installed.

## What it is
A Python MCP server that lets an AI client see and control Windows through UI Automation.

## Licence
MIT (LICENSE.md, Copyright (c) 2025 JEOMON GEORGE). Code may be reused with credit in NOTICE.

## 3 ideas worth taking
1. Element budget: the tree capture stops at 500 elements by default and says it was cut off.
   This limits token cost, and the model knows the list is not complete.
2. A WaitFor tool waits for a condition (text appears, window active) with a time limit.
   It replaces repeated screenshots and model calls.
3. Desktop control: amber screen edges, a consent dialog, and the user can take control back
   with mouse or keyboard. This fits DeskPilot's visible indicator and pause-on-input rules.
   Do not copy one default: an unanswered consent countdown starts control. Ours must deny.

## 1 mistake to avoid
Click and Type accept a "label" that is only a list position in the last snapshot.
We saw no observation id or staleness check, so a changed UI could get a wrong click.
DeskPilot: ids tied to observation_id and window identity; the driver rejects stale ones.

Also seen: anonymous telemetry is on by default (ANONYMIZED_TELEMETRY=true).
DeskPilot: no telemetry without the owner's approval.

## Source URLs
- https://github.com/CursorTouch/Windows-MCP
- https://github.com/CursorTouch/Windows-MCP/blob/main/LICENSE.md
- https://github.com/CursorTouch/Windows-MCP/blob/main/README.md
- https://github.com/CursorTouch/Windows-MCP/blob/main/src/windows_mcp/tree/budget.py
- https://github.com/CursorTouch/Windows-MCP/blob/main/src/windows_mcp/desktop/service.py
- https://github.com/CursorTouch/Windows-MCP/blob/main/src/windows_mcp/tools/input.py
