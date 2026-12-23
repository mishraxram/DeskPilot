//! Carries out one approved action. The order of checks follows the mock driver.

use atspi::proxy::action::ActionProxy;
use atspi::proxy::component::ComponentProxy;
use atspi::proxy::editable_text::EditableTextProxy;
use atspi::{CoordType, ObjectRefOwned, zbus};
use contract::{ActionKind, Observation, Rect, Reject, Role, WindowId, check_target};
use futures_lite::future::block_on;
use policy::{ApprovedAction, DriverError};

use crate::{X11Driver, map, os, walk};

/// Action names that mean what a mouse click means.
const CLICKS: [&str; 4] = ["click", "press", "toggle", "activate"];

/// How far the hit test may walk down from the window frame.
const DEPTH: usize = 12;

/// Firefox names a tab's click "switch". Only tabs: the policy auto-runs them.
fn is_click(role: Role, name: &str) -> bool {
    let name = name.to_lowercase();
    CLICKS.contains(&name.as_str()) || (role == Role::Tab && name == "switch")
}

impl X11Driver {
    pub(crate) fn perform(&mut self, approved: &ApprovedAction) -> Result<(), DriverError> {
        let action = approved.action();
        // Spent even if refused: the same id is never tried twice.
        if !self.spent.insert(action.action_id) {
            return Err(Reject::Duplicate.into());
        }
        let (seen, _) = self.last.as_ref().ok_or(Reject::Stale)?;
        // Policy rated the observation it was handed; this is the driver's own.
        check_target(action, seen)?;

        // A stopped or interrupted step must not even raise the window.
        approved.check_interrupt()?;
        // The approval was typed elsewhere: bring the target back to the front.
        self.x11.activate(action.window.handle)?;
        // The screen may have changed since it was observed: read it again.
        let window = self.x11.active_window()?;
        if window != action.window {
            return Err(Reject::WindowChanged.into());
        }
        let (elements, truncated, nodes) = block_on(walk::read(self.bus.connection(), &window))?;
        let live = Observation {
            id: action.observation_id,
            window,
            elements,
            truncated,
        };
        let element = check_target(action, &live)?;
        if !seen
            .elements
            .iter()
            .any(|e| e.id == element.id && e.path == element.path)
        {
            return Err(Reject::TargetMismatch.into());
        }
        let node = &nodes[element.id.0 as usize];
        if self.x11.active_window()?.handle != live.window.handle {
            return Err(Reject::WindowChanged.into());
        }

        // Last look for Esc Esc or the user before anything is sent.
        approved.check_interrupt()?;
        // The element ids expire as soon as anything is sent.
        self.last = None;
        match &action.kind {
            ActionKind::Click => block_on(click(self, node, element.role, &live.window, approved)),
            ActionKind::TypeText(text) => block_on(set_text(self.bus.connection(), node, text)),
            &ActionKind::PressKey {
                key,
                ctrl,
                alt,
                shift,
            } => self
                .x11
                .press(key, ctrl, alt, shift, || approved.check_interrupt()),
        }
    }
}

async fn click(
    driver: &X11Driver,
    node: &ObjectRefOwned,
    role: Role,
    live: &WindowId,
    approved: &ApprovedAction,
) -> Result<(), DriverError> {
    let bus = driver.bus.connection();
    let name = node.name().ok_or(Reject::UnknownElement)?.to_owned();
    let path = node.path().to_owned();
    // A text field's "activate" is the Enter key, which can send. Only focus it.
    if role == Role::TextField {
        let component = ComponentProxy::builder(bus)
            .destination(name)
            .map_err(os)?
            .path(path)
            .map_err(os)?
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
            .await
            .map_err(os)?;
        return accepted(component.grab_focus().await.map_err(os)?);
    }
    let proxy = ActionProxy::builder(bus)
        .destination(name)
        .map_err(os)?
        .path(path)
        .map_err(os)?
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await
        .map_err(os)?;
    // GetActions gives translated names (empty in Firefox); GetName gives the
    // real one. An element without the Action interface refuses the call: that
    // is not a failure yet, it is the pointer fallback's case.
    let mut found = None;
    if let Ok(count) = proxy.get_actions().await.map(|actions| actions.len()) {
        for index in 0..count as i32 {
            if is_click(role, &proxy.get_name(index).await.map_err(os)?) {
                found = Some(index);
                break;
            }
        }
    }
    match found {
        Some(index) => accepted(proxy.do_action(index).await.map_err(os)?),
        // Nothing to run: the pointer clicks, where the hit test allows it.
        None => click_pointer(driver, node, live, approved).await,
    }
}

/// Clicks with the real pointer when the element has no AT-SPI action. The
/// element must still sit where it was seen, and nothing may cover the point.
async fn click_pointer(
    driver: &X11Driver,
    node: &ObjectRefOwned,
    live: &WindowId,
    approved: &ApprovedAction,
) -> Result<(), DriverError> {
    let bus = driver.bus.connection();
    // The box is read now: the element may have moved since it was observed.
    let extents = component(bus, node)
        .await?
        .get_extents(CoordType::Screen)
        .await
        .map_err(os)?;
    let Some((x, y)) = click_point(map::bounds(extents)) else {
        return Err(Reject::TargetMismatch.into());
    };
    // The hit test walks down from the frame to the deepest element at the
    // point; the target must be on that path, or something else is there now.
    // It is geometric: a sibling drawn over the target inside the same window
    // is not seen (probed with a GTK overlay).
    let frame = walk::frame(bus, live).await?;
    let mut current = frame;
    let mut on_target = false;
    for _ in 0..DEPTH {
        let hit = component(bus, &current)
            .await?
            .get_accessible_at_point(i32::from(x), i32::from(y), CoordType::Screen)
            .await
            .map_err(os)?;
        if hit.is_null() || same(&hit, &current) {
            break;
        }
        on_target |= same(&hit, node);
        current = hit;
    }
    if !on_target {
        return Err(Reject::TargetMismatch.into());
    }
    driver
        .x11
        .click_at(x, y, live.handle, || approved.check_interrupt())
}

/// The component interface of one accessible: its box and what it covers.
async fn component<'a>(
    bus: &'a zbus::Connection,
    node: &ObjectRefOwned,
) -> Result<ComponentProxy<'a>, DriverError> {
    ComponentProxy::builder(bus)
        .destination(node.name().ok_or(Reject::UnknownElement)?.to_owned())
        .map_err(os)?
        .path(node.path().to_owned())
        .map_err(os)?
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await
        .map_err(os)
}

/// Where to click inside an element's box: its middle, in X screen coordinates.
/// None when the box is not real, or its middle does not fit the X screen.
fn click_point(rect: Option<Rect>) -> Option<(i16, i16)> {
    let rect = rect?;
    let x = i64::from(rect.x) + i64::from(rect.width) / 2;
    let y = i64::from(rect.y) + i64::from(rect.height) / 2;
    Some((i16::try_from(x).ok()?, i16::try_from(y).ok()?))
}

/// True when two references point at the same accessible object.
fn same(one: &ObjectRefOwned, other: &ObjectRefOwned) -> bool {
    one.name_as_str() == other.name_as_str() && one.path_as_str() == other.path_as_str()
}

/// Replaces the field's whole text.
async fn set_text(
    bus: &zbus::Connection,
    node: &ObjectRefOwned,
    text: &str,
) -> Result<(), DriverError> {
    let proxy = EditableTextProxy::builder(bus)
        .destination(node.name().ok_or(Reject::UnknownElement)?.to_owned())
        .map_err(os)?
        .path(node.path().to_owned())
        .map_err(os)?
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await
        .map_err(os)?;
    accepted(proxy.set_text_contents(text).await.map_err(os)?)
}

fn accepted(done: bool) -> Result<(), DriverError> {
    match done {
        true => Ok(()),
        false => Err(DriverError::Os("the app refused the action".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_is_a_click_on_tabs_only() {
        assert!(is_click(Role::Tab, "Switch"));
        assert!(is_click(Role::Button, "Press"));
        assert!(!is_click(Role::Button, "switch"));
        assert!(!is_click(Role::Tab, "close"));
    }

    #[test]
    fn the_click_sits_in_the_middle_of_the_box() {
        let box_ = Rect {
            x: -4,
            y: 7,
            width: 21,
            height: 9,
        };
        // -4 + 21/2 = 6, and 7 + 9/2 = 11.
        assert_eq!(click_point(Some(box_)), Some((6, 11)));
    }

    #[test]
    fn a_missing_or_offscreen_box_has_no_click_point() {
        assert_eq!(click_point(None), None);
        let far = Rect {
            x: i32::MAX,
            y: 0,
            width: 8,
            height: 8,
        };
        assert_eq!(click_point(Some(far)), None);
    }
}
