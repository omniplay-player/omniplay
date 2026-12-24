//! The notification bell of the top bar (UX-NOTIFY, REQ-UX-061, `docs/design/UX-NOTIFY.md`).
//!
//! - Only Netflix has notifications. They come from the page the home was read from
//!   (`Source::notifications`): opening the list, and a click on a notification, send no request,
//!   and no "read" request (the web page sends none either).
//! - The bell is `Nav::Notify` of the bar. It is not in the bar when the page has no
//!   `notifications`. One dot (no number) shows while a notification has `isRead` false.
//! - The mouse on the bell (`HOVER_WAIT`), a click on it, or `Enter` on it opens the list. The list
//!   opened by the mouse alone closes when the mouse leaves it (`LEAVE_WAIT`); a click or a key
//!   makes it stay (`Open::sticky`) until `Esc`, a click outside, or the bell again.
//! - In a list that stays: `↑` `↓` move the highlight (the first `↓` goes to the first
//!   notification), `Enter` opens it, `Esc` closes. A notification with a title id opens the details
//!   page of that title and closes the list; one without does nothing.
//! - Log lines have counts only: no text, title or id.

use crate::browse::{Dir, Model};
use crate::catalog::{Kind, TitleRef};
use crate::catalog_pinot::Notification;
use crate::service::ServiceId;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use std::time::{Duration, Instant};

/// Width of the bell in the bar (it is as high as a bar item: a square).
pub const BELL_W: f32 = 44.0;
/// The mouse stays this long on the bell before the list opens.
pub const HOVER_WAIT: Duration = Duration::from_millis(150);
/// A list opened by the mouse closes this long after the mouse left the bell and the list.
pub const LEAVE_WAIT: Duration = Duration::from_millis(300);
/// Width of the list, and the height of one notification.
pub const PANEL_W: f32 = 400.0;
pub const ROW_H: f32 = 88.0;
/// The list is at most this high (6 notifications); less when the window is not that high.
pub const PANEL_MAX_H: f32 = 6.0 * ROW_H;
/// Height of the list without a notification.
const EMPTY_H: f32 = 64.0;
/// Gap between the bell and the list.
const GAP: f32 = 6.0;
const PAD: f32 = 12.0;
/// The picture of a notification, 16:9.
const IMG_W: f32 = 96.0;
const IMG_H: f32 = 54.0;
const IMG_RADIUS: f32 = 4.0;
const FONT_HEADER: f32 = 14.0;
const FONT_BODY: f32 = 13.0;
/// Text of an empty list.
pub const EMPTY_TEXT: &str = "沒有通知";
/// Neutral colours only (REQ-STY-001): white and greys.
const PANEL_BG: Color32 = Color32::from_gray(30);
const ROW_HOVER: Color32 = Color32::from_gray(48);
const ROW_LINE: Color32 = Color32::from_gray(50);
const IMG_EMPTY: Color32 = Color32::from_gray(56);
const TEXT: Color32 = Color32::WHITE;
const TEXT_DIM: Color32 = Color32::from_gray(179);

/// The open list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Open {
    /// Opened by a click or a key: stays when the mouse leaves.
    sticky: bool,
    /// The highlighted notification.
    sel: Option<usize>,
    /// When the mouse left the bell and the list (a list that does not stay).
    left_at: Option<Instant>,
    /// The highlight moved: the list scrolls to it in the next frame.
    reveal: bool,
}

/// The notifications of the page and the state of the list.
#[derive(Default)]
pub struct Notify {
    /// None: the page has none (no bell).
    list: Option<Vec<Notification>>,
    open: Option<Open>,
    /// When the mouse came on the bell (the list is not open yet).
    hover_since: Option<Instant>,
    /// The list as drawn in the last frame.
    panel: Option<Rect>,
    /// Counts the openings: a list opened again starts at its top.
    serial: u64,
}

impl Notify {
    /// The notifications to show (None: no bell).
    pub fn list(&self) -> Option<&[Notification]> {
        self.list.as_deref()
    }

    /// The number of the opening of the list shown (the scroll area of each is its own).
    pub fn serial(&self) -> u64 {
        self.serial
    }

    /// The list is drawn in this rectangle (None: closed).
    pub fn panel(&self) -> Option<Rect> {
        self.open.and(self.panel)
    }
}

/// A notification title as a card of the details page: only the id is known. The kind is the
/// movie guess; the details of the page correct it (`details_done`).
fn title(id: u64) -> TitleRef {
    TitleRef { id: id.to_string(), kind: Kind::Movie, title: String::new(), poster: None, runtime_s: None, bookmark_s: None, logo: None }
}

impl Model {
    /// The notifications of the home page now (`Source::notifications`), after each home answer.
    /// None: the page has none: no bell, and an open list closes. Logs the counts.
    pub fn notify_set(&mut self, list: Option<Vec<Notification>>, now: Instant) {
        let line = match &list {
            Some(l) => format!("notify count={} unread={}", l.len(), l.iter().filter(|n| !n.is_read).count()),
            None => "notify none".to_string(),
        };
        let old = self.notify.list.as_ref().map(|l| (l.len(), l.iter().filter(|n| !n.is_read).count()));
        let new = list.as_ref().map(|l| (l.len(), l.iter().filter(|n| !n.is_read).count()));
        self.notify.list = list;
        if old != new || self.notify.open.is_some() {
            self.log(now, line);
        }
        match (&self.notify.list, self.notify.open) {
            (None, Some(_)) => {
                self.notify_close("none", now);
            }
            (Some(l), Some(o)) => {
                let n = l.len();
                self.notify.open = Some(Open { sel: o.sel.filter(|i| *i < n), ..o });
            }
            _ => {}
        }
        if self.notify.list.is_none() {
            self.notify.hover_since = None;
        }
    }

    /// The bell is in the bar.
    pub fn notify_shown(&self) -> bool {
        self.notify.list.is_some()
    }

    /// A notification is not read: the bell has a dot.
    pub fn notify_unread(&self) -> bool {
        self.notify.list.as_ref().is_some_and(|l| l.iter().any(|n| !n.is_read))
    }

    pub fn notify_is_open(&self) -> bool {
        self.notify.open.is_some()
    }

    /// The list is open and stays (the arrows, `Enter` and `Esc` belong to it).
    pub fn notify_sticky(&self) -> bool {
        self.notify.open.is_some_and(|o| o.sticky)
    }

    /// The highlighted notification of the open list.
    pub fn notify_sel(&self) -> Option<usize> {
        self.notify.open.and_then(|o| o.sel)
    }

    /// The highlight has moved since the last frame: the list scrolls to it. Reads and clears.
    pub fn notify_take_reveal(&mut self) -> bool {
        match self.notify.open.as_mut() {
            Some(o) => std::mem::take(&mut o.reveal),
            None => false,
        }
    }

    /// The list was drawn in `r`.
    pub fn notify_drawn(&mut self, r: Rect) {
        self.notify.panel = Some(r);
    }

    /// The bell (click or `Enter`): opens the list so that it stays; a list that stays closes.
    /// `via`: `click` or `enter` (a key: the highlight is on no notification yet).
    pub fn notify_press(&mut self, via: &str, now: Instant) {
        if !self.notify_shown() {
            return;
        }
        if self.notify_sticky() {
            self.notify_close(via, now);
            return;
        }
        let was = self.notify.open.is_some();
        self.notify.hover_since = None;
        self.notify.open = Some(Open { sticky: true, sel: None, left_at: None, reveal: false });
        if !was {
            self.notify.serial += 1;
        }
        let n = self.notify.list.as_ref().map_or(0, Vec::len);
        self.log(now, format!("notify open via={via} count={n}{}", if was { " stay" } else { "" }));
    }

    /// The mouse on the bell or the list in this frame (`bell`, `list`: the bell, the list or the
    /// gap between them). Opens the list `HOVER_WAIT` after the mouse came on the bell; a list that
    /// does not stay closes `LEAVE_WAIT` after the mouse left. Returns when to draw again.
    pub fn notify_hover(&mut self, bell: bool, list: bool, now: Instant) -> Option<Duration> {
        if !self.notify_shown() {
            return None;
        }
        match self.notify.open {
            None if bell => {
                let since = *self.notify.hover_since.get_or_insert(now);
                if now.saturating_duration_since(since) >= HOVER_WAIT {
                    self.notify.hover_since = None;
                    self.notify.open = Some(Open { sticky: false, sel: None, left_at: None, reveal: false });
                    self.notify.serial += 1;
                    let n = self.notify.list.as_ref().map_or(0, Vec::len);
                    self.log(now, format!("notify open via=hover count={n}"));
                    None
                } else {
                    Some(HOVER_WAIT - now.saturating_duration_since(since))
                }
            }
            None => {
                self.notify.hover_since = None;
                None
            }
            Some(o) if o.sticky => None,
            Some(o) if bell || list => {
                self.notify.open = Some(Open { left_at: None, ..o });
                None
            }
            Some(o) => {
                let at = o.left_at.unwrap_or(now);
                if now.saturating_duration_since(at) >= LEAVE_WAIT {
                    self.notify_close("leave", now);
                    None
                } else {
                    self.notify.open = Some(Open { left_at: Some(at), ..o });
                    Some(LEAVE_WAIT - now.saturating_duration_since(at))
                }
            }
        }
    }

    /// Close the list (`via`: what closed it). True: it was open.
    pub fn notify_close(&mut self, via: &str, now: Instant) -> bool {
        let was = self.notify.open.take().is_some();
        self.notify.panel = None;
        if was {
            self.log(now, format!("notify close via={via}"));
        }
        was
    }

    /// An arrow key in a list that stays: `↑` `↓` move the highlight (the first `↓` to the first
    /// notification), `←` `→` do nothing.
    pub fn notify_key(&mut self, dir: Dir, now: Instant) {
        let n = self.notify.list.as_ref().map_or(0, Vec::len);
        let Some(o) = self.notify.open.as_mut() else { return };
        let sel = match (dir, o.sel) {
            _ if n == 0 => None,
            (Dir::Down, None) => Some(0),
            (Dir::Down, Some(i)) => Some((i + 1).min(n - 1)),
            (Dir::Up, Some(i)) => Some(i.saturating_sub(1)),
            (_, s) => s,
        };
        if sel != o.sel {
            o.sel = sel;
            o.reveal = true;
            self.log(now, format!("notify focus index={}", sel.map_or("-".to_string(), |i| i.to_string())));
        }
    }

    /// Notification `i` (click, or `Enter` on the highlight). With a title id: the list closes and
    /// the details page of the title opens. Without: nothing changes, nothing is sent.
    pub fn notify_activate(&mut self, i: usize, via: &str, now: Instant) {
        let Some(id) = self.notify.list.as_ref().and_then(|l| l.get(i)).map(|n| n.title_id) else { return };
        match id {
            Some(id) => {
                self.log(now, format!("notify click index={i} via={via} open=details"));
                self.notify_close("pick", now);
                self.open_details(ServiceId::Netflix, title(id), now);
            }
            None => self.log(now, format!("notify click index={i} via={via} open=none")),
        }
    }

    /// `Enter` in a list that stays: the highlighted notification.
    pub fn notify_enter(&mut self, now: Instant) {
        if let Some(i) = self.notify_sel() {
            self.notify_activate(i, "enter", now);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Drawing

/// The bell in `r` (REQ-UX-061): a neutral icon in the colours of a bar item; `open`: the list is
/// open (the light background of the page shown); `unread`: one dot, no number. Returns the
/// response.
pub fn draw_bell(ui: &mut egui::Ui, r: Rect, id: egui::Id, unread: bool, open: bool, focused: bool) -> egui::Response {
    use crate::theme::home::{BAR_BG_HOVER, BAR_BG_SELECTED, BAR_TEXT, BAR_TEXT_SELECTED, RADIUS_BAR_ITEM};
    let resp = ui.interact(r, id, Sense::click());
    let on = open || resp.hovered();
    let p = ui.painter();
    if open {
        p.rect_filled(r, RADIUS_BAR_ITEM, BAR_BG_SELECTED);
    } else if on {
        p.rect_filled(r, RADIUS_BAR_ITEM, BAR_BG_HOVER);
    }
    let colour = if on { BAR_TEXT_SELECTED } else { BAR_TEXT };
    let c = r.center();
    // The body: a dome and a wider foot, `k` times the 16-point drawing.
    let k = 1.3;
    let mut body: Vec<Pos2> = (0..=12)
        .map(|i| {
            let t = std::f32::consts::PI * i as f32 / 12.0;
            Pos2::new(c.x - 6.0 * k * t.cos(), c.y - 2.0 * k - 6.0 * k * t.sin())
        })
        .collect();
    body.extend([Pos2::new(c.x + 8.0 * k, c.y + 5.0 * k), Pos2::new(c.x - 8.0 * k, c.y + 5.0 * k)]);
    p.add(egui::Shape::convex_polygon(body, colour, Stroke::NONE));
    p.circle_filled(Pos2::new(c.x, c.y - 9.0 * k), 1.6 * k, colour);
    p.circle_filled(Pos2::new(c.x, c.y + 8.5 * k), 2.4 * k, colour);
    if unread {
        let dot = Pos2::new(c.x + 8.5 * k, c.y - 7.0 * k);
        p.circle_filled(dot, 4.5 * k, TEXT);
        p.circle_stroke(dot, 4.5 * k, Stroke::new(1.5, Color32::from_black_alpha(160)));
    }
    if focused {
        crate::browse_home::focus_ring(p, r, RADIUS_BAR_ITEM);
    }
    resp
}

/// What the list returned in a frame.
pub struct PanelOut {
    /// Where it was drawn.
    pub rect: Rect,
    /// The notification clicked.
    pub clicked: Option<usize>,
}

/// The rectangle of the list under `bell` in a window `win` with `rows` notifications: right edge
/// at the right edge of the bell, `GAP` under it.
pub fn panel_rect(bell: Rect, win: Rect, rows: usize) -> Rect {
    let content = if rows == 0 { EMPTY_H } else { rows as f32 * ROW_H };
    let top = bell.bottom() + GAP;
    let h = content.min(PANEL_MAX_H).min((win.bottom() - top - 16.0).max(ROW_H));
    let left = (bell.right() - PANEL_W).max(win.left() + 8.0);
    Rect::from_min_size(Pos2::new(left, top), Vec2::new(PANEL_W.min(win.width() - 16.0), h))
}

/// The text of `s` in `size`, at most `rows` rows with an ellipsis, as the service gave it.
fn text_galley(p: &egui::Painter, s: &str, size: f32, colour: Color32, width: f32, rows: usize) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(s.to_string(), FontId::proportional(size), colour, width);
    job.wrap.max_rows = rows;
    job.wrap.overflow_character = Some('…');
    p.layout_job(job)
}

/// The list under `bell` (REQ-UX-061): the picture, `header` and `body` of each notification, a dot
/// on an unread one, a scroll area when they do not fit. `sel`: the keyboard highlight, `reveal`:
/// scroll to it. `tex`: the texture of the picture of a notification when it is ready.
#[allow(clippy::too_many_arguments)]
pub fn draw_panel(ctx: &egui::Context, bell: Rect, win: Rect, list: &[Notification], sel: Option<usize>, reveal: bool, serial: u64, tex: &mut dyn FnMut(&Notification) -> Option<egui::TextureId>) -> PanelOut {
    let r = panel_rect(bell, win, list.len());
    let mut clicked = None;
    egui::Area::new(egui::Id::unique("notify-panel")).order(egui::Order::Foreground).fixed_pos(r.min).show(ctx, |ui| {
        ui.painter().rect_filled(r, 8.0, PANEL_BG);
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
            if list.is_empty() {
                ui.allocate_exact_size(r.size(), Sense::hover());
                let p = ui.painter();
                let g = p.layout_no_wrap(EMPTY_TEXT.to_string(), FontId::proportional(FONT_HEADER), TEXT_DIM);
                p.galley(r.center() - g.size() / 2.0, g, TEXT_DIM);
                return;
            }
        egui::ScrollArea::vertical().id_salt(("notify-scroll", serial)).max_height(r.height()).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            for (i, n) in list.iter().enumerate() {
                let (row, resp) = ui.allocate_exact_size(Vec2::new(r.width(), ROW_H), Sense::click());
                if resp.clicked() {
                    clicked = Some(i);
                }
                let p = ui.painter();
                if resp.hovered() || sel == Some(i) {
                    p.rect_filled(row, 0.0, ROW_HOVER);
                }
                if i + 1 < list.len() {
                    p.hline(row.x_range(), row.bottom() - 0.5, Stroke::new(1.0, ROW_LINE));
                }
                let mut x = row.left() + PAD;
                if n.image.is_some() {
                    let img = Rect::from_min_size(Pos2::new(x, row.center().y - IMG_H / 2.0), Vec2::new(IMG_W, IMG_H));
                    match tex(n) {
                        Some(t) => crate::browse_home::rounded_image(p, t, img, IMG_RADIUS),
                        None => {
                            p.rect_filled(img, IMG_RADIUS, IMG_EMPTY);
                        }
                    }
                    x = img.right() + PAD;
                }
                let dot_room = if n.is_read { 0.0 } else { 14.0 };
                let w = (row.right() - PAD - dot_room - x).max(40.0);
                let head = text_galley(p, &n.header, FONT_HEADER, TEXT, w, 2);
                let body = text_galley(p, &n.body, FONT_BODY, TEXT_DIM, w, 2);
                let gap = if n.header.is_empty() || n.body.is_empty() { 0.0 } else { 4.0 };
                let h = head.size().y + gap + body.size().y;
                let y = row.center().y - h / 2.0;
                let body_y = y + head.size().y + gap;
                p.galley(Pos2::new(x, y), head, TEXT);
                p.galley(Pos2::new(x, body_y), body, TEXT_DIM);
                if !n.is_read {
                    p.circle_filled(Pos2::new(row.right() - PAD - 4.0, row.center().y), 4.0, TEXT);
                }
                if sel == Some(i) {
                    crate::browse_home::focus_ring(p, row.shrink(2.0), 6.0);
                    if reveal {
                        ui.scroll_to_rect(row, None);
                    }
                }
            }
        });
        });
    });
    PanelOut { rect: r, clicked }
}

/// The gap between the bell and the list: the mouse there keeps the list open.
pub fn gap_rect(bell: Rect, panel: Rect) -> Rect {
    Rect::from_min_max(Pos2::new(panel.left().min(bell.left()), bell.bottom()), Pos2::new(panel.right().max(bell.right()), panel.top().max(bell.bottom())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browse::PageKind;
    use crate::catalog_pinot::Notification;

    fn note(i: u32, read: bool, title: Option<u64>) -> Notification {
        Notification { id: format!("n{i}"), is_read: read, header: format!("h{i}"), body: format!("b{i}"), image: None, title_id: title }
    }

    fn model(list: Option<Vec<Notification>>) -> (Model, Instant) {
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t);
        m.notify_set(list, t);
        (m, t)
    }

    #[test]
    fn dot_follows_is_read() {
        let (m, _) = model(Some(vec![note(0, true, None), note(1, false, None)]));
        assert!(m.notify_shown() && m.notify_unread());
        let (m, _) = model(Some(vec![note(0, true, None), note(1, true, None)]));
        assert!(m.notify_shown() && !m.notify_unread(), "all read: the bell, no dot");
        let (m, _) = model(Some(Vec::new()));
        assert!(m.notify_shown() && !m.notify_unread(), "an empty connection: the bell and no dot");
    }

    #[test]
    fn no_notifications_no_bell() {
        let (mut m, t) = model(None);
        assert!(!m.notify_shown() && !m.notify_unread());
        m.notify_press("click", t);
        assert!(!m.notify_is_open(), "no bell: nothing to open");
        assert_eq!(m.notify_hover(true, false, t + HOVER_WAIT), None);
        assert!(!m.notify_is_open());
    }

    #[test]
    fn press_opens_and_closes() {
        let (mut m, t) = model(Some(vec![note(0, false, None)]));
        m.notify_press("click", t);
        assert!(m.notify_is_open() && m.notify_sticky() && m.notify_sel().is_none());
        m.notify_press("click", t);
        assert!(!m.notify_is_open());
        m.notify_press("enter", t);
        assert!(m.notify_close("esc", t) && !m.notify_close("esc", t), "Esc closes once");
    }

    #[test]
    fn hover_opens_after_the_wait_and_closes_after_leaving() {
        let (mut m, t) = model(Some(vec![note(0, false, None)]));
        assert_eq!(m.notify_hover(true, false, t), Some(HOVER_WAIT));
        assert!(!m.notify_is_open());
        assert_eq!(m.notify_hover(false, false, t + Duration::from_millis(50)), None, "the mouse left before the wait");
        assert_eq!(m.notify_hover(true, false, t + Duration::from_millis(60)), Some(HOVER_WAIT));
        m.notify_hover(true, false, t + Duration::from_millis(60) + HOVER_WAIT);
        assert!(m.notify_is_open() && !m.notify_sticky());
        // The list or the gap under the mouse keeps it.
        let t2 = t + Duration::from_secs(1);
        assert_eq!(m.notify_hover(false, true, t2), None);
        assert!(m.notify_hover(false, false, t2).is_some());
        assert!(m.notify_is_open());
        m.notify_hover(false, false, t2 + LEAVE_WAIT);
        assert!(!m.notify_is_open(), "closed after the mouse left");
        // A click on a list that the mouse opened makes it stay.
        m.notify_hover(true, false, t2 + Duration::from_secs(1));
        m.notify_hover(true, false, t2 + Duration::from_secs(1) + HOVER_WAIT);
        m.notify_press("click", t2);
        assert!(m.notify_sticky());
        assert_eq!(m.notify_hover(false, false, t2 + Duration::from_secs(9)), None);
        assert!(m.notify_is_open(), "a list that stays does not close with the mouse");
    }

    #[test]
    fn keys_move_the_highlight() {
        let (mut m, t) = model(Some((0..3).map(|i| note(i, false, None)).collect()));
        m.notify_press("enter", t);
        assert_eq!(m.notify_sel(), None);
        m.notify_key(Dir::Left, t);
        m.notify_key(Dir::Up, t);
        assert_eq!(m.notify_sel(), None);
        m.notify_key(Dir::Down, t);
        assert_eq!(m.notify_sel(), Some(0), "the first down: the first notification");
        assert!(m.notify_take_reveal() && !m.notify_take_reveal());
        for _ in 0..5 {
            m.notify_key(Dir::Down, t);
        }
        assert_eq!(m.notify_sel(), Some(2), "stops at the last");
        m.notify_key(Dir::Up, t);
        assert_eq!(m.notify_sel(), Some(1));
    }

    #[test]
    fn click_with_a_title_id_opens_its_details_page() {
        let (mut m, t) = model(Some(vec![note(0, false, Some(81000)), note(1, false, None)]));
        m.notify_press("click", t);
        m.notify_activate(1, "click", t);
        assert!(m.notify_is_open(), "no title id: the screen does not change");
        assert_eq!(m.page(), PageKind::Home);
        assert!(m.details.is_none());
        m.notify_activate(0, "click", t);
        assert!(!m.notify_is_open());
        assert_eq!(m.page(), PageKind::Details);
        assert_eq!(m.details.as_ref().map(|d| d.key.id.as_str()), Some("81000"));
        assert!(m.notify_unread(), "no read request, the data stays as it was");
    }

    #[test]
    fn enter_on_the_highlight() {
        let (mut m, t) = model(Some(vec![note(0, false, Some(81001))]));
        m.notify_press("enter", t);
        m.notify_enter(t);
        assert!(m.notify_is_open(), "no highlight: nothing");
        m.notify_key(Dir::Down, t);
        m.notify_enter(t);
        assert_eq!(m.details.as_ref().map(|d| d.key.id.as_str()), Some("81001"));
    }

    #[test]
    fn data_that_goes_closes_the_list() {
        let (mut m, t) = model(Some(vec![note(0, false, None), note(1, false, None)]));
        m.notify_press("click", t);
        m.notify_key(Dir::Down, t);
        m.notify_key(Dir::Down, t);
        m.notify_set(Some(vec![note(0, false, None)]), t);
        assert_eq!(m.notify_sel(), None, "the highlight was on a notification that is gone");
        m.notify_set(None, t);
        assert!(!m.notify_is_open() && !m.notify_shown());
    }

    #[test]
    fn open_and_a_click_without_a_title_send_no_request() {
        let (mut m, t) = model(Some(vec![note(0, false, None), note(1, false, Some(81000))]));
        m.out.clear();
        m.notify_hover(true, false, t);
        m.notify_hover(true, false, t + HOVER_WAIT);
        m.notify_press("click", t);
        m.notify_key(Dir::Down, t);
        m.notify_enter(t);
        m.notify_activate(0, "click", t);
        m.notify_close("esc", t);
        assert!(m.out.is_empty(), "no job: {} sent", m.out.len());
        m.notify_press("click", t);
        m.notify_activate(1, "click", t);
        assert!(m.out.iter().all(|(j, _)| matches!(j, crate::browse::Job::Details(_) | crate::browse::Job::Seasons(_))), "only the details of the title");
    }

    #[test]
    fn the_bell_is_left_of_search() {
        use crate::browse_home::Nav;
        let (m, _) = model(None);
        assert!(!m.bar_items().contains(&Nav::Notify));
        let (m, _) = model(Some(Vec::new()));
        let items = m.bar_items();
        let at = items.iter().position(|n| *n == Nav::Notify).unwrap();
        assert_eq!(&items[at..], &[Nav::Notify, Nav::Search, Nav::Profile]);
        // It stays in a narrow bar.
        let l = crate::browse_home::bar_layout(&items, 300.0);
        assert!(l.shown.contains(&Nav::Notify) && !l.menu.contains(&Nav::Notify));
    }

    #[test]
    fn log_has_counts_only() {
        let mut n = note(0, false, Some(81000));
        n.header = "SECRET-HEADER".into();
        n.body = "SECRET-BODY".into();
        let (mut m, t) = model(Some(vec![n]));
        m.notify_press("click", t);
        m.notify_activate(0, "click", t);
        let all = m.logs.join("\n");
        assert!(all.contains("notify count=1 unread=1") && all.contains("notify open via=click count=1"));
        assert!(!all.contains("SECRET") && !all.contains("n0"), "no text and no id: {all}");
    }

    #[test]
    fn panel_stays_in_the_window() {
        let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let bell = Rect::from_min_size(Pos2::new(1100.0, 10.0), Vec2::new(BELL_W, 44.0));
        let r = panel_rect(bell, win, 9);
        assert_eq!((r.right(), r.top(), r.height()), (bell.right(), bell.bottom() + GAP, PANEL_MAX_H));
        assert_eq!(panel_rect(bell, win, 1).height(), ROW_H);
        assert_eq!(panel_rect(bell, win, 0).height(), EMPTY_H);
        let low = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 300.0));
        assert!(panel_rect(bell, low, 9).bottom() <= low.bottom());
        let g = gap_rect(bell, r);
        assert!(g.contains(Pos2::new(bell.center().x, bell.bottom() + 2.0)));
    }
}
