//! "跳過片頭" and "略過前情提要" buttons (UX-SKIP, REQ-UX-030; UX-SKIP-RECAP-NF, REQ-UX-037).
//!
//! - The browse window gives the intro and the recap of the playing title
//!   (`Player::set_skips`): the `intro_s` and `recap_s` (start, end) of the movie or the
//!   episode, in seconds. None: no button (Disney+ gives none; the `play` command and the test
//!   commands give the Netflix manifest's, or none).
//! - Show rules of the web player (UX-SKIP-WEB-RULES, `docs/design/UX-SKIP-WEB-RULES.md`), the
//!   same for both buttons. The range is after `start` and before `end - 1.5 s`. The button
//!   shows for the first 6 s in the range, then only while the control bar shows. Leaving the
//!   range hides it and resets the 6 s.
//! - The button sits at the bottom right above the control bar. A click or `Enter` fades it out
//!   and seeks to `end` (`Player::seek_to`) 500 ms later, once. Leaving `[start, end)` while it
//!   fades cancels the seek.
//! - The intro and the recap never show together: where both ranges match, only the intro
//!   shows ("跳過片頭").
//! - `Enter` skips only while a button shows. The audio and subtitle menu, the episode
//!   panel, the countdown and the still-watching prompt take `Enter` first; the button is not
//!   drawn while one of them is open. Otherwise `Enter` works as before (`Player::keys`).
//! - Neutral look only (REQ-UX-050): sizes and greys of `theme::player_skip`.
//! - `NFVIEW_UI_LAYOUT=1`: `[ui] t=<t> skip <intro|recap> show=<pos>` and
//!   `[ui] t=<t> skip <intro|recap> hide=<pos> reason=<bar|end|skip|seek|none>`.

use crate::player_bar::bar_rect;
use crate::theme::player_skip::{ACCENT, BG, COUNTDOWN_TEXT, FONT, HOVER, MARGIN_BOTTOM, MARGIN_RIGHT, RADIUS, SIZE, SIZE_AD, SIZE_RECAP, STROKE, TEXT};
use crate::youtube_ads::SkipUi;
use crate::ui::Player;
use eframe::egui::{self, Align2, FontId, Id, Key, Modifiers, Order, Pos2, Rect, Sense, Stroke, StrokeKind};
use std::time::{Duration, Instant};

/// The button leaves this long before the range end.
const END_MARGIN: f64 = 1.5;
/// In the range the button shows this long whatever the control bar does.
const ALWAYS_FOR: Duration = Duration::from_secs(6);
/// From the press to the seek; the button fades out meanwhile.
const FADE: Duration = Duration::from_millis(500);
/// Repaint step of the fade.
const FRAME: Duration = Duration::from_millis(16);

/// `pos` is where the button belongs: after `start` and before `end - 1.5 s`. False with no
/// range or no position.
pub fn in_range(range: Option<(u32, u32)>, pos: Option<f64>) -> bool {
    match (range, pos) {
        (Some((s, e)), Some(p)) => p > f64::from(s) && p < f64::from(e) - END_MARGIN,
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
    /// Hidden, and why: `bar`, `end`, `skip`, `seek` or `none`.
    Hide(&'static str),
}

/// The button state of one play.
#[derive(Clone, Debug, Default)]
pub struct SkipState {
    intro: Option<(u32, u32)>,
    recap: Option<(u32, u32)>,
    /// The range the position is in, and when it got there (the 6 s count from then).
    active: Option<(SkipKind, Instant)>,
    /// The button of `active` shows.
    visible: bool,
    /// Pressed, and when: it fades out, the seek is due `FADE` later.
    fading: Option<(SkipKind, Instant)>,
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

    /// The button that shows and takes a press (not one that fades out).
    pub fn shown(&self) -> Option<SkipKind> {
        self.active.filter(|_| self.visible).map(|(k, _)| k)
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

    /// Why the button of `k` goes, at `pos`.
    fn why(&self, k: SkipKind, pos: Option<f64>) -> &'static str {
        match (self.range(k), pos) {
            (_, None) => "none",
            (Some((_, e)), Some(p)) if p >= f64::from(e) - END_MARGIN => "end",
            _ => "seek",
        }
    }

    /// The position of this pass (None: no position, or stopped on an error) and whether the
    /// control bar shows. One change at most per call: when one range gives way to the other
    /// the old button hides first, the new one shows on the next pass.
    pub fn step(&mut self, now: Instant, pos: Option<f64>, bar: bool) -> Option<(SkipKind, SkipChange)> {
        if let Some((k, _)) = self.fading {
            // The press stands while the position is in `[start, end)`, so playing into the
            // last 1.5 s still skips. Sought out or no position: no seek.
            let held = matches!((self.range(k), pos), (Some((s, e)), Some(p)) if p >= f64::from(s) && p < f64::from(e));
            if held {
                return None;
            }
            self.fading = None;
        }
        let wanted = self.wanted(pos);
        if self.skipped != wanted {
            self.skipped = None;
        }
        let want = wanted.filter(|k| self.skipped != Some(*k));
        if let Some((old, _)) = self.active
            && want != Some(old)
        {
            self.active = None;
            if std::mem::take(&mut self.visible) {
                return Some((old, SkipChange::Hide(self.why(old, pos))));
            }
        }
        let k = want?;
        let since = self.active.get_or_insert((k, now)).1;
        let visible = bar || now.saturating_duration_since(since) < ALWAYS_FOR;
        if visible == self.visible {
            return None;
        }
        self.visible = visible;
        Some((k, if visible { SkipChange::Show } else { SkipChange::Hide("bar") }))
    }

    /// Press the button: it starts to fade. None while it is hidden or fades already.
    pub fn press(&mut self, now: Instant) -> Option<SkipKind> {
        let k = self.shown()?;
        self.active = None;
        self.visible = false;
        self.fading = Some((k, now));
        Some(k)
    }

    /// The fade is over: the range end to seek to, once.
    pub fn due(&mut self, now: Instant) -> Option<(SkipKind, u32)> {
        let (k, at) = self.fading?;
        if now.saturating_duration_since(at) < FADE {
            return None;
        }
        self.fading = None;
        self.skipped = Some(k);
        self.range(k).map(|(_, e)| (k, e))
    }

    /// The button to draw, and its opacity.
    fn drawn(&self, now: Instant) -> Option<(SkipKind, f32)> {
        match self.fading {
            Some((k, at)) => Some((k, 1.0 - (now.saturating_duration_since(at).as_secs_f32() / FADE.as_secs_f32()).min(1.0))),
            None => self.shown().map(|k| (k, 1.0)),
        }
    }

    /// When the next pass is needed: the next fade frame, the seek, or the end of the 6 s.
    fn wake_in(&self, now: Instant) -> Option<Duration> {
        if let Some((_, at)) = self.fading {
            return Some(FADE.saturating_sub(now.saturating_duration_since(at)).min(FRAME));
        }
        let (_, since) = self.active?;
        ALWAYS_FOR.checked_sub(now.saturating_duration_since(since)).filter(|d| !d.is_zero())
    }

    /// `step` with the control bar shown (tests of other modules).
    #[cfg(test)]
    pub(crate) fn update(&mut self, pos: Option<f64>) -> Option<(SkipKind, SkipChange)> {
        self.step(Instant::now(), pos, true)
    }

    /// Press and finish the fade at once (tests of other modules).
    #[cfg(test)]
    pub(crate) fn skip(&mut self) -> Option<(SkipKind, u32)> {
        let now = Instant::now();
        self.press(now)?;
        self.due(now + FADE)
    }
}

/// The label of the ad skip button.
pub const AD_SKIP_LABEL: &str = "略過廣告（Enter）";

/// The text of the countdown before the skip time.
pub fn ad_countdown_text(n: u64) -> String {
    format!("{n} 秒後可略過")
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

    /// Once per pass, before `keys`: seek when a fade ends, show or hide the button, and take
    /// `Enter` while it shows (and while it fades, so a second press does nothing).
    pub(crate) fn skip_pass(&mut self, now: Instant) {
        if self.ad_stage.is_some() {
            return self.ad_skip_pass(now);
        }
        let pos = if self.view.error().is_some() { None } else { self.view.position() };
        if pos.is_some()
            && let Some((kind, end)) = self.skip.due(now)
        {
            let via = self.skip_via;
            self.seek_to(f64::from(end), &format!("skip-{}-{via}", kind.name()));
        }
        // The position after that seek.
        let pos = if self.view.error().is_some() { None } else { self.view.position() };
        let bar = self.bar_visible(now);
        if let Some((k, c)) = self.skip.step(now, pos, bar) {
            self.log_skip(k, c, pos, now);
        }
        let takes = self.skip.drawn(now).is_some();
        if enter_skips(takes, self.skip_overlay()) && self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            self.last_move = now;
            self.skip_range("Enter", now);
        }
        if let Some(d) = self.skip.wake_in(now) {
            self.ctx.request_repaint_after(d);
        }
    }

    /// A menu, the episode panel, the countdown or the prompt is open (`enter_skips`).
    fn skip_overlay(&self) -> bool {
        self.menu.is_some() || self.next.as_ref().is_some_and(|n| n.overlay_open())
    }

    fn skip_range(&mut self, via: &'static str, now: Instant) {
        let Some(kind) = self.skip.press(now) else { return };
        self.skip_via = via;
        self.log_skip(kind, SkipChange::Hide("skip"), self.view.position(), now);
        self.ctx.request_repaint();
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

    /// The ad stage: log the ad, the skip time reached, and take `Enter` while the skip button
    /// shows (Y-ADS-PLAY design, section 4). The intro and recap buttons do not exist in an ad.
    fn ad_skip_pass(&mut self, now: Instant) {
        let Some(v) = self.ad_view() else { return };
        if self.ad_logged != Some(v.n) {
            self.ad_logged = Some(v.n);
            self.ad_skip_shown = false;
            if self.layout_log {
                eprintln!("[ui] t={:.3} ad show n={}/{} skippable={}", self.secs(now), v.n, v.m, v.skip != SkipUi::None);
            }
        }
        let ready = v.skip == SkipUi::Ready;
        if ready != self.ad_skip_shown {
            self.ad_skip_shown = ready;
            if ready && self.layout_log {
                eprintln!("[ui] t={:.3} ad skip show={:.3}", self.secs(now), self.view.position().unwrap_or(0.0));
            }
        }
        if enter_skips(ready, self.skip_overlay()) && self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            self.last_move = now;
            self.ad_skip("Enter");
        }
        // The label counts seconds, the countdown too.
        self.ctx.request_repaint_after(Duration::from_millis(250));
    }

    /// The skip button was pressed: `skipPings`, then the video (the caller drops the other ads).
    fn ad_skip(&mut self, via: &str) {
        let Some(run) = self.ad_run.clone() else { return };
        if !run.skip() {
            return;
        }
        if self.layout_log {
            eprintln!("[ui] t={:.3} ad skip hide={:.3} reason=skip via={via}", self.secs(Instant::now()), self.view.position().unwrap_or(0.0));
        }
        self.end_ad_stage("skip");
        self.ctx.request_repaint();
    }

    /// The ad skip widget, bottom right above the control bar. A countdown before the skip time
    /// (not a button), the button after it; nothing for an ad with no skip time.
    fn draw_ad_skip(&mut self, area: Rect) {
        if self.skip_overlay() || self.stage_done {
            return;
        }
        let Some(v) = self.ad_view() else { return };
        let size = SIZE_AD;
        let corner = Pos2::new(area.right() - MARGIN_RIGHT, bar_rect(area).top() - MARGIN_BOTTOM);
        let r = Rect::from_min_size(corner - size, size);
        let mut clicked = false;
        let sense = if v.skip == SkipUi::Ready { Sense::click() } else { Sense::hover() };
        if v.skip == SkipUi::None {
            return;
        }
        {
            egui::Area::new(Id::unique("skip-ad")).order(Order::Foreground).fixed_pos(r.min).show(&self.ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(size, sense);
                let p = ui.painter();
                let font = FontId::proportional(FONT);
                match &v.skip {
                    SkipUi::Countdown(n) => {
                        p.rect_filled(r, RADIUS, BG);
                        p.text(r.center(), Align2::CENTER_CENTER, ad_countdown_text(*n), font, COUNTDOWN_TEXT);
                    }
                    _ => {
                        p.rect_filled(r, RADIUS, if resp.hovered() { HOVER } else { BG });
                        p.rect_stroke(r, RADIUS, Stroke::new(STROKE, ACCENT), StrokeKind::Inside);
                        p.text(r.center(), Align2::CENTER_CENTER, AD_SKIP_LABEL, font, TEXT);
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        clicked = resp.clicked();
                    }
                }
            });
        }
        if clicked {
            self.ad_skip("click");
        }
    }

    /// The button over the video, bottom right above the control bar (after the control bar).
    /// Not drawn while a menu, the panel, the countdown or the prompt is open.
    pub(crate) fn draw_skip(&mut self, area: Rect) {
        if self.ad_stage.is_some() {
            return self.draw_ad_skip(area);
        }
        let Some((kind, alpha)) = self.skip.drawn(Instant::now()) else { return };
        if !enter_skips(true, self.skip_overlay()) {
            return;
        }
        let size = kind.size();
        let corner = Pos2::new(area.right() - MARGIN_RIGHT, bar_rect(area).top() - MARGIN_BOTTOM);
        let r = Rect::from_min_size(corner - size, size);
        let mut clicked = false;
        egui::Area::new(Id::unique("skip-intro")).order(Order::Foreground).fixed_pos(r.min).show(&self.ctx, |ui| {
            ui.set_opacity(alpha);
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

    /// `SkipState` with a clock: `at(ms, pos, bar)`.
    struct Clock(SkipState, Instant);

    impl Clock {
        fn new(intro: Option<(u32, u32)>, recap: Option<(u32, u32)>) -> Self {
            Clock(SkipState::new(intro, recap), Instant::now())
        }

        fn t(&self, ms: u64) -> Instant {
            self.1 + Duration::from_millis(ms)
        }

        fn at(&mut self, ms: u64, pos: f64, bar: bool) -> Option<(SkipKind, SkipChange)> {
            let now = self.t(ms);
            self.0.step(now, Some(pos), bar)
        }
    }

    #[test]
    fn intro_range() {
        assert!(!in_range(INTRO, Some(9.9)), "before");
        assert!(!in_range(INTRO, Some(10.0)), "at the start");
        assert!(in_range(INTRO, Some(10.1)), "after the start");
        assert!(in_range(INTRO, Some(38.4)), "inside");
        assert!(!in_range(INTRO, Some(38.5)), "end - 1.5 s");
        assert!(!in_range(INTRO, Some(40.0)), "end");
        assert!(!in_range(INTRO, None), "no position");
        assert!(!in_range(None, Some(20.0)), "no intro");
        assert!(!in_range(Some((10, 11)), Some(10.2)), "shorter than 1.5 s");
    }

    #[test]
    fn first_six_seconds_then_only_with_the_bar() {
        for range in [(INTRO, None, Intro), (None, INTRO, Recap)] {
            let (i, r, k) = range;
            let mut c = Clock::new(i, r);
            assert_eq!(c.at(0, 11.0, false), Some((k, Show)), "bar hidden");
            assert_eq!(c.at(5_999, 17.0, false), None);
            assert_eq!(c.at(6_000, 17.0, false), Some((k, Hide("bar"))));
            assert_eq!(c.0.shown(), None);
            assert_eq!(c.0.press(c.t(6_100)), None, "hidden: Enter as before");
            assert_eq!(c.at(7_000, 18.0, true), Some((k, Show)), "the bar brings it back");
            assert_eq!(c.at(8_000, 19.0, false), Some((k, Hide("bar"))));
        }
    }

    #[test]
    fn leaving_the_range_resets_the_six_seconds() {
        let mut c = Clock::new(INTRO, None);
        assert_eq!(c.at(0, 11.0, false), Some((Intro, Show)));
        assert_eq!(c.at(7_000, 18.0, false), Some((Intro, Hide("bar"))));
        // Left while hidden by the bar: nothing to hide.
        assert_eq!(c.at(8_000, 3.0, false), None);
        assert_eq!(c.at(9_000, 11.0, false), Some((Intro, Show)), "counts again");
        assert_eq!(c.at(10_000, 3.0, false), Some((Intro, Hide("seek"))));
        assert_eq!(c.at(11_000, 11.0, false), Some((Intro, Show)));
        assert_eq!(c.at(12_000, 38.5, false), Some((Intro, Hide("end"))));
        assert_eq!(c.at(13_000, 20.0, false), Some((Intro, Show)));
        let now = c.t(14_000);
        assert_eq!(c.0.step(now, None, false), Some((Intro, Hide("none"))));
    }

    #[test]
    fn a_press_seeks_after_the_fade_once() {
        let mut c = Clock::new(INTRO, None);
        c.at(0, 12.0, false);
        assert_eq!(c.0.press(c.t(100)), Some(Intro));
        assert_eq!(c.0.shown(), None);
        assert_eq!(c.0.press(c.t(200)), None, "Enter again while it fades");
        assert_eq!(c.0.drawn(c.t(350)), Some((Intro, 0.5)));
        assert_eq!(c.at(350, 12.2, false), None);
        assert_eq!(c.0.due(c.t(599)), None);
        assert_eq!(c.0.due(c.t(600)), Some((Intro, 40)));
        assert_eq!(c.0.due(c.t(700)), None);
        assert_eq!(c.0.drawn(c.t(700)), None);
        // The seek has not landed yet: still hidden.
        assert_eq!(c.at(700, 12.6, true), None);
        assert_eq!(c.at(800, 40.0, true), None);
        // Later back into the intro: shows again.
        assert_eq!(c.at(900, 11.0, true), Some((Intro, Show)));
    }

    #[test]
    fn a_press_near_the_end_still_seeks() {
        let mut c = Clock::new(INTRO, None);
        c.at(0, 38.4, true);
        c.0.press(c.t(0));
        assert_eq!(c.at(300, 38.7, true), None);
        assert_eq!(c.0.due(c.t(500)), Some((Intro, 40)));
    }

    #[test]
    fn leaving_during_the_fade_cancels_the_seek() {
        for pos in [Some(3.0), Some(50.0), None] {
            let mut c = Clock::new(INTRO, None);
            c.at(0, 12.0, true);
            c.0.press(c.t(0));
            let now = c.t(100);
            assert_eq!(c.0.step(now, pos, true), None);
            assert_eq!(c.0.due(c.t(600)), None, "{pos:?}");
        }
    }

    #[test]
    fn wakes_for_the_six_seconds_and_the_fade() {
        let mut c = Clock::new(INTRO, None);
        assert_eq!(c.0.wake_in(c.t(0)), None);
        c.at(0, 12.0, false);
        assert_eq!(c.0.wake_in(c.t(1_000)), Some(Duration::from_secs(5)));
        assert_eq!(c.0.wake_in(c.t(6_000)), None);
        c.0.press(c.t(2_000));
        assert_eq!(c.0.wake_in(c.t(2_000)), Some(FRAME));
        assert_eq!(c.0.wake_in(c.t(2_495)), Some(Duration::from_millis(5)));
    }

    #[test]
    fn no_range_no_button() {
        let mut c = Clock::new(None, None);
        for p in 0..=60 {
            assert_eq!(c.at(0, f64::from(p), true), None);
        }
        assert_eq!(c.0.press(c.t(0)), None);
    }

    #[test]
    fn intro_wins_where_both_match() {
        // Recap 5-35 and intro 10-40 overlap.
        let mut c = Clock::new(INTRO, RECAP);
        assert_eq!(c.at(0, 6.0, false), Some((Recap, Show)), "only the recap matches");
        // The intro starts: the recap gives way, then the intro shows with its own 6 s.
        assert_eq!(c.at(4_000, 10.1, false), Some((Recap, Hide("seek"))));
        assert_eq!(c.at(4_100, 10.2, false), Some((Intro, Show)));
        assert_eq!(c.at(10_000, 30.0, false), None);
        assert_eq!(c.0.shown(), Some(Intro));
        assert_eq!(c.at(10_100, 30.1, false), Some((Intro, Hide("bar"))));
    }

    #[test]
    fn recap_skip_into_the_intro_shows_the_intro() {
        // The recap ends where the intro starts: after the skip the intro shows.
        let mut c = Clock::new(Some((35, 60)), RECAP);
        c.at(0, 6.0, true);
        c.0.press(c.t(0));
        assert_eq!(c.0.due(c.t(500)), Some((Recap, 35)));
        assert_eq!(c.at(600, 35.1, true), Some((Intro, Show)));
    }

    #[test]
    fn ad_skip_texts() {
        assert_eq!(ad_countdown_text(5), "5 秒後可略過");
        assert_eq!(AD_SKIP_LABEL, "略過廣告（Enter）");
    }

    #[test]
    fn enter_only_while_shown() {
        assert!(enter_skips(true, false));
        assert!(!enter_skips(false, false), "hidden: Enter as before");
        assert!(!enter_skips(true, true), "a menu, the panel, the countdown or the prompt takes Enter");
    }
}
