# Security Policy

DeskPilot can click and type in your desktop apps, so a safety hole matters.

## Supported Versions

Only the latest commit on `main` is supported during early development.

| Version | Supported |
| --- | --- |
| `main` (unreleased `0.1.0`) | Yes |
| Older commits / tags | No |

## Reporting a Vulnerability

Please do **not** put vulnerability details in a public issue or pull request.

1. Use **Security > Report a vulnerability** on GitHub:
   <https://github.com/mishraxram/DeskPilot/security/advisories/new>
2. If that button is unavailable, open a minimal issue asking only for a private contact channel.

Include, if safe to share:
- Affected OS, session type (X11/Windows), and commit SHA
- Minimal steps to reproduce (run only in a test VM)
- What safety invariant failed (redact any personal or secret data)

## What Counts as a Security Issue

- An action that runs without the approval the policy requires
- An action on a different window or element than the one approved
- Text on screen, in a web page, or in a file that changes what the agent may do
- A password, OTP, card number, or API key that reaches a log, a model, or disk
- Another local user or process that can drive the daemon or forge approvals
- Bypassing the `ACTING` indicator requirement or the Esc-Esc kill switch

## Disclosure and Known Limits

This project is in early development and **not ready for daily use**. Test agent
actions only inside a dedicated VM. The design and its known residual risks are
documented in [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md).
