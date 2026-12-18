//! The kill switch gesture, shared by both drivers' input monitors.

/// The longest gap between the two Esc presses, in the system's input milliseconds.
const DOUBLE_ESC_MS: u32 = 1000;

/// Tells when Esc was pressed twice with no other key between.
#[derive(Default)]
pub struct DoubleEsc {
    first: Option<u32>,
}

impl DoubleEsc {
    /// Takes one key press and says whether it completes the gesture.
    pub fn key(&mut self, escape: bool, time: u32) -> bool {
        if !escape {
            self.first = None;
            return false;
        }
        let twice = self
            .first
            .is_some_and(|first| time.wrapping_sub(first) <= DOUBLE_ESC_MS);
        self.first = (!twice).then_some(time);
        twice
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_quick_escapes_stop() {
        let mut esc = DoubleEsc::default();
        assert!(!esc.key(true, 100));
        assert!(esc.key(true, 100 + DOUBLE_ESC_MS));
        // The pair is used up.
        assert!(!esc.key(true, 1200));
    }

    #[test]
    fn slow_or_interrupted_escapes_do_not() {
        let mut esc = DoubleEsc::default();
        assert!(!esc.key(true, 100));
        assert!(!esc.key(true, 101 + DOUBLE_ESC_MS));
        assert!(!esc.key(false, 1200));
        assert!(!esc.key(true, 1300));
    }

    #[test]
    fn the_clock_may_wrap() {
        let mut esc = DoubleEsc::default();
        assert!(!esc.key(true, u32::MAX - 10));
        assert!(esc.key(true, 20));
    }
}
