//! Ctrl-C / SIGTERM press rules of nfview (`play` and `browse`), as nfplay (DEF-NFVIEW-CTRLC2).
//! - 1st press: stop (the engine stops, its license is released, then the program exits 130).
//! - 2nd press while that release runs: only a message; the release goes on.
//! - 3rd press: exit at once.
//!
//! "Busy" at the 1st press: something has to be finished before the exit, so a license can be
//! held: an engine runs (its stopper is set), or a playback start runs (browse "準備播放…", a
//! cancelled start not joined yet, the first start or a retry of `play`; DEF-BROWSE-CTRLC).
//! `play` is busy during all of its `play()`, also on its Failed screen ("無法播放：" after a
//! failed retry): there the 2nd press only prints a message, the 3rd exits.
//! Not busy at the 1st press (browse page, also with the "無法播放：" notice of a failed browse
//! start; `play` before its license request) the 2nd press exits at once, as before. The
//! handlers only use atomics here (no lock, no wait).

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Action {
    /// Stop: the engine (if any) stops, a start (if any) is cancelled; licenses are released.
    Stop,
    /// The license release goes on: tell the user that one more press exits at once.
    Notify,
    /// Exit at once (`platform::exit_now`: `_exit` on Linux, DEF-EXIT-SEGV).
    Exit,
}

/// What press number `n` (1 = first) does. `busy`: at the first press an engine ran or a
/// playback start ran (see the module doc), so a license is being released now.
pub fn on_press(n: u32, busy: bool) -> Action {
    match n {
        0 | 1 => Action::Stop,
        2 if busy => Action::Notify,
        _ => Action::Exit,
    }
}

/// Press count of one handler, and whether it was busy at the first press.
pub struct Presses {
    count: AtomicU32,
    busy: AtomicBool,
}

impl Presses {
    pub const fn new() -> Self {
        Presses { count: AtomicU32::new(0), busy: AtomicBool::new(false) }
    }

    /// Count one press. `busy`: an engine or a playback start runs now. Only the value at the
    /// first press counts: later the stopper or the start flag can be cleared before the
    /// release ends.
    pub fn press(&self, busy: bool) -> Action {
        let n = self.count.fetch_add(1, Ordering::SeqCst).saturating_add(1);
        if n == 1 {
            self.busy.store(busy, Ordering::SeqCst);
        }
        on_press(n, self.busy.load(Ordering::SeqCst))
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
    fn on_press_busy() {
        assert_eq!(on_press(1, true), Action::Stop);
        assert_eq!(on_press(2, true), Action::Notify);
        assert_eq!(on_press(3, true), Action::Exit);
        assert_eq!(on_press(4, true), Action::Exit);
    }

    #[test]
    fn on_press_not_busy() {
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
    fn presses_keep_first_busy_state() {
        let p = Presses::new();
        assert!(!p.interrupted());
        assert_eq!(p.press(true), Action::Stop);
        assert!(p.interrupted());
        // The stopper was cleared before the release (ui::Retrying::end): still a release.
        assert_eq!(p.press(false), Action::Notify);
        assert_eq!(p.press(false), Action::Exit);
    }

    #[test]
    fn presses_not_busy_at_first() {
        let p = Presses::new();
        assert_eq!(p.press(false), Action::Stop);
        // An engine set later does not make the second press wait.
        assert_eq!(p.press(true), Action::Exit);
    }

    #[test]
    fn presses_busy_start_without_engine() {
        // DEF-BROWSE-CTRLC: "準備播放…" (no stopper yet, the start runs) counts as busy.
        let p = Presses::new();
        assert_eq!(p.press(true), Action::Stop);
        // The start was cancelled and joined meanwhile (flag false): the release still counts.
        assert_eq!(p.press(false), Action::Notify);
        assert_eq!(p.press(false), Action::Exit);
        assert_eq!(p.press(false), Action::Exit);
    }
}
