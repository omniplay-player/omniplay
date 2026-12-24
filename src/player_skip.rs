//! "跳過片頭" and "略過前情提要" buttons (UX-SKIP, REQ-UX-030; UX-SKIP-RECAP-NF, REQ-UX-037).
//!
//! - The browse window gives the intro and the recap of the playing title
//!   (`Player::set_skips`): the `intro_s` and `recap_s` (start, end) of the movie or the
//!   episode, in seconds. None: no button (Disney+ gives none; the `play` command and the test
//!   commands give the Netflix manifest's, or none).
//! - The button shows while the position is in `[start, end)`, at the bottom right above the
//!   control bar. A click or `Enter` seeks to `end` (`Player::seek_to`) and hides it. It also
//!   hides when the position leaves the range (`end`: played past it, `seek`: sought out of it,
//!   `none`: no position, for example a play error).
//! - The intro and the recap never show together: where both ranges match, only the intro
//!   shows ("跳過片頭"). Past the intro start the recap button gives way (hide `seek`).
//! - `Enter` skips only while a button shows. The audio and subtitle menu, the episode
//!   panel, the countdown and the still-watching prompt take `Enter` first; the button is not
//!   drawn while one of them is open. Otherwise `Enter` works as before (`Player::keys`).
//! - Neutral look only (REQ-UX-050): sizes and greys of `theme::player_skip`.
//! - `NFVIEW_UI_LAYOUT=1`: `[ui] t=<t> skip <intro|recap> show=<pos>` and
//!   `[ui] t=<t> skip <intro|recap> hide=<pos> reason=<end|skip|seek|none>`.

use crate::player_bar::bar_rect;
use crate::theme::player_skip::{ACCENT, BG, FONT, HOVER, MARGIN_BOTTOM, MARGIN_RIGHT, RADIUS, SIZE, SIZE_RECAP, STROKE, TEXT};
use crate::ui::Player;
use eframe::egui::{self, Align2, FontId, Id, Key, Modifiers, Order, Pos2, Rect, Sense, Stroke, StrokeKind};
use std::time::Instant;

/// `pos` is in the range `[start, end)`. False with no range or no position.
pub fn in_range(range: Option<(u32, u32)>, pos: Option<f64>) -> bool {
    match (range, pos) {
        (Some((s, e)), Some(p)) => p >= f64::from(s) && p < f64::from(e),
        _ => false,
    }
}

/// Which button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipKind {
    Intro,
    Recap,
}

impl SkipKind {
    /// The word of the log lines.
    pub fn name(self) -> &'static str {
        match self {
            SkipKind::Intro => "intro",
            SkipKind::Recap => "recap",
        }
    }

    fn label(self) -> &'static str {
        match self {
            SkipKind::Intro => "跳過片頭（Enter）",
            SkipKind::Recap => "略過前情提要（Enter）",
        }
    }

    fn size(self) -> egui::Vec2 {
        match self {
            SkipKind::Intro => SIZE,
            SkipKind::Recap => SIZE_RECAP,
        }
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
    recap: Option<(u32, u32)>,
    /// The button that shows.
    shown: Option<SkipKind>,
    /// Skipped: stays hidden until the position leaves its range (the seek may take a frame).
    skipped: Option<SkipKind>,
}

impl SkipState {
    pub fn new(intro: Option<(u32, u32)>, recap: Option<(u32, u32)>) -> Self {
        SkipState { intro, recap, ..Default::default() }
    }

    fn range(&self, k: SkipKind) -> Option<(u32, u32)> {
        match k {
            SkipKind::Intro => self.intro,
            SkipKind::Recap => self.recap,
        }
    }

    pub fn shown(&self) -> Option<SkipKind> {
        self.shown
    }

    /// The button the position asks for: the intro first.
    fn wanted(&self, pos: Option<f64>) -> Option<SkipKind> {
        if in_range(self.intro, pos) {
            Some(SkipKind::Intro)
        } else if in_range(self.recap, pos) {
            Some(SkipKind::Recap)
        } else {
            None
        }
    }

    /// The position of this pass (None: no position, or stopped on an error). One change at most
    /// per call: when the recap gives way to the intro it hides first, the intro shows on the
    /// next pass.
    pub fn update(&mut self, pos: Option<f64>) -> Option<(SkipKind, SkipChange)> {
        let wanted = self.wanted(pos);
        if self.skipped != wanted {
            self.skipped = None;
        }
        let want = wanted.filter(|k| self.skipped != Some(*k));
        if want == self.shown {
            return None;
        }
        if let Some(old) = self.shown {
            self.shown = None;
            let why = match (self.range(old), pos) {
                (_, None) => "none",
                (Some((_, e)), Some(p)) if p >= f64::from(e) => "end",
                _ => "seek",
            };
            return Some((old, SkipChange::Hide(why)));
        }
        self.shown = want;
        want.map(|k| (k, SkipChange::Show))
    }

    /// Skip: hide the button and return the range end to seek to, with the button's kind. None
    /// while it is hidden.
    pub fn skip(&mut self) -> Option<(SkipKind, u32)> {
        let k = self.shown.take()?;
        self.skipped = Some(k);
        self.range(k).map(|(_, e)| (k, e))
    }
}

/// `Enter` skips, and the button is drawn: it shows and no menu, panel, countdown or prompt
/// (`overlay`) is open.
pub fn enter_skips(shown: bool, overlay: bool) -> bool {
    shown && !overlay
}

impl Player {
    /// The intro and the recap of the playing title (`SkipState`). One log line each.
    pub fn set_skips(&mut self, intro: Option<(u32, u32)>, recap: Option<(u32, u32)>) {
        match intro {
            Some((s, e)) => eprintln!("[ui] skip intro: {s}-{e}s"),
            None => eprintln!("[ui] skip intro: (none)"),
        }
        match recap {
            Some((s, e)) => eprintln!("[ui] skip recap: {s}-{e}s"),
            None => eprintln!("[ui] skip recap: (none)"),
        }
        self.skip = SkipState::new(intro, recap);
    }

    /// Once per pass, before `keys`: show or hide the button, and take `Enter` while it shows.
    pub(crate) fn skip_pass(&mut self, now: Instant) {
        let pos = if self.view.error().is_some() { None } else { self.view.position() };
        if let Some((k, c)) = self.skip.update(pos) {
            self.log_skip(k, c, pos, now);
        }
        if enter_skips(self.skip.shown().is_some(), self.skip_overlay()) && self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            self.last_move = now;
            self.skip_range("Enter", now);
        }
    }

    /// A menu, the episode panel, the countdown or the prompt is open (`enter_skips`).
    fn skip_overlay(&self) -> bool {
        self.menu.is_some() || self.next.as_ref().is_some_and(|n| n.overlay_open())
    }

    fn skip_range(&mut self, via: &str, now: Instant) {
        let pos = self.view.position();
        let Some((kind, end)) = self.skip.skip() else { return };
        self.log_skip(kind, SkipChange::Hide("skip"), pos, now);
        self.seek_to(f64::from(end), &format!("skip-{}-{via}", kind.name()));
    }

    fn log_skip(&self, k: SkipKind, c: SkipChange, pos: Option<f64>, now: Instant) {
        if !self.layout_log {
            return;
        }
        let p = pos.unwrap_or(0.0);
        let name = k.name();
        match c {
            SkipChange::Show => eprintln!("[ui] t={:.3} skip {name} show={p:.3}", self.secs(now)),
            SkipChange::Hide(r) => eprintln!("[ui] t={:.3} skip {name} hide={p:.3} reason={r}", self.secs(now)),
        }
    }

    /// The button over the video, bottom right above the control bar (after the control bar).
    /// Not drawn while a menu, the panel, the countdown or the prompt is open.
    pub(crate) fn draw_skip(&mut self, area: Rect) {
        let Some(kind) = self.skip.shown() else { return };
        if !enter_skips(true, self.skip_overlay()) {
            return;
        }
        let size = kind.size();
        let corner = Pos2::new(area.right() - MARGIN_RIGHT, bar_rect(area).top() - MARGIN_BOTTOM);
        let r = Rect::from_min_size(corner - size, size);
        let mut clicked = false;
        egui::Area::new(Id::unique("skip-intro")).order(Order::Foreground).fixed_pos(r.min).show(&self.ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(size, Sense::click());
            let p = ui.painter();
            p.rect_filled(r, RADIUS, if resp.hovered() { HOVER } else { BG });
            p.rect_stroke(r, RADIUS, Stroke::new(STROKE, ACCENT), StrokeKind::Inside);
            p.text(r.center(), Align2::CENTER_CENTER, kind.label(), FontId::proportional(FONT), TEXT);
            clicked = resp.clicked();
        });
        if clicked {
            self.skip_range("click", Instant::now());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INTRO: Option<(u32, u32)> = Some((10, 40));
    const RECAP: Option<(u32, u32)> = Some((5, 35));
    use SkipChange::{Hide, Show};
    use SkipKind::{Intro, Recap};

    #[test]
    fn intro_range() {
        assert!(!in_range(INTRO, Some(9.9)), "before");
        assert!(in_range(INTRO, Some(10.0)), "start");
        assert!(in_range(INTRO, Some(39.9)), "inside");
        assert!(!in_range(INTRO, Some(40.0)), "end");
        assert!(!in_range(INTRO, Some(41.0)), "after");
        assert!(!in_range(INTRO, None), "no position");
        assert!(!in_range(None, Some(20.0)), "no intro");
    }

    #[test]
    fn shows_in_the_intro_and_hides_at_the_end() {
        let mut s = SkipState::new(INTRO, None);
        assert_eq!(s.update(Some(5.0)), None);
        assert_eq!(s.update(Some(10.0)), Some((Intro, Show)));
        assert_eq!(s.update(Some(20.0)), None);
        assert_eq!(s.shown(), Some(Intro));
        assert_eq!(s.update(Some(40.0)), Some((Intro, Hide("end"))));
        assert_eq!(s.shown(), None);
        // Sought back into the intro: it shows again; out before the start: `seek`.
        assert_eq!(s.update(Some(15.0)), Some((Intro, Show)));
        assert_eq!(s.update(Some(3.0)), Some((Intro, Hide("seek"))));
        // No position (a play error) in the intro: `none`.
        assert_eq!(s.update(Some(20.0)), Some((Intro, Show)));
        assert_eq!(s.update(None), Some((Intro, Hide("none"))));
    }

    #[test]
    fn no_range_no_button() {
        let mut s = SkipState::new(None, None);
        for p in 0..=60 {
            assert_eq!(s.update(Some(f64::from(p))), None);
        }
        assert_eq!(s.skip(), None);
    }

    #[test]
    fn skip_goes_to_the_end_once() {
        let mut s = SkipState::new(INTRO, None);
        assert_eq!(s.skip(), None, "hidden: nothing to skip");
        s.update(Some(12.0));
        assert_eq!(s.skip(), Some((Intro, 40)));
        assert_eq!(s.shown(), None);
        assert_eq!(s.skip(), None);
        // The seek has not landed yet: still hidden.
        assert_eq!(s.update(Some(12.1)), None);
        assert_eq!(s.update(Some(40.0)), None);
        // Later back into the intro: shows again.
        assert_eq!(s.update(Some(11.0)), Some((Intro, Show)));
    }

    #[test]
    fn recap_only_shows_in_its_range() {
        let mut s = SkipState::new(None, RECAP);
        assert_eq!(s.update(Some(4.9)), None, "before");
        assert_eq!(s.update(Some(5.0)), Some((Recap, Show)), "start");
        assert_eq!(s.update(Some(20.0)), None);
        assert_eq!(s.shown(), Some(Recap));
        assert_eq!(s.update(Some(35.0)), Some((Recap, Hide("end"))), "end");
        assert_eq!(s.update(Some(36.0)), None, "after");
        assert_eq!(s.update(Some(20.0)), Some((Recap, Show)));
        assert_eq!(s.update(Some(2.0)), Some((Recap, Hide("seek"))));
        assert_eq!(s.update(Some(20.0)), Some((Recap, Show)));
        assert_eq!(s.update(None), Some((Recap, Hide("none"))));
    }

    #[test]
    fn recap_skip_goes_to_the_recap_end() {
        let mut s = SkipState::new(None, RECAP);
        s.update(Some(6.0));
        assert_eq!(s.skip(), Some((Recap, 35)));
        assert_eq!(s.update(Some(6.1)), None, "the seek has not landed yet");
        assert_eq!(s.update(Some(35.0)), None);
        assert_eq!(s.update(Some(10.0)), Some((Recap, Show)), "back into the recap");
    }

    #[test]
    fn intro_wins_where_both_match() {
        // Recap 5-35 and intro 10-40 overlap in 10-35.
        let mut s = SkipState::new(INTRO, RECAP);
        assert_eq!(s.update(Some(5.0)), Some((Recap, Show)), "only the recap matches");
        assert_eq!(s.update(Some(9.9)), None);
        // The intro starts: the recap gives way, then the intro shows.
        assert_eq!(s.update(Some(10.0)), Some((Recap, Hide("seek"))));
        assert_eq!(s.update(Some(10.1)), Some((Intro, Show)));
        assert_eq!(s.update(Some(30.0)), None, "inside both: still the intro");
        assert_eq!(s.shown(), Some(Intro));
        assert_eq!(s.skip(), Some((Intro, 40)), "Enter takes the intro");
        // Seek landed at 40: nothing matches.
        assert_eq!(s.update(Some(40.0)), None);
        // Seek back to 20 (both match): the intro, not the recap.
        assert_eq!(s.update(Some(20.0)), Some((Intro, Show)));
        // Seek back before the intro, inside the recap only.
        assert_eq!(s.update(Some(6.0)), Some((Intro, Hide("seek"))));
        assert_eq!(s.update(Some(6.0)), Some((Recap, Show)));
    }

    #[test]
    fn recap_skip_into_the_intro_shows_the_intro() {
        // The recap ends where the intro starts: after the skip the intro shows.
        let mut s = SkipState::new(Some((35, 60)), RECAP);
        s.update(Some(6.0));
        assert_eq!(s.skip(), Some((Recap, 35)));
        assert_eq!(s.update(Some(35.0)), Some((Intro, Show)));
    }

    #[test]
    fn enter_only_while_shown() {
        assert!(enter_skips(true, false));
        assert!(!enter_skips(false, false), "hidden: Enter as before");
        assert!(!enter_skips(true, true), "a menu, the panel, the countdown or the prompt takes Enter");
    }
}
