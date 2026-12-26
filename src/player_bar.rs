//! Player control bar (moved from ui.rs, TD-UI-PLAYER-SPLIT): buttons, progress bar, the
//! `[ui] layout` line, the back button of the embedded player, and when the bar shows.
//! UX-BAR: title and episode (REQ-UX-020), back and forward 10 s (REQ-UX-021), the same
//! auto-hide in a window and in fullscreen (REQ-UX-022), one audio and subtitle panel button
//! (REQ-UX-024). UX-SPEED: the playback speed button between the panel button and
//! fullscreen (REQ-STY-008, REQ-UX-025).

use crate::theme::player_skip::{AD_BADGE_PAD, AD_GAP, BG as AD_BADGE_BG, TEXT as AD_BADGE_TEXT};
use crate::theme::player::{bar_style, BarStyle, BACK_HOVER, BAR_BG, BAR_TEXT, BUTTON_HOVER_BG, BUTTON_PRESS_BG, ICON, KNOB, RADIUS_BACK, RADIUS_EPISODES_ICON, RADIUS_PAUSE_ICON, TRACK_BUFFERED, TRACK_PLAYED};
use crate::player_menu::MenuKind;
use crate::player_keys::SEEK_STEP;
use crate::ui::{epoch, Player};
use crate::youtube_ads::{AdView, SkipUi};
use crate::youtube_catalog::Chapter;
use eframe::egui::{self, Color32, CursorIcon, FontId, Id, Pos2, Rect, Sense, Stroke, Vec2};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Re-exported for `ui.rs` (TD-UI-THEME).
pub(crate) use crate::theme::player::{ACCENT, SLIDER_RAIL, TRACK_BG};

/// The control bar and the cursor hide after the mouse is still (and no key is pressed) this
/// long, in a window and in fullscreen (REQ-UX-022).
const HIDE_AFTER: Duration = Duration::from_secs(3);

/// Control bar rectangle: the bottom of the playback area `area`, as high as the bar style of
/// its width (`BarStyle::height`, UX-STYLE-PLAYER).
pub(crate) fn bar_rect(area: Rect) -> Rect {
    let h = bar_style(area.width()).height();
    Rect::from_min_max(Pos2::new(area.left(), area.bottom() - h), area.max)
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

    /// Whether the bar shows at `now`, as `watch_bar` decides it (the skip buttons).
    pub(crate) fn bar_visible(&self, now: Instant) -> bool {
        !self.start_loading && (self.bar_stays() || now - self.last_move < HIDE_AFTER)
    }

    /// The bar does not hide now, whatever the mouse does: paused, ended, a menu (the panel,
    /// the speed menu or the right-click menu) is open or the progress bar is dragged.
    fn bar_stays(&self) -> bool {
        bar_stays(self.view.is_paused(), self.view.ended(), self.menu.is_some() || self.ctxmenu.is_open(), self.drag.is_some(), self.ad_stage.is_some())
    }

    /// When to wake to hide the bar (see `hide_in`). None while the bar stays (TD-BAR-REDRAW):
    /// a mouse event or a key ends that state and repaints, so no timer is needed.
    pub(crate) fn bar_hide_in(&self, show_bar: bool, idle: Duration) -> Option<Duration> {
        hide_in(show_bar, self.bar_stays(), idle)
    }

    /// The control bar, and the back button at `back` (embedded player). Gives the widget
    /// rectangles for the `[ui] layout` line (`log_layout`). Layout: `docs/design/UX-STYLE-PLAYER.md`.
    pub(crate) fn draw_bar(&mut self, ui: &mut egui::Ui, bar: Rect, back: Option<Rect>) -> Vec<Named> {
        let st = bar_style(bar.width());
        let mut rects: Vec<Named> = Vec::new();
        if let Some(r) = back {
            rects.push(("back", r));
            if draw_back(ui, r, st).clicked() {
                // Leaves fullscreen first; the browse page then releases the license.
                self.close("button");
            }
        }
        let painter = ui.painter().clone();
        painter.rect_filled(bar, 0.0, BAR_BG);
        // Absorb clicks on the empty bar so they do not reach the video.
        ui.interact(bar, Id::unique("bar-bg"), Sense::click());

        let row = row_rect(bar, st);
        // Remaining time, right of the track (REQ-STY-008). Its box is as wide as the duration
        // text, so the track does not change length while the time counts down.
        let dur = self.view.duration().filter(|d| *d > 0.0);
        let time_font = FontId::proportional(st.font_time);
        let widest = painter.layout_no_wrap(dur.map_or("--:--".into(), fmt_time), time_font.clone(), BAR_TEXT);
        let cy = row.top() - st.track_gap;
        // Top on a whole point, so an odd track height is not split over 2 pixel rows.
        let top = (cy - st.track_h / 2.0).floor();
        // Right of the time: the title of the chapter (REQ-YT-067 (b)). An ad has none: the track is
        // the ad then.
        let key = ChapterKey { dur, row, time_w: widest.size().x, font: st.font_time, ppp: ui.ctx().pixels_per_point(), on: !self.in_ad() && dur.is_some() };
        let cb = match &self.chapter_bar {
            Some(c) if c.key == key => c.clone(),
            _ => {
                #[cfg(test)]
                {
                    self.chapter_builds += 1;
                }
                let c = Arc::new(ChapterBar::new(&self.chapters, key, top, st, &painter));
                self.chapter_bar = Some(c.clone());
                c
            }
        };
        let (time_right, track) = (cb.time_right, cb.track);
        let time = Rect::from_min_max(Pos2::new(time_right - widest.size().x, cy - widest.size().y / 2.0), Pos2::new(time_right, cy + widest.size().y / 2.0));
        let cy = track.center().y;
        rects.push(("track", track));

        // Progress bar (REQ-PLAY-020): a click seeks there; a drag only moves the shown time
        // and seeks once on release.
        // An ad has no seek: the track only shows the progress (Y-ADS-PLAY design, section 2).
        let ad = self.ad_view();
        let seek_sense = if ad.is_some() { Sense::hover() } else { Sense::click_and_drag() };
        let seek_resp = ui.interact(track.expand2(Vec2::new(0.0, st.track_hit)), Id::unique("seek-bar"), seek_sense);
        if let Some(d) = dur.filter(|_| ad.is_none()) {
            let at = |p: Pos2| ((p.x - track.left()) / track.width()).clamp(0.0, 1.0) as f64 * d;
            match seek_input(&seek_resp) {
                SeekInput::Release(p) => {
                    if let Some(t) = self.drag.take().or(p.map(at)) {
                        self.seek_to(t, "drag");
                    }
                }
                SeekInput::Drag(p) => self.drag = Some(at(p)),
                SeekInput::Click(p) => self.seek_to(at(p), "click"),
                SeekInput::None => {}
            }
        }
        let pos = self.drag.unwrap_or_else(|| self.view.position().unwrap_or(0.0));
        // Bottom to top (PLAY-BUFFER-BAR): the track, the buffered part from 0, the played part.
        // In one piece, or one for each chapter (REQ-YT-067 (a)).
        let fill = |to: f32, c: Color32| {
            for s in cb.segs.iter().filter(|s| s.left() < to) {
                painter.rect_filled(s.with_max_x(s.right().min(to)), st.track_radius, c);
            }
        };
        fill(track.right(), TRACK_BG);
        if let Some(d) = dur {
            let x_of = |t: f64| track.left() + track.width() * (t / d).clamp(0.0, 1.0) as f32;
            if let Some(b) = self.view.buffered_end() {
                fill(x_of(b), TRACK_BUFFERED);
            }
            let x = x_of(pos);
            fill(x, TRACK_PLAYED);
            // Not in the `[ui] layout` line: it moves while playing (the line gives its size).
            if ad.is_none() {
                painter.circle_filled(Pos2::new(x, cy), st.knob / 2.0, KNOB);
            }
        }
        if seek_resp.hovered() && ad.is_none() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let left = dur.map_or("--:--".into(), |d| fmt_time(d - pos));
        painter.text(time.right_center(), egui::Align2::RIGHT_CENTER, left, time_font, BAR_TEXT);
        rects.push(("time", time));
        if let Some((_, title)) = chapter_at(&cb.titles, pos) {
            let r = Rect::from_min_max(Pos2::new(time.right() + st.time_gap, time.top()), Pos2::new(row.right(), time.bottom()));
            let label = egui::Label::new(egui::RichText::new(title).size(st.font_time).color(BAR_TEXT)).truncate().selectable(false);
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
            ui.add(label);
            rects.push(("chapter", r));
        }

        // Left side, left to right (REQ-STY-008): play or pause, back and forward 10 s, volume.
        let ended = self.view.ended();
        let (play_icon, play_tip) = match (ended, self.view.is_paused()) {
            (true, _) => (Icon::Replay, "重播"),
            (false, true) => (Icon::Play, "播放（空白鍵、K）"),
            (false, false) => (Icon::Pause, "暫停（空白鍵、K）"),
        };
        let muted = self.muted || self.volume == 0;
        let left_slots = [
            Slot { name: "play", icon: play_icon, tip: play_tip, gap: st.gap, disabled: false },
            Slot { name: "back10", icon: Icon::Back10, tip: "倒退 10 秒（←、J）", gap: st.gap, disabled: ad.is_some() },
            Slot { name: "fwd10", icon: Icon::Fwd10, tip: "快轉 10 秒（→、L）", gap: st.gap, disabled: ad.is_some() },
            Slot { name: "mute", icon: if muted { Icon::Muted } else { Icon::Speaker }, tip: if muted { "取消靜音（M）" } else { "靜音（M）" }, gap: st.gap, disabled: false },
        ];
        let mut x = row.left();
        let mut left_end = x;
        for s in left_slots {
            let r = Rect::from_min_size(Pos2::new(x, row.top()), Vec2::splat(st.button));
            rects.push((s.name, r));
            if icon_button(ui, r, s, st).clicked() {
                match s.name {
                    "play" => self.toggle_pause("button", Instant::now()),
                    // Back and forward 10 s (REQ-UX-021): the same step as the left and right keys.
                    "back10" => self.step_seek(-SEEK_STEP, "back10"),
                    "fwd10" => self.step_seek(SEEK_STEP, "fwd10"),
                    _ => self.toggle_mute("button"),
                }
            }
            left_end = r.right();
            x = r.right() + s.gap;
        }
        // The volume slider is part of the volume item, right of the mute button.
        let slider_r = Rect::from_min_size(Pos2::new(left_end + st.slider_gap, row.top()), Vec2::new(st.slider_w, st.button));
        let mut v = if self.muted { 0.0 } else { self.volume as f32 };
        let slider = ui.scope_builder(egui::UiBuilder::new().max_rect(slider_r).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            ui.spacing_mut().slider_width = st.slider_w;
            ui.add(egui::Slider::new(&mut v, 0.0..=100.0).step_by(1.0).show_value(false).trailing_fill(true))
        });
        let slider = slider.inner;
        rects.push(("volume", slider.rect));
        // Left button and keys only: a right press or drag leaves the volume (REQ-UX-073).
        if slider.changed() && !ui.input(|i| other_button(&i.pointer)) {
            self.muted = false;
            self.volume = v.round() as i32;
            self.apply_volume("slider");
        }
        left_end = slider.rect.right();

        // Right side, right to left (REQ-STY-008): fullscreen, speed, audio and subtitles,
        // episodes, next episode. Missing functions have no slot, so the other buttons move
        // right.
        let (has_next, has_episodes) = self.next_slots();
        let mut right_slots = vec![if self.fullscreen {
            Slot { name: "fullscreen", icon: Icon::ExitFullscreen, tip: "離開全螢幕（F、Esc）", gap: st.gap, disabled: false }
        } else {
            Slot { name: "fullscreen", icon: Icon::Fullscreen, tip: "全螢幕（F）", gap: st.gap, disabled: false }
        }];
        // Playback speed (UX-SPEED, REQ-UX-025); `S` opens its menu too.
        right_slots.push(Slot { name: "speed", icon: Icon::Speed, tip: "播放速度（S、<、>）", gap: st.gap, disabled: ad.is_some() });
        // Quality menu (Y-QUALITY-MENU, REQ-YT-091): only with a choice; `H` opens it too.
        if self.quality_choices().len() >= 2 {
            right_slots.push(Slot { name: "quality", icon: Icon::Quality, tip: "畫質（H）", gap: st.gap, disabled: false });
        }
        // One audio and subtitle panel (REQ-UX-024); `A` opens it too. A wider gap on its left.
        right_slots.push(Slot { name: "panel", icon: Icon::Panel, tip: "音軌與字幕（A）", gap: st.gap_panel, disabled: ad.is_some() });
        if has_episodes {
            right_slots.push(Slot { name: "episodes", icon: Icon::Episodes, tip: "選集（E）", gap: st.gap, disabled: false });
        }
        if has_next {
            right_slots.push(Slot { name: "next", icon: Icon::Next, tip: "下一集（N）", gap: st.gap, disabled: false });
        }
        let mut x = row.right();
        let mut right_start = x;
        let (mut panel, mut speed, mut quality) = (None, None, None);
        for s in right_slots {
            let r = Rect::from_min_size(Pos2::new(x - st.button, row.top()), Vec2::splat(st.button));
            rects.push((s.name, r));
            let clicked = icon_button(ui, r, s, st).clicked();
            match s.name {
                "fullscreen" if clicked => self.toggle_fullscreen("button"),
                "panel" => {
                    panel = Some(r);
                    if clicked {
                        self.toggle_panel("button");
                    }
                }
                "speed" => {
                    speed = Some(r);
                    if clicked {
                        self.open_menu(MenuKind::Speed);
                    }
                }
                "quality" => {
                    quality = Some(r);
                    if clicked {
                        self.open_menu(MenuKind::Quality);
                    }
                }
                "episodes" if clicked => self.next_click(false),
                "next" if clicked => self.next_click(true),
                _ => {}
            }
            right_start = r.left();
            x = r.left() - s.gap;
        }
        // The open menu above its button: the speed menu, or the panel.
        let anchor = match self.menu.as_ref().map(|m| m.kind) {
            Some(MenuKind::Speed) => speed.map(|r| (r, MenuKind::Speed)),
            Some(MenuKind::Quality) => quality.map(|r| (r, MenuKind::Quality)),
            Some(_) => panel.map(|r| (r, MenuKind::Subs)),
            None => None,
        };
        match anchor {
            Some((r, MenuKind::Speed)) => self.draw_speed_menu(r),
            Some((r, MenuKind::Quality)) => self.draw_quality_menu(r),
            Some((r, _)) => self.draw_panel(r),
            None => self.menu_rect = None,
        }

        // Title and episode (REQ-UX-020) centred in the space left between the two sides.
        let mid = Rect::from_min_max(Pos2::new(left_end + st.gap, row.top()), Pos2::new(right_start - st.gap, row.bottom()));
        if let Some(v) = &ad {
            // The ad label takes the place of the title (design section 3).
            if let Some(r) = draw_ad_label(ui, mid, st, v) {
                rects.push(("ad_label", r));
            }
            if v.skip != SkipUi::None {
                rects.push(("ad_skip", ad_skip_rect(bar)));
            }
        } else if !self.bar_text.is_empty() && mid.width() > 24.0 {
            let font = FontId::proportional(st.font_title);
            let size = painter.layout_no_wrap(self.bar_text.clone(), font, BAR_TEXT).size();
            let r = Rect::from_center_size(mid.center(), Vec2::new(size.x.min(mid.width()), size.y));
            let label = egui::Label::new(egui::RichText::new(&self.bar_text).size(st.font_title).color(BAR_TEXT)).truncate();
            rects.push(("title", ui.put(r, label).rect));
        }
        rects
    }

    /// With `NFVIEW_UI_LAYOUT=1`: one `[ui] layout` line each time it changes. `rects`: the bar
    /// widgets (None: bar hidden). `subs`: the subtitle area after the move above the bar
    /// (REQ-UX-026), in points with one decimal; `none` when no cue shows. `buffered`:
    /// `View::buffered_end` in seconds, `none` when not known (PLAY-BUFFER-BAR).
    pub(crate) fn log_layout(&mut self, bar: Rect, rects: Option<&[Named]>, subs: Option<Rect>) {
        if !self.layout_log {
            return;
        }
        let ppp = self.ctx.pixels_per_point();
        let style = rects.map_or(String::new(), |_| format!(" {}", style_s(bar.width())));
        let bar = match rects {
            Some(v) => {
                let segs = self.chapter_bar.as_ref().filter(|c| !c.titles.is_empty()).map_or(String::new(), |c| format!(" segments={}", c.segs.len()));
                let s: Vec<String> = v.iter().map(|(n, r)| format!("{n}={}", rect_s(*r))).collect();
                format!("bar={} {}", rect_s(bar), s.join(" ")) + &segs
            }
            None => "bar=hidden".into(),
        };
        let subs = subs.map_or("none".into(), |r| format!("{:.1},{:.1}..{:.1},{:.1}", r.min.x, r.min.y, r.max.x, r.max.y));
        let buffered = self.view.buffered_end().map_or("none".into(), |b| format!("{b:.3}"));
        let line = format!("ppp={ppp} {bar}{style} subs={subs} buffered={buffered}");
        if line != self.last_layout {
            eprintln!("[ui] layout {line}");
            self.last_layout = line;
        }
    }
}

/// Back button tooltip (REQ-BRW-024): the keys that do the same.
const BACK_TIP: &str = "返回（Esc、Q）";

/// Back button rectangle in the playback area `area`: top left, the size of a bar button
/// (REQ-STY-008).
pub(crate) fn back_rect(area: Rect) -> Rect {
    let st = bar_style(area.width());
    Rect::from_min_size(area.min + Vec2::splat(st.back_edge), Vec2::splat(st.button))
}

/// Button row of the control bar `bar`: `edge_x` from the left and right, `edge_bottom` above
/// the bottom, one button high.
fn row_rect(bar: Rect, st: &BarStyle) -> Rect {
    let bottom = bar.bottom() - st.edge_bottom;
    Rect::from_min_max(Pos2::new(bar.left() + st.edge_x, bottom - st.button), Pos2::new(bar.right() - st.edge_x, bottom))
}

/// `[ui] layout` style token: band, track height, knob, font sizes and colours (REQ-STY-008
/// acceptance), for the bar of width `w`.
fn style_s(w: f32) -> String {
    let st = bar_style(w);
    let c = |c: Color32| format!("{:02x}{:02x}{:02x}", c.r(), c.g(), c.b());
    format!(
        "style=band={},track_h={},knob={},font_time={},font_title={},icon={},track_bg={},played={},knob_c={}",
        crate::theme::band(w),
        st.track_h,
        st.knob,
        st.font_time,
        st.font_title,
        c(ICON),
        c(TRACK_BG),
        c(TRACK_PLAYED),
        c(KNOB)
    )
}

/// The back button at `r`: a left arrow on the bar colour, its keys as the tooltip.
fn draw_back(ui: &mut egui::Ui, r: Rect, st: &BarStyle) -> egui::Response {
    let resp = ui.interact(r, Id::unique("play-back"), Sense::click());
    ui.painter().rect_filled(r, RADIUS_BACK, if resp.hovered() { BACK_HOVER } else { BAR_BG });
    paint_icon(ui.painter(), r.center(), st, Icon::Back);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.on_hover_text(BACK_TIP)
}

/// One control bar button: its name in the `[ui] layout` line, icon, tooltip, and the gap to
/// the next button on its side (left side: right of it; right side: left of it).
#[derive(Clone, Copy)]
struct Slot {
    name: &'static str,
    icon: Icon,
    tip: &'static str,
    gap: f32,
    /// An ad: the button stays in its place, dimmed, and does nothing (Y-ADS-PLAY design, section 2).
    disabled: bool,
}

/// A control bar button at `r`: the icon, a round fill under the mouse and while pressed
/// (`docs/design/UX-STYLE-PLAYER.md` 5), the tooltip.
fn icon_button(ui: &mut egui::Ui, r: Rect, s: Slot, st: &BarStyle) -> egui::Response {
    if s.disabled {
        let resp = ui.interact(r, Id::unique(("bar-button", s.name)), Sense::hover());
        let mut p = ui.painter().clone();
        p.multiply_opacity(DISABLED_OPACITY);
        paint_icon(&p, r.center(), st, s.icon);
        return resp;
    }
    let resp = ui.interact(r, Id::unique(("bar-button", s.name)), Sense::click());
    let p = ui.painter();
    if resp.is_pointer_button_down_on() {
        p.circle_filled(r.center(), r.width() / 2.0, BUTTON_PRESS_BG);
    } else if resp.hovered() {
        p.circle_filled(r.center(), r.width() / 2.0, BUTTON_HOVER_BG);
    }
    paint_icon(p, r.center(), st, s.icon);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.on_hover_text(s.tip)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Icon {
    Play,
    Pause,
    Replay,
    Back10,
    Fwd10,
    Speaker,
    Muted,
    Next,
    Episodes,
    Panel,
    Speed,
    Quality,
    Fullscreen,
    ExitFullscreen,
    Back,
}

/// Draw an icon centred at `c` with shapes (the default fonts have no media symbols; no image
/// files, no service icons). Coordinates are in units of the icon half width `st.icon`, y down
/// (`docs/design/UX-STYLE-PLAYER.md` 4).
fn paint_icon(p: &egui::Painter, c: Pos2, st: &BarStyle, which: Icon) {
    let h = st.icon;
    let col = ICON;
    let pt = |x: f32, y: f32| Pos2::new(c.x + x * h, c.y + y * h);
    let s = Stroke::new(st.icon_stroke, col);
    let fill = |v: Vec<Pos2>| p.add(egui::Shape::convex_polygon(v, col, Stroke::NONE));
    let line = |v: Vec<Pos2>| p.add(egui::Shape::line(v, s));
    // An open circle with an arrow head at the top, turning left (`dir` -1) or right (1).
    let circle_arrow = |dir: f32| {
        let r = 0.85;
        let at = |deg: f32| {
            let a = deg.to_radians();
            pt(dir * r * a.sin(), -r * a.cos())
        };
        line((0..=24).map(|k| at(60.0 + 300.0 * k as f32 / 24.0)).collect());
        let top = at(360.0);
        let u = 0.4 * h;
        fill(vec![top + Vec2::new(-0.1 * dir * h, -u), top + Vec2::new(0.4 * dir * h, 0.0), top + Vec2::new(-0.1 * dir * h, u)]);
    };
    match which {
        Icon::Play => {
            fill(vec![pt(-0.6, -0.85), pt(0.85, 0.0), pt(-0.6, 0.85)]);
        }
        Icon::Pause => {
            p.rect_filled(Rect::from_min_max(pt(-0.7, -0.85), pt(-0.2, 0.85)), RADIUS_PAUSE_ICON, col);
            p.rect_filled(Rect::from_min_max(pt(0.2, -0.85), pt(0.7, 0.85)), RADIUS_PAUSE_ICON, col);
        }
        Icon::Replay => circle_arrow(-1.0),
        Icon::Back10 | Icon::Fwd10 => {
            circle_arrow(if which == Icon::Back10 { -1.0 } else { 1.0 });
            p.text(pt(0.0, 0.08), egui::Align2::CENTER_CENTER, "10", FontId::proportional(st.font_icon_10), col);
        }
        Icon::Speaker | Icon::Muted => {
            fill(vec![pt(-0.95, -0.32), pt(-0.5, -0.32), pt(0.0, -0.8), pt(0.0, 0.8), pt(-0.5, 0.32), pt(-0.95, 0.32)]);
            if which == Icon::Muted {
                line(vec![pt(0.3, -0.35), pt(0.95, 0.35)]);
                line(vec![pt(0.3, 0.35), pt(0.95, -0.35)]);
            } else {
                // 2 sound waves: arcs around the speaker mouth.
                for r in [0.45, 0.85] {
                    let arc = (0..=12).map(|k| {
                        let a = (-50.0 + 100.0 * k as f32 / 12.0f32).to_radians();
                        pt(0.05 + r * a.cos(), r * a.sin())
                    });
                    line(arc.collect());
                }
            }
        }
        Icon::Next => {
            fill(vec![pt(-0.75, -0.75), pt(0.45, 0.0), pt(-0.75, 0.75)]);
            p.rect_filled(Rect::from_min_max(pt(0.5, -0.75), pt(0.75, 0.75)), 0.0, col);
        }
        Icon::Episodes => {
            // A front card, and 2 cards behind it (top and right edges only).
            p.rect_stroke(Rect::from_min_max(pt(-0.9, -0.3), pt(0.5, 0.8)), RADIUS_EPISODES_ICON, s, egui::StrokeKind::Middle);
            line(vec![pt(-0.65, -0.55), pt(0.75, -0.55), pt(0.75, 0.55)]);
            line(vec![pt(-0.4, -0.8), pt(1.0, -0.8), pt(1.0, 0.3)]);
        }
        Icon::Panel => {
            // A speech bubble with 2 text lines.
            p.rect_stroke(Rect::from_min_max(pt(-0.95, -0.75), pt(0.95, 0.5)), st.radius_bubble, s, egui::StrokeKind::Middle);
            line(vec![pt(-0.55, 0.5), pt(-0.7, 0.9), pt(-0.2, 0.5)]);
            line(vec![pt(-0.6, -0.3), pt(0.6, -0.3)]);
            line(vec![pt(-0.6, 0.08), pt(0.3, 0.08)]);
        }
        Icon::Speed => {
            // A half-circle gauge with one needle (`docs/design/UX-STYLE-PLAYER.md` 4).
            let cy = 0.35;
            let r = 0.85;
            line((0..=24).map(|k| {
                let a = std::f32::consts::PI * (1.0 + k as f32 / 24.0);
                pt(r * a.cos(), cy + r * a.sin())
            })
            .collect());
            let a = (-60f32).to_radians();
            line(vec![pt(0.0, cy), pt(0.6 * a.cos(), cy + 0.6 * a.sin())]);
            p.circle_filled(pt(0.0, cy), 0.14 * h, col);
        }
        Icon::Quality => {
            // A rounded frame with "HD" in it.
            p.rect_stroke(Rect::from_min_max(pt(-0.95, -0.65), pt(0.95, 0.65)), st.radius_bubble, s, egui::StrokeKind::Middle);
            p.text(pt(0.0, 0.04), egui::Align2::CENTER_CENTER, "HD", FontId::proportional(st.font_icon_10), col);
        }
        Icon::Fullscreen | Icon::ExitFullscreen => {
            // 4 corner brackets, open to the outside (enter) or to the inside (exit).
            let (o, i) = if which == Icon::Fullscreen { (0.85, 0.35) } else { (0.35, 0.85) };
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                line(vec![pt(sx * i, sy * o), pt(sx * o, sy * o), pt(sx * o, sy * i)]);
            }
        }
        Icon::Back => {
            line(vec![pt(-0.8, 0.0), pt(0.8, 0.0)]);
            line(vec![pt(-0.15, -0.65), pt(-0.8, 0.0), pt(-0.15, 0.65)]);
        }
    }
}

/// What the pointer did on the progress bar, left button only: a right or middle press, drag
/// or release does not seek (REQ-UX-073, REQ-UX-076: right is no left action).
#[derive(Clone, Copy, Debug, PartialEq)]
enum SeekInput {
    None,
    /// Dragged to here: show that time, no seek yet.
    Drag(Pos2),
    /// The drag ended (seek to the time shown, or to here).
    Release(Option<Pos2>),
    /// Clicked here: seek.
    Click(Pos2),
}

fn seek_input(r: &egui::Response) -> SeekInput {
    let p = r.interact_pointer_pos();
    if r.drag_stopped_by(egui::PointerButton::Primary) {
        SeekInput::Release(p)
    } else if r.dragged_by(egui::PointerButton::Primary) {
        p.map_or(SeekInput::None, SeekInput::Drag)
    } else if r.clicked() {
        p.map_or(SeekInput::None, SeekInput::Click)
    } else {
        SeekInput::None
    }
}

/// Another button than the left one is down or went up, the left one is not: the egui slider
/// takes any button, so its change is dropped then.
fn other_button(p: &egui::PointerState) -> bool {
    !(p.primary_down() || p.primary_released()) && (p.any_down() || p.any_released())
}

/// The room between 2 chapters on the progress bar, and the most width of the chapter title as a
/// share of the button row (docs/design/Y-POPUP-PLAY.md 4, 5).
const CHAPTER_GAP: f32 = 2.0;
const CHAPTER_MAX_W: f32 = 0.25;

/// What the chapters' part of the bar is made from, next to the chapters: a change makes it again.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ChapterKey {
    dur: Option<f64>,
    row: Rect,
    /// The width of the time box.
    time_w: f32,
    font: f32,
    ppp: f32,
    /// False: no chapters now (an ad, or no length).
    on: bool,
}

/// The progress track and the chapters on it, kept from frame to frame (`Player::chapter_bar`).
pub(crate) struct ChapterBar {
    key: ChapterKey,
    /// The start second and the text of each chapter.
    titles: Vec<(u64, String)>,
    /// The right end of the time.
    time_right: f32,
    track: Rect,
    /// One piece without chapters.
    segs: Vec<Rect>,
}

impl ChapterBar {
    /// The title box is as wide as the longest title, so the track keeps its length at the next
    /// chapter.
    fn new(chapters: &[Chapter], key: ChapterKey, top: f32, st: &BarStyle, painter: &egui::Painter) -> ChapterBar {
        let chapters = if key.on { chapters } else { &[] };
        let titles: Vec<_> = chapters.iter().map(|c| (c.start_secs, format!("• {}", c.title))).collect();
        let width = |t: &str| painter.layout_no_wrap(t.into(), FontId::proportional(key.font), BAR_TEXT).size().x;
        let title_w = titles.iter().map(|(_, t)| width(t)).fold(0.0, f32::max).min(key.row.width() * CHAPTER_MAX_W).ceil();
        let time_right = key.row.right() - if titles.is_empty() { 0.0 } else { title_w + st.time_gap };
        let track = Rect::from_min_max(Pos2::new(key.row.left(), top), Pos2::new(time_right - key.time_w - st.time_gap, top + st.track_h));
        ChapterBar { key, titles, time_right, track, segs: segments(chapters, key.dur, track) }
    }
}

/// The pieces of the progress bar `track`: one for each chapter, as wide as it is long. The gap is
/// around the start of the chapter, so a time has the same place as on a track in one piece. A
/// chapter that starts at or after the end `dur` has none.
fn segments(chapters: &[Chapter], dur: Option<f64>, track: Rect) -> Vec<Rect> {
    let Some(d) = dur else { return vec![track] };
    let mut cuts: Vec<f32> = chapters.iter().skip(1).map(|c| c.start_secs as f64).filter(|s| *s > 0.0 && *s < d).map(|s| track.left() + track.width() * (s / d) as f32).collect();
    cuts.push(track.right() + CHAPTER_GAP / 2.0);
    let mut left = track.left();
    let mut out = Vec::new();
    for x in cuts {
        // A very short chapter: 1 point at least.
        let right = (x - CHAPTER_GAP / 2.0).max(left + 1.0).min(track.right());
        out.push(Rect::from_min_max(Pos2::new(left, track.top()), Pos2::new(right, track.bottom())));
        left = right + CHAPTER_GAP;
    }
    out
}

/// The chapter that `pos` is in: the last one that started. The first one goes from 0.
fn chapter_at(titles: &[(u64, String)], pos: f64) -> Option<&(u64, String)> {
    titles.iter().rfind(|c| c.0 as f64 <= pos).or(titles.first())
}

/// The bar stays shown: paused, ended, a menu is open or the progress bar is dragged.
fn bar_stays(paused: bool, ended: bool, menu: bool, drag: bool, ad: bool) -> bool {
    paused || ended || menu || drag || ad
}

/// The icon of a disabled button: 40 % (design `Y-ADS-PLAY.md`, section 2).
const DISABLED_OPACITY: f32 = 0.4;

/// The text parts of the ad label after the badge: "第 n 則，共 m 則", then the countdown
/// "剩餘 n 秒" (not once the skip time is reached, nor when the length is unknown).
pub(crate) fn ad_label_texts(v: &AdView) -> (String, Option<String>) {
    let count = format!("第 {} 則，共 {} 則", v.n, v.m);
    let left = match (&v.skip, v.remaining_s) {
        (SkipUi::Ready, _) | (_, None) => None,
        (_, Some(s)) => Some(format!("剩餘 {s} 秒")),
    };
    (count, left)
}

/// How many parts of the label fit in `avail` (badge, count, countdown), gaps included.
/// 0: not even the badge fits with the margin of 24 (the whole label is left out).
pub(crate) fn ad_label_fit(widths: [f32; 3], avail: f32, gap: f32) -> usize {
    if avail < widths[0] + 24.0 {
        return 0;
    }
    let mut used = widths[0];
    let mut n = 1;
    for w in &widths[1..] {
        if *w <= 0.0 {
            break;
        }
        if used + gap + *w > avail {
            break;
        }
        used += gap + *w;
        n += 1;
    }
    n
}

/// The ad skip widget rectangle, for the `[ui] layout` line (as `draw_ad_skip`).
fn ad_skip_rect(bar: Rect) -> Rect {
    use crate::theme::player_skip::{MARGIN_BOTTOM, MARGIN_RIGHT, SIZE_AD};
    Rect::from_min_size(Pos2::new(bar.right() - MARGIN_RIGHT, bar.top() - MARGIN_BOTTOM) - SIZE_AD, SIZE_AD)
}

/// The ad label in `mid`, left aligned and centred vertically: the badge, "第 n 則，共 m 則",
/// "剩餘 n 秒". The last parts go first when the room is short. Gives the rectangle it used.
fn draw_ad_label(ui: &egui::Ui, mid: Rect, st: &BarStyle, v: &AdView) -> Option<Rect> {
    let painter = ui.painter();
    let font = FontId::proportional(st.font_title);
    let (count, left) = ad_label_texts(v);
    let badge = painter.layout_no_wrap("廣告".into(), egui::FontId::new(st.font_title, egui::FontFamily::Proportional), AD_BADGE_TEXT);
    let count_g = painter.layout_no_wrap(count, font.clone(), BAR_TEXT);
    let left_g = left.map(|t| painter.layout_no_wrap(t, font.clone(), BAR_TEXT));
    let badge_w = badge.size().x + 2.0 * AD_BADGE_PAD.x;
    let widths = [badge_w, count_g.size().x, left_g.as_ref().map_or(0.0, |g| g.size().x)];
    let n = ad_label_fit(widths, mid.width(), AD_GAP);
    if n == 0 {
        return None;
    }
    let h = badge.size().y + 2.0 * AD_BADGE_PAD.y;
    let top = mid.center().y - h / 2.0;
    let b = Rect::from_min_size(Pos2::new(mid.left(), top), Vec2::new(badge_w, h));
    painter.rect_filled(b, 4.0, AD_BADGE_BG);
    painter.galley(Pos2::new(b.left() + AD_BADGE_PAD.x, top + AD_BADGE_PAD.y), badge, AD_BADGE_TEXT);
    let mut x = b.right();
    let mut end = x;
    for (i, g) in [Some(count_g), left_g].into_iter().enumerate() {
        let Some(g) = g else { break };
        if i + 1 >= n {
            break;
        }
        x += AD_GAP;
        painter.galley(Pos2::new(x, mid.center().y - g.size().y / 2.0), g.clone(), BAR_TEXT);
        x += g.size().x;
        end = x;
    }
    Some(Rect::from_min_max(b.min, Pos2::new(end, b.bottom())))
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

    fn chapters(starts: &[u64]) -> Vec<Chapter> {
        starts.iter().map(|s| Chapter { title: format!("第 {s} 秒"), start_secs: *s, thumbnail: None }).collect()
    }

    /// REQ-YT-067 (1), (5): 3 chapters of 40, 60 and 60 s; no chapter: one piece.
    #[test]
    fn chapters_cut_the_track() {
        let track = Rect::from_min_size(Pos2::new(16.0, 100.0), Vec2::new(803.0, 3.0));
        let v = segments(&chapters(&[0, 40, 100]), Some(160.0), track);
        assert_eq!(v.len(), 3);
        let drawn: f32 = v.iter().map(|r| r.width()).sum();
        for (r, share) in v.iter().zip([40.0, 60.0, 60.0]) {
            assert!((r.width() - drawn * share / 160.0).abs() <= 1.0, "{r:?}");
        }
        assert_eq!((v[0].left(), v[2].right()), (track.left(), track.right()));
        assert!(v.windows(2).all(|w| (w[1].left() - w[0].right() - CHAPTER_GAP).abs() < 0.01));
        // No chapter, one chapter, no length.
        assert_eq!(segments(&[], Some(160.0), track), [track]);
        assert_eq!(segments(&chapters(&[0]), Some(160.0), track), [track]);
        assert_eq!(segments(&chapters(&[0, 40]), None, track), [track]);
        // Past the end: not drawn.
        assert_eq!(segments(&chapters(&[0, 40, 160, 200]), Some(160.0), track).len(), 2);
    }

    /// REQ-YT-067 (2).
    #[test]
    fn chapter_of_a_position() {
        let c = [0, 40, 100].map(|s| (s, format!("{s}")));
        for (pos, want) in [(0.0, 0), (39.9, 0), (40.0, 1), (50.0, 1), (100.0, 2), (160.0, 2)] {
            assert_eq!(chapter_at(&c, pos), Some(&c[want]), "{pos}");
        }
        assert_eq!(chapter_at(&[(5, String::new()), (40, String::new())], 1.0).map(|c| c.0), Some(5));
        assert_eq!(chapter_at(&[], 1.0), None);
    }

    /// Press at x 100 on a progress bar with `button`, move 100 px in 10 steps, release: what
    /// `seek_input` gave each frame, and whether `other_button` was true on any frame.
    fn bar_gesture(button: egui::PointerButton) -> (Vec<SeekInput>, bool) {
        let ctx = egui::Context::default();
        let bar = Rect::from_min_max(Pos2::new(0.0, 600.0), Pos2::new(800.0, 620.0));
        let at = |x: f32| Pos2::new(x, 610.0);
        let press = |x, pressed| egui::Event::PointerButton { pos: at(x), button, pressed, modifiers: egui::Modifiers::NONE };
        let mut frames = vec![vec![egui::Event::PointerMoved(at(100.0))], vec![press(100.0, true)]];
        frames.extend((1..=10).map(|k| vec![egui::Event::PointerMoved(at(100.0 + 10.0 * k as f32))]));
        frames.push(vec![press(200.0, false)]);
        frames.push(Vec::new());
        let (mut out, mut other) = (Vec::new(), false);
        for (k, events) in frames.into_iter().enumerate() {
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 720.0))), time: Some(k as f64 * 0.016), events, ..Default::default() };
            let mut full = ctx.run_ui(raw, |ui| {
                let r = ui.interact(bar, Id::unique("seek-bar"), Sense::click_and_drag());
                out.push(seek_input(&r));
                other |= ui.input(|i| other_button(&i.pointer));
            });
            // No renderer here: drop the font atlas upload, or epaint's debug_assert panics.
            full.textures_delta.clear();
        }
        (out, other)
    }

    /// Review F1 (PR #374): a right press dragged 100 px on the progress bar and released does
    /// not seek and shows no other time; the slider drops its change. The left button drags
    /// and seeks at the release as before.
    #[test]
    fn progress_bar_left_button_only() {
        let (right, other) = bar_gesture(egui::PointerButton::Secondary);
        assert!(right.iter().all(|s| *s == SeekInput::None), "{right:?}");
        assert!(other, "right button: the volume change is dropped");
        let (left, other) = bar_gesture(egui::PointerButton::Primary);
        assert!(left.iter().any(|s| matches!(s, SeekInput::Drag(p) if p.x > 150.0)), "{left:?}");
        assert!(left.iter().any(|s| matches!(s, SeekInput::Release(_))), "{left:?}");
        assert!(!other, "left button: the volume changes");
    }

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
            assert_eq!(hide_in(true, bar_stays(paused, ended, menu, drag, false), idle), None);
            // Long idle too: this was the 5 ms repaint loop.
            assert_eq!(hide_in(true, bar_stays(paused, ended, menu, drag, false), Duration::from_secs(10)), None);
        }
        // An ad: the bar stays whatever the mouse does (REQ-YT-081).
        assert_eq!(hide_in(true, bar_stays(false, false, false, false, true), Duration::from_secs(10)), None);
        // Playing, idle 1 s: hide in 2 s (and 5 ms).
        assert_eq!(hide_in(true, bar_stays(false, false, false, false, false), idle), Some(Duration::from_millis(2005)));
        // Past HIDE_AFTER but not yet hidden: check again in 5 ms.
        assert_eq!(hide_in(true, false, Duration::from_secs(4)), Some(Duration::from_millis(5)));
        // Bar hidden already: nothing to wait for.
        assert_eq!(hide_in(false, false, idle), None);
    }

    fn view(skip: SkipUi, remaining_s: Option<u64>) -> AdView {
        AdView { n: 1, m: 2, remaining_s, skip }
    }

    #[test]
    fn ad_label_texts_follow_the_skip_state() {
        assert_eq!(ad_label_texts(&view(SkipUi::None, Some(12))), ("第 1 則，共 2 則".to_string(), Some("剩餘 12 秒".to_string())));
        assert_eq!(ad_label_texts(&view(SkipUi::Countdown(3), Some(12))).1.as_deref(), Some("剩餘 12 秒"));
        assert_eq!(ad_label_texts(&view(SkipUi::Ready, Some(12))).1, None, "the skip button replaces the countdown");
        assert_eq!(ad_label_texts(&view(SkipUi::None, None)).1, None, "no length: no countdown");
        let one = AdView { n: 1, m: 1, remaining_s: None, skip: SkipUi::None };
        assert_eq!(ad_label_texts(&one).0, "第 1 則，共 1 則");
    }

    #[test]
    fn ad_label_gives_way_from_the_back() {
        let w = [50.0, 100.0, 80.0];
        assert_eq!(ad_label_fit(w, 400.0, 12.0), 3);
        assert_eq!(ad_label_fit(w, 200.0, 12.0), 2, "the countdown goes first");
        assert_eq!(ad_label_fit(w, 100.0, 12.0), 1, "then the count");
        assert_eq!(ad_label_fit(w, 74.0, 12.0), 1, "badge and 24 fit");
        assert_eq!(ad_label_fit(w, 73.0, 12.0), 0, "less than the badge plus 24: no label");
        assert_eq!(ad_label_fit([50.0, 100.0, 0.0], 400.0, 12.0), 2, "no countdown part");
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
