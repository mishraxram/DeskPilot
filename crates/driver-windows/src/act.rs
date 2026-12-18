//! Performs one approved action, after checking it against the live window.

use contract::{Action, ActionKind, Observation, Reject, Role, check_target};
use policy::{ApprovedAction, DriverError};
use uiautomation::UIElement;
use uiautomation::patterns::{UIInvokePattern, UISelectionItemPattern, UITogglePattern};

use crate::driver::WindowsDriver;
use crate::{input, os, walk, window};

/// Checks, then acts. Any doubt refuses the action.
pub(crate) fn perform(
    driver: &mut WindowsDriver,
    approved: &ApprovedAction,
) -> Result<(), DriverError> {
    let action = approved.action();
    if !driver.spent.insert(action.action_id) {
        return Err(Reject::Duplicate.into());
    }
    let seen = driver.last.as_ref().ok_or(Reject::Stale)?;
    check_target(action, seen)?;
    approved.check_interrupt()?;
    window::activate(action.window.handle)?;
    let (live, node) = find(driver, action, seen)?;
    // Reading the tree takes time: the window must still be in front, and the
    // user must not have taken over.
    if window::foreground_handle()? != live.handle {
        return Err(Reject::WindowChanged.into());
    }
    approved.check_interrupt()?;
    // Whatever happens next, this observation is used up.
    driver.last = None;
    match &action.kind {
        ActionKind::Click => click(&node, action.target.role),
        ActionKind::TypeText(text) => {
            accepted(walk::editable_value(&node).is_some_and(|value| value.set_value(text).is_ok()))
        }
        &ActionKind::PressKey {
            key,
            ctrl,
            alt,
            shift,
        } => input::press(key, ctrl, alt, shift, || approved.check_interrupt()),
    }
}

/// Reads the window again and returns the target as it is now.
fn find(
    driver: &WindowsDriver,
    action: &Action,
    seen: &Observation,
) -> Result<(contract::WindowId, UIElement), DriverError> {
    let (window, root) = window::active(&driver.ui)?;
    if window != action.window {
        return Err(Reject::WindowChanged.into());
    }
    let tree = walk::read(&driver.ui, root)?;
    let live = Observation {
        id: action.observation_id,
        window,
        elements: tree.elements,
        truncated: tree.truncated,
    };
    let element = check_target(action, &live)?;
    // Same id, role and name is not enough: it must sit in the same place.
    if !seen
        .elements
        .iter()
        .any(|e| e.id == element.id && e.path == element.path)
    {
        return Err(Reject::TargetMismatch.into());
    }
    let node = tree
        .nodes
        .into_iter()
        .nth(element.id.0 as usize)
        .ok_or(Reject::UnknownElement)?;
    Ok((live.window, node))
}

/// Uses the control's own "do it" call; no pointer is moved.
// shortcut: Invoke may not return while the click's own modal dialog is open.
fn click(node: &UIElement, role: Role) -> Result<(), DriverError> {
    // A text field's "activate" can send. Only focus it.
    if role == Role::TextField {
        return node.set_focus().map_err(os);
    }
    if let Ok(button) = node.get_pattern::<UIInvokePattern>() {
        return button.invoke().map_err(os);
    }
    if let Ok(toggle) = node.get_pattern::<UITogglePattern>() {
        return toggle.toggle().map_err(os);
    }
    if let Ok(item) = node.get_pattern::<UISelectionItemPattern>() {
        return item.select().map_err(os);
    }
    Err(DriverError::Os("the element cannot be clicked".to_owned()))
}

fn accepted(done: bool) -> Result<(), DriverError> {
    if done {
        Ok(())
    } else {
        Err(DriverError::Os("the app refused the action".to_owned()))
    }
}
