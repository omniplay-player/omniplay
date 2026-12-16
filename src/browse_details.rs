//! Details page over home, play label, episode list (UX-DETAILS, REQ-UX-010, 011, 013).

use crate::browse::{error_box, status, Load, Model};
use crate::catalog::{Image, Kind};
use crate::service::TitleKey;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::time::Instant;

// Neutral colours, the same values as in `browse.rs` (REQ-BRW-072).
const ACCENT: Color32 = Color32::from_gray(225);
const DIM: Color32 = Color32::from_gray(160);
const MARGIN: f32 = 32.0;
const EP_H: f32 = 40.0;

pub fn draw_details(ui: &mut egui::Ui, area: Rect, m: &mut Model, tex: &mut dyn FnMut(&egui::Context, &TitleKey, &Image) -> Option<egui::TextureId>, now: Instant) {
    let Some(d) = m.details.as_ref() else { return };
    if let Load::Failed(msg) = &d.load {
        let msg = msg.clone();
        if error_box(ui, area, &msg) {
            m.retry("click", now);
        }
        return;
    }
    let p = ui.painter_at(area);
    if let Some(bd) = d.data.as_ref().and_then(|x| x.backdrop.as_ref())
        && let Some(tex) = tex(ui.ctx(), &d.key, bd)
    {
        // Cover the area, keep 16:9, dimmed so the text stays readable.
        let w = area.width().max(area.height() * 16.0 / 9.0);
        let r = Rect::from_center_size(area.center(), Vec2::new(w, w * 9.0 / 16.0));
        p.image(tex, r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::from_gray(70));
    }
    let left = area.left() + MARGIN;
    let wrap = (area.width() * 0.6).max(300.0);
    let mut y = area.top() + 24.0;
    let title = d.data.as_ref().map_or(d.item.title.clone(), |x| x.title.clone());
    let g = p.layout(title, FontId::proportional(32.0), Color32::WHITE, wrap);
    y += g.size().y;
    p.galley(Pos2::new(left, y - g.size().y), g, Color32::WHITE);
    y += 10.0;
    let Some(x) = d.data.as_ref() else {
        status(ui, area, "載入中…");
        return;
    };
    let mut meta = Vec::new();
    if let Some(yr) = x.year {
        meta.push(yr.to_string());
    }
    if let Some(m) = &x.maturity {
        meta.push(m.clone());
    }
    if let Some(r) = x.runtime_s {
        meta.push(format!("{} 分鐘", r.div_ceil(60)));
    }
    if let Some(n) = x.season_count {
        meta.push(format!("{n} 季"));
    }
    let g = p.layout_no_wrap(meta.join("  ·  "), FontId::proportional(17.0), DIM);
    p.galley(Pos2::new(left, y), g.clone(), DIM);
    y += g.size().y + 12.0;
    let g = p.layout(x.synopsis.clone(), FontId::proportional(17.0), Color32::WHITE, wrap);
    p.galley(Pos2::new(left, y), g.clone(), Color32::WHITE);
    y += g.size().y + 20.0;
    if d.item.kind != Kind::Show {
        let b = Rect::from_min_size(Pos2::new(left, y), Vec2::new(120.0, 40.0));
        if ui.put(b, egui::Button::new(egui::RichText::new("播放").size(18.0))).clicked() {
            m.request_play(None, now);
        }
        p.text(Pos2::new(left + 136.0, b.center().y), Align2::LEFT_CENTER, "Enter：播放  Esc：返回", FontId::proportional(15.0), DIM);
        return;
    }
    // Seasons: buttons, left and right keys.
    let mut pick = None;
    let mut play_ep = None;
    match &d.seasons_load {
        Some(Load::Loading) => {
            p.text(Pos2::new(left, y), Align2::LEFT_TOP, "載入季清單…", FontId::proportional(16.0), DIM);
        }
        Some(Load::Failed(msg)) => {
            let msg = msg.clone();
            if error_box(ui, Rect::from_min_max(Pos2::new(area.left(), y), area.max), &msg) {
                m.retry("click", now);
            }
            return;
        }
        _ => {
            let mut bx = left;
            for (i, s) in d.seasons.iter().enumerate() {
                let label = if s.short_name.is_empty() { format!("第 {} 季", s.number) } else { s.short_name.clone() };
                let w = (label.chars().count() as f32 * 16.0 + 24.0).max(80.0);
                let r = Rect::from_min_size(Pos2::new(bx, y), Vec2::new(w, 32.0));
                if ui.put(r, egui::Button::selectable(i == d.season, label)).clicked() {
                    pick = Some(i);
                }
                bx += w + 8.0;
            }
        }
    }
    y += 44.0;
    let list = Rect::from_min_max(Pos2::new(left, y), Pos2::new(area.right() - MARGIN, area.bottom() - 8.0));
    let vis = ((list.height() / EP_H) as usize).max(1);
    match &d.ep_load {
        Some(Load::Loading) => {
            p.text(list.left_top(), Align2::LEFT_TOP, "載入集數…", FontId::proportional(16.0), DIM);
        }
        Some(Load::Failed(msg)) => {
            let msg = msg.clone();
            if error_box(ui, list, &msg) {
                m.retry("click", now);
            }
            return;
        }
        _ => {
            for (vi, i) in (d.ep_top..d.episodes.len()).enumerate().take(vis) {
                let e = &d.episodes[i];
                let r = Rect::from_min_size(Pos2::new(list.left(), list.top() + vi as f32 * EP_H), Vec2::new(list.width().min(900.0), EP_H - 4.0));
                if ui.interact(r, egui::Id::unique(("episode", i)), Sense::click()).clicked() {
                    play_ep = Some(i);
                }
                p.rect_filled(r, 4.0, if i == d.ep_focus { Color32::from_gray(60) } else { Color32::from_black_alpha(120) });
                if i == d.ep_focus {
                    p.rect_stroke(r, 4.0, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
                }
                p.text(Pos2::new(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, format!("{}", e.number), FontId::proportional(17.0), DIM);
                p.text(Pos2::new(r.left() + 56.0, r.center().y), Align2::LEFT_CENTER, &e.title, FontId::proportional(17.0), Color32::WHITE);
                let len = e.runtime_s.map_or("-".into(), |s| format!("{} 分鐘", s.div_ceil(60)));
                p.text(Pos2::new(r.right() - 12.0, r.center().y), Align2::RIGHT_CENTER, len, FontId::proportional(15.0), DIM);
            }
        }
    }
    if let Some(d) = m.details.as_mut() {
        d.ep_vis = vis;
    }
    if let Some(i) = pick
        && m.details.as_ref().is_some_and(|d| d.season != i)
    {
        m.select_season(i, now);
    } else if let Some(i) = play_ep {
        m.request_play(Some(i), now);
    }
}
