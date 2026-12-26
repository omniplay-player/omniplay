//! The seek hint (UX-SEEK-FEEDBACK, REQ-UX-103 to 105, `docs/design/UX-SEEK-FEEDBACK.md`): a
//! square on the right (forward) or left (back) of the video that says how far a seek went. One
//! for all services.
//!
//! - It is made from the seeks that were sent (`Player::seek_to`): the position before and after,
//!   not the step that was asked for. A refused seek (an ad) does not come here.
//! - The 10 s steps add up while the hint shows; the other seeks show their own distance.
//! - `NFVIEW_UI_LAYOUT=1`: `[ui] seekfx rect=<x>,<y>,<w>x<h> text=<text>` when it appears and when
//!   its text changes.

use crate::player_bar::fmt_time;
use crate::theme::player::{BAR_TEXT, NOTICE_BG, RADIUS_NOTICE};
use eframe::egui::{self, FontId, Pos2, Rect, Stroke, Vec2};
use std::time::{Duration, Instant};

/// Side of the square and its margin, for a video area `REF_H` high; both grow with the height.
const SIDE: f32 = 60.0;
const SIDE_MAX: f32 = 120.0;
const REF_H: f32 = 513.0;
/// One seek: fully opaque, then the fade.
const HOLD: Duration = Duration::from_millis(40);
const FADE: Duration = Duration::from_millis(600);
/// A seek the same way while the hint shows: both parts.
const AGAIN: Duration = Duration::from_millis(640);
/// Repaint step of the fade.
const FRAME: Duration = Duration::from_millis(16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The 10 s steps: they add up.
    Step,
    /// To a place in the title: its own distance.
    Jump,
}

/// What a seek is, from its `via=` name. None: no hint (progress bar, skip buttons, replay).
fn kind(via: &str) -> Option<Kind> {
    match via {
        "left" | "right" | "J" | "L" | "back10" | "fwd10" => Some(Kind::Step),
        "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "Home" | "End" | "timestamp" => Some(Kind::Jump),
        _ => None,
    }
}

/// Whole seconds of `d`. By way of milliseconds, so 3.4999999 (a float of 3.5) gives 4.
fn whole(d: f64) -> i64 {
    ((d * 1000.0).round() / 1000.0).round() as i64
}

/// "+10 秒", "−10 秒"; from 60 s the format of the progress bar: "+1:20", "−1:02:03".
fn text(secs: f64) -> String {
    let s = whole(secs);
    let sign = if s < 0 { '−' } else { '+' };
    match s.unsigned_abs() {
        n if n < 60 => format!("{sign}{n} 秒"),
        n => format!("{sign}{}", fmt_time(n as f64)),
    }
}

/// The square in the video area.
fn rect(area: Rect, forward: bool) -> Rect {
    let side = (area.height() * SIDE / REF_H).round().clamp(SIDE, SIDE_MAX);
    let x = if forward { area.right() - side * 2.0 } else { area.left() + side };
    Rect::from_min_size(Pos2::new(x, (area.center().y - side / 2.0).round()), Vec2::splat(side))
}

#[derive(Clone, Debug)]
struct Hint {
    kind: Kind,
    /// Signed distance.
    secs: f64,
    /// The last seek.
    at: Instant,
    hold: Duration,
    fade: Duration,
    /// Drawn since `at`: the first draw is always fully opaque.
    drawn: bool,
}

impl Hint {
    fn alpha(&self, now: Instant) -> f32 {
        if !self.drawn {
            return 1.0;
        }
        let faded = now.saturating_duration_since(self.at).saturating_sub(self.hold);
        (1.0 - faded.as_secs_f32() / self.fade.as_secs_f32()).max(0.0)
    }
}

/// The hint of one player.
#[derive(Clone, Debug, Default)]
pub struct SeekFx {
    hint: Option<Hint>,
    /// The last log line, while the hint shows.
    line: String,
}

impl SeekFx {
    /// A seek was sent: asked for `asked`, and the position went `from` → `to` (None: no
    /// position). Seeks that did not move, or moved the other way (the engine stops short of
    /// the end), change nothing.
    pub fn seeked(&mut self, via: &str, asked: f64, from: Option<f64>, to: Option<f64>, now: Instant) {
        let (Some(kind), Some(from), Some(to)) = (kind(via), from, to) else { return };
        let d = to - from;
        if whole(d) == 0 || (asked - from) * d <= 0.0 {
            return;
        }
        let old = self.hint.take().filter(|h| h.alpha(now) > 0.0 && (h.secs > 0.0) == (d > 0.0));
        let (hold, fade) = if old.is_some() { (AGAIN, AGAIN) } else { (HOLD, FADE) };
        let sum = old.filter(|h| h.kind == Kind::Step && kind == Kind::Step).map_or(0.0, |h| h.secs);
        self.hint = Some(Hint { kind, secs: sum + d, at: now, hold, fade, drawn: false });
    }

    /// What to draw at `now`: the distance and the opacity. None: nothing (any more).
    fn step(&mut self, now: Instant) -> Option<(f64, f32)> {
        if let Some(h) = &mut self.hint {
            let alpha = h.alpha(now);
            h.drawn = true;
            if alpha > 0.0 {
                return Some((h.secs, alpha));
            }
        }
        self.hint = None;
        self.line.clear();
        None
    }

    /// Draw the hint on the video in `area`. Gives the time until the next change. `log`:
    /// `NFVIEW_UI_LAYOUT=1`.
    pub fn draw(&mut self, ui: &egui::Ui, area: Rect, now: Instant, log: bool) -> Option<Duration> {
        let (secs, alpha) = self.step(now)?;
        let (r, s) = (rect(area, secs > 0.0), text(secs));
        let line = format!("[ui] seekfx rect={:.0},{:.0},{:.0}x{:.0} text={s}", r.min.x, r.min.y, r.width(), r.height());
        if line != self.line {
            if log {
                eprintln!("{line}");
            }
            self.line = line;
        }
        let mut p = ui.painter().clone();
        p.multiply_opacity(alpha);
        paint(&p, r, secs > 0.0, s);
        let h = self.hint.as_ref()?;
        Some((h.at + h.hold).saturating_duration_since(now).max(FRAME))
    }
}

/// The box, 2 chevrons that point the way of the seek, and the text below them.
fn paint(p: &egui::Painter, r: Rect, forward: bool, text: String) {
    let side = r.width();
    p.rect_filled(r, RADIUS_NOTICE, NOTICE_BG);
    let half = side * 0.13;
    let dir = if forward { 1.0 } else { -1.0 };
    let stroke = Stroke::new(side * 0.05, BAR_TEXT);
    for dx in [-0.09, 0.09] {
        let c = Pos2::new(r.center().x + side * dx, r.top() + side * 0.36);
        let back = c.x - dir * half / 2.0;
        p.line(vec![Pos2::new(back, c.y - half), Pos2::new(c.x + dir * half / 2.0, c.y), Pos2::new(back, c.y + half)], stroke);
    }
    let font = |size| FontId::proportional(size);
    let size = side * 0.23;
    let mut galley = p.layout_no_wrap(text.clone(), font(size), BAR_TEXT);
    let max = side * 0.9;
    if galley.size().x > max {
        galley = p.layout_no_wrap(text, font(size * max / galley.size().x), BAR_TEXT);
    }
    p.galley(Pos2::new(r.center().x, r.top() + side * 0.74) - galley.size() / 2.0, galley, BAR_TEXT);
}

#[cfg(test)]
impl SeekFx {
    /// The text of the last draw, while the hint shows.
    pub(crate) fn shown(&self) -> Option<&str> {
        self.hint.as_ref().and(self.line.split_once(" text=")).map(|(_, t)| t)
    }

    pub(crate) fn line(&self) -> &str {
        &self.line
    }

    /// As if `ms` more had passed.
    pub(crate) fn age(&mut self, ms: u64) {
        if let Some(h) = &mut self.hint {
            h.at -= Duration::from_millis(ms);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SeekFx` with a clock and a title of 100 s that plays to 99.5 s at most.
    struct Clock(SeekFx, Instant, f64);

    impl Clock {
        fn new(pos: f64) -> Self {
            Clock(SeekFx::default(), Instant::now(), pos)
        }

        fn t(&self, ms: u64) -> Instant {
            self.1 + Duration::from_millis(ms)
        }

        fn seek(&mut self, ms: u64, via: &str, asked: f64) {
            let (now, from) = (self.t(ms), self.2);
            self.2 = asked.clamp(0.0, 99.5);
            self.0.seeked(via, asked, Some(from), Some(self.2), now);
        }

        fn step(&mut self, ms: u64, d: f64) {
            self.seek(ms, if d > 0.0 { "right" } else { "left" }, self.2 + d);
        }

        fn at(&mut self, ms: u64) -> Option<(String, f32)> {
            let now = self.t(ms);
            self.0.step(now).map(|(s, a)| (text(s), a))
        }

        fn text(&mut self, ms: u64) -> Option<String> {
            self.at(ms).map(|s| s.0)
        }
    }

    #[test]
    fn texts() {
        for (secs, want) in [
            (10.0, "+10 秒"),
            (-10.0, "−10 秒"),
            // Milliseconds decide: this is 3500 ms.
            (3.499_999_9, "+4 秒"),
            (3.499, "+3 秒"),
            (59.4, "+59 秒"),
            (59.6, "+1:00"),
            (-60.0, "−1:00"),
            (80.0, "+1:20"),
            (-3723.0, "−1:02:03"),
        ] {
            assert_eq!(text(secs), want, "{secs}");
        }
    }

    /// REQ-UX-103 (1), in the 800×513 window of the observation, and in other sizes.
    #[test]
    fn right_and_left_mirror_each_other() {
        for (size, side) in [((800.0, 513.0), 60.0), ((1280.0, 720.0), 84.0), ((1920.0, 1080.0), 120.0), ((640.0, 360.0), 60.0)] {
            let area = Rect::from_min_size(Pos2::new(24.0, 8.0), Vec2::from(size));
            let (f, b) = (rect(area, true), rect(area, false));
            assert_eq!((f.size(), b.size()), (Vec2::splat(side), Vec2::splat(side)));
            assert_eq!(area.right() - f.right(), b.left() - area.left());
            assert!(f.left() > area.center().x && b.right() < area.center().x);
            assert!((f.center().y - area.center().y).abs() < 1.0 && f.top() == b.top());
        }
    }

    /// REQ-UX-103 (3): opaque at the first draw, also a late one; then less and less; gone at 700 ms.
    #[test]
    fn one_seek_fades() {
        let mut c = Clock::new(20.0);
        c.step(0, 10.0);
        assert_eq!(c.at(16), Some(("+10 秒".into(), 1.0)));
        let mut last = 1.0;
        for ms in (64..640).step_by(16) {
            let a = c.at(ms).unwrap().1;
            assert!(a < last && a > 0.0, "{ms}: {a}");
            last = a;
        }
        assert_eq!(c.at(700), None);

        let mut c = Clock::new(20.0);
        c.step(0, 10.0);
        assert_eq!(c.at(300).unwrap().1, 1.0, "first draw");
        assert!(c.at(316).unwrap().1 < 0.6);
    }

    /// REQ-UX-104 (1), (4).
    #[test]
    fn three_seeks_add_up_and_stay() {
        let mut c = Clock::new(20.0);
        for (i, want) in ["+10 秒", "+20 秒", "+30 秒"].into_iter().enumerate() {
            c.step(i as u64 * 150, 10.0);
            assert_eq!(c.at(i as u64 * 150), Some((want.into(), 1.0)));
        }
        assert_eq!(c.at(300 + 600).unwrap().1, 1.0);
        assert!(c.at(300 + 900).unwrap().1 < 1.0);
        assert_eq!(c.at(300 + 1280), None);
        c.step(2000, 10.0);
        assert_eq!(c.text(2000).unwrap(), "+10 秒", "starts again");
    }

    #[test]
    fn steps_past_a_minute_use_the_time_format() {
        let mut c = Clock::new(0.0);
        for i in 0..6 {
            c.step(i * 100, 10.0);
        }
        assert_eq!(c.text(500).unwrap(), "+1:00");
    }

    /// REQ-UX-104 (2).
    #[test]
    fn the_other_way_starts_again() {
        let mut c = Clock::new(20.0);
        c.step(0, 10.0);
        c.step(50, 10.0);
        c.step(150, -10.0);
        assert_eq!(c.at(150), Some(("−10 秒".into(), 1.0)));
    }

    /// REQ-UX-104 (3): what the seek really did, at both ends.
    #[test]
    fn ends_of_the_title() {
        let mut c = Clock::new(96.0);
        c.step(0, 10.0);
        assert_eq!(c.text(0).unwrap(), "+4 秒");
        c.step(100, 10.0);
        assert_eq!(c.text(100).unwrap(), "+4 秒", "did not move: no change");
        // Past the point where the engine stops short: the seek goes back a little.
        let mut c = Clock::new(100.0);
        c.step(0, 10.0);
        c.seek(10, "End", 100.0);
        assert_eq!(c.at(10), None);
        let mut c = Clock::new(0.0);
        c.step(0, -10.0);
        assert_eq!(c.at(0), None);
        c.0.seeked("right", 10.0, None, Some(10.0), c.1);
        assert_eq!(c.at(0), None, "no position yet");
    }

    /// REQ-UX-105 (b): the distance of this seek, not added to the steps before or after.
    #[test]
    fn jumps_show_their_own_distance() {
        let mut c = Clock::new(10.0);
        c.step(0, 10.0);
        c.seek(100, "5", 50.0);
        assert_eq!(c.text(100).unwrap(), "+30 秒");
        c.seek(200, "timestamp", 55.0);
        assert_eq!(c.text(200).unwrap(), "+5 秒");
        c.step(300, 10.0);
        assert_eq!(c.text(300).unwrap(), "+10 秒");
        c.seek(400, "Home", 0.0);
        assert_eq!(c.text(400).unwrap(), "−1:05");
    }

    /// REQ-UX-105 (a) to (c): every seek key has a hint, the progress bar and the rest do not.
    #[test]
    fn which_seeks_show() {
        use crate::player_keys::{Act, KEYS};
        for b in &KEYS {
            let want = match b.act {
                Act::Skip(_) => Some(Kind::Step),
                Act::Tenth(_) | Act::End => Some(Kind::Jump),
                _ => None,
            };
            assert_eq!(kind(b.via), want, "{}", b.via);
        }
        for via in ["drag", "click", "replay", "skip-intro-Enter"] {
            assert_eq!(kind(via), None, "{via}");
        }
    }
}
