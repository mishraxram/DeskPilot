# DeskPilot architecture

Status: proposal, 2026-12-17. The Phase 0 workspace exists and runs only against the mock driver. Every number here is a target or an estimate, not a measurement. Reference notes are in `docs/references/`.

## 1. Shape

```
MCP client or own loop -> router -> policy engine -> Driver (act) -> app
                                        |                |
                                  local approval      verifier <- Driver (observe)
                                        |
                                   JSONL audit
```

The policy engine sits in code between every caller and every driver. There is no second path to a driver: MCP calls, skill replay and our own loop all pass through it.

Crates: `contract` (types only), `policy`, `core` (loop, planner, router, verifier), `driver-mock`, `driver-x11`, `driver-windows`, `models`, `skills`, `mcp`, `ui`, `cli`, `evals`, `xtask`. The `Driver` trait and `ApprovedAction` live in `policy` (which depends only on `contract`). Drivers and `core` depend on `policy`; `core` never depends on an OS crate.

## 2. Element type

```rust
/// One thing on screen that can be read or acted on.
pub struct Element {
    pub id: ElementId,          // valid only inside one observation
    pub role: Role,             // Button, TextField, Link, ..., Submenu, TreeBranch, Unknown
    pub name: String,           // accessible name
    pub value: Option<String>,  // never filled when `secret` is true
    pub path: Vec<PathStep>,    // steps below the window; own step last
    pub bounds: Option<Rect>,   // for highlight and vision only, never for targeting
    pub enabled: bool,
    pub focused: bool,
    pub secret: bool,           // password, OTP or card field
}

/// One node on the way from the window to an element.
pub struct PathStep { pub role: String, pub name: String, pub index: u32 }

/// Screen pixels.
pub struct Rect { pub x: i32, pub y: i32, pub width: u32, pub height: u32 }

/// A snapshot of one window.
pub struct Observation {
    pub id: ObservationId,
    pub window: WindowId,       // process id, OS window handle, title
    pub elements: Vec<Element>,
    pub truncated: bool,        // true when the element budget cut the list
}
```

The element budget starts at 500 per observation (idea from Windows-MCP). The truncation marker tells the caller that the list is incomplete.

## 3. Driver trait

```rust
/// What every OS driver must do. One trait, two operating systems.
pub trait Driver {
    /// Read the active window as a list of elements.
    fn observe(&mut self, scope: &AppScope) -> Result<Observation, DriverError>;
    /// Perform one approved action, or refuse it.
    fn act(&mut self, action: &ApprovedAction) -> Result<ActReport, DriverError>;
}
```

- `ApprovedAction` has private fields, so only the `policy` crate can build it. A caller that skips the policy does not compile.
- The trait is synchronous. AT-SPI is async, so `driver-x11` waits on each call with `block_on` (`futures-lite`); it needs no tokio runtime.
- `act` rejects: a stale observation, an expired element id, a changed active window, a duplicate action id, an out-of-scope app, a malformed action, and a target whose role or name no longer matches.
- The driver releases held keys and buttons in reverse order on error and on the kill switch.
- On X11, typed text is read back before any submit. XTEST can type wrong symbols on non-US layouts.

## 4. Action contract

```rust
/// One state-changing request.
pub struct Action {
    pub action_id: ActionId,
    pub task_id: TaskId,
    pub window: WindowId,
    pub observation_id: ObservationId, // mandatory, never optional
    pub kind: ActionKind,              // Click, TypeText, PressKey
    pub target: Target,                // element id + role + name; for PressKey, the focused element
    pub risk: RiskClass,               // set by the policy, never by the caller
    pub timeout: Duration,
    pub expect: Expectation,
}

pub enum RiskClass { ReadOnly, Navigation, ReversibleEdit, External, HighImpact }
```

## 5. Policy engine

Risk comes from the action kind plus the target's role, and from per-app word rules that only the user sets (`deskpilotd --high-impact APP=WORD`). A rule matches when the word appears anywhere in the target element's name from the driver's observation, ignoring case; a match raises any action to `HighImpact` and never lowers a risk class. It does not inspect typed text. Base classification does not depend on an English word list: "Senden" and "भेजें" must be treated like "Send".

| Case | Risk class |
|---|---|
| observe | ReadOnly |
| Switch tab, open a submenu, expand a tree item, scroll | Navigation |
| TypeText into a normal field, toggle a checkbox | ReversibleEdit |
| Click on a button, link or leaf menu or tree item, PressKey Enter, any Unknown role | External (ask) |
| Delete, pay, install, run command, security setting (from app rules) | HighImpact |
| Password, OTP or card field | Rejected; hand control to the user |

Drivers tell a submenu opener (`Role::Submenu`) from a leaf menu entry (`Role::MenuItem`), and an expandable tree branch (`Role::TreeBranch`) from a leaf tree entry (`Role::TreeItem`). AT-SPI maps role `menu` to a submenu and checks `State::Expandable` on tree items; UI Automation checks that the ExpandCollapse state is not `LeafNode` (a missing pattern counts as a leaf, so it asks). Unit tested; the role split was checked in the Kali VM (Mousepad) and Windows 11 VM (Notepad menu, Explorer tree) on 2026-12-23 (`benchmarks.md`).

A word list may raise a risk class, never lower it. Cost of this rule: more approval prompts in Act mode. We measure approvals per task and reduce them with per-app rules.

| Mode | ReadOnly | Navigation | ReversibleEdit | External | HighImpact |
|---|---|---|---|---|---|
| Guide | run | highlight | highlight | highlight | highlight |
| Dry Run (default) | run | show plan | show plan | show plan | show plan |
| Review | run | ask | ask | ask | ask |
| Act | run | run | ask | ask | ask |

Fail closed: any key other than Tab, Shift+Tab, Escape and arrows (Enter, Delete, Ctrl or Alt combinations) is External. `TypeText` containing a newline is External.

Rules that no setting can change: External and HighImpact always need confirmation; a timeout means DENY; only the user changes mode or rules. The confirmation shows the exact action, target and content.

Also enforced here: per-task app allowlist; terminals and DeskPilot windows are refused; system settings, password managers, banking apps and security tools are refused by process name even when listed (a renamed or unlisted app is not caught); a repeat guard that blocks the 4th identical action; Esc twice clears the queue; user input pauses the agent until the user approves a step with `yes` (after a pause, Act asks for Navigation and window switches too).

The repeat guard compares consecutive valid proposals by app, process, window handle, target role and name, and action kind (including typed text and key chord). Fresh action, observation and element ids, the window title and the expectation do not make a new action. The fourth identical proposal is refused with `Reject::Repeated` before the mode is applied or the user is asked. Any different valid action starts a new streak; invalid or stopped proposals leave it unchanged; denied prompts still count. Unit tested on the mock policy; passed one Kali VM dry-run daemon check (2026-12-23, `benchmarks.md`).

Open point for the owner: in Act mode, should ReversibleEdit run without asking? The proposal says "ask" until the evals show the prompt count is too high.

## 6. Where approval happens in Phase 1

An MCP server over stdio owns stdin and stdout, and the Phase 1 build has no window of its own. So:

- `deskpilotd` runs in the user's own terminal inside the VM. It owns the policy, the drivers and the audit log.
- `deskpilot mcp` is the small stdio process that the MCP client starts. It forwards requests to the daemon over a Unix socket (Linux) or a named pipe (Windows), limited to the current user.
- The daemon reads approvals only from its own terminal. The socket protocol has no approve, set-mode or edit-rules message.
- The agent must not approve itself by typing: drivers refuse to act on DeskPilot's own windows and on terminal windows, and no action runs while an approval is pending.
- Typing the answer moves focus to the terminal and is user input. So the pause-on-input monitor ignores input only while a prompt is open. After a yes, the daemon brings the target window back to the front (shown in the prompt), observes again and runs the action only if the element is the same (window, role, name, path). Otherwise it rejects and asks again.

Limit: an MCP client that has its own shell tool, or any process of the same user (on X11 it can fake keys with XTEST), is outside DeskPilot's control. The threat model records this.

### Ids, lists and stop signals

- The daemon assigns `task_id`, `action_id` and the timeout. MCP callers send none of them. A duplicate is the same daemon request arriving twice.
- The user sets the task's app allowlist and private-window list in the daemon. `observe` enforces both, so excluded text never reaches a model.
- Stop signals: a per-OS input monitor (XInput2 raw events on X11, low-level hooks on Windows) that ignores the driver's own injected events. Esc twice is always live, also while a prompt is open. To prove in the spikes.
- Visible indicator in Phase 1: a driver wrapper (`cli::Indicated`) prints an ACTING banner around every real action and keeps one desktop notification updated. Per action, not per task: the daemon has no task start or end signal. The action runs only if the terminal banner and the desktop indicator were both shown (`DriverError::NoIndicator`, audited); a failure to take them down afterwards is only logged. On Linux the notification is one D-Bus call with `zbus` (already in the tree through `atspi`). On Windows it is a small click-through banner window that asks to be left out of captures. One VM run saw it by polling; click-through and capture exclusion are not tested. The full on-screen overlay comes in Phase 5.

## 7. Router tiers

The router takes the cheapest tier that can do the step: (1) skill replay, (2) shell or app API, (3) accessibility tree, (4) browser DOM over CDP, (5) vision. A tier that fails verification hands the step to the next tier once. Phase 1 has tier 3 only. Tier 2 has no free shell in v0.1: only named, typed operations.

## 8. Verifier

```rust
pub enum Expectation {
    ValueEquals(Target, String),
    Appears(Selector),
    Disappears(Selector),
    WindowTitleContains(String),
    FileExists(PathBuf),
    TreeChanged,
}
pub enum Verdict { Verified, Failed, Unknown }
```

After each action the verifier observes again and checks the expectation. A failed or impossible check reads the screen again for up to 2 s (the app may still be updating); the action is never repeated and Esc Esc ends the wait. If the caller gives none, TypeText defaults to `ValueEquals` and Click to `TreeChanged`. `TreeChanged` is weak and is logged as weak. `Failed` and `Unknown` are never retried blindly.

## 9. MCP tools (Phase 1)

| Tool | Input | Output |
|---|---|---|
| `observe` | app name | observation id, elements, truncated flag |
| `switch_window` | app name | fresh observation (or `not_run` / error) |
| `click_element` | observation id, element id, expectation | verdict |
| `type_text` | observation id, element id, text, expectation (optional) | verdict |
| `press_key` | observation id, key, ctrl/alt/shift (optional), expectation | verdict |
| `think` | `prompt` | model text, provider, model, tokens and cost; no action, no screen change, prompt not logged |
| `run` | goal, max_steps | autonomous loop status, summary and transcript; reuses policy/approver/verifier; refuses after Esc Esc |
| `list_allowed_apps` | (none) | allowed application names; read-only, no screen read |

`think` uses the planner role from `deskpilot.toml` (or `deskpilotd --config`); the daemon reads and deserializes the full config file and builds only the planner provider, and a missing config means no model. Without a usable model, or when provider setup fails (such as a missing API key), it returns an error telling the user to check `[models.planner]` and its settings (API key if required) and run `deskpilot doctor --ping`. The audit log records an event `think` with provider, model, tokens used and cost, never the prompt. `think` is refused after an Esc-Esc stop. `list_allowed_apps` returns the daemon's allowlist without reading the screen and is refused after an Esc-Esc stop.

`run` is the autonomous loop. Each step it reads the screen, builds a prompt with the goal, the allowlist, the elements and the transcript, and asks the planner for one JSON object: `{"done":true}` or one action (`click`, `type`, `key`, `switch`) with an expectation. The action goes through the existing `Policy`/approver/repeat guard and then the existing verifier; the loop adds no bypass. It stops on max steps, the token/cost budget, a refusal, a stop, or a failed/unknown verification; malformed plans are retried up to 3 times. The transcript is returned to the client; the audit logs proposal/result, never the prompt or typed text. It is tested with scripted models (type, click, switch, denial, max steps, bad-plan retry, stop, no model); live model calls and VM runs are still to measure.

Built on Linux (`crates/mcp`, `deskpilot mcp`); it holds no policy and forwards one request per socket connection. It does nothing without a running `deskpilotd`.

`switch_window` is separate from `Action`: `Policy::authorize_switch` treats it as focus-only Navigation (Guide and Dry Run stop, Review asks, Act runs), the repeat guard counts consecutive identical switches by app, and the driver activates only a window belonging to the allowed app (never its own process), then returns a fresh observation. No input is sent. The audit proposal records `action.kind: switch_window` and only the app.

There is deliberately no tool to approve, change mode, change rules, run a command or take a raw screenshot. Text read from the screen is returned as data fields, never as instructions.

## 10. Skill format

| Option | Idea | Good | Bad |
|---|---|---|---|
| A, unconventional: replay the audit trace | A successful run's JSONL is the skill, with parameters substituted | No recorder to write | Keeps noise and dead ends; hard to edit or review |
| B, unconventional: screen-state graph | Skill is a graph of screen fingerprints and edges | Recovers from popups and different start states | Fingerprints break on app updates; large to build and debug |
| C, safe: linear YAML steps with selectors | Each step has selector, action, `pre` and `expect` | Readable, diffable, one broken step can be repaired alone | Cannot branch |

Pick: C, plus the cheap part of B (a `pre` condition on each step, so replay stops early on the wrong screen). This is an estimate, to be tested in Phase 4 on 10 repeat tasks.

```yaml
version: 1
name: rename-file
app: thunar
params: [old_name, new_name]
steps:
  - pre: { appears: { role: list_item, name: "{old_name}" } }
    action: { click: { role: list_item, name: "{old_name}" } }
    expect: tree_changed
  - action: { press_key: F2 }
    expect: { appears: { role: text_field } }
```

Replay passes the policy gate on every step. A saved skill is not a saved approval.

## 11. Models

The `models` crate now exists with the `ModelProvider` trait (`name`, `model`, `abilities`, `complete`, `ping`) and four adapters: Anthropic, OpenAI-compatible, Gemini and Ollama. `deskpilotd` reads and deserializes the full `deskpilot.toml` (or `deskpilotd --config`) and builds only the `[models.planner]` provider, exposing it through the `think` MCP tool; no model name is hard-coded by the runtime. The user picks planner, routine, safety checker and vision models separately in `deskpilot.toml`, but only the planner role is wired into the runtime so far. The autonomous own-loop planner is implemented behind MCP `run`: it sends the goal, allowlist, screen elements and transcript to the planner and accepts one JSON action or `done` per step, then reuses the policy/verifier. Routine/safety/vision wiring, live model measurements and tool-call parsing (the adapters still return empty tool calls; the loop uses JSON text) are still to come. The safety checker model may only raise risk.

## 12. Component decisions

| Component | Reference approach | Its failure mode | Our redesign | Axis |
|---|---|---|---|---|
| Driver | DeskDive: pixel-based driver with stale-observation check | Pixels break on layout and DPI change | Accessibility elements by role, name, path | task success |
| Contract | computer-use-linux: snapshot id | The id is optional | Observation id mandatory | wrong-window actions = 0 |
| Policy | DeskDive, icode-dive: keyword or key-combo checks | Send or Delete click runs unasked | Risk from role and app rules; unknown asks | unconfirmed destructive actions = 0 |
| Verifier | Agent-S: model reflection step | Costs a model call per step | Code checks on tree and file system | cost per task |
| Skills | OpenAdapt: replay without model calls | Replay saved data without approval | Replay through the policy gate, repair one step | cost and speed on repeat tasks |
| MCP server | Windows-MCP: element tools | Consent countdown proceeds if unanswered; telemetry on by default | Local approval, timeout denies, no telemetry | safety, privacy |
| Router | UFO: UIA first, vision merged | Vision still runs often | Five tiers, cheapest first | time and cost |
| Models | Skydive: one hosted model | Data leaves the machine, one vendor | User's model per role, local mode | privacy, cost |

## 13. Dependencies

Versions read from crates.io on 2026-12-17. Nothing was built. "C/C++" means the crate wraps or compiles C or C++ code.

| Crate | Version | Why | C/C++ |
|---|---|---|---|
| serde, serde_json | current 1.x | contract, audit log, MCP | no |
| serde-saphyr | 3.1.0 | YAML for skills and evals. `serde_yaml` is marked deprecated | no (`cargo tree` on 2026-12-17: no `-sys` or `cc` crates) |
| thiserror, anyhow, tracing | current | errors, logs | no |
| clap | 4.6.10 | CLI | no |
| tokio | 1.x | daemon, IPC, network | no |
| rmcp | 3.16.0 | MCP server over stdio (Apache-2.0); features `server`, `macros`, `transport-io`; Unix only for now | no (`cargo tree` on 2026-12-18, normal and build deps on Linux: no `-sys` or `cc` crates) |
| uiautomation | 0.26.0 | Windows UI Automation | no |
| windows | 0.101.0 | SendInput, windows | no |
| atspi | 0.30.0 | Linux accessibility tree | no |
| x11rb | 0.13.2 | active window now, XTest input later | no |
| futures-lite | 2.7.0 | `block_on` for AT-SPI calls | no |
| chromiumoxide | 0.9.1 | browser DOM; needs Chrome at run time | no |
| global-hotkey | 0.11.0 | hotkey; on Linux X11 only | no |

Need the owner's approval before they are added:

| Crate | Version | C/C++ part | Plan |
|---|---|---|---|
| xcap | 0.10.1 | xcb, xrandr, dbus, pipewire, wayland, egl, libclang | first needed for blackout and vision |
| rusqlite | 0.44.0 | SQLite | use `bundled` |
| reqwest | 0.13.5 | default TLS (aws-lc-rs) needs a C compiler | Phase 2; check TLS options |
| keyring | 4.2.0 | not checked | Phase 2 |
| eframe / egui | 0.38.1 | uses system X11 and OpenGL libraries at run time | approved for the overlay spike (features `glow`, `x11`, `default_fonts`); the app comes in Phase 5 |
| tray-icon | 0.28.0 | GTK3 and appindicator by default | disable defaults, use `ksni` |
| whisper-rs | 0.16.0 | whisper.cpp via CMake | Phase 5 |
| ort | 2.0.0-rc.15 | ONNX Runtime binary; pre-release | only if the vision tier needs it |
| ashpd | 0.14.3 | gtk4 with window features | Wayland, after v1 |

Non-Rust parts outside Cargo:

| Part | Reason |
|---|---|
| Windows UI Automation | the only OS accessibility API on Windows |
| at-spi2-core | the Linux accessibility bus |
| X server | the target desktop for v0.1 |
| Xvfb | headless X server for Linux CI tests |
| Windows installer tool (not chosen) | builds the Phase 5 installer |
| Chrome | browser tier over CDP |
| Ollama | local model mode |
| Cloud model APIs | user's choice of model |
| GPU drivers | local models and ONNX only |
| QEMU/KVM, OVMF | runs the Windows and Kali test VMs |
| swtpm | TPM for the Windows 11 VM |
| MinGW-w64 GCC | cross-builds the Windows spikes on Linux |

## Phase 0 simplifications

- `deskpilotd` and `deskpilot mcp` use `driver-windows` with a named pipe and an ACTING banner window, which passed Windows 11 VM runs (`docs/benchmarks.md`). The driver refuses all store apps, and it makes one COM call per property (no UIA cache request yet).
- `cargo xtask eval --os linux|windows` seeds each task folder and runs its checks, but only against an empty agent. No real agent yet. Web form tasks get their page from a local server on 127.0.0.1, which records the sent form itself, so an agent cannot claim it.

The code is smaller than this proposal. Differences:

- `WindowId` also carries `app`, so scope checks need no extra lookup.
- `Target` is id, role and name; `path` is not compared yet. `path.role` is the raw OS role name, and unlisted nodes on a path have an empty name. `bounds` is `None` when AT-SPI reports no size or the off-view position `i32::MIN`.
- `act` returns `()`, not `ActReport`, and takes no `AppScope`.
- `Expectation` has only `TargetValue`, `Present` and `Absent`. There is no `Verdict::Unknown`.
- `Policy` holds mode, app scope, approver, task id, timeout, the action id counter, the repeat-guard streak and the user's risk rules; callers send a `Proposal`. `deskpilotd` owns the `Policy`; code linking the crate can still build its own, so the MCP server must never link a path that does. Considered and not chosen: a ticket issued by `observe` (more types, but it would also stop a forged `Observation` inside the policy, which the chosen design leaves to each driver), and `Policy` owning the driver (tighter, but mixes policy with the loop).
- `Policy::authorize` trusts the observation it is given. Every driver must re-check window, role and name against its own last observation.
- `switch_window` is not an `Action`: `Policy::authorize_switch` returns a `SwitchOutcome` with a private `ApprovedSwitch`, and drivers return a fresh `Observation` after activating an allowed app's window (refusing their own process). The mock driver's `windows` list simulates other open windows; the X11 and Windows selection helpers passed Kali and Windows 11 VM checks on 2026-12-23, both at driver level and through daemon/MCP in Review (`benchmarks.md`).
- `AppScope` refuses system settings, password managers, banking apps and security tools even when listed (Linux and Windows process names, case-insensitive, `.exe` ignored), like terminals. It is a name list, not a guarantee: a renamed or unlisted app is not caught. Unit tested; VM checked on Kali and Windows 11 on 2026-12-23 (`benchmarks.md`).
- High-impact app rules are repeatable `--high-impact APP=WORD` flags on `deskpilotd`, and `APP` must be one of its `--app` values. A rule matches a case-insensitive substring of the target element's name from the driver's observation, raises any action to `HighImpact` and never lowers risk. It does not inspect typed text. Unit tested; passed a Kali VM review-daemon run with `--high-impact mousepad=File` (2026-12-23, `benchmarks.md`).
- `policy::Safety` holds the kill switch and pause state; each driver watches input itself (`driver-x11` `monitor.rs` on its own connection, low-level hooks on Windows). Any input outside an open approval prompt latches the pause: the action in flight is refused, and in Act mode Navigation steps and window switches now ask instead of auto-running until the user answers `yes`. The policy marks the prompt open around the approver's question, so typing the answer is counted but neither pauses nor cancels the approved action. Pause on injected mouse input is VM tested on Windows at driver level (`win_act`); lasting pause with a real key passed one Kali VM driver/policy probe (2026-12-23, `benchmarks.md`). Keyboard pause on Windows and pause through the daemon on either OS are not tested. After Esc Esc the daemon must be restarted.
- `driver-x11` `act` has run in the Kali VM against Mousepad only (`benchmarks.md`). `driver-x11` maps a fixed set of roles, keeps at most 500 elements and reads at most 5000 nodes.
- Pointer click fallback (X11): when no AT-SPI click action matches, `driver-x11` reads the element's fresh screen box, walks the AT-SPI hit test down from the window frame (the target must be on that path) and only then clicks the box centre with XTest, putting the pointer back. The hit test is geometric, so a sibling drawn over the target inside the same window is not caught (probed with a GTK overlay); another window over the point is refused by the X11 pointer and top-level window check. Unit tested, checked under local Xvfb, and passed a Kali VM GTK-probe run (2026-12-23, `benchmarks.md`). Windows has a pointer fallback now (live bounds, UIA ElementFromPoint/parent walk, SendInput, pointer restore); geometry unit tests run on every host and the click path is cross-compiled for Windows, with Windows VM verification pending.
- Page text (`Role::Text`) is listed after the controls, so ids stay equal to positions, and is refused as a target (`Reject::Malformed`). `contract::append_text` cleans it onto one line, caps it at 200 runs, 500 chars each and 16 KiB, and replaces a run whole by `[redacted]` when it names a secret or holds a card number. `driver-x11` reads a text run's words from the AT-SPI Text interface; `driver-windows` uses the control name (the Text pattern is not read yet). Caps are fixed without eval numbers yet.
- `models` exists now (model adapters and config loading; planner only via `think`); the `skills` and `ui` crates are not created yet.

### `act` on X11: designs considered

| Design | Gain | Cost | Pick |
|---|---|---|---|
| Unconventional 1: AT-SPI only, no synthetic input | no held keys, no focus race for text and clicks | no `PressKey`; apps without actions cannot be driven | no |
| Unconventional 2: private X server (Xephyr) per task | agent input never meets the user's | agent cannot work in the user's open apps | no |
| Safe: AT-SPI for click and text, XTest only for keys | works in the real session, little injected input | focus can change between check and key press | yes |

No eval numbers exist yet, so the pick is by risk, not measurement.

## 14. Rust notes

- **Trait:** a list of functions a type promises to provide. `Driver` is one; each OS implements it.
- **Struct:** a group of named fields, like a record.
- **Enum:** a value that is exactly one of several cases. The compiler makes you handle every case.
- **Option<T>:** either `Some(value)` or `None`. Rust has no null.
- **Result<T, E>:** either `Ok(value)` or `Err(error)`.
- **HashSet:** a set; inserting returns `false` if the value was already there (used for spent action ids).
- **?:** return early with the error if a `Result` is an `Err`.
- **Closure:** an unnamed function that can use the variables around it.
- **&mut self:** the function may change the object it is called on.
- **static + AtomicU64:** one process-wide counter that is safe to increase from any thread.
- **pub(crate):** visible inside this crate only.
- **Box<dyn Approver>:** an owned value of any type that implements `Approver`.
- **let ... else:** unpack a value, or leave the block at once if the shape differs.
- **Private constructor:** if only the `policy` crate can create `ApprovedAction`, the compiler enforces the safety gate.
- **thiserror / anyhow:** thiserror defines exact error types in libraries; anyhow collects any error in programs.
- **Arc:** a shared, counted pointer. Used when two parts must hold the same data.
- **async / block_on:** an async function returns work that is not done yet; `block_on` waits for it, so the caller stays plain sync code.
