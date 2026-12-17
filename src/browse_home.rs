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
//! - Neutral colours and text only (REQ-UX-050).

use crate::browse::{Dir, Load, Model, PageKind};
use crate::catalog::{Billboard, Kind};
use crate::service::{NavPage, ServiceId, TitleKey};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::collections::BTreeMap;
use std::time::Instant;

/// Height of the billboard on the home page.
pub const BILLBOARD_H: f32 = 320.0;
/// Rows with rank numbers show them on the first this many items (REQ-UX-005).
pub const RANK_MAX: usize = 10;
/// Message of the 我的清單 item until UX-MYLIST.
pub const MYLIST_LATER: &str = "我的清單：之後的版本提供";

// Neutral colours, the same values as in `browse.rs` (REQ-BRW-072).
const ACCENT: Color32 = Color32::from_gray(225);
const BAR_BG: Color32 = Color32::from_gray(30);
const DIM: Color32 = Color32::from_gray(160);
const MARGIN: f32 = 32.0;

/// An item of the top bar, left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Home,
    /// A top bar page (UX-NAV-BAR). `NavPage::My` is the 我的清單 item (UX-NAV-BAR2).
    Page(NavPage),
    /// 我的清單 while no service has `NavPage::My`: dimmed, "之後的版本提供".
    MyList,
    Search,
    Profile,
    /// The 瀏覽 menu: the items that do not fit (UX-NAV-BAR2, `bar_layout`).
    Browse,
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
            Nav::Search => "搜尋 /",
            Nav::Profile => "設定檔 P",
            Nav::Browse => "瀏覽",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Nav::Home => "home",
            Nav::Page(k) => k.name(),
            Nav::MyList => "mylist",
            Nav::Search => "search",
            Nav::Profile => "profile",
            Nav::Browse => "browse",
        }
    }

    /// The width of the item in the bar.
    pub fn width(self) -> f32 {
        match self {
            Nav::Home => 72.0,
            Nav::Page(k) => (k.label().chars().count() as f32 * 18.0 + 24.0).max(72.0),
            Nav::MyList => 104.0,
            Nav::Search => 88.0,
            Nav::Profile => 108.0,
            Nav::Browse => 88.0,
        }
    }

    /// Stays in the bar when it is narrow (not in the 瀏覽 menu).
    fn fixed(self) -> bool {
        matches!(self, Nav::Search | Nav::Profile | Nav::Browse)
    }
}

/// Space between two top bar items.
pub const BAR_GAP: f32 = 8.0;
/// Space at the left and the right end of the top bar.
const BAR_PAD: f32 = 16.0;
/// The 返回 button and its gap.
const BACK_W: f32 = 88.0;
/// Height of an item of the 瀏覽 menu.
pub const MENU_ITEM_H: f32 = 36.0;

/// The add button of M6 at the right end of the top bar, with its gap (`add_rect`).
pub const ADD_W: f32 = 164.0;

/// The add button in top bar `r`.
pub fn add_rect(r: Rect) -> Rect {
    Rect::from_min_size(Pos2::new(r.right() - ADD_W, r.top() + 10.0), Vec2::new(ADD_W - BAR_PAD, 32.0))
}

/// The narrowest window (review F1 of #271): 瀏覽, 搜尋 and 設定檔 with the ends, and the wider of
/// the 返回 button and the add button (never both: 返回 is above the home page, the add button
/// on it only).
pub fn bar_min_width() -> f32 {
    row_width(&[Nav::Browse, Nav::Search, Nav::Profile]) + 2.0 * BAR_PAD + BACK_W.max(ADD_W)
}

/// The width for the items of a top bar `width` wide: less the ends, the 返回 button when
/// `back`, and `reserve` at the right (the add button of M6).
pub fn bar_room(width: f32, back: bool, reserve: f32) -> f32 {
    width - 2.0 * BAR_PAD - if back { BACK_W } else { 0.0 } - reserve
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
    Info,
}

impl BbButton {
    pub fn name(self) -> &'static str {
        match self {
            BbButton::Play => "play",
            BbButton::Info => "info",
        }
    }
}

/// Keyboard focus above the rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Nav(Nav),
    Billboard(BbButton),
}

/// The billboard and the focus above the rows (part of `HomeState`).
#[derive(Default)]
pub struct Head {
    /// The billboard of each service that has one.
    pub billboards: BTreeMap<ServiceId, Billboard>,
    /// None: the focus is on the rows.
    pub focus: Option<Focus>,
    /// "播放" of the billboard: play this title once its details page has what a play needs.
    pub play_pending: Option<TitleKey>,
}

impl Head {
    /// The billboard on the page: the one of the first service that has one.
    pub fn shown(&self) -> Option<(ServiceId, &Billboard)> {
        self.billboards.iter().next().map(|(s, b)| (*s, b))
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
        if self.home.head.shown().is_none() && matches!(self.home.head.focus, Some(Focus::Billboard(_))) {
            self.home.head.focus = None;
        }
    }

    /// An arrow key on the home page, for the top bar and the billboard. True: the key was used
    /// here (else it moves the row focus as before).
    pub fn head_key(&mut self, dir: Dir, now: Instant) -> bool {
        if self.nav.menu.is_some() {
            self.menu_key(dir, now);
            return true;
        }
        if self.page() != PageKind::Home {
            return false;
        }
        let bb = self.home.head.shown().is_some();
        let first = |bb: bool| if bb { Some(Focus::Billboard(BbButton::Play)) } else { None };
        let bar = self.bar_layout().shown;
        let next = match (self.home.head.focus, dir) {
            (None, Dir::Up) if self.home.focus == 0 => first(bb).or(Some(Focus::Nav(bar[0]))),
            (None, _) => return false,
            (Some(Focus::Nav(n)), Dir::Left | Dir::Right) => {
                // An item that went into the menu (the window got narrower): from 瀏覽.
                let i = bar.iter().position(|x| *x == n).or_else(|| bar.iter().position(|x| *x == Nav::Browse)).unwrap_or(0);
                let i = if dir == Dir::Left { i.saturating_sub(1) } else { (i + 1).min(bar.len() - 1) };
                Some(Focus::Nav(bar[i]))
            }
            (Some(Focus::Nav(n)), Dir::Up) => Some(Focus::Nav(n)),
            (Some(Focus::Nav(_)), Dir::Down) => first(bb),
            (Some(Focus::Billboard(_)), Dir::Left) => Some(Focus::Billboard(BbButton::Play)),
            (Some(Focus::Billboard(_)), Dir::Right) => Some(Focus::Billboard(BbButton::Info)),
            (Some(Focus::Billboard(_)), Dir::Up) => Some(Focus::Nav(bar[0])),
            (Some(Focus::Billboard(_)), Dir::Down) => None,
        };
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
            None => self.log_focus(now),
        }
        true
    }

    /// A billboard button (click or `Enter`): open the details page of the title; "播放" also
    /// plays it from there (`billboard_play_check`).
    pub fn billboard_press(&mut self, b: BbButton, now: Instant) {
        let Some((service, item)) = self.home.head.shown().map(|(s, bb)| (s, bb.item.clone())) else { return };
        self.log(now, format!("billboard {} id={}", b.name(), item.id));
        self.open_then_play(service, item, b == BbButton::Play, now);
    }

    /// Open the details page of `item`; with `play`, play it from there once the page has what
    /// a play needs (`billboard_play_check`).
    fn open_then_play(&mut self, service: ServiceId, item: crate::catalog::TitleRef, play: bool, now: Instant) {
        let key = TitleKey::new(service, item.id.clone());
        self.open_details(service, item, now);
        if play {
            self.home.head.play_pending = Some(key);
            self.billboard_play_check(now);
        }
    }

    /// A button of the open card (UX-CARD, REQ-UX-004): 播放 and 更多資訊 as the billboard
    /// buttons; 我的清單 shows the message of the top bar item until UX-MYLIST.
    pub fn card_press(&mut self, service: ServiceId, item: crate::catalog::TitleRef, b: CardHit, now: Instant) {
        self.log(now, format!("card {} id={}", b.name(), item.id));
        match b {
            CardHit::MyList => self.notice = Some((MYLIST_LATER.to_string(), now)),
            CardHit::Play => self.open_then_play(service, item, true, now),
            CardHit::Info | CardHit::Open => self.open_then_play(service, item, false, now),
        }
    }

    /// The details page of a billboard "播放" has loaded more: play once the details (and for a
    /// show the episodes of its first season) are there, as `Enter` on the details page would.
    /// A failed load or another page drops the play; the details page stays.
    pub(crate) fn billboard_play_check(&mut self, now: Instant) {
        let Some(want) = self.home.head.play_pending.clone() else { return };
        let state = match self.details.as_ref().filter(|d| d.key == want) {
            None => Err("the details page was left"),
            Some(d) if matches!(d.load, Load::Failed(_)) => Err("details failed"),
            Some(d) if d.item.kind == Kind::Show && matches!(d.seasons_load, Some(Load::Failed(_))) => Err("seasons failed"),
            Some(d) if d.item.kind == Kind::Show && matches!(d.ep_load, Some(Load::Failed(_))) => Err("episodes failed"),
            Some(d) if d.load != Load::Ready => Ok(false),
            Some(d) if d.item.kind == Kind::Show && d.ep_load != Some(Load::Ready) => Ok(false),
            Some(_) => Ok(true),
        };
        match state {
            Ok(false) => {}
            Ok(true) => {
                self.home.head.play_pending = None;
                self.request_play(None, now);
            }
            Err(why) => {
                self.home.head.play_pending = None;
                self.log(now, format!("billboard play dropped id={}: {why}", want.id));
            }
        }
    }

    /// Back to the home page (a top bar item), at its top with the first row focused (also the
    /// keyboard focus).
    pub fn go_home(&mut self, now: Instant) {
        while self.stack.len() > 1 {
            self.back(now);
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
                self.back(now);
            }
            return;
        }
        self.go_home(now);
        self.open_search(now);
    }

    /// The top bar items and the 瀏覽 menu for the last drawn width (UX-NAV-BAR2).
    pub fn bar_layout(&self) -> BarLayout {
        bar_layout(&Nav::items(&self.nav_pages()), self.nav.bar_room.unwrap_or(f32::INFINITY))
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
        let Some(r) = self.home.rows.get_mut(i) else { return };
        let Some(left) = page_left(r.left, vis, r.row.items.len(), right) else { return };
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

/// The top bar item `n` is the page shown.
fn nav_active(n: Nav, v: &BarView) -> bool {
    match (n, v.page) {
        (Nav::Home, PageKind::Home) => v.tab.is_none(),
        (Nav::Page(k), PageKind::Home) => v.tab == Some(k),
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

/// The top bar (REQ-UX-002) in `r`, with the 瀏覽 menu when it is open.
pub fn draw_bar(ui: &mut egui::Ui, r: Rect, v: &BarView) -> Option<BarHit> {
    ui.painter().rect_filled(r, 0.0, BAR_BG);
    let mut hit = None;
    let mut x = r.left() + BAR_PAD;
    if v.back {
        let b = Rect::from_min_size(Pos2::new(x, r.top() + 10.0), Vec2::new(72.0, 32.0));
        if ui.put(b, egui::Button::new("返回")).clicked() {
            hit = Some(BarHit::Back);
        }
        x += BACK_W;
    }
    let mut browse = None;
    for &n in &v.layout.shown {
        let b = Rect::from_min_size(Pos2::new(x, r.top() + 10.0), Vec2::new(n.width(), 32.0));
        x += n.width() + BAR_GAP;
        if n == Nav::Browse {
            browse = Some(b);
        }
        let enabled = match n {
            Nav::MyList => false,
            Nav::Profile => v.profiles,
            _ => true,
        };
        let text = egui::RichText::new(n.label()).color(if enabled { Color32::WHITE } else { DIM });
        let resp = ui.put(b, egui::Button::selectable(nav_active(n, v) || (n == Nav::Browse && v.menu.is_some()), text));
        let resp = if n == Nav::MyList { resp.on_hover_text(MYLIST_LATER) } else { resp };
        if v.focus == Some(n) {
            ui.painter().rect_stroke(b, 4.0, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
        }
        if resp.clicked() && (enabled || n == Nav::MyList) {
            hit = Some(BarHit::Nav(n));
        }
    }
    if let (Some(sel), Some(b)) = (v.menu, browse) {
        let area = Rect::from_min_max(menu_item_rect(b, 0).min, menu_item_rect(b, v.layout.menu.len().saturating_sub(1)).max);
        egui::Area::new(egui::Id::unique("browse-menu")).order(egui::Order::Foreground).fixed_pos(area.min).show(ui.ctx(), |ui| {
            ui.painter().rect_filled(area.expand(4.0), 4.0, BAR_BG);
            for (i, &n) in v.layout.menu.iter().enumerate() {
                let ir = menu_item_rect(b, i);
                let enabled = n != Nav::MyList;
                let text = egui::RichText::new(n.label()).color(if enabled { Color32::WHITE } else { DIM });
                let resp = ui.put(ir, egui::Button::selectable(nav_active(n, v), text));
                if i == sel {
                    ui.painter().rect_stroke(ir.shrink(1.0), 4.0, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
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
    hit
}

/// The billboard in `r` (REQ-UX-001). `tex`: the backdrop texture when it is ready. Returns the
/// button clicked.
pub fn draw_billboard(ui: &mut egui::Ui, clip: Rect, r: Rect, b: &Billboard, tex: Option<egui::TextureId>, focus: Option<BbButton>) -> Option<BbButton> {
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
            p.image(tex, r, uv, Color32::from_gray(170));
        }
        None => {
            p.rect_filled(r, 0.0, Color32::from_gray(40));
        }
    }
    // Dark to the left, so the text stays readable.
    let mid = r.left() + r.width() * 0.6;
    let dark = Color32::from_black_alpha(200);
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
    let g = p.layout(b.item.title.clone(), FontId::proportional(34.0), Color32::WHITE, wrap);
    let mut y = r.top() + 36.0;
    p.galley(Pos2::new(left, y), g.clone(), Color32::WHITE);
    y += g.size().y + 12.0;
    let mut job = egui::text::LayoutJob::simple(b.synopsis.clone(), FontId::proportional(17.0), Color32::WHITE, wrap);
    job.wrap.max_rows = 4;
    let g = ui.fonts_mut(|f| f.layout_job(job));
    p.galley(Pos2::new(left, y), g, Color32::WHITE);

    let by = r.bottom() - 64.0;
    let mut hit = None;
    let mut x = left;
    for (btn, label, w) in [(BbButton::Play, "播放", 120.0), (BbButton::Info, "更多資訊", 140.0)] {
        let br = Rect::from_min_size(Pos2::new(x, by), Vec2::new(w, 40.0));
        if ui.put(br, egui::Button::new(egui::RichText::new(label).size(18.0))).clicked() {
            hit = Some(btn);
        }
        if focus == Some(btn) {
            p.rect_stroke(br, 4.0, Stroke::new(3.0, ACCENT), StrokeKind::Outside);
        }
        x += w + 16.0;
    }
    hit
}

/// The arrows of a row (REQ-UX-003) at both ends of `tiles` (the tile band of the row, as wide
/// as the page), shown while the mouse is on `row`. Returns Some(true) for a click on the right
/// arrow, Some(false) on the left one. Call it after the tiles, so the arrows get the click.
pub fn row_arrows(ui: &mut egui::Ui, row: Rect, tiles: Rect, can_left: bool, can_right: bool, id: egui::Id) -> Option<bool> {
    // Not under the details page (a disabled `ui`).
    if !ui.is_enabled() || !ui.rect_contains_pointer(row) {
        return None;
    }
    let w = MARGIN - 4.0;
    let mut hit = None;
    for (right, can) in [(false, can_left), (true, can_right)] {
        let x = if right { tiles.right() - w } else { tiles.left() };
        let a = Rect::from_min_size(Pos2::new(x, tiles.top()), Vec2::new(w, tiles.height()));
        let p = ui.painter();
        p.rect_filled(a, 4.0, Color32::from_black_alpha(170));
        let c = a.center();
        let (dx, dy) = (if right { 5.0 } else { -5.0 }, 10.0);
        let colour = if can { Color32::WHITE } else { Color32::from_gray(90) };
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
    let g = p.layout_no_wrap(n.to_string(), FontId::proportional(30.0), Color32::WHITE);
    let r = Rect::from_min_size(tile.min + Vec2::new(6.0, 6.0), g.size() + Vec2::new(16.0, 4.0));
    p.rect_filled(r, 4.0, Color32::from_black_alpha(190));
    p.galley(r.center() - g.size() / 2.0, g, Color32::WHITE);
}

// ---------------------------------------------------------------------------------------------
// Cards (UX-CARD, REQ-UX-004, 006, 063)

/// Widest tile of a home row. Tiles get narrower so `PEEK` of the next tile shows at the right
/// end of the row (REQ-UX-063).
pub const TILE_MAX_W: f32 = 240.0;
/// Part of the next tile that shows at the right end of a row (REQ-UX-063: 10 % to 50 %).
pub const PEEK: f32 = 0.3;
/// The mouse stays this long on a tile, then its card opens (REQ-UX-004: about 0.4 s).
pub const CARD_WAIT: std::time::Duration = std::time::Duration::from_millis(400);
/// The card grows to its full size in this time (fully open within 0.8 s of the stop).
pub const CARD_GROW: std::time::Duration = std::time::Duration::from_millis(300);
/// Width of the open card over the width of its tile (REQ-STY-005: about 1.5).
pub const CARD_SCALE: f32 = 1.5;
/// The round buttons of the open card.
const CARD_BTN: f32 = 38.0;
const CARD_PAD: f32 = 12.0;
const CARD_BG: Color32 = Color32::from_gray(24);
const CARD_TEXT: Color32 = Color32::from_gray(188);
/// Track of a progress bar: neutral grey, the watched part `ACCENT` (REQ-UX-006, 050).
pub const TRACK: Color32 = Color32::from_gray(90);

/// Tile size of a home row `room` points wide (from the left edge of its first tile to the right
/// edge of the page) with `gap` between tiles, and the number of fully visible tiles: 16:9, at
/// most `TILE_MAX_W` wide, and `PEEK` of the next tile in view at the right end.
pub fn tile_size(room: f32, gap: f32) -> (Vec2, usize) {
    let n = ((room - PEEK * TILE_MAX_W) / (TILE_MAX_W + gap)).ceil().max(1.0);
    let w = ((room - n * gap) / (n + PEEK)).max(16.0);
    (Vec2::new(w, w * 9.0 / 16.0), n as usize)
}

/// A button of the open card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardHit {
    Play,
    MyList,
    Info,
    /// A click on the card outside the buttons: as a click on the tile (the details page).
    Open,
}

impl CardHit {
    pub fn name(self) -> &'static str {
        match self {
            CardHit::Play => "play",
            CardHit::MyList => "mylist",
            CardHit::Info => "info",
            CardHit::Open => "open",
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
    /// 0 (the tile) to 1 (the full card).
    pub fn grow(&self, now: Instant) -> f32 {
        self.open.map_or(0.0, |o| (now.saturating_duration_since(o).as_secs_f32() / CARD_GROW.as_secs_f32()).clamp(0.0, 1.0))
    }
}

/// What the open card shows under its picture.
pub struct CardView {
    pub tex: Option<egui::TextureId>,
    /// Shown only without a picture (REQ-UX-063: the picture has the title on it).
    pub title: String,
    /// Kind and length, e.g. "電影　1 小時 30 分鐘".
    pub facts: String,
    /// Season, episode and episode title of a show with progress, e.g. "第 2 季第 4 集：集名".
    pub episode: Option<String>,
    /// Watched fraction and "已看/總長" text, e.g. "19 分鐘/59 分鐘".
    pub progress: Option<(f32, String)>,
}

/// "<watched> 分鐘/<total> 分鐘" (REQ-UX-006), whole minutes, rounded.
pub fn minutes_text(watched_s: u32, total_s: u32) -> String {
    let m = |s: u32| (s + 30) / 60;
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

/// Kind and length of a card: "電影　1 小時 30 分鐘", "電影　45 分鐘", "影集".
pub fn facts_text(kind: Kind, runtime_s: Option<u32>) -> String {
    match (kind, runtime_s.filter(|&s| s > 0)) {
        (Kind::Show, _) => "影集".to_string(),
        (_, None) => "電影".to_string(),
        (_, Some(s)) => {
            let m = (s + 30) / 60;
            if m >= 60 { format!("電影　{} 小時 {} 分鐘", m / 60, m % 60) } else { format!("電影　{m} 分鐘") }
        }
    }
}

/// Height of the part of the card under its picture.
pub fn card_info_h(v: &CardView) -> f32 {
    CARD_PAD + CARD_BTN + 10.0 + 22.0 + if v.episode.is_some() { 22.0 } else { 0.0 } + if v.progress.is_some() { 26.0 } else { 0.0 } + CARD_PAD
}

/// The picture and the whole card of the full card for `tile`, inside `area`: `CARD_SCALE` times
/// the tile's width, centred on the tile, moved in so it stays in `area` (REQ-STY-005).
pub fn card_rects(tile: Rect, area: Rect, info_h: f32) -> (Rect, Rect) {
    let w = (tile.width() * CARD_SCALE).min(area.width());
    let h = w * 9.0 / 16.0;
    let x = (tile.center().x - w / 2.0).clamp(area.left(), area.right() - w);
    let y = (tile.center().y - h / 2.0).clamp(area.top(), (area.bottom() - h - info_h).max(area.top()));
    let img = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h));
    (img, Rect::from_min_max(img.min, Pos2::new(img.right(), img.bottom() + info_h)))
}

/// The round button `hit` in `r`: a neutral icon (REQ-UX-050).
fn card_button(ui: &mut egui::Ui, r: Rect, hit: CardHit, id: egui::Id) -> bool {
    let resp = ui.interact(r, id, Sense::click());
    let p = ui.painter();
    let (c, rad) = (r.center(), r.width() / 2.0);
    let ink = if hit == CardHit::Play {
        p.circle_filled(c, rad, if resp.hovered() { ACCENT } else { Color32::WHITE });
        Color32::BLACK
    } else {
        p.circle_filled(c, rad, Color32::from_black_alpha(150));
        p.circle_stroke(c, rad - 1.0, Stroke::new(2.0, if resp.hovered() { Color32::WHITE } else { Color32::from_gray(140) }));
        Color32::WHITE
    };
    let s = Stroke::new(2.0, ink);
    let d = rad * 0.4;
    match hit {
        CardHit::Play => {
            let pts = vec![Pos2::new(c.x - d * 0.7, c.y - d), Pos2::new(c.x + d, c.y), Pos2::new(c.x - d * 0.7, c.y + d)];
            p.add(egui::Shape::convex_polygon(pts, ink, Stroke::NONE));
        }
        CardHit::MyList => {
            p.line_segment([Pos2::new(c.x - d, c.y), Pos2::new(c.x + d, c.y)], s);
            p.line_segment([Pos2::new(c.x, c.y - d), Pos2::new(c.x, c.y + d)], s);
        }
        CardHit::Info | CardHit::Open => {
            p.line_segment([Pos2::new(c.x - d, c.y - d * 0.4), Pos2::new(c.x, c.y + d * 0.5)], s);
            p.line_segment([Pos2::new(c.x, c.y + d * 0.5), Pos2::new(c.x + d, c.y - d * 0.4)], s);
        }
    }
    resp.clicked()
}

/// The card of `h` in `area` on its own layer above the page (REQ-UX-004). While it grows only
/// the picture shows; the full card has the buttons, the facts, the episode line and the
/// progress bar. Returns the whole card's rectangle, the button clicked, and the button
/// rectangles once full (for the `NFVIEW_UI_LAYOUT` line).
pub fn draw_card(ctx: &egui::Context, area: Rect, h: &Hover, v: &CardView, now: Instant) -> (Rect, Option<CardHit>, Vec<(CardHit, Rect)>) {
    let info_h = card_info_h(v);
    let (img, whole) = card_rects(h.tile, area, info_h);
    let t = h.grow(now);
    let lerp = |a: f32, b: f32| a + (b - a) * t;
    let pic = Rect::from_min_max(Pos2::new(lerp(h.tile.left(), img.left()), lerp(h.tile.top(), img.top())), Pos2::new(lerp(h.tile.right(), img.right()), lerp(h.tile.bottom(), img.bottom())));
    let full = t >= 1.0;
    let shown = if full { whole } else { pic };
    let mut hit = None;
    let mut rects = Vec::new();
    egui::Area::new(egui::Id::unique("home-card")).order(egui::Order::Foreground).fixed_pos(shown.min).constrain(false).show(ctx, |ui| {
        ui.set_clip_rect(area);
        ui.allocate_rect(Rect::from_min_size(shown.min, Vec2::ZERO), Sense::hover());
        if full && ui.interact(whole, egui::Id::unique("home-card-body"), Sense::click()).clicked() {
            hit = Some(CardHit::Open);
        }
        let p = ui.painter().clone();
        if full {
            p.rect_filled(whole.expand(1.0), 6.0, Color32::from_black_alpha(160));
            p.rect_filled(whole, 6.0, CARD_BG);
        }
        match v.tex {
            Some(tex) => {
                p.image(tex, pic, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                p.rect_filled(pic, 4.0, Color32::from_gray(70));
                p.text(pic.center(), egui::Align2::CENTER_CENTER, &v.title, FontId::proportional(18.0), Color32::WHITE);
            }
        }
        if !full {
            return;
        }
        let mut x = whole.left() + CARD_PAD;
        let by = img.bottom() + CARD_PAD;
        for b in [CardHit::Play, CardHit::MyList, CardHit::Info] {
            let r = if b == CardHit::Info {
                Rect::from_min_size(Pos2::new(whole.right() - CARD_PAD - CARD_BTN, by), Vec2::splat(CARD_BTN))
            } else {
                let r = Rect::from_min_size(Pos2::new(x, by), Vec2::splat(CARD_BTN));
                x = r.right() + 8.0;
                r
            };
            if card_button(ui, r, b, egui::Id::unique(("home-card-btn", b.name()))) {
                hit = Some(b);
            }
            rects.push((b, r));
        }
        let left = whole.left() + CARD_PAD;
        let width = whole.width() - 2.0 * CARD_PAD;
        let mut y = by + CARD_BTN + 10.0;
        let line = |y: f32, text: &str, colour: Color32| {
            let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), FontId::proportional(16.0), colour);
            job.wrap.max_width = width;
            job.wrap.max_rows = 1;
            let g = ctx.fonts_mut(|f| f.layout_job(job));
            p.galley(Pos2::new(left, y), g, colour);
        };
        line(y, &v.facts, Color32::WHITE);
        y += 22.0;
        if let Some(e) = &v.episode {
            line(y, e, CARD_TEXT);
            y += 22.0;
        }
        if let Some((f, text)) = &v.progress {
            let g = p.layout_no_wrap(text.clone(), FontId::proportional(15.0), CARD_TEXT);
            let track_w = (width - g.size().x - 10.0).max(20.0);
            let track = Rect::from_min_size(Pos2::new(left, y + 8.0), Vec2::new(track_w, 4.0));
            p.rect_filled(track, 2.0, TRACK);
            p.rect_filled(Rect::from_min_size(track.min, Vec2::new(track_w * f.clamp(0.0, 1.0), 4.0)), 2.0, ACCENT);
            p.galley(Pos2::new(track.right() + 10.0, y + 10.0 - g.size().y / 2.0), g, CARD_TEXT);
        }
    });
    (shown, hit, rects)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browse::{run_job, Done, FakeSource, Source, FAKE_HOME_UX, PER_ROW};
    use std::path::{Path, PathBuf};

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
    fn plain_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("browse-home-{name}-{}", std::process::id()));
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
        assert_eq!(all, 792.0);
        // Every item fits: no 瀏覽.
        for room in [f32::INFINITY, 1248.0, all] {
            assert_eq!(bar_layout(&items, room), BarLayout { shown: items.clone(), menu: Vec::new() });
        }
        // One point short: 按照語言瀏覽 goes into the menu, 瀏覽 at its place.
        let l = bar_layout(&items, all - 1.0);
        assert_eq!(names(&l.shown), ["home", "shows", "movies", "new", "my", "browse", "search", "profile"]);
        assert_eq!(names(&l.menu), ["languages"]);
        let l = bar_layout(&items, 668.0);
        assert_eq!(names(&l.menu), ["my", "languages"]);
        assert_eq!(names(&l.shown), ["home", "shows", "movies", "new", "browse", "search", "profile"]);
        // The narrowest: every link in the menu; 瀏覽, 搜尋, 設定檔 in the bar.
        for room in [368.0, 300.0, 100.0] {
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
        assert_eq!(bar_room(1280.0, false, 0.0), 1248.0);
        assert_eq!(bar_room(1280.0, true, 164.0), 1248.0 - 88.0 - 164.0);
    }

    /// Review F1 of #271: at the narrowest window, with 返回 (details page) or with the add button
    /// (home with a removed service), the items stay in their room and off the add button.
    #[test]
    fn bar_min_width_fits() {
        let w = bar_min_width();
        assert_eq!(w, 300.0 + 32.0 + 164.0);
        let bar = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 52.0));
        for (back, add) in [(true, false), (false, true), (false, false)] {
            let room = bar_room(w, back, if add { ADD_W } else { 0.0 });
            let l = bar_layout(&eight(), room);
            let used = row_width(&l.shown);
            assert!(used <= room, "back={back} add={add} used={used} room={room}");
            let left = bar.left() + BAR_PAD + if back { BACK_W } else { 0.0 };
            let right = left + used;
            assert!(right <= bar.right() - BAR_PAD, "back={back}: {right}");
            if add {
                assert!(right < add_rect(bar).left(), "{right} {:?}", add_rect(bar));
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
        m.set_bar_room(668.0, t);
        assert!(logged(&m, "bar room=668 shown=home,shows,movies,new,browse,search,profile menu=my,languages"));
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
        settle(&mut m, &f, t);
        let p = m.play.take().expect("play request");
        assert_eq!((p.id.id.as_str(), p.title.id.as_str()), ("81005", "81005"));
        assert_eq!(m.page(), PageKind::Details, "plays from the details page");
        assert!(logged(&m, "billboard play id=81005"));
        // Esc before the details came: no play later.
        m.back(t);
        m.billboard_press(BbButton::Play, t);
        m.back(t);
        settle(&mut m, &f, t);
        assert_eq!(m.play, None);
        assert!(logged(&m, "billboard play dropped id=81005"));
    }

    #[test]
    fn billboard_play_show_waits_for_episodes() {
        let f = fake();
        let (mut m, t) = ready(&f);
        let show = f.home(5, 5).unwrap().rows.iter().flat_map(|r| r.items.clone()).find(|i| i.kind == Kind::Show).unwrap();
        m.home.head.billboards.insert(ServiceId::Netflix, Billboard { item: show.clone(), synopsis: String::new(), backdrop: None });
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

    /// REQ-UX-063: 16:9 tiles (within 2 %), and the last tile in view shows 10 % to 50 % of
    /// itself, at any window width from the least one up.
    #[test]
    fn tile_size_peek() {
        let gap = 12.0;
        let mut w = bar_min_width();
        while w <= 3000.0 {
            let room = w - MARGIN;
            let (t, n) = tile_size(room, gap);
            assert!(t.x <= TILE_MAX_W + 0.01 && n >= 1, "{w}: {t:?} {n}");
            assert!(((t.x / t.y) / (16.0 / 9.0) - 1.0).abs() < 0.02, "{w}: {t:?}");
            let peek = (room - n as f32 * (t.x + gap)) / t.x;
            assert!((0.1..=0.5).contains(&peek), "{w}: peek {peek}");
            w += 7.0;
        }
        // 1280 wide: 5 full tiles.
        assert_eq!(tile_size(1280.0 - MARGIN, gap).1, 5);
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
        assert_eq!(facts_text(Kind::Movie, Some(5400)), "電影　1 小時 30 分鐘");
        assert_eq!(facts_text(Kind::Movie, Some(2700)), "電影　45 分鐘");
        assert_eq!(facts_text(Kind::Movie, None), "電影");
        assert_eq!(facts_text(Kind::Show, Some(10)), "影集");
    }

    /// REQ-STY-005: the open card is 1.5 times the tile's width, 16:9 picture, and stays in the
    /// page at both ends of a row and at the bottom.
    #[test]
    fn card_rects_in_area() {
        let area = Rect::from_min_size(Pos2::new(0.0, 50.0), Vec2::new(1280.0, 670.0));
        let (t, _) = tile_size(area.width() - MARGIN, 12.0);
        for x in [MARGIN, 600.0, area.right() - t.x * 0.3] {
            for y in [60.0, 400.0, area.bottom() - t.y] {
                let tile = Rect::from_min_size(Pos2::new(x, y), t);
                let (img, whole) = card_rects(tile, area, 130.0);
                assert!((img.width() / tile.width() - CARD_SCALE).abs() < 1e-3);
                assert!((img.width() / img.height() - 16.0 / 9.0).abs() < 1e-3);
                assert!(area.contains_rect(whole), "{tile:?} {whole:?}");
                assert_eq!(whole.height(), img.height() + 130.0);
            }
        }
    }
}
