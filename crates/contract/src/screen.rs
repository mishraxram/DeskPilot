//! What a driver sees on screen.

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
    /// Menu entry.
    MenuItem,
    /// Tree entry.
    TreeItem,
    /// Tab header.
    Tab,
    /// Check box.
    CheckBox,
    /// Anything the driver cannot name.
    Unknown,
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

impl AppScope {
    /// True when `app` is on the allowlist.
    pub fn allows(&self, app: &str) -> bool {
        self.apps.iter().any(|allowed| allowed == app)
    }
}
