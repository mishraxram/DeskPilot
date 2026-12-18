//! VM check: `observe` refuses a window owned by its own process.
//!
//! The parent shows a window and reads it (expects `OutOfScope`). A child running
//! the same program reads the same window as the control: there only the process id
//! differs, so it must not get `OutOfScope`. Stops unless `DESKPILOT_VM=1` on QEMU.

#[cfg(unix)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::process::Command;
    use std::thread::sleep;
    use std::time::{Duration, Instant};

    use contract::{AppScope, Reject};
    use driver_x11::X11Driver;
    use policy::{Driver, DriverError, Safety};
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{
        AtomEnum, ClientMessageEvent, ConnectionExt, CreateWindowAux, EventMask, PropMode,
        WindowClass,
    };
    use x11rb::wrapper::ConnectionExt as _;

    let product = std::fs::read_to_string("/sys/class/dmi/id/sys_vendor").unwrap_or_default();
    if std::env::var("DESKPILOT_VM").as_deref() != Ok("1") || !product.contains("QEMU") {
        return Err("run only in the test VM, with DESKPILOT_VM=1".into());
    }
    let exe = std::env::current_exe()?;
    let name = exe.file_name().ok_or("no file name")?.to_string_lossy();
    let scope = AppScope {
        apps: vec![name.to_lowercase()],
    };
    if !scope.allows(&name.to_lowercase()) {
        return Err(
            "rename this program: its name is refused, so the pid rule is not tested".into(),
        );
    }
    let (x, screen) = x11rb::connect(None)?;
    let root = x.setup().roots[screen].root;
    let atom = |text: &str| -> Result<u32, Box<dyn std::error::Error>> {
        Ok(x.intern_atom(false, text.as_bytes())?.reply()?.atom)
    };
    let active_atom = atom("_NET_ACTIVE_WINDOW")?;
    let active = || -> Result<Option<u32>, Box<dyn std::error::Error>> {
        let reply = x.get_property(false, root, active_atom, AtomEnum::ANY, 0, 1)?;
        Ok(reply.reply()?.value32().and_then(|mut v| v.next()))
    };
    let verdict = |scope: &AppScope| match X11Driver::new(Safety::default(), || {})
        .and_then(|mut d| d.observe(scope))
    {
        Err(DriverError::Rejected(Reject::OutOfScope)) => "OutOfScope".to_string(),
        Err(other) => format!("other error: {other:?}"),
        Ok(seen) => format!("read: {:?}", seen.window),
    };

    if std::env::args().nth(1).as_deref() == Some("child") {
        println!("{}", verdict(&scope));
        return Ok(());
    }

    let window = x.generate_id()?;
    x.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        window,
        root,
        0,
        0,
        200,
        100,
        0,
        WindowClass::INPUT_OUTPUT,
        x11rb::COPY_FROM_PARENT,
        &CreateWindowAux::new(),
    )?;
    let pid = [std::process::id()];
    x.change_property32(
        PropMode::REPLACE,
        window,
        atom("_NET_WM_PID")?,
        AtomEnum::CARDINAL,
        &pid,
    )?;
    x.change_property8(
        PropMode::REPLACE,
        window,
        atom("_NET_WM_NAME")?,
        atom("UTF8_STRING")?,
        b"own-window check",
    )?;
    x.map_window(window)?;
    // Ask the window manager to focus it (source 2: a pager, so it is honoured).
    let focus = ClientMessageEvent::new(32, window, active_atom, [2, 0, 0, 0, 0]);
    let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
    x.send_event(false, root, mask, focus)?;
    x.flush()?;
    let start = Instant::now();
    while active()? != Some(window) {
        if start.elapsed() > Duration::from_secs(5) {
            return Err("our window never became active: nothing was tested".into());
        }
        sleep(Duration::from_millis(100));
    }

    let own = verdict(&scope);
    let mut child = Command::new(&exe)
        .arg("child")
        .stdout(std::process::Stdio::piped())
        .spawn()?;
    let start = Instant::now();
    while child.try_wait()?.is_none() {
        if start.elapsed() > Duration::from_secs(20) {
            child.kill()?;
            return Err("the control process hung".into());
        }
        sleep(Duration::from_millis(100));
    }
    let control = String::from_utf8_lossy(&child.wait_with_output()?.stdout)
        .trim()
        .to_string();
    if active()? != Some(window) {
        return Err("focus moved during the check: result not valid".into());
    }
    println!("own process: {own}");
    println!("control (other pid, same window): {control}");
    if own != "OutOfScope" || control == "OutOfScope" || control.is_empty() {
        return Err("FAIL".into());
    }
    println!("PASS");
    Ok(())
}

#[cfg(not(unix))]
fn main() {}
