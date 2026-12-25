//! Performs one approved action, after checking it against the live window.

use contract::{Action, ActionKind, Observation, Reject, Role, check_target};
use policy::{ApprovedAction, DriverError};
use uiautomation::UIElement;
use uiautomation::patterns::{UIInvokePattern, UISelectionItemPattern, UITogglePattern};
use uiautomation::types::{Point, Rect};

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
        ActionKind::Click => click(&*driver, &node, action.target.role, || {
            approved.check_interrupt()
        }),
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
fn click(
    driver: &WindowsDriver,
    node: &UIElement,
    role: Role,
    check: impl Fn() -> Result<(), Reject>,
) -> Result<(), DriverError> {
    // A text field's "activate" can send. Only focus it.
    if role == Role::TextField {
        check().map_err(DriverError::from)?;
        return node.set_focus().map_err(os);
    }
    if let Ok(button) = node.get_pattern::<UIInvokePattern>() {
        check().map_err(DriverError::from)?;
        return button.invoke().map_err(os);
    }
    if let Ok(toggle) = node.get_pattern::<UITogglePattern>() {
        check().map_err(DriverError::from)?;
        return toggle.toggle().map_err(os);
    }
    if let Ok(item) = node.get_pattern::<UISelectionItemPattern>() {
        check().map_err(DriverError::from)?;
        return item.select().map_err(os);
    }
    // No click pattern: use the pointer, but only after UIA confirms the
    // point is over the target or one of its descendants.
    pointer_fallback(driver, node, check)
}

/// Clicks the centre of a non-empty rectangle.
fn click_point(rect: Rect) -> Option<(i32, i32)> {
    let width = rect.get_width();
    let height = rect.get_height();
    if width <= 0 || height <= 0 {
        return None;
    }
    Some((rect.get_left() + width / 2, rect.get_top() + height / 2))
}

/// Pointer fallback for controls without Invoke/Toggle/SelectionItem.
///
/// Reads the element's fresh box, asks UIA for the element at the point, and
/// walks up to the target so a sibling overlay is not clicked. Then moves the
/// pointer, clicks, and puts it back. A point that is not over the target is
/// refused rather than clicked blind.
fn pointer_fallback(
    driver: &WindowsDriver,
    node: &UIElement,
    check: impl Fn() -> Result<(), Reject>,
) -> Result<(), DriverError> {
    let rect = node.get_bounding_rectangle().map_err(os)?;
    let Some((x, y)) = click_point(rect) else {
        return Err(DriverError::Os(
            "the element has no clickable box".to_owned(),
        ));
    };
    let target = node.get_runtime_id().map_err(os)?;
    let walker = driver.ui.get_control_view_walker().map_err(os)?;
    let at = driver.ui.element_from_point(Point::new(x, y)).map_err(os)?;
    let mut current = at;
    let mut over_target = false;
    for _ in 0..200 {
        if current.get_runtime_id().map_err(os)? == target {
            over_target = true;
            break;
        }
        let parent = walker.get_parent(&current).map_err(os)?;
        let parent_id = parent.get_runtime_id().map_err(os)?;
        let current_id = current.get_runtime_id().map_err(os)?;
        if parent_id == current_id {
            break;
        }
        current = parent;
    }
    if !over_target {
        return Err(DriverError::Os(
            "the point is not over the target".to_owned(),
        ));
    }
    input::click_at(x, y, check)
}

fn accepted(done: bool) -> Result<(), DriverError> {
    if done {
        Ok(())
    } else {
        Err(DriverError::Os("the app refused the action".to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uiautomation::types::Rect;

    #[test]
    fn click_point_uses_centre() {
        assert_eq!(click_point(Rect::new(10, 20, 30, 39)), Some((20, 30)));
    }

    #[test]
    fn click_point_refuses_empty_rect() {
        assert_eq!(click_point(Rect::new(5, 5, 4, 4)), None);
    }
}
