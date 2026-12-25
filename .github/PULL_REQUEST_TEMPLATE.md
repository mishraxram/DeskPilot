## What and why
- Target branch: `develop` (or `main` only for stable releases from `develop`)

## Review & scope
- [ ] Focused diff (under ~400 lines) with no unrelated drive-by changes
- [ ] Solves a concrete issue/task and includes tests for new behavior or bug fixes

## Reference approach and our design
- Reference (Skydive or a clone):
- Its failure mode:
- Our design:
- Axis improved (success, cost, speed or privacy):

## Safety
- [ ] No new path from a caller to a driver that skips the policy
- [ ] External and high-impact actions still need a human confirmation; timeout still denies
- [ ] No passwords, OTPs or card numbers read, typed or logged

Evidence (tests or audit lines):

## Both operating systems
- [ ] Works on Windows and Kali, or the gap is written in `docs/ROADMAP.md`

## Testing
- [ ] `cargo xtask ci` passes locally and GitHub CI (`check (ubuntu-latest)`, `check (windows-latest)`) is green
- [ ] Real-desktop check in a test VM (say which), or not needed because:
- [ ] New numbers are in `docs/benchmarks.md` with date, OS, model and task set

## Rust notes
