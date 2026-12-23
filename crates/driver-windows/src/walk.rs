//! Reads the control tree of one window.

use contract::{Element, ElementId, PathStep, Role, is_secret_value};
use policy::DriverError;
use uiautomation::patterns::{UIExpandCollapsePattern, UIValuePattern};
use uiautomation::types::ExpandCollapseState;
use uiautomation::{UIAutomation, UIElement, UITreeWalker};

use crate::{map, os};

const MAX_ELEMENTS: usize = 500;
const MAX_NODES: usize = 5000;
const MAX_DEPTH: usize = 40;
const MAX_VALUE_CHARS: usize = 4000;

/// A node still to visit: its depth and its own step in the path.
struct Pending {
    node: UIElement,
    path: Vec<PathStep>,
}

/// What one walk of the window found.
pub(crate) struct Tree {
    /// Elements in screen order; an element's id is its position here.
    pub elements: Vec<Element>,
    /// The live control behind each element, in the same order.
    pub nodes: Vec<UIElement>,
    /// Whether anything was left out.
    pub truncated: bool,
}

/// Reads the window's controls.
// shortcut: one COM call per property, add a UIA cache request if p95 is too slow.
pub(crate) fn read(ui: &UIAutomation, root: UIElement) -> Result<Tree, DriverError> {
    let walker = ui.get_control_view_walker().map_err(os)?;
    let mut stack = vec![Pending {
        node: root,
        path: Vec::new(),
    }];
    let mut elements = Vec::new();
    let mut nodes = Vec::new();
    // Page text waits here, so it can go after the controls.
    let mut page = Vec::new();
    let mut truncated = false;
    let mut visited = 0;
    while let Some(Pending { node, mut path }) = stack.pop() {
        if elements.len() + page.len() >= MAX_ELEMENTS || visited >= MAX_NODES {
            truncated = true;
            break;
        }
        visited += 1;
        let secret;
        match visit(&node, elements.len(), &mut path) {
            Ok((element, is_secret)) => {
                if let Some(element) = element {
                    match element.role {
                        // Text is data to read, never a target, so it comes last.
                        Role::Text => page.push((element, node.clone())),
                        _ => {
                            elements.push(element);
                            nodes.push(node.clone());
                        }
                    }
                }
                secret = is_secret;
            }
            // Controls can vanish while they are read. One that could not be read
            // may be a password field, so nothing inside it is read either.
            Err(_) => {
                truncated = true;
                secret = true;
            }
        }
        // What is inside a secret field is as secret as the field.
        if secret {
            continue;
        }
        if path.len() >= MAX_DEPTH {
            truncated = true;
            continue;
        }
        let (mut children, complete) = children(&walker, &node);
        truncated |= !complete;
        // Reversed, so the first child is visited first.
        while let Some((index, child)) = children.pop() {
            let mut path = path.clone();
            path.push(PathStep {
                role: type_name(&child).to_owned(),
                name: String::new(),
                index,
            });
            stack.push(Pending { node: child, path });
        }
    }
    truncated |= contract::append_text(page, &mut elements, &mut nodes);
    Ok(Tree {
        elements,
        nodes,
        truncated,
    })
}

/// Children with their positions, and whether the list is complete.
fn children(walker: &UITreeWalker, node: &UIElement) -> (Vec<(u32, UIElement)>, bool) {
    let mut found = Vec::new();
    let mut next = walker.get_first_child(node);
    for index in 0..MAX_NODES as u32 {
        match next {
            Ok(child) => {
                next = walker.get_next_sibling(&child);
                found.push((index, child));
            }
            // Code 0 is how "there is no such node" comes back.
            Err(error) => return (found, error.code() == 0),
        }
    }
    (found, false)
}

fn type_id(node: &UIElement) -> Result<i32, uiautomation::Error> {
    Ok(node.get_control_type()? as i32)
}

fn type_name(node: &UIElement) -> &'static str {
    type_id(node).map_or("Unknown", map::type_name)
}

/// The value of a control, when it has one that can be written.
pub(crate) fn editable_value(node: &UIElement) -> Option<UIValuePattern> {
    let value = node.get_pattern::<UIValuePattern>().ok()?;
    matches!(value.is_readonly(), Ok(false)).then_some(value)
}

/// True when a Document might be editable, failing closed if `is_readonly` errors.
fn may_edit_document(node: &UIElement) -> bool {
    match node.get_pattern::<UIValuePattern>() {
        Ok(value) => !matches!(value.is_readonly(), Ok(true)),
        Err(_) => false,
    }
}

/// True when a control can open a submenu or expand its children.
/// Tree items support the pattern even as leaves, so check the state too.
fn is_expandable(node: &UIElement) -> bool {
    node.get_pattern::<UIExpandCollapsePattern>()
        .and_then(|pattern| pattern.get_state())
        .is_ok_and(|state| state != ExpandCollapseState::LeafNode)
}

/// One node: its element if it is worth showing, and whether its children are hidden.
fn visit(
    node: &UIElement,
    id: usize,
    path: &mut [PathStep],
) -> Result<(Option<Element>, bool), uiautomation::Error> {
    let kind = type_id(node)?;
    let name = node.get_name()?.trim().to_owned();
    // A failed question counts as "yes, it is a password".
    let is_password = node.is_password().unwrap_or(true);
    let secret = map::is_secret(is_password, kind, &name);
    let may_edit = map::type_name(kind) == "Document" && may_edit_document(node);
    // Cut before the early returns: a node that is not listed still hides what it holds.
    let hidden = map::hides(is_password, kind, path, may_edit, secret);
    if node.is_offscreen()? {
        return Ok((None, hidden));
    }
    let editable =
        matches!(map::type_name(kind), "ComboBox" | "Document") && editable_value(node).is_some();
    let expandable = matches!(map::type_name(kind), "MenuItem" | "TreeItem") && is_expandable(node);
    let Some(role) = map::role(kind, editable, expandable) else {
        return Ok((None, hidden));
    };
    if !map::keep(role, &name) {
        return Ok((None, hidden));
    }
    if let Some(step) = path.last_mut() {
        step.name.clone_from(&name);
    }
    // A secret text run is never listed, matching the X11 driver.
    if role == Role::Text && secret {
        return Ok((None, true));
    }
    // A secret field's text is never even asked for.
    let text: Option<String> = match role == Role::TextField && !secret {
        true => node
            .get_pattern::<UIValuePattern>()
            .and_then(|pattern| pattern.get_value())
            .ok(),
        false => None,
    };
    // An unlabelled card field is only recognisable by what is in it.
    let secret = secret || text.as_deref().is_some_and(is_secret_value);
    let value = text
        .filter(|_| !secret)
        .map(|text| text.chars().take(MAX_VALUE_CHARS).collect());
    let bounds = node
        .get_bounding_rectangle()
        .ok()
        .and_then(|r| map::bounds(r.get_left(), r.get_top(), r.get_width(), r.get_height()));
    let element = Element {
        id: ElementId(id as u32),
        role,
        name,
        value,
        path: path.to_vec(),
        bounds,
        secret,
        enabled: node.is_enabled().unwrap_or(false),
        focused: node.has_keyboard_focus().unwrap_or(false),
    };
    Ok((Some(element), hidden || secret))
}
