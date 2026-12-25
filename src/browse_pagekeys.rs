//! `Page Up`, `Page Down`, `Home` and `End` on the browse pages (Y-BROWSE-PAGEKEYS, REQ-PLAY-079,
//! design: `docs/design/Y-BROWSE-PAGEKEYS.md`): the keys, the focus after the page moved, and the
//! home view. The YouTube pages use the same keys and rules (`browse_youtube::yscroll`); the
//! movement is `ScrollAnim::page_to`, the curve of the wheel.

use std::time::Instant;

use eframe::egui::{self, Event};

use crate::browse::{home_layout, Line, Model, PageKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKey {
    PageUp,
    PageDown,
    Home,
    End,
}

impl PageKey {
    /// The keys, in the order the pages take them when a frame has more than one.
    pub const KEYS: [(egui::Key, PageKey); 4] = [(egui::Key::PageUp, PageKey::PageUp), (egui::Key::PageDown, PageKey::PageDown), (egui::Key::Home, PageKey::Home), (egui::Key::End, PageKey::End)];

    pub fn of(k: egui::Key) -> Option<PageKey> {
        Self::KEYS.iter().find(|(e, _)| *e == k).map(|(_, p)| *p)
    }

    /// `e` is a press of one of the keys. It adds to a running movement and does not stop it, as
    /// a notch of the wheel.
    pub fn pressed(e: &Event) -> bool {
        matches!(e, Event::Key { key, pressed: true, modifiers, .. } if modifiers.is_none() && Self::of(*key).is_some())
    }

    /// The keys pressed in this frame. egui's `consume_key` alone also takes a key with `Shift` or
    /// `Alt`.
    pub fn waiting(ctx: &egui::Context) -> Vec<(egui::Key, PageKey)> {
        ctx.input(|i| Self::KEYS.into_iter().filter(|(k, _)| i.events.iter().any(|e| Self::pressed(e) && matches!(e, Event::Key { key, .. } if key == k))).collect())
    }

    /// Where the key scrolls to, not kept in range: from `from`, a page `view` high that ends at
    /// `end`.
    pub fn target(self, from: f32, view: f32, end: f32) -> f32 {
        match self {
            PageKey::PageUp => from - view,
            PageKey::PageDown => from + view,
            PageKey::Home => 0.0,
            PageKey::End => end,
        }
    }

    /// The item with the focus once the page is at `at`. `items`: (top, height) in the page, top
    /// to bottom. `Home`: the first, `End`: the last. A page up or down: the one nearest to the
    /// place `y` in the view where the focus was, of the ones fully in view; else partly in view;
    /// else of all. None: no item.
    pub fn focus(self, items: &[(f32, f32)], y: f32, at: f32, view: f32) -> Option<usize> {
        match self {
            PageKey::Home => return (!items.is_empty()).then_some(0),
            PageKey::End => return items.len().checked_sub(1),
            PageKey::PageUp | PageKey::PageDown => {}
        }
        let rank = |&(top, h): &(f32, f32)| {
            let class = if top >= at - 0.5 && top + h <= at + view + 0.5 {
                0
            } else if top + h > at && top < at + view {
                1
            } else {
                2
            };
            (class, (top - at - y).abs())
        };
        items.iter().map(rank).enumerate().min_by(|(_, a), (_, b)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))).map(|(i, _)| i)
    }
}

impl Model {
    /// `k` on the home view (the home, a page of the top bar, a genre): the page scrolls from
    /// `from`, and the focus goes to the row in view in the same column of the screen, so no row
    /// moves sideways. Returns the new target of the page.
    pub fn page_key(&mut self, k: PageKey, from: f32, now: Instant) -> f32 {
        if self.page() != PageKind::Home || self.home.sections.is_empty() {
            return self.home.scroll;
        }
        let (old, view) = (self.home.scroll, self.home.view_h);
        self.scroll_to(k.target(from, view, f32::MAX));
        let at = self.home.scroll;
        self.log(now, format!("page key={k:?} scroll={at:.0}"));
        let head = self.home.head.focus.is_some() || self.home.head.bar.is_some();
        if k == PageKey::PageUp && at == old && head {
            // Nothing above: the billboard or the top bar keeps the focus.
            return at;
        }
        let rows: Vec<(usize, (f32, f32))> = home_layout(self).into_iter().filter_map(|(l, y)| if let Line::Row(r) = l { Some((r, (y, self.row_height(r)))) } else { None }).collect();
        let items: Vec<(f32, f32)> = rows.iter().map(|r| r.1).collect();
        let f = self.home.focus;
        let y = rows.iter().find(|r| r.0 == f && !head).map_or(0.0, |r| r.1.0 - old);
        let Some(ri) = k.focus(&items, y, at, view).map(|i| rows[i].0) else { return at };
        self.fix_mixed(f);
        self.home.moved = true;
        self.home.head.focus = None;
        self.home.head.bar = None;
        if ri != f {
            let col = self.home.rows.get(f).map_or(0, |r| r.col.saturating_sub(r.left));
            let r = &mut self.home.rows[ri];
            r.col = (r.left + col).min(r.row.items.len().saturating_sub(1));
            self.home.focus = ri;
        }
        self.log_focus(now);
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 10 items of 200 with a gap of 50, in a view of 600.
    fn items() -> Vec<(f32, f32)> {
        (0..10).map(|i| (i as f32 * 250.0, 200.0)).collect()
    }

    #[test]
    fn focus_is_fully_in_view_at_the_same_place() {
        let it = items();
        // Items 3 (750) and 4 (1000) are fully in view at 600, 5 (1250) is not.
        assert_eq!(PageKey::PageDown.focus(&it, 0.0, 600.0, 600.0), Some(3));
        assert_eq!(PageKey::PageDown.focus(&it, 400.0, 600.0, 600.0), Some(4));
        assert_eq!(PageKey::PageDown.focus(&it, 9000.0, 600.0, 600.0), Some(4));
        // The focus was out of view above: the first one in view.
        assert_eq!(PageKey::PageUp.focus(&it, -800.0, 600.0, 600.0), Some(3));
        assert_eq!(PageKey::Home.focus(&it, 400.0, 0.0, 600.0), Some(0));
        assert_eq!(PageKey::End.focus(&it, 0.0, 1850.0, 600.0), Some(9));
    }

    #[test]
    fn focus_without_an_item_fully_in_view() {
        let it = items();
        assert_eq!(PageKey::PageDown.focus(&it, 0.0, 300.0, 100.0), Some(1), "partly in view");
        assert_eq!(PageKey::PageDown.focus(&it, 0.0, 5000.0, 600.0), Some(9), "below the last one");
        for (_, k) in PageKey::KEYS {
            assert_eq!(k.focus(&[], 0.0, 0.0, 600.0), None);
        }
    }

    #[test]
    fn only_plain_presses() {
        let ev = |key, modifiers, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
        assert!(PageKey::pressed(&ev(egui::Key::End, egui::Modifiers::NONE, true)));
        assert!(!PageKey::pressed(&ev(egui::Key::End, egui::Modifiers::NONE, false)));
        for m in [egui::Modifiers::CTRL, egui::Modifiers::SHIFT, egui::Modifiers::ALT] {
            assert!(!PageKey::pressed(&ev(egui::Key::End, m, true)));
        }
        assert!(!PageKey::pressed(&ev(egui::Key::ArrowDown, egui::Modifiers::NONE, true)));
    }
}
