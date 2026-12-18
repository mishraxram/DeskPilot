//! Spike: can XInput2 raw events tell injected input from real input, also under a menu grab?
//! `x11-input watch <seconds>` prints presses; `x11-input esc` injects one XTEST Escape.
//! Keycode 9 as Escape is good enough for a spike; product code reads the keyboard map.

use std::collections::HashMap;
use std::error::Error;
use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{ConnectionExt as _, EventMask, XIEventMask};
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::protocol::xtest::ConnectionExt as _;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    if args.first().is_some_and(|a| a == "esc") {
        for kind in [2u8, 3] {
            conn.xtest_fake_input(kind, 9, 0, root, 0, 0, 0)?;
        }
        conn.get_input_focus()?.reply()?;
        return Ok(());
    }
    let seconds: u64 = args.get(1).map_or(Ok(10), |a| a.parse())?;
    let version = conn.xinput_xi_query_version(2, 2)?.reply()?;
    println!("xi {}.{}", version.major_version, version.minor_version);
    let mut names = HashMap::new();
    for info in conn.xinput_xi_query_device(0u16)?.reply()?.infos {
        let name = String::from_utf8_lossy(&info.name).into_owned();
        println!("device {} {:?} {name}", info.deviceid, info.type_);
        names.insert(info.deviceid, name);
    }
    let mask = XIEventMask::RAW_KEY_PRESS | XIEventMask::RAW_BUTTON_PRESS | XIEventMask::RAW_MOTION;
    conn.xinput_xi_select_events(root, &[EventMask { deviceid: 1, mask: vec![mask] }])?
        .check()?;
    conn.flush()?;
    let name = |id: u16| names.get(&id).map_or("?", String::as_str);
    let end = Instant::now() + Duration::from_secs(seconds);
    let mut motion: HashMap<u16, u32> = HashMap::new();
    while Instant::now() < end {
        match conn.poll_for_event()? {
            Some(Event::XinputRawKeyPress(e)) => {
                println!("key esc={} src={} {}", e.detail == 9, e.sourceid, name(e.sourceid));
            }
            Some(Event::XinputRawButtonPress(e)) => {
                println!("button src={} {}", e.sourceid, name(e.sourceid));
            }
            Some(Event::XinputRawMotion(e)) => *motion.entry(e.sourceid).or_default() += 1,
            Some(_) => {}
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    for (id, count) in motion {
        println!("motion src={id} {} count={count}", name(id));
    }
    Ok(())
}
