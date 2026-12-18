## What and why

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
- [ ] `cargo xtask ci` passes
- [ ] Real-desktop check in a test VM (say which), or not needed because:
- [ ] New numbers are in `docs/benchmarks.md` with date, OS, model and task set

## Rust notes
