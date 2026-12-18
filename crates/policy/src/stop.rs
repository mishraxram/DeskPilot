//! The kill switch and the pause, shared by the input monitor and the policy.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// What the user's keyboard and mouse told us. Clones share one state.
///
/// The default is never stopped, so the input monitor must be given a clone
/// of the same value the policy holds.
#[derive(Debug, Clone, Default)]
pub struct Safety(Arc<State>);

#[derive(Debug, Default)]
struct State {
    stopped: AtomicBool,
    inputs: AtomicU64,
}

impl Safety {
    /// Refuse everything from now on. There is no way back.
    pub fn stop(&self) {
        self.0.stopped.store(true, Ordering::SeqCst);
    }

    /// True after [`Safety::stop`].
    pub fn is_stopped(&self) -> bool {
        self.0.stopped.load(Ordering::SeqCst)
    }

    /// Record that the user touched the keyboard or mouse.
    pub fn user_input(&self) {
        self.0.inputs.fetch_add(1, Ordering::SeqCst);
    }

    /// How many inputs have been recorded.
    pub fn inputs(&self) -> u64 {
        self.0.inputs.load(Ordering::SeqCst)
    }
}
