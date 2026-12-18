//! Which window is active, asked from the X server.

use std::thread;
use std::time::Duration;

use contract::{Reject, WindowId};
use policy::DriverError;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, Window,
};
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

    /// Brings `window` to the front and waits until the window manager has done it.
    /// The approval is typed in another window, so the target is usually behind it.
    pub(crate) fn activate(&self, window: u64) -> Result<(), DriverError> {
        let window = u32::try_from(window).map_err(os)?;
        if self.number(self.root, "_NET_ACTIVE_WINDOW")? == window {
            return Ok(());
        }
        // Source 2 is a pager, which window managers do not refuse as focus stealing.
        let kind = self.atom("_NET_ACTIVE_WINDOW")?;
        let event = ClientMessageEvent::new(32, window, kind, [2, 0, 0, 0, 0]);
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        let sent = self.connection.send_event(false, self.root, mask, event);
        sent.map_err(os)?.check().map_err(os)?;
        for _ in 0..50 {
            if self.number(self.root, "_NET_ACTIVE_WINDOW")? == window {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(20));
        }
        Err(Reject::WindowChanged.into())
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

#[cfg(test)]
mod tests {
    use x11rb::COPY_DEPTH_FROM_PARENT;
    use x11rb::protocol::xproto::{CreateWindowAux, WindowClass};

    use super::*;

    fn open(x11: &X11) -> u64 {
        let c = &x11.connection;
        let window = c.generate_id().unwrap();
        let aux = CreateWindowAux::new();
        let class = WindowClass::INPUT_OUTPUT;
        c.create_window(
            COPY_DEPTH_FROM_PARENT,
            window,
            x11.root,
            0,
            0,
            50,
            50,
            0,
            class,
            0,
            &aux,
        )
        .unwrap();
        c.map_window(window).unwrap().check().unwrap();
        thread::sleep(Duration::from_millis(300));
        u64::from(window)
    }

    #[test]
    #[ignore = "needs a private X server with a window manager, never the real desktop"]
    fn brings_a_window_behind_another_to_the_front() {
        let x11 = X11::connect().unwrap();
        let (first, second) = (open(&x11), open(&x11));
        for window in [first, second, first] {
            x11.activate(window).unwrap();
            let active = x11.number(x11.root, "_NET_ACTIVE_WINDOW").unwrap();
            assert_eq!(u64::from(active), window);
        }
        // A window that does not exist never becomes active.
        assert!(x11.activate(1).is_err());
    }
}
