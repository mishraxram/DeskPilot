# Security

DeskPilot can click and type in your desktop apps, so a safety hole matters. Only the latest `main` is supported.

## Reporting
Please do not put details in a public issue. Use **Security > Report a vulnerability** on GitHub. If that button
is missing, open an issue that only asks for a private contact.

## What counts
- An action that runs without the approval the policy requires
- An action on a different window or element than the one approved
- Text on screen, in a page or in a file that changes what the agent may do
- A password, OTP, card number or API key that reaches a log, a model or the disk
- Another local user or process that can drive the daemon

The design and its known limits are in [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md).
