//! Player control bar (moved from ui.rs, TD-UI-PLAYER-SPLIT): buttons, progress bar, the
//! `[ui] layout` line, the back button of the embedded player, and when the bar shows.
//! UX-BAR: title and episode (REQ-UX-020), back and forward 10 s (REQ-UX-021), the same
//! auto-hide in a window and in fullscreen (REQ-UX-022), one audio and subtitle panel button
//! (REQ-UX-024).

use crate::ui::{epoch, Player, SEEK_STEP};
use eframe::egui::{self, Align, Color32, CursorIcon, FontId, Id, Layout, Pos2, Rect, Sense, Stroke, Vec2};
use std::time::{Duration, Instant};

/// The control bar and the cursor hide after the mouse is still (and no key is pressed) this
/// long, in a window and in fullscreen (REQ-UX-022).
const HIDE_AFTER: Duration = Duration::from_secs(3);
const BAR_HEIGHT: f32 = 64.0;
/// Neutral colours only (REQ-PLAY-115): dark grey bar, white text, light grey accent.
const BAR_BG: Color32 = Color32::from_rgba_premultiplied(20, 20, 20, 225);
pub(crate) const ACCENT: Color32 = Color32::from_gray(225);
/// Back button under the mouse.
const BACK_HOVER: Color32 = Color32::from_rgba_premultiplied(60, 60, 60, 235);
pub(crate) const TRACK_BG: Color32 = Color32::from_gray(90);

/// Control bar rectangle: the bottom `BAR_HEIGHT` of the playback area `area`.
pub(crate) fn bar_rect(area: Rect) -> Rect {
    Rect::from_min_max(Pos2::new(area.left(), area.bottom() - BAR_HEIGHT), area.max)
}

/// What the control bar names (REQ-UX-020): the title and, for an episode, its season, number
/// and name. A part is None when the caller does not have it (no extra service request).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BarTitle {
    pub title: Option<String>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub episode_title: Option<String>,
}

impl BarTitle {
    /// A movie, or test content: the title only.
    pub fn movie(title: impl Into<String>) -> Self {
        BarTitle { title: Some(title.into()), ..Default::default() }
    }

    /// Bar text: `片名　第 1 季第 3 集　集名`. Missing parts are left out; empty when nothing is known.
    pub fn text(&self) -> String {
        let ep = match (self.season, self.episode) {
            (Some(s), Some(e)) => Some(format!("第 {s} 季第 {e} 集")),
            (None, Some(e)) => Some(format!("第 {e} 集")),
            _ => None,
        };
        [self.title.clone(), ep, self.episode_title.clone()].into_iter().flatten().filter(|x| !x.trim().is_empty()).collect::<Vec<_>>().join("　")
    }
}

/// A named rectangle of the `[ui] layout` line.
pub(crate) type Named = (&'static str, Rect);

/// `x0,y0..x1,y1` in points, rounded.
fn rect_s(r: Rect) -> String {
    format!("{:.0},{:.0}..{:.0},{:.0}", r.min.x, r.min.y, r.max.x, r.max.y)
}

impl Player {
    /// Control bar: hidden after HIDE_AFTER without mouse movement or key, in a window and in
    /// fullscreen alike, unless paused, ended, a menu is open or the progress bar is dragged
    /// (REQ-PLAY-043, REQ-UX-022).
    /// Logs each change; the cursor hides with the bar. Gives whether the bar shows, and the
    /// time since the last mouse movement.
    pub(crate) fn watch_bar(&mut self, now: Instant) -> (bool, Duration) {
        let idle = now - self.last_move;
        let show_bar = self.bar_stays() || idle < HIDE_AFTER;
        if show_bar != self.bar_shown {
            self.bar_shown = show_bar;
            let what = if show_bar { "shown" } else { "hidden" };
            eprintln!("[ui] t={:.3} epoch={:.3} bar {what} (idle {:.0}ms)", self.secs(now), epoch(), idle.as_secs_f64() * 1000.0);
        }
        if !show_bar {
            self.ctx.set_cursor_icon(CursorIcon::None);
        }
        (show_bar, idle)
    }

    /// The bar does not hide now, whatever the mouse does: paused, ended, a menu is open or the
    /// progress bar is dragged.
    fn bar_stays(&self) -> bool {
        bar_stays(self.view.is_paused(), self.view.ended(), self.menu.is_some(), self.drag.is_some())
    }

    /// When to wake to hide the bar (see `hide_in`). None while the bar stays (TD-BAR-REDRAW):
    /// a mouse event or a key ends that state and repaints, so no timer is needed.
    pub(crate) fn bar_hide_in(&self, show_bar: bool, idle: Duration) -> Option<Duration> {
        hide_in(show_bar, self.bar_stays(), idle)
    }

    /// The control bar, and the back button at `back` (embedded player). Gives the widget
    /// rectangles for the `[ui] layout` line (`log_layout`).
    pub(crate) fn draw_bar(&mut self, ui: &mut egui::Ui, bar: Rect, back: Option<Rect>) -> Vec<Named> {
        let mut rects: Vec<Named> = Vec::new();
        if let Some(r) = back {
            rects.push(("back", r));
            if draw_back(ui, r).clicked() {
                // Leaves fullscreen first; the browse page then releases the license.
                self.close("button");
            }
        }
        let painter = ui.painter().clone();
        painter.rect_filled(bar, 0.0, BAR_BG);
        // Absorb clicks on the empty bar so they do not reach the video.
        ui.interact(bar, Id::unique("bar-bg"), Sense::click());

        // Progress bar (REQ-PLAY-020): a click seeks there; a drag only moves the shown time
        // and seeks once on release.
        let dur = self.view.duration();
        let track = Rect::from_min_max(Pos2::new(bar.left() + 12.0, bar.top() + 8.0), Pos2::new(bar.right() - 12.0, bar.top() + 12.0));
        let seek_resp = ui.interact(track.expand2(Vec2::new(0.0, 6.0)), Id::unique("seek-bar"), Sense::click_and_drag());
        if let Some(d) = dur.filter(|d| *d > 0.0) {
            let at = |p: Pos2| ((p.x - track.left()) / track.width()).clamp(0.0, 1.0) as f64 * d;
            let p = seek_resp.interact_pointer_pos();
            if seek_resp.drag_stopped() {
                if let Some(t) = self.drag.take().or(p.map(at)) {
                    self.seek_to(t, "drag");
                }
            } else if seek_resp.dragged() {
                if let Some(p) = p {
                    self.drag = Some(at(p));
                }
            } else if seek_resp.clicked()
                && let Some(p) = p
            {
                self.seek_to(at(p), "click");
            }
        }
        let pos = self.drag.unwrap_or_else(|| self.view.position().unwrap_or(0.0));
        painter.rect_filled(track, 2.0, TRACK_BG);
        if let Some(d) = dur.filter(|d| *d > 0.0) {
            let x = track.left() + track.width() * (pos / d).clamp(0.0, 1.0) as f32;
            painter.rect_filled(Rect::from_min_max(track.min, Pos2::new(x, track.bottom())), 2.0, ACCENT);
            if seek_resp.hovered() || self.drag.is_some() {
                painter.circle_filled(Pos2::new(x, track.center().y), 6.0, ACCENT);
            }
        }
        if seek_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }

        let row = Rect::from_min_max(Pos2::new(bar.left() + 8.0, bar.top() + 20.0), Pos2::new(bar.right() - 8.0, bar.bottom() - 6.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(Layout::left_to_right(Align::Center)));
        let ui = &mut child;
        let btn = |ui: &mut egui::Ui, text: &str, w: f32| ui.add(egui::Button::new(egui::RichText::new(text).size(18.0)).min_size(Vec2::new(w, 30.0)));

        let paused = self.view.is_paused();
        let play = if self.view.ended() {
            btn(ui, "重播", 52.0)
        } else {
            let b = btn(ui, "", 40.0);
            icon(ui, b.rect, if paused { Icon::Play } else { Icon::Pause });
            b
        };
        rects.push(("play", play.rect));
        if play.clicked() {
            self.toggle_pause("button", Instant::now());
        }
        // Back and forward 10 s (REQ-UX-021): the same step as the left and right keys.
        for (name, which, d) in [("back10", Icon::Back10, -SEEK_STEP), ("fwd10", Icon::Fwd10, SEEK_STEP)] {
            let b = btn(ui, "", 40.0);
            icon(ui, b.rect, which);
            rects.push((name, b.rect));
            if b.clicked() {
                self.step_seek(d, name);
            }
        }
        ui.add_space(8.0);
        let text = format!("{} / {}", fmt_time(pos), dur.map_or("--:--".into(), fmt_time));
        ui.label(egui::RichText::new(text).size(16.0).color(Color32::WHITE).monospace());

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let fs = btn(ui, if self.fullscreen { "視窗" } else { "全螢幕" }, 64.0);
            rects.push(("fullscreen", fs.rect));
            if fs.clicked() {
                self.toggle_fullscreen("button");
            }
            // One audio and subtitle panel (REQ-UX-024); `A` opens it too.
            let panel = btn(ui, "音軌與字幕", 110.0);
            rects.push(("panel", panel.rect));
            if panel.clicked() {
                self.toggle_panel("button");
            }
            self.next_buttons(ui, &mut rects);
            ui.add_space(8.0);
            ui.spacing_mut().slider_width = 110.0;
            let mut v = if self.muted { 0.0 } else { self.volume as f32 };
            let slider = ui.add(egui::Slider::new(&mut v, 0.0..=100.0).step_by(1.0).show_value(false).trailing_fill(true));
            rects.push(("volume", slider.rect));
            if slider.changed() {
                self.muted = false;
                self.volume = v.round() as i32;
                self.apply_volume("slider");
            }
            let mute = btn(ui, "", 40.0);
            icon(ui, mute.rect, if self.muted || self.volume == 0 { Icon::Muted } else { Icon::Speaker });
            rects.push(("mute", mute.rect));
            if mute.clicked() {
                self.toggle_mute("button");
            }
            if self.menu.is_some() {
                self.draw_panel(panel.rect);
            } else {
                self.menu_rect = None;
            }
            // Title and episode (REQ-UX-020) in the space left between the two groups.
            let mid = ui.available_rect_before_wrap().shrink2(Vec2::new(12.0, 0.0));
            if !self.bar_text.is_empty() && mid.width() > 24.0 {
                let label = egui::Label::new(egui::RichText::new(&self.bar_text).size(16.0).color(Color32::WHITE)).truncate();
                rects.push(("title", ui.put(mid, label).rect));
            }
        });
        rects
    }

    /// With `NFVIEW_UI_LAYOUT=1`: one `[ui] layout` line each time it changes. `rects`: the bar
    /// widgets (None: bar hidden). `subs`: the subtitle area after the move above the bar
    /// (REQ-UX-026), in points with one decimal; `none` when no cue shows.
    pub(crate) fn log_layout(&mut self, bar: Rect, rects: Option<&[Named]>, subs: Option<Rect>) {
        if !self.layout_log {
            return;
        }
        let ppp = self.ctx.pixels_per_point();
        let bar = match rects {
            Some(v) => {
                let s: Vec<String> = v.iter().map(|(n, r)| format!("{n}={}", rect_s(*r))).collect();
                format!("bar={} {}", rect_s(bar), s.join(" "))
            }
            None => "bar=hidden".into(),
        };
        let subs = subs.map_or("none".into(), |r| format!("{:.1},{:.1}..{:.1},{:.1}", r.min.x, r.min.y, r.max.x, r.max.y));
        let line = format!("ppp={ppp} {bar} subs={subs}");
        if line != self.last_layout {
            eprintln!("[ui] layout {line}");
            self.last_layout = line;
        }
    }
}

/// Text of the back button (REQ-BRW-024): the keys that do the same.
const BACK_TEXT: &str = "返回（Esc、Q）";
/// Back button: margin from the top left corner, height, padding, room for the arrow.
const BACK_MARGIN: f32 = 16.0;
const BACK_HEIGHT: f32 = 40.0;
const BACK_PAD: f32 = 12.0;
const BACK_ARROW: f32 = 22.0;

fn back_galley(ui: &egui::Ui) -> std::sync::Arc<egui::Galley> {
    ui.painter().layout_no_wrap(BACK_TEXT.to_string(), FontId::proportional(18.0), Color32::WHITE)
}

/// Back button rectangle in the playback area `area`: top left, sized to its text.
pub(crate) fn back_rect(ui: &egui::Ui, area: Rect) -> Rect {
    let w = BACK_PAD + BACK_ARROW + back_galley(ui).size().x + BACK_PAD;
    Rect::from_min_size(area.min + Vec2::splat(BACK_MARGIN), Vec2::new(w, BACK_HEIGHT))
}

/// The back button at `r`: left arrow and `BACK_TEXT`, white on the bar color (text and a
/// neutral icon only).
fn draw_back(ui: &mut egui::Ui, r: Rect) -> egui::Response {
    let resp = ui.interact(r, Id::unique("play-back"), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, 6.0, if resp.hovered() { BACK_HOVER } else { BAR_BG });
    let c = Pos2::new(r.left() + BACK_PAD + BACK_ARROW / 2.0 - 2.0, r.center().y);
    let s = Stroke::new(2.0, Color32::WHITE);
    p.line_segment([Pos2::new(c.x - 7.0, c.y), Pos2::new(c.x + 7.0, c.y)], s);
    p.line_segment([Pos2::new(c.x - 7.0, c.y), Pos2::new(c.x - 1.0, c.y - 6.0)], s);
    p.line_segment([Pos2::new(c.x - 7.0, c.y), Pos2::new(c.x - 1.0, c.y + 6.0)], s);
    let g = back_galley(ui);
    let at = Pos2::new(r.left() + BACK_PAD + BACK_ARROW, r.center().y - g.size().y / 2.0);
    p.galley(at, g, Color32::WHITE);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

#[derive(Clone, Copy)]
enum Icon {
    Play,
    Pause,
    Speaker,
    Muted,
    Back10,
    Fwd10,
}

/// Draw a button icon with shapes (the default fonts have no media symbols).
fn icon(ui: &egui::Ui, r: Rect, which: Icon) {
    let p = ui.painter();
    let c = r.center();
    let col = Color32::WHITE;
    let pt = |x: f32, y: f32| Pos2::new(c.x + x, c.y + y);
    match which {
        Icon::Play => {
            p.add(egui::Shape::convex_polygon(vec![pt(-5.0, -8.0), pt(8.0, 0.0), pt(-5.0, 8.0)], col, Stroke::NONE));
        }
        Icon::Pause => {
            p.rect_filled(Rect::from_min_max(pt(-7.0, -8.0), pt(-2.0, 8.0)), 1.0, col);
            p.rect_filled(Rect::from_min_max(pt(2.0, -8.0), pt(7.0, 8.0)), 1.0, col);
        }
        Icon::Speaker | Icon::Muted => {
            p.add(egui::Shape::convex_polygon(vec![pt(-9.0, -3.0), pt(-5.0, -3.0), pt(0.0, -8.0), pt(0.0, 8.0), pt(-5.0, 3.0), pt(-9.0, 3.0)], col, Stroke::NONE));
            let s = Stroke::new(1.8, col);
            if matches!(which, Icon::Muted) {
                p.line_segment([pt(3.0, -4.0), pt(10.0, 4.0)], s);
                p.line_segment([pt(3.0, 4.0), pt(10.0, -4.0)], s);
            } else {
                p.line_segment([pt(3.0, -3.0), pt(3.0, 3.0)], s);
                p.line_segment([pt(6.5, -6.0), pt(6.5, 6.0)], s);
                p.line_segment([pt(10.0, -8.0), pt(10.0, 8.0)], s);
            }
        }
        Icon::Back10 | Icon::Fwd10 => {
            // An open circle with an arrow head at the top, turning left (back) or right
            // (forward), and "10" inside.
            let dir = if matches!(which, Icon::Back10) { -1.0 } else { 1.0 };
            let r = 11.0;
            let at = |deg: f32| {
                let a = deg.to_radians();
                pt(dir * r * a.sin(), -r * a.cos())
            };
            let arc: Vec<Pos2> = (0..=20).map(|k| at(60.0 + 300.0 * k as f32 / 20.0)).collect();
            p.add(egui::Shape::line(arc, Stroke::new(1.8, col)));
            let top = at(360.0);
            p.add(egui::Shape::convex_polygon(vec![top + Vec2::new(-dir, -5.0), top + Vec2::new(5.0 * dir, 0.0), top + Vec2::new(-dir, 5.0)], col, Stroke::NONE));
            p.text(c + Vec2::new(0.0, 1.0), egui::Align2::CENTER_CENTER, "10", FontId::proportional(10.0), col);
        }
    }
}

/// The bar stays shown: paused, ended, a menu is open or the progress bar is dragged.
fn bar_stays(paused: bool, ended: bool, menu: bool, drag: bool) -> bool {
    paused || ended || menu || drag
}

/// Bar shown and free to hide: wait until `idle` reaches HIDE_AFTER, plus 5 ms so the check
/// falls after it. None: the bar is hidden already, or it `stays`.
fn hide_in(show_bar: bool, stays: bool, idle: Duration) -> Option<Duration> {
    (show_bar && !stays).then(|| HIDE_AFTER.saturating_sub(idle) + Duration::from_millis(5))
}

/// `m:ss`, or `h:mm:ss` from one hour.
pub(crate) fn fmt_time(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_format() {
        assert_eq!(fmt_time(0.0), "0:00");
        assert_eq!(fmt_time(59.9), "0:59");
        assert_eq!(fmt_time(888.05), "14:48");
        assert_eq!(fmt_time(3725.0), "1:02:05");
        assert_eq!(fmt_time(-1.0), "0:00");
    }

    #[test]
    fn bar_hide_wait() {
        let idle = Duration::from_secs(1);
        // Paused, ended, menu open, progress bar dragged: no wake to hide (TD-BAR-REDRAW).
        for (paused, ended, menu, drag) in [(true, false, false, false), (false, true, false, false), (false, false, true, false), (false, false, false, true)] {
            assert_eq!(hide_in(true, bar_stays(paused, ended, menu, drag), idle), None);
            // Long idle too: this was the 5 ms repaint loop.
            assert_eq!(hide_in(true, bar_stays(paused, ended, menu, drag), Duration::from_secs(10)), None);
        }
        // Playing, idle 1 s: hide in 2 s (and 5 ms).
        assert_eq!(hide_in(true, bar_stays(false, false, false, false), idle), Some(Duration::from_millis(2005)));
        // Past HIDE_AFTER but not yet hidden: check again in 5 ms.
        assert_eq!(hide_in(true, false, Duration::from_secs(4)), Some(Duration::from_millis(5)));
        // Bar hidden already: nothing to wait for.
        assert_eq!(hide_in(false, false, idle), None);
    }

    #[test]
    fn bar_title_text() {
        assert_eq!(BarTitle::default().text(), "");
        assert_eq!(BarTitle::movie("Sintel").text(), "Sintel");
        let ep = BarTitle { title: Some("影集".into()), season: Some(1), episode: Some(3), episode_title: Some("集名".into()) };
        assert_eq!(ep.text(), "影集　第 1 季第 3 集　集名");
        let no_name = BarTitle { episode_title: Some(" ".into()), ..ep.clone() };
        assert_eq!(no_name.text(), "影集　第 1 季第 3 集");
        assert_eq!(BarTitle { title: None, season: None, ..ep }.text(), "第 3 集　集名");
    }
}
