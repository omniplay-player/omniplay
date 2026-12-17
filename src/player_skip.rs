//! "跳過片頭" button (UX-SKIP, REQ-UX-030).
//!
//! - The browse window gives the intro of the playing title (`Player::set_intro`): the
//!   `intro_s` (start, end) of the movie or the episode, in seconds. None: no button (Netflix
//!   and Disney+ give none yet; `play` and the test commands give none).
//! - The button shows while the position is in `[start, end)`, at the bottom right above the
//!   control bar. A click or `Enter` seeks to `end` (`Player::seek_to`) and hides it. It also
//!   hides when the position leaves the intro (`end`: played past it, `seek`: sought out of it,
//!   `none`: no position, for example a play error).
//! - `Enter` skips only while the button shows. The audio and subtitle menu, the episode
//!   panel, the countdown and the still-watching prompt take `Enter` first; the button is not
//!   drawn while one of them is open. Otherwise `Enter` works as before (`Player::keys`).
//! - Neutral look only (REQ-UX-050): sizes and greys of `theme::player_skip`.
//! - `NFVIEW_UI_LAYOUT=1`: `[ui] t=<t> skip intro show=<pos>` and
//!   `[ui] t=<t> skip intro hide=<pos> reason=<end|skip|seek|none>`.

use crate::player_bar::bar_rect;
use crate::theme::player_skip::{ACCENT, BG, FONT, HOVER, MARGIN_BOTTOM, MARGIN_RIGHT, RADIUS, SIZE, STROKE, TEXT};
use crate::ui::Player;
use eframe::egui::{self, Align2, FontId, Id, Key, Modifiers, Order, Pos2, Rect, Sense, Stroke, StrokeKind};
use std::time::Instant;

/// Button label.
const LABEL: &str = "跳過片頭（Enter）";

/// `pos` is in the intro `[start, end)`. False with no intro or no position.
pub fn in_intro(intro: Option<(u32, u32)>, pos: Option<f64>) -> bool {
    match (intro, pos) {
        (Some((s, e)), Some(p)) => p >= f64::from(s) && p < f64::from(e),
        _ => false,
    }
}

/// A change of the button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipChange {
    Show,
    /// Hidden, and why: `end`, `seek` or `none` (`SkipState::update`).
    Hide(&'static str),
}

/// The button state of one play.
#[derive(Clone, Debug, Default)]
pub struct SkipState {
    intro: Option<(u32, u32)>,
    shown: bool,
    /// Skipped: stays hidden until the position leaves the intro (the seek may take a frame).
    skipped: bool,
}

impl SkipState {
    pub fn new(intro: Option<(u32, u32)>) -> Self {
        SkipState { intro, ..Default::default() }
    }

    pub fn shown(&self) -> bool {
        self.shown
    }

    /// The position of this pass (None: no position, or stopped on an error).
    pub fn update(&mut self, pos: Option<f64>) -> Option<SkipChange> {
        let inside = in_intro(self.intro, pos);
        if !inside {
            self.skipped = false;
        }
        let want = inside && !self.skipped;
        if want == self.shown {
            return None;
        }
        self.shown = want;
        if want {
            return Some(SkipChange::Show);
        }
        let why = match (self.intro, pos) {
            (_, None) => "none",
            (Some((_, e)), Some(p)) if p >= f64::from(e) => "end",
            _ => "seek",
        };
        Some(SkipChange::Hide(why))
    }

    /// Skip: hide the button and return the intro end to seek to. None while it is hidden.
    pub fn skip(&mut self) -> Option<u32> {
        if !self.shown {
            return None;
        }
        self.shown = false;
        self.skipped = true;
        self.intro.map(|(_, e)| e)
    }
}

/// `Enter` skips, and the button is drawn: it shows and no menu, panel, countdown or prompt
/// (`overlay`) is open.
pub fn enter_skips(shown: bool, overlay: bool) -> bool {
    shown && !overlay
}

impl Player {
    /// The intro of the playing title (`SkipState`). One log line.
    pub fn set_intro(&mut self, intro: Option<(u32, u32)>) {
        match intro {
            Some((s, e)) => eprintln!("[ui] skip intro: {s}-{e}s"),
            None => eprintln!("[ui] skip intro: (none)"),
        }
        self.skip = SkipState::new(intro);
    }

    /// Once per pass, before `keys`: show or hide the button, and take `Enter` while it shows.
    pub(crate) fn skip_pass(&mut self, now: Instant) {
        let pos = if self.view.error().is_some() { None } else { self.view.position() };
        if let Some(c) = self.skip.update(pos) {
            self.log_skip(c, pos, now);
        }
        if enter_skips(self.skip.shown(), self.skip_overlay()) && self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            self.last_move = now;
            self.skip_intro("Enter", now);
        }
    }

    /// A menu, the episode panel, the countdown or the prompt is open (`enter_skips`).
    fn skip_overlay(&self) -> bool {
        self.menu.is_some() || self.next.as_ref().is_some_and(|n| n.overlay_open())
    }

    fn skip_intro(&mut self, via: &str, now: Instant) {
        let pos = self.view.position();
        let Some(end) = self.skip.skip() else { return };
        self.log_skip(SkipChange::Hide("skip"), pos, now);
        self.seek_to(f64::from(end), &format!("skip-intro-{via}"));
    }

    fn log_skip(&self, c: SkipChange, pos: Option<f64>, now: Instant) {
        if !self.layout_log {
            return;
        }
        let p = pos.unwrap_or(0.0);
        match c {
            SkipChange::Show => eprintln!("[ui] t={:.3} skip intro show={p:.3}", self.secs(now)),
            SkipChange::Hide(r) => eprintln!("[ui] t={:.3} skip intro hide={p:.3} reason={r}", self.secs(now)),
        }
    }

    /// The button over the video, bottom right above the control bar (after the control bar).
    /// Not drawn while a menu, the panel, the countdown or the prompt is open.
    pub(crate) fn draw_skip(&mut self, area: Rect) {
        if !enter_skips(self.skip.shown(), self.skip_overlay()) {
            return;
        }
        let corner = Pos2::new(area.right() - MARGIN_RIGHT, bar_rect(area).top() - MARGIN_BOTTOM);
        let r = Rect::from_min_size(corner - SIZE, SIZE);
        let mut clicked = false;
        egui::Area::new(Id::unique("skip-intro")).order(Order::Foreground).fixed_pos(r.min).show(&self.ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(SIZE, Sense::click());
            let p = ui.painter();
            p.rect_filled(r, RADIUS, if resp.hovered() { HOVER } else { BG });
            p.rect_stroke(r, RADIUS, Stroke::new(STROKE, ACCENT), StrokeKind::Inside);
            p.text(r.center(), Align2::CENTER_CENTER, LABEL, FontId::proportional(FONT), TEXT);
            clicked = resp.clicked();
        });
        if clicked {
            self.skip_intro("click", Instant::now());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INTRO: Option<(u32, u32)> = Some((10, 40));

    #[test]
    fn intro_range() {
        assert!(!in_intro(INTRO, Some(9.9)), "before");
        assert!(in_intro(INTRO, Some(10.0)), "start");
        assert!(in_intro(INTRO, Some(39.9)), "inside");
        assert!(!in_intro(INTRO, Some(40.0)), "end");
        assert!(!in_intro(INTRO, Some(41.0)), "after");
        assert!(!in_intro(INTRO, None), "no position");
        assert!(!in_intro(None, Some(20.0)), "no intro");
    }

    #[test]
    fn shows_in_the_intro_and_hides_at_the_end() {
        let mut s = SkipState::new(INTRO);
        assert_eq!(s.update(Some(5.0)), None);
        assert_eq!(s.update(Some(10.0)), Some(SkipChange::Show));
        assert_eq!(s.update(Some(20.0)), None);
        assert!(s.shown());
        assert_eq!(s.update(Some(40.0)), Some(SkipChange::Hide("end")));
        assert!(!s.shown());
        // Sought back into the intro: it shows again; out before the start: `seek`.
        assert_eq!(s.update(Some(15.0)), Some(SkipChange::Show));
        assert_eq!(s.update(Some(3.0)), Some(SkipChange::Hide("seek")));
        // No position (a play error) in the intro: `none`.
        assert_eq!(s.update(Some(20.0)), Some(SkipChange::Show));
        assert_eq!(s.update(None), Some(SkipChange::Hide("none")));
    }

    #[test]
    fn no_intro_no_button() {
        let mut s = SkipState::new(None);
        for p in 0..=60 {
            assert_eq!(s.update(Some(f64::from(p))), None);
        }
        assert_eq!(s.skip(), None);
    }

    #[test]
    fn skip_goes_to_the_end_once() {
        let mut s = SkipState::new(INTRO);
        assert_eq!(s.skip(), None, "hidden: nothing to skip");
        s.update(Some(12.0));
        assert_eq!(s.skip(), Some(40));
        assert!(!s.shown());
        assert_eq!(s.skip(), None);
        // The seek has not landed yet: still hidden.
        assert_eq!(s.update(Some(12.1)), None);
        assert_eq!(s.update(Some(40.0)), None);
        // Later back into the intro: shows again.
        assert_eq!(s.update(Some(11.0)), Some(SkipChange::Show));
    }

    #[test]
    fn enter_only_while_shown() {
        assert!(enter_skips(true, false));
        assert!(!enter_skips(false, false), "hidden: Enter as before");
        assert!(!enter_skips(true, true), "a menu, the panel, the countdown or the prompt takes Enter");
    }
}
