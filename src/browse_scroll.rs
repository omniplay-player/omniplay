//! Smooth scrolling (UX-SMOOTH-SCROLL, REQ-UX-068, design: `docs/design/UX-SMOOTH-SCROLL.md`).
//!
//! One animation for every scroll: the home page (points), a home row (card columns), the
//! episode list of the details page (episode lines) and the long player menus (points). The
//! model keeps the target; the screen draws at `ScrollAnim::pos`. The position is a function
//! of time only (`Instant` passed in), not of the frame count, so it is unit tested here.
//! A new target while the animation runs starts from the current position: no jump back, and
//! the targets add up because the model adds them up.

use std::time::{Duration, Instant};

/// Ease-out cubic: fast first, then slow, from 0 at `t` 0 to 1 at `t` 1; never above 1.
pub fn ease_out(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

/// One frame of a running animation, for the `[ui] scroll` log line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub pos: f32,
    pub target: f32,
    /// Milliseconds since the movement started (a new target while it moves keeps counting).
    pub ms: u128,
}

/// A scroll position moving to its target (`docs/design/UX-SMOOTH-SCROLL.md` section 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollAnim {
    from: f32,
    to: f32,
    /// Start of the animation to `to`; None: at the target.
    start: Option<Instant>,
    dur: Duration,
    /// Start of the movement: the first `start` while it moved without a stop (for the log).
    began: Option<Instant>,
}

impl Default for ScrollAnim {
    fn default() -> Self {
        Self::at(0.0)
    }
}

impl ScrollAnim {
    /// At `pos`, no animation.
    pub const fn at(pos: f32) -> Self {
        ScrollAnim { from: pos, to: pos, start: None, dur: Duration::ZERO, began: None }
    }

    pub fn target(&self) -> f32 {
        self.to
    }

    /// The position at `now`.
    pub fn pos(&self, now: Instant) -> f32 {
        match self.start {
            Some(s) if !self.dur.is_zero() => {
                let t = now.saturating_duration_since(s).as_secs_f32() / self.dur.as_secs_f32();
                if t >= 1.0 { self.to } else { self.from + (self.to - self.from) * ease_out(t) }
            }
            _ => self.to,
        }
    }

    /// Move to `to` in `dur`, from the position at `now`. The same target: no change (a
    /// running animation goes on).
    pub fn scroll_to(&mut self, to: f32, dur: Duration, now: Instant) {
        if to == self.to {
            return;
        }
        let from = self.pos(now);
        let start = (from != to && !dur.is_zero()).then_some(now);
        let began = start.and(self.began.filter(|_| self.start.is_some()).or(start));
        *self = ScrollAnim { from, to, start, dur, began };
    }

    /// At `to` at once (no animation).
    pub fn jump(&mut self, to: f32) {
        *self = Self::at(to);
    }

    /// A target changed without a user scroll: jump to it. Returns whether it jumped.
    pub fn follow(&mut self, to: f32) -> bool {
        let changed = to != self.to;
        if changed {
            self.jump(to);
        }
        changed
    }

    /// The frame at `now` while an animation runs (also its last frame, at the target).
    pub fn frame(&self, now: Instant) -> Option<Frame> {
        self.start?;
        let b = self.began?;
        Some(Frame { pos: self.pos(now), target: self.to, ms: now.saturating_duration_since(b).as_millis() })
    }

    /// End a finished animation (after its last frame was drawn). Returns whether it still runs.
    pub fn settle(&mut self, now: Instant) -> bool {
        if self.start.is_some_and(|s| now.saturating_duration_since(s) >= self.dur) {
            self.start = None;
            self.began = None;
            self.from = self.to;
        }
        self.start.is_some()
    }

    pub fn running(&self) -> bool {
        self.start.is_some()
    }
}

/// The scroll targets of the browse model (`docs/design/UX-SMOOTH-SCROLL.md` section 3).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Targets {
    /// Which page the home state shows (the top bar tab): another page jumps.
    pub page_key: String,
    /// `HomeState::scroll`, points.
    pub page: f32,
    /// `RowState::left` of each home row, columns.
    pub rows: Vec<f32>,
    /// The details page (title and season) and its `ep_top`, lines.
    pub ep: Option<(String, f32)>,
}

/// The animations of the browse screens: the page, each home row, the episode list.
#[derive(Clone, Debug, Default)]
pub struct Scrolls {
    page_key: String,
    pub page: ScrollAnim,
    pub rows: Vec<ScrollAnim>,
    ep_key: Option<String>,
    pub ep: ScrollAnim,
}

impl Scrolls {
    /// Bring the animations to the targets `t`. `smooth`: the targets changed by user input
    /// (an animation of `dur`); else they jump. Another page, another row count or another
    /// details page always jumps.
    pub fn sync(&mut self, t: &Targets, smooth: Option<Duration>, now: Instant) {
        let go = |a: &mut ScrollAnim, to: f32, smooth: Option<Duration>| match smooth {
            Some(d) => a.scroll_to(to, d, now),
            None => {
                a.follow(to);
            }
        };
        let same_page = self.page_key == t.page_key;
        if !same_page {
            self.page_key.clone_from(&t.page_key);
        }
        let page_smooth = smooth.filter(|_| same_page);
        go(&mut self.page, t.page, page_smooth);
        if self.rows.len() != t.rows.len() || !same_page {
            self.rows = t.rows.iter().map(|&c| ScrollAnim::at(c)).collect();
        } else {
            for (a, &c) in self.rows.iter_mut().zip(&t.rows) {
                go(a, c, page_smooth);
            }
        }
        match &t.ep {
            Some((k, e)) if self.ep_key.as_ref() == Some(k) => go(&mut self.ep, *e, smooth),
            Some((k, e)) => {
                self.ep_key = Some(k.clone());
                self.ep.jump(*e);
            }
            None => {
                self.ep_key = None;
                self.ep.jump(0.0);
            }
        }
    }

    /// End the finished animations (`ScrollAnim::settle`). Returns whether one still runs.
    pub fn settle(&mut self, now: Instant) -> bool {
        let mut any = self.page.settle(now) | self.ep.settle(now);
        for a in &mut self.rows {
            any |= a.settle(now);
        }
        any
    }
}

/// `[ui] scroll <what> pos=<px> target=<px> ms=<ms>` of `f`, positions times `unit` points.
pub fn log_line(what: &str, f: Frame, unit: f32) -> String {
    format!("[ui] scroll {what} pos={:.1} target={:.1} ms={}", f.pos * unit, f.target * unit, f.ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: Duration = Duration::from_millis(200);

    fn ms(t0: Instant, n: u64) -> Instant {
        t0 + Duration::from_millis(n)
    }

    /// The curve rises only, starts at 0, ends at 1 and stays at 1 or below.
    #[test]
    fn curve_monotonic_no_overshoot() {
        let mut last = ease_out(0.0);
        assert_eq!(last, 0.0);
        for i in 1..=1000 {
            let y = ease_out(i as f32 / 1000.0);
            assert!(y >= last && y <= 1.0, "{i}: {y}");
            last = y;
        }
        assert_eq!(ease_out(1.0), 1.0);
        assert_eq!(ease_out(2.0), 1.0);
        assert_eq!(ease_out(-1.0), 0.0);
        // Fast first: more than half the way in the first quarter of the time.
        assert!(ease_out(0.25) > 0.5);
    }

    /// From 0 to 100 in 200 ms: every frame moves the same way, never past the target, at the
    /// target from 200 ms on, then it ends.
    #[test]
    fn duration_and_direction() {
        let t0 = Instant::now();
        let mut a = ScrollAnim::at(0.0);
        a.scroll_to(100.0, D, t0);
        assert!(a.running());
        let mut last = 0.0;
        for n in (0..=200).step_by(5) {
            let p = a.pos(ms(t0, n));
            assert!(p >= last && p <= 100.0, "{n}: {p}");
            last = p;
        }
        assert!(a.pos(ms(t0, 199)) < 100.0);
        assert_eq!(a.pos(ms(t0, 200)), 100.0);
        assert!(a.settle(ms(t0, 199)));
        let f = a.frame(ms(t0, 200)).unwrap();
        assert_eq!((f.pos, f.target, f.ms), (100.0, 100.0, 200));
        assert!(!a.settle(ms(t0, 200)));
        assert_eq!(a.frame(ms(t0, 210)), None);
        assert_eq!(a.pos(ms(t0, 210)), 100.0);
        // Down too (negative way), 400 ms.
        a.scroll_to(-60.0, Duration::from_millis(400), ms(t0, 300));
        let mut last = 100.0;
        for n in (300..=700).step_by(10) {
            let p = a.pos(ms(t0, n));
            assert!(p <= last && p >= -60.0, "{n}: {p}");
            last = p;
        }
        assert_eq!(a.pos(ms(t0, 700)), -60.0);
    }

    /// A new target while it runs: from the current position, the targets add up (3 wheel
    /// steps), never back.
    #[test]
    fn new_target_from_current_position() {
        let t0 = Instant::now();
        let mut a = ScrollAnim::at(0.0);
        let mut target = 0.0;
        let mut last = 0.0;
        for k in 0..3u64 {
            let now = ms(t0, k * 30);
            let p = a.pos(now);
            assert!(p >= last);
            target += 40.0;
            a.scroll_to(target, D, now);
            assert_eq!(a.pos(now), p, "no jump at the new target");
            last = p;
        }
        assert_eq!(a.target(), 120.0);
        for n in 60..=260 {
            let p = a.pos(ms(t0, n));
            assert!(p >= last && p <= 120.0, "{n}: {p}");
            last = p;
        }
        assert_eq!(a.pos(ms(t0, 260)), 120.0);
    }

    /// The other way while it runs: up from where it is, not from the old target.
    #[test]
    fn reverse_from_current_position() {
        let t0 = Instant::now();
        let mut a = ScrollAnim::at(0.0);
        a.scroll_to(40.0, D, t0);
        let p = a.pos(ms(t0, 50));
        assert!(p > 0.0 && p < 40.0);
        a.scroll_to(0.0, D, ms(t0, 50));
        let mut last = p;
        for n in 50..=250 {
            let q = a.pos(ms(t0, n));
            assert!(q <= last && q >= 0.0, "{n}: {q}");
            last = q;
        }
        assert_eq!(a.pos(ms(t0, 250)), 0.0);
    }

    /// `follow` and `jump`: no animation; the same target leaves a running animation alone.
    #[test]
    fn follow_jumps() {
        let t0 = Instant::now();
        let mut a = ScrollAnim::at(5.0);
        assert!(!a.follow(5.0));
        a.scroll_to(10.0, D, t0);
        assert!(!a.follow(10.0));
        assert!(a.running());
        a.scroll_to(10.0, D, ms(t0, 100));
        assert_eq!(a.frame(ms(t0, 100)).unwrap().ms, 100, "same target: not restarted");
        // A new target while it moves: the log time goes on from the first start.
        a.scroll_to(20.0, D, ms(t0, 150));
        assert_eq!(a.frame(ms(t0, 150)).unwrap().ms, 150);
        assert!(a.pos(ms(t0, 300)) < 20.0);
        assert!(!a.settle(ms(t0, 350)));
        a.scroll_to(30.0, D, ms(t0, 400));
        assert_eq!(a.frame(ms(t0, 400)).unwrap().ms, 0, "after a stop: from 0");
        assert!(a.follow(3.0));
        assert!(!a.running());
        assert_eq!(a.pos(t0), 3.0);
        // A zero duration is a jump.
        a.scroll_to(9.0, Duration::ZERO, t0);
        assert!(!a.running());
        assert_eq!(a.pos(t0), 9.0);
    }

    /// `Scrolls::sync`: smooth for the same page and rows; another page, row count or details
    /// page jumps; without `smooth` everything jumps.
    #[test]
    fn sync_smooth_or_jump() {
        let t0 = Instant::now();
        let t = |key: &str, page: f32, rows: &[f32], ep: Option<(&str, f32)>| Targets { page_key: key.into(), page, rows: rows.to_vec(), ep: ep.map(|(k, e)| (k.to_string(), e)) };
        let mut s = Scrolls::default();
        s.sync(&t("home", 0.0, &[0.0, 0.0], None), None, t0);
        s.sync(&t("home", 40.0, &[0.0, 3.0], Some(("a:1", 0.0))), Some(D), t0);
        assert!(s.page.running() && s.rows[1].running() && !s.rows[0].running());
        assert_eq!((s.page.pos(t0), s.rows[1].pos(t0)), (0.0, 0.0));
        // The details page opened: its list starts where it is, no animation.
        assert!(!s.ep.running());
        s.sync(&t("home", 40.0, &[0.0, 3.0], Some(("a:1", 2.0))), Some(D), t0);
        assert!(s.ep.running());
        // Another season: a jump.
        s.sync(&t("home", 40.0, &[0.0, 3.0], Some(("a:2", 0.0))), Some(D), t0);
        assert_eq!((s.ep.running(), s.ep.pos(t0)), (false, 0.0));
        // Not by the input: a jump.
        s.sync(&t("home", 80.0, &[0.0, 3.0], None), None, t0);
        assert_eq!((s.page.running(), s.page.pos(t0)), (false, 80.0));
        // Another row count: every row jumps.
        s.sync(&t("home", 80.0, &[1.0, 3.0, 2.0], None), Some(D), t0);
        assert!(s.rows.iter().all(|a| !a.running()));
        assert_eq!(s.rows[2].pos(t0), 2.0);
        // Another page (top bar tab): a jump also with `smooth`.
        s.sync(&t("shows", 0.0, &[0.0, 0.0, 0.0], None), Some(D), t0);
        assert!(!s.page.running() && s.rows.iter().all(|a| !a.running()));
        assert_eq!(s.page.pos(t0), 0.0);
        // `settle` ends finished animations only.
        s.sync(&t("shows", 40.0, &[0.0, 0.0, 0.0], None), Some(D), t0);
        assert!(s.settle(t0 + Duration::from_millis(100)));
        assert!(!s.settle(t0 + D));
    }

    #[test]
    fn log_format() {
        let f = Frame { pos: 1.5, target: 3.0, ms: 17 };
        assert_eq!(log_line("row=2", f, 10.0), "[ui] scroll row=2 pos=15.0 target=30.0 ms=17");
    }
}
