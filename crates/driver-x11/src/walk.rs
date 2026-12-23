//! Reads the elements of one window from the accessibility bus.

use atspi::proxy::accessible::{AccessibleProxy, ObjectRefExt};
use atspi::proxy::component::ComponentProxy;
use atspi::proxy::text::TextProxy;
use atspi::zbus;
use atspi::{AtspiError, CoordType, ObjectRefOwned, Role as AtRole, State};
use contract::{Element, ElementId, PathStep, Role, WindowId};
use futures_lite::future::zip;
use policy::DriverError;

use crate::{map, os};

/// Most elements one observation holds.
const MAX_ELEMENTS: usize = 500;
// shortcut: fixed caps and no D-Bus timeout, so a hung app blocks the read;
// add a timeout before the daemon serves more than one request.
const MAX_NODES: usize = 5000;
const MAX_DEPTH: usize = 40;
const MAX_VALUE_CHARS: i32 = 4000;

/// The window's elements, and true when the list is not complete.
pub(crate) async fn read(
    bus: &zbus::Connection,
    window: &WindowId,
) -> Result<(Vec<Element>, bool, Vec<ObjectRefOwned>), DriverError> {
    // Each entry: node, its place among its siblings (none for the window), its parent's path.
    let mut todo = vec![(frame(bus, window).await?, None, Vec::new())];
    let mut elements = Vec::new();
    // The live node of each element, at the same index.
    let mut found = Vec::new();
    // Page text waits here, so it can go after the controls.
    let mut page = Vec::new();
    let mut nodes = 0;
    let mut truncated = false;
    while let Some((object, index, mut path)) = todo.pop() {
        nodes += 1;
        if nodes > MAX_NODES || elements.len() + page.len() >= MAX_ELEMENTS {
            truncated = true;
            break;
        }
        // A node can vanish while we read; skip it and say the list is incomplete.
        match visit(bus, &object, elements.len(), index, &mut path).await {
            Ok((element, children)) => {
                if let Some(element) = element {
                    match element.role {
                        // Text is data to read, never a target, so it comes last.
                        Role::Text => page.push((element, object.clone())),
                        _ => {
                            elements.push(element);
                            found.push(object);
                        }
                    }
                }
                if path.len() < MAX_DEPTH {
                    // Number before filtering, so an index counts every child.
                    let children = children
                        .into_iter()
                        .enumerate()
                        .rev()
                        .filter(|(_, c)| !c.is_null());
                    todo.extend(children.map(|(at, child)| (child, Some(at as u32), path.clone())));
                } else if !children.is_empty() {
                    truncated = true;
                }
            }
            Err(_) => truncated = true,
        }
    }
    truncated |= contract::append_text(page, &mut elements, &mut found);
    Ok((elements, truncated, found))
}

/// The accessible top window that belongs to the active X window.
pub(crate) async fn frame(
    bus: &zbus::Connection,
    window: &WindowId,
) -> Result<ObjectRefOwned, DriverError> {
    let dbus = zbus::fdo::DBusProxy::new(bus).await.map_err(os)?;
    let registry = atspi::proxy::accessible::AccessibleProxy::builder(bus)
        .destination("org.a11y.atspi.Registry")
        .map_err(os)?
        .path("/org/a11y/atspi/accessible/root")
        .map_err(os)?
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await
        .map_err(os)?;
    let mut frames = Vec::new();
    for app in registry.get_children().await.map_err(os)? {
        let Some(name) = app.name() else { continue };
        let pid = dbus
            .get_connection_unix_process_id(name.clone().into())
            .await;
        if pid.ok() != Some(window.pid) {
            continue;
        }
        let node = app.as_accessible_proxy(bus).await.map_err(os)?;
        frames.extend(node.get_children().await.map_err(os)?);
    }
    for frame in frames {
        if frame.is_null() {
            continue;
        }
        let node = frame.as_accessible_proxy(bus).await.map_err(os)?;
        let active = node.get_state().await.map_err(os)?.contains(State::Active);
        if active && node.name().await.map_err(os)? == window.title {
            return Ok(frame);
        }
    }
    Err(DriverError::Os(format!(
        "{} has no accessible window matching the active one",
        window.app
    )))
}

/// One node: its element if it is worth showing, and its children.
/// Adds the node's own step to `path` unless it is the window itself.
async fn visit(
    bus: &zbus::Connection,
    object: &ObjectRefOwned,
    id: usize,
    index: Option<u32>,
    path: &mut Vec<PathStep>,
) -> Result<(Option<Element>, Vec<ObjectRefOwned>), AtspiError> {
    let node = object.as_accessible_proxy(bus).await?;
    // Independent questions go out together: each one is a D-Bus round trip.
    let ((children, name), (at_role, states)) = zip(
        zip(node.get_children(), node.name()),
        zip(node.get_role(), node.get_state()),
    )
    .await;
    let (children, at_role, states) = (children?, at_role?, states?);
    // Some apps pad names with spaces to align shortcuts.
    let mut name = name?.trim().to_owned();
    // Cut before the early returns: a node that is not listed still hides what it holds.
    let hidden = map::hides(at_role, path, &name);
    let children = map::inside(hidden, children);
    if let Some(index) = index {
        path.push(PathStep {
            role: at_role.name().to_owned(),
            name: String::new(),
            index,
        });
    }
    let Some(role) = map::role(at_role, states) else {
        return Ok((None, children));
    };
    // A page text run keeps its words in the Text interface, not always in its name.
    // shortcut: one more D-Bus call per text run; read it in the same pass if p95 hurts.
    if role == Role::Text {
        let words = text(bus, &node).await.unwrap_or_default();
        let words = words.trim();
        if !words.is_empty() {
            name = words.to_owned();
        }
    }
    if !map::keep(role, &name) {
        return Ok((None, children));
    }
    if let Some(step) = path.last_mut() {
        step.name.clone_from(&name);
    }
    let secret = map::is_secret(at_role, &name);
    // A secret text run (including a card number) is never listed. A secret field still
    // is, so the plan can refuse it, unless it sits inside a node that hides what it holds.
    if role == Role::Text && (secret || contract::has_card_number(&name)) {
        return Ok((None, Vec::new()));
    }
    // A secret field's text is never even asked for.
    let wants_value = role == contract::Role::TextField && !secret && at_role != AtRole::SpinButton;
    let value = async {
        match wants_value {
            true => text(bus, &node).await.map(Some),
            false => Ok(None),
        }
    };
    let (value, found) = zip(value, extents(bus, &node)).await;
    // An unlabelled card field is only recognisable by what is in it.
    let value = value?;
    let secret = secret || value.as_deref().is_some_and(contract::is_secret_value);
    let value = value.filter(|_| !secret);
    let element = Element {
        id: ElementId(id as u32),
        role,
        name,
        value,
        path: path.clone(),
        // A node without a box is still listed, and its children still read.
        bounds: found.ok().and_then(map::bounds),
        secret,
        enabled: states.contains(State::Enabled) && states.contains(State::Sensitive),
        focused: states.contains(State::Focused),
    };
    Ok((Some(element), map::inside(secret, children)))
}

/// Screen position and size as AT-SPI reports them.
async fn extents(
    bus: &zbus::Connection,
    node: &AccessibleProxy<'_>,
) -> zbus::Result<(i32, i32, i32, i32)> {
    ComponentProxy::builder(bus)
        .destination(node.inner().destination().to_owned())?
        .path(node.inner().path().to_owned())?
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await?
        .get_extents(CoordType::Screen)
        .await
}

/// The first characters of a text field.
async fn text(bus: &zbus::Connection, node: &AccessibleProxy<'_>) -> Result<String, zbus::Error> {
    let proxy = TextProxy::builder(bus)
        .destination(node.inner().destination().to_owned())?
        .path(node.inner().path().to_owned())?
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await?;
    let length = proxy.character_count().await?.min(MAX_VALUE_CHARS);
    proxy.get_text(0, length).await
}
