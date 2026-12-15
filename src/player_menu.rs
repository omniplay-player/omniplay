//! Player audio and subtitle menus (moved from ui.rs, TD-UI-PLAYER-SPLIT): open, close,
//! pick, draw, and the subtitle menu log line. Keys in an open menu are handled in `ui.rs`
//! (`Player::keys`).

use crate::ui::Player;
use eframe::egui::{self, Align2, Color32, FontId, Id, Order, Rect, Sense, Stroke, Vec2};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum MenuKind {
    Subs,
    Audio,
}

pub(crate) struct Menu {
    pub(crate) kind: MenuKind,
    /// Highlighted item (keyboard and mouse hover).
    pub(crate) hi: usize,
}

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

    pub(crate) fn close_menu(&mut self, via: &str) {
        if let Some(m) = self.menu.take() {
            eprintln!("[ui] t={:.3} menu {:?} closed via={via}", self.secs(Instant::now()), m.kind);
        }
    }

    pub(crate) fn open_menu(&mut self, kind: MenuKind) {
        if self.menu.as_ref().is_some_and(|m| m.kind == kind) {
            self.close_menu("button");
            return;
        }
        let items = match kind {
            MenuKind::Subs => {
                let langs: Vec<&str> = self.order.iter().map(|&i| self.subs[i].lang.as_str()).collect();
                let cur = self.sel.map_or("關閉", |i| self.subs[i].lang.as_str());
                format!("關閉 {}{} (current {cur})", langs.join(" "), if self.list_rx.is_some() { " 載入中" } else { "" })
            }
            MenuKind::Audio => self.title_audio.join(" "),
        };
        eprintln!("[ui] t={:.3} menu {kind:?} open: {items}", self.secs(Instant::now()));
        let hi = match kind {
            MenuKind::Subs => self.sel.and_then(|i| self.order.iter().position(|&j| j == i)).map_or(0, |k| k + 1),
            MenuKind::Audio => self.view.audio_track(),
        };
        self.menu = Some(Menu { kind, hi });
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

    pub(crate) fn draw_menu(&mut self, anchor: Rect) {
        let Some(m) = &self.menu else { return };
        let kind = m.kind;
        let mut hi = m.hi;
        let items: Vec<(String, bool)> = match kind {
            MenuKind::Subs => std::iter::once(("關閉".to_string(), self.sel.is_none()))
                .chain(self.order.iter().map(|&i| {
                    let s = &self.subs[i];
                    let name = if s.forced { format!("{}（強制）", s.lang) } else { s.lang.clone() };
                    (name, self.sel == Some(i))
                }))
                .collect(),
            MenuKind::Audio => {
                let cur = self.view.audio_track();
                self.title_audio.iter().enumerate().map(|(i, a)| (a.clone(), i == cur)).collect()
            }
        };
        let mut picked = None;
        let loading_list = self.list_rx.is_some();
        let resp = egui::Area::new(Id::unique("menu"))
            .order(Order::Foreground)
            .fixed_pos(anchor.left_top() - Vec2::new(0.0, 6.0))
            .pivot(Align2::LEFT_BOTTOM)
            .show(&self.ctx, |ui| {
                egui::Frame::new().fill(Color32::from_gray(32)).stroke(Stroke::new(1.0, Color32::from_gray(70))).corner_radius(4.0).inner_margin(4.0).show(ui, |ui| {
                    for (i, (name, cur)) in items.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(140.0, 28.0), Sense::click());
                        if resp.hovered() {
                            hi = i;
                        }
                        if i == hi {
                            ui.painter().rect_filled(r, 3.0, Color32::from_gray(70));
                        }
                        let mark = if *cur { "✓ " } else { "   " };
                        ui.painter().text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, format!("{mark}{name}"), FontId::proportional(16.0), Color32::WHITE);
                        if resp.clicked() {
                            picked = Some(i);
                        }
                    }
                    if kind == MenuKind::Subs && loading_list {
                        // Not an item: keys and clicks skip it.
                        let (r, _) = ui.allocate_exact_size(Vec2::new(140.0, 28.0), Sense::hover());
                        ui.painter().text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, "   載入中…", FontId::proportional(16.0), Color32::from_gray(160));
                    }
                });
            });
        self.menu_rect = Some(resp.response.rect);
        let n = self.menu_len(kind);
        if let Some(m) = &mut self.menu {
            m.hi = hi.min(n.saturating_sub(1));
        }
        if let Some(i) = picked {
            self.menu_pick(kind, i, "menu-click");
        }
    }
}
