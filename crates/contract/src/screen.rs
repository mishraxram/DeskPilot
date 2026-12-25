//! What a driver sees on screen.

use crate::deny;

/// Id of one element; valid only inside one observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementId(pub u32);

/// Id of one observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObservationId(pub u64);

/// Which window was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowId {
    /// Application name, used for the allowlist.
    pub app: String,
    /// Process id.
    pub pid: u32,
    /// Operating system window handle.
    pub handle: u64,
    /// Window title.
    pub title: String,
}

/// What kind of control an element is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Push button.
    Button,
    /// Text input.
    TextField,
    /// Hyperlink.
    Link,
    /// Menu entry that performs an action.
    MenuItem,
    /// Menu entry that opens a submenu.
    Submenu,
    /// Tree entry that performs an action.
    TreeItem,
    /// Tree entry that opens or closes its children.
    TreeBranch,
    /// Tab header.
    Tab,
    /// Check box.
    CheckBox,
    /// Anything the driver cannot name.
    Unknown,
    /// Plain page text. It is data to read, never a target.
    Text,
}

/// A box on screen, in screen pixels. For highlight and vision, never for targeting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width, never zero.
    pub width: u32,
    /// Height, never zero.
    pub height: u32,
}

/// One node on the way from the window to an element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathStep {
    /// Role as the OS names it; compare only between reads on the same OS.
    pub role: String,
    /// Accessible name; empty for nodes that are not listed as elements.
    pub name: String,
    /// Position among all the parent's children, listed or not.
    pub index: u32,
}

/// One thing on screen that can be read or acted on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// Id inside this observation.
    pub id: ElementId,
    /// Kind of control.
    pub role: Role,
    /// Accessible name.
    pub name: String,
    /// Current text. Drivers never fill it when `secret` is true.
    pub value: Option<String>,
    /// Steps from below the window to this element; its own step is last.
    pub path: Vec<PathStep>,
    /// Where it is on screen, if the OS says.
    pub bounds: Option<Rect>,
    /// True for password, OTP and card fields.
    pub secret: bool,
    /// False when the control is greyed out.
    pub enabled: bool,
    /// True when keyboard input goes to this element.
    pub focused: bool,
}

/// A snapshot of one window.
#[derive(Debug, Clone)]
pub struct Observation {
    /// Id of this snapshot.
    pub id: ObservationId,
    /// Window that was read.
    pub window: WindowId,
    /// Controls found in it.
    pub elements: Vec<Element>,
    /// True when the element budget cut the list.
    pub truncated: bool,
}

/// Apps this task may touch. An empty list allows nothing.
#[derive(Debug, Clone, Default)]
pub struct AppScope {
    /// Allowed application names.
    pub apps: Vec<String>,
}

/// Terminals: refused even when listed, because typing into one is shell access.
const NEVER: [&str; 14] = [
    "qterminal",
    "xfce4-terminal",
    "gnome-terminal-server",
    "konsole",
    "xterm",
    "kitty",
    "alacritty",
    "tilix",
    "wezterm-gui",
    "terminator",
    "cmd",
    "powershell",
    "pwsh",
    "windowsterminal",
];

impl AppScope {
    /// True when `app` is on the allowlist and not refused: terminals,
    /// DeskPilot's own windows, system settings, password managers, banking
    /// apps and security tools are refused even when listed.
    pub fn allows(&self, app: &str) -> bool {
        let name = app.strip_suffix(".exe").unwrap_or(app);
        !(NEVER.contains(&name) || name.starts_with("deskpilot") || deny::denied(app))
            && self.apps.iter().any(|allowed| allowed == app)
    }
}
