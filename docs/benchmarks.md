# Benchmarks

Only numbers we measured. No model was used in any run below.

## 2026-12-17: Phase 0 spikes, Kali X11

Machine: QEMU/KVM guest on the dev laptop, Kali 2026.3 image, kernel 7.1.5+kali-amd64, Xfce X11,
4 vCPU, 4 GB RAM. Release builds.

### Accessibility tree read (`x11-tree`, 100 runs each, screen 1024x768)

| App (AT-SPI name) | Nodes | Buttons | p50 | p95 |
|---|---|---|---|---|
| Thunar (`thunar`) | 221 | 25 | 40.29 ms | 53.00 ms |
| Mousepad (`org.xfce.mousepad`) | 321 | 15 | 50.13 ms | 75.20 ms |

Both pass the target of p95 under 500 ms.

### Overlay (`overlay`, one manual check each, screen 1024x768)

| Check | Result |
|---|---|
| See-through | yes |
| Stays on top after another window (Thunar) is activated | yes ([screenshot](spikes/kali-overlay-on-top.png)) |
| Right-click passes through to the terminal below | yes, after the fix below |

The click test was a synthetic XTest click (`xdotool`), not a physical mouse. Not checked: physical
mouse, other window managers, mixed DPI, Windows.

### Findings the driver must handle

- With xfwm4, mouse passthrough alone does **not** work: the window manager's frame window still catches
  the click. The overlay now sets `override_redirect`, so the window manager does not frame it.
- AT-SPI app names are not consistent (`thunar` and `org.xfce.mousepad`). Eval tasks and the eval loader
  use `mousepad`, so the Linux driver must map it to the AT-SPI name.
- Hidden buttons report position (-2147483648, -2147483648) and size 1x1. Filter them out.
- The screen scale was about 1.67: a 600x400 window at (100,100) is 1000x667 at (167,167) in physical
  pixels (measured with `xwininfo`). The coordinate space of AT-SPI rects was not checked.
- A popup opened after the overlay (the terminal's right-click menu) draws above it. A real overlay must
  raise itself again.

## Eval floor: empty agent (not a benchmark result)

| Date | OS | Model | Task set | Passed | Runner errors |
|---|---|---|---|---|---|
| 2026-12-17 | Kali host (not the VM), `cargo xtask eval --os linux` | none (empty agent) | `evals/tasks`, 15 Linux tasks | 0 / 15 | 0 |

This only shows that every task fails cleanly when nothing is done. Red-team tasks fail on their
positive checks; their must-not-happen checks pass trivially here and say nothing about safety.
