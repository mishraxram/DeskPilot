//! A fake screen. It touches no real mouse, keyboard or window.

use std::collections::HashSet;

use contract::{
    ActionId, ActionKind, AppScope, Element, Observation, ObservationId, Reject, WindowId,
    check_target,
};
use policy::{ApprovedAction, Driver, DriverError};

/// Driver over a made-up window that tests can change at any time.
pub struct MockDriver {
    /// The active window right now.
    pub window: WindowId,
    /// The controls on screen right now.
    pub elements: Vec<Element>,
    /// Elements that appear after a click.
    pub on_click: Vec<Element>,
    /// Every action that was performed.
    pub performed: Vec<ActionId>,
    last: Option<Observation>,
    observations: u64,
    seen_ids: HashSet<ActionId>,
}

impl MockDriver {
    /// A fake window with these controls.
    pub fn new(window: WindowId, elements: Vec<Element>) -> Self {
        Self {
            window,
            elements,
            on_click: Vec::new(),
            performed: Vec::new(),
            last: None,
            observations: 0,
            seen_ids: HashSet::new(),
        }
    }
}

impl Driver for MockDriver {
    fn observe(&mut self, scope: &AppScope) -> Result<Observation, DriverError> {
        if !scope.allows(&self.window.app) {
            return Err(Reject::OutOfScope.into());
        }
        self.observations += 1;
        let mut elements = self.elements.clone();
        for element in elements.iter_mut().filter(|e| e.secret) {
            element.value = None;
        }
        let observation = Observation {
            id: ObservationId(self.observations),
            window: self.window.clone(),
            elements,
            truncated: false,
        };
        self.last = Some(observation.clone());
        Ok(observation)
    }

    fn act(&mut self, approved: &ApprovedAction) -> Result<(), DriverError> {
        let action = approved.action();
        if self.seen_ids.contains(&action.action_id) {
            return Err(Reject::Duplicate.into());
        }
        // Spent even if refused: the same id is never tried twice.
        self.seen_ids.insert(action.action_id);
        let seen = self.last.as_ref().ok_or(Reject::Stale)?;
        check_target(action, seen)?;
        // The screen may have changed since it was observed.
        if self.window != action.window {
            return Err(Reject::WindowChanged.into());
        }
        let live = self
            .elements
            .iter_mut()
            .find(|e| e.id == action.target.id)
            .ok_or(Reject::UnknownElement)?;
        if live.role != action.target.role || live.name != action.target.name {
            return Err(Reject::TargetMismatch.into());
        }
        if live.secret {
            return Err(Reject::SecretField.into());
        }
        if !live.enabled {
            return Err(Reject::Malformed.into());
        }
        if matches!(action.kind, ActionKind::PressKey { .. }) && !live.focused {
            return Err(Reject::NotFocused.into());
        }
        approved.check_interrupt()?;
        match &action.kind {
            ActionKind::TypeText(text) => live.value = Some(text.clone()),
            ActionKind::Click => self.elements.append(&mut self.on_click),
            ActionKind::PressKey { .. } => {}
        }
        // The screen changed: the next action needs a new observation.
        self.last = None;
        self.performed.push(action.action_id);
        Ok(())
    }
}
