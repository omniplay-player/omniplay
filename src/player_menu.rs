//! Player audio and subtitle panel (moved from ui.rs, TD-UI-PLAYER-SPLIT; one panel since
//! UX-BAR, REQ-UX-024): audio tracks in the left column, subtitles in the right column. Open,
//! close, pick, keys, draw, and the subtitle menu log line.
//! The panel has one highlighted item, in the focused column (`Menu::kind`). Keys: up and down
//! move in the column, left and right go to the other column, space and enter pick, `Esc`
//! closes (not in fullscreen: there it leaves fullscreen). A pick closes the panel.
//! Many items (DEF-SUB-MENU-SCROLL, REQ-UX-054): the items of a column that do not fit above
//! the control bar go in a scroll area (mouse wheel). The subtitle "關閉" is the first item of
//! the list and scrolls with it, as on the web (DEF-SUB-MENU-CLOSE-POS). Keys scroll the list
//! to the highlighted item; opening the panel scrolls each column to its current item. Few
//! items: no scroll area, same look as before. The wheel and the keys move the list smoothly
//! (UX-SMOOTH-SCROLL, `browse_scroll::ScrollAnim`); opening the panel and a new window size jump.
//! Below the subtitle list: the "台灣用語" switch (TD-SUB-TWTERMS, REQ-PLAY-059), the last item
//! of the subtitle column. Space and enter switch it and the panel stays open. It works only when
//! the subtitle on screen is Traditional Chinese (`subs_twterms::eligible`); else it is grey.
//! Speed menu (UX-SPEED, REQ-UX-025): the same `Menu` with `MenuKind::Speed`, one list of the
//! speeds above the speed button, the current one marked. `S` and the button open and close
//! it; up and down move, space and enter pick (the menu closes), `Esc` closes. Left and right
//! do nothing there.

use crate::atempo;
use crate::browse_scroll::{self, ScrollAnim};
use crate::subs_twterms;
use crate::theme::player_menu::{
    ANCHOR_GAP, COLUMN_GAP, DISABLED_TEXT, FONT_HEAD, FONT_ITEM, FONT_LOADING, FONT_SWITCH, FRAME_LINE, HEAD_TEXT, HIGHLIGHT, ITEM_H, ITEM_W, LOADING_TEXT, PAD, PANEL_BG, RADIUS_HIGHLIGHT, RADIUS_PANEL, QUALITY_ITEM_W, SPEED_ITEM_W, STROKE, TOP_GAP,
};
use crate::ui::Player;
use eframe::egui::{self, Align2, Color32, FontId, Id, Key, Order, Rect, Sense, Stroke, Vec2};
use std::time::Instant;

/// A column of the panel.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum MenuKind {
    Subs,
    Audio,
    /// The speed menu (its own list, not a panel column).
    Speed,
    /// The quality menu (Y-QUALITY-MENU): the same kind of list as the speed menu.
    Quality,
}

impl MenuKind {
    /// A list above its own button (speed, quality), not a panel column.
    pub(crate) fn is_list(self) -> bool {
        matches!(self, MenuKind::Speed | MenuKind::Quality)
    }
}

pub(crate) struct Menu {
    /// Focused column.
    pub(crate) kind: MenuKind,
    /// Highlighted item of the focused column (keyboard and mouse hover).
    pub(crate) hi: usize,
    /// Per column (`col`): scroll its list to this item at the next draw.
    scroll_to: [Option<usize>; 2],
    /// Per column: the list offset, animated (UX-SMOOTH-SCROLL, REQ-UX-068); its target is
    /// the offset the keys and the wheel asked for.
    anim: [ScrollAnim; 2],
    /// Per column: the list area at the last draw (the wheel scrolls the list under the mouse).
    list_rect: [Option<Rect>; 2],
    /// Window height at the last draw: a change scrolls to the highlight again.
    win_h: f32,
}

impl Menu {
    fn new(kind: MenuKind, hi: usize) -> Self {
        let mut m = Menu { kind, hi, scroll_to: [None; 2], anim: [ScrollAnim::at(0.0); 2], list_rect: [None; 2], win_h: 0.0 };
        m.scroll_to[col(kind)] = Some(hi);
        m
    }

    /// Up or down key in a column of `n` items: move the highlight and scroll to it.
    fn step(&mut self, up: bool, n: usize) {
        self.hi = if up { self.hi.saturating_sub(1) } else { (self.hi + 1).min(n.saturating_sub(1)) };
        self.scroll_to[col(self.kind)] = Some(self.hi);
    }
}

/// Index of column `kind` in the per-column arrays (the speed menu does not scroll).
fn col(kind: MenuKind) -> usize {
    match kind {
        MenuKind::Audio | MenuKind::Speed | MenuKind::Quality => 0,
        MenuKind::Subs => 1,
    }
}

/// Highest list of column items between the window top `top` and the panel bottom `bottom`:
/// the space less `TOP_GAP`, the frame, the column head and `fixed` items outside the list
/// (the subtitle "台灣用語" switch below it). `pitch`: item height plus the spacing between
/// items. At least one item.
fn list_max_h(top: f32, bottom: f32, fixed: usize, pitch: f32) -> f32 {
    let h = bottom - top - TOP_GAP - 2.0 * (PAD + STROKE) - pitch * (1 + fixed) as f32;
    h.max(ITEM_H)
}

/// A list of `rows` items (`pitch` apart) needs a scroll area when it is higher than `max_h`.
fn needs_scroll(rows: usize, pitch: f32, max_h: f32) -> bool {
    rows > 0 && rows as f32 * pitch - (pitch - ITEM_H) > max_h
}

/// Scroll offset that shows list item `i` (items `pitch` apart) in a view `view_h` high, now
/// at offset `off`: no change when the item is fully visible; else the least move that shows it.
fn offset_to_show(off: f32, i: usize, pitch: f32, view_h: f32) -> f32 {
    let top = i as f32 * pitch;
    let bottom = top + ITEM_H;
    if top < off {
        top
    } else if bottom > off + view_h {
        bottom - view_h
    } else {
        off
    }
}

impl Player {
    pub(crate) fn log_sub_menu(&self) {
        let langs: Vec<&str> = self.order.iter().map(|&i| self.subs[i].lang.as_str()).collect();
        let loading = if self.list_rx.is_some() { " 載入中" } else { "" };
        eprintln!("[ui] t={:.3} subtitle menu: 關閉 {}{loading}", self.secs(Instant::now()), langs.join(" "));
    }

    pub(crate) fn menu_len(&self, kind: MenuKind) -> usize {
        match kind {
            MenuKind::Subs => self.subs.len() + 2,
            MenuKind::Audio => self.title_audio.len(),
            MenuKind::Speed => self.speeds.len(),
            MenuKind::Quality => 1 + self.quality_choices().len(),
        }
    }

    /// Subtitle column item of the "台灣用語" switch: after "關閉" and the tracks.
    fn twterms_item(&self) -> usize {
        self.subs.len() + 1
    }

    /// The subtitle on screen is Traditional Chinese: the switch works.
    fn twterms_usable(&self) -> bool {
        self.screen_sub().is_some_and(|(i, _)| subs_twterms::eligible(&self.subs[i].lang))
    }

    /// The switch state for the log: on, off, or disabled.
    fn twterms_state(&self) -> &'static str {
        match (self.twterms_usable(), subs_twterms::enabled()) {
            (false, _) => "disabled",
            (true, true) => "on",
            (true, false) => "off",
        }
    }

    /// Switch Taiwan terms on or off (REQ-PLAY-059). The shown subtitle changes at the next
    /// frame from the kept text (no new download); the choice is saved for the next play.
    fn toggle_twterms(&mut self, via: &str) {
        let now = Instant::now();
        let Some((i, track)) = self.screen_sub().filter(|(i, _)| subs_twterms::eligible(&self.subs[*i].lang)) else {
            eprintln!("[ui] t={:.3} twterms switch ignored: subtitle not Traditional Chinese via={via}", self.secs(now));
            return;
        };
        let on = !subs_twterms::enabled();
        subs_twterms::set_enabled(on);
        eprintln!("[ui] t={:.3} twterms switch {} via={via}", self.secs(now), if on { "on" } else { "off" });
        if let Some(t) = track {
            subs_twterms::log_state(&self.subs[i].lang, &t);
        }
        self.ctx.request_repaint();
    }

    /// Item of the current setting in column `kind`.
    fn current_item(&self, kind: MenuKind) -> usize {
        match kind {
            MenuKind::Subs => self.sel.and_then(|i| self.order.iter().position(|&j| j == i)).map_or(0, |k| k + 1),
            MenuKind::Audio => self.view.audio_track(),
            MenuKind::Speed => atempo::index_of(self.speeds, self.view.speed()),
            MenuKind::Quality => self.quality_item(),
        }
    }

    pub(crate) fn close_menu(&mut self, via: &str) {
        if self.menu.take().is_some() {
            eprintln!("[ui] t={:.3} menu panel closed via={via}", self.secs(Instant::now()));
        }
    }

    /// Panel button and `A`: open the panel on the subtitle column, or close it. The speed
    /// menu open: it closes and the panel opens.
    pub(crate) fn toggle_panel(&mut self, via: &str) {
        match self.menu.as_ref().map(|m| m.kind) {
            None => self.open_menu(MenuKind::Subs),
            Some(k) if k.is_list() => self.open_menu(MenuKind::Subs),
            Some(_) => self.close_menu(via),
        }
    }

    /// Quality menu labels: "自動", then one per resolution, high to low.
    pub(crate) fn quality_labels(&self) -> Vec<String> {
        std::iter::once("自動".to_string()).chain(self.quality_choices().iter().map(|(h, _)| format!("{h}p"))).collect()
    }

    /// Quality menu item of the current pick (0: automatic).
    fn quality_item(&self) -> usize {
        self.quality_pick.and_then(|i| self.quality_choices().iter().position(|c| c.1 == i)).map_or(0, |k| k + 1)
    }

    /// The itag of quality menu item `item` (`Some(None)`: automatic; `None`: no such item).
    fn quality_itag(&self, item: usize) -> Option<Option<u32>> {
        match item.checked_sub(1) {
            None => Some(None),
            Some(k) => self.quality_choices().get(k).map(|c| Some(c.1)),
        }
    }

    /// Pick quality menu item `item` (Y-QUALITY-MENU, REQ-YT-091). The current item: no change.
    fn select_quality(&mut self, item: usize, via: &str) {
        let Some(itag) = self.quality_itag(item) else { return };
        if item == self.quality_item() {
            return;
        }
        let label = self.quality_labels().swap_remove(item);
        eprintln!("[ui] t={:.3} quality menu pick {label} via={via}", self.secs(Instant::now()));
        if self.pick_quality(itag) {
            self.quality_pick = itag;
        }
    }

    /// Open the panel with column `kind` focused (`menu=subs|audio` script actions), or the
    /// speed menu (`MenuKind::Speed`). Open on that column (or the speed menu open): close it;
    /// the panel on the other column: focus `kind`. The other menu open: it closes first.
    pub(crate) fn open_menu(&mut self, kind: MenuKind) {
        if matches!(kind, MenuKind::Speed | MenuKind::Subs | MenuKind::Audio) && self.in_ad() {
            // An ad plays at 1x with no track or subtitle choice (REQ-PLAY-076, design `Y-ADS-PLAY.md`
            // section 2). The key, the button and the right-click menu all come here.
            return eprintln!("[ui] t={:.3} menu blocked reason=ad", self.secs(Instant::now()));
        }
        match self.menu.as_ref().map(|m| m.kind) {
            Some(k) if k == kind => return self.close_menu("button"),
            Some(k) if k.is_list() => self.close_menu("other-menu"),
            Some(_) if kind.is_list() => self.close_menu("other-menu"),
            Some(_) => return self.focus_column(kind, "script"),
            None => {}
        }
        if kind == MenuKind::Speed {
            let cur = self.current_item(kind);
            let list: Vec<String> = self.speeds.iter().map(|s| atempo::speed_s(*s)).collect();
            eprintln!("[ui] t={:.3} speed menu open: {} (current {})", self.secs(Instant::now()), list.join(" "), list[cur]);
            self.menu = Some(Menu::new(kind, cur));
            return;
        }
        if kind == MenuKind::Quality {
            let list = self.quality_labels();
            let cur = self.quality_item();
            eprintln!("[ui] t={:.3} quality menu open: {} (current {})", self.secs(Instant::now()), list.join(" "), list[cur]);
            self.menu = Some(Menu::new(kind, cur));
            return;
        }
        let audio = self.title_audio.join(" ");
        let cur_audio = self.title_audio.get(self.view.audio_track()).map_or("-", String::as_str);
        let langs: Vec<&str> = self.order.iter().map(|&i| self.subs[i].lang.as_str()).collect();
        let cur_sub = self.sel.map_or("關閉", |i| self.subs[i].lang.as_str());
        let loading = if self.list_rx.is_some() { " 載入中" } else { "" };
        eprintln!(
            "[ui] t={:.3} menu panel open focus={kind:?} audio: {audio} (current {cur_audio}) subs: 關閉 {}{loading} (current {cur_sub}) twterms={}",
            self.secs(Instant::now()),
            langs.join(" "),
            self.twterms_state()
        );
        let mut m = Menu::new(kind, self.current_item(kind));
        // Both columns show their current item.
        let other = if kind == MenuKind::Subs { MenuKind::Audio } else { MenuKind::Subs };
        m.scroll_to[col(other)] = Some(self.current_item(other));
        self.menu = Some(m);
    }

    /// Move the focus to column `kind`, on its current item. Panel columns only.
    fn focus_column(&mut self, kind: MenuKind, via: &str) {
        let hi = self.current_item(kind);
        if let Some(m) = &mut self.menu
            && m.kind != kind
            && !m.kind.is_list()
            && !kind.is_list()
        {
            let (anim, list_rect, win_h) = (m.anim, m.list_rect, m.win_h);
            *m = Menu { anim, list_rect, win_h, ..Menu::new(kind, hi) };
            eprintln!("[ui] t={:.3} menu panel focus={kind:?} via={via}", self.secs(Instant::now()));
        }
    }

    /// A key while the panel is open. True: the panel used it (REQ-PLAY-071: arrows, space
    /// and enter only work the panel). Other keys (and `Esc` in fullscreen, except for YouTube:
    /// REQ-YT-121) go on as usual.
    pub(crate) fn menu_key(&mut self, k: Key) -> bool {
        let Some(m) = &self.menu else { return false };
        let (kind, hi) = (m.kind, m.hi);
        let n = self.menu_len(kind);
        match k {
            Key::ArrowUp | Key::ArrowDown => {
                if let Some(m) = &mut self.menu {
                    m.step(k == Key::ArrowUp, n);
                }
            }
            // The speed menu has one list: left and right do nothing (REQ-PLAY-071: no seek).
            Key::ArrowLeft | Key::ArrowRight if kind.is_list() => {}
            Key::ArrowLeft => self.focus_column(MenuKind::Audio, "key"),
            Key::ArrowRight => self.focus_column(MenuKind::Subs, "key"),
            Key::Space | Key::Enter => self.menu_pick(kind, hi, "menu-key"),
            Key::Escape if !self.fullscreen || self.windowed => self.close_menu("Esc"),
            _ => return false,
        }
        true
    }

    pub(crate) fn menu_pick(&mut self, kind: MenuKind, item: usize, via: &str) {
        if kind == MenuKind::Subs && item == self.twterms_item() {
            // A switch: the panel stays open.
            return self.toggle_twterms(via);
        }
        match kind {
            MenuKind::Subs => {
                let i = match item.checked_sub(1) {
                    None => None,
                    Some(k) => match self.order.get(k) {
                        Some(&i) => Some(i),
                        None => return,
                    },
                };
                self.remember_sub(i);
                self.select_sub(i, via);
            }
            MenuKind::Audio => self.select_audio(item, if via == "script" { "script" } else { "menu" }),
            MenuKind::Speed => {
                if let Some(&speed) = self.speeds.get(item) {
                    self.change_speed(speed, via);
                }
            }
            MenuKind::Quality => self.select_quality(item, via),
        }
        self.menu = None;
    }

    /// The speed menu above the speed button `anchor`, right edges aligned: one item per
    /// speed, the current one marked (UX-SPEED).
    pub(crate) fn draw_speed_menu(&mut self, anchor: Rect) {
        let labels: Vec<String> = self.speeds.iter().map(|s| atempo::label(*s)).collect();
        let cur = self.current_item(MenuKind::Speed);
        self.draw_list_menu(anchor, MenuKind::Speed, "播放速度", &labels, cur, SPEED_ITEM_W);
    }

    /// The quality menu above the quality button `anchor` (Y-QUALITY-MENU).
    pub(crate) fn draw_quality_menu(&mut self, anchor: Rect) {
        let (labels, cur) = (self.quality_labels(), self.quality_item());
        self.draw_list_menu(anchor, MenuKind::Quality, "畫質", &labels, cur, QUALITY_ITEM_W);
    }

    /// A list menu above its button `anchor`, right edges aligned: a head, then one item per
    /// label, the current one marked.
    fn draw_list_menu(&mut self, anchor: Rect, kind: MenuKind, head: &str, labels: &[String], cur: usize, width: f32) {
        let Some(m) = &self.menu else { return };
        let hi = m.hi;
        let (mut picked, mut hover) = (None, None);
        let resp = egui::Area::new(Id::unique("list-menu"))
            .order(Order::Foreground)
            .fixed_pos(anchor.right_top() - Vec2::new(0.0, ANCHOR_GAP))
            .pivot(Align2::RIGHT_BOTTOM)
            .show(&self.ctx, |ui| {
                egui::Frame::new().fill(PANEL_BG).stroke(Stroke::new(STROKE, FRAME_LINE)).corner_radius(RADIUS_PANEL).inner_margin(PAD).show(ui, |ui| {
                    ui.vertical(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(width, ITEM_H), Sense::hover());
                        ui.painter().text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, head, FontId::proportional(FONT_HEAD), HEAD_TEXT);
                        for (i, label) in labels.iter().enumerate() {
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(width, ITEM_H), Sense::click());
                            if resp.hovered() {
                                hover = Some(i);
                            }
                            if i == hi || hover == Some(i) {
                                ui.painter().rect_filled(r, RADIUS_HIGHLIGHT, HIGHLIGHT);
                            }
                            let mark = if i == cur { "✓ " } else { "   " };
                            ui.painter().text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, format!("{mark}{label}"), FontId::proportional(FONT_ITEM), Color32::WHITE);
                            if resp.clicked() {
                                picked = Some(i);
                            }
                        }
                    });
                });
            });
        self.menu_rect = Some(resp.response.rect);
        if let (Some(m), Some(i)) = (&mut self.menu, hover) {
            m.hi = i;
        }
        if let Some(i) = picked {
            self.menu_pick(kind, i, "menu-click");
        }
    }

    /// The panel above the panel button `anchor`, right edges aligned.
    pub(crate) fn draw_panel(&mut self, anchor: Rect) {
        let Some(m) = &self.menu else { return };
        let (focus, mut hi) = (m.kind, m.hi);
        let (mut scroll_to, mut anim, mut list_rect) = (m.scroll_to, m.anim, m.list_rect);
        let win = self.ctx.content_rect();
        // Opened, or a new window size (also fullscreen): show the highlight in the new height
        // at once, no animation.
        let jump = m.win_h != win.height();
        if jump {
            scroll_to[col(focus)] = Some(hi);
        }
        let now = Instant::now();
        // The wheel scrolls the list under the mouse by its amount (points; egui sign: positive
        // moves the content down), animated like a key move.
        let line_px = self.ctx.options(|o| o.input_options.line_scroll_speed);
        let pointer = self.ctx.pointer_hover_pos();
        let wheel = self.ctx.input(|i| {
            i.events
                .iter()
                .map(|e| match e {
                    egui::Event::MouseWheel { unit, delta, .. } => match unit {
                        egui::MouseWheelUnit::Point => delta.y,
                        egui::MouseWheelUnit::Line => delta.y * line_px,
                        egui::MouseWheelUnit::Page => delta.y * win.height(),
                    },
                    _ => 0.0,
                })
                .sum::<f32>()
        });
        let layout_log = self.layout_log;
        let subs: Vec<(String, bool)> = std::iter::once(("關閉".to_string(), self.sel.is_none()))
            .chain(self.order.iter().map(|&i| {
                let s = &self.subs[i];
                let name = if s.forced { format!("{}（強制）", s.name) } else { s.name.clone() };
                (name, self.sel == Some(i))
            }))
            .collect();
        let cur = self.view.audio_track();
        let audio: Vec<(String, bool)> = self.title_audio.iter().enumerate().map(|(i, a)| (a.clone(), i == cur)).collect();
        let mut picked = None;
        let mut hover: Option<(MenuKind, usize)> = None;
        let loading_list = self.list_rx.is_some();
        let tw_item = self.twterms_item();
        let tw_usable = self.twterms_usable();
        let tw_text = format!("   台灣用語：{}{}", if subs_twterms::enabled() { "開" } else { "關" }, if tw_usable { "" } else { "（停用）" });
        let bottom = anchor.top() - ANCHOR_GAP;
        let pitch = ITEM_H + self.ctx.global_style().spacing.item_spacing.y;
        let resp = egui::Area::new(Id::unique("menu"))
            .order(Order::Foreground)
            .fixed_pos(anchor.right_top() - Vec2::new(0.0, ANCHOR_GAP))
            .pivot(Align2::RIGHT_BOTTOM)
            .show(&self.ctx, |ui| {
                egui::Frame::new().fill(PANEL_BG).stroke(Stroke::new(STROKE, FRAME_LINE)).corner_radius(RADIUS_PANEL).inner_margin(PAD).show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        for (kind, head, items) in [(MenuKind::Audio, "音軌", &audio), (MenuKind::Subs, "字幕", &subs)] {
                            ui.vertical(|ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::new(ITEM_W, ITEM_H), Sense::hover());
                                ui.painter().text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, head, FontId::proportional(FONT_HEAD), HEAD_TEXT);
                                let mut item = |ui: &mut egui::Ui, i: usize| {
                                    let (name, on) = &items[i];
                                    let (r, resp) = ui.allocate_exact_size(Vec2::new(ITEM_W, ITEM_H), Sense::click());
                                    if resp.hovered() {
                                        hover = Some((kind, i));
                                    }
                                    if (kind, i) == (focus, hi) || hover == Some((kind, i)) {
                                        ui.painter().rect_filled(r, RADIUS_HIGHLIGHT, HIGHLIGHT);
                                    }
                                    let mark = if *on { "✓ " } else { "   " };
                                    ui.painter().text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, format!("{mark}{name}"), FontId::proportional(FONT_ITEM), Color32::WHITE);
                                    if resp.clicked() {
                                        picked = Some((kind, i));
                                    }
                                };
                                // All items, also the subtitle "關閉" (the first), are in the list.
                                let loading = kind == MenuKind::Subs && loading_list;
                                let mut list = |ui: &mut egui::Ui| {
                                    for i in 0..items.len() {
                                        item(ui, i);
                                    }
                                    if loading {
                                        // Not an item: keys and clicks skip it.
                                        let (r, _) = ui.allocate_exact_size(Vec2::new(ITEM_W, ITEM_H), Sense::hover());
                                        ui.painter().text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, "   載入中…", FontId::proportional(FONT_LOADING), LOADING_TEXT);
                                    }
                                };
                                let c = col(kind);
                                // The subtitle "台灣用語" switch stays below the list.
                                let below = usize::from(kind == MenuKind::Subs);
                                let max_h = list_max_h(win.top(), bottom, below, pitch);
                                if needs_scroll(items.len() + usize::from(loading), pitch, max_h) {
                                    // Exactly `max_h` high: the area's own size from the last
                                    // frame (smaller before a resize) does not limit it.
                                    // The wheel is ours (the animation), the scroll bar egui's.
                                    let src = egui::scroll_area::ScrollSource { mouse_wheel: false, ..Default::default() };
                                    let mut area = egui::ScrollArea::vertical().id_salt(("menu-list", c)).max_height(max_h).min_scrolled_height(max_h).scroll_source(src);
                                    let rows = items.len() + usize::from(loading);
                                    let end = (rows as f32 * pitch - (pitch - ITEM_H) - max_h).max(0.0);
                                    let a = &mut anim[c];
                                    if let Some(i) = scroll_to[c] {
                                        let to = offset_to_show(a.target(), i, pitch, max_h).clamp(0.0, end);
                                        if jump { a.jump(to) } else { a.scroll_to(to, crate::theme::scroll::STEP, now) }
                                    }
                                    if wheel != 0.0 && pointer.is_some_and(|p| list_rect[c].is_some_and(|r| r.contains(p))) {
                                        a.scroll_to((a.target() - wheel).clamp(0.0, end), crate::theme::scroll::STEP, now);
                                    }
                                    if a.running() || jump || scroll_to[c].is_some() {
                                        area = area.vertical_scroll_offset(a.pos(now));
                                    }
                                    if layout_log && let Some(f) = a.frame(now) {
                                        eprintln!("{}", browse_scroll::log_line(&format!("menu={}", if c == 0 { "audio" } else { "subs" }), f, 1.0));
                                    }
                                    let out = area.show(ui, list);
                                    list_rect[c] = Some(out.inner_rect);
                                    // The scroll bar moved it, or the range cut it: from there on.
                                    let off = out.state.clamped_offset().y;
                                    if !a.running() && (off - a.target()).abs() > 0.5 {
                                        a.jump(off);
                                    }
                                } else {
                                    list(ui);
                                    anim[c].jump(0.0);
                                    list_rect[c] = None;
                                }
                                if below == 1 {
                                    let (r, resp) = ui.allocate_exact_size(Vec2::new(ITEM_W, ITEM_H), Sense::click());
                                    if resp.hovered() {
                                        hover = Some((kind, tw_item));
                                    }
                                    if (kind, tw_item) == (focus, hi) || hover == Some((kind, tw_item)) {
                                        ui.painter().rect_filled(r, RADIUS_HIGHLIGHT, HIGHLIGHT);
                                    }
                                    let color = if tw_usable { Color32::WHITE } else { DISABLED_TEXT };
                                    ui.painter().text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, &tw_text, FontId::proportional(FONT_SWITCH), color);
                                    if resp.clicked() {
                                        picked = Some((kind, tw_item));
                                    }
                                }
                            });
                            ui.add_space(COLUMN_GAP);
                        }
                    });
                });
            });
        self.menu_rect = Some(resp.response.rect);
        let mut running = false;
        for a in &mut anim {
            running |= a.settle(now);
        }
        if running {
            self.ctx.request_repaint();
        }
        if let Some(m) = &mut self.menu {
            (m.scroll_to, m.anim, m.list_rect, m.win_h) = ([None; 2], anim, list_rect, win.height());
        }
        // The mouse moves the highlight, also to the other column.
        let mut kind = focus;
        if let Some((k, i)) = hover {
            if k != focus {
                self.focus_column(k, "mouse");
                if let Some(m) = &mut self.menu {
                    // The mouse is on the item: no scroll.
                    m.scroll_to = [None; 2];
                }
            }
            kind = k;
            hi = i;
        }
        let n = self.menu_len(kind);
        if let Some(m) = &mut self.menu {
            m.hi = hi.min(n.saturating_sub(1));
        }
        if let Some((k, i)) = picked {
            self.menu_pick(k, i, "menu-click");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// REQ-YT-211 (3): the "台灣用語" switch works on a YouTube track `zh-TW`, and 軟件 shows as 軟體
    /// while it is on (`Track::at_alt`, as the subtitle painter reads it). Not on `en`.
    #[test]
    fn taiwan_terms_switch_works_on_a_youtube_track() {
        use crate::ui::tests::{config, pass_until, FakeMedia};
        use crate::youtube_play::{Client, Error, Http};
        struct Vtt;
        impl Http for Vtt {
            fn request(&self, _: &str, _: &str, _: &[(String, String)], _: Option<&str>) -> Result<String, Error> {
                Ok("WEBVTT\n\n00:00:50.000 --> 00:00:51.000\n軟件\n".into())
            }
        }
        let track = |code: &str| serde_json::json!({"baseUrl": format!("https://www.youtube.com/api/timedtext?lang={code}"), "languageCode": code, "name": {"simpleText": code}});
        let resp = serde_json::json!({"captions": {"playerCaptionsTracklistRenderer": {"captionTracks": [track("en"), track("zh-TW")]}}});
        let client = Client::new("UA", &[], &serde_json::json!({"client": {"clientName": "WEB"}})).unwrap();
        let c = crate::youtube_subs::Captions { tracks: crate::youtube_subs::parse_tracks(&resp.to_string()), po_token: "TOK".into(), client };
        let later = crate::youtube_subs::subs_later(Some(c), std::sync::Arc::new(Vtt));
        let mut p = Player::over(Box::new(FakeMedia::default()), crate::ui::Config { subs_later: Some(later), ..config(Vec::new(), "zh-Hant") }, Default::default());
        pass_until(&mut p, |p| p.screen_sub().is_some_and(|(_, t)| t.is_some()));
        assert_eq!((p.twterms_usable(), p.twterms_state()), (true, "on"));
        let t = p.screen_sub().unwrap().1.unwrap();
        let shown = |on: bool| t.at_alt(50.5, on)[0].lines[0][0].text.clone();
        assert_eq!((shown(true), shown(false)), ("軟體".to_string(), "軟件".to_string()));
        p.select_sub(Some(0), "menu");
        assert_eq!((p.twterms_usable(), p.twterms_state()), (false, "disabled"));
    }

    /// Items 28 high, 4 apart (egui's default spacing).
    const PITCH: f32 = 32.0;

    /// 1280x720: panel button top at 680, panel bottom at 674. Lists get the window height
    /// less the gap, frame and head; the subtitle list also less the "台灣用語" switch below
    /// it ("關閉" is in the list, not above it).
    #[test]
    fn list_height_limit() {
        let audio = list_max_h(0.0, 674.0, 0, PITCH);
        assert_eq!(audio, 674.0 - 16.0 - 18.0 - 32.0);
        assert_eq!(list_max_h(0.0, 674.0, 1, PITCH), audio - PITCH);
        // The whole panel (frame, head, list and switch) ends `TOP_GAP` below the top.
        assert_eq!(18.0 + 2.0 * PITCH + list_max_h(0.0, 674.0, 1, PITCH), 674.0 - TOP_GAP);
        // Fullscreen 1080p: more room.
        assert_eq!(list_max_h(0.0, 1034.0, 1, PITCH) - list_max_h(0.0, 674.0, 1, PITCH), 360.0);
        // A tiny window still shows one item.
        assert_eq!(list_max_h(0.0, 50.0, 1, PITCH), ITEM_H);
        assert_eq!(list_max_h(100.0, 90.0, 0, PITCH), ITEM_H);
    }

    /// Few items (Sintel: "關閉" and 10 subtitles, 1 audio track) fit: no scroll area. 50
    /// subtitles do not, in 720p and in 1080p.
    #[test]
    fn scroll_only_when_needed() {
        let subs = list_max_h(0.0, 674.0, 1, PITCH);
        assert!(!needs_scroll(11, PITCH, subs));
        assert!(!needs_scroll(1, PITCH, list_max_h(0.0, 674.0, 0, PITCH)));
        assert!(!needs_scroll(0, PITCH, subs));
        assert!(needs_scroll(50, PITCH, subs));
        assert!(needs_scroll(50, PITCH, list_max_h(0.0, 1034.0, 1, PITCH)));
        // Exactly full (no spacing after the last item): no scroll.
        assert!(!needs_scroll(10, PITCH, 10.0 * PITCH - 4.0));
        assert!(needs_scroll(10, PITCH, 10.0 * PITCH - 5.0));
    }

    /// The highlighted item ends up in the visible range `[off, off + view_h]`.
    #[test]
    fn focus_in_view() {
        let view = 5.5 * PITCH;
        // Visible: no move.
        assert_eq!(offset_to_show(0.0, 0, PITCH, view), 0.0);
        assert_eq!(offset_to_show(0.0, 4, PITCH, view), 0.0);
        assert_eq!(offset_to_show(2.0 * PITCH, 3, PITCH, view), 2.0 * PITCH);
        // Below: its bottom at the view bottom.
        assert_eq!(offset_to_show(0.0, 5, PITCH, view), 5.0 * PITCH + ITEM_H - view);
        assert_eq!(offset_to_show(0.0, 49, PITCH, view), 49.0 * PITCH + ITEM_H - view);
        // Above: its top at the view top.
        assert_eq!(offset_to_show(10.0 * PITCH, 3, PITCH, view), 3.0 * PITCH);
        // Every item of a 50-item list, from any start, is visible after the move.
        for start in [0.0, 100.0, 50.0 * PITCH - 4.0 - view] {
            for i in 0..50 {
                let off = offset_to_show(start, i, PITCH, view);
                let top = i as f32 * PITCH;
                assert!(top >= off && top + ITEM_H <= off + view, "item {i} from {start}: offset {off}");
            }
        }
    }

    /// The speed and quality menus are lists above their buttons; the panel columns are not.
    /// Both lists scroll like the first column (they do not scroll at all).
    #[test]
    fn list_menus_are_not_columns() {
        assert!(MenuKind::Speed.is_list() && MenuKind::Quality.is_list());
        assert!(!MenuKind::Audio.is_list() && !MenuKind::Subs.is_list());
        assert_eq!(col(MenuKind::Quality), col(MenuKind::Speed));
    }

    /// A key move and opening the panel ask for a scroll of that column.
    #[test]
    fn new_menu_scrolls_to_its_item() {
        let m = Menu::new(MenuKind::Subs, 7);
        assert_eq!(m.scroll_to, [None, Some(7)]);
        let m = Menu::new(MenuKind::Audio, 2);
        assert_eq!(m.scroll_to, [Some(2), None]);
    }

    /// The subtitle list starts with "關閉" (item 0 = list row 0), so the list scrolls to the
    /// top for it. 1280x720, "關閉" and 50 subtitles: a scroll area.
    #[test]
    fn close_is_first_list_row() {
        let view = list_max_h(0.0, 674.0, 1, PITCH);
        assert!(needs_scroll(51, PITCH, view));
        // Opening the panel on "關閉" (no subtitle): the list at the top, from any old offset.
        let m = Menu::new(MenuKind::Subs, 0);
        assert_eq!(m.scroll_to, [None, Some(0)]);
        for off in [0.0, 300.0, 51.0 * PITCH - 4.0 - view] {
            assert_eq!(offset_to_show(off, 0, PITCH, view), 0.0);
        }
        // Opening it on the last subtitle (item 50): the list at the bottom, "關閉" out of view.
        let m = Menu::new(MenuKind::Subs, 50);
        assert_eq!(m.scroll_to, [None, Some(50)]);
        let off = offset_to_show(0.0, 50, PITCH, view);
        assert_eq!(off, 50.0 * PITCH + ITEM_H - view);
        assert!(off > ITEM_H, "關閉 (0..{ITEM_H}) is above the view at {off}");
    }

    /// Up keys from the last subtitle to "關閉": each step asks for a scroll to the new item;
    /// the last one scrolls the list to the top. The highlight stops at "關閉" (the first item)
    /// and at the "台灣用語" switch (the last).
    #[test]
    fn keys_to_close_scroll_to_top() {
        let view = list_max_h(0.0, 674.0, 1, PITCH);
        let n = 52; // "關閉", 50 subtitles, the switch.
        let mut m = Menu::new(MenuKind::Subs, 50);
        let mut off = offset_to_show(0.0, 50, PITCH, view);
        for _ in 0..60 {
            m.step(true, n);
            off = offset_to_show(off, m.scroll_to[1].expect("scroll asked"), PITCH, view);
        }
        assert_eq!((m.hi, m.scroll_to), (0, [None, Some(0)]));
        assert_eq!(off, 0.0);
        for _ in 0..60 {
            m.step(false, n);
        }
        assert_eq!(m.hi, n - 1);
        // The audio column asks for its own scroll.
        let mut a = Menu::new(MenuKind::Audio, 0);
        a.step(false, 3);
        assert_eq!((a.hi, a.scroll_to), (1, [Some(1), None]));
    }
}
