//! Player control bar (moved from ui.rs, TD-UI-PLAYER-SPLIT): buttons, progress bar, the
//! `[ui] layout` line, the back button of the embedded player, and when the bar shows.

use crate::player_menu::MenuKind;
use crate::ui::{epoch, Player};
use eframe::egui::{self, Align, Color32, CursorIcon, FontId, Id, Layout, Pos2, Rect, Sense, Stroke, Vec2};
use std::time::{Duration, Instant};

/// Fullscreen: the control bar and the cursor hide after the mouse is still this long.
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

impl Player {
    /// Control bar: always in a window; in fullscreen hidden after HIDE_AFTER without
    /// mouse movement, unless paused or a menu is open (REQ-PLAY-043).
    /// Logs each change; the cursor hides with the bar. Gives whether the bar shows, and the
    /// time since the last mouse movement.
    pub(crate) fn watch_bar(&mut self, now: Instant) -> (bool, Duration) {
        let idle = now - self.last_move;
        let show_bar = !self.fullscreen || self.view.is_paused() || self.view.ended() || self.menu.is_some() || self.drag.is_some() || idle < HIDE_AFTER;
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

    /// Fullscreen with the bar shown, playing, no menu: wait to hide the bar after `idle`.
    pub(crate) fn bar_hide_in(&self, show_bar: bool, idle: Duration) -> Option<Duration> {
        (self.fullscreen && show_bar && !self.view.is_paused() && self.menu.is_none()).then(|| HIDE_AFTER.saturating_sub(idle) + Duration::from_millis(5))
    }

    /// The control bar, and the back button at `back` (embedded player).
    pub(crate) fn draw_bar(&mut self, ui: &mut egui::Ui, bar: Rect, back: Option<Rect>) {
        let mut rects: Vec<(&str, Rect)> = Vec::new();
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
        ui.add_space(8.0);
        let text = format!("{} / {}", fmt_time(pos), dur.map_or("--:--".into(), fmt_time));
        ui.label(egui::RichText::new(text).size(16.0).color(Color32::WHITE).monospace());

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let fs = btn(ui, if self.fullscreen { "視窗" } else { "全螢幕" }, 64.0);
            rects.push(("fullscreen", fs.rect));
            if fs.clicked() {
                self.toggle_fullscreen("button");
            }
            let audio = btn(ui, "音軌", 52.0);
            rects.push(("audio", audio.rect));
            if audio.clicked() {
                self.open_menu(MenuKind::Audio);
            }
            let sub_label = match self.sel {
                Some(i) => format!("字幕 {}", self.subs[i].lang),
                None => "字幕 關閉".into(),
            };
            // Fixed width, so the slider does not move when the language changes.
            let subs = btn(ui, &sub_label, 100.0);
            rects.push(("subs", subs.rect));
            if subs.clicked() {
                self.open_menu(MenuKind::Subs);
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
            if let Some(m) = &self.menu {
                let anchor = if m.kind == MenuKind::Subs { subs.rect } else { audio.rect };
                self.draw_menu(anchor);
            } else {
                self.menu_rect = None;
            }
        });

        if self.layout_log {
            let ppp = ui.ctx().pixels_per_point();
            let s: Vec<String> = rects.iter().map(|(n, r)| format!("{n}={:.0},{:.0}..{:.0},{:.0}", r.min.x, r.min.y, r.max.x, r.max.y)).collect();
            let line = format!("ppp={ppp} bar={:.0},{:.0}..{:.0},{:.0} {}", bar.min.x, bar.min.y, bar.max.x, bar.max.y, s.join(" "));
            if line != self.last_layout {
                eprintln!("[ui] layout {line}");
                self.last_layout = line;
            }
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
    }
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
}
