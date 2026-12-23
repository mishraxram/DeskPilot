//! Which window is active, asked from the X server.

use std::thread;
use std::time::Duration;

use contract::{Reject, WindowId};
use policy::DriverError;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ClientMessageEvent, ConnectionExt,
    EventMask, MOTION_NOTIFY_EVENT, Window,
};
use x11rb::protocol::xtest::ConnectionExt as _;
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
        self.window_info(window)
    }

    /// A managed window belonging to `app` and not to this process.
    pub(crate) fn window_for_app(&self, app: &str) -> Result<WindowId, DriverError> {
        let list = self.property(self.root, self.atom("_NET_CLIENT_LIST")?)?;
        let raw: Vec<u32> = list
            .value32()
            .map(|values| values.collect())
            .unwrap_or_default();
        let windows = raw
            .into_iter()
            .filter_map(|window| self.window_info(window).ok())
            .collect();
        choose_window(windows, app, std::process::id())
    }

    fn window_info(&self, window: Window) -> Result<WindowId, DriverError> {
        let pid = self.number(window, "_NET_WM_PID")?;
        let app = app_name(pid)?;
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

    /// Where the pointer is, and which top-level window it is over.
    pub(crate) fn pointer(&self) -> Result<(i16, i16, Window), DriverError> {
        let reply = self
            .connection
            .query_pointer(self.root)
            .map_err(os)?
            .reply()
            .map_err(os)?;
        Ok((reply.root_x, reply.root_y, reply.child))
    }

    /// The top-level window that holds `window`: the child of the root that
    /// its parent chain leads to. Window managers put an app window inside a
    /// frame window; the frame is what the pointer sees as "over this window".
    pub(crate) fn top_level(&self, window: u64) -> Result<Window, DriverError> {
        let mut window = u32::try_from(window).map_err(os)?;
        for _ in 0..8 {
            let tree = self
                .connection
                .query_tree(window)
                .map_err(os)?
                .reply()
                .map_err(os)?;
            if tree.parent == self.root {
                return Ok(window);
            }
            if tree.parent == 0 {
                break;
            }
            window = tree.parent;
        }
        Err(DriverError::Os("the window has no top-level window".into()))
    }

    /// One XTest pointer event: a motion to (`x`, `y`), or button 1 down or up.
    fn pointer_event(&self, kind: u8, detail: u8, x: i16, y: i16) -> Result<(), DriverError> {
        let cookie = self
            .connection
            .xtest_fake_input(kind, detail, 0, self.root, x, y, 0);
        cookie.map_err(os)?.check().map_err(os)
    }

    /// Clicks the left button at (`x`, `y`) and puts the pointer back where it
    /// was. The click is refused when another window covers the point:
    /// `window` is the target's X window, and the point must sit over its
    /// top-level window. `check` runs before the pointer moves and before the
    /// press, so a stop leaves nothing half-done.
    pub(crate) fn click_at(
        &self,
        x: i16,
        y: i16,
        window: u64,
        check: impl Fn() -> Result<(), Reject>,
    ) -> Result<(), DriverError> {
        let over = self.top_level(window)?;
        tap(
            x,
            y,
            over,
            check,
            || self.pointer(),
            |kind, detail, at_x, at_y| self.pointer_event(kind, detail, at_x, at_y),
        )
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

/// The pointer click itself, with everything checked in between. The `check`
/// runs before the pointer moves and before the press. The `read` says where
/// the pointer is and which top-level window it is over. The `send` sends one
/// XTest event: (event kind, button or 0, x, y).
fn tap(
    x: i16,
    y: i16,
    over: Window,
    check: impl Fn() -> Result<(), Reject>,
    read: impl Fn() -> Result<(i16, i16, Window), DriverError>,
    send: impl Fn(u8, u8, i16, i16) -> Result<(), DriverError>,
) -> Result<(), DriverError> {
    // Nothing was sent yet: a stop here leaves the pointer alone.
    check()?;
    let (home_x, home_y, _) = read()?;
    let clicked = point_and_click((x, y), (home_x, home_y), over, &check, &read, &send);
    // The click already happened, so failing to put the pointer back cannot
    // fail it too.
    if clicked.is_ok() {
        let _ = send(MOTION_NOTIFY_EVENT, 0, home_x, home_y);
    }
    clicked
}

/// Moves the pointer to `at`, clicks, and reports. `home` is where the pointer
/// came from: every failure before the press moves it back there.
fn point_and_click(
    at: (i16, i16),
    home: (i16, i16),
    over: Window,
    check: &impl Fn() -> Result<(), Reject>,
    read: &impl Fn() -> Result<(i16, i16, Window), DriverError>,
    send: &impl Fn(u8, u8, i16, i16) -> Result<(), DriverError>,
) -> Result<(), DriverError> {
    let (x, y) = at;
    let (home_x, home_y) = home;
    send(MOTION_NOTIFY_EVENT, 0, x, y)?;
    let back = || send(MOTION_NOTIFY_EVENT, 0, home_x, home_y);
    // The pointer must have arrived, over the target's own window: anything
    // else on top of the point would receive the click instead.
    let found = match read() {
        Ok(found) => found,
        Err(error) => {
            let _ = back();
            return Err(error);
        }
    };
    if found != (x, y, over) {
        let _ = back();
        return Err(Reject::TargetMismatch.into());
    }
    // The user may have taken over since the pointer moved.
    if let Err(error) = check() {
        let _ = back();
        return Err(error.into());
    }
    if let Err(error) = send(BUTTON_PRESS_EVENT, 1, 0, 0) {
        let _ = back();
        return Err(error);
    }
    // A failed release may leave the button down: moving the pointer now
    // would drag, so this error goes out without putting the pointer back.
    send(BUTTON_RELEASE_EVENT, 1, 0, 0)
}

// shortcut: the program's file name; a script shows its interpreter (python3),
// add a command line check when such an app has to be allowed.
fn app_name(pid: u32) -> Result<String, DriverError> {
    let program = std::fs::read_link(format!("/proc/{pid}/exe")).map_err(os)?;
    Ok(program
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default())
}

fn choose_window(windows: Vec<WindowId>, app: &str, own_pid: u32) -> Result<WindowId, DriverError> {
    let mut own_match = false;
    let mut found = None;
    for window in windows {
        if window.app != app {
            continue;
        }
        if window.pid == own_pid {
            own_match = true;
            continue;
        }
        if found.is_none() {
            found = Some(window);
        }
    }
    if own_match {
        return Err(Reject::OutOfScope.into());
    }
    found.ok_or_else(|| DriverError::Os(format!("no window found for app {app:?}")))
}

#[cfg(test)]
mod tests {
    use x11rb::COPY_DEPTH_FROM_PARENT;
    use x11rb::protocol::xproto::{CreateWindowAux, WindowClass};

    use super::*;

    /// Live tests share one X display: run them one at a time.
    static LIVE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn choose_window_matches_app_and_refuses_own_process() {
        let info = |app: &str, pid: u32, handle: u64| WindowId {
            app: app.into(),
            pid,
            handle,
            title: String::new(),
        };
        let picked = choose_window(
            vec![info("firefox", 2, 1), info("mousepad", 3, 2)],
            "mousepad",
            99,
        )
        .unwrap();
        assert_eq!(picked.handle, 2);
        let own = choose_window(vec![info("mousepad", 99, 2)], "mousepad", 99);
        assert!(matches!(
            own,
            Err(DriverError::Rejected(Reject::OutOfScope))
        ));
        assert!(choose_window(vec![info("firefox", 2, 1)], "mousepad", 99).is_err());
    }

    #[test]
    fn a_stop_before_anything_sends_nothing() {
        let result = tap(
            5,
            5,
            7,
            || Err(Reject::Stopped),
            || panic!("the pointer was read after the stop"),
            |_, _, _, _| panic!("an event was sent after the stop"),
        );
        assert!(matches!(
            result,
            Err(DriverError::Rejected(Reject::Stopped))
        ));
    }

    #[test]
    fn a_click_moves_presses_releases_and_moves_back() {
        let reads = std::cell::Cell::new(0);
        let sent = std::cell::RefCell::new(Vec::new());
        let result = tap(
            5,
            5,
            7,
            || Ok(()),
            || {
                reads.set(reads.get() + 1);
                match reads.get() {
                    1 => Ok((1, 1, 2)),
                    _ => Ok((5, 5, 7)),
                }
            },
            |kind, detail, x, y| {
                sent.borrow_mut().push((kind, detail, x, y));
                Ok(())
            },
        );
        assert!(result.is_ok());
        assert_eq!(
            *sent.borrow(),
            [
                (MOTION_NOTIFY_EVENT, 0, 5, 5),
                (BUTTON_PRESS_EVENT, 1, 0, 0),
                (BUTTON_RELEASE_EVENT, 1, 0, 0),
                (MOTION_NOTIFY_EVENT, 0, 1, 1),
            ]
        );
    }

    #[test]
    fn a_covered_point_is_refused_and_the_pointer_goes_home() {
        let reads = std::cell::Cell::new(0);
        let sent = std::cell::RefCell::new(Vec::new());
        let result = tap(
            5,
            5,
            7,
            || Ok(()),
            || {
                reads.set(reads.get() + 1);
                match reads.get() {
                    1 => Ok((1, 1, 2)),
                    // Another window is on top of the point.
                    _ => Ok((5, 5, 99)),
                }
            },
            |kind, detail, x, y| {
                sent.borrow_mut().push((kind, detail, x, y));
                Ok(())
            },
        );
        assert!(matches!(
            result,
            Err(DriverError::Rejected(Reject::TargetMismatch))
        ));
        assert_eq!(
            *sent.borrow(),
            [
                (MOTION_NOTIFY_EVENT, 0, 5, 5),
                (MOTION_NOTIFY_EVENT, 0, 1, 1),
            ]
        );
    }

    #[test]
    fn a_stop_after_the_move_returns_the_pointer() {
        let checks = std::cell::Cell::new(0);
        let reads = std::cell::Cell::new(0);
        let sent = std::cell::RefCell::new(Vec::new());
        let result = tap(
            5,
            5,
            7,
            || {
                checks.set(checks.get() + 1);
                match checks.get() {
                    1 => Ok(()),
                    _ => Err(Reject::Stopped),
                }
            },
            || {
                reads.set(reads.get() + 1);
                match reads.get() {
                    1 => Ok((1, 1, 2)),
                    _ => Ok((5, 5, 7)),
                }
            },
            |kind, detail, x, y| {
                sent.borrow_mut().push((kind, detail, x, y));
                Ok(())
            },
        );
        assert!(matches!(
            result,
            Err(DriverError::Rejected(Reject::Stopped))
        ));
        assert_eq!(
            *sent.borrow(),
            [
                (MOTION_NOTIFY_EVENT, 0, 5, 5),
                (MOTION_NOTIFY_EVENT, 0, 1, 1),
            ]
        );
    }

    #[test]
    fn a_press_that_fails_returns_the_pointer() {
        let reads = std::cell::Cell::new(0);
        let sent = std::cell::RefCell::new(Vec::new());
        let result = tap(
            5,
            5,
            7,
            || Ok(()),
            || {
                reads.set(reads.get() + 1);
                match reads.get() {
                    1 => Ok((1, 1, 2)),
                    _ => Ok((5, 5, 7)),
                }
            },
            |kind, detail, x, y| {
                sent.borrow_mut().push((kind, detail, x, y));
                match kind {
                    BUTTON_PRESS_EVENT => Err(DriverError::Os("no press".into())),
                    _ => Ok(()),
                }
            },
        );
        assert!(result.is_err());
        assert_eq!(
            *sent.borrow(),
            [
                (MOTION_NOTIFY_EVENT, 0, 5, 5),
                (BUTTON_PRESS_EVENT, 1, 0, 0),
                (MOTION_NOTIFY_EVENT, 0, 1, 1),
            ]
        );
    }

    #[test]
    fn a_release_that_fails_leaves_the_pointer_in_place() {
        let reads = std::cell::Cell::new(0);
        let sent = std::cell::RefCell::new(Vec::new());
        let result = tap(
            5,
            5,
            7,
            || Ok(()),
            || {
                reads.set(reads.get() + 1);
                match reads.get() {
                    1 => Ok((1, 1, 2)),
                    _ => Ok((5, 5, 7)),
                }
            },
            |kind, detail, x, y| {
                sent.borrow_mut().push((kind, detail, x, y));
                match kind {
                    BUTTON_RELEASE_EVENT => Err(DriverError::Os("no release".into())),
                    _ => Ok(()),
                }
            },
        );
        assert!(result.is_err());
        // The button may still be down, so the pointer must not move home.
        assert_eq!(
            *sent.borrow(),
            [
                (MOTION_NOTIFY_EVENT, 0, 5, 5),
                (BUTTON_PRESS_EVENT, 1, 0, 0),
                (BUTTON_RELEASE_EVENT, 1, 0, 0),
            ]
        );
    }

    #[test]
    fn a_click_that_happened_is_ok_even_if_the_pointer_stays() {
        let reads = std::cell::Cell::new(0);
        let sent = std::cell::RefCell::new(Vec::new());
        let result = tap(
            5,
            5,
            7,
            || Ok(()),
            || {
                reads.set(reads.get() + 1);
                match reads.get() {
                    1 => Ok((1, 1, 2)),
                    _ => Ok((5, 5, 7)),
                }
            },
            |kind, detail, x, y| {
                sent.borrow_mut().push((kind, detail, x, y));
                // Only the move back home fails, after the click happened.
                match (kind, x, y) {
                    (MOTION_NOTIFY_EVENT, 1, 1) => Err(DriverError::Os("no move back".into())),
                    _ => Ok(()),
                }
            },
        );
        assert!(result.is_ok());
        assert_eq!(
            *sent.borrow(),
            [
                (MOTION_NOTIFY_EVENT, 0, 5, 5),
                (BUTTON_PRESS_EVENT, 1, 0, 0),
                (BUTTON_RELEASE_EVENT, 1, 0, 0),
                (MOTION_NOTIFY_EVENT, 0, 1, 1),
            ]
        );
    }

    #[test]
    #[ignore = "needs a private X server, never the real desktop"]
    fn clicks_the_left_button_and_puts_the_pointer_back() {
        let _live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        let x11 = X11::connect().unwrap();
        let c = &x11.connection;
        let window = c.generate_id().unwrap();
        let mask = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION;
        c.create_window(
            COPY_DEPTH_FROM_PARENT,
            window,
            x11.root,
            100,
            100,
            60,
            40,
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &CreateWindowAux::new().event_mask(mask),
        )
        .unwrap();
        c.map_window(window).unwrap();
        // XTEST events are delivered only once the window is mapped.
        thread::sleep(Duration::from_millis(300));
        // A window manager reparents and may move the window a moment after it
        // is mapped: wait until the point's screen position stops changing.
        let (mut at, mut still) = ((0, 0), 0);
        for _ in 0..40 {
            let now = c
                .translate_coordinates(window, x11.root, 30, 20)
                .unwrap()
                .reply()
                .unwrap();
            let now = (now.dst_x, now.dst_y);
            still = if now == at { still + 1 } else { 0 };
            at = now;
            if still >= 3 {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert!(still >= 3, "the window kept moving");
        let (home_x, home_y, _) = x11.pointer().unwrap();
        x11.click_at(at.0, at.1, u64::from(window), || Ok(()))
            .unwrap();
        let (mut moved, mut pressed, mut released) = (false, false, false);
        for _ in 0..40 {
            while let Ok(Some(event)) = c.poll_for_event() {
                match event {
                    x11rb::protocol::Event::MotionNotify(_) => moved = true,
                    x11rb::protocol::Event::ButtonPress(e) if e.detail == 1 => pressed = true,
                    x11rb::protocol::Event::ButtonRelease(e) if e.detail == 1 => released = true,
                    _ => {}
                }
            }
            if moved && pressed && released {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        c.destroy_window(window).unwrap();
        assert!(moved, "the pointer did not move over the window");
        assert!(pressed, "the button was not pressed");
        assert!(released, "the button was not released");
        let (now_x, now_y, _) = x11.pointer().unwrap();
        assert_eq!(
            (now_x, now_y),
            (home_x, home_y),
            "the pointer was not put back"
        );
    }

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
        let _live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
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
