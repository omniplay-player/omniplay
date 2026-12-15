//! Player audio and subtitle panel (moved from ui.rs, TD-UI-PLAYER-SPLIT; one panel since
//! UX-BAR, REQ-UX-024): audio tracks in the left column, subtitles in the right column. Open,
//! close, pick, keys, draw, and the subtitle menu log line.
//! The panel has one highlighted item, in the focused column (`Menu::kind`). Keys: up and down
//! move in the column, left and right go to the other column, space and enter pick, `Esc`
//! closes (not in fullscreen: there it leaves fullscreen). A pick closes the panel.

use crate::ui::Player;
use eframe::egui::{self, Align2, Color32, FontId, Id, Key, Order, Rect, Sense, Stroke, Vec2};
use std::time::Instant;

/// A column of the panel.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum MenuKind {
    Subs,
    Audio,
}

pub(crate) struct Menu {
    /// Focused column.
    pub(crate) kind: MenuKind,
    /// Highlighted item of the focused column (keyboard and mouse hover).
    pub(crate) hi: usize,
}

/// Width of one column item.
const ITEM_W: f32 = 180.0;
const ITEM_H: f32 = 28.0;

impl Player {
    pub(crate) fn log_sub_menu(&self) {
        let langs: Vec<&str> = self.order.iter().map(|&i| self.subs[i].lang.as_str()).collect();
        let loading = if self.list_rx.is_some() { " 載入中" } else { "" };
        eprintln!("[ui] t={:.3} subtitle menu: 關閉 {}{loading}", self.secs(Instant::now()), langs.join(" "));
    }

    pub(crate) fn menu_len(&self, kind: MenuKind) -> usize {
        match kind {
            MenuKind::Subs => self.subs.len() + 1,
            MenuKind::Audio => self.title_audio.len(),
        }
    }

    /// Item of the current setting in column `kind`.
    fn current_item(&self, kind: MenuKind) -> usize {
        match kind {
            MenuKind::Subs => self.sel.and_then(|i| self.order.iter().position(|&j| j == i)).map_or(0, |k| k + 1),
            MenuKind::Audio => self.view.audio_track(),
        }
    }

    pub(crate) fn close_menu(&mut self, via: &str) {
        if self.menu.take().is_some() {
            eprintln!("[ui] t={:.3} menu panel closed via={via}", self.secs(Instant::now()));
        }
    }

    /// Panel button and `A`: open the panel on the subtitle column, or close it.
    pub(crate) fn toggle_panel(&mut self, via: &str) {
        if self.menu.is_some() {
            self.close_menu(via);
        } else {
            self.open_menu(MenuKind::Subs);
        }
    }

    /// Open the panel with column `kind` focused (`menu=subs|audio` script actions). Panel
    /// open on that column: close it; on the other column: focus `kind`.
    pub(crate) fn open_menu(&mut self, kind: MenuKind) {
        match self.menu.as_ref().map(|m| m.kind) {
            Some(k) if k == kind => return self.close_menu("button"),
            Some(_) => return self.focus_column(kind, "script"),
            None => {}
        }
        let audio = self.title_audio.join(" ");
        let cur_audio = self.title_audio.get(self.view.audio_track()).map_or("-", String::as_str);
        let langs: Vec<&str> = self.order.iter().map(|&i| self.subs[i].lang.as_str()).collect();
        let cur_sub = self.sel.map_or("關閉", |i| self.subs[i].lang.as_str());
        let loading = if self.list_rx.is_some() { " 載入中" } else { "" };
        eprintln!(
            "[ui] t={:.3} menu panel open focus={kind:?} audio: {audio} (current {cur_audio}) subs: 關閉 {}{loading} (current {cur_sub})",
            self.secs(Instant::now()),
            langs.join(" ")
        );
        self.menu = Some(Menu { kind, hi: self.current_item(kind) });
    }

    /// Move the focus to column `kind`, on its current item.
    fn focus_column(&mut self, kind: MenuKind, via: &str) {
        let hi = self.current_item(kind);
        if let Some(m) = &mut self.menu
            && m.kind != kind
        {
            *m = Menu { kind, hi };
            eprintln!("[ui] t={:.3} menu panel focus={kind:?} via={via}", self.secs(Instant::now()));
        }
    }

    /// A key while the panel is open. True: the panel used it (REQ-PLAY-071: arrows, space
    /// and enter only work the panel). Other keys (and `Esc` in fullscreen) go on as usual.
    pub(crate) fn menu_key(&mut self, k: Key) -> bool {
        let Some(m) = &self.menu else { return false };
        let (kind, hi) = (m.kind, m.hi);
        let n = self.menu_len(kind);
        match k {
            Key::ArrowUp | Key::ArrowDown => {
                let hi = if k == Key::ArrowUp { hi.saturating_sub(1) } else { (hi + 1).min(n.saturating_sub(1)) };
                if let Some(m) = &mut self.menu {
                    m.hi = hi;
                }
            }
            Key::ArrowLeft => self.focus_column(MenuKind::Audio, "key"),
            Key::ArrowRight => self.focus_column(MenuKind::Subs, "key"),
            Key::Space | Key::Enter => self.menu_pick(kind, hi, "menu-key"),
            Key::Escape if !self.fullscreen => self.close_menu("Esc"),
            _ => return false,
        }
        true
    }

    pub(crate) fn menu_pick(&mut self, kind: MenuKind, item: usize, via: &str) {
        match kind {
            MenuKind::Subs => {
                let i = match item.checked_sub(1) {
                    None => None,
                    Some(k) => match self.order.get(k) {
                        Some(&i) => Some(i),
                        None => return,
                    },
                };
                self.select_sub(i, via);
            }
            MenuKind::Audio => self.select_audio(item, if via == "script" { "script" } else { "menu" }),
        }
        self.menu = None;
    }

    /// The panel above the panel button `anchor`, right edges aligned.
    pub(crate) fn draw_panel(&mut self, anchor: Rect) {
        let Some(m) = &self.menu else { return };
        let (focus, mut hi) = (m.kind, m.hi);
        let subs: Vec<(String, bool)> = std::iter::once(("關閉".to_string(), self.sel.is_none()))
            .chain(self.order.iter().map(|&i| {
                let s = &self.subs[i];
                let name = if s.forced { format!("{}（強制）", s.lang) } else { s.lang.clone() };
                (name, self.sel == Some(i))
            }))
            .collect();
        let cur = self.view.audio_track();
        let audio: Vec<(String, bool)> = self.title_audio.iter().enumerate().map(|(i, a)| (a.clone(), i == cur)).collect();
        let mut picked = None;
        let mut hover: Option<(MenuKind, usize)> = None;
        let loading_list = self.list_rx.is_some();
        let resp = egui::Area::new(Id::unique("menu"))
            .order(Order::Foreground)
            .fixed_pos(anchor.right_top() - Vec2::new(0.0, 6.0))
            .pivot(Align2::RIGHT_BOTTOM)
            .show(&self.ctx, |ui| {
                egui::Frame::new().fill(Color32::from_gray(32)).stroke(Stroke::new(1.0, Color32::from_gray(70))).corner_radius(4.0).inner_margin(8.0).show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        for (kind, head, items) in [(MenuKind::Audio, "音軌", &audio), (MenuKind::Subs, "字幕", &subs)] {
                            ui.vertical(|ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::new(ITEM_W, ITEM_H), Sense::hover());
                                ui.painter().text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, head, FontId::proportional(14.0), Color32::from_gray(170));
                                for (i, (name, on)) in items.iter().enumerate() {
                                    let (r, resp) = ui.allocate_exact_size(Vec2::new(ITEM_W, ITEM_H), Sense::click());
                                    if resp.hovered() {
                                        hover = Some((kind, i));
                                    }
                                    if (kind, i) == (focus, hi) || hover == Some((kind, i)) {
                                        ui.painter().rect_filled(r, 3.0, Color32::from_gray(70));
                                    }
                                    let mark = if *on { "✓ " } else { "   " };
                                    ui.painter().text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, format!("{mark}{name}"), FontId::proportional(16.0), Color32::WHITE);
                                    if resp.clicked() {
                                        picked = Some((kind, i));
                                    }
                                }
                                if kind == MenuKind::Subs && loading_list {
                                    // Not an item: keys and clicks skip it.
                                    let (r, _) = ui.allocate_exact_size(Vec2::new(ITEM_W, ITEM_H), Sense::hover());
                                    ui.painter().text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, "   載入中…", FontId::proportional(16.0), Color32::from_gray(160));
                                }
                            });
                            ui.add_space(8.0);
                        }
                    });
                });
            });
        self.menu_rect = Some(resp.response.rect);
        // The mouse moves the highlight, also to the other column.
        let mut kind = focus;
        if let Some((k, i)) = hover {
            if k != focus {
                self.focus_column(k, "mouse");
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
