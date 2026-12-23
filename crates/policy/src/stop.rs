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
    paused: AtomicBool,
    inputs: AtomicU64,
    prompts: AtomicU64,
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
    ///
    /// Input made while a prompt is open is the user typing the answer, so it
    /// is counted but does not pause. Any other input pauses.
    pub fn user_input(&self) {
        self.0.inputs.fetch_add(1, Ordering::SeqCst);
        if self.0.prompts.load(Ordering::SeqCst) == 0 {
            self.0.paused.store(true, Ordering::SeqCst);
        }
    }

    /// How many inputs have been recorded.
    pub fn inputs(&self) -> u64 {
        self.0.inputs.load(Ordering::SeqCst)
    }

    /// True after user input outside a prompt, until an approval clears it.
    pub fn is_paused(&self) -> bool {
        self.0.paused.load(Ordering::SeqCst)
    }

    /// Let steps run on their own again, after the user approved one.
    pub fn resume(&self) {
        self.0.paused.store(false, Ordering::SeqCst);
    }

    /// Keep input from pausing while a question is on screen.
    ///
    /// The policy holds the returned guard while it waits for an answer;
    /// dropping the guard closes the prompt.
    pub(crate) fn prompt(&self) -> Prompt {
        self.0.prompts.fetch_add(1, Ordering::SeqCst);
        Prompt(self.clone())
    }

    /// True while a confirmation prompt is open.
    pub fn in_prompt(&self) -> bool {
        self.0.prompts.load(Ordering::SeqCst) > 0
    }
}

/// Marks one open approval prompt. See [`Safety::prompt`].
#[derive(Debug)]
pub(crate) struct Prompt(Safety);

impl Drop for Prompt {
    fn drop(&mut self) {
        self.0.0.prompts.fetch_sub(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_pauses_until_resume() {
        let safety = Safety::default();
        assert!(!safety.is_paused());
        safety.user_input();
        assert!(safety.is_paused());
        assert_eq!(safety.inputs(), 1);
        safety.resume();
        assert!(!safety.is_paused());
    }

    #[test]
    fn input_during_a_prompt_is_counted_but_does_not_pause() {
        let safety = Safety::default();
        let prompt = safety.prompt();
        assert!(safety.in_prompt());
        safety.user_input();
        assert_eq!(safety.inputs(), 1);
        assert!(!safety.is_paused());
        drop(prompt);
        assert!(!safety.in_prompt());
        safety.user_input();
        assert!(safety.is_paused());
        assert_eq!(safety.inputs(), 2);
    }

    #[test]
    fn nested_prompts_close_one_at_a_time() {
        let safety = Safety::default();
        let outer = safety.prompt();
        let inner = safety.prompt();
        drop(outer);
        assert!(safety.in_prompt());
        drop(inner);
        assert!(!safety.in_prompt());
    }
}
