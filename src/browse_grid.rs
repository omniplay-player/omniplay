//! The 電影 and 影集 pages of Disney+ as grid pages (UX-NAV-DSN-GRID, REQ-UX-090,
//! `docs/design/UX-NAV-DSN-GRID.md`): a tab bar over a grid of cards.
//!
//! - The page is a tab of the home view as every top bar page (`browse_nav`). Its first reply is
//!   `Source::grid` (`Job::Page`, `Reply::PageGrid`): the tabs only. The cards of a tab are
//!   `Source::grid_set` (`Job::GridSet`, one at a time): the first batch when a tab opens, the
//!   next when the grid is scrolled to its end. The state is a `Grid` in `Head::grids`, one for
//!   each service that gave a grid page.
//! - The cards are rows of the home view: the cards of the shown tab cut into lines of `cols`
//!   cards (`GRID_CONTEXT` rows, no title). So focus, arrow keys, hover card, click, `Enter`,
//!   right-click menu and scrolling are those of the home rows, and a details page opened from a
//!   card returns to the same tab and scroll position (the home state is under it).
//! - A tab read before keeps its cards: opening it again sends no request (REQ-UX-090 (8)).
//! - A request that fails leaves the shown tab as it is (REQ-UX-090 (8)): one log line.
//! - Log lines have counts only: no tab name, no title, no cursor.

use crate::browse::{Job, Line, Load, Model, PageKind};
use crate::catalog::{Home, Row, RowId, TitleRef};
use crate::disney_grid::{GridPage, GridSet, GridSetRef};
use crate::service::{NavPage, PageError, ServiceId};
use crate::theme::grid as gt;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::time::Instant;

/// The `context` of a row that is a line of grid cards (no title, `row_h` is `HomeState::grid_h`).
pub const GRID_CONTEXT: &str = "grid";

/// The `context` of a row that is a whole tab (UX-MERGED-PAGES): the merged 電影 and 節目 pages
/// show each tab as one row of cards, with the name of the tab as its title.
pub const GRID_TAB_CONTEXT: &str = "gridtab";

/// One tab of the grid.
#[derive(Debug)]
pub struct TabState {
    pub name: String,
    pub set: GridSetRef,
    /// The cards read so far, in the order of the service.
    pub cards: Vec<TitleRef>,
    /// The first batch was read (also when it has no card).
    pub loaded: bool,
    /// The service has more cards: `pagination.hasMore` and a cursor to ask with.
    pub more: bool,
    /// The `after` of the next request.
    pub next: Option<String>,
    /// The first batch failed in the merged pages: it is not asked for again (REQ-UX-090 (8)).
    pub failed: bool,
}

/// The grid page of one service on a top bar page (`Head::grids`).
#[derive(Debug)]
pub struct Grid {
    /// The name of the page (`visuals.title`).
    pub title: String,
    /// The text of a tab with no card.
    pub empty: String,
    pub tabs: Vec<TabState>,
    /// The tab on the screen.
    pub sel: usize,
    /// The tab asked for that shows when its first batch is there.
    pub pending: Option<usize>,
    /// A `Job::GridSet` is in flight.
    pub busy: bool,
    /// Cards in a line of `Model::home.rows` now. A width change makes new lines.
    pub cols: usize,
    /// How far the tab bar is moved to the left, in points (`draw_tabs` keeps it in range).
    pub tab_x: f32,
    /// The tab bar moves so that the tab on the screen is in view (after a tab change).
    pub reveal: bool,
    /// Number of lines made so far (the `RowId::generation` of the cards).
    pub made: u64,
    /// The rows of the page are made for the merged pages: one row for each tab, and no tab bar.
    pub merged: bool,
    /// The `[ui] merged page` line was written.
    pub logged: bool,
}

impl Grid {
    /// The tab on the screen.
    pub fn shown(&self) -> Option<&TabState> {
        self.tabs.get(self.sel)
    }
}

impl Model {
    /// The reply of `Source::grid` for page `kind` of `service`: the tabs. The first tab is asked
    /// for at once. Runs with the state of the page as `self.home` (`with_tab`).
    pub(crate) fn grid_done(&mut self, service: ServiceId, kind: NavPage, r: Result<GridPage, PageError>, now: Instant) {
        let Some(since) = self.home.sections.iter().find(|s| s.service == service).map(|s| s.since) else { return };
        match r {
            Ok(p) => {
                let tabs: Vec<TabState> = p.tabs.into_iter().map(|t| TabState { name: t.name, set: t.set, cards: Vec::new(), loaded: false, more: false, next: None, failed: false }).collect();
                let n = tabs.len();
                // The merged pages: every tab is a row, read when it comes into view (`grid_check`).
                let merged = self.merged_tab(Some(kind));
                let grid = Grid { title: p.title, empty: p.empty, pending: (n > 0 && !merged).then_some(0), tabs, sel: 0, busy: false, cols: 0, tab_x: 0.0, reveal: false, made: 0, merged, logged: false };
                self.home.head.grids.insert(service, grid);
                if let Some(sec) = self.home.sections.iter_mut().find(|s| s.service == service) {
                    sec.load = Load::Ready;
                }
                self.log(now, format!("page={} ready ms={} service={} grid tabs={n}", kind.name(), now.saturating_duration_since(since).as_millis(), service.name()));
                if merged {
                    self.grid_tab_rows(service);
                } else {
                    self.grid_pump(service, kind);
                }
            }
            Err(e) => self.page_done(service, kind, Err(e), now),
        }
    }

    /// Ask for the first batch of the tab asked for (`Grid::pending`) when no request is in
    /// flight. One request for each grid at a time, so no reply is replaced in the queue.
    fn grid_pump(&mut self, service: ServiceId, kind: NavPage) {
        let Some(g) = self.home.head.grids.get_mut(&service) else { return };
        if g.busy {
            return;
        }
        let Some(t) = g.pending else { return };
        let Some(tab) = g.tabs.get(t).filter(|tab| !tab.loaded) else {
            g.pending = None;
            return;
        };
        g.busy = true;
        let job = Job::GridSet { service, kind, tab: t, set: tab.set.clone(), after: None };
        self.send(job, false);
    }

    /// A tab of the bar (click): show it. A tab read before shows at once, with no request; else
    /// its first batch is asked for, and the tab shows when it is there.
    pub fn grid_select(&mut self, service: ServiceId, tab: usize, now: Instant) {
        let Some(kind) = self.nav.tab else { return };
        let Some(g) = self.home.head.grids.get_mut(&service) else { return };
        let Some(t) = g.tabs.get(tab) else { return };
        if tab == g.sel && g.pending.is_none() {
            return;
        }
        if t.loaded {
            g.pending = None;
            let switched = g.sel != tab;
            g.sel = tab;
            g.reveal = true;
            self.log(now, format!("page={} grid tab={tab} cached", kind.name()));
            self.grid_rebuild(service, switched);
        } else {
            g.pending = Some(tab);
            self.log(now, format!("page={} grid tab={tab} ask", kind.name()));
            self.grid_pump(service, kind);
        }
    }

    /// The reply of `Source::grid_set` for tab `tab`: the cards go to the tab. `after`: the
    /// request had an `after` (the batch is added to the cards). A failure leaves the shown tab
    /// as it is; only a failed first batch of the first tab fails the page. Runs with the state of
    /// the page as `self.home` (`with_tab`).
    pub(crate) fn grid_set_done(&mut self, service: ServiceId, kind: NavPage, tab: usize, after: bool, r: Result<GridSet, PageError>, now: Instant) {
        let Some(g) = self.home.head.grids.get_mut(&service) else { return };
        g.busy = false;
        if tab >= g.tabs.len() {
            return;
        }
        let merged = g.merged;
        match r {
            Ok(set) => {
                let items = set.items.len();
                let t = &mut g.tabs[tab];
                if after {
                    t.cards.extend(set.items);
                } else {
                    t.cards = set.items;
                }
                t.loaded = true;
                t.failed = false;
                // Without a cursor the next batch cannot be asked for.
                t.more = set.more && set.next.is_some();
                t.next = set.next;
                let more = t.more;
                let switched = g.pending == Some(tab) && g.sel != tab;
                if g.pending == Some(tab) {
                    g.pending = None;
                    g.sel = tab;
                    g.reveal = true;
                }
                let show = g.sel == tab;
                if self.ui_layout {
                    self.logs.push(format!("[{}] grid set tab={tab} items={items} more={}", service.name(), u8::from(more)));
                }
                self.log(now, format!("page={} grid set tab={tab} items={items} total={} more={}", kind.name(), self.home.head.grids.get(&service).map_or(0, |g| g.tabs[tab].cards.len()), if more { "yes" } else { "no" }));
                if merged {
                    self.grid_tab_update(service, tab);
                } else if show {
                    self.grid_rebuild(service, switched);
                }
            }
            Err(e) => {
                // The merged pages: a tab that fails shows its note; the others go on.
                let first = !merged && !g.tabs.iter().any(|t| t.loaded);
                if g.pending == Some(tab) {
                    g.pending = None;
                }
                if after {
                    // No retry: the cards read stay, and the grid stops asking.
                    g.tabs[tab].more = false;
                } else if merged {
                    g.tabs[tab].failed = true;
                }
                self.log(now, format!("error page={} grid set tab={tab} ({e})", kind.name()));
                // A login that expired: the bar of the section, not an error box
                // (UX-RELOGIN-VISIBLE, REQ-MSV-040 (3)); as `page_done`.
                let expired = matches!(e, PageError::Failed(crate::catalog::CatalogError::NotLoggedIn(_)));
                if expired {
                    self.mark_expired(service, "page", now);
                }
                if first {
                    // Nothing to show: the page fails, with the retry button (`Model::retry`).
                    self.home.head.grids.remove(&service);
                    if let Some(sec) = self.home.sections.iter_mut().find(|s| s.service == service) {
                        sec.load = match &e {
                            _ if expired => Load::Ready,
                            PageError::Failed(e) => Load::Failed(crate::browse::failed_text(e)),
                            PageError::Unsupported => Load::Failed(e.to_string()),
                        };
                    }
                }
            }
        }
        self.grid_pump(service, kind);
    }

    /// Make the lines of cards of the tab on the screen (`Grid::sel`) of `service`: lines of
    /// `home.vis_cols` cards. The focus stays on its card when the same tab is made again (more
    /// cards, a new width); `switched`: the focus goes to the first card, and the page scrolls
    /// back to the tab bar when it is below it.
    fn grid_rebuild(&mut self, service: ServiceId, switched: bool) {
        let cols = self.home.vis_cols.max(1);
        let range = self.rows_of(service);
        let focus_in = self.home.head.focus.is_none() && range.contains(&self.home.focus);
        let Some(g) = self.home.head.grids.get_mut(&service) else { return };
        let Some(tab) = g.tabs.get(g.sel) else { return };
        let focus_card = (focus_in && !switched && g.cols > 0).then(|| (self.home.focus - range.start) * g.cols + self.home.rows[self.home.focus].col);
        g.made += 1;
        let (made, sel) = (g.made, g.sel);
        let rows: Vec<Row> = tab
            .cards
            .chunks(cols)
            .enumerate()
            .map(|(i, c)| Row { rank: i, id: RowId { generation: made, list_id: format!("grid-{sel}-{i}") }, context: GRID_CONTEXT.to_string(), name: String::new(), length: c.len(), items: c.to_vec() })
            .collect();
        g.cols = cols;
        let first = range.is_empty() && !self.home.moved;
        self.set_rows(service, Home { generation: made, rows, billboard: None }, None);
        let range = self.rows_of(service);
        if first {
            // The first lines of the page, the user has not moved: the focus is on the first
            // row, as when the rows of a top bar page come (`page_done`).
            self.home.focus = 0;
            self.scroll_to(0.0);
        }
        if !range.is_empty() && focus_in {
            let card = focus_card.unwrap_or(0);
            let r = (range.start + card / cols).min(range.end - 1);
            self.home.focus = r;
            let last = self.home.rows[r].row.items.len().saturating_sub(1);
            self.home.rows[r].col = (card % cols).min(last);
        }
        self.home.focus = self.home.focus.min(self.home.rows.len().saturating_sub(1));
        if switched && !range.is_empty() {
            // A tab picked (REQ-UX-090): the focus is on the first card of the tab, wherever it
            // was (also on the billboard, the top bar or the service switch).
            self.home.head.focus = None;
            self.home.focus = range.start;
            let r = &mut self.home.rows[range.start];
            r.col = 0;
            r.left = 0;
        }
        if switched {
            // The top of the page section: its title line is the one before the tab bar.
            let si = self.home.sections.iter().position(|s| s.service == service);
            let lay = crate::browse::home_layout(self);
            let top = si.and_then(|si| lay.iter().position(|&(l, _)| l == Line::Tabs(si))).and_then(|i| i.checked_sub(1)).map(|i| lay[i].1);
            if let Some(y) = top.filter(|y| self.home.scroll > *y) {
                self.scroll_to(y);
            }
        }
    }

    /// Every frame of a grid page: make the lines again after a width change, and ask for the
    /// next batch when the rows in view reach the last line (REQ-UX-090 (4)). One request for
    /// each grid at a time; none once `hasMore` is false.
    pub fn grid_check(&mut self, now: Instant) {
        self.switch_sync();
        let Some(kind) = self.nav.tab else { return };
        if self.page() != PageKind::Home || self.home.head.grids.is_empty() {
            return;
        }
        let cols = self.home.vis_cols.max(1);
        let merged = self.merged_pages();
        let services: Vec<ServiceId> = self.home.head.grids.keys().copied().collect();
        for service in services {
            if self.home.head.grids.get(&service).is_some_and(|g| g.merged != merged) {
                self.grid_mode(service, kind, merged);
            }
            if merged {
                self.grid_tabs_check(service, kind, now);
                continue;
            }
            let Some(g) = self.home.head.grids.get(&service) else { continue };
            if g.cols != cols && g.shown().is_some_and(|t| t.loaded) {
                self.grid_rebuild(service, false);
            }
            let Some(g) = self.home.head.grids.get(&service) else { continue };
            let Some(t) = g.shown().filter(|t| t.loaded && t.more && g.pending.is_none() && !g.busy) else { continue };
            let end = self.home.rows.partition_point(|x| x.service <= service);
            let in_view = (self.home.view_h / self.home.grid_h.max(1.0)).ceil() as usize;
            if self.home.top + in_view + 1 < end {
                continue;
            }
            let (tab, set, after) = (g.sel, t.set.clone(), t.next.clone());
            if let Some(g) = self.home.head.grids.get_mut(&service) {
                g.busy = true;
            }
            self.log(now, format!("page={} grid more tab={tab}", kind.name()));
            self.send(Job::GridSet { service, kind, tab, set, after }, false);
        }
    }

    /// The mode changed (`set_view_mode`): make the rows of the grid again, with the cards read so
    /// far. No request for the cards read. The split page shows its selected tab, and asks for it
    /// when it was not read.
    fn grid_mode(&mut self, service: ServiceId, kind: NavPage, merged: bool) {
        let Some(g) = self.home.head.grids.get_mut(&service) else { return };
        g.merged = merged;
        g.logged = false;
        if merged {
            g.cols = 0;
            g.pending = None;
            self.grid_tab_rows(service);
        } else if g.shown().is_some_and(|t| t.loaded) {
            self.grid_rebuild(service, false);
        } else {
            g.pending = (!g.tabs.is_empty()).then_some(g.sel);
            let generation = g.made;
            self.set_rows(service, Home { generation, rows: Vec::new(), billboard: None }, None);
            self.grid_pump(service, kind);
        }
    }

    /// The merged pages: one row for each tab of `service`, with the cards read so far. The focus
    /// goes to the first row of the grid when it was on a row of it.
    fn grid_tab_rows(&mut self, service: ServiceId) {
        let range = self.rows_of(service);
        let focus_in = self.home.head.focus.is_none() && range.contains(&self.home.focus);
        let Some(g) = self.home.head.grids.get_mut(&service) else { return };
        g.made += 1;
        let made = g.made;
        let rows: Vec<Row> = g
            .tabs
            .iter()
            .enumerate()
            .map(|(i, t)| Row { rank: i, id: RowId { generation: made, list_id: format!("gridtab-{i}") }, context: GRID_TAB_CONTEXT.to_string(), name: t.name.clone(), length: t.cards.len(), items: t.cards.clone() })
            .collect();
        let more: Vec<Option<u32>> = g.tabs.iter().map(|t| t.more.then_some(t.cards.len() as u32)).collect();
        self.set_rows(service, Home { generation: made, rows, billboard: None }, None);
        let range = self.rows_of(service);
        for (r, next) in self.home.rows[range.clone()].iter_mut().zip(more) {
            r.next = next;
        }
        if focus_in && !range.is_empty() {
            self.home.focus = range.start;
        }
        self.home.focus = self.home.focus.min(self.home.rows.len().saturating_sub(1));
        self.scroll_to(self.home.scroll);
    }

    /// The merged pages: the cards of tab `tab` changed (a batch came). Its row keeps its place,
    /// its focus and its sideways position: the cards shown stay where they are.
    fn grid_tab_update(&mut self, service: ServiceId, tab: usize) {
        let Some(t) = self.home.head.grids.get(&service).and_then(|g| g.tabs.get(tab)) else { return };
        let (cards, next) = (t.cards.clone(), t.more.then_some(t.cards.len() as u32));
        let ri = self.rows_of(service).start + tab;
        if let Some(r) = self.home.rows.get_mut(ri).filter(|r| r.row.context == GRID_TAB_CONTEXT) {
            r.row.length = cards.len();
            r.row.items = cards;
            r.next = next;
        }
    }

    /// The note of a row that is a tab with no card to show (UX-MERGED-PAGES): not read yet, no
    /// card, or failed.
    pub fn tab_row_note(&self, ri: usize) -> Option<&str> {
        let r = self.home.rows.get(ri).filter(|r| r.row.context == GRID_TAB_CONTEXT && r.row.items.is_empty())?;
        let g = self.home.head.grids.get(&r.service)?;
        let t = g.tabs.get(ri.checked_sub(self.rows_of(r.service).start)?)?;
        Some(if t.failed { "載入失敗" } else if t.loaded { g.empty.as_str() } else { "載入中…" })
    }

    /// Every frame of a merged page: write its log line once, and ask for the first batch of
    /// the first tab that has a row in view and was not read (one request at a time).
    fn grid_tabs_check(&mut self, service: ServiceId, kind: NavPage, now: Instant) {
        if !self.home.head.grids.get(&service).is_some_and(|g| g.merged) {
            return;
        }
        if self.home.head.grids.values().any(|g| !g.logged) && self.home.sections.iter().all(|s| !matches!(s.load, Load::Loading)) {
            let (n, d) = (self.rows_of(ServiceId::Netflix).len(), self.rows_of(ServiceId::Disney).len());
            self.logs.push(format!("[ui] merged page page={} netflix={n} disney={d}", kind.name()));
            for g in self.home.head.grids.values_mut() {
                g.logged = true;
            }
        }
        let Some(g) = self.home.head.grids.get(&service).filter(|g| !g.busy && g.tabs.iter().any(|t| !t.loaded && !t.failed)) else { return };
        let start = self.rows_of(service).start;
        let (s, v) = (self.home.scroll, self.home.view_h);
        let lay = crate::browse::home_layout(self);
        let in_view = |ri: usize| lay.iter().any(|&(l, y)| l == Line::Row(ri) && y + self.row_height(ri) > s && y < s + v);
        let Some(tab) = g.tabs.iter().enumerate().position(|(i, t)| !t.loaded && !t.failed && in_view(start + i)) else { return };
        let set = g.tabs[tab].set.clone();
        if let Some(g) = self.home.head.grids.get_mut(&service) {
            g.busy = true;
        }
        self.log(now, format!("page={} grid tab={tab} ask", kind.name()));
        self.send(Job::GridSet { service, kind, tab, set, after: None }, false);
    }

    /// A row that is a tab moved sideways (`maybe_more`): ask for its next batch with `after`
    /// when fewer than 2 screens of cards are right of the view (REQ-UX-090 (4)).
    pub(crate) fn grid_tab_more(&mut self, ri: usize, now: Instant) {
        let Some(kind) = self.nav.tab else { return };
        let Some(service) = self.home.rows.get(ri).map(|r| r.service) else { return };
        let Some(tab) = ri.checked_sub(self.rows_of(service).start) else { return };
        let (vc, left, len) = (self.home.vis_cols.max(1), self.home.rows[ri].left, self.home.rows[ri].row.items.len());
        let Some(g) = self.home.head.grids.get_mut(&service) else { return };
        let Some(t) = g.tabs.get(tab).filter(|t| t.loaded && t.more) else { return };
        if g.busy || !crate::browse::prefetch(left, vc, len, true, false) {
            return;
        }
        let (set, after) = (t.set.clone(), t.next.clone());
        g.busy = true;
        self.log(now, format!("page={} grid more tab={tab}", kind.name()));
        self.send(Job::GridSet { service, kind, tab, set, after }, false);
    }

    /// The tab bar moved to `x` points (wheel, buttons).
    pub fn grid_tabs_move(&mut self, service: ServiceId, x: f32) {
        if let Some(g) = self.home.head.grids.get_mut(&service) {
            g.tab_x = x;
            g.reveal = false;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The tab bar (UX-NAV-DSN-GRID, `docs/design/UX-NAV-DSN-GRID.md` section 3).

/// What the tab bar did in a frame.
pub struct TabsOut {
    /// The tab clicked.
    pub hit: Option<usize>,
    /// The new place of the bar, when it moved.
    pub x: Option<f32>,
    /// Each tab with the part of it in view (empty: not in view), for the layout log.
    pub rects: Vec<Rect>,
}

/// The tab bar of `g` in `bar` (the line of the bar without its side margins). Tabs that do not
/// fit move sideways: the wheel over the bar, or a button at each end.
pub fn draw_tabs(ui: &mut egui::Ui, bar: Rect, g: &Grid) -> TabsOut {
    use crate::theme::home::{BAR_BG_HOVER, BAR_BG_SELECTED, BAR_TEXT, BAR_TEXT_SELECTED, RADIUS_BAR_ITEM};
    let font = FontId::proportional(gt::FONT_TAB);
    let widths: Vec<f32> = g.tabs.iter().map(|t| ui.fonts_mut(|f| f.layout_no_wrap(t.name.clone(), font.clone(), Color32::WHITE).size().x) + 2.0 * gt::TAB_PAD_X).collect();
    let total: f32 = widths.iter().sum::<f32>() + gt::TAB_GAP * widths.len().saturating_sub(1) as f32;
    let overflow = total > bar.width();
    let inner = if overflow { Rect::from_min_max(Pos2::new(bar.left() + gt::ARROW_W, bar.top()), Pos2::new(bar.right() - gt::ARROW_W, bar.bottom())) } else { bar };
    let max_x = (total - inner.width()).max(0.0);
    let mut x = g.tab_x.clamp(0.0, max_x);
    let starts: Vec<f32> = widths.iter().scan(0.0, |at, w| {
        let s = *at;
        *at += w + gt::TAB_GAP;
        Some(s)
    }).collect();
    if g.reveal && let (Some(s), Some(w)) = (starts.get(g.sel), widths.get(g.sel)) {
        if *s < x {
            x = *s;
        } else if s + w > x + inner.width() {
            x = s + w - inner.width();
        }
        x = x.clamp(0.0, max_x);
    }
    let mut out = TabsOut { hit: None, x: None, rects: Vec::new() };
    // The wheel over the bar moves it sideways.
    if overflow && ui.rect_contains_pointer(bar) {
        let dx = ui.input(|i| i.smooth_scroll_delta.x);
        if dx != 0.0 {
            x = (x - dx).clamp(0.0, max_x);
        }
    }
    let top = bar.top() + (gt::TABS_H - gt::TAB_H - 12.0).max(0.0) / 2.0;
    let painter = ui.painter_at(inner);
    for (i, t) in g.tabs.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(inner.left() + starts[i] - x, top), Vec2::new(widths[i], gt::TAB_H));
        let vis = r.intersect(inner);
        if vis.width() <= 0.0 || vis.height() <= 0.0 {
            out.rects.push(Rect::NOTHING);
            continue;
        }
        out.rects.push(vis);
        let resp = ui.interact(vis, egui::Id::unique(("grid-tab", i)), Sense::click());
        let selected = i == g.sel;
        if selected {
            painter.rect_filled(r, RADIUS_BAR_ITEM, BAR_BG_SELECTED);
            painter.rect_stroke(r, RADIUS_BAR_ITEM, Stroke::new(1.0, BAR_TEXT_SELECTED), StrokeKind::Inside);
        } else if resp.hovered() || g.pending == Some(i) {
            painter.rect_filled(r, RADIUS_BAR_ITEM, BAR_BG_HOVER);
        }
        painter.text(r.center(), Align2::CENTER_CENTER, &t.name, font.clone(), if selected { BAR_TEXT_SELECTED } else { BAR_TEXT });
        if resp.clicked() {
            out.hit = Some(i);
        }
    }
    if overflow {
        for (left, enabled) in [(true, x > 0.0), (false, x < max_x)] {
            let r = if left { Rect::from_min_size(Pos2::new(bar.left(), top), Vec2::new(gt::ARROW_W, gt::TAB_H)) } else { Rect::from_min_size(Pos2::new(bar.right() - gt::ARROW_W, top), Vec2::new(gt::ARROW_W, gt::TAB_H)) };
            let resp = ui.interact(r, egui::Id::unique(("grid-tab-arrow", left)), Sense::click());
            if enabled && resp.hovered() {
                ui.painter().rect_filled(r, RADIUS_BAR_ITEM, BAR_BG_HOVER);
            }
            // A triangle: the font has no arrow glyph.
            let c = r.center();
            let d = if left { -1.0 } else { 1.0 };
            let col = if enabled { BAR_TEXT_SELECTED } else { crate::theme::home::BAR_TEXT_DISABLED };
            ui.painter().add(egui::Shape::convex_polygon(vec![c + Vec2::new(-4.0 * d, -6.0), c + Vec2::new(-4.0 * d, 6.0), c + Vec2::new(4.0 * d, 0.0)], col, Stroke::NONE));
            if enabled && resp.clicked() {
                x = (x + d * gt::ARROW_STEP).clamp(0.0, max_x);
            }
        }
    }
    if (x - g.tab_x).abs() > f32::EPSILON || g.reveal {
        out.x = Some(x);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browse::{run_job, Done, FakeSource, Sources};
    use crate::service::Source;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::Duration;

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse")
    }

    fn sources() -> Sources {
        let load = |mut f: FakeSource| {
            f.delay = Duration::ZERO;
            f.fail.clear();
            f
        };
        let nf: Arc<dyn Source> = Arc::new(load(FakeSource::load(&fixtures()).unwrap()));
        let ds: Arc<dyn Source> = Arc::new(load(FakeSource::load_disney(&fixtures()).unwrap().unwrap()));
        Sources::from([(ServiceId::Netflix, nf), (ServiceId::Disney, ds)])
    }

    /// Every job in `m.out` is run now; the jobs sent in the replies too. Each job is returned
    /// (a copy of it, for the requests the test counts).
    fn settle(m: &mut Model, srcs: &Sources, now: Instant) -> Vec<Job> {
        let mut seen = Vec::new();
        while !m.out.is_empty() {
            for (job, pgen) in std::mem::take(&mut m.out) {
                seen.push(job.clone());
                let reply = run_job(srcs[&job.service()].as_ref(), &job);
                m.apply(Done { job, pgen, reply }, now);
            }
        }
        seen
    }

    fn open(kind: NavPage) -> (Model, Sources, Instant) {
        let srcs = sources();
        let t = Instant::now();
        let services: Vec<ServiceId> = srcs.keys().copied().collect();
        let mut m = Model::new(&services, t);
        for (s, src) in &srcs {
            m.set_pages(*s, src.pages());
        }
        settle(&mut m, &srcs, t);
        m.open_page(kind, t);
        // The page of 2 services shows one (UX-NAV-SVC-SWITCH): the grid is the one of Disney+.
        m.switch_to(ServiceId::Disney, t);
        settle(&mut m, &srcs, t);
        (m, srcs, t)
    }

    fn grid(m: &Model) -> &Grid {
        &m.home.head.grids[&ServiceId::Disney]
    }

    /// The cards of the Disney+ lines on the page.
    fn cards(m: &Model) -> usize {
        m.home.rows[m.rows_of(ServiceId::Disney)].iter().map(|r| r.row.items.len()).sum()
    }

    fn sets(jobs: &[Job]) -> Vec<(usize, bool)> {
        jobs.iter().filter_map(|j| if let Job::GridSet { tab, after, .. } = j { Some((*tab, after.is_some())) } else { None }).collect()
    }

    /// UX-RELOGIN-VISIBLE (REQ-MSV-040 (3)): the first batch of a grid page says "not logged in":
    /// the section is expired in every tab, with no `Load::Failed` (no error box), no screen,
    /// no request, one log line; a later reply of the same kind adds no line.
    #[test]
    fn grid_set_not_logged_in_is_the_expired_bar() {
        let srcs = sources();
        let t = Instant::now();
        let services: Vec<ServiceId> = srcs.keys().copied().collect();
        let mut m = Model::new(&services, t);
        for (s, src) in &srcs {
            m.set_pages(*s, src.pages());
        }
        settle(&mut m, &srcs, t);
        m.open_page(NavPage::Movies, t);
        m.switch_to(ServiceId::Disney, t);
        let nli = || crate::browse::Reply::GridSet(Err(PageError::Failed(crate::catalog::CatalogError::NotLoggedIn("disney"))));
        let mut grid_sets = Vec::new();
        while !m.out.is_empty() {
            for (job, pgen) in std::mem::take(&mut m.out) {
                if matches!(job, Job::GridSet { .. }) {
                    grid_sets.push(job.clone());
                    m.apply(Done { job, pgen, reply: nli() }, t);
                } else {
                    let reply = run_job(srcs[&job.service()].as_ref(), &job);
                    m.apply(Done { job, pgen, reply }, t);
                }
            }
        }
        assert_eq!(grid_sets.len(), 1, "{grid_sets:?}");
        let sec = m.home.sections.iter().find(|s| s.service == ServiceId::Disney).unwrap();
        assert_eq!((sec.load.clone(), sec.expired.is_some()), (Load::Ready, true));
        assert!(!m.failed(), "no error box, no retry");
        assert!(m.relogin.is_none() && m.out.is_empty(), "{:?}", m.out);
        assert!(m.home_tab().sections.iter().any(|s| s.service == ServiceId::Disney && s.expired.is_some()));
        let n = m.logs.iter().filter(|l| l.contains("login expired service=disney part=page")).count();
        assert_eq!(n, 1, "{:?}", m.logs);
    }

    /// REQ-UX-090 (1): 3 tabs, the first one selected with its 31 cards, in lines of `vis_cols`.
    #[test]
    fn open_shows_tabs_and_first_tab() {
        let (m, _, _) = open(NavPage::Movies);
        let g = grid(&m);
        assert_eq!(g.tabs.len(), 3);
        assert_eq!((g.sel, g.pending, g.busy), (0, None, false));
        assert_eq!(cards(&m), 31);
        let lines = m.rows_of(ServiceId::Disney);
        assert_eq!(lines.len(), 31usize.div_ceil(m.home.vis_cols));
        assert!(m.home.rows[lines].iter().all(|r| r.row.context == GRID_CONTEXT && r.row.name.is_empty()));
        assert!(!g.tabs[0].more, "31 cards, hasMore is false");
        assert!(!m.home.head.feeds.contains_key(&ServiceId::Disney), "a grid page is not a genre feed page");
    }

    /// REQ-UX-090 (2), (3), (6): a click on a tab not read sends one request; the page shows its
    /// first 48 cards. Back on the first tab: its cards, no request.
    #[test]
    fn tab_click_asks_once_and_a_read_tab_asks_never() {
        let (mut m, srcs, t) = open(NavPage::Movies);
        m.grid_select(ServiceId::Disney, 1, t);
        assert_eq!(grid(&m).sel, 0, "the tab shows when its cards are there");
        let jobs = settle(&mut m, &srcs, t);
        assert_eq!(sets(&jobs), [(1, false)]);
        assert_eq!((grid(&m).sel, cards(&m)), (1, 48));
        m.grid_select(ServiceId::Disney, 0, t);
        assert!(m.out.is_empty(), "a tab read before sends no request");
        assert_eq!((grid(&m).sel, cards(&m)), (0, 31));
        m.grid_select(ServiceId::Disney, 1, t);
        assert!(m.out.is_empty());
        assert_eq!(cards(&m), 48, "the cards of the tab are kept");
    }

    /// REQ-UX-090 (3), (4): the second tab has 100 cards in 3 batches: the end of the grid asks
    /// with `after` twice, and then no more. 48, 96, 100.
    #[test]
    fn scroll_to_end_asks_with_after_until_has_more_is_false() {
        let (mut m, srcs, t) = open(NavPage::Movies);
        m.grid_select(ServiceId::Disney, 1, t);
        settle(&mut m, &srcs, t);
        let mut counts = vec![cards(&m)];
        let mut asked = Vec::new();
        for _ in 0..4 {
            // The view is at the last line.
            let end = m.home.rows.len();
            m.home.top = end.saturating_sub(1);
            m.grid_check(t);
            asked.extend(sets(&settle(&mut m, &srcs, t)));
            if counts.last() != Some(&cards(&m)) {
                counts.push(cards(&m));
            }
        }
        assert_eq!(counts, [48, 96, 100]);
        assert_eq!(asked, [(1, true), (1, true)], "two requests with after, none after hasMore is false");
        assert!(!grid(&m).tabs[1].more);
    }

    /// REQ-UX-090 (4): the end of the grid is not reached: no request.
    #[test]
    fn no_request_while_the_end_is_far() {
        let (mut m, srcs, t) = open(NavPage::Movies);
        m.grid_select(ServiceId::Disney, 1, t);
        settle(&mut m, &srcs, t);
        m.home.view_h = 400.0;
        m.home.grid_h = 200.0;
        m.home.top = 0;
        m.grid_check(t);
        assert!(m.out.is_empty());
    }

    /// REQ-UX-090 (7): the third tab has no card.
    #[test]
    fn empty_tab_has_no_lines() {
        let (mut m, srcs, t) = open(NavPage::Movies);
        m.grid_select(ServiceId::Disney, 2, t);
        settle(&mut m, &srcs, t);
        assert_eq!((grid(&m).sel, cards(&m)), (2, 0));
        assert!(grid(&m).shown().unwrap().loaded);
        assert!(!grid(&m).empty.is_empty());
    }

    /// REQ-UX-090 (8): a failed request leaves the shown tab, one error line; the grid works on.
    #[test]
    fn failed_set_stays_on_the_shown_tab() {
        let (mut m, _, t) = open(NavPage::Movies);
        m.grid_select(ServiceId::Disney, 1, t);
        let (job, pgen) = m.out.remove(0);
        m.logs.clear();
        m.apply(Done { job, pgen, reply: crate::browse::Reply::GridSet(Err(PageError::Failed(crate::catalog::CatalogError::Network))) }, t);
        assert_eq!((grid(&m).sel, grid(&m).pending, grid(&m).busy, cards(&m)), (0, None, false, 31));
        assert_eq!(m.logs.iter().filter(|l| l.contains("error page=movies grid set")).count(), 1, "{:?}", m.logs);
        // Asking again works.
        m.grid_select(ServiceId::Disney, 1, t);
        assert_eq!(m.out.len(), 1);
    }

    /// A failed `after` batch keeps the cards and stops asking.
    #[test]
    fn failed_after_keeps_the_cards() {
        let (mut m, srcs, t) = open(NavPage::Movies);
        m.grid_select(ServiceId::Disney, 1, t);
        settle(&mut m, &srcs, t);
        m.home.top = m.home.rows.len() - 1;
        m.grid_check(t);
        let (job, pgen) = m.out.remove(0);
        m.apply(Done { job, pgen, reply: crate::browse::Reply::GridSet(Err(PageError::Failed(crate::catalog::CatalogError::Network))) }, t);
        assert_eq!((cards(&m), grid(&m).tabs[1].more, grid(&m).sel), (48, false, 1));
        m.grid_check(t);
        assert!(m.out.is_empty());
    }

    /// The first batch of the first tab fails: the page has the error and the retry.
    #[test]
    fn failed_first_batch_fails_the_page() {
        let (mut m, srcs, t) = {
            let srcs = sources();
            let t = Instant::now();
            let services: Vec<ServiceId> = srcs.keys().copied().collect();
            let mut m = Model::new(&services, t);
            for (s, src) in &srcs {
                m.set_pages(*s, src.pages());
            }
            settle(&mut m, &srcs, t);
            m.open_page(NavPage::Movies, t);
            m.switch_to(ServiceId::Disney, t);
            (m, srcs, t)
        };
        // The page job runs, the first set fails.
        for (job, pgen) in std::mem::take(&mut m.out) {
            let reply = run_job(srcs[&job.service()].as_ref(), &job);
            m.apply(Done { job, pgen, reply }, t);
        }
        let (job, pgen) = m.out.remove(0);
        assert!(matches!(job, Job::GridSet { .. }));
        m.apply(Done { job, pgen, reply: crate::browse::Reply::GridSet(Err(PageError::Failed(crate::catalog::CatalogError::Network))) }, t);
        assert!(m.home.head.grids.is_empty());
        let sec = m.home.sections.iter().find(|s| s.service == ServiceId::Disney).unwrap();
        assert!(matches!(sec.load, Load::Failed(_)));
        m.retry("test", t);
        assert!(m.out.iter().any(|(j, _)| matches!(j, Job::Page { service: ServiceId::Disney, .. })));
    }

    /// DEF-DSN-GRID-TEXT: the text of a failed first batch is `failed_text` of the error, as on
    /// the home page: "not supported" has no prefix, the other errors are as before.
    #[test]
    fn failed_first_batch_text_is_failed_text() {
        use crate::catalog::CatalogError;
        let unsupported = || CatalogError::Api(crate::disney_auth::DisneyError::UnsupportedOs.to_string());
        let errors: [fn() -> CatalogError; 3] = [unsupported, || CatalogError::Api("x".into()), || CatalogError::Network];
        for err in errors {
            let (mut m, _, t) = open(NavPage::Movies);
            // As before the first batch: no tab is read.
            m.home.head.grids.get_mut(&ServiceId::Disney).unwrap().tabs[0].loaded = false;
            m.grid_set_done(ServiceId::Disney, NavPage::Movies, 0, false, Err(PageError::Failed(err())), t);
            let sec = m.home.sections.iter().find(|s| s.service == ServiceId::Disney).unwrap();
            assert_eq!(sec.load, Load::Failed(crate::browse::failed_text(&err())));
        }
        assert_eq!(crate::browse::failed_text(&unsupported()), "Windows 版還不支援 Disney+");
    }

    /// Disney+ alone: the first lines come, the focus is on the first card (not past the lines).
    #[test]
    fn first_lines_take_the_focus() {
        let srcs = sources();
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Disney], t);
        m.set_pages(ServiceId::Disney, srcs[&ServiceId::Disney].pages());
        settle(&mut m, &srcs, t);
        m.open_page(NavPage::Shows, t);
        settle(&mut m, &srcs, t);
        assert_eq!(m.home.rows.len(), 7usize.div_ceil(m.home.vis_cols));
        assert_eq!((m.home.focus, m.home.rows[0].col, m.home.scroll), (0, 0, 0.0));
    }

    /// The Netflix pages and the other Disney+ pages are not grid pages.
    #[test]
    fn other_pages_are_not_grids() {
        let (m, _, _) = open(NavPage::My);
        assert!(m.home.head.grids.is_empty());
        let (m, _, _) = open(NavPage::Shows);
        assert!(m.home.head.grids.contains_key(&ServiceId::Disney), "影集 is a grid page too");
        assert!(!m.home.head.grids.contains_key(&ServiceId::Netflix));
    }

    /// A new width: the lines are made again, the focus stays on its card.
    #[test]
    fn width_change_makes_new_lines_and_keeps_the_focused_card() {
        let (mut m, _, t) = open(NavPage::Movies);
        let start = m.rows_of(ServiceId::Disney).start;
        // The 8th card (index 7) is on line 1, column 2 of 5.
        m.home.focus = start + 1;
        m.home.rows[start + 1].col = 2;
        m.home.vis_cols = 4;
        m.grid_check(t);
        assert_eq!(m.rows_of(ServiceId::Disney).len(), 31usize.div_ceil(4));
        assert_eq!((m.home.focus - start, m.home.rows[m.home.focus].col), (1, 3));
        assert_eq!(cards(&m), 31);
    }

    /// REQ-UX-090 (new item): after a tab change the focus is on the first card of the tab,
    /// also when it was on a card far down, or on the top bar or the service switch.
    #[test]
    fn tab_change_puts_the_focus_on_the_first_card() {
        let (mut m, srcs, t) = open(NavPage::Movies);
        let start = m.rows_of(ServiceId::Disney).start;
        // A card of the last line, then the tab changes (a read tab: no request).
        let last = m.home.rows.len() - 1;
        m.home.focus = last;
        m.home.rows[last].col = 1;
        m.grid_select(ServiceId::Disney, 1, t);
        settle(&mut m, &srcs, t);
        assert_eq!((m.home.focus, m.home.rows[m.home.focus].col, m.home.head.focus), (start, 0, None), "tab read by a request");
        m.home.focus = m.home.rows.len() - 1;
        m.home.rows[m.home.focus].col = 2;
        m.grid_select(ServiceId::Disney, 0, t);
        assert!(m.out.is_empty());
        assert_eq!((m.home.focus, m.home.rows[m.home.focus].col, m.home.head.focus), (start, 0, None), "tab read before");
        // The keyboard focus is on the service switch: the pick of a tab leaves it.
        m.home.head.focus = Some(crate::browse_home::Focus::Switch(ServiceId::Disney));
        m.grid_select(ServiceId::Disney, 1, t);
        assert_eq!((m.home.focus, m.home.head.focus), (start, None));
    }

    /// Going to another page and back keeps the tabs and the cards: no request.
    #[test]
    fn leaving_and_coming_back_sends_nothing() {
        let (mut m, srcs, t) = open(NavPage::Movies);
        m.grid_select(ServiceId::Disney, 1, t);
        settle(&mut m, &srcs, t);
        m.open_page(NavPage::My, t);
        settle(&mut m, &srcs, t);
        m.open_page(NavPage::Movies, t);
        assert!(m.out.is_empty());
        assert_eq!((grid(&m).sel, cards(&m)), (1, 48));
    }

    /// A card opens its details page, and `Esc` returns to the same tab and line.
    #[test]
    fn details_and_back_keep_the_tab_and_scroll() {
        let (mut m, srcs, t) = open(NavPage::Movies);
        m.grid_select(ServiceId::Disney, 1, t);
        settle(&mut m, &srcs, t);
        let r = m.rows_of(ServiceId::Disney).start + 3;
        m.home.focus = r;
        m.click_home(r, 1, t);
        assert_eq!(m.page(), PageKind::Details);
        // The click scrolled the line into view (as a home row); `Esc` leaves the page where it was.
        let scroll = m.home.scroll;
        assert!(scroll > 0.0);
        m.back(t);
        assert_eq!((m.page(), m.nav.tab, grid(&m).sel, m.home.focus, m.home.scroll), (PageKind::Home, Some(NavPage::Movies), 1, r, scroll));
    }

    // ---- the merged pages (UX-MERGED-PAGES, REQ-MSV-075) ----

    /// The page `kind` in merged mode, with a view `view_h` points high (None: the window of the
    /// model). The requests of the page are in `m.out`.
    fn open_merged(kind: NavPage, view_h: Option<f32>) -> (Model, Sources, Instant) {
        let srcs = sources();
        let t = Instant::now();
        let services: Vec<ServiceId> = srcs.keys().copied().collect();
        let mut m = Model::new(&services, t);
        m.view_mode = crate::browse_settings::ViewMode::Merged;
        for (s, src) in &srcs {
            m.set_pages(*s, src.pages());
        }
        settle(&mut m, &srcs, t);
        m.open_page(kind, t);
        if let Some(v) = view_h {
            m.home.view_h = v;
        }
        (m, srcs, t)
    }

    /// Run the jobs of `m.out` and the frame check, until nothing is left. Returns the `set` jobs.
    fn run(m: &mut Model, srcs: &Sources, t: Instant) -> Vec<Job> {
        let mut seen = Vec::new();
        for _ in 0..40 {
            m.grid_check(t);
            m.feed_check(t);
            let jobs = settle(m, srcs, t);
            if jobs.is_empty() {
                break;
            }
            seen.extend(jobs);
        }
        seen
    }

    /// The services of the rows in the order of the screen.
    fn order(m: &Model) -> Vec<(ServiceId, String)> {
        m.row_order().into_iter().map(|r| (m.home.rows[r].service, m.home.rows[r].row.name.clone())).collect()
    }

    /// REQ-MSV-075 (1), (2), (3): Netflix row, Disney+ tab, Netflix row, ... with the names of
    /// the tabs; no tab bar, no service title for the Disney+ rows; one `set` for the tab in view.
    #[test]
    fn merged_page_has_rows_in_turn_and_asks_for_the_tabs_in_view() {
        let (mut m, srcs, t) = open_merged(NavPage::Movies, None);
        let jobs = run(&mut m, &srcs, t);
        assert!(m.merged_pages());
        let o = order(&m);
        assert_eq!(o[0].0, ServiceId::Netflix);
        assert_eq!(o[1], (ServiceId::Disney, grid(&m).tabs[0].name.clone()));
        assert_eq!(o[2].0, ServiceId::Netflix);
        assert_eq!(o[3], (ServiceId::Disney, grid(&m).tabs[1].name.clone()));
        let lay = crate::browse::home_layout(&m);
        assert!(!lay.iter().any(|(l, _)| matches!(l, Line::Tabs(_))), "no tab bar");
        assert!(lay.iter().filter(|(l, _)| matches!(l, Line::Title(_))).count() <= 1, "one heading");
        assert_eq!(m.rows_of(ServiceId::Disney).len(), 3, "one row for each tab");
        // The Disney+ row of the first tab (2nd) is in view, the second tab's (4th) is not.
        assert_eq!(sets(&jobs), [(0, false)], "{jobs:?}");
        assert_eq!(m.home.rows[m.rows_of(ServiceId::Disney).start].row.items.len(), 31);
        assert!(m.tab_row_note(m.rows_of(ServiceId::Disney).start + 1).is_some_and(|n| n.contains("載入中")));
        assert!(m.logs.iter().any(|l| l.starts_with("[ui] merged page page=movies netflix=") && l.contains("disney=3")), "{:?}", m.logs);
    }

    /// REQ-PLAY-079: `End` on a grid page goes to the last loaded line and asks for the next
    /// batch once; the page stays where it is when it comes.
    #[test]
    fn end_key_asks_for_the_next_batch() {
        use crate::browse_pagekeys::PageKey;
        let (mut m, srcs, t) = open(NavPage::Movies);
        m.grid_select(ServiceId::Disney, 1, t);
        settle(&mut m, &srcs, t);
        let ri = m.home.rows.len() - 1;
        let to = m.page_key(PageKey::End, m.home.scroll, t);
        assert_eq!((m.home.focus, m.home.scroll), (ri, to));
        assert!(m.row_in_view(ri));
        m.grid_check(t);
        m.grid_check(t);
        assert_eq!(sets(&settle(&mut m, &srcs, t)).len(), 1);
        assert!(m.home.rows.len() > ri + 1);
        assert_eq!((m.home.focus, m.home.scroll), (ri, to));
    }

    /// REQ-MSV-075 (3): the page scrolled down: each tab asks when its row comes in view.
    #[test]
    fn merged_page_asks_for_each_tab_when_its_row_comes_into_view() {
        let (mut m, srcs, t) = open_merged(NavPage::Movies, None);
        run(&mut m, &srcs, t);
        let mut asked = Vec::new();
        for ri in m.row_order() {
            let y = crate::browse::home_layout(&m).into_iter().find(|&(l, _)| l == Line::Row(ri)).unwrap().1;
            m.scroll_to(y);
            asked.extend(sets(&run(&mut m, &srcs, t)));
        }
        assert_eq!(asked, [(1, false), (2, false)], "each tab once, in the order of the screen");
        assert!(grid(&m).tabs.iter().all(|t| t.loaded));
        assert_eq!(m.tab_row_note(m.rows_of(ServiceId::Disney).start + 2), Some(grid(&m).empty.as_str()));
    }

    /// REQ-MSV-075 (4): the Disney+ row moved to its end: a `set` with `after`; the new cards are
    /// at the end and the cards shown stay.
    #[test]
    fn merged_row_right_end_asks_with_after() {
        let (mut m, srcs, t) = open_merged(NavPage::Movies, Some(5000.0));
        run(&mut m, &srcs, t);
        let ri = m.rows_of(ServiceId::Disney).start + 1;
        assert_eq!(m.home.rows[ri].row.items.len(), 48);
        let first: Vec<String> = m.home.rows[ri].row.items.iter().map(|c| c.id.clone()).collect();
        m.home.focus = ri;
        m.home.rows[ri].col = 47;
        m.home.rows[ri].left = 43;
        m.maybe_more(ri, t);
        let jobs = settle(&mut m, &srcs, t);
        assert_eq!(sets(&jobs), [(1, true)]);
        let now: Vec<String> = m.home.rows[ri].row.items.iter().map(|c| c.id.clone()).collect();
        assert_eq!((now.len(), &now[..48]), (96, &first[..]));
        assert_eq!((m.home.rows[ri].col, m.home.focus), (47, ri), "focus stays");
        // Not at the end: no request.
        m.home.rows[ri].left = 0;
        m.maybe_more(ri, t);
        assert!(m.out.is_empty());
    }

    /// Up and Down follow the screen: Netflix row, Disney+ row, Netflix row.
    #[test]
    fn merged_page_keys_follow_the_screen() {
        let (mut m, srcs, t) = open_merged(NavPage::Shows, None);
        run(&mut m, &srcs, t);
        let o = m.row_order();
        m.home.focus = o[0];
        for want in &o[1..5] {
            m.move_focus(crate::browse::Dir::Down, t);
            assert_eq!(m.home.focus, *want);
        }
        m.move_focus(crate::browse::Dir::Up, t);
        assert_eq!(m.home.focus, o[3]);
        assert_eq!(m.first_row(), o[0]);
    }

    /// A tab that fails keeps its note and is not asked for again; the other tabs work.
    #[test]
    fn merged_failed_tab_is_not_asked_again() {
        let (mut m, srcs, t) = open_merged(NavPage::Movies, None);
        m.grid_check(t);
        for (job, pgen) in std::mem::take(&mut m.out) {
            let reply = run_job(srcs[&job.service()].as_ref(), &job);
            m.apply(Done { job, pgen, reply }, t);
        }
        m.grid_check(t);
        let (job, pgen) = m.out.remove(0);
        assert!(matches!(job, Job::GridSet { tab: 0, .. }));
        m.apply(Done { job, pgen, reply: crate::browse::Reply::GridSet(Err(PageError::Failed(crate::catalog::CatalogError::Network))) }, t);
        assert!(grid(&m).tabs[0].failed);
        assert_eq!(m.tab_row_note(m.rows_of(ServiceId::Disney).start), Some("載入失敗"));
        m.grid_check(t);
        assert!(m.out.is_empty(), "{:?}", m.out);
        assert!(!m.failed(), "not a failed page");
    }

    /// REQ-MSV-075 (6): the mode changes on the page: the layout changes, the cards read stay, and
    /// the split page shows the first tab. No request for a tab read.
    #[test]
    fn switching_the_mode_keeps_the_cards() {
        let (mut m, srcs, t) = open_merged(NavPage::Movies, None);
        run(&mut m, &srcs, t);
        assert!(m.switch_items().is_none(), "no switch in the merged page");
        m.set_view_mode(crate::browse_settings::ViewMode::Split);
        assert!(m.switch_items().is_some());
        m.switch_to(ServiceId::Disney, t);
        let jobs = run(&mut m, &srcs, t);
        assert!(sets(&jobs).is_empty() && !jobs.iter().any(|j| matches!(j, Job::Page { .. })), "{jobs:?}");
        assert!(!grid(&m).merged);
        assert_eq!(cards(&m), 31);
        assert!(crate::browse::home_layout(&m).iter().any(|(l, _)| matches!(l, Line::Tabs(_))));
        m.set_view_mode(crate::browse_settings::ViewMode::Merged);
        let jobs = run(&mut m, &srcs, t);
        assert!(sets(&jobs).is_empty() && !jobs.iter().any(|j| matches!(j, Job::Page { .. })), "{jobs:?}");
        assert!(grid(&m).merged);
        assert_eq!(m.home.rows[m.rows_of(ServiceId::Disney).start].row.items.len(), 31);
        assert_eq!(m.row_order().len(), m.home.rows.len());
    }

    /// One service: the page is the same in both modes.
    #[test]
    fn merged_mode_with_one_service_is_the_split_page() {
        let srcs = sources();
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Disney], t);
        m.view_mode = crate::browse_settings::ViewMode::Merged;
        m.set_pages(ServiceId::Disney, srcs[&ServiceId::Disney].pages());
        settle(&mut m, &srcs, t);
        m.open_page(NavPage::Movies, t);
        settle(&mut m, &srcs, t);
        assert!(!m.merged_pages());
        assert!(!grid(&m).merged);
        assert_eq!(cards(&m), 31);
    }
}
