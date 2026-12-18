//! Which window is active, asked from the X server.

use contract::WindowId;
use policy::DriverError;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt, Window};
use x11rb::rust_connection::RustConnection;

use crate::os;

/// The connection to the X server.
pub(crate) struct X11 {
    pub(crate) connection: RustConnection,
    pub(crate) root: Window,
}

impl X11 {
    /// Connects to the display named in DISPLAY.
    pub(crate) fn connect() -> Result<Self, DriverError> {
        let (connection, screen) = x11rb::connect(None).map_err(os)?;
        let root = connection.setup().roots[screen].root;
        Ok(Self { connection, root })
    }

    /// The window the user is looking at, with its process and app name.
    pub(crate) fn active_window(&self) -> Result<WindowId, DriverError> {
        let window = self.number(self.root, "_NET_ACTIVE_WINDOW")?;
        if window == 0 {
            return Err(DriverError::Os("no window is active".into()));
        }
        let pid = self.number(window, "_NET_WM_PID")?;
        // shortcut: the program's file name; a script shows its interpreter (python3),
        // add a command line check when such an app has to be allowed.
        let program = std::fs::read_link(format!("/proc/{pid}/exe")).map_err(os)?;
        let app = program
            .file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let title = self.property(window, self.atom("_NET_WM_NAME")?)?;
        Ok(WindowId {
            app,
            pid,
            handle: u64::from(window),
            title: String::from_utf8_lossy(&title.value).into_owned(),
        })
    }

    fn atom(&self, name: &str) -> Result<Atom, DriverError> {
        let cookie = self.connection.intern_atom(false, name.as_bytes());
        Ok(cookie.map_err(os)?.reply().map_err(os)?.atom)
    }

    fn property(
        &self,
        window: Window,
        property: Atom,
    ) -> Result<x11rb::protocol::xproto::GetPropertyReply, DriverError> {
        let cookie = self
            .connection
            .get_property(false, window, property, AtomEnum::ANY, 0, 1024);
        cookie.map_err(os)?.reply().map_err(os)
    }

    fn number(&self, window: Window, name: &str) -> Result<u32, DriverError> {
        let reply = self.property(window, self.atom(name)?)?;
        reply
            .value32()
            .and_then(|mut values| values.next())
            .ok_or_else(|| DriverError::Os(format!("the window has no {name}")))
    }
}
