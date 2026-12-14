//! Ctrl-C / SIGTERM press rules of nfview (`play` and `browse`), as nfplay (DEF-NFVIEW-CTRLC2).
//! - 1st press: stop (the engine stops, its license is released, then the program exits 130).
//! - 2nd press while that release runs: only a message; the release goes on.
//! - 3rd press: exit at once.
//!
//! Without an engine at the 1st press (start, Failed screen, browse page) the 2nd press exits
//! at once, as before. The handlers only use atomics here (no lock, no wait).

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Action {
    /// Stop: the engine (if any) stops and releases the license.
    Stop,
    /// The license release goes on: tell the user that one more press exits at once.
    Notify,
    /// Exit at once (`libc::_exit`, DEF-EXIT-SEGV).
    Exit,
}

/// What press number `n` (1 = first) does. `has_engine`: an engine ran at the first press,
/// so its license is being released.
pub fn on_press(n: u32, has_engine: bool) -> Action {
    match n {
        0 | 1 => Action::Stop,
        2 if has_engine => Action::Notify,
        _ => Action::Exit,
    }
}

/// Press count of one handler, and whether an engine ran at the first press.
pub struct Presses {
    count: AtomicU32,
    engine: AtomicBool,
}

impl Presses {
    pub const fn new() -> Self {
        Presses { count: AtomicU32::new(0), engine: AtomicBool::new(false) }
    }

    /// Count one press. `has_engine`: an engine runs now (its stopper is set). Only the
    /// value at the first press counts: later the stopper can be cleared before the release.
    pub fn press(&self, has_engine: bool) -> Action {
        let n = self.count.fetch_add(1, Ordering::SeqCst).saturating_add(1);
        if n == 1 {
            self.engine.store(has_engine, Ordering::SeqCst);
        }
        on_press(n, self.engine.load(Ordering::SeqCst))
    }

    /// At least one press came.
    pub fn interrupted(&self) -> bool {
        self.count.load(Ordering::SeqCst) > 0
    }
}

impl Default for Presses {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_press_with_engine() {
        assert_eq!(on_press(1, true), Action::Stop);
        assert_eq!(on_press(2, true), Action::Notify);
        assert_eq!(on_press(3, true), Action::Exit);
        assert_eq!(on_press(4, true), Action::Exit);
    }

    #[test]
    fn on_press_without_engine() {
        assert_eq!(on_press(1, false), Action::Stop);
        assert_eq!(on_press(2, false), Action::Exit);
        assert_eq!(on_press(3, false), Action::Exit);
    }

    #[test]
    fn on_press_zero_is_first() {
        assert_eq!(on_press(0, true), Action::Stop);
        assert_eq!(on_press(0, false), Action::Stop);
    }

    #[test]
    fn presses_keep_first_engine_state() {
        let p = Presses::new();
        assert!(!p.interrupted());
        assert_eq!(p.press(true), Action::Stop);
        assert!(p.interrupted());
        // The stopper was cleared before the release (ui::Retrying::end): still a release.
        assert_eq!(p.press(false), Action::Notify);
        assert_eq!(p.press(false), Action::Exit);
    }

    #[test]
    fn presses_without_engine_at_first() {
        let p = Presses::new();
        assert_eq!(p.press(false), Action::Stop);
        // An engine set later does not make the second press wait.
        assert_eq!(p.press(true), Action::Exit);
    }
}
