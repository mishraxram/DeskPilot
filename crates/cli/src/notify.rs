//! Desktop notifications over the session D-Bus.

use std::collections::HashMap;
use std::time::Duration;

use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::zvariant::Value;

use crate::Notify;

const SERVICE: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

/// Escape screen text: a notification body may be read as markup.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn connect() -> zbus::Result<Connection> {
    // A stuck notification service must not stall the action for long.
    Builder::session()?
        .method_timeout(Duration::from_secs(1))
        .build()
}

fn send(bus: &Connection, replaces: u32, body: &str, done: bool) -> zbus::Result<u32> {
    // 0 keeps the popup up while acting.
    let expire_ms: i32 = if done { 3000 } else { 0 };
    let actions: [&str; 0] = [];
    let hints: HashMap<&str, Value> = HashMap::new();
    let args = (
        "DeskPilot",
        replaces,
        "",
        "DeskPilot",
        body,
        &actions[..],
        hints,
        expire_ms,
    );
    let reply = bus.call_method(Some(SERVICE), PATH, Some(SERVICE), "Notify", &args)?;
    reply.body().deserialize()
}

/// Whether a notification service is running, or D-Bus can start one. Shows nothing.
pub(crate) fn available() -> zbus::Result<bool> {
    let bus = connect()?;
    let ask = |method, args: &[&str]| {
        const DBUS: &str = "org.freedesktop.DBus";
        let path = "/org/freedesktop/DBus";
        match args {
            [name] => bus.call_method(Some(DBUS), path, Some(DBUS), method, name),
            _ => bus.call_method(Some(DBUS), path, Some(DBUS), method, &()),
        }
    };
    if ask("NameHasOwner", &[SERVICE])?
        .body()
        .deserialize::<bool>()?
    {
        return Ok(true);
    }
    let startable: Vec<String> = ask("ListActivatableNames", &[])?.body().deserialize()?;
    Ok(startable.iter().any(|name| name == SERVICE))
}

/// One popup, updated in place for each step.
pub fn desktop_notify() -> Notify {
    let mut bus = None;
    let mut popup = 0;
    Box::new(move |text, done| {
        if bus.is_none() {
            bus = Some(connect().map_err(|e| e.to_string())?);
        }
        if let Some(bus) = &bus {
            popup = send(bus, popup, &escape(text), done).map_err(|e| e.to_string())?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn markup_from_the_screen_is_escaped() {
        assert_eq!(super::escape("<b>&"), "&lt;b&gt;&amp;");
    }
}
