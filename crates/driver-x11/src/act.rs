//! Carries out one approved action. The order of checks follows the mock driver.

use atspi::proxy::action::ActionProxy;
use atspi::proxy::component::ComponentProxy;
use atspi::proxy::editable_text::EditableTextProxy;
use atspi::{ObjectRefOwned, zbus};
use contract::{ActionKind, Observation, Reject, Role, check_target};
use futures_lite::future::block_on;
use policy::{ApprovedAction, DriverError};

use crate::{X11Driver, os, walk};

/// Action names that mean what a mouse click means.
const CLICKS: [&str; 4] = ["click", "press", "toggle", "activate"];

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
            ActionKind::Click => block_on(click(self.bus.connection(), node, element.role)),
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
    bus: &zbus::Connection,
    node: &ObjectRefOwned,
    role: Role,
) -> Result<(), DriverError> {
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
    // GetActions gives translated names (empty in Firefox); GetName gives the real one.
    let count = proxy.get_actions().await.map_err(os)?.len();
    let mut found = None;
    for index in 0..count as i32 {
        if is_click(role, &proxy.get_name(index).await.map_err(os)?) {
            found = Some(index);
            break;
        }
    }
    // shortcut: no pointer fallback for elements without an action; add an XTest
    // click with a hit test when a real app needs one.
    let index = found.ok_or_else(|| DriverError::Os("the element cannot be clicked".into()))?;
    accepted(proxy.do_action(index).await.map_err(os)?)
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
}
