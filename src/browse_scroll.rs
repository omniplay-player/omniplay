//! Smooth scrolling (UX-SMOOTH-SCROLL, REQ-UX-068, design: `docs/design/UX-SMOOTH-SCROLL.md`).
//!
//! One animation for every scroll: the home page (points), a home row (card columns), the
//! episode list of the details page (episode lines) and the long player menus (points). The
//! model keeps the target; the screen draws at `ScrollAnim::pos`. The position is a function
//! of time only (`Instant` passed in), not of the frame count, so it is unit tested here.
//! A new target while the animation runs starts from the current position: no jump back, and
//! the targets add up because the model adds them up.

use std::time::{Duration, Instant};

use eframe::egui::{Pos2, Rect, Vec2};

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
/// A fling (UX-FLICK-SCROLL) first moves to its own end, then to the target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollAnim {
    /// The position when it started; with no animation the position (a held drag: not the
    /// target).
    from: f32,
    to: f32,
    /// Start of the animation to `to`; None: at `from`.
    start: Option<Instant>,
    dur: Duration,
    /// Start of the movement: the first `start` while it moved without a stop (for the log).
    began: Option<Instant>,
    /// A fling (`docs/design/UX-FLICK-SCROLL.md` section 3): first to this end in this time on
    /// the same curve, then to `to` in `dur`.
    fling: Option<(f32, Duration)>,
}

impl Default for ScrollAnim {
    fn default() -> Self {
        Self::at(0.0)
    }
}

impl ScrollAnim {
    /// At `pos`, no animation.
    pub const fn at(pos: f32) -> Self {
        ScrollAnim { from: pos, to: pos, start: None, dur: Duration::ZERO, began: None, fling: None }
    }

    pub fn target(&self) -> f32 {
        self.to
    }

    /// The position at `now`.
    pub fn pos(&self, now: Instant) -> f32 {
        let Some(s) = self.start else { return self.from };
        let mut e = now.saturating_duration_since(s);
        let mut from = self.from;
        if let Some((end, fd)) = self.fling {
            if e < fd {
                return from + (end - from) * ease_out(e.as_secs_f32() / fd.as_secs_f32());
            }
            e -= fd;
            from = end;
        }
        if self.dur.is_zero() || e >= self.dur { self.to } else { from + (self.to - from) * ease_out(e.as_secs_f32() / self.dur.as_secs_f32()) }
    }

    /// Move to `to` in `dur`, from the position at `now`. The same target: no change (a
    /// running animation goes on).
    pub fn scroll_to(&mut self, to: f32, dur: Duration, now: Instant) {
        if to == self.to {
            return;
        }
        let began = self.began.filter(|_| self.start.is_some());
        self.go(self.pos(now), to, dur, began, now);
    }

    /// From `from` to `to` in `dur` (no fling). `began`: the movement went on from then.
    fn go(&mut self, from: f32, to: f32, dur: Duration, began: Option<Instant>, now: Instant) {
        let start = (from != to && !dur.is_zero()).then_some(now);
        let began = start.and(began.or(start));
        *self = ScrollAnim { from: if start.is_some() { from } else { to }, to, start, dur, began, fling: None };
    }

    /// At `to` at once (no animation).
    pub fn jump(&mut self, to: f32) {
        *self = Self::at(to);
    }

    /// A drag holds the position at `pos` while the model's target is `to` (UX-FLICK-SCROLL: a
    /// row is dragged between two cards; its target is a whole card). No animation.
    pub fn hold(&mut self, pos: f32, to: f32) {
        *self = ScrollAnim { from: pos, to, ..Self::at(to) };
    }

    /// From the position at `now` (a held drag too) to the target in `dur`: a row aligns to a
    /// card after a drag.
    pub fn snap(&mut self, dur: Duration, now: Instant) {
        let to = self.to;
        self.go(self.pos(now), to, dur, None, now);
    }

    /// A fling from the position at `now`: to `end` in `fd` on the ease-out curve (it starts at
    /// the release speed, `fling_time`), then to the target `to` in `dur` (a row's card).
    pub fn fling(&mut self, end: f32, fd: Duration, to: f32, dur: Duration, now: Instant) {
        let from = self.pos(now);
        let dur = if end == to { Duration::ZERO } else { dur };
        if fd.is_zero() && dur.is_zero() || from == end && end == to {
            self.jump(to);
            return;
        }
        *self = ScrollAnim { from, to, start: Some(now), dur, began: Some(now), fling: Some((end, fd)) };
    }

    /// A fling still runs (its move to the end or its alignment after it).
    pub fn flinging(&self) -> bool {
        self.start.is_some() && self.fling.is_some()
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
        let total = self.dur + self.fling.map_or(Duration::ZERO, |f| f.1);
        if self.start.is_some_and(|s| now.saturating_duration_since(s) >= total) {
            *self = Self::at(self.to);
        }
        self.start.is_some()
    }

    pub fn running(&self) -> bool {
        self.start.is_some()
    }
}

/// Where a fling from `p` at `v` (units per second) ends with nothing in the way: the ease-out
/// curve of time `t` starts at 3 x distance / `t`, so that speed is `v`.
pub fn fling_end(p: f32, v: f32, t: Duration) -> f32 {
    p + v * t.as_secs_f32() / 3.0
}

/// The time of a fling from `p` to `end` that starts at `v`: `t` when nothing is in the way,
/// shorter when the model cut the end (an end of the page or row). Zero: no fling.
pub fn fling_time(p: f32, end: f32, v: f32, t: Duration) -> Duration {
    let s = if v == 0.0 { 0.0 } else { 3.0 * (end - p) / v };
    if s.is_finite() && s > 0.0 { Duration::from_micros((s.min(t.as_secs_f32()) * 1e6).round() as u64) } else { Duration::ZERO }
}

// ---------------------------------------------------------------------------------------------
// Drag and fling (UX-FLICK-SCROLL, REQ-UX-069, design: `docs/design/UX-FLICK-SCROLL.md`)

/// What a drag scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scroller {
    /// The home page (or a top bar page), up and down.
    Page,
    /// A home row, sideways.
    Row(usize),
    /// The episode list of the details page, up and down.
    Ep,
}

/// What is under the pointer when a gesture starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Under {
    /// The home page area (it scrolls up and down).
    pub page: bool,
    /// The cards of this row.
    pub row: Option<usize>,
    /// The episode list of the details page.
    pub ep: bool,
}

impl Under {
    pub fn any(&self) -> bool {
        self.page || self.row.is_some() || self.ep
    }
}

/// How a gesture ended, for the `[ui] fling` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Src {
    /// The mouse button (or the finger of a touch screen) was released.
    Drag,
    /// The touchpad sent `End` (or `Cancel`).
    Ended,
    /// No touchpad `End` `PAN_TIMEOUT` after its last move.
    Timeout,
}

impl Src {
    pub fn name(self) -> &'static str {
        match self {
            Src::Drag => "drag",
            Src::Ended => "ended",
            Src::Timeout => "timeout",
        }
    }
}

/// One press of the mouse (or touch screen), or one touchpad scroll sequence (`Start` to `End`).
/// Positions in logical pixels: the pointer, or the sum of the touchpad deltas.
#[derive(Clone, Debug)]
pub struct Gesture {
    /// A touchpad sequence: it scrolls from the first move (no 6 px threshold).
    pub pad: bool,
    under: Under,
    origin: Vec2,
    cur: Vec2,
    /// Decided once it moved past the threshold: the scroller (`Some(None)`: a drag that scrolls
    /// nothing, sideways off the rows).
    pub on: Option<Option<Scroller>>,
    horizontal: bool,
    /// The scroller's position (its own units) when the drag was decided.
    pub start: f32,
    /// The positions over time, for the speed.
    samples: Vec<(Instant, Vec2)>,
    /// The last move (or the start).
    pub last: Instant,
}

impl Gesture {
    /// A press at `pos`.
    pub fn press(pos: Vec2, under: Under, now: Instant) -> Self {
        Gesture { pad: false, under, origin: pos, cur: pos, on: None, horizontal: false, start: 0.0, samples: vec![(now, pos)], last: now }
    }

    /// A touchpad `Start` with the pointer over `under`.
    pub fn pan(under: Under, now: Instant) -> Self {
        Gesture { pad: true, ..Self::press(Vec2::ZERO, under, now) }
    }

    /// The pointer moved to `cur` (touchpad: by `cur - self.cur()`). Returns the scroller when
    /// the drag is decided in this move: past the threshold, the larger of the two moves gives
    /// the direction for the rest of the gesture (REQ-UX-069).
    pub fn to(&mut self, cur: Vec2, now: Instant) -> Option<Option<Scroller>> {
        self.cur = cur;
        self.last = now;
        self.samples.push((now, cur));
        if self.on.is_some() {
            return None;
        }
        let d = cur - self.origin;
        let limit = if self.pad { 0.0 } else { crate::theme::flick::DRAG_START };
        if d.length() <= limit {
            return None;
        }
        self.horizontal = d.x.abs() > d.y.abs();
        let u = self.under;
        let s = if self.horizontal {
            u.row.map(Scroller::Row)
        } else if u.ep {
            Some(Scroller::Ep)
        } else if u.page {
            Some(Scroller::Page)
        } else {
            None
        };
        self.on = Some(s);
        Some(s)
    }

    pub fn cur(&self) -> Vec2 {
        self.cur
    }

    /// The scroller moves this far (pixels, positive: forward, the page down or the row on to
    /// later cards): the pointer moved the other way.
    pub fn offset(&self) -> f32 {
        self.along(self.cur)
    }

    fn along(&self, p: Vec2) -> f32 {
        let d = self.origin - p;
        if self.horizontal { d.x } else { d.y }
    }

    /// The release speed (pixels per second, forward positive): the average over the `window`
    /// before `end` (since the start when it is younger).
    pub fn speed(&self, end: Instant, window: Duration) -> f32 {
        let p = self.offset();
        let at = end.checked_sub(window);
        match at.and_then(|a| self.samples.iter().rev().find(|(t, _)| *t <= a)) {
            Some(&(_, q)) => (p - self.along(q)) / window.as_secs_f32(),
            None => {
                let (t0, q) = self.samples[0];
                let dt = end.saturating_duration_since(t0).as_secs_f32();
                if dt > 0.0 { (p - self.along(q)) / dt } else { 0.0 }
            }
        }
    }
}

/// The gesture state of the browse window, and what the last frame drew for it.
#[derive(Clone, Debug, Default)]
pub struct Flick {
    pub g: Option<Gesture>,
    /// The current press stopped a fling: its release is no click.
    pub stopped: bool,
    /// This frame's release ended a drag or stopped a fling: the clicks of this frame are
    /// dropped (cards, buttons, episodes).
    pub no_click: bool,
    /// The home page area and each row's band of cards, from the last frame.
    pub area: Option<Rect>,
    pub rows: Vec<(usize, Rect)>,
    /// One card column of the rows (card width and gap), points.
    pub step: f32,
    /// The episode list of the details page, from the last frame.
    pub ep: Option<Rect>,
}

impl Flick {
    /// What is at `pos` on the home page (`home`) or the details page (`details`).
    pub fn under(&self, pos: Pos2, home: bool, details: bool) -> Under {
        if details {
            return Under { ep: self.ep.is_some_and(|r| r.contains(pos)), ..Under::default() };
        }
        if !home || !self.area.is_some_and(|a| a.contains(pos)) {
            return Under::default();
        }
        Under { page: true, row: self.rows.iter().find(|(_, r)| r.contains(pos)).map(|(ri, _)| *ri), ep: false }
    }

    /// A drag is on (past the threshold).
    pub fn dragging(&self) -> bool {
        self.g.as_ref().is_some_and(|g| g.on.is_some())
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

    // ---- UX-FLICK-SCROLL ----

    use crate::theme::flick::{DRAG_START, FLING, MIN_SPEED, SPEED_WINDOW};

    /// A fling at 3000 px/s from 0: it starts at that speed, moves one way only, never past its
    /// end, stops within 2 s (at `FLING`), then ends (no more frames).
    #[test]
    fn fling_monotonic_stops_in_time() {
        assert!(FLING <= Duration::from_secs(2));
        let t0 = Instant::now();
        let v = 3000.0;
        let end = fling_end(0.0, v, FLING);
        assert_eq!(end, 1500.0);
        let fd = fling_time(0.0, end, v, FLING);
        assert_eq!(fd, FLING);
        let mut a = ScrollAnim::at(0.0);
        a.fling(end, fd, end, D, t0);
        assert!(a.flinging() && a.running());
        // The start speed is the release speed (within 2 %).
        let v0 = a.pos(ms(t0, 2)) / 0.002;
        assert!((v0 - v).abs() < v * 0.02, "{v0}");
        let mut last = 0.0;
        for n in (0..=2000).step_by(5) {
            let p = a.pos(ms(t0, n));
            assert!(p >= last && p <= end, "{n}: {p}");
            last = p;
        }
        assert_eq!(a.pos(ms(t0, 1500)), end);
        assert!(a.settle(ms(t0, 1499)));
        assert!(!a.settle(ms(t0, 1500)));
        assert!(!a.flinging());
        assert_eq!(a.frame(ms(t0, 1600)), None);
        // The other way (up), same rules.
        let end = fling_end(500.0, -900.0, FLING);
        let mut a = ScrollAnim::at(500.0);
        a.fling(end, fling_time(500.0, end, -900.0, FLING), end, D, t0);
        let mut last = 500.0;
        for n in (0..=2000).step_by(5) {
            let p = a.pos(ms(t0, n));
            assert!(p <= last && p >= end, "{n}: {p}");
            last = p;
        }
    }

    /// The model cut the fling at an end of the page: the same start speed, a shorter time, it
    /// stops at the end and never goes past it.
    #[test]
    fn fling_stops_at_end() {
        let t0 = Instant::now();
        let (p, v) = (100.0, 3000.0);
        let kept = 400.0; // the page end, before fling_end (1600)
        let fd = fling_time(p, kept, v, FLING);
        assert_eq!(fd, Duration::from_millis(300));
        let mut a = ScrollAnim::at(p);
        a.fling(kept, fd, kept, D, t0);
        let v0 = (a.pos(ms(t0, 2)) - p) / 0.002;
        assert!((v0 - v).abs() < v * 0.02, "{v0}");
        for n in 0..=2000 {
            assert!(a.pos(ms(t0, n)) <= kept);
        }
        assert_eq!(a.pos(ms(t0, 300)), kept);
        assert!(!a.settle(ms(t0, 300)));
        // Already at the end: no fling, no time.
        assert_eq!(fling_time(kept, kept, v, FLING), Duration::ZERO);
        let mut b = ScrollAnim::at(kept);
        b.fling(kept, Duration::ZERO, kept, D, t0);
        assert!(!b.running());
        assert_eq!(fling_time(0.0, 10.0, 0.0, FLING), Duration::ZERO);
    }

    /// A row's fling ends between two cards, then aligns to the nearest card in `STEP` (the
    /// target is that card all the time).
    #[test]
    fn row_fling_then_align() {
        let t0 = Instant::now();
        let mut a = ScrollAnim::at(1.0);
        let fd = Duration::from_millis(900);
        a.fling(3.3, fd, 3.0, D, t0);
        assert_eq!(a.target(), 3.0);
        assert!(!a.follow(3.0), "the model's target: no jump");
        assert_eq!(a.pos(ms(t0, 900)), 3.3);
        let mid = a.pos(ms(t0, 1000));
        assert!(mid < 3.3 && mid > 3.0, "{mid}");
        assert_eq!(a.pos(ms(t0, 1100)), 3.0);
        assert!(a.flinging());
        assert!(a.settle(ms(t0, 1099)));
        assert!(!a.settle(ms(t0, 1100)));
        assert_eq!(a.pos(ms(t0, 1200)), 3.0);
        // The log time counts from the release.
        a.fling(5.0, fd, 5.0, D, t0);
        assert_eq!(a.frame(ms(t0, 50)).unwrap().ms, 50);
    }

    /// A drag holds the row between two cards (the target stays the model's card); the release
    /// aligns from there.
    #[test]
    fn hold_then_snap() {
        let t0 = Instant::now();
        let mut a = ScrollAnim::at(2.0);
        a.hold(2.4, 2.0);
        assert_eq!((a.pos(t0), a.target(), a.running()), (2.4, 2.0, false));
        a.scroll_to(2.0, D, t0);
        assert_eq!(a.pos(t0), 2.4, "same target: still held");
        assert!(!a.settle(t0));
        assert_eq!(a.pos(t0), 2.4, "settle keeps a hold");
        a.snap(D, t0);
        assert!(a.running());
        assert_eq!(a.pos(t0), 2.4);
        assert_eq!(a.pos(ms(t0, 200)), 2.0);
        assert!(!a.settle(ms(t0, 200)));
        // Stopped where it is: a jump there.
        a.fling(9.0, FLING, 9.0, D, t0);
        let p = a.pos(ms(t0, 100));
        a.jump(p);
        assert_eq!((a.pos(ms(t0, 500)), a.running()), (p, false));
    }

    fn v(x: f32, y: f32) -> Vec2 {
        Vec2::new(x, y)
    }

    /// The 6 px threshold: 4 px is still a press (a click), 10 px is a drag. The larger move
    /// gives the direction: up and down the page (or the episode list), sideways the row under
    /// the press; sideways off the rows nothing (REQ-UX-069 (4), (7)).
    #[test]
    fn gesture_threshold_and_direction() {
        let t0 = Instant::now();
        let on_row = Under { page: true, row: Some(2), ep: false };
        let mut g = Gesture::press(v(100.0, 300.0), on_row, t0);
        assert_eq!(g.to(v(100.0, 296.0), ms(t0, 10)), None);
        assert_eq!(g.to(v(100.0 + DRAG_START, 300.0), ms(t0, 20)), None, "exactly 6 px: not yet");
        assert_eq!(g.on, None);
        assert_eq!(g.to(v(100.0, 290.0), ms(t0, 30)), Some(Some(Scroller::Page)));
        assert_eq!(g.offset(), 10.0, "up 10: the page 10 down");
        assert_eq!(g.to(v(140.0, 250.0), ms(t0, 40)), None, "decided once");
        assert_eq!(g.offset(), 50.0);
        // Diagonal, 100 sideways and 20 down, on a row: the row only.
        let mut g = Gesture::press(v(500.0, 300.0), on_row, t0);
        assert_eq!(g.to(v(400.0, 320.0), ms(t0, 10)), Some(Some(Scroller::Row(2))));
        assert_eq!(g.offset(), 100.0, "left 100: the row on to later cards");
        // Sideways off the rows: a drag of nothing.
        let mut g = Gesture::press(v(500.0, 100.0), Under { page: true, ..Under::default() }, t0);
        assert_eq!(g.to(v(450.0, 100.0), ms(t0, 10)), Some(None));
        // The episode list: up and down only.
        let ep = Under { ep: true, ..Under::default() };
        let mut g = Gesture::press(v(500.0, 400.0), ep, t0);
        assert_eq!(g.to(v(500.0, 380.0), ms(t0, 10)), Some(Some(Scroller::Ep)));
        let mut g = Gesture::press(v(500.0, 400.0), ep, t0);
        assert_eq!(g.to(v(480.0, 400.0), ms(t0, 10)), Some(None));
        // A touchpad scrolls from its first move.
        let mut g = Gesture::pan(Under { page: true, ..Under::default() }, t0);
        assert_eq!(g.to(v(0.0, -1.0), ms(t0, 10)), Some(Some(Scroller::Page)));
        assert_eq!(g.offset(), 1.0, "egui's minus: the page down");
    }

    /// The release speed is the average over the 100 ms before the release (REQ-UX-069 (1),
    /// (2)): 300 px in 300 ms, then 200 ms still: 0, below `MIN_SPEED`. 300 px in 100 ms: fast.
    #[test]
    fn release_speed() {
        let t0 = Instant::now();
        let u = Under { page: true, ..Under::default() };
        let mut g = Gesture::press(v(500.0, 600.0), u, t0);
        for k in 1..=30u64 {
            g.to(v(500.0, 600.0 - 10.0 * k as f32), ms(t0, 10 * k));
        }
        assert_eq!(g.offset(), 300.0);
        assert_eq!(g.speed(ms(t0, 500), SPEED_WINDOW), 0.0);
        assert!((g.speed(ms(t0, 300), SPEED_WINDOW) - 1000.0).abs() < 1.0);
        let mut g = Gesture::press(v(500.0, 600.0), u, t0);
        for k in 1..=10u64 {
            g.to(v(500.0, 600.0 - 30.0 * k as f32), ms(t0, 10 * k));
        }
        let s = g.speed(ms(t0, 100), SPEED_WINDOW);
        assert!((s - 3000.0).abs() < 1.0, "{s}");
        // Younger than the window: since the press.
        let s = g.speed(ms(t0, 60), SPEED_WINDOW);
        assert!((s - 5000.0).abs() < 1.0, "{s}");
        assert!(MIN_SPEED > 0.0 && g.speed(t0, SPEED_WINDOW) == 0.0);
    }

    /// What is under a press: the home page area and its rows, or the episode list.
    #[test]
    fn under_pointer() {
        let area = Rect::from_min_max(Pos2::new(0.0, 80.0), Pos2::new(1280.0, 720.0));
        let f = Flick { area: Some(area), rows: vec![(3, Rect::from_min_max(Pos2::new(0.0, 300.0), Pos2::new(1280.0, 435.0)))], ep: Some(Rect::from_min_max(Pos2::new(100.0, 400.0), Pos2::new(900.0, 700.0))), ..Flick::default() };
        assert_eq!(f.under(Pos2::new(10.0, 350.0), true, false), Under { page: true, row: Some(3), ep: false });
        assert_eq!(f.under(Pos2::new(10.0, 200.0), true, false), Under { page: true, row: None, ep: false });
        assert!(!f.under(Pos2::new(10.0, 40.0), true, false).any(), "the top bar");
        assert!(!f.under(Pos2::new(10.0, 350.0), false, false).any(), "the search page");
        assert_eq!(f.under(Pos2::new(200.0, 500.0), true, true), Under { ep: true, ..Under::default() });
        assert!(!f.under(Pos2::new(10.0, 350.0), true, true).any(), "details: off the list");
    }

    #[test]
    fn log_format() {
        let f = Frame { pos: 1.5, target: 3.0, ms: 17 };
        assert_eq!(log_line("row=2", f, 10.0), "[ui] scroll row=2 pos=15.0 target=30.0 ms=17");
    }
}
