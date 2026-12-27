//! Home page: billboard, top bar, row arrows, rank numbers (UX-HOME, REQ-UX-001, 002, 003, 005).
//!
//! - Billboard (REQ-UX-001): `Home::billboard` of each service (`Source::home`). The page shows
//!   the one of the first service (in `ServiceId` order) that has one, above the first section.
//!   It scrolls with the page (`HomeState::scroll`). No billboard: the page starts with the
//!   first section, as before. Backdrop (`boxarts`), title, synopsis, "播放" and "更多資訊". No
//!   trailer (REQ-UX-009), no title logo image (REQ-BRW-072).
//!   - "更多資訊" opens the details page of the title.
//!   - "播放" opens the details page too and plays from there once the page has what a play from
//!     the details page needs (details, and for a show its episodes): the same play flow (lease,
//!     license release, back to the details page after the play).
//! - Top bar (REQ-UX-002): 首頁, 我的清單, 搜尋, 設定檔, fixed at the top of every page. Each item
//!   first goes back to the home page. 首頁 scrolls the home page to its top. 我的清單 opens the
//!   page `NavPage::My` (UX-NAV-BAR2, lead decision 106 point 3); while no service has that
//!   page it is dimmed and only shows "之後的版本提供". 搜尋 opens search (as `/`). 設定檔 opens
//!   the switch menu of P2 (as `P`).
//! - The top bar pages (UX-NAV-BAR, REQ-UX-060, `browse_nav`): 節目, 電影, 最新熱門, 按照語言瀏覽
//!   (`Nav::Page`), each shown when a service has it (`Nav::items`). 8 items in all, no 我的頁面.
//! - 瀏覽 menu (UX-NAV-BAR2, REQ-UX-060 (2)): when the bar is too narrow for every item, the
//!   items from the right end of 首頁..按照語言瀏覽 go into the menu of a 瀏覽 item
//!   (`bar_layout`); 搜尋 and 設定檔 stay in the bar. A click or `Enter` on 瀏覽 opens it, `↑`
//!   `↓` move in it, `Enter` or a click opens an item, `Esc` or a click outside closes it.
//! - Keys (REQ-UX-051): `↑` on the first row goes to the billboard, then to the top bar. `←`
//!   `→` move in the bar or between the billboard buttons, `↓` goes back down, `Enter` runs the
//!   item. The rows keep their keys; clicks put the focus back on the rows. The wheel scrolls
//!   the page and leaves the focus there, unless the billboard with the focus goes fully out of
//!   view (REQ-BRW-011, `Model::wheel_scroll`).
//! - Row arrows (REQ-UX-003): while the mouse is on a row, both ends of the row show an arrow.
//!   A click scrolls the row by one page (the fully visible tiles). Arrow keys and the
//!   horizontal wheel are unchanged.
//! - Rank numbers (REQ-UX-005): items 1 to 10 of a ranked row (`is_ranked`) show their place
//!   beside the poster, in the normal text colour and font. Normal posters.
//! - My list (UX-MYLIST, REQ-UX-007): the details page and the open card have a 我的清單
//!   button for a service whose `Source::list_supported` is true (none for the others). A title
//!   is in the list when it is in the `queue` row of the home (`Model::list_button`, no
//!   request). A press sends one `Job::List`; the button takes no press until the reply. On
//!   success the `queue` row of the home (and of the 我的清單 page) changes in place, no
//!   request: the title goes to its front or out of it, the row comes when the list was empty
//!   and goes when it becomes empty (`Model::list_done`). On failure nothing changes and one
//!   line of error shows at the bottom. Keys: `Tab` moves the keyboard focus to the button,
//!   `Enter` presses it (REQ-UX-051).
//! - Style (UX-STYLE-HOME, REQ-STY-002 to 005, 010, design: `docs/design/UX-STYLE-HOME.md`): the
//!   top bar, the rows, the cards, the progress bars, the open card and the keyboard focus ring
//!   follow the web layout with neutral colours. The values are in `theme::home`; the card count,
//!   the left edge, the row title font and the card radius come from its band table.
//! - Neutral colours and text only (REQ-UX-050).

use crate::browse::{Dir, Job, Line, Load, Model, PageKind, RowState, LIST_CONTEXT};
use crate::app_window::{BUTTONS_W, WinButton};
use crate::browse_nav::Tab;
use crate::catalog::{Billboard, CatalogError, Kind, Row, RowId, TitleRef};
use crate::service::{NavPage, Res, ServiceId, TitleKey};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Instant;
// Style values live in `theme` (TD-UI-THEME). `pub use` keeps `home::X` paths of other files valid.
pub use crate::theme::home::{ADD_W, BAR_GAP, BILLBOARD_H, MENU_ITEM_H};
use crate::theme::home::{
    band_style, card_w, ARROW_BG, ARROW_DISABLED, BAR_BG_HOVER, BAR_BG_SELECTED, BAR_ITEM_H, BAR_ITEM_PAD_X, BAR_NARROW_CHAR, BAR_SCROLLED, BAR_SHADE, BAR_TEXT, BAR_TEXT_DISABLED, BAR_TEXT_SELECTED, BILLBOARD_EMPTY, BILLBOARD_SHADE, BILLBOARD_TINT,
    CARD_BG, CARD_BTN, CARD_BTN_BG, CARD_BTN_GAP, CARD_BTN_ICON, CARD_BTN_PAD, CARD_BTN_RING, CARD_FOCUS_GAP, CARD_LINE_H, CARD_PAD, CARD_PIC_EMPTY, CARD_PLAY, CARD_PLAY_BG, CARD_PLAY_HOVER, CARD_PLAY_ICON, CARD_SHADOW, CARD_SHADOW_BLUR, CARD_SHADOW_Y,
    CARD_TEXT, CARD_TEXT_GAP, FOCUS, FOCUS_W, FONT_BAR, FONT_BILLBOARD_BUTTON, FONT_BILLBOARD_SYNOPSIS, FONT_BILLBOARD_TITLE, FONT_CARD_LINE, FONT_CARD_PIC_TITLE, FONT_RANK, MARGIN, MENU_BG, PROGRESS_H, RADIUS_ARROW, RADIUS_BAR_ITEM, RADIUS_BILLBOARD_FOCUS,
    RADIUS_CARD, RADIUS_MENU, RADIUS_MENU_FOCUS, RADIUS_RANK, RANK_BG, SCROLLBAR_W, TRACK, WATCHED,
};

/// Rows with rank numbers show them on the first this many items (REQ-UX-005).
pub const RANK_MAX: usize = 10;
/// Message of the 我的清單 item until UX-MYLIST.
pub const MYLIST_LATER: &str = "我的清單：之後的版本提供";

/// An item of the top bar, left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Home,
    /// A top bar page (UX-NAV-BAR). `NavPage::My` is the 我的清單 item (UX-NAV-BAR2).
    Page(NavPage),
    /// 我的清單 while no service has `NavPage::My`: dimmed, "之後的版本提供".
    MyList,
    /// The notification bell (UX-NOTIFY): in the bar only while the page has notifications
    /// (`Model::bar_items`), left of 搜尋.
    Notify,
    Search,
    Profile,
    /// The 瀏覽 menu: the items that do not fit (UX-NAV-BAR2, `bar_layout`).
    Browse,
    /// The YouTube pages (Y-UI, REQ-YT-060): plain text, after the pages of the services.
    YouTube,
    /// A window button (UX-CSD-TITLEBAR), right of 設定檔. Only the keyboard focus uses it: the
    /// buttons are not in `BarLayout` (`app_window::draw_buttons`).
    Window(WinButton),
}

impl Nav {
    /// The items of the top bar, left to right, with the pages of `pages` (REQ-UX-060): 首頁,
    /// 節目, 電影, 最新熱門, 我的清單, 按照語言瀏覽, 搜尋, 設定檔. 我的清單 is `Page(My)` when a
    /// service has that page, else `MyList`. No 瀏覽 here (`bar_layout` adds it).
    pub fn items(pages: &[NavPage]) -> Vec<Nav> {
        let page = |k: NavPage| pages.contains(&k).then_some(Nav::Page(k));
        let mut out = vec![Nav::Home];
        out.extend([NavPage::Shows, NavPage::Movies, NavPage::New].into_iter().filter_map(page));
        out.push(page(NavPage::My).unwrap_or(Nav::MyList));
        out.extend(page(NavPage::Languages));
        out.extend([Nav::Search, Nav::Profile]);
        out
    }

    pub fn label(self) -> &'static str {
        match self {
            Nav::Home => "首頁",
            Nav::Page(k) => k.label(),
            Nav::MyList => "我的清單",
            Nav::Notify => "通知",
            Nav::Search => "搜尋 /",
            Nav::Profile => "設定檔 P",
            Nav::Browse => "瀏覽",
            Nav::YouTube => "YouTube",
            Nav::Window(b) => b.label(false),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Nav::Home => "home",
            Nav::Page(k) => k.name(),
            Nav::MyList => "mylist",
            Nav::Notify => "notify",
            Nav::Search => "search",
            Nav::Profile => "profile",
            Nav::Browse => "browse",
            Nav::YouTube => "youtube",
            Nav::Window(b) => b.name(),
        }
    }

    /// The width of the item in the bar: its label and the padding at both sides (REQ-STY-002).
    pub fn width(self) -> f32 {
        match self {
            Nav::Notify => crate::browse_notify::BELL_W,
            _ => item_width(self.label()),
        }
    }

    /// Stays in the bar when it is narrow (not in the 瀏覽 menu).
    fn fixed(self) -> bool {
        matches!(self, Nav::Notify | Nav::Search | Nav::Profile | Nav::Browse)
    }
}

/// Label of the 返回 button of the top bar.
const BACK_LABEL: &str = "返回";

/// Width of a top bar item with `label`: the text (`FONT_BAR` per CJK character,
/// `BAR_NARROW_CHAR` of it for others) and `BAR_ITEM_PAD_X` at both sides.
pub fn item_width(label: &str) -> f32 {
    let text: f32 = label.chars().map(|c| if c.is_ascii() { FONT_BAR * BAR_NARROW_CHAR } else { FONT_BAR }).sum();
    (text + 2.0 * BAR_ITEM_PAD_X).round()
}

/// The 返回 button with its gap.
fn back_w() -> f32 {
    item_width(BACK_LABEL) + BAR_GAP
}

/// The top bar padding at the left and the right: L of the band of the window width (REQ-STY-002).
pub fn bar_pad(width: f32) -> f32 {
    band_style(width).left
}

/// The top bar item rectangle at `x` in top bar `r`, `w` wide: centred in the height.
fn item_rect(r: Rect, x: f32, w: f32) -> Rect {
    Rect::from_min_size(Pos2::new(x, r.center().y - BAR_ITEM_H / 2.0), Vec2::new(w, BAR_ITEM_H))
}

/// The add button in top bar `r`: at the right end, inside the padding, left of the window
/// buttons (`buttons_w` points, 0 without them).
pub fn add_rect(r: Rect, buttons_w: f32) -> Rect {
    let w = ADD_W - BAR_GAP;
    item_rect(r, r.right() - bar_pad(r.width()) - buttons_w - w, w)
}

/// The narrowest window (review F1 of #271): 瀏覽, 搜尋 and 設定檔 with the ends, and the wider of
/// the 返回 button and the add button (never both: 返回 is above the home page, the add button
/// on it only), and the window buttons (UX-CSD-TITLEBAR). Band 1: the narrowest padding.
pub fn bar_min_width() -> f32 {
    row_width(&[Nav::Browse, Nav::Search, Nav::Profile]) + 2.0 * bar_pad(0.0) + back_w().max(ADD_W) + BUTTONS_W
}

/// The width for the items of a top bar `width` wide: less the ends, the 返回 button when
/// `back`, and `reserve` at the right (the add button of M6, the window buttons).
pub fn bar_room(width: f32, back: bool, reserve: f32) -> f32 {
    width - 2.0 * bar_pad(width) - if back { back_w() } else { 0.0 } - reserve
}

/// The items in the bar and in the 瀏覽 menu (UX-NAV-BAR2, REQ-UX-060 (2)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarLayout {
    /// In the bar, left to right. Has `Nav::Browse` when `menu` is not empty.
    pub shown: Vec<Nav>,
    /// In the 瀏覽 menu, top to bottom (the bar order).
    pub menu: Vec<Nav>,
}

/// The width of `items` in a row, with the gaps between them.
fn row_width(items: &[Nav]) -> f32 {
    items.iter().map(|n| n.width() + BAR_GAP).sum::<f32>() - if items.is_empty() { 0.0 } else { BAR_GAP }
}

/// The top bar for `room` points (`bar_room`): every item when they fit; else 瀏覽 at the place
/// of the items that do not fit. The items from the right end of 首頁..按照語言瀏覽 go into the
/// menu first; 搜尋 and 設定檔 stay. Narrower than 瀏覽, 搜尋 and 設定檔: every item but those in
/// the menu (the bar would go past its right end; the window is never that narrow,
/// `bar_min_width`).
pub fn bar_layout(items: &[Nav], room: f32) -> BarLayout {
    if row_width(items) <= room {
        return BarLayout { shown: items.to_vec(), menu: Vec::new() };
    }
    let (links, fixed): (Vec<Nav>, Vec<Nav>) = items.iter().partition(|n| !n.fixed());
    let mut keep = links.len();
    loop {
        let mut shown = links[..keep].to_vec();
        shown.push(Nav::Browse);
        shown.extend(&fixed);
        if keep == 0 || row_width(&shown) <= room {
            return BarLayout { shown, menu: links[keep..].to_vec() };
        }
        keep -= 1;
    }
}

/// A button of the billboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BbButton {
    Play,
    /// 提醒我 (UX-REMIND, REQ-UX-082): only on a title that is not out yet, left of 更多資訊.
    Remind,
    Info,
}

impl BbButton {
    pub fn name(self) -> &'static str {
        match self {
            BbButton::Play => "play",
            BbButton::Remind => "remind",
            BbButton::Info => "info",
        }
    }
}

/// Keyboard focus above the rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Nav(Nav),
    Billboard(BbButton),
    /// An item of the service switch of the page (UX-NAV-SVC-SWITCH, `browse_switch`).
    Switch(ServiceId),
    /// An item of the filter of the merged list of 我的清單 (UX-MERGED-LIST, `merge::ListFilter`).
    Filter(crate::merge::ListFilter),
}

/// The billboard and the focus above the rows (part of `HomeState`).
#[derive(Default)]
pub struct Head {
    /// The billboard of each service that has one.
    pub billboards: BTreeMap<ServiceId, Billboard>,
    /// The genre feed of each service on a 節目 or 電影 page (UX-NAV-GENRE, `browse_feed`).
    pub feeds: BTreeMap<ServiceId, crate::browse_feed::Feed>,
    /// The grid page of each service that gives one on a 電影 or 影集 page (UX-NAV-DSN-GRID,
    /// `browse_grid`).
    pub grids: BTreeMap<ServiceId, crate::browse_grid::Grid>,
    /// None: the focus is on the rows.
    pub focus: Option<Focus>,
    /// The keyboard focus is on the "重新登入" button of the bar of this expired section, just
    /// above its first row (Up from that row; Enter opens the re-login screen, UX-RELOGIN-VISIBLE).
    /// In the merged home the bars are above the first row of the page (`Model::top_bars`).
    pub bar: Option<ServiceId>,
    /// "播放" of the billboard or the card: play this title once its details (loaded without
    /// the page, `DetailsState::direct`) have what a play needs. The `&str` is the entry for the
    /// log (`billboard` or `card`).
    pub play_pending: Option<(TitleKey, &'static str)>,
    /// The services whose `Source::remind_supported` is true: the billboard of a title that is
    /// not out yet has the 提醒我 button (UX-REMIND).
    pub remind: BTreeSet<ServiceId>,
}

impl Head {
    /// The billboard on the page: the one of the first service that has one.
    pub fn shown(&self) -> Option<(ServiceId, &Billboard)> {
        self.billboards.iter().next().map(|(s, b)| (*s, b))
    }

    /// The buttons of the billboard on the page: 更多資訊 only when the title is not playable
    /// (`Billboard::playable`, DEF-BILLBOARD-UNAVAILABLE), with 提醒我 on its left when the
    /// service has reminders (UX-REMIND, REQ-UX-001).
    pub fn buttons(&self) -> Vec<BbButton> {
        match self.shown() {
            Some((s, b)) if b.playable == Some(false) && self.remind.contains(&s) => vec![BbButton::Remind, BbButton::Info],
            Some((_, b)) if b.playable == Some(false) => vec![BbButton::Info],
            Some(_) => vec![BbButton::Play, BbButton::Info],
            None => Vec::new(),
        }
    }
}

/// A row whose items are ranked (REQ-UX-005). **[不確定]** Rule: the Falcor `componentSummary`
/// context `topTen` (docs/catalog/api.md 2.1, docs/ux-flow/research.md section 6, and the
/// `isTop10Supported=true` query of the home request). The real context of the web client's
/// ranked rows is not confirmed yet (research section 7, item 9); change only this function.
pub fn is_ranked(context: &str) -> bool {
    context == "topTen"
}

/// The rank number of item `index` (from 0) of a row with `context`: its place in the row from 1,
/// for the first `RANK_MAX` items of a ranked row.
pub fn rank_of(context: &str, index: usize) -> Option<usize> {
    (is_ranked(context) && index < RANK_MAX).then_some(index + 1)
}

/// The first visible column after one arrow click (REQ-UX-003): one page (`vis` tiles) right or
/// left. Right only while the next page starts at a loaded item; left down to 0. None: no move.
pub fn page_left(left: usize, vis: usize, loaded: usize, right: bool) -> Option<usize> {
    let vis = vis.max(1);
    if right {
        (left + vis < loaded).then_some(left + vis)
    } else {
        (left > 0).then(|| left.saturating_sub(vis))
    }
}

// ---------------------------------------------------------------------------------------------
// Page state (no egui: unit tested)

impl Model {
    /// The billboard of `service` from its home (None: it has none).
    pub(crate) fn set_billboard(&mut self, service: ServiceId, b: Option<Box<Billboard>>, now: Instant) {
        let line = match &b {
            Some(b) if b.playable == Some(false) => format!("billboard service={} id={} buttons=info", service.name(), b.item.id),
            Some(b) => format!("billboard service={} id={}", service.name(), b.item.id),
            None => format!("billboard service={} none", service.name()),
        };
        // The rows in view stay in place when the billboard above them comes or goes.
        let anchor = self.anchor();
        match b {
            Some(b) => self.home.head.billboards.insert(service, *b),
            None => self.home.head.billboards.remove(&service),
        };
        self.restore(anchor);
        self.log(now, line);
        if let Some(Focus::Billboard(f)) = self.home.head.focus {
            let buttons = self.home.head.buttons();
            self.home.head.focus = if buttons.contains(&f) { Some(Focus::Billboard(f)) } else { buttons.first().map(|b| Focus::Billboard(*b)) };
        }
    }

    /// The services whose "登入已失效" bar is under the billboard, above the first row: every bar
    /// of the merged home, in the order of the sections (UX-EXPIRED-ROW-TOP, REQ-MSV-040). Empty
    /// on the other pages and in split mode: there the bar is at the top of its section.
    pub(crate) fn top_bars(&self) -> Vec<ServiceId> {
        if !self.merged_home() || self.nav.tab.is_some() {
            return Vec::new();
        }
        self.home.sections.iter().filter(|s| s.expired.is_some() && !self.bar_later.contains(&s.service)).map(|s| s.service).collect()
    }

    /// The lines of `top_bars` for `browse::home_layout`. The bar says the name of its service;
    /// one that does not (no background update of the login) has the section title above it.
    pub(crate) fn top_bar_lines(&self) -> Vec<Line> {
        let bars = self.top_bars();
        let mut lines = Vec::new();
        for (i, sec) in self.home.sections.iter().enumerate().filter(|(_, s)| bars.contains(&s.service)) {
            if !crate::browse_relogin::has_background_refresh(sec.service) {
                lines.push(Line::Title(i));
            }
            lines.push(Line::Expired(i));
        }
        lines
    }

    /// Put the keyboard focus on the button of the bar of `s` (one of `top_bars`), with the bar
    /// in view.
    fn focus_top_bar(&mut self, s: ServiceId, now: Instant) {
        self.home.head.focus = None;
        self.home.head.bar = Some(s);
        let line = crate::browse::home_layout(self).into_iter().find(|(l, _)| matches!(l, Line::Expired(i) if self.home.sections[*i].service == s));
        if let Some((l, y)) = line {
            let (top, view, h) = (self.home.scroll, self.home.view_h, l.height(self));
            if y < top {
                self.scroll_to(y);
            } else if y + h > top + view {
                self.scroll_to(y + h - view);
            }
        }
        self.log(now, format!("focus bar-relogin={}", s.name()));
    }

    /// An arrow key while the home has `bars` (`top_bars`, not empty): between the bars, and
    /// from and to the first row. False: not used here (`head_key` goes on).
    fn top_bar_key(&mut self, bars: &[ServiceId], dir: Dir, now: Instant) -> bool {
        let no_rows = self.home.rows.is_empty();
        let Some(i) = self.home.head.bar.take().and_then(|s| bars.iter().position(|b| *b == s)) else {
            if self.home.head.focus.is_some() {
                return false;
            }
            let to = match dir {
                Dir::Up if no_rows || self.home.focus == self.first_row() => bars.last(),
                Dir::Down if no_rows => bars.first(),
                _ => None,
            };
            if let Some(&s) = to {
                self.focus_top_bar(s, now);
            }
            return to.is_some();
        };
        match dir {
            Dir::Up if i == 0 => {
                // On to what is above the first row: the billboard, the switch or the top bar.
                self.home.focus = self.first_row();
                return false;
            }
            Dir::Up => self.focus_top_bar(bars[i - 1], now),
            Dir::Down if i + 1 < bars.len() => self.focus_top_bar(bars[i + 1], now),
            Dir::Down if !no_rows => {
                self.ensure_visible();
                self.log(now, format!("focus bar-relogin={} off", bars[i].name()));
            }
            _ => self.home.head.bar = Some(bars[i]),
        }
        true
    }

    /// An arrow key on the home page, for the top bar and the billboard. True: the key was used
    /// here (else it moves the row focus as before).
    pub fn head_key(&mut self, dir: Dir, now: Instant) -> bool {
        // The notification list that stays takes the arrows (UX-NOTIFY, REQ-UX-061 (5)).
        if self.notify_sticky() {
            self.notify_key(dir, now);
            return true;
        }
        if self.nav.menu.is_some() {
            self.menu_key(dir, now);
            return true;
        }
        if self.feed_menu_key(dir, now) {
            return true;
        }
        if self.page() != PageKind::Home {
            return false;
        }
        // The bars above the first row of the merged home (UX-EXPIRED-ROW-TOP).
        let top_bars = self.top_bars();
        if !top_bars.is_empty() && self.top_bar_key(&top_bars, dir, now) {
            return true;
        }
        // The bar of an expired section (UX-RELOGIN-VISIBLE): Up from the first row of the
        // section goes to its button; from the button Down goes back, Up goes on above.
        if let Some(s) = self.home.head.bar {
            // A section without rows (expired, no cache) has the bar as its only line: the focus
            // stays on the last row of the section above, and Up goes back to it.
            let alone = self.rows_of(s).is_empty();
            match dir {
                Dir::Down if !alone => {
                    self.home.head.bar = None;
                    self.ensure_visible();
                    self.log(now, format!("focus bar-relogin={} off", s.name()));
                    return true;
                }
                Dir::Up if alone => {
                    self.home.head.bar = None;
                    self.ensure_visible();
                    self.log(now, format!("focus bar-relogin={} off", s.name()));
                    return true;
                }
                Dir::Up => {
                    self.home.head.bar = None;
                    return false;
                }
                _ => return true,
            }
        }
        // Down from the last row of a section to the bar of the next section when it has no
        // rows (expired, no cache): else the bar is below the last row and the keys never reach
        // it (UX-RELOGIN-VISIBLE, qa (a)).
        if dir == Dir::Down
            && top_bars.is_empty()
            && self.home.head.focus.is_none()
            && let Some(rs) = self.home.rows.get(self.home.focus)
            && self.rows_of(rs.service).end == self.home.focus + 1
            && let Some(i) = self.home.sections.iter().position(|x| x.service == rs.service)
            && let Some(next) = self.home.sections.get(i + 1)
            && next.expired.is_some()
            && self.rows_of(next.service).is_empty()
        {
            let s = next.service;
            self.home.head.bar = Some(s);
            // The bar is the last line of the page: scroll to the end.
            self.scroll_to(f32::MAX);
            self.log(now, format!("focus bar-relogin={}", s.name()));
            return true;
        }
        if dir == Dir::Up
            && top_bars.is_empty()
            && self.home.head.focus.is_none()
            && let Some(rs) = self.home.rows.get(self.home.focus)
            && self.expired_section(rs.service)
            && self.rows_of(rs.service).start == self.home.focus
        {
            let s = rs.service;
            self.home.head.bar = Some(s);
            if let Some(&(_, y)) = crate::browse::home_layout(self).iter().find(|(l, _)| matches!(l, crate::browse::Line::Title(i) if self.home.sections[*i].service == s)) {
                self.scroll_to(y);
            }
            self.log(now, format!("focus bar-relogin={}", s.name()));
            return true;
        }
        let buttons = self.home.head.buttons();
        let bb = !buttons.is_empty();
        let first = |bb: bool| if bb { Some(Focus::Billboard(buttons[0])) } else { None };
        let mut bar = self.bar_layout().shown;
        if self.nav.win_buttons {
            bar.extend(WinButton::ALL.map(Nav::Window));
        }
        // The service switch of the page, between the top bar and the billboard.
        let switch = self.switch_selected().map(Focus::Switch).or_else(|| self.filter_shown().then_some(Focus::Filter(self.my_filter())));
        let next = match (self.home.head.focus, dir) {
            (None, Dir::Up) if self.home.focus == self.first_row() => first(bb).or(switch).or(Some(Focus::Nav(bar[0]))),
            (None, _) => return false,
            (Some(Focus::Nav(n)), Dir::Left | Dir::Right) => {
                // An item that went into the menu (the window got narrower): from 瀏覽.
                let i = bar.iter().position(|x| *x == n).or_else(|| bar.iter().position(|x| *x == Nav::Browse)).unwrap_or(0);
                let i = if dir == Dir::Left { i.saturating_sub(1) } else { (i + 1).min(bar.len() - 1) };
                Some(Focus::Nav(bar[i]))
            }
            (Some(Focus::Nav(n)), Dir::Up) => Some(Focus::Nav(n)),
            (Some(Focus::Nav(_)), Dir::Down) => switch.or(first(bb)),
            (Some(Focus::Switch(s)), Dir::Left | Dir::Right) => self.switch_neighbour(s, dir).map(Focus::Switch).or(switch),
            (Some(Focus::Switch(_)), Dir::Up) => Some(Focus::Nav(bar[0])),
            (Some(Focus::Switch(_)), Dir::Down) => first(bb),
            (Some(Focus::Filter(f)), Dir::Left | Dir::Right) => Some(Focus::Filter(f.neighbour(&crate::merge::ListFilter::MY, dir == Dir::Right))),
            (Some(Focus::Filter(_)), Dir::Up) => Some(Focus::Nav(bar[0])),
            (Some(Focus::Filter(_)), Dir::Down) => first(bb),
            (Some(Focus::Billboard(_)), Dir::Left) => first(bb),
            (Some(Focus::Billboard(_)), Dir::Right) => buttons.last().map(|b| Focus::Billboard(*b)),
            (Some(Focus::Billboard(_)), Dir::Up) => switch.or(Some(Focus::Nav(bar[0]))),
            (Some(Focus::Billboard(_)), Dir::Down) => None,
        };
        if let (None, Some(&s)) = (next, top_bars.first()) {
            // Down from the billboard or the top bar: the first bar comes before the rows.
            self.focus_top_bar(s, now);
            return true;
        }
        self.home.head.focus = next;
        if matches!(next, Some(Focus::Billboard(_))) {
            self.scroll_to(0.0);
        } else if next.is_none() {
            // Back down on the rows: the focused row comes into view when it is not.
            self.ensure_visible();
        }
        match next {
            Some(Focus::Nav(n)) => self.log(now, format!("focus bar={}", n.name())),
            Some(Focus::Billboard(b)) => self.log(now, format!("focus billboard={}", b.name())),
            Some(Focus::Switch(s)) => self.log(now, format!("focus switch={}", s.name())),
            Some(Focus::Filter(f)) => self.log(now, format!("focus filter={}", f.name())),
            None => self.log_focus(now),
        }
        true
    }

    /// A billboard button (click or `Enter`): "播放" plays the title without its details page
    /// (`open_then_play`), "更多資訊" opens the page.
    pub fn billboard_press(&mut self, b: BbButton, now: Instant) {
        let Some((service, item)) = self.home.head.shown().map(|(s, bb)| (s, bb.item.clone())) else { return };
        if !self.home.head.buttons().contains(&b) {
            return;
        }
        if b == BbButton::Remind {
            // No id in the log line (UX-REMIND).
            return self.remind_press(service, &item, "billboard", now);
        }
        self.log(now, format!("billboard {} id={}", b.name(), item.id));
        self.open_then_play(service, item, b == BbButton::Play, "billboard", now);
    }

    /// Open the details page of `item`; with `play`, read its details without the page and play
    /// it once they have what a play needs (`billboard_play_check`, DEF-PLAY-OPENS-DETAIL).
    /// `from`: the entry for the log (`billboard` or `card`).
    fn open_then_play(&mut self, service: ServiceId, item: crate::catalog::TitleRef, play: bool, from: &'static str, now: Instant) {
        if !play {
            return self.open_details(service, item, now);
        }
        let (key, show) = self.load_details(service, item, true, now);
        self.log(now, format!("play direct load id={} kind={}", key.id, if show { "show" } else { "movie" }));
        self.home.head.play_pending = Some((key, from));
        self.billboard_play_check(now);
    }

    /// A button of the open card (UX-CARD, REQ-UX-004): 播放 and 更多資訊 as the billboard
    /// buttons; 我的清單 adds the title to my list or removes it (UX-MYLIST).
    pub fn card_press(&mut self, service: ServiceId, item: crate::catalog::TitleRef, b: CardHit, now: Instant) {
        self.log(now, format!("card {} id={}", b.name(), item.id));
        match b {
            CardHit::MyList => self.list_press(service, &item, "card", now),
            CardHit::Thumb => self.thumb_press(service, &item, "card", now),
            CardHit::Play | CardHit::Picture => self.open_then_play(service, item, true, "card", now),
            CardHit::Info | CardHit::Open => self.open_then_play(service, item, false, "card", now),
        }
    }

    /// The details of a billboard or card "播放" have loaded more: play once the details (and
    /// for a show the episodes of its first season) are there, as `Enter` on the details page
    /// would. A failed load drops the play and shows the details page with its error. So does a
    /// show with nothing to play (no season, or a season with no episode): the page says so
    /// (`browse_details::NO_EPISODES`, DEF-PLAY-DIRECT-EDGES N1).
    pub(crate) fn billboard_play_check(&mut self, now: Instant) {
        let Some((want, from)) = self.home.head.play_pending.clone() else { return };
        let state = match self.details.as_ref().filter(|d| d.key == want) {
            None => Err("the details page was left"),
            Some(d) if matches!(d.load, Load::Failed(_)) => Err("details failed"),
            Some(d) if d.item.kind == Kind::Show && matches!(d.seasons_load, Some(Load::Failed(_))) => Err("seasons failed"),
            Some(d) if d.item.kind == Kind::Show && matches!(d.ep_load, Some(Load::Failed(_))) => Err("episodes failed"),
            Some(d) if d.load != Load::Ready => Ok(false),
            Some(d) if crate::browse_details::no_episodes(d) => Err("no episode to play"),
            Some(d) if d.item.kind == Kind::Show && d.ep_load != Some(Load::Ready) => Ok(false),
            Some(_) => Ok(true),
        };
        let why = match state {
            Ok(false) => return,
            Ok(true) => {
                self.home.head.play_pending = None;
                // Another service than the leased one (DEF-LEASE-SVC-GUARD): back home, the notice.
                if self.play_refused(want.service, now) {
                    return;
                }
                self.request_play(None, now);
                if self.play.is_some() {
                    return;
                }
                "no episode to play"
            }
            Err(why) => why,
        };
        self.home.head.play_pending = None;
        self.log(now, format!("{from} play dropped id={}: {why}", want.id));
        // The error (and its retry) or the reason on the details page.
        if let Some(d) = self.details.as_mut().filter(|d| d.direct) {
            d.direct = false;
            self.stack.push(PageKind::Details);
            self.log(now, format!("page=details open id={} (direct play failed)", want.id));
        }
    }

    /// Back to the home page (a top bar item), at its top with the first row focused (also the
    /// keyboard focus).
    pub fn go_home(&mut self, now: Instant) {
        while self.stack.len() > 1 {
            self.back_now(now);
        }
        self.home.focus = 0;
        self.home.head.focus = None;
        self.scroll_to(0.0);
    }

    /// The service whose profile menu the top bar and the `P` key open: the service of the
    /// focused home row when it has profiles, else the first service with profiles.
    pub fn profile_target(&self, supported: impl Fn(ServiceId) -> bool) -> Option<ServiceId> {
        let focused = self.home.rows.get(self.home.focus).map(|r| r.service);
        focused.filter(|s| supported(*s)).or_else(|| self.home.sections.iter().map(|s| s.service).find(|s| supported(*s)))
    }

    /// 設定檔 of the top bar: the menu's service as `P` gives it (from the focus before), then the
    /// home page (UX-HOME review nit 1: `go_home` moves the focus to the first row).
    pub fn nav_profile(&mut self, supported: impl Fn(ServiceId) -> bool, now: Instant) -> Option<ServiceId> {
        let target = self.profile_target(supported);
        self.go_home(now);
        target
    }

    /// 搜尋 of the top bar: the search page. When it is open (also under a details page), back
    /// to it with its text and results (UX-HOME review nit 2); else from the home page, as `/`.
    pub fn nav_search(&mut self, now: Instant) {
        if self.stack.contains(&PageKind::Search) {
            while self.page() != PageKind::Search {
                self.back_now(now);
            }
            return;
        }
        self.go_home(now);
        self.open_search(now);
    }

    /// The top bar items and the 瀏覽 menu for the last drawn width (UX-NAV-BAR2).
    pub fn bar_layout(&self) -> BarLayout {
        bar_layout(&self.bar_items(), self.nav.bar_room.unwrap_or(f32::INFINITY))
    }

    /// The items of the bar: `Nav::items` of the pages, and the bell left of 搜尋 while the page
    /// has notifications (UX-NOTIFY).
    pub fn bar_items(&self) -> Vec<Nav> {
        let mut items = Nav::items(&self.nav_pages());
        // YouTube is a page of its own, never a section of the home (REQ-YT-060): before 搜尋.
        if self.nav.yt.is_some() {
            let at = items.iter().position(|n| *n == Nav::Search).unwrap_or(items.len());
            items.insert(at, Nav::YouTube);
        }
        if self.notify_shown() {
            let at = items.iter().position(|n| *n == Nav::Search).unwrap_or(items.len());
            items.insert(at, Nav::Notify);
        }
        items
    }

    /// The width for the top bar items (`bar_room`), each frame. A new split of the bar is
    /// logged (`bar room=<points> shown=<items> menu=<items>`); without a menu the 瀏覽 menu
    /// closes.
    pub fn set_bar_room(&mut self, room: f32, now: Instant) {
        self.nav.bar_room = Some(room);
        let l = self.bar_layout();
        let names = |v: &[Nav]| v.iter().map(|n| n.name()).collect::<Vec<_>>().join(",");
        let line = format!("shown={} menu={}", names(&l.shown), names(&l.menu));
        if line != self.nav.bar_line {
            self.log(now, format!("bar room={room:.0} {line}"));
            self.nav.bar_line = line;
        }
        if l.menu.is_empty() && self.nav.menu.is_some() {
            self.menu_close("resize", now);
        }
        if let Some(i) = self.nav.menu {
            self.nav.menu = Some(i.min(l.menu.len().saturating_sub(1)));
        }
    }

    /// 瀏覽 (click or `Enter`): open the menu with the first item highlighted, or close it.
    pub fn menu_toggle(&mut self, now: Instant) {
        if self.nav.menu.is_some() {
            self.menu_close("browse", now);
            return;
        }
        let items = self.bar_layout().menu;
        if items.is_empty() {
            return;
        }
        self.nav.menu = Some(0);
        let names: Vec<&str> = items.iter().map(|n| n.name()).collect();
        self.log(now, format!("menu=browse open items={}", names.join(",")));
    }

    /// Close the 瀏覽 menu (`via`: what closed it).
    pub fn menu_close(&mut self, via: &str, now: Instant) {
        if self.nav.menu.take().is_some() {
            self.log(now, format!("menu=browse close via={via}"));
        }
    }

    /// An arrow key while the 瀏覽 menu is open: `↑` `↓` move the highlight, `←` `→` do nothing.
    fn menu_key(&mut self, dir: Dir, now: Instant) {
        let (Some(i), n) = (self.nav.menu, self.bar_layout().menu.len()) else { return };
        let j = match dir {
            Dir::Up => i.saturating_sub(1),
            Dir::Down => (i + 1).min(n.saturating_sub(1)),
            Dir::Left | Dir::Right => i,
        };
        self.nav.menu = Some(j);
        if let Some(item) = self.bar_layout().menu.get(j) {
            self.log(now, format!("focus menu={}", item.name()));
        }
    }

    /// `Enter` while the 瀏覽 menu is open: close it; the highlighted item to run.
    pub fn menu_pick(&mut self, now: Instant) -> Option<Nav> {
        let i = self.nav.menu?;
        let item = self.bar_layout().menu.get(i).copied();
        self.menu_close("pick", now);
        item
    }

    /// An arrow of row `i` (REQ-UX-003): scroll the row by one page, the focus of the row to
    /// its first visible tile.
    pub fn row_page(&mut self, i: usize, right: bool, now: Instant) {
        let vis = self.home.vis_cols.max(1);
        self.fix_mixed(i);
        let Some(r) = self.home.rows.get_mut(i) else { return };
        let Some(left) = page_left(r.left, vis, r.row.items.len(), right) else {
            // At the last loaded card: the arrow shows while the service has more (REQ-BRW-013).
            if right {
                self.maybe_more(i, now);
            }
            return;
        };
        r.left = left;
        r.col = left;
        self.home.head.focus = None;
        self.log(now, format!("row={i} arrow={} left={left}", if right { "right" } else { "left" }));
        self.maybe_more(i, now);
    }
}

// ---------------------------------------------------------------------------------------------
// Drawing

/// What the top bar shows.
pub struct BarView {
    /// A page above the home page: the 返回 button.
    pub back: bool,
    /// The page the bar highlights (`bar_page`): under a details page, the page it opened from.
    pub page: PageKind,
    /// A service has profiles: 設定檔 is enabled.
    pub profiles: bool,
    /// The keyboard focus (home page only).
    pub focus: Option<Nav>,
    /// The page shown in the home view (None: the home).
    pub tab: Option<NavPage>,
    /// The items in the bar and in the 瀏覽 menu (`Model::bar_layout`).
    pub layout: BarLayout,
    /// The 瀏覽 menu is open, with this item highlighted.
    pub menu: Option<usize>,
    /// The page under the bar is scrolled down: black background, else the shade (REQ-STY-002).
    pub scrolled: bool,
    /// Room kept at the right end (the add button of M6, the window buttons).
    pub reserve: f32,
    /// The bell has a dot (a notification is not read), and its list is open (UX-NOTIFY).
    pub notify_unread: bool,
    pub notify_open: bool,
    /// The YouTube pages are shown (`NavState::youtube_on`): the home view items are not.
    pub youtube: bool,
}

/// A click in the top bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarHit {
    Back,
    /// An item of the bar (`Nav::Browse`: open or close the menu).
    Nav(Nav),
    /// An item of the 瀏覽 menu.
    Menu(Nav),
    /// A click outside the open 瀏覽 menu.
    MenuClose,
}

/// One drawn top bar item, for the `NFVIEW_UI_LAYOUT` line: name, rectangle, text width, the
/// page shown.
pub struct BarItem {
    pub name: &'static str,
    pub rect: Rect,
    pub text_w: f32,
    pub selected: bool,
    /// The mouse is on it.
    pub hovered: bool,
}

/// The page the top bar highlights for the page stack `stack`: the top page, or under a details
/// page the page it opened from (DEF-NAVBAR-HIGHLIGHT). Details from 節目 highlight 節目, from the
/// home 首頁, from 搜尋 搜尋, also with 返回 in the bar.
pub fn bar_page(stack: &[PageKind]) -> PageKind {
    stack.iter().rev().copied().find(|p| *p != PageKind::Details).unwrap_or(PageKind::Home)
}

/// The top bar item `n` is the page shown.
fn nav_active(n: Nav, v: &BarView) -> bool {
    match (n, v.page) {
        (Nav::YouTube, _) => v.youtube,
        (Nav::Home, PageKind::Home) => v.tab.is_none() && !v.youtube,
        (Nav::Page(k), PageKind::Home) => v.tab == Some(k) && !v.youtube,
        (Nav::Search, PageKind::Search) => true,
        // 瀏覽 while the page shown is in its menu.
        (Nav::Browse, _) => v.layout.menu.iter().any(|m| nav_active(*m, v)),
        _ => false,
    }
}

/// The rectangle of item `i` of the 瀏覽 menu that opens under `browse` (the 瀏覽 item).
pub fn menu_item_rect(browse: Rect, i: usize) -> Rect {
    Rect::from_min_size(Pos2::new(browse.left(), browse.bottom() + 6.0 + i as f32 * MENU_ITEM_H), Vec2::new(180.0, MENU_ITEM_H))
}

/// The keyboard focus ring around `r` with corner radius `radius` (REQ-STY-010): white, 2 wide,
/// outside the element.
pub fn focus_ring(p: &egui::Painter, r: Rect, radius: f32) {
    p.rect_stroke(r, radius, Stroke::new(FOCUS_W, FOCUS), StrokeKind::Outside);
}

/// One top bar item in `r` (REQ-STY-002): a pill with the label centred. The page shown has a
/// light background and white text; the others have no background and dimmer text. Returns the
/// response and the text width.
fn bar_item(ui: &mut egui::Ui, r: Rect, label: &str, id: egui::Id, selected: bool, enabled: bool, focused: bool) -> (egui::Response, f32) {
    let resp = ui.interact(r, id, Sense::click());
    let hover = enabled && resp.hovered();
    let p = ui.painter();
    if selected {
        p.rect_filled(r, RADIUS_BAR_ITEM, BAR_BG_SELECTED);
    } else if hover {
        p.rect_filled(r, RADIUS_BAR_ITEM, BAR_BG_HOVER);
    }
    let colour = match (enabled, selected || hover) {
        (false, _) => BAR_TEXT_DISABLED,
        (true, true) => BAR_TEXT_SELECTED,
        (true, false) => BAR_TEXT,
    };
    let g = p.layout_no_wrap(label.to_string(), FontId::proportional(FONT_BAR), colour);
    let text_w = g.size().x;
    p.galley(r.center() - g.size() / 2.0, g, colour);
    if focused {
        focus_ring(p, r, RADIUS_BAR_ITEM);
    }
    (resp, text_w)
}

/// The top bar background in `r` (REQ-STY-002): black once the page scrolled, else a shade
/// from black at 0.8 at the top to clear at the bottom.
fn bar_background(p: &egui::Painter, r: Rect, scrolled: bool) {
    if scrolled {
        p.rect_filled(r, 0.0, BAR_SCROLLED);
        return;
    }
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(r.left_top(), BAR_SHADE);
    mesh.colored_vertex(r.right_top(), BAR_SHADE);
    mesh.colored_vertex(r.right_bottom(), Color32::TRANSPARENT);
    mesh.colored_vertex(r.left_bottom(), Color32::TRANSPARENT);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(mesh);
}

/// The top bar (REQ-UX-002, REQ-STY-002) in `r`, with the 瀏覽 menu when it is open. 返回, the
/// pages and 瀏覽 start at the left padding; 搜尋 and 設定檔 end at the right padding (left of
/// the reserve). Returns the click and the drawn items.
pub fn draw_bar(ui: &mut egui::Ui, r: Rect, v: &BarView) -> (Option<BarHit>, Vec<BarItem>) {
    bar_background(ui.painter(), r, v.scrolled);
    let pad = bar_pad(r.width());
    let mut hit = None;
    let mut items = Vec::new();
    let mut x = r.left() + pad;
    if v.back {
        let b = item_rect(r, x, item_width(BACK_LABEL));
        let (resp, text_w) = bar_item(ui, b, BACK_LABEL, egui::Id::unique("bar-back"), false, true, false);
        if resp.clicked() {
            hit = Some(BarHit::Back);
        }
        items.push(BarItem { name: "back", rect: b, text_w, selected: false, hovered: resp.hovered() });
        x += back_w();
    }
    // 搜尋 and 設定檔 at the right end, the others from the left.
    let right_from = v.layout.shown.iter().position(|n| matches!(n, Nav::Notify | Nav::Search | Nav::Profile)).unwrap_or(v.layout.shown.len());
    let right_w = row_width(&v.layout.shown[right_from..]);
    let mut browse = None;
    for (i, &n) in v.layout.shown.iter().enumerate() {
        if i == right_from {
            x = x.max(r.right() - pad - v.reserve - right_w);
        }
        let b = item_rect(r, x, n.width());
        x += n.width() + BAR_GAP;
        if n == Nav::Browse {
            browse = Some(b);
        }
        let enabled = match n {
            Nav::MyList => false,
            Nav::Profile => v.profiles,
            _ => true,
        };
        let selected = nav_active(n, v) || (n == Nav::Browse && v.menu.is_some()) || (n == Nav::Notify && v.notify_open);
        let (resp, text_w) = if n == Nav::Notify {
            (crate::browse_notify::draw_bell(ui, b, egui::Id::unique(("bar-item", n.name())), v.notify_unread, v.notify_open, v.focus == Some(n)), 0.0)
        } else {
            bar_item(ui, b, n.label(), egui::Id::unique(("bar-item", n.name())), selected, enabled, v.focus == Some(n))
        };
        let resp = if n == Nav::MyList { resp.on_hover_text(MYLIST_LATER) } else { resp };
        if resp.clicked() && (enabled || n == Nav::MyList) {
            hit = Some(BarHit::Nav(n));
        }
        items.push(BarItem { name: n.name(), rect: b, text_w, selected, hovered: resp.hovered() });
    }
    if let (Some(sel), Some(b)) = (v.menu, browse) {
        let area = Rect::from_min_max(menu_item_rect(b, 0).min, menu_item_rect(b, v.layout.menu.len().saturating_sub(1)).max);
        egui::Area::new(egui::Id::unique("browse-menu")).order(egui::Order::Foreground).fixed_pos(area.min).show(ui.ctx(), |ui| {
            ui.painter().rect_filled(area.expand(4.0), RADIUS_MENU, MENU_BG);
            for (i, &n) in v.layout.menu.iter().enumerate() {
                let ir = menu_item_rect(b, i);
                let enabled = n != Nav::MyList;
                let text = egui::RichText::new(n.label()).color(if enabled { Color32::WHITE } else { BAR_TEXT_DISABLED });
                let resp = ui.put(ir, egui::Button::selectable(nav_active(n, v), text));
                if i == sel {
                    ui.painter().rect_stroke(ir.shrink(1.0), RADIUS_MENU_FOCUS, Stroke::new(FOCUS_W, FOCUS), StrokeKind::Inside);
                }
                if resp.clicked() {
                    hit = Some(BarHit::Menu(n));
                }
            }
        });
        // A click anywhere else closes the menu (a click on 瀏覽 toggles it).
        let outside = ui.ctx().input(|i| i.pointer.primary_released() && i.pointer.interact_pos().is_some_and(|p| !area.expand(4.0).contains(p) && !b.contains(p)));
        if hit.is_none() && outside {
            hit = Some(BarHit::MenuClose);
        }
    }
    (hit, items)
}

/// The billboard in `r` (REQ-UX-001). `tex`: the backdrop texture when it is ready. Returns the
/// button clicked.
pub fn draw_billboard(ui: &mut egui::Ui, clip: Rect, r: Rect, b: &Billboard, tex: Option<egui::TextureId>, focus: Option<BbButton>, remind: Option<crate::browse_remind::RemindButton>) -> Option<BbButton> {
    let p = ui.painter_at(clip.intersect(r));
    match tex {
        Some(tex) => {
            // Cover `r` with the 16:9 backdrop, cut at the top and bottom (or the sides).
            let (ra, ia) = (r.width() / r.height().max(1.0), 16.0 / 9.0);
            let uv = if ra > ia {
                let h = ia / ra;
                Rect::from_min_max(Pos2::new(0.0, (1.0 - h) / 2.0), Pos2::new(1.0, (1.0 + h) / 2.0))
            } else {
                let w = ra / ia;
                Rect::from_min_max(Pos2::new((1.0 - w) / 2.0, 0.0), Pos2::new((1.0 + w) / 2.0, 1.0))
            };
            p.image(tex, r, uv, BILLBOARD_TINT);
        }
        None => {
            p.rect_filled(r, 0.0, BILLBOARD_EMPTY);
        }
    }
    // Dark to the left, so the text stays readable.
    let mid = r.left() + r.width() * 0.6;
    let dark = BILLBOARD_SHADE;
    p.rect_filled(Rect::from_min_max(r.min, Pos2::new(r.left() + r.width() * 0.2, r.bottom())), 0.0, dark);
    let mut mesh = egui::Mesh::default();
    let x0 = r.left() + r.width() * 0.2;
    mesh.colored_vertex(Pos2::new(x0, r.top()), dark);
    mesh.colored_vertex(Pos2::new(mid, r.top()), Color32::TRANSPARENT);
    mesh.colored_vertex(Pos2::new(mid, r.bottom()), Color32::TRANSPARENT);
    mesh.colored_vertex(Pos2::new(x0, r.bottom()), dark);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(mesh);

    let left = r.left() + MARGIN;
    let wrap = (r.width() * 0.45).clamp(280.0, 620.0);
    let g = p.layout(b.item.title.clone(), FontId::proportional(FONT_BILLBOARD_TITLE), Color32::WHITE, wrap);
    let mut y = r.top() + 36.0;
    p.galley(Pos2::new(left, y), g.clone(), Color32::WHITE);
    y += g.size().y + 12.0;
    let mut job = egui::text::LayoutJob::simple(b.synopsis.clone(), FontId::proportional(FONT_BILLBOARD_SYNOPSIS), Color32::WHITE, wrap);
    job.wrap.max_rows = 4;
    let g = ui.fonts_mut(|f| f.layout_job(job));
    p.galley(Pos2::new(left, y), g, Color32::WHITE);

    let by = r.bottom() - 64.0;
    let mut hit = None;
    let mut x = left;
    let info = (BbButton::Info, "更多資訊", 140.0);
    let buttons: Vec<(BbButton, &str, f32)> = match (b.playable == Some(false), remind) {
        (true, Some(rb)) => vec![(BbButton::Remind, rb.label(), 140.0), info],
        (true, None) => vec![info],
        (false, _) => vec![(BbButton::Play, "播放", 120.0), info],
    };
    for (btn, label, w) in buttons {
        let br = Rect::from_min_size(Pos2::new(x, by), Vec2::new(w, 40.0));
        if ui.put(br, egui::Button::new(egui::RichText::new(label).size(FONT_BILLBOARD_BUTTON))).clicked() {
            hit = Some(btn);
        }
        if focus == Some(btn) {
            focus_ring(&p, br, RADIUS_BILLBOARD_FOCUS);
        }
        x += w + 16.0;
    }
    hit
}

/// The arrows of a row (REQ-UX-003) at both ends of `tiles` (the tile band of the row, as wide
/// as the window), shown while the mouse is on `row`. Returns Some(true) for a click on the right
/// arrow, Some(false) on the left one. Call it after the tiles, so the arrows get the click.
pub fn row_arrows(ui: &mut egui::Ui, row: Rect, tiles: Rect, can_left: bool, can_right: bool, id: egui::Id) -> Option<bool> {
    // Not under the details page (a disabled `ui`).
    if !ui.is_enabled() || !ui.rect_contains_pointer(row) {
        return None;
    }
    // In the left edge L of the band, less 4.
    let w = band_style(tiles.width()).left - 4.0;
    let mut hit = None;
    for (right, can) in [(false, can_left), (true, can_right)] {
        let x = if right { tiles.right() - w } else { tiles.left() };
        let a = Rect::from_min_size(Pos2::new(x, tiles.top()), Vec2::new(w, tiles.height()));
        let p = ui.painter();
        p.rect_filled(a, RADIUS_ARROW, ARROW_BG);
        let c = a.center();
        let (dx, dy) = (if right { 5.0 } else { -5.0 }, 10.0);
        let colour = if can { Color32::WHITE } else { ARROW_DISABLED };
        let stroke = Stroke::new(3.0, colour);
        p.line_segment([Pos2::new(c.x - dx, c.y - dy), Pos2::new(c.x + dx, c.y)], stroke);
        p.line_segment([Pos2::new(c.x + dx, c.y), Pos2::new(c.x - dx, c.y + dy)], stroke);
        if ui.interact(a, id.with(right), Sense::click()).clicked() && can {
            hit = Some(right);
        }
    }
    hit
}

/// The rank number `n` beside the poster in `tile` (REQ-UX-005): the normal text colour and
/// font on a dark box at the top left corner.
pub fn draw_rank(p: &egui::Painter, tile: Rect, n: usize) {
    let g = p.layout_no_wrap(n.to_string(), FontId::proportional(FONT_RANK), Color32::WHITE);
    let r = Rect::from_min_size(tile.min + Vec2::new(6.0, 6.0), g.size() + Vec2::new(16.0, 4.0));
    p.rect_filled(r, RADIUS_RANK, RANK_BG);
    p.galley(r.center() - g.size() / 2.0, g, Color32::WHITE);
}

// ---------------------------------------------------------------------------------------------
// 讚 (UX-RATING-NF, REQ-UX-008)

/// Text of the 讚 button while the title is not rated, and the text drawn in it.
pub const THUMB_UP_TEXT: &str = "讚";
/// Text of the 讚 button while the title is rated 讚.
pub const THUMB_DONE_TEXT: &str = "已按讚";

/// 讚 state of the browse window (`Model::thumbs`).
#[derive(Default)]
pub struct Thumbs {
    /// The services whose `Source::thumb_supported` is true (set at the start).
    pub supported: BTreeSet<ServiceId>,
    /// Changes sent and not answered yet, with the time of the press.
    pub busy: HashMap<TitleKey, Instant>,
    /// Whether a title is rated 讚, as the last `DetailModal` or the last answer said. A title
    /// that is not here is not rated.
    pub up: HashMap<TitleKey, bool>,
}

/// The state of the 讚 button of a title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThumbButton {
    pub up: bool,
    /// A change was sent: the button waits for the reply.
    pub busy: bool,
}

impl ThumbButton {
    /// The text of the button: 已按讚 while rated, else 讚.
    pub fn label(self) -> &'static str {
        if self.up { THUMB_DONE_TEXT } else { THUMB_UP_TEXT }
    }
}

impl Model {
    /// The 讚 button of `key`. None: the service has no rating (no button).
    pub fn thumb_button(&self, key: &TitleKey) -> Option<ThumbButton> {
        if !self.thumbs.supported.contains(&key.service) {
            return None;
        }
        Some(ThumbButton { up: self.thumbs.up.get(key).copied().unwrap_or(false), busy: self.thumbs.busy.contains_key(key) })
    }

    /// Keep the rating a `DetailModal` or a card read (`rating`: `thumbRating`). Not while a change
    /// of the title is in flight (its answer sets it). None: nothing.
    pub(crate) fn thumb_seen(&mut self, key: &TitleKey, up: Option<bool>) {
        if let Some(up) = up.filter(|_| !self.thumbs.busy.contains_key(key)) {
            self.thumbs.up.insert(key.clone(), up);
        }
    }

    /// A press of the 讚 button of `item` (`via`: `details` or `card`): rate it 讚, or take the
    /// rating back when it is rated. One request; none while one for the title is in flight.
    pub fn thumb_press(&mut self, service: ServiceId, item: &TitleRef, via: &str, now: Instant) {
        let key = TitleKey::new(service, item.id.clone());
        let Some(b) = self.thumb_button(&key) else {
            self.log(now, format!("thumb press id={} via={via}: no rating", item.id));
            return;
        };
        if b.busy {
            self.log(now, format!("thumb press id={} via={via}: busy", item.id));
            return;
        }
        let up = !b.up;
        self.thumbs.busy.insert(key, now);
        self.log(now, format!("thumb send id={} up={up} via={via}", item.id));
        self.send(Job::Thumb { service, item: item.clone(), up }, false);
    }

    /// The 讚 button of the details page pressed (click).
    pub(crate) fn details_thumb_press(&mut self, now: Instant) {
        let Some((service, item)) = self.details.as_ref().map(|d| (d.key.service, d.item.clone())) else { return };
        self.thumb_press(service, &item, "details", now);
    }

    /// The reply of a `Job::Thumb`: on success the button shows what the answer says, else one
    /// line of error at the bottom and the button as before.
    pub(crate) fn thumb_done(&mut self, service: ServiceId, item: TitleRef, up: bool, r: Res<bool>, now: Instant) {
        let key = TitleKey::new(service, item.id.clone());
        let ms = self.thumbs.busy.remove(&key).map_or(0, |t| now.saturating_duration_since(t).as_millis());
        match r {
            Ok(is_up) => {
                self.log(now, format!("thumb done id={} up={up} rated={is_up} ms={ms}", item.id));
                self.thumbs.up.insert(key, is_up);
            }
            Err(e) => {
                self.log(now, format!("error thumb id={} up={up} ms={ms} ({e})", item.id));
                if matches!(e, CatalogError::NotLoggedIn(_)) {
                    self.mark_expired(service, "thumb", now);
                    self.notice = Some(("讚沒有更新：登入已失效".to_string(), now));
                } else {
                    self.notice = Some((format!("讚沒有更新：{e}"), now));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// My list (UX-MYLIST, REQ-UX-007)

/// Text of the 我的清單 button while the title is not in the list.
pub const LIST_ADD: &str = "加入我的清單";
/// Text of the 我的清單 button while the title is in the list.
pub const LIST_REMOVE: &str = "移除";

/// My list state of the browse window (`Model::lists`).
#[derive(Default)]
pub struct Lists {
    /// The services whose `Source::list_supported` is true (set at the start). The titles of
    /// the others have no 我的清單 button.
    pub supported: BTreeSet<ServiceId>,
    /// Changes sent and not answered yet, with the time of the press: the button takes no
    /// press until the reply (no add and remove from a double press).
    pub busy: HashMap<TitleKey, Instant>,
    /// The rank of a list row dropped when it became empty, by tab and service: the row comes
    /// back at the same place.
    gone: HashMap<(Tab, ServiceId), usize>,
}

/// The state of the 我的清單 button of a title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListButton {
    pub in_list: bool,
    /// A change was sent: the button waits for the reply.
    pub busy: bool,
}

impl ListButton {
    /// The text of the button: what a press does.
    pub fn label(self) -> &'static str {
        if self.in_list { LIST_REMOVE } else { LIST_ADD }
    }

    /// For log lines: `add`, `remove` or `busy`.
    pub fn name(self) -> &'static str {
        match (self.busy, self.in_list) {
            (true, _) => "busy",
            (false, true) => "remove",
            (false, false) => "add",
        }
    }
}

impl Model {
    /// The 我的清單 button of `key`. None: the service has no my list (no button, REQ-UX-007).
    /// The title is in the list when it is in a `queue` row of the service on the home.
    pub fn list_button(&self, key: &TitleKey) -> Option<ListButton> {
        if !self.lists.supported.contains(&key.service) {
            return None;
        }
        let in_list = self.home_tab().rows.iter().any(|r| r.service == key.service && r.row.context == LIST_CONTEXT && r.row.items.iter().any(|t| t.id == key.id));
        Some(ListButton { in_list, busy: self.lists.busy.contains_key(key) })
    }

    /// A press of the 我的清單 button of `item` (`via`: `details` or `card`): add it, or remove
    /// it when it is in the list. One request; none while one for the title is in flight.
    pub fn list_press(&mut self, service: ServiceId, item: &TitleRef, via: &str, now: Instant) {
        let key = TitleKey::new(service, item.id.clone());
        let Some(b) = self.list_button(&key) else {
            self.log(now, format!("list press id={} via={via}: no my list", item.id));
            return;
        };
        if b.busy {
            self.log(now, format!("list press id={} via={via}: busy", item.id));
            return;
        }
        let add = !b.in_list;
        self.lists.busy.insert(key, now);
        self.log(now, format!("list send id={} add={add} via={via}", item.id));
        self.send(Job::List { service, item: item.clone(), add }, false);
    }

    /// `Enter` on the 我的清單 button of the details page.
    pub(crate) fn details_list_press(&mut self, now: Instant) {
        let Some((service, item)) = self.details.as_ref().map(|d| (d.key.service, d.item.clone())) else { return };
        self.list_press(service, &item, "details", now);
    }

    /// `Tab` on the details page (REQ-UX-051): the keyboard focus goes from the play button to
    /// the 我的清單 button and back. No button (no my list): the focus stays on play.
    pub fn details_tab(&mut self, now: Instant) {
        let Some(key) = self.details.as_ref().map(|d| d.key.clone()) else { return };
        let has = self.list_button(&key).is_some();
        let Some(d) = self.details.as_mut() else { return };
        d.list_focus = has && !d.list_focus;
        let to = if d.list_focus { "mylist" } else { "play" };
        self.log(now, format!("details focus={to}"));
    }

    /// The reply of a `Job::List`: on success the list rows change (`list_rows`), else one line
    /// of error at the bottom and the button as before.
    pub(crate) fn list_done(&mut self, service: ServiceId, item: TitleRef, add: bool, r: Res<bool>, now: Instant) {
        let key = TitleKey::new(service, item.id.clone());
        let ms = self.lists.busy.remove(&key).map_or(0, |t| now.saturating_duration_since(t).as_millis());
        match r {
            Ok(in_list) => {
                self.log(now, format!("list done id={} add={add} in_list={in_list} ms={ms}", item.id));
                self.list_answer_rows(service, &item, in_list, now);
            }
            Err(e) => {
                self.log(now, format!("error list id={} add={add} ms={ms} ({e})", item.id));
                // A login that expired: the bar says it (REQ-MSV-040 (2)); no English text.
                if matches!(e, CatalogError::NotLoggedIn(_)) {
                    self.mark_expired(service, "list", now);
                    self.notice = Some(("我的清單沒有更新：登入已失效".to_string(), now));
                } else {
                    self.notice = Some((format!("我的清單沒有更新：{e}"), now));
                }
            }
        }
    }

    /// `list_rows` for the home and the 我的清單 page (the answer of a list change).
    pub(crate) fn list_answer_rows(&mut self, service: ServiceId, item: &TitleRef, in_list: bool, now: Instant) {
        for tab in [None, Some(NavPage::My)] {
            self.with_tab(tab, |m| m.list_rows(tab, service, item, in_list, now));
        }
    }

    /// Put `item` in the list row of `service` in the shown state (`self.home`, the state of
    /// `tab`), or take it out (`in_list` false), with no request. The row is the first `queue`
    /// row of the service. A new title goes to its front, as the service puts it. No row and a
    /// title to add: a new row, at the place of the row dropped before, else after the last row
    /// of the service. The row is dropped when it becomes empty. The focus stays on the same
    /// row and title.
    fn list_rows(&mut self, tab: Tab, service: ServiceId, item: &TitleRef, in_list: bool, now: Instant) {
        if !self.home.sections.iter().any(|s| s.service == service && s.load == Load::Ready && s.expired.is_none()) {
            return;
        }
        let range = self.rows_of(service);
        let tab_name = tab.map_or("home", NavPage::name);
        let found = range.clone().find(|&i| self.home.rows[i].row.context == LIST_CONTEXT);
        match (found, in_list) {
            (Some(ri), true) => {
                let r = &mut self.home.rows[ri];
                if r.row.items.iter().any(|t| t.id == item.id) {
                    return;
                }
                r.row.items.insert(0, item.clone());
                r.row.length += 1;
                // The focus and the first visible column stay on the same titles.
                r.col += 1;
                if r.left > 0 {
                    r.left += 1;
                }
                let n = r.row.items.len();
                r.next = (n < r.row.length).then_some(n as u32);
                let len = r.row.length;
                self.log(now, format!("list row tab={tab_name} service={} id={} op=insert row={ri} items={len}", service.name(), item.id));
            }
            (Some(ri), false) => {
                let r = &mut self.home.rows[ri];
                let Some(c) = r.row.items.iter().position(|t| t.id == item.id) else { return };
                r.row.items.remove(c);
                r.row.length = r.row.length.saturating_sub(1);
                let n = r.row.items.len();
                r.next = (n < r.row.length).then_some(n as u32);
                if c < r.col {
                    r.col -= 1;
                }
                if c < r.left {
                    r.left -= 1;
                }
                r.col = r.col.min(n.saturating_sub(1));
                r.left = r.left.min(r.col);
                let (rank, len) = (r.row.rank, r.row.length);
                if n > 0 || len > 0 {
                    self.log(now, format!("list row tab={tab_name} service={} id={} op=remove row={ri} items={len}", service.name(), item.id));
                    return;
                }
                // The list is empty: its row goes, as the service gives no empty row.
                self.lists.gone.insert((tab, service), rank);
                let anchor = self.anchor();
                self.home.rows.remove(ri);
                let last = self.home.rows.len().saturating_sub(1);
                if self.home.focus > ri {
                    self.home.focus -= 1;
                }
                self.home.focus = self.home.focus.min(last);
                self.restore(anchor.map(|(a, off)| (if a > ri { a - 1 } else { a.min(last) }, off)));
                self.log(now, format!("list row tab={tab_name} service={} id={} op=drop row={ri} items=0", service.name(), item.id));
            }
            (None, true) => {
                let rows = &self.home.rows[range.clone()];
                let rank = self.lists.gone.get(&(tab, service)).copied().unwrap_or_else(|| rows.iter().map(|r| r.row.rank + 1).max().unwrap_or(0));
                let generation = rows.first().map_or(0, |r| r.row.id.generation);
                let at = range.start + rows.partition_point(|r| r.row.rank <= rank);
                let row = Row { rank, id: RowId { generation, list_id: format!("mylist-{}", service.name()) }, context: LIST_CONTEXT.into(), name: NavPage::My.label().into(), length: 1, items: vec![item.clone()] };
                let anchor = self.anchor();
                let had = !self.home.rows.is_empty();
                self.home.rows.insert(at, RowState { service, row, next: None, loading: false, failed: false, col: 0, left: 0, asked: None, end_wait: false, svc: Vec::new() });
                if had && self.home.focus >= at {
                    self.home.focus += 1;
                }
                self.restore(anchor.map(|(a, off)| (if a >= at { a + 1 } else { a }, off)));
                self.log(now, format!("list row tab={tab_name} service={} id={} op=add row={at} items=1", service.name(), item.id));
            }
            (None, false) => {}
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Cards (UX-CARD, REQ-UX-004, 006, 063)

/// The mouse stays this long on a tile, then its card opens (REQ-UX-004: about 0.4 s).
pub const CARD_WAIT: std::time::Duration = std::time::Duration::from_millis(400);
/// The card grows to its full size in this time, and shrinks back in the same time (lead
/// decision 131: fully open within 250 ms of the start; `docs/design/DEF-CARD-HOVER-JANK.md` 4).
pub const CARD_GROW: std::time::Duration = std::time::Duration::from_millis(200);
/// The last part of `CARD_WAIT` is drawn frame by frame, so the card starts to grow on a frame of
/// the display's own rhythm, not on a timer frame between 2 of them (DEF-DIALOG-SPEED).
pub const CARD_WAIT_FRAMES: std::time::Duration = std::time::Duration::from_millis(50);
/// Width of the open card over the width of its tile (REQ-STY-005: about 1.5).
pub const CARD_SCALE: f32 = 1.5;

/// Card size of a home row in a window `w` points wide, and the number of fully visible cards
/// (REQ-STY-003): the band table and the card width formula, 16:9. Part of the next card shows
/// at the right end.
pub fn card_size(w: f32) -> (Vec2, usize) {
    let cw = card_w(w);
    (Vec2::new(cw, cw * 9.0 / 16.0), band_style(w).cards)
}

/// The progress bar on card `tile` (REQ-STY-004): inside the picture at the bottom, 60 % of the
/// card wide, centred.
pub fn progress_rect(tile: Rect) -> Rect {
    use crate::theme::home::{PROGRESS_BOTTOM, PROGRESS_W};
    let w = tile.width() * PROGRESS_W;
    Rect::from_min_size(Pos2::new(tile.center().x - w / 2.0, tile.bottom() - PROGRESS_BOTTOM - PROGRESS_H), Vec2::new(w, PROGRESS_H))
}

/// What a home card shows for its title (UX-CARD-ART, REQ-UX-063).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardTitle {
    /// Nothing: the picture has the title on it (Netflix, lead decision 176 point 4).
    None,
    /// The title's own logo over the bottom of the picture.
    Logo,
    /// The title as text in the interface font: no logo (or no picture at all).
    Text,
}

impl CardTitle {
    pub fn name(self) -> &'static str {
        match self {
            CardTitle::None => "none",
            CardTitle::Logo => "logo",
            CardTitle::Text => "text",
        }
    }
}

/// The title of a card (REQ-UX-063): Netflix with a picture shows none, any other service shows
/// the logo over the picture, and the text where there is no logo. A card without a picture
/// shows its logo or its text on the grey box. Never both a logo and text.
pub fn card_title(service: ServiceId, has_picture: bool, has_logo: bool) -> CardTitle {
    match (service == ServiceId::Netflix && has_picture, has_logo) {
        (true, _) => CardTitle::None,
        (false, true) => CardTitle::Logo,
        (false, false) => CardTitle::Text,
    }
}

/// Where the title logo of a card goes: over the bottom of picture `card`, left aligned, at most
/// `LOGO_W` of the card wide and `LOGO_H` of it high, the aspect ratio `w:h` of the picture
/// kept (nothing cropped). `above`: the bottom of the space is this y (the top of the progress
/// bar); None: `LOGO_PAD` of the card height from the bottom.
pub const LOGO_W: f32 = 0.6;
pub const LOGO_H: f32 = 0.3;
pub const LOGO_PAD: f32 = 0.06;
pub fn logo_rect(card: Rect, w: f32, h: f32, above: Option<f32>) -> Rect {
    let pad = card.height() * LOGO_PAD;
    let bottom = above.map_or(card.bottom() - pad, |y| y - pad / 2.0);
    let k = (card.width() * LOGO_W / w.max(1.0)).min(card.height() * LOGO_H / h.max(1.0));
    let size = Vec2::new(w * k, h * k);
    Rect::from_min_size(Pos2::new(card.left() + pad, bottom - size.y), size)
}

/// The progress bar `r` with `f` (0 to 1) watched: grey track, white watched part, square ends.
pub fn draw_progress(p: &egui::Painter, r: Rect, f: f32) {
    p.rect_filled(r, 0.0, TRACK);
    p.rect_filled(Rect::from_min_size(r.min, Vec2::new(r.width() * f.clamp(0.0, 1.0), r.height())), 0.0, WATCHED);
}

/// The picture `tex` in `r` with corner radius `radius`.
pub fn rounded_image(p: &egui::Painter, tex: egui::TextureId, r: Rect, radius: impl Into<egui::CornerRadius>) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    p.add(egui::epaint::RectShape::filled(r, radius, Color32::WHITE).with_texture(tex, uv));
}

/// A button of the open card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardHit {
    Play,
    MyList,
    /// 讚 (UX-RATING-NF).
    Thumb,
    Info,
    /// A click on the card outside the buttons and the picture: as a click on the tile (the
    /// details page).
    Open,
    /// A click on the picture of the card: as 播放 (UX-CLICK-PLAY, NF-OBS-1220 item 52).
    Picture,
}

impl CardHit {
    pub fn name(self) -> &'static str {
        match self {
            CardHit::Play => "play",
            CardHit::MyList => "mylist",
            CardHit::Thumb => "thumb",
            CardHit::Info => "info",
            CardHit::Open => "open",
            CardHit::Picture => "picture",
        }
    }
}

/// The tile under the mouse, and its card (REQ-UX-004). Only the mouse opens a card: the keyboard
/// focus does not.
#[derive(Clone, Debug)]
pub struct Hover {
    /// Home row (of the shown tab) and column of the tile.
    pub row: usize,
    pub col: usize,
    pub service: ServiceId,
    pub item: crate::catalog::TitleRef,
    /// The tile is in the "continue watching" row.
    pub cw: bool,
    pub tile: Rect,
    /// The mouse came on the tile.
    pub since: Instant,
    /// The card started to open (`CARD_WAIT` after `since`).
    pub open: Option<Instant>,
    /// The card is fully open (`CARD_GROW` after `open`).
    pub full: bool,
}

impl Hover {
    /// 0 (the tile) to 1 (the full card): the curve value `ease_out` of the time since the card
    /// started to open.
    pub fn grow(&self, now: Instant) -> f32 {
        self.open.map_or(0.0, |o| ease_out(time_part(o, now)))
    }

    /// The card of this tile shrinks from now on (the mouse left it).
    pub fn close(self, now: Instant) -> Closing {
        let from = self.grow(now);
        Closing { hover: self, since: now, from }
    }
}

/// The part of `CARD_GROW` gone from `since` to `now`, 0 to 1.
fn time_part(since: Instant, now: Instant) -> f32 {
    (now.saturating_duration_since(since).as_secs_f32() / CARD_GROW.as_secs_f32()).clamp(0.0, 1.0)
}

/// The curve of the card size and of the opacity of the part under the picture (lead decision
/// 131): ease-out cubic, fast at the start and slow at the end. `x` is the part of the time, 0 to 1.
pub fn ease_out(x: f32) -> f32 {
    let r = 1.0 - x.clamp(0.0, 1.0);
    1.0 - r * r * r
}

/// A card that shrinks back to its tile after the mouse left it (REQ-UX-004): the same time
/// and curve as it grows, the other way. Only drawn: no click, no hover.
#[derive(Clone, Debug)]
pub struct Closing {
    pub hover: Hover,
    /// The mouse left the card.
    pub since: Instant,
    /// The curve value when the mouse left (1: the full card).
    pub from: f32,
}

impl Closing {
    /// `from` (when the mouse left) down to 0 (the tile).
    pub fn grow(&self, now: Instant) -> f32 {
        self.from * (1.0 - ease_out(time_part(self.since, now)))
    }

    /// The card is back at its tile: stop drawing it.
    pub fn done(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= CARD_GROW
    }

    /// The mouse is back on the card while it shrinks: it grows again from its size, without
    /// `CARD_WAIT` (lead, DEF-DIALOG-SPEED). The start is set back so `Hover::grow` goes on from
    /// the size of now.
    pub fn reopen(self, now: Instant) -> Hover {
        let x = 1.0 - (1.0 - self.grow(now)).cbrt();
        let back = CARD_GROW.mul_f32(x.clamp(0.0, 1.0));
        Hover { open: Some(now.checked_sub(back).unwrap_or(now)), full: false, ..self.hover }
    }
}

/// From this curve value on, the card counts as full: its buttons and body take clicks, `Tab`
/// goes to its buttons (lead decision 131, supplement). The last part of the curve changes the
/// size by less than 2 %; the card looks open already. About 146 ms after the start.
pub const CARD_LIVE: f32 = 0.98;

/// The card with the curve value `t` takes clicks (`CARD_LIVE`).
pub fn card_live(t: f32) -> bool {
    t >= CARD_LIVE
}

/// The `NFVIEW_UI_LAYOUT` line of one frame of a card that grows or shrinks (REQ-UX-004):
/// `t` the curve value, `frame` the card frame, `alpha` the opacity of the part under the
/// picture, `open` the direction, `ms` the time since the card started to grow or shrink. No title.
pub fn grow_line(t: f32, frame: Rect, alpha: f32, open: bool, ms: f64) -> String {
    let dir = if open { "open" } else { "close" };
    format!("[ui] card grow t={t:.3} w={:.1} h={:.1} alpha={alpha:.3} dir={dir} ms={ms:.1}", frame.width(), frame.height())
}

/// What the open card shows under its picture.
pub struct CardView {
    pub tex: Option<egui::TextureId>,
    /// Shown only without a picture (REQ-UX-063: the picture has the title on it).
    pub title: String,
    /// The first line under the buttons: kind and length, e.g. "電影　1 小時 30 分鐘"; with the
    /// details read, rating, "N 季" or the length, and genres (`card_line`).
    pub facts: CardLine,
    /// Season, episode and episode title of a show with progress, e.g. "第 2 季第 4 集：集名".
    pub episode: Option<String>,
    /// The current episode of the show is being read (`Cur::Pending`): the episode line stays
    /// as a blank line, so the progress bar does not move when it comes (DEF-CARD-HOVER-JANK).
    pub episode_pending: bool,
    /// Watched fraction and "已看/總長" text, e.g. "19 分鐘/59 分鐘".
    pub progress: Option<(f32, String)>,
    /// The 我的清單 button (UX-MYLIST). None: the service has no my list, no button.
    pub list: Option<ListButton>,
    /// The 讚 button (UX-RATING-NF). None: the service has no rating, no button.
    pub thumb: Option<ThumbButton>,
    /// The button with the keyboard focus (`Tab`, REQ-UX-051).
    pub focus: Option<CardHit>,
}

impl CardView {
    /// The episode line takes its place: shown, or blank while the episode is being read.
    pub fn episode_line(&self) -> bool {
        self.episode.is_some() || self.episode_pending
    }
}

/// The buttons of the open card, in `Tab` order: 我的清單 only with `list` (UX-MYLIST).
/// 讚 only with `thumb` (UX-RATING-NF), after 我的清單.
pub fn card_buttons(list: bool, thumb: bool) -> Vec<CardHit> {
    let mut v = vec![CardHit::Play];
    if list {
        v.push(CardHit::MyList);
    }
    if thumb {
        v.push(CardHit::Thumb);
    }
    v.push(CardHit::Info);
    v
}

/// `Tab` on the open card: the next button of `buttons` after `focus` (`back`: the one before),
/// round from the last to the first.
pub fn card_tab(buttons: &[CardHit], focus: Option<CardHit>, back: bool) -> Option<CardHit> {
    let n = buttons.len();
    if n == 0 {
        return None;
    }
    let i = match (focus.and_then(|f| buttons.iter().position(|b| *b == f)), back) {
        (None, false) => 0,
        (None, true) => n - 1,
        (Some(i), false) => (i + 1) % n,
        (Some(i), true) => (i + n - 1) % n,
    };
    Some(buttons[i])
}

/// "<watched> 分鐘/<total> 分鐘" (REQ-UX-006, 077), whole minutes, rounded down as the web UI
/// (DEF-DETAIL-RIGHTCOL-NF: 1422 s is 23 分鐘).
pub fn minutes_text(watched_s: u32, total_s: u32) -> String {
    let m = |s: u32| s / 60;
    format!("{} 分鐘/{} 分鐘", m(watched_s), m(total_s))
}

/// The episode line of a card: "第 2 季第 4 集：集名". Without an episode number: "第 2 季：集名"
/// (lead decision 112: the number is [不確定] in the service data).
pub fn episode_text(c: &crate::catalog::CurrentEp) -> String {
    let head = match (c.season, c.number) {
        (Some(s), Some(n)) => format!("第 {s} 季第 {n} 集"),
        (Some(s), None) => format!("第 {s} 季"),
        (None, Some(n)) => format!("第 {n} 集"),
        (None, None) => String::new(),
    };
    match (head.is_empty(), c.title.is_empty()) {
        (true, _) => c.title.clone(),
        (false, true) => head,
        (false, false) => format!("{head}：{}", c.title),
    }
}

/// The kind word of a card (UX-KIND-LABEL-NF): a Netflix show says "節目", a Disney+ show
/// "影集", a movie "電影".
fn kind_word(service: ServiceId, kind: Kind) -> &'static str {
    match (kind, service) {
        (Kind::Show, ServiceId::Netflix) => "節目",
        (Kind::Show, _) => "影集",
        _ => "電影",
    }
}

/// Kind and length of a card: "電影　1 小時 30 分鐘", "電影　45 分鐘", "節目" (Disney+: "影集").
pub fn facts_text(service: ServiceId, kind: Kind, runtime_s: Option<u32>) -> String {
    match (kind, length_text(runtime_s)) {
        (Kind::Show, _) => kind_word(service, kind).to_string(),
        (_, None) => "電影".to_string(),
        (_, Some(l)) => format!("電影　{l}"),
    }
}

/// A length in whole minutes, rounded: "1 小時 30 分鐘", "45 分鐘". None: no length (0 or none).
fn length_text(runtime_s: Option<u32>) -> Option<String> {
    let s = runtime_s.filter(|&s| s > 0)?;
    let m = (s + 30) / 60;
    Some(if m >= 60 { format!("{} 小時 {} 分鐘", m / 60, m % 60) } else { format!("{m} 分鐘") })
}

/// What an open card shows of a title's details (DEF-HOVERCARD-META, UX-HOVERCARD-NF,
/// REQ-UX-004 (4)): read once when the card starts to open (`Model::card_meta`).
#[derive(Clone, Debug, PartialEq)]
pub struct CardMeta {
    pub kind: Kind,
    pub maturity: Option<String>,
    /// The seasons text of a show as the service gives it ("2 季", "迷你影集").
    pub seasons: Option<String>,
    pub runtime_s: Option<u32>,
    /// The title has a quality mark ("高畫質").
    pub hd: bool,
    pub genres: Vec<String>,
    /// The title is rated 讚 (`DetailModal::thumb_rating`). None: not read (the service has no
    /// rating, or the answer has none).
    pub thumb: Option<bool>,
}

impl CardMeta {
    /// From the `details` (the services without a `DetailModal`, as Disney+).
    pub fn from_details(d: &crate::catalog::Details) -> Self {
        CardMeta {
            kind: d.kind,
            maturity: d.maturity.clone(),
            seasons: d.season_count.filter(|&n| n > 0).map(|n| format!("{n} 季")),
            runtime_s: d.runtime_s,
            hd: d.extra.quality.is_some(),
            genres: d.extra.genres.clone(),
            thumb: None,
        }
    }

    /// From the `DetailModal` (Netflix, UX-HOVERCARD-NF): `contentAdvisory.certificationValue`,
    /// `numSeasonsLabel`, `displayRuntimeSec`, `playbackBadges` (`title_facts`) and the
    /// displayable `moodTags` (`DetailModal::traits`) as the genres.
    pub fn from_modal(m: &crate::catalog::DetailModal) -> Self {
        let f = crate::catalog::title_facts(&m.entity);
        let kind = match m.entity.get("__typename").and_then(|v| v.as_str()) {
            Some("Show") => Kind::Show,
            Some("Movie") => Kind::Movie,
            _ => Kind::Unknown,
        };
        CardMeta { kind, maturity: f.maturity, seasons: f.kind_text, runtime_s: f.runtime_s, hd: f.quality.is_some(), genres: m.traits.clone(), thumb: m.thumb_rating.as_deref().map(|r| r == crate::catalog::THUMB_UP) }
    }
}

/// Most genres on a card (REQ-UX-004 (4)).
pub const CARD_GENRES: usize = 3;

/// Space between the rating frame and the text after it on a card (as `FACT_GAP` of the details
/// page).
const CARD_META_GAP: f32 = crate::theme::detail::FACT_GAP;

/// The 2 text lines of an open card under the buttons (UX-HOVERCARD-NF), left to right.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardLine {
    /// The kind text ("節目", "影集", "電影"); without the details, `facts_text` with the length of a
    /// movie.
    pub kind: String,
    /// The rating, in a frame as on the details page. None: not drawn.
    pub rating: Option<String>,
    /// The seasons or the length of a movie. Empty: not drawn.
    pub facts: String,
    /// The quality mark, in a frame. False: not drawn.
    pub hd: bool,
    /// Second line: up to `CARD_GENRES` genres, "・" between, in white. Empty: no second line.
    pub genres: String,
}

/// The text lines of an open card (UX-HOVERCARD-NF): kind, rating, seasons or the length of a
/// movie, quality mark; then the genres. An item without data is left out. Without `meta` (being
/// read, or the read failed), or without any item: `facts_text` only.
pub fn card_line(service: ServiceId, kind: Kind, runtime_s: Option<u32>, meta: Option<&CardMeta>) -> CardLine {
    let plain = || CardLine { kind: facts_text(service, kind, runtime_s), ..Default::default() };
    let Some(m) = meta else { return plain() };
    let kind = if m.kind == Kind::Unknown { kind } else { m.kind };
    let facts = match kind {
        Kind::Show => m.seasons.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string),
        _ => length_text(m.runtime_s.or(runtime_s)),
    };
    let rating = m.maturity.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let genres: Vec<&str> = m.genres.iter().map(|g| g.trim()).filter(|g| !g.is_empty()).take(CARD_GENRES).collect();
    if rating.is_none() && facts.is_none() && genres.is_empty() && !m.hd {
        return plain();
    }
    CardLine { kind: kind_word(service, kind).to_string(), rating, facts: facts.unwrap_or_default(), hd: m.hd, genres: genres.join("・") }
}

/// The first line of `line` for a log or a test: its parts, "　" between, the rating in [ ].
pub fn card_line_text(line: &CardLine) -> String {
    let rating = line.rating.as_ref().map(|r| format!("[{r}]"));
    let hd = line.hd.then(|| "[高畫質]".to_string());
    [Some(line.kind.clone()), rating, Some(line.facts.clone()), hd].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("　")
}

/// Height of the part of the card under its picture, in a window `w` points wide (REQ-STY-005).
pub fn card_info_h(w: f32) -> f32 {
    band_style(w).card_info_h
}

/// The picture and the whole card of the full card for `tile`, inside `area` (the home page,
/// as wide as the window): `CARD_SCALE` times the tile's width, centred on the tile, moved in so
/// it stays between the left edge L and the right end of the last full card, or at least in
/// `area` (REQ-STY-005).
pub fn card_rects(tile: Rect, area: Rect, info_h: f32) -> (Rect, Rect) {
    let w = (tile.width() * CARD_SCALE).min(area.width());
    let h = w * 9.0 / 16.0;
    let edge = band_style(area.width()).left;
    let (lo, hi) = (area.left() + edge, area.right() - edge - SCROLLBAR_W);
    let (lo, hi) = if hi - lo >= w { (lo, hi) } else { (area.left(), area.right()) };
    let x = (tile.center().x - w / 2.0).clamp(lo, hi - w);
    let y = (tile.center().y - h / 2.0).clamp(area.top(), (area.bottom() - h - info_h).max(area.top()));
    let img = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h));
    (img, Rect::from_min_max(img.min, Pos2::new(img.right(), img.bottom() + info_h)))
}

/// The picture, the card frame and the opacity of the part under the picture while the card
/// grows (DEF-CARD-HOVER-JANK): `t` 0 is the tile, 1 the full card (`img`, `whole`). The frame
/// and the part under the picture grow with the picture; the opacity is `t`.
pub fn card_frame(tile: Rect, img: Rect, whole: Rect, t: f32) -> (Rect, Rect, f32) {
    let t = t.clamp(0.0, 1.0);
    if t >= 1.0 {
        return (img, whole, 1.0);
    }
    let lerp = |a: Rect, b: Rect| Rect::from_min_max(a.min + (b.min - a.min) * t, a.max + (b.max - a.max) * t);
    (lerp(tile, img), lerp(tile, whole), t)
}

/// Where a click at `p` goes with a card whose frame is `frame` (DEF-CARD-CLICK-THROUGH).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardClick {
    /// Outside the card: to the page under it (a tile, a row arrow).
    Below,
    /// On the card while it grows: the card takes it and does nothing.
    Eat,
    /// On the full card: to its buttons, or the details page elsewhere on it.
    Card,
}

/// Where a click at `p` goes: `frame` is the card frame (`card_frame`), `full` the card takes
/// clicks (`card_live`) in the frame the click is released in. Before that, while the card grows,
/// the card eats it: its buttons do nothing (DEF-CARD-HOVER-JANK) and the click does not reach
/// the tile under the card either. The frame of the press does not matter (DEF-DIALOG-SPEED).
pub fn card_click(p: Pos2, frame: Rect, full: bool) -> CardClick {
    match (frame.contains(p), full) {
        (false, _) => CardClick::Below,
        (true, false) => CardClick::Eat,
        (true, true) => CardClick::Card,
    }
}

/// The tops of the text lines of a card whose picture ends at `pic_bottom`: kind and length,
/// episode, progress bar. `episode_line`: the episode line is shown or kept blank (the episode
/// is being read); without it the progress bar takes its place.
pub fn card_line_tops(pic_bottom: f32, episode_line: bool) -> (f32, f32, f32) {
    let facts = pic_bottom + CARD_PAD + CARD_BTN + CARD_TEXT_GAP;
    let episode = facts + CARD_LINE_H;
    (facts, episode, if episode_line { episode + CARD_LINE_H } else { episode })
}

/// The buttons of the full card `whole` whose picture ends at `pic_bottom` (REQ-STY-005): play
/// (34) then 我的清單 (38) from the left, `CARD_BTN_GAP` apart, centred on one line; 更多資訊 (38)
/// at the right end.
pub fn card_button_rects(whole: Rect, pic_bottom: f32, list: bool, thumb: bool) -> Vec<(CardHit, Rect)> {
    let top = pic_bottom + CARD_PAD;
    let cy = top + CARD_BTN / 2.0;
    let mut x = whole.left() + CARD_PAD;
    card_buttons(list, thumb)
        .into_iter()
        .map(|b| {
            let r = match b {
                CardHit::Info => Rect::from_center_size(Pos2::new(whole.right() - CARD_PAD - CARD_BTN / 2.0, cy), Vec2::splat(CARD_BTN)),
                _ => {
                    let d = if b == CardHit::Play { CARD_PLAY } else { CARD_BTN };
                    let r = Rect::from_center_size(Pos2::new(x + d / 2.0, cy), Vec2::splat(d));
                    x = r.right() + CARD_BTN_GAP;
                    r
                }
            };
            (b, r)
        })
        .collect()
}

/// The round button `hit` in `r` (REQ-STY-005): play is white with a black icon; the others
/// have a dark see-through fill, a grey ring (white under the mouse) and a white icon. `list`:
/// the state of the 我的清單 button (a check mark while the title is in the list, dimmed while
/// busy, its text on hover). `focused`: the keyboard focus ring around it (REQ-STY-010).
/// `full`: None, a card that shrinks: only drawn, no click and no hover. `Some(false)`, the card
/// grows: it takes the press and the release (the same id all along), but no hover look; the
/// caller judges the click by the `t` of the frame it is released in (`card_live`).
fn card_button(ui: &mut egui::Ui, r: Rect, hit: CardHit, id: egui::Id, (list, thumb): (Option<ListButton>, Option<ThumbButton>), focused: bool, full: Option<bool>) -> bool {
    let resp = full.is_some().then(|| ui.interact(r, id, Sense::click()));
    let full = full == Some(true);
    let resp = match (resp, list.filter(|_| hit == CardHit::MyList && full)) {
        (Some(resp), Some(b)) => Some(resp.on_hover_text(b.label())),
        (resp, _) => resp,
    };
    let resp = match (resp, thumb.filter(|_| hit == CardHit::Thumb && full)) {
        (Some(resp), Some(b)) => Some(resp.on_hover_text(b.label())),
        (resp, _) => resp,
    };
    let hovered = full && resp.as_ref().is_some_and(|r| r.hovered());
    let p = ui.painter();
    let (c, rad) = (r.center(), r.width() / 2.0);
    if focused {
        p.circle_stroke(c, rad + CARD_FOCUS_GAP + FOCUS_W / 2.0, Stroke::new(FOCUS_W, FOCUS));
    }
    let ink = if hit == CardHit::Play {
        p.circle_filled(c, rad, if hovered { CARD_PLAY_HOVER } else { CARD_PLAY_BG });
        CARD_PLAY_ICON
    } else {
        p.circle_filled(c, rad, CARD_BTN_BG);
        p.circle_stroke(c, rad - 1.0, Stroke::new(2.0, if hovered { Color32::WHITE } else { CARD_BTN_RING }));
        CARD_BTN_ICON
    };
    let busy = match hit {
        CardHit::Thumb => thumb.is_some_and(|b| b.busy),
        _ => list.is_some_and(|b| b.busy),
    };
    let ink = if busy { CARD_BTN_RING } else { ink };
    let s = Stroke::new(2.0, ink);
    // The icon in the button less its padding (38 − 2 × 8).
    let d = (CARD_BTN / 2.0 - CARD_BTN_PAD) * 0.7;
    match hit {
        CardHit::Play => {
            let pts = vec![Pos2::new(c.x - d * 0.7, c.y - d), Pos2::new(c.x + d, c.y), Pos2::new(c.x - d * 0.7, c.y + d)];
            p.add(egui::Shape::convex_polygon(pts, ink, Stroke::NONE));
        }
        CardHit::MyList if list.is_some_and(|b| b.in_list) => {
            p.line_segment([Pos2::new(c.x - d, c.y), Pos2::new(c.x - d * 0.25, c.y + d * 0.7)], s);
            p.line_segment([Pos2::new(c.x - d * 0.25, c.y + d * 0.7), Pos2::new(c.x + d, c.y - d * 0.7)], s);
        }
        CardHit::Thumb => {
            // 讚 as text in the ring; a filled disc under it once rated (UX-RATING-NF).
            let up = thumb.is_some_and(|b| b.up);
            if up {
                p.circle_filled(c, rad - 3.0, CARD_BTN_ICON);
            }
            let color = if up { CARD_BTN_BG } else { ink };
            p.text(c, egui::Align2::CENTER_CENTER, THUMB_UP_TEXT, FontId::proportional(d * 1.5), color);
        }
        CardHit::MyList => {
            p.line_segment([Pos2::new(c.x - d, c.y), Pos2::new(c.x + d, c.y)], s);
            p.line_segment([Pos2::new(c.x, c.y - d), Pos2::new(c.x, c.y + d)], s);
        }
        CardHit::Info | CardHit::Open | CardHit::Picture => {
            p.line_segment([Pos2::new(c.x - d, c.y - d * 0.4), Pos2::new(c.x, c.y + d * 0.5)], s);
            p.line_segment([Pos2::new(c.x, c.y + d * 0.5), Pos2::new(c.x + d, c.y - d * 0.4)], s);
        }
    }
    resp.is_some_and(|r| r.clicked())
}

/// The card of `h` in `area` on its own layer above the page (REQ-UX-004, REQ-STY-005). While it
/// grows, the frame, the shadow and the part under the picture grow with the picture, and the
/// buttons and text fade in (`card_frame`, DEF-CARD-HOVER-JANK); only the full card (`card_live`)
/// takes clicks. `t` is the curve value (`Hover::grow`, `Closing::grow`). `live` false: a card that
/// shrinks (`Closing`), only drawn, the page under it takes the pointer. Returns the card frame's
/// rectangle, the opacity of the part under the picture, the button clicked, and the button
/// rectangles once full (for the `NFVIEW_UI_LAYOUT` line).
pub fn draw_card(ctx: &egui::Context, area: Rect, h: &Hover, v: &CardView, t: f32, live: bool) -> (Rect, f32, Option<CardHit>, Vec<(CardHit, Rect)>) {
    let info_h = card_info_h(area.width());
    let tile_radius = band_style(area.width()).radius_card;
    let (img, whole) = card_rects(h.tile, area, info_h);
    let (pic, frame, alpha) = card_frame(h.tile, img, whole, t);
    let full = live && card_live(t);
    let mut hit = None;
    let mut rects = Vec::new();
    let id = egui::Id::unique(("home-card", live));
    egui::Area::new(id).order(egui::Order::Foreground).fade_in(false).fixed_pos(frame.min).constrain(false).interactable(live).show(ctx, |ui| {
        ui.set_clip_rect(area);
        ui.allocate_rect(Rect::from_min_size(frame.min, Vec2::ZERO), Sense::hover());
        // The frame and the buttons take the press and the release from the start of the grow,
        // with the same ids all along: a click there goes to no widget under the card
        // (DEF-CARD-CLICK-THROUGH). The click counts in the frame it is released in: from
        // `CARD_LIVE` on it goes to the card, before that it is eaten (`card_click`, logged by
        // the caller). Where the press was does not matter (DEF-DIALOG-SPEED, qa). A card that
        // shrinks takes nothing.
        if live {
            let body = ui.interact(frame, egui::Id::unique("home-card-body"), Sense::click());
            if body.clicked() && full {
                hit = Some(if body.interact_pointer_pos().is_some_and(|p| pic.contains(p)) { CardHit::Picture } else { CardHit::Open });
            }
        }
        let p = ui.painter().clone();
        // The card corners grow from the tile's; the picture keeps round top corners only.
        let r = |a: f32, b: f32| (a + (b - a) * t).round() as u8;
        let (top, bottom) = (r(tile_radius, RADIUS_CARD), r(tile_radius, 0.0));
        let frame_radius = egui::CornerRadius::same(top);
        let pic_radius = egui::CornerRadius { nw: top, ne: top, sw: bottom, se: bottom };
        let shadow = egui::epaint::Shadow { offset: [0, CARD_SHADOW_Y], blur: CARD_SHADOW_BLUR, spread: 0, color: CARD_SHADOW.gamma_multiply(alpha) };
        p.add(shadow.as_shape(frame, frame_radius));
        p.rect_filled(frame, frame_radius, CARD_BG);
        match v.tex {
            Some(tex) => rounded_image(&p, tex, pic, pic_radius),
            None => {
                p.rect_filled(pic, pic_radius, CARD_PIC_EMPTY);
                p.text(pic.center(), egui::Align2::CENTER_CENTER, &v.title, FontId::proportional(FONT_CARD_PIC_TITLE), Color32::WHITE);
            }
        }
        // The part under the picture: laid out on the frame, faded with `alpha`, cut at the frame.
        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(frame));
        body.set_clip_rect(frame.intersect(area));
        body.multiply_opacity(alpha);
        for (b, r) in card_button_rects(frame, pic.bottom(), v.list.is_some(), v.thumb.is_some()) {
            if card_button(&mut body, r, b, egui::Id::unique(("home-card-btn", b.name(), live)), (v.list, v.thumb), full && v.focus == Some(b), live.then_some(full)) && full {
                hit = Some(b);
            }
            if full {
                rects.push((b, r));
            }
        }
        let p = body.painter().clone();
        let left = frame.left() + CARD_PAD;
        let width = frame.width() - 2.0 * CARD_PAD;
        // One text line from `x`, centred in `CARD_LINE_H`, in `color`; returns where the next
        // part starts (`CARD_META_GAP` after it). Cut at the card's right side.
        let text_at = |x: f32, y: f32, text: &str, color: Color32| -> f32 {
            if text.is_empty() {
                return x;
            }
            let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), FontId::proportional(FONT_CARD_LINE), color);
            job.wrap.max_width = (left + width - x).max(0.0);
            job.wrap.max_rows = 1;
            let g = ctx.fonts_mut(|f| f.layout_job(job));
            let w = g.size().x;
            p.galley(Pos2::new(x, y + (CARD_LINE_H - g.size().y) / 2.0), g, color);
            x + w + CARD_META_GAP
        };
        let line = |y: f32, text: &str| {
            text_at(left, y, text, CARD_TEXT);
        };
        let (facts_y, episode_y, progress_y) = card_line_tops(pic.bottom(), v.episode_line());
        // A text in a frame, as the rating on the details page (`browse_details::draw_facts`).
        let badge_at = |x: f32, text: &str| -> f32 {
            use crate::theme::detail::{BADGE_PAD, BADGE_RING, FONT_BADGE, RADIUS_BADGE};
            let g = p.layout_no_wrap(text.to_string(), FontId::proportional(FONT_BADGE), Color32::WHITE);
            let size = g.size();
            let cy = facts_y + CARD_LINE_H / 2.0;
            let frame = Rect::from_min_size(Pos2::new(x, cy - size.y / 2.0 - 2.0), Vec2::new(size.x + 2.0 * BADGE_PAD, size.y + 4.0));
            p.rect_stroke(frame, RADIUS_BADGE, Stroke::new(1.0, BADGE_RING), StrokeKind::Inside);
            p.galley(Pos2::new(x + BADGE_PAD, cy - size.y / 2.0), g, Color32::WHITE);
            frame.right() + CARD_META_GAP
        };
        // Line 1: kind, rating frame, seasons or length, quality frame.
        let mut x = text_at(left, facts_y, &v.facts.kind, CARD_TEXT);
        if let Some(r) = &v.facts.rating {
            x = badge_at(x, r);
        }
        x = text_at(x, facts_y, &v.facts.facts, CARD_TEXT);
        if v.facts.hd {
            badge_at(x, "高畫質");
        }
        // Line 2: the genres, in the place of the episode line (a card with progress has none).
        if !v.episode_line() {
            text_at(left, episode_y, &v.facts.genres, Color32::WHITE);
        }
        if let Some(e) = &v.episode {
            line(episode_y, e);
        }
        if let Some((f, text)) = &v.progress {
            // The minutes at the right end, the bar in the rest of the line.
            let y = progress_y;
            let g = p.layout_no_wrap(text.clone(), FontId::proportional(FONT_CARD_LINE), CARD_TEXT);
            let text_w = g.size().x;
            let track_w = (width - text_w - 10.0).max(20.0);
            let track = Rect::from_min_size(Pos2::new(left, y + (CARD_LINE_H - PROGRESS_H) / 2.0), Vec2::new(track_w, PROGRESS_H));
            draw_progress(&p, track, *f);
            p.galley(Pos2::new(track.right() + 10.0, y + (CARD_LINE_H - g.size().y) / 2.0), g, CARD_TEXT);
        }
    });
    (frame, alpha, hit, rects)
}

// ---------------------------------------------------------------------------------------------
// Merged rows of the merged home (UX-MERGED-HOME, REQ-MSV-071, 072; design: `docs/design/UX-MERGED-HOME.md`)
//
// `HomeState::rows` always holds, as before, the rows the services gave: the loaders, the replies
// and the progress updates work on them. In the merged home the rows of one kind of both services
// (`MERGED`) are taken out and 1 merged row takes the place of the first of them (`Model::mix`).
// Before anything changes rows, the merged rows go back (`Model::unmix`); after it they are made
// again from the rows (`Model::sync_mix`). No request is added.

/// The merged rows: name, `context` of the Netflix row, `context` of the Disney+ row (REQ-MSV-072
/// table, `docs/requirements/multi-service.md` 13.1). Rows are found by `context`, not by name.
const MERGED: &[(&str, &str, &str)] = &[("繼續觀看", "continueWatching", "continueWatching"), ("熱門", "trendingNow", "featured"), ("新上架", "newRelease", "newMovies")];

/// The merged list of the 我的清單 page (UX-MERGED-LIST, REQ-MSV-073): the first row of each
/// service (`*`: any `context`; the page is the list).
const MERGED_MY: &[(&str, &str, &str)] = &[("我的清單", "*", "*")];

/// How long the cards of a merged row show before they stay in place for the cards that come later.
pub(crate) const MIX_GRACE: std::time::Duration = std::time::Duration::from_millis(1000);

/// Font size of the plain source name on a card of a merged row.
const FONT_SOURCE_TAG: f32 = 11.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    /// A row of the services as it was: its place among them.
    Src(usize),
    /// A merged row made from the rows `a` (Netflix) and `b` (Disney+).
    Mixed { name: &'static str, a: Option<usize>, b: Option<usize> },
}

impl Slot {
    /// The place of the first row this slot stands for.
    fn first(self) -> usize {
        match self {
            Slot::Src(i) => i,
            Slot::Mixed { a, b, .. } => a.or(b).unwrap_or(0),
        }
    }

    fn has(self, o: usize) -> bool {
        match self {
            Slot::Src(i) => i == o,
            Slot::Mixed { a, b, .. } => a == Some(o) || b == Some(o),
        }
    }
}

struct Mix {
    /// The filter the merged rows were made with.
    filter: crate::merge::ListFilter,
    /// What each row of `HomeState::rows` is.
    slots: Vec<Slot>,
    /// The rows of the services that went into merged rows, with their place.
    parked: Vec<(usize, RowState)>,
}

/// What a merged row keeps when it goes back and comes again: its place, its cards (so the shown
/// ones stay where they are) and the card of its column.
struct Memo {
    col: usize,
    left: usize,
    order: Vec<(ServiceId, String)>,
    card: Option<(ServiceId, String)>,
}

#[derive(Default)]
pub struct MixState {
    cur: Option<Mix>,
    memo: HashMap<&'static str, Memo>,
    /// The play history is read again (a play ended): the "continue watching" row is sorted anew.
    pub resort: bool,
    /// The last `merged row` line of each row (a line only when it changes).
    logged: HashMap<&'static str, (usize, usize, usize, usize)>,
    /// When each merged row first showed. The cards that showed longer than `MIX_GRACE` stay in
    /// place when more come (REQ-MSV-072); before that, the cards of a service that comes a
    /// moment later are interleaved as if both came together (REQ-MSV-072 (1)).
    pub since: HashMap<&'static str, Instant>,
    /// Tests: the history file. None: `play_history::path()`.
    pub history: Option<std::path::PathBuf>,
    /// The last `merged list` line of the 我的清單 page (a line only when it changes).
    list_logged: Option<(crate::merge::ListFilter, usize)>,
}

impl MixState {
    /// Row `ri` of `HomeState::rows` is a merged row.
    pub fn is_mixed(&self, ri: usize) -> bool {
        self.cur.as_ref().is_some_and(|m| matches!(m.slots.get(ri), Some(Slot::Mixed { .. })))
    }
}

/// The cards of a merged row, in order (pure; `prev`: the order shown before).
/// - `a`: the cards of Netflix, `b`: of Disney+. Each service keeps its own order.
/// - "Continue watching" (`cw`): the cards in the play history first, newest play first, then the
///   others 1:1 (`merge::interleave`, REQ-MSV-071). A service that comes later puts its cards in
///   by the same rule. Else the shown cards stay where they are and the new ones follow,
///   interleaved (`merge::append_interleaved`, REQ-MSV-072).
///
/// Returns the cards and the number of cards at the front that the history sorted.
fn merge_cards(cw: bool, a: Vec<(ServiceId, TitleRef)>, b: Vec<(ServiceId, TitleRef)>, prev: &[(ServiceId, String)], at: &dyn Fn(ServiceId, &str) -> Option<u64>, resort: bool) -> (Vec<(ServiceId, TitleRef)>, usize) {
    let services: BTreeSet<ServiceId> = a.iter().chain(&b).map(|c| c.0).collect();
    let stable = !prev.is_empty() && (!cw || (!resort && services.iter().all(|s| prev.iter().any(|p| p.0 == *s))));
    let cards = if stable {
        let mut pool: Vec<(ServiceId, TitleRef)> = a.into_iter().chain(b).collect();
        let mut out = Vec::with_capacity(pool.len());
        for (s, id) in prev {
            if let Some(p) = pool.iter().position(|(ps, t)| ps == s && t.id == *id) {
                out.push(pool.remove(p));
            }
        }
        let (na, nb): (Vec<_>, Vec<_>) = pool.into_iter().partition(|c| c.0 == ServiceId::Netflix);
        crate::merge::append_interleaved(&mut out, na, nb);
        out
    } else if cw {
        let (mut seen, rest): (Vec<_>, Vec<_>) = a.into_iter().chain(b).partition(|c| at(c.0, &c.1.id).is_some());
        // The sort is stable: the same time keeps Netflix first.
        seen.sort_by_key(|c| std::cmp::Reverse(at(c.0, &c.1.id)));
        let (ra, rb): (Vec<_>, Vec<_>) = rest.into_iter().partition(|c| c.0 == ServiceId::Netflix);
        let mut out = seen;
        out.extend(crate::merge::interleave(ra, rb));
        out
    } else {
        crate::merge::interleave(a, b)
    };
    let local = if cw { cards.iter().take_while(|c| at(c.0, &c.1.id).is_some()).count() } else { 0 };
    (cards, local)
}

impl Model {
    /// Row `ri` is a merged row (UX-MERGED-HOME).
    pub fn mixed_row(&self, ri: usize) -> bool {
        self.home.mix.is_mixed(ri)
    }

    /// Rows of `service` went into merged rows: the section has no row of its own left.
    pub(crate) fn mixed_service(&self, service: ServiceId) -> bool {
        self.home.mix.cur.as_ref().is_some_and(|m| m.parked.iter().any(|(_, r)| r.service == service))
    }

    /// The user did something on row `ri` (keys, Enter, click, arrow): if it is a merged row, its
    /// cards stay in place from now on, without the wait of `MIX_GRACE`.
    pub(crate) fn fix_mixed(&mut self, ri: usize) {
        let Some(Slot::Mixed { name, .. }) = self.home.mix.cur.as_ref().and_then(|m| m.slots.get(ri).copied()) else { return };
        let old = Instant::now().checked_sub(MIX_GRACE).unwrap_or_else(Instant::now);
        let since = self.home.mix.since.entry(name).or_insert(old);
        *since = (*since).min(old);
    }

    /// A play ended: the "continue watching" row reads the play history again (REQ-MSV-071).
    pub fn replay_sort(&mut self) {
        self.home.mix.resort = true;
        self.unmix();
    }

    /// What `mix` merges on the page shown, and the filter of its cards (all but on the 我的清單
    /// page).
    fn mix_table(&self) -> (&'static [(&'static str, &'static str, &'static str)], crate::merge::ListFilter) {
        match self.nav.tab {
            None => (MERGED, crate::merge::ListFilter::All),
            Some(NavPage::My) => (MERGED_MY, self.my_filter()),
            Some(_) => (&[], crate::merge::ListFilter::All),
        }
    }

    /// The filter of the 我的清單 page: it has no Apple TV item (REQ-MSV-073), so that filter of the
    /// search page shows all cards here.
    pub fn my_filter(&self) -> crate::merge::ListFilter {
        self.list_filter.within(&crate::merge::ListFilter::MY)
    }

    /// The filter of the merged list is drawn on the page shown: the merged 我的清單 page.
    pub fn filter_shown(&self) -> bool {
        self.page() == PageKind::Home && self.nav.tab == Some(NavPage::My) && self.merged_home() && !self.home.rows.is_empty()
    }

    /// Show only the cards of `filter` on the merged lists (REQ-MSV-073, 074). A view change:
    /// no request. Kept for the run, shared by the 2 pages; never written to a file.
    pub fn set_list_filter(&mut self, filter: crate::merge::ListFilter, now: Instant) {
        if filter == self.list_filter {
            return;
        }
        self.list_filter = filter;
        self.log(now, format!("list filter={}", filter.name()));
        if self.filter_shown() {
            self.unmix();
            // The cards come in the order of the services again, not by what showed before.
            self.home.mix.memo.clear();
            self.sync_mix();
            self.home.focus = 0;
            if let Some(r) = self.home.rows.get_mut(0) {
                r.col = 0;
                r.left = 0;
            }
            self.scroll_to(0.0);
            self.home.head.focus = Some(Focus::Filter(filter));
        }
        if self.page() == PageKind::Search {
            self.search.focus = None;
            self.search.top = 0;
            if self.search.filter_focus.is_some() {
                self.search.filter_focus = Some(filter);
            }
        }
        self.search_sync();
    }

    /// Make the merged rows when the merged home shows, take them back when it does not.
    pub(crate) fn sync_mix(&mut self) {
        self.search_sync();
        let want = self.merged_home() && !self.home.rows.is_empty();
        // The filter changed on the search page: the list is made again, in the order of the services.
        if self.home.mix.cur.as_ref().is_some_and(|m| m.filter != self.mix_table().1) {
            self.unmix();
            self.home.mix.memo.clear();
        }
        match (want, self.home.mix.cur.is_some()) {
            (true, false) => self.mix(),
            (false, true) => self.unmix(),
            _ => {}
        }
    }

    /// Put the rows of the services back in place of the merged rows. The focus and the first row
    /// in view stay on the same rows.
    pub(crate) fn unmix(&mut self) {
        let Some(mix) = self.home.mix.cur.take() else { return };
        if mix.slots.len() != self.home.rows.len() {
            // The rows were replaced behind the merged rows (a new profile): nothing to give back.
            return;
        }
        let anchor = self.anchor();
        let (focus, top) = (self.home.focus, self.home.top);
        let count = mix.slots.iter().filter(|s| matches!(s, Slot::Src(_))).count() + mix.parked.len();
        let mut back: Vec<Option<RowState>> = (0..count).map(|_| None).collect();
        for (slot, rs) in mix.slots.iter().zip(std::mem::take(&mut self.home.rows)) {
            match *slot {
                Slot::Src(o) => back[o] = Some(rs),
                Slot::Mixed { name, .. } => {
                    let card = rs.row.items.get(rs.col).map(|t| (rs.service_at(rs.col), t.id.clone()));
                    let order = rs.row.items.iter().enumerate().map(|(i, t)| (rs.service_at(i), t.id.clone())).collect();
                    self.home.mix.memo.insert(name, Memo { col: rs.col, left: rs.left, order, card });
                }
            }
        }
        for (o, rs) in mix.parked {
            back[o] = Some(rs);
        }
        self.home.rows = back.into_iter().flatten().collect();
        let last = self.home.rows.len().saturating_sub(1);
        let to = |i: usize| mix.slots.get(i).map_or(i, |s| s.first()).min(last);
        self.home.focus = to(focus);
        self.home.top = to(top);
        self.restore(anchor.map(|(r, off)| (to(r), off)));
    }

    /// Take the rows of `MERGED` out and put 1 merged row in place of the first of each kind
    /// (the "continue watching" row at the top). The rows are kept for `unmix`.
    fn mix(&mut self) {
        if self.home.mix.cur.is_some() || self.home.rows.is_empty() {
            return;
        }
        let anchor = self.anchor();
        let (focus, top) = (self.home.focus, self.home.top);
        let history = crate::play_history::load(&self.home.mix.history.clone().unwrap_or_else(crate::play_history::path));
        let at = |s: ServiceId, id: &str| history.items.iter().find(|i| i.service == s.name() && i.title == id).map(|i| i.at);
        let resort = std::mem::take(&mut self.home.mix.resort);
        let vc = self.home.vis_cols.max(1);
        let rows = std::mem::take(&mut self.home.rows);
        // The first row of each service with the `context`; only that one is merged.
        let find = |s: ServiceId, ctx: &str| rows.iter().position(|r| r.service == s && (ctx == "*" || r.row.context == ctx));
        let (table, filter) = self.mix_table();
        let mut built: Vec<(usize, Slot, RowState)> = Vec::new();
        let mut lines = Vec::new();
        let mut list_line = None;
        for &(name, nf, ds) in table {
            let (a, b) = (find(ServiceId::Netflix, nf), find(ServiceId::Disney, ds));
            let Some(first) = a.or(b) else { continue };
            // The filter of the list page leaves out the cards of the other service.
            let shown = |o: Option<usize>| o.filter(|&o| filter.allows(rows[o].service));
            let cards_of = |o: Option<usize>| shown(o).map_or_else(Vec::new, |o| rows[o].row.items.iter().enumerate().map(|(i, t)| (rows[o].service_at(i), t.clone())).collect::<Vec<_>>());
            let memo = self.home.mix.memo.get(name);
            let settled = self.home.mix.since.entry(name).or_insert_with(Instant::now).elapsed() >= MIX_GRACE;
            let prev: &[(ServiceId, String)] = memo.filter(|_| settled).map_or(&[], |m| &m.order);
            let (cards, local) = merge_cards(name == MERGED[0].0, cards_of(a), cards_of(b), prev, &at, resort);
            let src = |o: Option<usize>| shown(o).map(|o| &rows[o]);
            let length = src(a).map_or(0, |r| r.row.length) + src(b).map_or(0, |r| r.row.length);
            let (n, d) = (cards.iter().filter(|c| c.0 == ServiceId::Netflix).count(), cards.iter().filter(|c| c.0 == ServiceId::Disney).count());
            let any = |f: &dyn Fn(&RowState) -> bool| src(a).is_some_and(f) || src(b).is_some_and(f);
            let col_at = memo.and_then(|m| m.card.as_ref()).and_then(|(s, id)| cards.iter().position(|c| c.0 == *s && c.1.id == *id));
            let col = col_at.or(memo.map(|m| m.col)).unwrap_or(0).min(cards.len().saturating_sub(1));
            let mut left = memo.map_or(0, |m| m.left).min(col);
            if col >= left + vc {
                left = col + 1 - vc;
            }
            let (svc, items): (Vec<ServiceId>, Vec<TitleRef>) = cards.into_iter().unzip();
            let base = &rows[first];
            let row = Row { rank: base.row.rank, id: RowId { generation: base.row.id.generation, list_id: format!("merged-{name}") }, context: base.row.context.clone(), name: name.to_string(), length: length.max(items.len()), items };
            let next = (row.items.len() < row.length && any(&|r| r.next.is_some())).then_some(row.items.len() as u32);
            let rs = RowState { service: base.service, row, next, loading: any(&|r| r.loading), failed: any(&|r| r.failed), col, left, asked: None, end_wait: false, svc };
            lines.push((name, (n, d, local, rs.row.items.len())));
            if self.nav.tab.is_some() {
                list_line = Some((filter, rs.row.items.len()));
            }
            built.push((first, Slot::Mixed { name, a, b }, rs));
        }
        let mut display: Vec<(Slot, RowState)> = Vec::new();
        let mut parked = Vec::new();
        let slots: Vec<Slot> = built.iter().map(|b| b.1).collect();
        let mut built: Vec<Option<(usize, Slot, RowState)>> = built.into_iter().map(Some).collect();
        for (o, rs) in rows.into_iter().enumerate() {
            match slots.iter().position(|s| s.has(o)) {
                Some(k) => {
                    parked.push((o, rs));
                    if let Some((_, slot, mixed)) = built[k].take_if(|b| b.0 == o) {
                        display.push((slot, mixed));
                    }
                }
                None => display.push((Slot::Src(o), rs)),
            }
        }
        // The "continue watching" row is the first row of the page when Netflix has one: the
        // rows of Netflix are the first of the page, so the rows stay in order of service.
        if let Some(i) = display.iter().position(|(s, _)| matches!(s, Slot::Mixed { name, a: Some(_), .. } if *name == MERGED[0].0)) {
            let cw = display.remove(i);
            display.insert(0, cw);
        }
        let (slots, rows): (Vec<Slot>, Vec<RowState>) = display.into_iter().unzip();
        let last = slots.len().saturating_sub(1);
        let to = |o: usize| slots.iter().position(|s| s.has(o)).unwrap_or(o).min(last);
        let (focus, top, anchor) = (to(focus), to(top), anchor.map(|(r, off)| (to(r), off)));
        self.home.rows = rows;
        self.home.mix.cur = Some(Mix { filter, slots, parked });
        self.home.focus = focus;
        self.home.top = top;
        self.restore(anchor);
        if let Some(sig) = list_line
            && self.home.mix.list_logged.replace(sig) != Some(sig)
        {
            self.logs.push(format!("[ui] merged list page=my filter={} items={}", sig.0.name(), sig.1));
        }
        for (name, sig) in lines {
            if self.home.mix.logged.insert(name, sig) != Some(sig) {
                self.logs.push(format!("[ui] merged row name={name} netflix={} disney={} local={} cards={}", sig.0, sig.1, sig.2, sig.3));
            }
        }
    }

    /// The right end of merged row `i` came near (arrows, keys, drag): ask each service for the
    /// next page of its own row, as when the rows are apart. The merged row grows when the
    /// pages come (`apply`).
    pub(crate) fn mixed_more(&mut self, i: usize, now: Instant) {
        let vc = self.home.vis_cols.max(1);
        let Some(Slot::Mixed { a, b, .. }) = self.home.mix.cur.as_ref().and_then(|m| m.slots.get(i).copied()) else { return };
        let filter = self.mix_table().1;
        let Some(r) = self.home.rows.get(i) else { return };
        let retry = !r.failed;
        if !crate::browse::prefetch(r.left, vc, r.row.items.len(), r.next.is_some(), r.loading || r.failed) {
            return;
        }
        self.unmix();
        for o in [a, b].into_iter().flatten() {
            let Some(rs) = self.home.rows.get_mut(o) else { continue };
            // The filter shows one service: no page is asked for the other.
            if !filter.allows(rs.service) {
                continue;
            }
            if retry {
                rs.failed = false;
            }
            if rs.next.is_none() {
                continue;
            }
            // The view of a merged row reaches its end: so does the source row.
            rs.left = rs.row.items.len().saturating_sub(vc);
            self.maybe_more(o, now);
            if let Some(rs) = self.home.rows.get_mut(o) {
                rs.left = 0;
            }
        }
        self.sync_mix();
    }
}

/// The plain source name on a card of a merged row: top left, in white on a dark chip. No logo, no
/// brand colour (REQ-MSV-004).
pub fn source_tag(p: &egui::Painter, tile: Rect, service: ServiceId) {
    let g = p.layout_no_wrap(service.label().to_string(), FontId::proportional(FONT_SOURCE_TAG), Color32::WHITE);
    let pad = Vec2::new(5.0, 2.0);
    let r = Rect::from_min_size(tile.left_top() + Vec2::splat(6.0), g.size() + pad * 2.0);
    p.rect_filled(r, 3.0, Color32::from_black_alpha(190));
    p.galley(r.min + pad, g, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A click on the growing card stays on the card; outside it, and on the full card, clicks
    /// go where they went before (DEF-CARD-CLICK-THROUGH).
    #[test]
    fn card_click_while_growing() {
        let tile = Rect::from_min_size(Pos2::new(282.0, 520.0), Vec2::new(234.0, 132.0));
        let (img, whole) = card_rects(tile, Rect::from_min_size(Pos2::ZERO, Vec2::new(1600.0, 900.0)), 132.0);
        let (pic, frame, _) = card_frame(tile, img, whole, 0.6);
        let play = card_button_rects(frame, pic.bottom(), true, false)[0].1;
        // The play button, where it lies over the tile on the left, and the gap between 2 tiles.
        for p in [play.center(), Pos2::new(frame.left() + 2.0, play.center().y), Pos2::new(tile.left() - 4.0, tile.center().y)] {
            assert!(frame.contains(p), "{p:?} in {frame:?}");
            assert_eq!(card_click(p, frame, false), CardClick::Eat, "{p:?}");
        }
        assert_eq!(card_click(frame.center(), frame, false), CardClick::Eat);
        assert_eq!(card_click(frame.min, frame, false), CardClick::Eat, "the edge is on the card");
        // Outside the growing card: the page under it.
        for p in [Pos2::new(frame.left() - 1.0, frame.center().y), Pos2::new(frame.center().x, frame.bottom() + 1.0), Pos2::new(10.0, 10.0)] {
            assert_eq!(card_click(p, frame, false), CardClick::Below, "{p:?}");
        }
        // The full card: its buttons and body; outside it, the page.
        let (pic, full, _) = card_frame(tile, img, whole, 1.0);
        assert_eq!(full, whole);
        for (_, r) in card_button_rects(whole, pic.bottom(), true, false) {
            assert_eq!(card_click(r.center(), whole, true), CardClick::Card);
        }
        assert_eq!(card_click(pic.center(), whole, true), CardClick::Card);
        assert_eq!(card_click(Pos2::new(whole.right() + 1.0, whole.center().y), whole, true), CardClick::Below);
    }

    /// The card frame grows from the tile to the whole card with the picture; the part under
    /// the picture fades in (DEF-CARD-HOVER-JANK).
    #[test]
    fn card_frame_grows_from_tile() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let tile = Rect::from_min_size(Pos2::new(300.0, 200.0), Vec2::new(227.0, 128.0));
        let (img, whole) = card_rects(tile, area, card_info_h(area.width()));
        let (pic, frame, alpha) = card_frame(tile, img, whole, 0.0);
        assert_eq!((pic, frame, alpha), (tile, tile, 0.0));
        let (pic, frame, alpha) = card_frame(tile, img, whole, 1.0);
        assert_eq!((pic, frame, alpha), (img, whole, 1.0));
        let mut last = (0.0, 0.0, -1.0);
        for i in 0..=20 {
            let (pic, frame, alpha) = card_frame(tile, img, whole, i as f32 / 20.0);
            let body = frame.bottom() - pic.bottom();
            assert!(frame.height() >= last.0 && body >= last.1 && alpha >= last.2, "t={} {frame:?} {body} {alpha}", i as f32 / 20.0);
            assert!(frame.contains_rect(pic));
            last = (frame.height(), body, alpha);
        }
        // Halfway the part under the picture already shows, half see-through.
        let (pic, frame, alpha) = card_frame(tile, img, whole, 0.5);
        assert!(frame.bottom() - pic.bottom() > CARD_PAD + CARD_BTN / 2.0);
        assert_eq!(alpha, 0.5);
    }

    /// A hover on a tile at `tile`, the card opened at `open` (DEF-DIALOG-SPEED tests).
    fn hover_at(tile: Rect, open: Option<Instant>) -> Hover {
        let item = crate::catalog::TitleRef { id: "1".into(), kind: Kind::Movie, title: String::new(), poster: None, runtime_s: None, bookmark_s: None, logo: None };
        Hover { row: 0, col: 1, service: ServiceId::Netflix, item, cw: false, tile, since: Instant::now(), open, full: false }
    }

    /// Lead decision 131: the card grows in 200 ms, ease-out cubic (fast, then slow).
    #[test]
    fn card_grow_curve() {
        assert_eq!(CARD_GROW, std::time::Duration::from_millis(200));
        assert_eq!(CARD_WAIT, std::time::Duration::from_millis(400));
        assert!(CARD_WAIT_FRAMES < CARD_WAIT);
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        assert_eq!(ease_out(-1.0), 0.0);
        assert_eq!(ease_out(2.0), 1.0);
        assert!((ease_out(0.5) - 0.875).abs() < 1e-6);
        // Fast, then slow: each step adds less than the one before.
        let mut last = (0.0, f32::MAX);
        for i in 1..=100 {
            let e = ease_out(i as f32 / 100.0);
            assert!(e >= last.0 && e - last.0 <= last.1 + 1e-6, "x={}", i as f32 / 100.0);
            last = (e, e - last.0);
        }
        let o = Instant::now();
        let h = hover_at(Rect::from_min_size(Pos2::ZERO, Vec2::new(227.0, 128.0)), Some(o));
        let ms = |m: u64| o + std::time::Duration::from_millis(m);
        assert_eq!(h.grow(o), 0.0);
        assert!((h.grow(ms(100)) - 0.875).abs() < 1e-3);
        assert_eq!(h.grow(ms(200)), 1.0);
        assert_eq!(h.grow(ms(500)), 1.0);
        assert_eq!(hover_at(h.tile, None).grow(ms(100)), 0.0);
    }

    /// REQ-UX-004 (a), (c): with the curve, the card is 1.3 times the tile wide within 100 ms;
    /// the opacity is the curve value; the width grows less in each ms.
    #[test]
    fn card_grow_width_and_opacity() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let tile = Rect::from_min_size(Pos2::new(283.4, 486.0), Vec2::new(227.4, 127.9));
        let (img, whole) = card_rects(tile, area, card_info_h(area.width()));
        let o = Instant::now();
        let h = hover_at(tile, Some(o));
        let at = |m: u64| {
            let t = h.grow(o + std::time::Duration::from_millis(m));
            let (_, frame, alpha) = card_frame(tile, img, whole, t);
            (t, frame.width(), alpha)
        };
        let (_, w, _) = at(100);
        assert!(w >= 1.3 * tile.width(), "{w}");
        let mut last: Option<(f32, f32)> = None;
        for m in (0..=200).step_by(17) {
            let (t, w, alpha) = at(m);
            assert!((alpha - t).abs() < 1e-6, "{m} ms");
            if let Some((lw, ld)) = last {
                let d = w - lw;
                assert!(d >= 0.0 && d <= ld * 1.1 + 1e-3, "{m} ms: {d} after {ld}");
                last = Some((w, d));
            } else {
                last = Some((w, f32::MAX));
            }
        }
        assert_eq!(at(200), (1.0, whole.width(), 1.0));
    }

    /// The card shrinks back in the same time with the same curve, the other way (REQ-UX-004 (e)).
    #[test]
    fn card_closes_with_the_curve() {
        let tile = Rect::from_min_size(Pos2::ZERO, Vec2::new(227.0, 128.0));
        let o = Instant::now();
        let ms = |m: u64| o + std::time::Duration::from_millis(m);
        let c = hover_at(tile, Some(o)).close(ms(300));
        assert_eq!(c.from, 1.0);
        assert_eq!(c.grow(ms(300)), 1.0);
        assert!((c.grow(ms(400)) - 0.125).abs() < 1e-3);
        assert_eq!(c.grow(ms(500)), 0.0);
        assert!(!c.done(ms(499)) && c.done(ms(500)));
        // Fast, then slow.
        let mut last = (1.0, f32::MAX);
        for m in (317..=500).step_by(17) {
            let t = c.grow(ms(m));
            assert!(t <= last.0 && last.0 - t <= last.1 + 1e-6, "{m}");
            last = (t, last.0 - t);
        }
        // A card that was half open shrinks from its size.
        let c = hover_at(tile, Some(o)).close(ms(50));
        assert!((c.from - ease_out(0.25)).abs() < 1e-6);
        assert_eq!(c.grow(ms(50)), c.from);
        assert_eq!(c.grow(ms(250)), 0.0);
    }

    /// The mouse back on the card while it shrinks: it grows again from its size, not from the
    /// tile, and without the wait (lead, DEF-DIALOG-SPEED).
    #[test]
    fn card_reopens_from_its_size() {
        let tile = Rect::from_min_size(Pos2::ZERO, Vec2::new(227.0, 128.0));
        let o = Instant::now() + std::time::Duration::from_secs(1);
        let ms = |m: u64| o + std::time::Duration::from_millis(m);
        for back in [0, 30, 100, 190] {
            let c = hover_at(tile, Some(o)).close(ms(300));
            let now = ms(300 + back);
            let size = c.grow(now);
            let h = c.reopen(now);
            assert!(h.open.is_some() && !h.full);
            assert!((h.grow(now) - size).abs() < 1e-3, "back {back} ms: {} vs {size}", h.grow(now));
            assert!(h.grow(now + std::time::Duration::from_millis(16)) >= size);
            assert_eq!(h.grow(now + CARD_GROW), 1.0);
        }
        // Back after it shrank to the tile: it grows from 0, as a new card.
        let c = hover_at(tile, Some(o)).close(ms(300));
        let h = c.reopen(ms(600));
        assert!(h.grow(ms(600)) < 1e-3);
    }

    /// Lead decision 131, supplement: the card takes clicks from `t` 0.98 (about 146 ms after
    /// the start): at 0.97 a click on it is eaten, at 0.98 it goes to the card (the details page).
    #[test]
    fn card_takes_clicks_from_098() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let tile = Rect::from_min_size(Pos2::new(283.4, 486.0), Vec2::new(227.4, 127.9));
        let (img, whole) = card_rects(tile, area, card_info_h(area.width()));
        assert!(!card_live(0.97) && card_live(0.98) && card_live(1.0));
        let (pic, frame, _) = card_frame(tile, img, whole, 0.97);
        assert_eq!(card_click(pic.center(), frame, card_live(0.97)), CardClick::Eat);
        let (pic, frame, _) = card_frame(tile, img, whole, 0.98);
        assert_eq!(card_click(pic.center(), frame, card_live(0.98)), CardClick::Card);
        // The time it takes: 0.98 between 140 and 150 ms after the start.
        let o = Instant::now();
        let h = hover_at(tile, Some(o));
        let at = |m: u64| h.grow(o + std::time::Duration::from_millis(m));
        assert!(!card_live(at(140)) && card_live(at(150)), "{} {}", at(140), at(150));
    }

    /// DEF-HOVERCARD-META: the details change only the first line under the buttons. The card,
    /// its buttons and the episode and progress lines stay where they were; the rating has a
    /// frame, the genres follow on the same line.
    #[test]
    fn card_line_keeps_layout() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let tile = Rect::from_min_size(Pos2::new(283.4, 486.0), Vec2::new(227.4, 127.9));
        let h = hover_at(tile, Some(Instant::now()));
        let view = |facts: CardLine| CardView { tex: None, title: "t".into(), facts, episode: Some("第 1 季第 3 集：集名".into()), episode_pending: false, progress: Some((0.4, "27 分鐘/64 分鐘".into())), list: None, thumb: None, focus: None };
        let draw = |v: &CardView| {
            let ctx = egui::Context::default();
            let mut got = None;
            // The second frame: egui does not paint a new area in its first frame.
            let mut out = None;
            for _ in 0..2 {
                let mut o = ctx.run_ui(egui::RawInput { screen_rect: Some(area), ..Default::default() }, |ui| {
                    let (frame, _, _, rects) = draw_card(ui.ctx(), area, &h, v, 1.0, true);
                    got = Some((frame, rects));
                });
                o.textures_delta.clear();
                out = Some(o);
            }
            let out = out.unwrap();
            let mut texts = Vec::new();
            fn walk(s: &egui::Shape, out: &mut Vec<(String, f32)>) {
                match s {
                    egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.pos.y + t.galley.rect.center().y)),
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                    _ => {}
                }
            }
            out.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
            (got.unwrap(), texts)
        };
        let before = draw(&view(CardLine { kind: "影集".into(), ..Default::default() }));
        let after = draw(&view(CardLine { kind: "影集".into(), rating: Some("13+".into()), facts: "2 季".into(), hd: true, genres: "劇情・冒險".into() }));
        assert_eq!(before.0, after.0, "same card and buttons");
        let y = |texts: &[(String, f32)], s: &str| texts.iter().find(|(t, _)| t.contains(s)).map(|(_, y)| *y).unwrap_or_else(|| panic!("{s} in {texts:?}"));
        for s in ["集名", "27 分鐘/64 分鐘"] {
            assert_eq!(y(&before.1, s), y(&after.1, s), "{s}");
        }
        let line = y(&before.1, "影集");
        assert!((y(&after.1, "13+") - line).abs() < 1.0 && (y(&after.1, "2 季") - line).abs() < 1.0 && (y(&after.1, "高畫質") - line).abs() < 1.0, "{:?}", after.1);
        assert!(after.1.iter().all(|(t, _)| !t.contains("劇情")), "a card with an episode line has no genres line: {:?}", after.1);
    }

    /// UX-HOVERCARD-NF (acceptance 2, 4): without progress the genres are the second line, in the
    /// place of the episode line; the card, its buttons and the first line stay where they were.
    #[test]
    fn card_genres_second_line() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let tile = Rect::from_min_size(Pos2::new(283.4, 486.0), Vec2::new(227.4, 127.9));
        let h = hover_at(tile, Some(Instant::now()));
        let draw = |facts: CardLine| {
            let v = CardView { tex: None, title: "t".into(), facts, episode: None, episode_pending: false, progress: None, list: None, thumb: None, focus: None };
            let ctx = egui::Context::default();
            let mut got = None;
            let mut out = None;
            for _ in 0..2 {
                let mut o = ctx.run_ui(egui::RawInput { screen_rect: Some(area), ..Default::default() }, |ui| {
                    let (frame, _, _, rects) = draw_card(ui.ctx(), area, &h, &v, 1.0, true);
                    got = Some((frame, rects));
                });
                o.textures_delta.clear();
                out = Some(o);
            }
            let mut texts: Vec<(String, f32)> = Vec::new();
            fn walk(s: &egui::Shape, out: &mut Vec<(String, f32)>) {
                match s {
                    egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.pos.y + t.galley.rect.center().y)),
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                    _ => {}
                }
            }
            out.unwrap().shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
            (got.unwrap(), texts)
        };
        let before = draw(CardLine { kind: "影集".into(), ..Default::default() });
        let after = draw(CardLine { kind: "影集".into(), rating: Some("13+".into()), facts: "2 季".into(), hd: false, genres: "劇情・冒險・動作".into() });
        assert_eq!(before.0, after.0, "same card and buttons");
        let y = |texts: &[(String, f32)], s: &str| texts.iter().find(|(t, _)| t.contains(s)).map(|(_, y)| *y).unwrap_or_else(|| panic!("{s} in {texts:?}"));
        assert_eq!(y(&before.1, "影集"), y(&after.1, "影集"), "line 1 stays");
        let second = y(&after.1, "劇情・冒險・動作") - y(&after.1, "影集");
        assert!((second - CARD_LINE_H).abs() < 1.0, "line 2 is one line under line 1: {:?}", after.1);
        assert!(after.1.iter().all(|(t, _)| !t.contains("高畫質")), "no quality mark without data");
    }

    /// DEF-DIALOG-SPEED redo (qa): the click counts by the `t` of the frame it is released in,
    /// wherever it was pressed. `draw_card` over 3 frames: move, press at `t` `down`, release at
    /// `t` `up`. Returns what the card took (None: eaten, `card_click` gives `Eat`).
    fn card_click_frames(at: impl Fn(Rect, &[(CardHit, Rect)]) -> Pos2, down: f32, up: f32) -> Option<CardHit> {
        use egui::{Event, Modifiers, PointerButton, RawInput};
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let tile = Rect::from_min_size(Pos2::new(283.4, 486.0), Vec2::new(227.4, 127.9));
        let h = hover_at(tile, Some(Instant::now()));
        let v = CardView { tex: None, title: "t".into(), facts: CardLine { kind: "電影".into(), ..Default::default() }, episode: None, episode_pending: false, progress: None, list: None, thumb: None, focus: None };
        let (img, whole) = card_rects(tile, area, card_info_h(area.width()));
        let (pic, _, _) = card_frame(tile, img, whole, 0.9);
        let buttons = card_button_rects(whole, img.bottom(), false, false);
        let p = at(pic, &buttons);
        let button = |pressed| Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        let ctx = egui::Context::default();
        let mut hit = None;
        for (t, events) in [(0.9, vec![]), (0.9, vec![Event::PointerMoved(p)]), (down, vec![button(true)]), (up, vec![button(false)])] {
            let input = RawInput { screen_rect: Some(area), events, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| hit = draw_card(ui.ctx(), area, &h, &v, t, true).2);
            out.textures_delta.clear();
        }
        hit
    }

    #[test]
    fn card_click_by_release_frame() {
        // The picture plays (UX-CLICK-PLAY); the part under it opens the details.
        let pic = |pic: Rect, _: &[(CardHit, Rect)]| pic.center();
        assert_eq!(card_click_frames(pic, 0.96, 0.985), Some(CardHit::Picture), "press 0.96, release 0.985");
        assert_eq!(card_click_frames(pic, 0.90, 0.96), None, "press 0.90, release 0.96: eaten");
        assert_eq!(card_click_frames(pic, 0.99, 0.99), Some(CardHit::Picture), "press and release 0.99");
        let info = |pic: Rect, b: &[(CardHit, Rect)]| Pos2::new(pic.center().x, b.iter().map(|(_, r)| r.bottom()).fold(pic.bottom(), f32::max) + 8.0);
        assert_eq!(card_click_frames(info, 0.99, 0.99), Some(CardHit::Open), "the info part");
        // The play button: at the place it has at the full size, the same from `t` 0.9 on.
        let play = |_: Rect, b: &[(CardHit, Rect)]| b.iter().find(|(h, _)| *h == CardHit::Play).map(|(_, r)| r.center()).unwrap();
        assert_eq!(card_click_frames(play, 0.96, 0.985), Some(CardHit::Play));
        assert_eq!(card_click_frames(play, 0.90, 0.96), None);
    }

    /// The mouse back on the tile after its card shrank back fully: no `reopen`, the card is a
    /// new one and waits `CARD_WAIT` (`hover_card` takes only a card not `done`).
    #[test]
    fn card_done_is_not_reopened() {
        let tile = Rect::from_min_size(Pos2::ZERO, Vec2::new(227.0, 128.0));
        let o = Instant::now();
        let ms = |m: u64| o + std::time::Duration::from_millis(m);
        let mut closing = Some(hover_at(tile, Some(o)).close(ms(300)));
        // As `hover_card`: take the shrinking card only while it is not done.
        let back = |c: &mut Option<Closing>, now: Instant| c.take_if(|c| !c.done(now)).map(|c| c.reopen(now));
        assert!(back(&mut closing.clone(), ms(499)).is_some());
        assert!(back(&mut closing, ms(500)).is_none());
    }

    /// The `NFVIEW_UI_LAYOUT` line of one frame: no title.
    #[test]
    fn card_grow_log_line() {
        let r = Rect::from_min_size(Pos2::ZERO, Vec2::new(341.1, 357.9));
        assert_eq!(grow_line(0.5, r, 0.5, true, 16.64), "[ui] card grow t=0.500 w=341.1 h=357.9 alpha=0.500 dir=open ms=16.6");
        assert!(grow_line(0.0, r, 0.0, false, 0.0).ends_with("dir=close ms=0.0"));
    }

    /// The progress bar stays at the same y while the current episode is read and once it
    /// comes; without an episode its line goes (DEF-CARD-HOVER-JANK, REQ-UX-004).
    #[test]
    fn card_progress_line_kept_while_episode_pending() {
        let view = |episode: Option<&str>, episode_pending: bool| CardView {
            tex: None,
            title: "t".into(),
            facts: CardLine { facts: "影集".into(), ..Default::default() },
            episode: episode.map(str::to_string),
            episode_pending,
            progress: Some((0.3, minutes_text(600, 3540))),
            list: None,
            thumb: None,
            focus: None,
        };
        let y = |v: &CardView| card_line_tops(500.0, v.episode_line()).2;
        let pending = view(None, true);
        let ready = view(Some("第 2 季第 4 集：卡片測試 2-4"), false);
        let none = view(None, false);
        assert_eq!(y(&pending), y(&ready));
        assert_eq!(y(&none), y(&ready) - CARD_LINE_H);
        assert_eq!(card_line_tops(500.0, true).1, card_line_tops(500.0, false).2);
    }
    use crate::browse::{run_job, Done, FakeSource, Source, FAKE_HOME_UX, PER_ROW};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse")
    }

    fn no_delay(mut f: FakeSource) -> FakeSource {
        f.delay = std::time::Duration::ZERO;
        f.fail.clear();
        f
    }

    /// The Netflix fake of the fixtures (with `FAKE_HOME_UX`).
    fn fake() -> FakeSource {
        no_delay(FakeSource::load(&fixtures()).unwrap())
    }

    /// A copy of the fixture JSON files (no images) without `FAKE_HOME_UX`: the fake as on main.
    /// A new folder on each call: tests run in parallel and two may ask for the same `name`.
    fn plain_dir(name: &str) -> PathBuf {
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("browse-home-{name}-{}-{seq}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for e in std::fs::read_dir(fixtures()).unwrap() {
            let n = e.unwrap().file_name().into_string().unwrap();
            if n.ends_with(".json") && n != FAKE_HOME_UX && n != "profiles.json" {
                std::fs::copy(fixtures().join(&n), dir.join(&n)).unwrap();
            }
        }
        dir
    }

    fn settle(m: &mut Model, src: &dyn Source, now: Instant) {
        while !m.out.is_empty() {
            for (job, pgen) in std::mem::take(&mut m.out) {
                let reply = run_job(src, &job);
                m.apply(Done { job, pgen, reply }, now);
            }
        }
    }

    fn ready(src: &FakeSource) -> (Model, Instant) {
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t);
        m.home.vis_cols = 4;
        m.home.view_h = crate::browse::VIEW_H;
        settle(&mut m, src, t);
        (m, t)
    }

    fn logged(m: &Model, s: &str) -> bool {
        m.logs.iter().any(|l| l.contains(s))
    }

    #[test]
    fn rank_rule() {
        assert!(is_ranked("topTen"));
        for c in ["billboard", "trendingNow", "continueWatching", "queue", "", "topten", "popularTitles"] {
            assert!(!is_ranked(c), "{c}");
        }
        assert_eq!((0..12).map(|i| rank_of("topTen", i)).collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6, 7, 8, 9, 10].map(Some).into_iter().chain([None, None]).collect::<Vec<_>>());
        assert_eq!(rank_of("trendingNow", 0), None);
    }

    #[test]
    fn arrow_pages() {
        // N = 4 tiles a page, 20 loaded: first visible N+1, then 2N+1 (1-based), back to N+1.
        assert_eq!(page_left(0, 4, 20, true), Some(4));
        assert_eq!(page_left(4, 4, 20, true), Some(8));
        assert_eq!(page_left(8, 4, 20, false), Some(4));
        assert_eq!(page_left(4, 4, 20, false), Some(0));
        // Left at the start, right with nothing loaded after the page: no move.
        assert_eq!(page_left(0, 4, 20, false), None);
        assert_eq!(page_left(16, 4, 20, true), None);
        assert_eq!(page_left(12, 4, 17, true), Some(16));
        // Left from a part page goes to 0, not below.
        assert_eq!(page_left(2, 4, 20, false), Some(0));
        assert_eq!(page_left(0, 0, 3, true), Some(1), "vis 0 counts as 1");
    }

    #[test]
    fn fake_billboard_and_ranked_row() {
        let f = fake();
        let h = f.home(crate::browse::HOME_ROWS, PER_ROW).unwrap();
        let b = h.billboard.clone().expect("billboard of home-ux.json");
        assert_eq!((b.item.id.as_str(), b.item.kind), ("81005", Kind::Movie));
        assert!(!b.synopsis.is_empty());
        assert!(Path::new(&b.backdrop.as_ref().unwrap().url).is_file());
        let last = h.rows.last().unwrap();
        assert_eq!((last.context.as_str(), last.items.len(), last.rank), ("topTen", 10, h.rows.len() - 1));
        assert!(h.rows.iter().all(|r| r.context != "billboard"));
        // Without the file: no billboard, and the rows of home.json as before.
        let plain = no_delay(FakeSource::load(&plain_dir("plain")).unwrap());
        let p = plain.home(crate::browse::HOME_ROWS, PER_ROW).unwrap();
        assert_eq!(p.billboard, None);
        // home-ux.json adds the card test row (UX-CARD) and the ranked row.
        assert_eq!(p.rows.len() + 2, h.rows.len());
        for (a, b) in p.rows.iter().zip(&h.rows) {
            let ids = |r: &crate::catalog::Row| r.items.iter().map(|t| (t.id.clone(), t.bookmark_s)).collect::<Vec<_>>();
            assert_eq!((a.rank, &a.context, &a.name, ids(a)), (b.rank, &b.context, &b.name, ids(b)));
        }
        // The Disney+ fake has none.
        let d = FakeSource::load_disney(&fixtures()).unwrap().unwrap();
        assert_eq!(d.home(5, 5).unwrap().billboard, None);
    }

    #[test]
    fn model_billboard_and_none() {
        let (m, _) = ready(&fake());
        let (s, b) = m.home.head.shown().unwrap();
        assert_eq!((s, b.item.id.as_str()), (ServiceId::Netflix, "81005"));
        assert!(logged(&m, "billboard service=netflix id=81005"));
        let (m, _) = ready(&no_delay(FakeSource::load(&plain_dir("model")).unwrap()));
        assert!(m.home.head.shown().is_none());
        assert!(logged(&m, "billboard service=netflix none"));
        assert!(!m.logs.iter().any(|l| l.contains("error")), "{:?}", m.logs);
        assert_eq!((m.home.focus, m.home.top), (0, 0));
    }

    #[test]
    fn keys_bar_and_billboard() {
        let (mut m, t) = ready(&fake());
        // Down a row: up keys move rows first.
        assert!(!m.head_key(Dir::Down, t));
        m.move_focus(Dir::Down, t);
        assert!(!m.head_key(Dir::Up, t), "row 1: the rows take Up");
        m.move_focus(Dir::Up, t);
        assert!(m.head_key(Dir::Up, t));
        assert_eq!(m.home.head.focus, Some(Focus::Billboard(BbButton::Play)));
        assert!(m.head_key(Dir::Right, t));
        assert_eq!(m.home.head.focus, Some(Focus::Billboard(BbButton::Info)));
        assert!(m.head_key(Dir::Up, t));
        assert_eq!(m.home.head.focus, Some(Focus::Nav(Nav::Home)));
        for want in [Nav::MyList, Nav::Search, Nav::Profile, Nav::Profile] {
            assert!(m.head_key(Dir::Right, t));
            assert_eq!(m.home.head.focus, Some(Focus::Nav(want)));
        }
        assert!(m.head_key(Dir::Left, t));
        assert_eq!(m.home.head.focus, Some(Focus::Nav(Nav::Search)));
        assert!(m.head_key(Dir::Down, t));
        assert!(m.head_key(Dir::Down, t));
        assert_eq!(m.home.head.focus, None, "back on the rows");
        assert!(logged(&m, "focus bar=search") && logged(&m, "focus billboard=info"));
        // The wheel (move_focus) puts the focus back on the rows.
        assert!(m.head_key(Dir::Up, t));
        m.move_focus(Dir::Down, t);
        assert_eq!((m.home.head.focus, m.home.focus), (None, 1));
        // No billboard: Up goes to the bar.
        let (mut m, t) = ready(&no_delay(FakeSource::load(&plain_dir("keys")).unwrap()));
        assert!(m.head_key(Dir::Up, t));
        assert_eq!(m.home.head.focus, Some(Focus::Nav(Nav::Home)));
        assert!(m.head_key(Dir::Down, t));
        assert_eq!(m.home.head.focus, None);
    }

    /// Netflix and Disney+ (fake) with the logins of `expired` expired, in `mode`.
    fn expired_home(expired: &[ServiceId], mode: crate::browse_settings::ViewMode) -> (Model, Instant) {
        let (nf, ds) = (fake(), no_delay(FakeSource::load_disney(&fixtures()).unwrap().unwrap()));
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        m.home.vis_cols = 4;
        m.home.view_h = crate::browse::VIEW_H;
        while !m.out.is_empty() {
            for (job, pgen) in std::mem::take(&mut m.out) {
                let reply = run_job(if job.service() == ServiceId::Netflix { &nf } else { &ds }, &job);
                m.apply(Done { job, pgen, reply }, t);
            }
        }
        for s in m.home.sections.iter_mut().filter(|s| expired.contains(&s.service)) {
            s.expired = Some(crate::browse::Expired { fetched: None });
        }
        m.set_view_mode(mode);
        (m, t)
    }

    /// UX-EXPIRED-ROW-TOP, REQ-MSV-040 (k), (l), (n): the bars above the first row, in service
    /// order, only on the home page of the merged mode and not after 「稍後」.
    #[test]
    fn top_bars_only_in_the_merged_home() {
        use crate::browse_settings::ViewMode::{Merged, Split};
        let (nf, ds) = (ServiceId::Netflix, ServiceId::Disney);
        assert_eq!(expired_home(&[], Merged).0.top_bar_lines(), []);
        assert_eq!(expired_home(&[ds], Merged).0.top_bar_lines(), [Line::Expired(1)]);
        assert_eq!(expired_home(&[nf, ds], Split).0.top_bar_lines(), []);
        let (mut m, _) = expired_home(&[ds, nf], Merged);
        assert_eq!(m.top_bars(), [nf, ds]);
        assert_eq!(m.top_bar_lines(), [Line::Expired(0), Line::Expired(1)]);
        m.nav.tab = Some(NavPage::My);
        assert_eq!(m.top_bar_lines(), []);
        m.nav.tab = None;
        m.bar_later(nf);
        assert_eq!(m.top_bar_lines(), [Line::Expired(1)]);
    }

    /// UX-EXPIRED-ROW-TOP: the order of the lines of the page. Merged: the bars right under the
    /// billboard, then the rows, no title or bar further down. Split: at the top of the section.
    #[test]
    fn expired_bars_in_the_page_order() {
        use crate::browse_settings::ViewMode::{Merged, Split};
        let (nf, ds) = (ServiceId::Netflix, ServiceId::Disney);
        for (expired, bars) in [(vec![ds], vec![Line::Expired(1)]), (vec![nf, ds], vec![Line::Expired(0), Line::Expired(1)])] {
            let (mut m, _) = expired_home(&expired, Merged);
            let lay = crate::browse::home_layout(&m);
            let n = bars.len();
            assert_eq!(lay[..n].iter().map(|l| l.0).collect::<Vec<_>>(), bars);
            assert_eq!(lay[0].1, BILLBOARD_H + crate::theme::browse::PAGE_PAD);
            assert_eq!(lay[n].0, Line::Row(0));
            assert!(lay[n..].iter().all(|(l, _)| matches!(l, Line::Row(_))), "{lay:?}");
            // In view with no scroll.
            assert!(m.home.scroll == 0.0 && lay[n].1 <= m.home.view_h);
            // The same with no rows of the expired services.
            m.unmix();
            m.home.rows.retain(|r| !expired.contains(&r.service));
            let lay = crate::browse::home_layout(&m);
            assert_eq!(lay[..n].iter().map(|l| l.0).collect::<Vec<_>>(), bars);
            assert!(lay[n..].iter().all(|(l, _)| matches!(l, Line::Row(_))), "{lay:?}");
        }
        let (m, _) = expired_home(&[ds], Split);
        let lines: Vec<Line> = crate::browse::home_layout(&m).into_iter().map(|l| l.0).collect();
        let at = lines.iter().position(|l| *l == Line::Expired(1)).unwrap();
        assert_eq!((lines[0], lines[at - 1], lines[at + 1]), (Line::Title(0), Line::Title(1), Line::Row(m.rows_of(ds).start)));
    }

    /// UX-EXPIRED-ROW-TOP: billboard, bars, first row and back with the arrows; Enter on a button
    /// opens the re-login screen of its service.
    #[test]
    fn keys_reach_the_top_bars() {
        let (nf, ds) = (ServiceId::Netflix, ServiceId::Disney);
        let (mut m, t) = expired_home(&[nf, ds], crate::browse_settings::ViewMode::Merged);
        let at = |m: &Model| (m.home.head.focus, m.home.head.bar, m.home.focus);
        let play = Some(Focus::Billboard(BbButton::Play));
        for want in [(None, Some(ds), 0), (None, Some(nf), 0), (play, None, 0)] {
            assert!(m.head_key(Dir::Up, t));
            assert_eq!(at(&m), want);
        }
        for want in [(None, Some(nf), 0), (None, Some(ds), 0), (None, None, 0)] {
            assert!(m.head_key(Dir::Down, t));
            assert_eq!(at(&m), want);
        }
        assert!(!m.head_key(Dir::Down, t), "on the rows: the rows take Down");
        // The first row of an expired service in the middle of the page: no stop on a bar.
        m.home.focus = 1;
        assert!(!m.head_key(Dir::Up, t));
        assert_eq!(at(&m), (None, None, 1));
        m.home.focus = 0;
        assert!(m.head_key(Dir::Up, t));
        m.enter(t);
        assert_eq!(m.relogin.as_ref().map(|r| (r.service, r.title.is_none())), Some((ds, true)));
        // No row at all: the bars are the only stops under the billboard.
        let (mut m, t) = expired_home(&[nf, ds], crate::browse_settings::ViewMode::Merged);
        m.unmix();
        m.home.rows.clear();
        for want in [Some(nf), Some(ds), Some(ds)] {
            assert!(m.head_key(Dir::Down, t));
            assert_eq!(m.home.head.bar, want);
        }
    }

    /// REQ-UX-101 (f): the keyboard goes from 設定檔 to the 3 window buttons, only while they are
    /// there; close is never the first focus.
    #[test]
    fn keys_reach_the_window_buttons() {
        let (mut m, t) = ready(&fake());
        m.home.head.focus = Some(Focus::Nav(Nav::Profile));
        assert!(m.head_key(Dir::Right, t));
        assert_eq!(m.home.head.focus, Some(Focus::Nav(Nav::Profile)), "a system title bar: no buttons");
        m.nav.win_buttons = true;
        for b in [WinButton::Minimize, WinButton::Maximize, WinButton::Close, WinButton::Close] {
            assert!(m.head_key(Dir::Right, t));
            assert_eq!(m.home.head.focus, Some(Focus::Nav(Nav::Window(b))));
        }
        for n in [Nav::Window(WinButton::Maximize), Nav::Window(WinButton::Minimize), Nav::Profile] {
            assert!(m.head_key(Dir::Left, t));
            assert_eq!(m.home.head.focus, Some(Focus::Nav(n)));
        }
        let (mut m, t) = ready(&no_delay(FakeSource::load(&plain_dir("winkeys")).unwrap()));
        m.nav.win_buttons = true;
        assert_eq!(m.home.head.focus, None);
        assert!(m.head_key(Dir::Up, t));
        assert_eq!(m.home.head.focus, Some(Focus::Nav(Nav::Home)));
    }

    /// The 8 items with every page (`fake_pages_from_files` in `browse_nav`).
    fn eight() -> Vec<Nav> {
        Nav::items(&NavPage::ALL)
    }

    fn names(v: &[Nav]) -> Vec<&'static str> {
        v.iter().map(|n| n.name()).collect()
    }

    /// REQ-UX-060 (2), UX-NAV-BAR2: the items that do not fit go into 瀏覽, from the right end of
    /// 首頁..按照語言瀏覽; 搜尋 and 設定檔 stay; nothing goes past the room while 瀏覽 has room.
    #[test]
    fn bar_layout_browse_menu() {
        let items = eight();
        let all = row_width(&items);
        assert_eq!(all, 720.0);
        // Every item fits: no 瀏覽.
        for room in [f32::INFINITY, 1248.0, all] {
            assert_eq!(bar_layout(&items, room), BarLayout { shown: items.clone(), menu: Vec::new() });
        }
        // One point short: 按照語言瀏覽 goes into the menu, 瀏覽 at its place.
        let l = bar_layout(&items, all - 1.0);
        assert_eq!(names(&l.shown), ["home", "shows", "movies", "new", "my", "browse", "search", "profile"]);
        assert_eq!(names(&l.menu), ["languages"]);
        let l = bar_layout(&items, 600.0);
        assert_eq!(names(&l.menu), ["my", "languages"]);
        assert_eq!(names(&l.shown), ["home", "shows", "movies", "new", "browse", "search", "profile"]);
        // The narrowest: every link in the menu; 瀏覽, 搜尋, 設定檔 in the bar.
        for room in [300.0, 242.0, 100.0] {
            let l = bar_layout(&items, room);
            assert_eq!(names(&l.shown), ["browse", "search", "profile"]);
            assert_eq!(names(&l.menu), ["home", "shows", "movies", "new", "my", "languages"]);
        }
        // Each width: the bar fits its room (down to the narrowest bar), and every item is
        // either in the bar or in the menu, once, in the bar order.
        let min = row_width(&[Nav::Browse, Nav::Search, Nav::Profile]);
        for room in (0..900).step_by(4).map(|r| r as f32) {
            let l = bar_layout(&items, room);
            assert!(row_width(&l.shown) <= room.max(min), "room={room} {:?}", l);
            let back: Vec<Nav> = l.menu.iter().chain(l.shown.iter()).copied().filter(|n| *n != Nav::Browse).collect();
            assert_eq!(back.len(), items.len());
            assert!(items.iter().all(|n| back.contains(n)));
            assert_eq!(l.shown.contains(&Nav::Browse), !l.menu.is_empty());
            assert!(l.shown.ends_with(&[Nav::Search, Nav::Profile]));
        }
        // The room: the 返回 button and the add button take theirs.
        // Band 2 at 1280: L = 48 at both ends (REQ-STY-002).
        assert_eq!(bar_room(1280.0, false, 0.0), 1184.0);
        assert_eq!(bar_room(1280.0, true, ADD_W), 1184.0 - back_w() - ADD_W);
    }

    /// DEF-NAVBAR-HIGHLIGHT: a details page highlights the item of the page it opened from (節目,
    /// 按照語言瀏覽, 首頁, 搜尋), the same item as that page without 返回.
    #[test]
    fn bar_details_highlight() {
        fn selected(stack: &[PageKind], tab: Option<NavPage>) -> Vec<&'static str> {
            let v = BarView {
                back: stack.len() > 1,
                page: bar_page(stack),
                profiles: true,
                focus: None,
                tab,
                layout: bar_layout(&Nav::items(&NavPage::ALL), f32::INFINITY),
                menu: None,
                scrolled: false,
                reserve: 0.0,
                notify_unread: false,
                notify_open: false,
                youtube: false,
            };
            let mut items = Vec::new();
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
            let mut out = egui::Context::default().run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                items = draw_bar(ui, Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 80.0)), &v).1;
            });
            out.textures_delta.clear();
            assert_eq!(items.first().map(|i| i.name == "back"), Some(v.back));
            items.iter().filter(|i| i.selected).map(|i| i.name).collect()
        }
        use PageKind::{Details, Home, Search};
        for (tab, want) in [(Some(NavPage::Shows), "shows"), (Some(NavPage::Languages), "languages"), (None, "home")] {
            let page = selected(&[Home], tab);
            assert_eq!(page, [want], "{tab:?}");
            assert_eq!(selected(&[Home, Details], tab), page, "details from {tab:?}");
        }
        let page = selected(&[Home, Search], None);
        assert_eq!(page, ["search"]);
        assert_eq!(selected(&[Home, Search, Details], None), page);
        assert_eq!(bar_page(&[]), Home);
    }

    /// DEF-YT-SEARCH-HIDDEN: on the YouTube page the bar has 搜尋, the bell and 設定檔 at its
    /// right end, each with a rectangle in the bar, with a width and a height.
    #[test]
    fn bar_youtube_has_the_right_end_items() {
        let mut pages = NavPage::ALL.to_vec();
        pages.truncate(3);
        let mut items = Nav::items(&pages);
        let at = items.iter().position(|n| *n == Nav::Search).unwrap_or(items.len());
        items.insert(at, Nav::YouTube);
        items.insert(at + 1, Nav::Notify);
        let v = BarView { back: false, page: PageKind::Home, profiles: true, focus: None, tab: None, layout: bar_layout(&items, bar_room(1280.0, false, 0.0)), menu: None, scrolled: false, reserve: 0.0, notify_unread: false, notify_open: false, youtube: true };
        let bar = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 80.0));
        let mut drawn = Vec::new();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let mut out = egui::Context::default().run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            drawn = draw_bar(ui, bar, &v).1;
        });
        out.textures_delta.clear();
        for name in ["youtube", "notify", "search", "profile"] {
            let i = drawn.iter().find(|i| i.name == name).unwrap_or_else(|| panic!("{name} is not drawn"));
            assert!(i.rect.width() > 0.0 && i.rect.height() > 0.0, "{name}: {:?}", i.rect);
            assert!(bar.contains_rect(i.rect), "{name}: {:?}", i.rect);
        }
        assert!(drawn.iter().find(|i| i.name == "youtube").is_some_and(|i| i.selected));
    }

    /// Review F1 of #271: at the narrowest window, with 返回 (details page) or with the add button
    /// (home with a removed service), the items stay in their room and off the add button.
    #[test]
    fn bar_min_width_fits() {
        let w = bar_min_width();
        // 瀏覽 64, 搜尋 75, 設定檔 91 with 2 gaps, L = 36 at both ends, the add button with its gap.
        // The window buttons: 3 of 40, 2 gaps, 16 before them.
        assert_eq!(w, 242.0 + 72.0 + 154.0 + 148.0);
        let bar = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 80.0));
        for (back, add) in [(true, false), (false, true), (false, false)] {
            let room = bar_room(w, back, BUTTONS_W + if add { ADD_W } else { 0.0 });
            let l = bar_layout(&eight(), room);
            let used = row_width(&l.shown);
            assert!(used <= room, "back={back} add={add} used={used} room={room}");
            let left = bar.left() + bar_pad(w) + if back { back_w() } else { 0.0 };
            let right = left + used;
            let buttons = crate::app_window::button_rect(bar, bar_pad(w), WinButton::Minimize);
            assert!(right < buttons.left(), "back={back}: {right}");
            if add {
                let a = add_rect(bar, BUTTONS_W);
                assert!(right < a.left() && a.right() < buttons.left(), "{right} {a:?}");
            }
            assert!(l.shown.ends_with(&[Nav::Search, Nav::Profile]));
        }
    }

    /// Review F2 of #271: `/` with the menu open closes it (`open_search`), then `Enter` is the
    /// search's (the first result), not a menu item.
    #[test]
    fn browse_menu_closes_on_search() {
        let f = fake();
        let (mut m, t) = ready(&f);
        m.set_pages(ServiceId::Netflix, f.pages());
        m.set_bar_room(368.0, t);
        m.menu_toggle(t);
        assert!(m.nav.menu.is_some());
        m.open_search(t);
        assert_eq!((m.nav.menu, m.page()), (None, PageKind::Search));
        assert!(logged(&m, "menu=browse close via=page"));
        let later = t + std::time::Duration::from_secs(2);
        m.search_edit("Blue".into(), t);
        m.tick(later);
        settle(&mut m, &f, later);
        assert!(!m.search.groups.iter().all(|g| g.results.is_empty()), "results");
        // Enter from the field: the first result; again: its details page.
        m.enter(later);
        let first = m.search.focus.and_then(|f| m.search.result(f)).map(|(_, t)| t.id).expect("focus on a result");
        m.enter(later);
        settle(&mut m, &f, later);
        assert_eq!((m.page(), m.nav.menu), (PageKind::Details, None));
        assert_eq!(m.details.as_ref().map(|d| d.key.id.clone()), Some(first));
    }

    /// Review F3 of #271: typing in the search field closes the menu; Enter then moves to the
    /// first result, not to a menu item.
    #[test]
    fn browse_menu_closes_on_text() {
        let f = fake();
        let (mut m, t) = ready(&f);
        m.set_pages(ServiceId::Netflix, f.pages());
        m.set_bar_room(368.0, t);
        m.open_search(t);
        m.menu_toggle(t);
        assert!(m.nav.menu.is_some());
        // The same text (no change) keeps it.
        m.search_edit(String::new(), t);
        assert!(m.nav.menu.is_some());
        m.search_edit("Blue".into(), t);
        assert_eq!((m.nav.menu, m.page()), (None, PageKind::Search));
        assert!(logged(&m, "menu=browse close via=text"));
        let later = t + std::time::Duration::from_secs(2);
        m.tick(later);
        settle(&mut m, &f, later);
        m.enter(later);
        assert_eq!(m.page(), PageKind::Search);
        assert_eq!(m.search.focus, Some((0, 0)), "on the first result");
    }

    /// 瀏覽 with the keys (REQ-UX-060 (2), UX-NAV-BAR2): `→` to 瀏覽, `Enter` opens it, `↓` `↑`
    /// move, `Enter` gives the item; `Esc` closes it; a wider window closes it.
    #[test]
    fn browse_menu_keys() {
        let f = fake();
        let (mut m, t) = ready(&f);
        m.set_pages(ServiceId::Netflix, f.pages());
        m.set_bar_room(600.0, t);
        assert!(logged(&m, "bar room=600 shown=home,shows,movies,new,browse,search,profile menu=my,languages"));
        m.home.head.focus = Some(Focus::Nav(Nav::Page(NavPage::New)));
        assert!(m.head_key(Dir::Right, t));
        assert_eq!(m.home.head.focus, Some(Focus::Nav(Nav::Browse)));
        m.menu_toggle(t);
        assert_eq!(m.nav.menu, Some(0));
        assert!(logged(&m, "menu=browse open items=my,languages"));
        // The arrows move in the menu, not in the bar.
        assert!(m.head_key(Dir::Down, t) && m.head_key(Dir::Down, t));
        assert_eq!(m.nav.menu, Some(1));
        assert!(m.head_key(Dir::Right, t));
        assert_eq!((m.nav.menu, m.home.head.focus), (Some(1), Some(Focus::Nav(Nav::Browse))));
        assert!(m.head_key(Dir::Up, t));
        assert_eq!(m.nav.menu, Some(0));
        assert_eq!(m.menu_pick(t), Some(Nav::Page(NavPage::My)));
        assert_eq!(m.nav.menu, None);
        // Esc closes it and stays.
        m.menu_toggle(t);
        m.escape(t);
        assert_eq!((m.nav.menu, m.page(), m.nav.tab), (None, PageKind::Home, None));
        assert!(logged(&m, "menu=browse close via=esc"));
        assert!(!logged(&m, "page=home esc stay"), "the first Esc only closes the menu");
        // 瀏覽 twice: closed. Wider: no menu, it closes.
        m.menu_toggle(t);
        m.menu_toggle(t);
        assert_eq!(m.nav.menu, None);
        m.menu_toggle(t);
        m.set_bar_room(1248.0, t);
        assert_eq!(m.nav.menu, None);
        assert!(logged(&m, "menu=browse close via=resize"));
        // The focus was on 瀏覽, gone from the bar: the arrows go on from the first item.
        assert!(m.head_key(Dir::Right, t));
        assert_eq!(m.home.head.focus, Some(Focus::Nav(Nav::Page(NavPage::Shows))));
    }

    /// The fake with `billboard` of `FAKE_HOME_UX` set to variant `name` of
    /// `FAKE_BILLBOARD_VARIANTS` (DEF-BILLBOARD-UNAVAILABLE).
    fn variant(name: &str) -> FakeSource {
        let dir = plain_dir(&format!("bb-{name}"));
        let read = |f: &str| serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(fixtures().join(f)).unwrap()).unwrap();
        let mut ux = read(FAKE_HOME_UX);
        ux["billboard"] = read(crate::browse::FAKE_BILLBOARD_VARIANTS)[name].clone();
        assert!(!ux["billboard"].is_null(), "{name}");
        std::fs::write(dir.join(FAKE_HOME_UX), ux.to_string()).unwrap();
        no_delay(FakeSource::load(&dir).unwrap())
    }

    /// A season billboard: the show it links to (`__ref` or inline), whose 播放 plays an episode
    /// of the show; without a link, no billboard. The season id is never played.
    #[test]
    fn billboard_season_variants() {
        for name in ["season_show_ref", "season_show_inline"] {
            let f = variant(name);
            let (mut m, t) = ready(&f);
            let (_, b) = m.home.head.shown().expect(name);
            assert_eq!((b.item.id.as_str(), b.item.kind, b.playable), ("81001", Kind::Show, None), "{name}");
            assert_eq!(m.home.head.buttons(), [BbButton::Play, BbButton::Info]);
            m.billboard_press(BbButton::Play, t);
            settle(&mut m, &f, t);
            let p = m.play.take().expect("play request");
            assert_eq!(p.title.id, "81001", "{name}");
            assert_ne!(p.id.id, "91011", "{name}: not the season id");
            m.after_play(t);
            m.billboard_press(BbButton::Info, t);
            settle(&mut m, &f, t);
            assert_eq!((m.page(), m.details.as_ref().unwrap().key.id.as_str()), (PageKind::Details, "81001"), "{name}");
        }
        let (mut m, t) = ready(&variant("season_no_show"));
        assert!(m.home.head.shown().is_none());
        assert!(logged(&m, "billboard service=netflix none"));
        assert_eq!((m.home.focus, m.home.top), (0, 0), "the page starts with the first row");
        assert!(m.head_key(Dir::Up, t));
        assert_eq!(m.home.head.focus, Some(Focus::Nav(Nav::Home)), "no billboard to focus");
    }

    /// REQ-UX-001 (UX-REMIND): a billboard title not out yet has 提醒我 left of 更多資訊 when the
    /// service has reminders; a press sends one request and the text changes; no id in the log.
    #[test]
    fn billboard_remind_button() {
        let f = variant("not_playable");
        let (mut m, t) = ready(&f);
        assert_eq!(m.home.head.buttons(), [BbButton::Info], "no reminders: 更多資訊 only");
        assert!(m.billboard_remind().is_none());
        m.home.head.remind.insert(ServiceId::Netflix);
        m.reminders.supported.insert(ServiceId::Netflix);
        assert_eq!(m.home.head.buttons(), [BbButton::Remind, BbButton::Info]);
        assert_eq!(m.billboard_remind().unwrap().label(), crate::browse_remind::REMIND_ADD);
        // `→` from the first button goes to 更多資訊; `Enter` on 提醒我 presses it.
        assert!(m.head_key(Dir::Up, t));
        assert_eq!(m.home.head.focus, Some(Focus::Billboard(BbButton::Remind)));
        m.billboard_press(BbButton::Remind, t);
        m.billboard_press(BbButton::Remind, t);
        assert!(matches!(m.out.as_slice(), [(Job::Remind { add: true, .. }, _)]), "{:?}", m.out);
        settle(&mut m, &f, t);
        assert_eq!(m.billboard_remind().unwrap().label(), crate::browse_remind::REMIND_ON);
        assert_eq!((m.page(), m.play.is_none(), m.details.is_none()), (PageKind::Home, true, true));
        assert!(!m.logs.iter().any(|l| l.contains("remind") && l.contains("81005")), "{:?}", m.logs);
        m.billboard_press(BbButton::Remind, t);
        assert!(matches!(m.out.as_slice(), [(Job::Remind { add: false, .. }, _)]));
        // A playable billboard has no 提醒我.
        m.home.head.billboards.values_mut().for_each(|b| b.playable = None);
        assert_eq!(m.home.head.buttons(), [BbButton::Play, BbButton::Info]);
    }

    /// REQ-UX-082 (UX-REMIND-BILLBOARD): the bell of the billboard starts as `inRemindMeList`
    /// says; false or no field: 提醒我.
    #[test]
    fn billboard_remind_first_state() {
        for (name, label) in [("not_playable_remind_on", crate::browse_remind::REMIND_ON), ("not_playable_remind_off", crate::browse_remind::REMIND_ADD), ("not_playable", crate::browse_remind::REMIND_ADD)] {
            let f = variant(name);
            let (mut m, t) = ready(&f);
            m.home.head.remind.insert(ServiceId::Netflix);
            m.reminders.supported.insert(ServiceId::Netflix);
            assert_eq!(m.billboard_remind().unwrap().label(), label, "{name}");
            if name == "not_playable_remind_on" {
                // A press takes the reminder off.
                m.billboard_press(BbButton::Remind, t);
                m.billboard_press(BbButton::Remind, t);
                assert!(matches!(m.out.as_slice(), [(Job::Remind { add: false, .. }, _)]), "{:?}", m.out);
            }
        }
    }

    /// A title that is not out yet (`playable == Some(false)`): 更多資訊 only; the focus and
    /// `Enter` stay on it; no play request.
    #[test]
    fn billboard_not_playable_info_only() {
        let f = variant("not_playable");
        let (mut m, t) = ready(&f);
        let (_, b) = m.home.head.shown().unwrap();
        assert_eq!((b.item.id.as_str(), b.playable), ("81005", Some(false)));
        assert!(logged(&m, "billboard service=netflix id=81005 buttons=info"));
        assert_eq!(m.home.head.buttons(), [BbButton::Info]);
        assert!(m.head_key(Dir::Up, t));
        assert_eq!(m.home.head.focus, Some(Focus::Billboard(BbButton::Info)));
        for d in [Dir::Left, Dir::Right, Dir::Left] {
            assert!(m.head_key(d, t));
            assert_eq!(m.home.head.focus, Some(Focus::Billboard(BbButton::Info)), "{d:?}");
        }
        assert!(m.head_key(Dir::Up, t) && m.head_key(Dir::Down, t));
        assert_eq!(m.home.head.focus, Some(Focus::Billboard(BbButton::Info)), "down from the bar");
        // A 播放 press (no such button) does nothing.
        m.billboard_press(BbButton::Play, t);
        settle(&mut m, &f, t);
        assert_eq!((m.page(), m.play.is_none(), m.details.is_none()), (PageKind::Home, true, true));
        // `Enter` on the focus: the details page, no play.
        let Some(Focus::Billboard(b)) = m.home.head.focus else { panic!() };
        m.billboard_press(b, t);
        settle(&mut m, &f, t);
        assert_eq!((m.page(), m.details.as_ref().unwrap().key.id.as_str()), (PageKind::Details, "81005"));
        assert!(m.play.is_none());
        assert!(!m.logs.iter().any(|l| l.contains("play request") || l.contains("billboard play")), "{:?}", m.logs);
        // The focus on 播放 of a playable billboard moves to 更多資訊 when it becomes not playable.
        let (mut m, t) = ready(&fake());
        assert!(m.head_key(Dir::Up, t));
        assert_eq!(m.home.head.focus, Some(Focus::Billboard(BbButton::Play)));
        let mut b = Box::new(m.home.head.shown().unwrap().1.clone());
        b.playable = Some(false);
        m.set_billboard(ServiceId::Netflix, Some(b), t);
        assert_eq!(m.home.head.focus, Some(Focus::Billboard(BbButton::Info)));
    }

    /// DEF-LEASE-SVC-GUARD: the billboard play of another service than OMNIPLAY_PLAY_ONLY: the
    /// `[play] refused` line, back on the home page with the notice, no play request.
    #[test]
    fn billboard_play_only_guard() {
        let f = fake();
        let (mut m, t) = ready(&f);
        m.play_only = Some("disney".into());
        m.billboard_press(BbButton::Play, t);
        settle(&mut m, &f, t);
        assert_eq!(m.play, None);
        assert!(logged(&m, "[play] refused service=netflix only=disney"));
        assert!(!m.logs.iter().any(|l| l.contains("play request") || l.contains("play dropped")), "{:?}", m.logs);
        assert!(m.notice.is_some());
        assert!(m.details.is_none() && !m.direct_wait());
        assert_eq!((m.page(), m.stack.len()), (PageKind::Home, 1));
    }

    #[test]
    fn billboard_info_and_play() {
        let f = fake();
        let (mut m, t) = ready(&f);
        m.billboard_press(BbButton::Info, t);
        settle(&mut m, &f, t);
        assert_eq!(m.page(), PageKind::Details);
        assert_eq!(m.details.as_ref().unwrap().key.id, "81005");
        assert_eq!(m.play, None, "more info does not play");
        m.back(t);
        m.billboard_press(BbButton::Play, t);
        assert_eq!(m.play, None, "waits for the details");
        assert_eq!(m.page(), PageKind::Home, "no details page (DEF-PLAY-OPENS-DETAIL)");
        settle(&mut m, &f, t);
        let p = m.play.take().expect("play request");
        assert_eq!((p.id.id.as_str(), p.title.id.as_str()), ("81005", "81005"));
        assert_eq!((m.page(), m.stack.len()), (PageKind::Home, 1), "plays from the home page");
        assert!(logged(&m, "billboard play id=81005"));
        assert!(logged(&m, "play request id=81005 title=81005 direct=true"));
        m.after_play(t);
        assert!(m.details.is_none() && logged(&m, "page=home back from play id=81005"));
        // Esc before the details came: no play later.
        m.billboard_press(BbButton::Play, t);
        m.direct_cancel(t);
        settle(&mut m, &f, t);
        assert_eq!((m.play.is_none(), m.details.is_none(), m.page()), (true, true, PageKind::Home));
        assert!(logged(&m, "play direct cancel id=81005"));
    }

    #[test]
    fn billboard_play_show_waits_for_episodes() {
        let f = fake();
        let (mut m, t) = ready(&f);
        let show = f.home(5, 5).unwrap().rows.iter().flat_map(|r| r.items.clone()).find(|i| i.kind == Kind::Show).unwrap();
        m.home.head.billboards.insert(ServiceId::Netflix, Billboard { item: show.clone(), synopsis: String::new(), backdrop: None, playable: None, in_remind_list: None });
        m.billboard_press(BbButton::Play, t);
        // Details first, then seasons and episodes: the play comes with the episodes.
        let mut seen_details_without_play = false;
        while !m.out.is_empty() {
            for (job, pgen) in std::mem::take(&mut m.out) {
                let reply = run_job(&f, &job);
                m.apply(Done { job, pgen, reply }, t);
                let d = m.details.as_ref().unwrap();
                if d.load == Load::Ready && d.ep_load != Some(Load::Ready) {
                    seen_details_without_play |= m.play.is_none();
                }
            }
        }
        assert!(seen_details_without_play);
        let d = m.details.as_ref().unwrap();
        let p = m.play.take().expect("play request");
        // The episode of the play button (UX-DETAILS, REQ-UX-011).
        let pick = d.pick.expect("pick");
        assert_eq!((p.title.id.as_str(), p.id.id.as_str()), (show.id.as_str(), d.episodes[pick.index].id.as_str()));
    }

    #[test]
    fn go_home_and_row_page() {
        let f = fake();
        let (mut m, t) = ready(&f);
        m.move_focus(Dir::Down, t);
        m.click_home(1, 2, t);
        settle(&mut m, &f, t);
        m.open_search(t);
        assert_eq!(m.stack.len(), 3);
        m.go_home(t);
        assert_eq!((m.page(), m.stack.len(), m.home.focus, m.home.top), (PageKind::Home, 1, 0, 0));
        assert!(m.details.is_none());
        // Row 1 (90 items, 20 loaded), 4 tiles a page.
        m.row_page(1, true, t);
        assert_eq!((m.home.rows[1].left, m.home.rows[1].col), (4, 4));
        m.row_page(1, true, t);
        assert_eq!(m.home.rows[1].left, 8);
        m.row_page(1, false, t);
        assert_eq!(m.home.rows[1].left, 4);
        assert!(logged(&m, "row=1 arrow=right left=8") && logged(&m, "row=1 arrow=left left=4"));
        // Near the end of the loaded items the next page is asked for.
        m.row_page(1, true, t);
        m.row_page(1, true, t);
        assert!(m.home.rows[1].loading, "next page requested");
        settle(&mut m, &f, t);
        assert!(m.home.rows[1].row.items.len() > PER_ROW);
        // Arrow keys still move one tile.
        m.home.focus = 1;
        m.move_focus(Dir::Right, t);
        assert_eq!(m.home.rows[1].col, 13);
    }

    /// REQ-STY-003: the card width formula against the 11 widths of the web record (within
    /// 0.05), n full cards per band, 16:9, and part of the next card in view at the right end
    /// (REQ-UX-063: 10 % to 50 %) from the least window width up.
    #[test]
    fn card_size_formula() {
        let web = [(1248.0, 284.3), (1279.0, 292.0), (1280.0, 227.4), (1366.0, 244.6), (1440.0, 259.4), (1536.0, 278.6), (1599.0, 291.2), (1600.0, 237.5), (1680.0, 250.8), (1760.0, 264.2), (1888.0, 285.5)];
        for (w, cw) in web {
            let (t, n) = card_size(w);
            assert!((t.x - cw).abs() <= 0.05 + 1e-3, "{w}: {} vs {cw}", t.x);
            assert_eq!(n, [4, 5, 6][crate::theme::band(w) as usize - 1], "{w}");
        }
        let mut w = bar_min_width();
        while w <= 3000.0 {
            let (t, n) = card_size(w);
            let b = band_style(w);
            assert!(((t.x / t.y) / (16.0 / 9.0) - 1.0).abs() < 1e-4, "{w}: {t:?}");
            // The n full cards end inside the window; the next one starts in it too.
            let end = b.left + n as f32 * (t.x + 8.0);
            assert!(end < w, "{w}");
            if w >= 1000.0 {
                let peek = (w - end) / t.x;
                assert!((0.1..=0.5).contains(&peek), "{w}: peek {peek}");
            }
            w += 7.0;
        }
        // 1280 wide (the default window): 5 full cards.
        assert_eq!(card_size(1280.0).1, 5);
    }

    /// REQ-STY-004: the progress bar is in the card, 60 % wide, centred, 3 high, its bottom 0 to
    /// 3 above the card bottom.
    #[test]
    fn progress_in_card() {
        let tile = Rect::from_min_size(Pos2::new(36.0, 100.0), Vec2::new(284.25, 159.9));
        let r = progress_rect(tile);
        assert!((r.width() - 0.6 * tile.width()).abs() < 1e-3);
        assert!(((r.left() - tile.left()) - (tile.right() - r.right())).abs() < 1e-3);
        assert_eq!(r.height(), 3.0);
        assert!((0.0..=3.0).contains(&(tile.bottom() - r.bottom())));
    }

    /// REQ-UX-006, 077 (DEF-DETAIL-RIGHTCOL-NF fix AC 5): whole minutes rounded down, as the web UI.
    #[test]
    fn minutes_text_rounds_down() {
        assert_eq!(minutes_text(1422, 1422), "23 分鐘/23 分鐘");
        assert_eq!(minutes_text(1170, 3540), "19 分鐘/59 分鐘");
        assert_eq!(minutes_text(29, 89), "0 分鐘/1 分鐘");
        assert_eq!(minutes_text(509, 1422), "8 分鐘/23 分鐘");
    }

    /// REQ-UX-004, 006: the text of the open card.
    #[test]
    fn card_texts() {
        use crate::catalog::CurrentEp;
        assert_eq!(minutes_text(1140, 3540), "19 分鐘/59 分鐘");
        assert_eq!(minutes_text(1620, 3840), "27 分鐘/64 分鐘");
        assert_eq!(minutes_text(29, 89), "0 分鐘/1 分鐘");
        let ep = |season, number, title: &str| CurrentEp { id: "1".into(), season, number, title: title.into(), runtime_s: None, bookmark_s: None };
        assert_eq!(episode_text(&ep(Some(2), Some(4), "集名")), "第 2 季第 4 集：集名");
        assert_eq!(episode_text(&ep(Some(2), None, "集名")), "第 2 季：集名");
        assert_eq!(episode_text(&ep(None, None, "集名")), "集名");
        assert_eq!(episode_text(&ep(Some(1), Some(3), "")), "第 1 季第 3 集");
        assert_eq!(facts_text(ServiceId::Netflix, Kind::Movie, Some(5400)), "電影　1 小時 30 分鐘");
        assert_eq!(facts_text(ServiceId::Netflix, Kind::Movie, Some(2700)), "電影　45 分鐘");
        assert_eq!(facts_text(ServiceId::Netflix, Kind::Movie, None), "電影");
        assert_eq!(facts_text(ServiceId::Netflix, Kind::Show, Some(10)), "節目");
    }

    /// DEF-HOVERCARD-META (REQ-UX-004 (4)): rating, "N 季" or the length, up to 3 genres; an
    /// item without data is left out; without the details (being read, failed) the text of before.
    #[test]
    fn card_line_parts() {
        let meta = |kind, maturity: Option<&str>, seasons: Option<&str>, runtime_s, genres: &[&str]| CardMeta { kind, maturity: maturity.map(str::to_string), seasons: seasons.map(str::to_string), runtime_s, hd: false, genres: genres.iter().map(|g| g.to_string()).collect(), thumb: None };
        let line = |kind, runtime_s, m: Option<&CardMeta>| card_line_text(&card_line(ServiceId::Netflix, kind, runtime_s, m));
        // Full data: kind, rating, seasons on line 1; the genres on line 2.
        let show = meta(Kind::Show, Some("13+"), Some("2 季"), None, &["劇情", "冒險"]);
        assert_eq!(card_line(ServiceId::Netflix, Kind::Show, None, Some(&show)), CardLine { kind: "節目".into(), rating: Some("13+".into()), facts: "2 季".into(), hd: false, genres: "劇情・冒險".into() });
        let movie = meta(Kind::Movie, Some("16+"), None, Some(5400), &["動作", "懸疑", "科幻", "家庭"]);
        assert_eq!(line(Kind::Movie, Some(5400), Some(&movie)), "電影　[16+]　1 小時 30 分鐘");
        assert_eq!(card_line(ServiceId::Netflix, Kind::Movie, Some(5400), Some(&movie)).genres, "動作・懸疑・科幻", "3 genres at most");
        // The seasons text as the service gives it; the quality mark.
        let mini = CardMeta { hd: true, ..meta(Kind::Show, Some("16+"), Some("迷你影集"), None, &[]) };
        assert_eq!(line(Kind::Show, None, Some(&mini)), "節目　[16+]　迷你影集　[高畫質]");
        // Being read or failed: the text of before.
        assert_eq!(card_line(ServiceId::Netflix, Kind::Show, None, None), CardLine { kind: "節目".into(), ..Default::default() });
        assert_eq!(line(Kind::Movie, Some(2700), None), "電影　45 分鐘");
        // Missing items are left out.
        assert_eq!(line(Kind::Show, None, Some(&meta(Kind::Show, None, Some("3 季"), None, &[]))), "節目　3 季");
        let g = card_line(ServiceId::Netflix, Kind::Show, None, Some(&meta(Kind::Show, Some(" "), Some(" "), None, &["", "動畫"])));
        assert_eq!((card_line_text(&g).as_str(), g.genres.as_str()), ("節目", "動畫"));
        assert_eq!(line(Kind::Movie, Some(2700), Some(&meta(Kind::Movie, Some("普遍級"), None, None, &[]))), "電影　[普遍級]　45 分鐘", "the length of the home data");
        // Nothing at all: the text of before.
        assert_eq!(line(Kind::Show, None, Some(&meta(Kind::Show, None, None, None, &[]))), "節目");
        // The kind of the details wins (DEF-DSN-SHOWKIND): a card that says movie for a show.
        assert_eq!(line(Kind::Movie, Some(60), Some(&meta(Kind::Show, None, Some("4 季"), None, &[]))), "節目　4 季");
        // A modal without `__typename`: the kind of the card.
        assert_eq!(line(Kind::Show, None, Some(&meta(Kind::Unknown, None, Some("2 季"), None, &[]))), "節目　2 季");
    }

    /// UX-KIND-LABEL-NF: a Netflix show says "節目", a Netflix movie "電影", a Disney+ show "影集".
    #[test]
    fn kind_word_per_service() {
        let show = CardMeta { kind: Kind::Show, maturity: None, seasons: Some("2 季".into()), runtime_s: None, hd: false, genres: vec![], thumb: None };
        assert_eq!(card_line_text(&card_line(ServiceId::Netflix, Kind::Show, None, Some(&show))), "節目　2 季");
        assert_eq!(card_line_text(&card_line(ServiceId::Netflix, Kind::Movie, Some(5400), None)), "電影　1 小時 30 分鐘");
        assert_eq!(card_line_text(&card_line(ServiceId::Disney, Kind::Show, None, Some(&show))), "影集　2 季");
        assert_eq!(card_line_text(&card_line(ServiceId::Disney, Kind::Show, None, None)), "影集");
    }

    /// UX-HOVERCARD-NF: a `DetailModal` entity gives the rating, the seasons text or the length,
    /// the quality mark and the genres (`moodTags` as `traits`, in answer order).
    #[test]
    fn card_meta_from_modal() {
        let m = |e: serde_json::Value, traits: &[&str]| crate::catalog::DetailModal { entity: e, traits: traits.iter().map(|t| t.to_string()).collect(), ..Default::default() };
        let show = CardMeta::from_modal(&m(serde_json::json!({"__typename": "Show", "contentAdvisory": {"certificationValue": "16+"}, "numSeasonsLabel": "2 季", "playbackBadges": ["AUDIO_5_1", "HD"]}), &["懸疑", "刺激", "黑暗", "多的"]));
        assert_eq!(card_line(ServiceId::Netflix, Kind::Show, None, Some(&show)), CardLine { kind: "節目".into(), rating: Some("16+".into()), facts: "2 季".into(), hd: true, genres: "懸疑・刺激・黑暗".into() });
        let movie = CardMeta::from_modal(&m(serde_json::json!({"__typename": "Movie", "displayRuntimeSec": 5400}), &[]));
        assert_eq!(card_line_text(&card_line(ServiceId::Netflix, Kind::Movie, None, Some(&movie))), "電影　1 小時 30 分鐘");
        let none = CardMeta::from_modal(&m(serde_json::json!({}), &[]));
        assert_eq!(card_line(ServiceId::Netflix, Kind::Show, None, Some(&none)), card_line(ServiceId::Netflix, Kind::Show, None, None));
    }

    /// REQ-STY-005: the open card is 1.5 times the tile's width, 16:9 picture, stays in the
    /// page at both ends of a row and at the bottom, and starts at the left edge L for the first
    /// card. Narrow 426×399, wide 428×407 (±2).
    #[test]
    fn card_rects_in_area() {
        for (w, size) in [(1248.0, Vec2::new(426.0, 399.0)), (1440.0, Vec2::new(389.0, 385.0)), (1888.0, Vec2::new(428.0, 407.0))] {
            let area = Rect::from_min_size(Pos2::new(0.0, 80.0), Vec2::new(w, 870.0));
            let (t, n) = card_size(w);
            let l = band_style(w).left;
            let info = card_info_h(w);
            for x in [l, 600.0, l + (n - 1) as f32 * (t.x + 8.0), l + n as f32 * (t.x + 8.0)] {
                for y in [90.0, 400.0, area.bottom() - t.y] {
                    let tile = Rect::from_min_size(Pos2::new(x, y), t);
                    let (img, whole) = card_rects(tile, area, info);
                    assert!((img.width() / tile.width() - CARD_SCALE).abs() < 1e-3);
                    assert!((img.width() / img.height() - 16.0 / 9.0).abs() < 1e-3);
                    assert!(area.contains_rect(whole), "{tile:?} {whole:?}");
                    assert!(whole.left() >= l - 1e-3 && whole.right() <= w - l - 15.0 + 1e-3, "{w}: {whole:?}");
                    assert_eq!(whole.height(), img.height() + info);
                    assert!((whole.width() - size.x).abs() <= 2.0 && (whole.height() - size.y).abs() <= 2.0, "{w}: {whole:?}");
                }
            }
            // The first card: the open card starts at its left edge.
            let (_, whole) = card_rects(Rect::from_min_size(Pos2::new(l, 200.0), t), area, info);
            assert!((whole.left() - l).abs() < 1e-3);
            // Buttons: play 34, the others 38, 8 apart, one centre line.
            let b = card_button_rects(whole, whole.top() + whole.width() * 9.0 / 16.0, true, false);
            assert_eq!(b.iter().map(|(h, _)| *h).collect::<Vec<_>>(), [CardHit::Play, CardHit::MyList, CardHit::Info]);
            assert_eq!((b[0].1.width(), b[1].1.width(), b[2].1.width()), (34.0, 38.0, 38.0));
            assert!((b[1].1.left() - b[0].1.right() - 8.0).abs() < 1e-3);
            assert!((b[0].1.center().y - b[2].1.center().y).abs() < 1e-3);
            assert!(whole.contains_rect(b[2].1));
        }
    }

    // ---- 讚 (UX-RATING-NF) ----

    /// REQ-UX-008: press 讚 on a card, the button says 已按讚 after the reply; press again, it says 讚.
    /// One request each; a press while one is in flight sends nothing; the fake keeps the state
    /// (its card read says so); a failed press leaves the button and shows one line.
    #[test]
    fn thumb_press_and_back() {
        let f = fake();
        let (mut m, t) = ready(&f);
        assert!(f.thumb_supported());
        m.thumbs.supported.insert(ServiceId::Netflix);
        let item = not_listed(&m);
        let key = TitleKey::new(ServiceId::Netflix, item.id.clone());
        let b = m.thumb_button(&key).unwrap();
        assert_eq!((b, b.label()), (ThumbButton { up: false, busy: false }, "讚"));
        m.card_press(ServiceId::Netflix, item.clone(), CardHit::Thumb, t);
        assert!(matches!(m.out.as_slice(), [(Job::Thumb { up: true, .. }, _)]), "{:?}", m.out);
        assert!(m.thumb_button(&key).unwrap().busy);
        m.thumb_press(ServiceId::Netflix, &item, "card", t);
        assert_eq!(m.out.len(), 1);
        assert!(logged(&m, &format!("thumb press id={} via=card: busy", item.id)));
        settle(&mut m, &f, t);
        let b = m.thumb_button(&key).unwrap();
        assert_eq!((b, b.label()), (ThumbButton { up: true, busy: false }, "已按讚"));
        assert!(logged(&m, &format!("thumb done id={} up=true rated=true", item.id)));
        assert!(f.card_modal(&item.id).unwrap().unwrap().thumb_rating.as_deref() == Some("THUMBS_UP"));
        m.card_press(ServiceId::Netflix, item.clone(), CardHit::Thumb, t);
        assert!(matches!(m.out.as_slice(), [(Job::Thumb { up: false, .. }, _)]));
        settle(&mut m, &f, t);
        assert_eq!(m.thumb_button(&key).unwrap().label(), "讚");
        // A failure: the button as before, one line.
        let mut bad = fake();
        bad.fail = vec![crate::browse::FakeFail { op: "thumb".into(), from: std::time::Duration::ZERO, to: std::time::Duration::from_secs(3600) }];
        m.card_press(ServiceId::Netflix, item.clone(), CardHit::Thumb, t);
        settle(&mut m, &bad, t);
        assert_eq!(m.thumb_button(&key).unwrap(), ThumbButton { up: false, busy: false });
        assert!(m.notice.as_ref().is_some_and(|(s, _)| s.starts_with("讚沒有更新")), "{:?}", m.notice);
        // The rating a read says is kept, not while a change is in flight.
        m.thumb_seen(&key, Some(true));
        assert!(m.thumb_button(&key).unwrap().up);
        m.thumbs.busy.insert(key.clone(), t);
        m.thumb_seen(&key, Some(false));
        assert!(m.thumb_button(&key).unwrap().up);
    }

    /// UX-RATING-NF: no 讚 button for a service without a rating (Disney+).
    #[test]
    fn thumb_not_for_disney() {
        let ds = FakeSource::load_disney(&fixtures()).unwrap().unwrap();
        assert!(!ds.thumb_supported());
        assert_eq!(ds.set_thumb("1", true), Err(crate::catalog::CatalogError::Api(crate::service::THUMB_UNSUPPORTED.into())));
        let m = Model::new(&[ServiceId::Disney], Instant::now());
        assert!(m.thumb_button(&TitleKey::new(ServiceId::Disney, String::from("1"))).is_none());
        assert_eq!(card_buttons(true, true), [CardHit::Play, CardHit::MyList, CardHit::Thumb, CardHit::Info]);
        assert_eq!(card_buttons(false, false), [CardHit::Play, CardHit::Info]);
    }

    // ---- my list (UX-MYLIST) ----

    /// The ids of the first `queue` row of the Netflix rows of the shown tab, or None.
    fn list_ids(m: &Model) -> Option<Vec<String>> {
        m.home.rows.iter().find(|r| r.service == ServiceId::Netflix && r.row.context == LIST_CONTEXT).map(|r| r.row.items.iter().map(|t| t.id.clone()).collect())
    }

    /// The ids of the `queue` row of a new home of `f`, or None.
    fn fake_list(f: &FakeSource) -> Option<Vec<String>> {
        let h = f.home(crate::browse::HOME_ROWS, PER_ROW).unwrap();
        h.rows.iter().find(|r| r.context == LIST_CONTEXT).map(|r| r.items.iter().map(|t| t.id.clone()).collect())
    }

    /// A title of the rows of `m` that is not in its 我的清單 row.
    fn not_listed(m: &Model) -> TitleRef {
        let list = list_ids(m).unwrap_or_default();
        m.home.rows.iter().flat_map(|r| &r.row.items).find(|t| !list.contains(&t.id)).unwrap().clone()
    }

    fn title(m: &Model, context: &str, col: usize) -> TitleRef {
        m.home.rows.iter().find(|r| r.row.context == context).unwrap().row.items[col].clone()
    }

    fn with_list(src: &FakeSource) -> (Model, Instant) {
        let (mut m, t) = ready(src);
        assert!(src.list_supported());
        m.lists.supported.insert(ServiceId::Netflix);
        (m, t)
    }

    /// REQ-UX-007: add a title, it is at the front of the 我的清單 row and the button says 移除;
    /// remove it, it is gone and the button says 加入我的清單. One request each, the fake's
    /// list (its next home) changes the same way. The focus stays on its title.
    #[test]
    fn list_add_and_remove() {
        let f = fake();
        let (mut m, t) = with_list(&f);
        let item = not_listed(&m);
        let key = TitleKey::new(ServiceId::Netflix, item.id.clone());
        let before = list_ids(&m).unwrap();
        assert!(!before.contains(&item.id));
        let b = m.list_button(&key).unwrap();
        assert_eq!((b, b.label(), b.name()), (ListButton { in_list: false, busy: false }, LIST_ADD, "add"));
        let qi = m.home.rows.iter().position(|r| r.row.context == LIST_CONTEXT).unwrap();
        let len = m.home.rows[qi].row.length;
        m.home.rows[qi].col = 2;
        let focused = m.home.rows[qi].row.items[2].id.clone();
        m.card_press(ServiceId::Netflix, item.clone(), CardHit::MyList, t);
        assert!(matches!(m.out.as_slice(), [(Job::List { add: true, .. }, _)]), "{:?}", m.out);
        assert!(m.list_button(&key).unwrap().busy);
        // A second press before the reply sends nothing.
        m.list_press(ServiceId::Netflix, &item, "card", t);
        assert_eq!(m.out.len(), 1);
        assert!(logged(&m, &format!("list press id={} via=card: busy", item.id)));
        settle(&mut m, &f, t);
        let after = list_ids(&m).unwrap();
        assert_eq!(after[0], item.id);
        assert_eq!(&after[1..], &before[..]);
        let r = &m.home.rows[qi];
        assert_eq!((r.row.length, &r.row.items[r.col].id), (len + 1, &focused));
        assert_eq!(m.list_button(&key).unwrap(), ListButton { in_list: true, busy: false });
        assert_eq!(m.list_button(&key).unwrap().label(), LIST_REMOVE);
        assert_eq!(fake_list(&f).unwrap()[0], item.id);
        assert!(logged(&m, &format!("list done id={} add=true in_list=true", item.id)));
        assert!(logged(&m, &format!("op=insert row={qi}")));
        // Remove it again.
        m.list_press(ServiceId::Netflix, &item, "details", t);
        assert!(matches!(m.out.as_slice(), [(Job::List { add: false, .. }, _)]));
        settle(&mut m, &f, t);
        assert_eq!(list_ids(&m).unwrap(), before);
        assert_eq!(m.home.rows[qi].row.length, len);
        assert!(!m.list_button(&key).unwrap().in_list);
        assert!(!fake_list(&f).unwrap().contains(&item.id));
        assert!(m.notice.is_none());
    }

    /// REQ-UX-007: a profile whose home has no 我的清單 row (the kids profile of the fixture):
    /// the first add brings the row, after the last row; removing the last title takes it out
    /// again, and the next add brings it back at the same place. The fake's home does the same.
    #[test]
    fn list_row_comes_and_goes() {
        let f = fake();
        f.switch_profile("FAKEPRF-K3", None).unwrap();
        let (mut m, t) = with_list(&f);
        assert_eq!(list_ids(&m), None);
        assert_eq!(fake_list(&f), None);
        let rows = m.home.rows.len();
        let item = title(&m, "genre", 1);
        m.list_press(ServiceId::Netflix, &item, "details", t);
        settle(&mut m, &f, t);
        assert_eq!(list_ids(&m), Some(vec![item.id.clone()]));
        assert_eq!(m.home.rows.len(), rows + 1);
        let r = m.home.rows.last().unwrap();
        assert_eq!((r.row.name.as_str(), r.row.length, r.next), (NavPage::My.label(), 1, None));
        assert_eq!(fake_list(&f), Some(vec![item.id.clone()]));
        let fh = f.home(crate::browse::HOME_ROWS, PER_ROW).unwrap();
        assert_eq!((fh.rows.len(), fh.rows.last().unwrap().rank), (rows + 1, r.row.rank));
        // The other rows keep their ids (the fake gives the new row the next index).
        let fr = f.row_op(&fh.rows[0], 0, crate::browse::HOME_ROWS, PER_ROW).unwrap();
        assert!(matches!(fr, crate::catalog::RowOutcome::Page(p) if p.items[0].id == fh.rows[0].items[0].id));
        m.home.focus = rows;
        m.list_press(ServiceId::Netflix, &item, "card", t);
        settle(&mut m, &f, t);
        assert_eq!(list_ids(&m), None);
        assert_eq!(m.home.rows.len(), rows);
        assert_eq!(m.home.focus, rows - 1);
        assert_eq!(fake_list(&f), None);
        assert!(logged(&m, "op=drop"));
        m.list_press(ServiceId::Netflix, &item, "card", t);
        settle(&mut m, &f, t);
        assert_eq!(m.home.rows.len(), rows + 1);
        assert_eq!(m.home.rows.last().unwrap().row.context, LIST_CONTEXT);
    }

    /// A failed change (fail window `list`): the button as before, one line at the bottom, a
    /// press takes again.
    #[test]
    fn list_failure_keeps_button() {
        let mut f = fake();
        f.fail = vec![crate::browse::FakeFail { op: "list".into(), from: std::time::Duration::ZERO, to: std::time::Duration::from_secs(3600) }];
        let (mut m, t) = with_list(&f);
        let item = not_listed(&m);
        let key = TitleKey::new(ServiceId::Netflix, item.id.clone());
        let before = list_ids(&m);
        m.list_press(ServiceId::Netflix, &item, "card", t);
        settle(&mut m, &f, t);
        assert_eq!(list_ids(&m), before);
        assert_eq!(m.list_button(&key).unwrap(), ListButton { in_list: false, busy: false });
        let (msg, _) = m.notice.clone().unwrap();
        assert!(msg.starts_with("我的清單沒有更新") && !msg.contains('\n'), "{msg}");
        assert!(logged(&m, &format!("error list id={} add=true", item.id)));
        m.list_press(ServiceId::Netflix, &item, "card", t);
        assert_eq!(m.out.len(), 1);
    }

    /// REQ-UX-007: no my list (the Disney+ fake, the real Netflix and Disney+ catalogs for now):
    /// no button, a press sends nothing.
    #[test]
    fn list_unsupported_no_button() {
        let d = FakeSource::load_disney(&fixtures()).unwrap().unwrap();
        assert!(!d.list_supported());
        assert!(d.set_in_list("1", true).is_err());
        let f = fake();
        let (mut m, t) = ready(&f);
        // The service is not in `lists.supported`: no button.
        let item = not_listed(&m);
        assert_eq!(m.list_button(&TitleKey::new(ServiceId::Netflix, item.id.clone())), None);
        assert_eq!(m.list_button(&TitleKey::new(ServiceId::Disney, item.id.clone())), None);
        m.list_press(ServiceId::Netflix, &item, "card", t);
        assert!(m.out.is_empty());
        assert!(logged(&m, "no my list"));
        assert_eq!(card_buttons(false, false), [CardHit::Play, CardHit::Info]);
        // The real catalogs: the default methods, no request.
        let site = crate::msl::Site {
            esn: String::new(),
            build_identifier: String::new(),
            locale: String::new(),
            ui_version: String::new(),
            browser_version: String::new(),
            os_name: String::new(),
            os_version: String::new(),
            client_version: String::new(),
            auth_url: String::new(),
            api_url: String::new(),
            profile_guid: String::new(),
            ads_plan: false,
            catalog_diag: String::new(),
            pinot: None,
        };
        let cookies = crate::msl::Cookies::new(String::new(), String::new(), None);
        let nf = crate::catalog::Catalog::new(cookies, std::sync::Arc::new(std::sync::RwLock::new(site)));
        struct NoToken;
        impl crate::disney_catalog::AccessToken for NoToken {
            fn access_token(&self) -> Res<String> {
                Err(crate::catalog::CatalogError::Network)
            }
        }
        let ds = crate::disney_catalog::DisneyCatalog::new(HashMap::new(), crate::disney_catalog::Session::default(), Box::new(NoToken));
        // UX-MYLIST-NF: the Netflix catalog has a my list now; Disney+ has none.
        assert!(nf.list_supported());
        assert!(!ds.list_supported());
        assert_eq!(ds.set_in_list("1", true), Err(crate::catalog::CatalogError::Api(crate::service::LIST_UNSUPPORTED.into())));
    }

    /// REQ-UX-051: `Tab` order of the card buttons, both ways, round.
    #[test]
    fn card_tab_order() {
        let all = card_buttons(true, false);
        assert_eq!(all, [CardHit::Play, CardHit::MyList, CardHit::Info]);
        let mut f = None;
        let mut seen = Vec::new();
        for _ in 0..4 {
            f = card_tab(&all, f, false);
            seen.push(f.unwrap());
        }
        assert_eq!(seen, [CardHit::Play, CardHit::MyList, CardHit::Info, CardHit::Play]);
        assert_eq!(card_tab(&all, None, true), Some(CardHit::Info));
        assert_eq!(card_tab(&all, Some(CardHit::Play), true), Some(CardHit::Info));
        assert_eq!(card_tab(&card_buttons(false, false), Some(CardHit::Play), false), Some(CardHit::Info));
        assert_eq!(card_tab(&[], None, false), None);
    }

    /// UX-CARD-ART (REQ-UX-063): Netflix with a picture shows no title on the card; the other
    /// services show the logo, else the text; no picture: logo or text. Never a logo and text.
    #[test]
    fn card_title_rules() {
        use CardTitle::{Logo, None as No, Text};
        assert_eq!(card_title(ServiceId::Netflix, true, false), No);
        assert_eq!(card_title(ServiceId::Netflix, true, true), No, "Netflix ignores a logo");
        assert_eq!(card_title(ServiceId::Netflix, false, false), Text);
        assert_eq!(card_title(ServiceId::Disney, true, true), Logo);
        assert_eq!(card_title(ServiceId::Disney, true, false), Text);
        assert_eq!(card_title(ServiceId::Disney, false, true), Logo);
        assert_eq!(card_title(ServiceId::Disney, false, false), Text);
    }

    /// The logo keeps its aspect ratio, stays in the card, is left aligned in the lower part and
    /// sits above the progress bar when there is one.
    #[test]
    fn logo_rect_in_card() {
        let card = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(320.0, 180.0));
        for (w, h) in [(600.0, 160.0), (200.0, 200.0), (100.0, 400.0)] {
            let r = logo_rect(card, w, h, None);
            assert!(card.contains_rect(r), "{r:?}");
            assert!(((r.width() / r.height()) / (w / h) - 1.0).abs() < 1e-4, "{r:?}");
            assert!(r.width() <= card.width() * LOGO_W + 0.01 && r.height() <= card.height() * LOGO_H + 0.01);
            assert!((card.bottom() - r.bottom() - card.height() * LOGO_PAD).abs() < 0.01);
            assert!(r.left() < card.center().x);
        }
        let bar = progress_rect(card);
        let r = logo_rect(card, 600.0, 160.0, Some(bar.top()));
        assert!(r.bottom() < bar.top() && card.contains_rect(r), "{r:?} {bar:?}");
    }
}
