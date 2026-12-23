//! The transition of the details page (REQ-UX-088, UX-DETAIL-ANIM): it grows from the card on
//! open and shrinks back to it, fading, on close. State, curves, the rectangle and the log line
//! only; `browse_details::draw_details` draws with it and `Model::back` starts the close. The
//! numbers and their reasons are in `docs/design/UX-DETAIL-ANIM.md`.

use eframe::egui::{Pos2, Rect};
use std::time::Instant;

/// Open: the main animation (300 ms, `cubic-bezier(0.25, 0.1, 0.35, 1)`).
pub const OPEN_MS: f32 = 300.0;
pub const OPEN_CURVE: Bezier = Bezier(0.25, 0.1, 0.35, 1.0);
/// Close: the main animation (510 ms, `cubic-bezier(0.55, 0, 1, 0.45)`).
pub const CLOSE_MS: f32 = 510.0;
pub const CLOSE_CURVE: Bezier = Bezier(0.55, 0.0, 1.0, 0.45);
/// Close: the page fades out linearly, 250 ms, from the middle of the shrink.
pub const FADE_FROM_MS: f32 = 130.0;
pub const FADE_MS: f32 = 250.0;
/// Open: the dark layer comes in, linear (the web page has no value: designer's choice).
pub const SCRIM_IN_MS: f32 = 200.0;
/// Without a card (REQ-UX-088 (4)): the scale of the page at the start of an open and the end of
/// a close, about the centre of the page.
pub const CENTRE_OPEN: f32 = 0.47;
pub const CENTRE_CLOSE: f32 = 0.31;

/// Disney+ (REQ-UX-088 (6)): the page only fades in, 200 ms, `ease-in-out`, at its place; it closes
/// at once.
pub const FADE_IN_MS: f32 = 200.0;
pub const FADE_IN_CURVE: Bezier = Bezier(0.42, 0.0, 0.58, 1.0);

/// `cubic-bezier(x1, y1, x2, y2)` of CSS: time `x` in 0..1 to progress.
#[derive(Clone, Copy, Debug)]
pub struct Bezier(pub f32, pub f32, pub f32, pub f32);

impl Bezier {
    pub fn ease(self, x: f32) -> f32 {
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }
        let at = |t: f32, a: f32, b: f32| {
            let u = 1.0 - t;
            3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
        };
        // The curve's time is monotonic in `t`: bisection.
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..32 {
            let mid = (lo + hi) / 2.0;
            if at(mid, self.0, self.2) < x {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        at((lo + hi) / 2.0, self.1, self.3)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Open,
    Close,
}

impl Dir {
    fn name(self) -> &'static str {
        match self {
            Dir::Open => "open",
            Dir::Close => "close",
        }
    }
}

/// The card the page opens from and closes to: the open card (or the tile) and the tile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hint {
    pub from: Rect,
    pub to: Rect,
}

/// One frame of a run: where the page is, how visible, how dark the layer under it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub rect: Rect,
    pub alpha: f32,
    pub scrim: f32,
}

#[derive(Clone, Debug)]
struct Run {
    dir: Dir,
    /// A fade-in at the page's place, not the growth from a card (Disney+).
    fade: bool,
    /// Set at the first frame, so that frame is at 0 ms.
    start: Option<Instant>,
    /// Rectangle at the start (none: the page's own, or the centre scale for an open).
    from: Option<Rect>,
    /// Rectangle at the end of a close (none: the centre scale).
    to: Option<Rect>,
    scrim0: f32,
}

#[derive(Default)]
pub struct Anim {
    /// Off in the unit tests of the model: a page opens and closes at once.
    enabled: bool,
    log: bool,
    /// Set by the app each frame the home page shows: the card under the details page.
    hint: Option<Hint>,
    /// One per open details page, as `Model::stack`.
    origins: Vec<Option<Hint>>,
    run: Option<Run>,
    last: Option<Frame>,
    closed: bool,
    stepped: bool,
}

/// `r` scaled by `s` about its centre.
pub fn centred(r: Rect, s: f32) -> Rect {
    Rect::from_center_size(r.center(), r.size() * s)
}

fn lerp_rect(a: Rect, b: Rect, p: f32) -> Rect {
    let l = |x: f32, y: f32| x + (y - x) * p;
    Rect::from_min_max(Pos2::new(l(a.min.x, b.min.x), l(a.min.y, b.min.y)), Pos2::new(l(a.max.x, b.max.x), l(a.max.y, b.max.y)))
}

/// Page opacity `ms` after the start of a close.
pub fn fade(ms: f32) -> f32 {
    1.0 - ((ms - FADE_FROM_MS) / FADE_MS).clamp(0.0, 1.0)
}

/// Dark layer `ms` after the start of an open.
pub fn scrim_in(ms: f32) -> f32 {
    (ms / SCRIM_IN_MS).clamp(0.0, 1.0)
}

impl Anim {
    pub fn enable(&mut self, log: bool) {
        self.enabled = true;
        self.log = log;
    }

    /// The card under the page, from the home page of this frame (none: no card, a search
    /// result, a page over a page).
    pub fn set_hint(&mut self, hint: Option<Hint>) {
        self.hint = hint;
    }

    /// A page is opened (`Model::open_details`); `over`: over another details page.
    pub fn begin_open(&mut self, over: bool, fade: bool) {
        if !self.enabled {
            return;
        }
        if !over {
            self.origins.clear();
        }
        let from = self.hint.take();
        self.origins.push(from);
        self.last = None;
        self.closed = false;
        self.run = Some(Run { dir: Dir::Open, fade, start: None, from: from.map(|h| h.from), to: None, scrim0: 1.0 });
    }

    /// Esc, the close button, a click outside, or the back button. Returns whether the page stays
    /// for the close animation (the caller then does not pop it); the animation ends in
    /// `frame_end`.
    pub fn begin_close(&mut self, fade: bool) -> bool {
        if !self.enabled {
            return false;
        }
        // Disney+: no close animation, also not in its fade-in.
        if fade {
            self.run = None;
            self.last = None;
            return false;
        }
        if self.closed || self.run.as_ref().is_some_and(|r| r.dir == Dir::Close) {
            return true;
        }
        // From where the open stands (a page that stands still: from its own place).
        let open = self.run.is_some();
        let from = self.last.filter(|_| open).map(|f| f.rect);
        let scrim0 = self.last.filter(|_| open).map_or(1.0, |f| f.scrim);
        let hint = self.origins.last().copied().flatten();
        self.run = Some(Run { dir: Dir::Close, fade: false, start: None, from, to: hint.map(|h| h.to), scrim0 });
        true
    }

    /// A run is going: the page takes no click and no key but Esc.
    pub fn busy(&self) -> bool {
        self.run.is_some() || self.closed
    }

    /// The run of the frame: the page at `panel` (its place at rest). Logs one line when
    /// `NFVIEW_UI_LAYOUT=1`. None: no run, draw the page as it is.
    pub fn step(&mut self, now: Instant, panel: Rect) -> Option<Frame> {
        let run = self.run.as_mut()?;
        let start = *run.start.get_or_insert(now);
        let (dur, curve) = match run.dir {
            Dir::Open if run.fade => (FADE_IN_MS, FADE_IN_CURVE),
            Dir::Open => (OPEN_MS, OPEN_CURVE),
            Dir::Close => (CLOSE_MS, CLOSE_CURVE),
        };
        let ms = (now.saturating_duration_since(start).as_secs_f32() * 1e3).min(dur);
        let p = curve.ease(ms / dur);
        let (a, b, alpha, scrim) = match run.dir {
            Dir::Open if run.fade => (panel, panel, p, p),
            Dir::Open => (run.from.unwrap_or_else(|| centred(panel, CENTRE_OPEN)), panel, 1.0, scrim_in(ms)),
            Dir::Close => {
                let a = run.from.unwrap_or(panel);
                let b = run.to.unwrap_or_else(|| centred(panel, CENTRE_CLOSE));
                let f = fade(ms);
                (a, b, f, run.scrim0 * f)
            }
        };
        let frame = Frame { rect: lerp_rect(a, b, p), alpha, scrim };
        if self.log {
            let r = frame.rect;
            eprintln!("[ui] detail anim dir={} ms={ms:.0} x={:.1} y={:.1} w={:.1} h={:.1} alpha={:.2}", run.dir.name(), r.min.x, r.min.y, r.width(), r.height(), frame.alpha);
        }
        self.last = Some(frame);
        self.stepped = true;
        if ms >= dur {
            self.closed = run.dir == Dir::Close;
            self.run = None;
        }
        Some(frame)
    }

    /// The end of a frame of the app. Returns whether the page is to be popped now: a close
    /// that has run to its end, or one that was not drawn (the page was under another screen).
    pub fn frame_end(&mut self) -> bool {
        let drawn = std::mem::take(&mut self.stepped);
        // A run that started and was not drawn in this frame (the page is under another screen)
        // ends, so the page does not wait for frames that never come. One that has not started
        // waits for its first frame.
        let lost = !drawn && self.run.as_ref().is_some_and(|r| r.start.is_some());
        let pop = self.closed || (lost && self.run.as_ref().is_some_and(|r| r.dir == Dir::Close));
        if lost {
            self.run = None;
        }
        if pop {
            self.closed = false;
            self.run = None;
            self.last = None;
        }
        pop
    }

    /// A details page is popped (`Model::back_now`): its card is forgotten.
    pub fn pop_origin(&mut self) {
        self.origins.pop();
    }

    /// The pages are gone without a close (a profile switch, a play): forget the cards.
    pub fn reset(&mut self) {
        self.origins.clear();
        self.run = None;
        self.last = None;
        self.closed = false;
    }

    /// The last frame, for tests.
    pub fn last(&self) -> Option<Frame> {
        self.last
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Vec2;
    use std::time::Duration;

    fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h))
    }

    fn panel() -> Rect {
        r(527.0, 32.0, 865.0, 1000.0)
    }

    fn hint() -> Hint {
        Hint { from: r(100.0, 200.0, 405.0, 228.0), to: r(120.0, 230.0, 268.0, 151.0) }
    }

    fn on() -> Anim {
        let mut a = Anim::default();
        a.enable(false);
        a
    }

    fn at(t0: Instant, ms: u64) -> Instant {
        t0 + Duration::from_millis(ms)
    }

    #[test]
    fn curves_match_css_values() {
        // Ends, and a point computed from the cubic: (0.25,0.1,0.35,1) at x=0.5.
        for c in [OPEN_CURVE, CLOSE_CURVE] {
            assert!(c.ease(0.0).abs() < 1e-4);
            assert!((c.ease(1.0) - 1.0).abs() < 1e-4);
        }
        // Against the parametric curve, sampled: the point (x, y) of the CSS definition.
        for c in [OPEN_CURVE, CLOSE_CURVE] {
            let pt = |t: f32| {
                let u = 1.0 - t;
                let b = |p1: f32, p2: f32| 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t;
                (b(c.0, c.2), b(c.1, c.3))
            };
            for i in 1..200 {
                let (x, y) = pt(i as f32 / 200.0);
                assert!((c.ease(x) - y).abs() < 1e-3, "x={x}: {} vs {y}", c.ease(x));
            }
        }
        // The shapes: the open is fast at first, the close slow.
        assert!(OPEN_CURVE.ease(0.5) > 0.7);
        assert!(CLOSE_CURVE.ease(0.5) < 0.25);
        // Monotonic.
        for c in [OPEN_CURVE, CLOSE_CURVE] {
            let mut last = 0.0;
            for i in 0..=100 {
                let y = c.ease(i as f32 / 100.0);
                assert!(y >= last - 1e-4);
                last = y;
            }
        }
    }

    #[test]
    fn fade_is_linear_from_the_middle() {
        assert_eq!(fade(0.0), 1.0);
        assert_eq!(fade(FADE_FROM_MS), 1.0);
        assert!((fade(FADE_FROM_MS + FADE_MS / 2.0) - 0.5).abs() < 1e-5);
        assert_eq!(fade(CLOSE_MS), 0.0);
    }

    #[test]
    fn open_starts_at_the_card_and_ends_at_the_page() {
        let mut a = on();
        let t0 = Instant::now();
        a.set_hint(Some(hint()));
        a.begin_open(false, false);
        let f0 = a.step(t0, panel()).unwrap();
        assert_eq!(f0.rect, hint().from, "the first frame is at 0 ms: the card");
        assert_eq!(f0.alpha, 1.0);
        let mut w = f0.rect.width();
        for ms in (16..300).step_by(16) {
            let f = a.step(at(t0, ms), panel()).unwrap();
            assert!(f.rect.width() >= w, "width only grows");
            assert_eq!(f.alpha, 1.0);
            w = f.rect.width();
        }
        let last = a.step(at(t0, 316), panel()).unwrap();
        assert_eq!(last.rect, panel());
        assert!(a.step(at(t0, 332), panel()).is_none(), "the run is over");
        assert!(!a.busy());
    }

    #[test]
    fn open_progress_follows_the_curve() {
        let mut a = on();
        let t0 = Instant::now();
        a.set_hint(Some(hint()));
        a.begin_open(false, false);
        a.step(t0, panel());
        let f = a.step(at(t0, 150), panel()).unwrap();
        let (w0, w1) = (hint().from.width(), panel().width());
        let got = (f.rect.width() - w0) / (w1 - w0);
        assert!((got - OPEN_CURVE.ease(0.5)).abs() < 0.01);
    }

    #[test]
    fn open_without_a_card_scales_about_the_centre() {
        let mut a = on();
        let t0 = Instant::now();
        a.begin_open(false, false);
        let c = panel().center();
        for ms in [0, 100, 200, 300] {
            let f = a.step(at(t0, ms), panel()).unwrap();
            assert!((f.rect.center() - c).length() < 0.01);
        }
        a.begin_open(false, false);
        let f = a.step(at(t0, 0), panel()).unwrap();
        assert!((f.rect.width() / panel().width() - CENTRE_OPEN).abs() < 1e-4);
    }

    #[test]
    fn close_runs_back_to_the_tile_and_fades() {
        let mut a = on();
        let t0 = Instant::now();
        a.set_hint(Some(hint()));
        a.begin_open(false, false);
        a.step(at(t0, 0), panel());
        a.step(at(t0, 300), panel());
        assert!(a.step(at(t0, 316), panel()).is_none());
        assert!(a.begin_close(false));
        assert!(a.busy());
        let f0 = a.step(at(t0, 1000), panel()).unwrap();
        assert_eq!(f0.rect, panel());
        assert_eq!(f0.alpha, 1.0);
        let mut last = f0;
        for ms in (16..510).step_by(16) {
            last = a.step(at(t0, 1000 + ms), panel()).unwrap();
            assert!(last.alpha <= 1.0 && last.alpha >= 0.0);
        }
        assert!(last.alpha < 1.0);
        let end = a.step(at(t0, 1000 + 520), panel()).unwrap();
        assert_eq!(end.rect, hint().to);
        assert_eq!(end.alpha, 0.0);
        assert!(a.frame_end(), "the page is popped after the last frame");
        assert!(!a.busy());
    }

    #[test]
    fn esc_in_an_open_closes_from_where_it_stands() {
        let mut a = on();
        let t0 = Instant::now();
        a.set_hint(Some(hint()));
        a.begin_open(false, false);
        a.step(at(t0, 0), panel());
        let mid = a.step(at(t0, 150), panel()).unwrap();
        assert!(a.begin_close(false));
        let f = a.step(at(t0, 166), panel()).unwrap();
        assert_eq!(f.rect, mid.rect, "the first close frame is the last open one");
        // A second Esc does not restart it.
        assert!(a.begin_close(false));
        let g = a.step(at(t0, 182), panel()).unwrap();
        assert!(g.rect != f.rect);
    }

    #[test]
    fn disney_fades_in_at_the_page_and_closes_at_once() {
        let mut a = on();
        let t0 = Instant::now();
        a.set_hint(Some(hint()));
        a.begin_open(false, true);
        let mut alpha = -1.0;
        let mut last = None;
        for ms in (0..=200).step_by(16) {
            let f = a.step(at(t0, ms), panel()).unwrap();
            assert_eq!(f.rect, panel(), "no growth, no move");
            assert!(f.alpha >= alpha, "alpha only grows");
            alpha = f.alpha;
            last = Some(f);
        }
        assert_eq!(a.step(at(t0, 208), panel()).unwrap().alpha, 1.0);
        let _ = last;
        assert!(a.step(at(t0, 224), panel()).is_none());
        // Close: no animation.
        assert!(!a.begin_close(true));
        assert!(!a.busy());
    }

    #[test]
    fn esc_in_a_disney_fade_closes_at_once() {
        let mut a = on();
        let t0 = Instant::now();
        a.begin_open(false, true);
        let f = a.step(at(t0, 0), panel()).unwrap();
        assert_eq!(f.alpha, 0.0);
        a.step(at(t0, 80), panel());
        assert!(!a.begin_close(true), "the caller pops the page now");
        assert!(a.step(at(t0, 96), panel()).is_none(), "no dir=close line");
        assert!(!a.frame_end());
    }

    #[test]
    fn disabled_does_nothing() {
        let mut a = Anim::default();
        a.begin_open(false, false);
        assert!(!a.begin_close(false));
        assert!(a.step(Instant::now(), panel()).is_none());
        assert!(!a.busy());
    }

    #[test]
    fn a_close_that_is_not_drawn_ends_at_once() {
        let mut a = on();
        a.begin_open(false, false);
        assert!(!a.frame_end(), "an open that has not started waits");
        assert!(a.begin_close(false));
        assert!(!a.frame_end(), "a close that has not started waits for its frame");
        let t0 = Instant::now();
        a.step(t0, panel());
        assert!(!a.frame_end());
        assert!(a.frame_end(), "a started close that no frame drew: pop now");
        assert!(!a.busy());
    }
}
