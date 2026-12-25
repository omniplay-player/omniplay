//! The 節目 and 電影 pages of a service that gives them as genre pages (UX-NAV-GENRE,
//! REQ-UX-060 (1), `docs/design/UX-NAV-GENRE.md`): a top bar page (`NavPage::Shows`, `Movies`)
//! with a billboard, rows that load more when the page is scrolled to its end, and the 類型 menu.
//! The 最新熱門 page (`NavPage::New`, UX-NAV-NEW, `docs/design/UX-NAV-NEW.md`) is the same page
//! without the billboard and without the 類型 menu: its feed has no genres.
//!
//! - The page is a tab of the home view as every top bar page (`browse_nav`). Its first reply is
//!   `Source::feed` (`Job::Page`, `Reply::PageFeed`); the sections after it are `Source::genre_more`
//!   (`Job::PageMore`, one at a time, from the cursor of the reply before). The state is a
//!   `Feed` in `Head::feeds`, one for each service that gave a feed.
//! - The 類型 menu opens on a click, not on hover (REQ-UX-060 (1)). A pick opens the page of the
//!   genre as the links of the details page do (`browse_links`): a `Home` entry of the page stack
//!   that `Esc` closes, then the 節目 or 電影 page is back as it was.
//! - Log lines have counts only: no genre name, no id, no cursor.

use crate::browse::{Job, Load, Model, PageKind, RowState};
use crate::catalog::{FeedPage, GenreMore, GenrePage, Subgenre};
use crate::service::{NavPage, PageError, ServiceId};
use std::time::Instant;

/// The genre feed of one service on a top bar page (`Head::feeds`).
#[derive(Debug, Default)]
pub struct Feed {
    /// Where the next sections come from. None: the last sections.
    pub more: Option<GenreMore>,
    /// A `Job::PageMore` is in flight.
    pub busy: bool,
    /// Rank of the next section (the rows keep their order).
    pub rank: usize,
    /// The genres of the 類型 menu, in the order of the service.
    pub genres: Vec<Subgenre>,
    /// The 類型 menu is open, with this item highlighted by the keyboard.
    pub menu: Option<usize>,
    /// The page is the 按照語言瀏覽 grid page (UX-NAV-LANG, `netflix_lang`): its menus and cards.
    pub lang: Option<crate::netflix_lang::LangState>,
}

/// The page `tab` is a feed page: the 節目, 電影, 最新熱門 or 按照語言瀏覽 tab.
pub fn is_feed_tab(tab: Option<NavPage>) -> bool {
    matches!(tab, Some(NavPage::Shows | NavPage::Movies | NavPage::New | NavPage::Languages))
}

impl Model {
    /// The reply of `Source::feed` for page `kind` of `service`. Runs with the state of the page
    /// as `self.home` (`with_tab`).
    pub(crate) fn feed_done(&mut self, service: ServiceId, kind: NavPage, r: Result<FeedPage, PageError>, now: Instant) {
        let Some(since) = self.home.sections.iter().find(|s| s.service == service).map(|s| s.since) else { return };
        match r {
            // The grid page (UX-NAV-LANG): its cards are made into rows by `lang_sync`.
            Ok(f) if f.lang.is_some() => {
                if let Some(l) = f.lang {
                    self.lang_ready(service, f.page.more, l, now);
                }
            }
            Ok(f) => {
                let was_empty = self.home.rows.is_empty();
                let mut home = f.page.home;
                self.set_billboard(service, home.billboard.take(), now);
                let rank = home.rows.len();
                self.set_rows(service, home, None);
                if let Some(sec) = self.home.sections.iter_mut().find(|s| s.service == service) {
                    sec.load = Load::Ready;
                }
                let (more, genres) = (f.page.more.is_some(), f.genres.len());
                self.home.head.feeds.insert(service, Feed { more: f.page.more, busy: false, rank, genres: f.genres, menu: None, lang: None });
                if was_empty || !self.home.moved {
                    self.home.focus = 0;
                    self.scroll_to(0.0);
                }
                let n = self.rows_of(service).len();
                self.log(
                    now,
                    format!("page={} ready ms={} service={} rows={n} more={} genres={genres}", kind.name(), now.saturating_duration_since(since).as_millis(), service.name(), if more { "yes" } else { "no" }),
                );
            }
            // Not a failure of the page: the feed is gone, the rows are the page file's.
            Err(e) => self.page_done(service, kind, Err(e), now),
        }
    }

    /// Every frame of a genre feed page: when the rows in view reach the last row of a service
    /// that has more sections, ask for them (REQ-UX-060 (1)). One request for each service at a
    /// time. The 最新熱門 page asks only when its last row is in view (no row ahead).
    pub fn feed_check(&mut self, now: Instant) {
        let Some(kind) = self.nav.tab.filter(|k| is_feed_tab(Some(*k))) else { return };
        if self.page() != PageKind::Home || self.home.head.feeds.is_empty() {
            return;
        }
        let rows_in_view = (self.home.view_h / self.home.row_h.max(1.0)).ceil() as usize;
        let top = self.home.top;
        // 最新熱門 (UX-NAV-NEW, REQ-UX-060 (4)): the rows after the page cache come when the page
        // is scrolled until its last row shows, as the web page does; the first 4 rows alone do not
        // ask. The other pages look one row ahead.
        // The merged pages (UX-MERGED-PAGES): the rows of the services are in turn, so the last
        // row of the feed is found in the layout, and one row ahead of the view asks.
        let merged = self.merged_pages();
        let layout = (kind == NavPage::New || merged).then(|| crate::browse::home_layout(self));
        let ahead = if merged { self.home.row_h } else { 0.0 };
        let mut asks = Vec::new();
        for (service, feed) in self.home.head.feeds.iter() {
            let end = self.home.rows.partition_point(|x| x.service <= *service);
            let in_view = match &layout {
                Some(lay) => lay.iter().any(|&(l, y)| l == crate::browse::Line::Row(end.saturating_sub(1)) && y < self.home.scroll + self.home.view_h + ahead),
                None => top + rows_in_view + 1 >= end,
            };
            if feed.busy || !in_view {
                continue;
            }
            if let Some(more) = feed.more.clone() {
                asks.push((*service, more));
            }
        }
        for (service, more) in asks {
            if let Some(f) = self.home.head.feeds.get_mut(&service) {
                f.busy = true;
            }
            self.log(now, format!("page={} more", kind.name()));
            self.send(Job::PageMore { service, kind, more }, false);
        }
    }

    /// The reply of `Source::genre_more` for page `kind`: its rows go under the rows of the
    /// service. A failure keeps the rows and stops asking (one log line). Runs with the state of
    /// the page as `self.home` (`with_tab`).
    pub(crate) fn feed_more_done(&mut self, service: ServiceId, kind: NavPage, more: &crate::catalog::GenreMore, r: Result<GenrePage, PageError>, now: Instant) {
        if kind == NavPage::Languages {
            return self.lang_more_done(service, more, r, now);
        }
        let Some(feed) = self.home.head.feeds.get_mut(&service) else { return };
        feed.busy = false;
        match r {
            Ok(p) => {
                feed.more = p.more;
                let mut rank = feed.rank;
                let new: Vec<RowState> = p
                    .home
                    .rows
                    .into_iter()
                    .map(|mut row| {
                        row.rank = rank;
                        rank += 1;
                        RowState { service, next: None, row, loading: false, failed: false, col: 0, left: 0, asked: None, end_wait: false, svc: Vec::new() }
                    })
                    .collect();
                feed.rank = rank;
                let n = new.len();
                // After the last row of the service; the rows below keep their place in view.
                let at = self.rows_of(service).end;
                let anchor = self.anchor();
                self.home.rows.splice(at..at, new);
                let shift = |i: usize| if i >= at { i + n } else { i };
                self.home.focus = shift(self.home.focus);
                self.restore(anchor.map(|(r, off)| (shift(r), off)));
                let total = self.rows_of(service).len();
                self.log(now, format!("page={} more ready rows={n} total={total}", kind.name()));
            }
            Err(e) => {
                feed.more = None;
                if matches!(e, PageError::Failed(crate::catalog::CatalogError::NotLoggedIn(_))) {
                    self.mark_expired(service, "page", now);
                }
                self.log(now, format!("error page={} more ({e})", kind.name()));
            }
        }
    }

    /// The 類型 menu of the page on the screen: the service of the feed and the open menu.
    fn feed_menu(&self) -> Option<(ServiceId, usize)> {
        if !is_feed_tab(self.nav.tab) {
            return None;
        }
        self.home.head.feeds.iter().find_map(|(s, f)| f.menu.map(|m| (*s, m)))
    }

    /// The 類型 menu is open.
    pub fn feed_menu_open(&self) -> bool {
        self.feed_menu().is_some() || self.lang_menu_open()
    }

    /// The 類型 button (click): open the menu, or close it when it is open (REQ-UX-060 (1)).
    pub fn feed_menu_toggle(&mut self, service: ServiceId, now: Instant) {
        let Some(feed) = self.home.head.feeds.get_mut(&service) else { return };
        if feed.genres.is_empty() {
            return;
        }
        let open = feed.menu.is_none();
        feed.menu = open.then_some(0);
        let n = feed.genres.len();
        self.log(now, if open { format!("menu=genre open items={n}") } else { "menu=genre close via=button".to_string() });
    }

    /// Close the 類型 menu (`via`: what closed it). True: it was open.
    pub fn feed_menu_close(&mut self, via: &str, now: Instant) -> bool {
        let mut closed = self.lang_menu_close(via, now);
        for f in self.home.head.feeds.values_mut() {
            closed |= f.menu.take().is_some();
        }
        if closed {
            self.log(now, format!("menu=genre close via={via}"));
        }
        closed
    }

    /// `↑` `↓` while the 類型 menu is open: move the highlight; the ends stay. True: the key was
    /// the menu's.
    pub fn feed_menu_key(&mut self, dir: crate::browse::Dir, now: Instant) -> bool {
        use crate::browse::Dir;
        if self.lang_menu_open() {
            return self.lang_menu_key(dir, now);
        }
        let Some((service, i)) = self.feed_menu() else { return false };
        let Some(feed) = self.home.head.feeds.get_mut(&service) else { return false };
        let n = feed.genres.len();
        let j = match dir {
            Dir::Up => i.saturating_sub(1),
            Dir::Down => (i + 1).min(n.saturating_sub(1)),
            Dir::Left | Dir::Right => i,
        };
        feed.menu = Some(j);
        if j != i {
            self.log(now, format!("focus menu=genre index={j}"));
        }
        true
    }

    /// `Enter` while the 類型 menu is open: open the page of the highlighted genre.
    pub fn feed_menu_enter(&mut self, now: Instant) {
        if self.lang_menu_open() {
            return self.lang_menu_enter(now);
        }
        if let Some((service, i)) = self.feed_menu() {
            self.feed_menu_pick(service, i, now);
        }
    }

    /// Item `i` of the 類型 menu (click or `Enter`): the menu closes and the page of the genre is
    /// asked for; it opens over this page when its reply is there (`browse_links`).
    pub fn feed_menu_pick(&mut self, service: ServiceId, i: usize, now: Instant) {
        let Some(feed) = self.home.head.feeds.get_mut(&service) else { return };
        let genre = feed.genres.get(i).cloned();
        feed.menu = None;
        let Some(g) = genre else { return };
        self.log(now, format!("menu=genre pick index={i}"));
        self.link_menu_genre(service, g.id, g.name, now);
    }
}

// ---------------------------------------------------------------------------------------------
// The 類型 button and menu (UX-NAV-GENRE, `docs/design/UX-NAV-GENRE.md` section 3).

use crate::theme::genre_menu as gm;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

/// What a click on the open 類型 menu picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuHit {
    /// Item `i`.
    Pick(usize),
    /// A click outside the menu and its button.
    Close,
}

/// The rectangle of menu item `i` under the 類型 button `btn`: items fill a column from the top,
/// `gm::COL_ITEMS` in a column, then the next column to the right.
pub fn item_rect(btn: Rect, i: usize) -> Rect {
    let (col, row) = (i / gm::COL_ITEMS, i % gm::COL_ITEMS);
    Rect::from_min_size(Pos2::new(btn.left() + col as f32 * gm::ITEM_W, btn.bottom() + gm::MENU_GAP + row as f32 * gm::ITEM_H), Vec2::new(gm::ITEM_W, gm::ITEM_H))
}

/// The panel of the menu of `n` items (the rectangle around all items, `gm::PAD` not included).
pub fn menu_area(btn: Rect, n: usize) -> Rect {
    let last = n.saturating_sub(1);
    let cols = last / gm::COL_ITEMS + 1;
    let rows = if cols > 1 { gm::COL_ITEMS } else { n };
    let first = item_rect(btn, 0);
    Rect::from_min_size(first.min, Vec2::new(cols as f32 * gm::ITEM_W, rows as f32 * gm::ITEM_H))
}

/// The 類型 button in `r`: the label and a down arrow in a pill, the style of a top bar item.
/// Returns the response (a click opens or closes the menu; hover alone does nothing).
pub fn draw_button(ui: &mut egui::Ui, r: Rect, open: bool) -> egui::Response {
    use crate::theme::home::{BAR_BG_HOVER, BAR_BG_SELECTED, BAR_TEXT_SELECTED, RADIUS_BAR_ITEM};
    let resp = ui.interact(r, egui::Id::unique("genre-menu-button"), Sense::click());
    let p = ui.painter();
    if open {
        p.rect_filled(r, RADIUS_BAR_ITEM, BAR_BG_SELECTED);
    } else if resp.hovered() {
        p.rect_filled(r, RADIUS_BAR_ITEM, BAR_BG_HOVER);
    }
    p.rect_stroke(r, RADIUS_BAR_ITEM, Stroke::new(1.0, BAR_TEXT_SELECTED), StrokeKind::Inside);
    // The label, and a down arrow drawn as a triangle (the font has no arrow glyph).
    p.text(Pos2::new(r.center().x - 8.0, r.center().y), Align2::CENTER_CENTER, "類型", FontId::proportional(gm::FONT), BAR_TEXT_SELECTED);
    let c = Pos2::new(r.right() - 24.0, r.center().y);
    p.add(egui::Shape::convex_polygon(vec![c + Vec2::new(-5.0, -3.0), c + Vec2::new(5.0, -3.0), c + Vec2::new(0.0, 4.0)], BAR_TEXT_SELECTED, Stroke::NONE));
    resp
}

/// The open menu under `btn`, with item `highlight` marked for the keyboard. Returns the click.
pub fn draw_menu(ui: &mut egui::Ui, btn: Rect, genres: &[Subgenre], highlight: usize) -> Option<MenuHit> {
    use crate::theme::home::{FOCUS, FOCUS_W, MENU_BG, RADIUS_MENU, RADIUS_MENU_FOCUS};
    let area = menu_area(btn, genres.len());
    let mut hit = None;
    egui::Area::new(egui::Id::unique("genre-menu")).order(egui::Order::Foreground).fixed_pos(area.min).show(ui.ctx(), |ui| {
        ui.painter().rect_filled(area.expand(gm::PAD), RADIUS_MENU, MENU_BG);
        for (i, g) in genres.iter().enumerate() {
            let ir = item_rect(btn, i);
            let resp = ui.interact(ir, egui::Id::unique(("genre-item", i)), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(ir, RADIUS_MENU_FOCUS, crate::theme::home::BAR_BG_HOVER);
            }
            ui.painter().text(Pos2::new(ir.left() + 16.0, ir.center().y), Align2::LEFT_CENTER, &g.name, FontId::proportional(gm::FONT), Color32::WHITE);
            if i == highlight {
                ui.painter().rect_stroke(ir.shrink(1.0), RADIUS_MENU_FOCUS, Stroke::new(FOCUS_W, FOCUS), StrokeKind::Inside);
            }
            if resp.clicked() {
                hit = Some(MenuHit::Pick(i));
            }
        }
    });
    // A click anywhere else closes the menu (a click on the button toggles it).
    let outside = ui.ctx().input(|i| i.pointer.primary_released() && i.pointer.interact_pos().is_some_and(|p| !area.expand(gm::PAD).contains(p) && !btn.contains(p)));
    if hit.is_none() && outside {
        hit = Some(MenuHit::Close);
    }
    hit
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browse::{run_job, Dir, Done, FakeFail, FakeSource, Sources};
    use crate::service::Source;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::Duration;

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse")
    }

    fn netflix() -> FakeSource {
        let mut f = FakeSource::load(&fixtures()).unwrap();
        f.delay = Duration::ZERO;
        f.fail.clear();
        f
    }

    fn sources(nf: FakeSource) -> Sources {
        let mut ds = FakeSource::load_disney(&fixtures()).unwrap().unwrap();
        ds.delay = Duration::ZERO;
        ds.fail.clear();
        let (nf, ds): (Arc<dyn Source>, Arc<dyn Source>) = (Arc::new(nf), Arc::new(ds));
        Sources::from([(ServiceId::Netflix, nf), (ServiceId::Disney, ds)])
    }

    fn settle(m: &mut Model, srcs: &Sources, now: Instant) {
        while !m.out.is_empty() {
            for (job, pgen) in std::mem::take(&mut m.out) {
                let reply = run_job(srcs[&job.service()].as_ref(), &job);
                m.apply(Done { job, pgen, reply }, now);
            }
        }
    }

    /// The homes of both fakes, then the page `kind` open and loaded.
    fn open(srcs: &Sources, kind: NavPage) -> (Model, Instant) {
        let t = Instant::now();
        let services: Vec<ServiceId> = srcs.keys().copied().collect();
        let mut m = Model::new(&services, t);
        for (s, src) in srcs {
            m.set_pages(*s, src.pages());
        }
        settle(&mut m, srcs, t);
        m.open_page(kind, t);
        settle(&mut m, srcs, t);
        (m, t)
    }

    fn names(m: &Model, service: ServiceId) -> Vec<String> {
        m.home.rows[m.rows_of(service)].iter().map(|r| r.row.name.clone()).collect()
    }

    fn logged(m: &Model, what: &str) -> usize {
        m.logs.iter().filter(|l| l.contains(what)).count()
    }

    /// REQ-UX-060 (1): the Netflix 節目 page is a genre page: the rows and the billboard of its
    /// first sections, the 類型 menu, and the cursor of the next sections. Disney+ has its page
    /// file rows and no feed.
    #[test]
    fn shows_page_is_a_genre_page() {
        let srcs = sources(netflix());
        let (m, _) = open(&srcs, NavPage::Shows);
        assert_eq!(names(&m, ServiceId::Netflix), ["熱門影集", "新上架影集", "影集精選"]);
        assert_eq!(m.home.head.shown().map(|(s, b)| (s, b.item.id.as_str())), Some((ServiceId::Netflix, "81004")), "the billboard");
        let f = &m.home.head.feeds[&ServiceId::Netflix];
        assert_eq!((f.genres.len(), f.more.is_some(), f.busy, f.menu), (3, true, false, None));
        assert_eq!(m.home.head.feeds.len(), 1, "Disney+ has no feed");
        assert!(m.home.sections.iter().all(|s| s.load == Load::Ready));
        assert!(m.home.rows.iter().filter(|r| r.service == ServiceId::Netflix).all(|r| r.next.is_none()), "the rows of a genre page do not page");
        assert_eq!(logged(&m, "page=shows ready"), 1, "only the service shown is asked for: {:?}", m.logs);
        let log = m.logs.join("\n");
        assert!(log.contains("service=netflix rows=3 more=yes genres=3") && !log.contains("動作冒險"), "{log}");
        // 電影 is the other genre; its billboard is its own.
        let (m, _) = open(&srcs, NavPage::Movies);
        assert_eq!(names(&m, ServiceId::Netflix), ["熱門電影", "新上架電影", "電影精選"]);
        assert_eq!(m.home.head.shown().map(|(_, b)| b.item.id.as_str()), Some("81005"));
    }

    /// REQ-UX-060 (1): the next sections come when the rows in view reach the last row, one
    /// request at a time, until `more` is None; the rows keep their order and ranks, and the rows
    /// of the other service stay below.
    #[test]
    fn more_sections_load_at_the_end() {
        let srcs = sources(netflix());
        let (mut m, t) = open(&srcs, NavPage::Shows);
        let disney: Vec<String> = names(&m, ServiceId::Disney);
        m.feed_check(t);
        m.feed_check(t);
        assert_eq!(m.out.len(), 1, "one request at a time: {:?}", m.out);
        assert!(matches!(&m.out[0].0, Job::PageMore { kind: NavPage::Shows, service: ServiceId::Netflix, .. }));
        settle(&mut m, &srcs, t);
        assert_eq!(names(&m, ServiceId::Netflix)[3..], ["更多影集一", "更多影集二"]);
        m.feed_check(t);
        settle(&mut m, &srcs, t);
        let n = names(&m, ServiceId::Netflix);
        assert_eq!((n.len(), n[5..].to_vec()), (7, vec!["更多影集三".to_string(), "更多影集四".to_string()]));
        assert_eq!(m.home.rows[m.rows_of(ServiceId::Netflix)].iter().map(|r| r.row.rank).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(names(&m, ServiceId::Disney), disney, "the other service is after the new rows");
        assert!(m.rows_of(ServiceId::Netflix).end <= m.rows_of(ServiceId::Disney).start);
        m.feed_check(t);
        assert!(m.out.is_empty(), "no more sections: no request");
        assert!(m.home.head.feeds[&ServiceId::Netflix].more.is_none());
        assert_eq!(logged(&m, "page=shows more ready"), 2, "{:?}", m.logs);
        assert!(m.logs.iter().any(|l| l.contains("page=shows more ready rows=2 total=7")));
    }

    /// UX-NAV-NEW (REQ-UX-060 (2)): the 最新熱門 page is a feed page without a billboard and
    /// without a 類型 menu. The page file `page-new.json` is the page; the first 4 rows of
    /// `latest.json` are the page cache (one read, no `PageMore`), the other 2 come with one
    /// request when the view reaches the last row. Disney+ has no such page.
    #[test]
    fn latest_page_is_a_feed_page_without_billboard_and_menu() {
        let srcs = sources(netflix());
        let (mut m, t) = open(&srcs, NavPage::New);
        assert_eq!(names(&m, ServiceId::Netflix), ["本週新上架", "本週熱門", "即將上線", "大家都在看"], "the first 4 rows");
        assert!(m.home.head.shown().is_none(), "no billboard");
        let f = &m.home.head.feeds[&ServiceId::Netflix];
        assert_eq!((f.genres.len(), f.more.is_some(), f.menu), (0, true, None), "no 類型 menu, more rows to come");
        assert!(!m.feed_menu_open());
        assert_eq!(logged(&m, "page=new ready"), 1, "{:?}", m.logs);
        assert!(m.logs.iter().any(|l| l.contains("service=netflix rows=4 more=yes genres=0")), "{:?}", m.logs);
        // The first 4 rows alone (the page cache) do not ask: the view has not reached the last row.
        m.feed_check(t);
        assert!(m.out.is_empty(), "{:?}", m.out);
        // Scrolled to the last row: one request for the rest, then no more.
        m.scroll_to(1000.0);
        m.feed_check(t);
        m.feed_check(t);
        assert!(matches!(m.out.as_slice(), [(Job::PageMore { kind: NavPage::New, service: ServiceId::Netflix, .. }, _)]), "{:?}", m.out);
        settle(&mut m, &srcs, t);
        assert_eq!(names(&m, ServiceId::Netflix)[4..], ["下週開播", "搶先預告"]);
        assert_eq!(m.home.rows[m.rows_of(ServiceId::Netflix)].iter().map(|r| r.row.rank).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5]);
        m.feed_check(t);
        assert!(m.out.is_empty());
        assert_eq!(logged(&m, "page=new more ready rows=2 total=6"), 1, "{:?}", m.logs);
        let log = m.logs.join("\n");
        assert!(!log.contains("本週") && !log.contains("locos"), "counts only: {log}");
    }

    /// Without `latest.json` the 最新熱門 page is the rows of its page file: no feed.
    #[test]
    fn latest_page_without_the_file_is_a_plain_page() {
        let dir = std::env::temp_dir().join(format!("omniplay-uxnavnew-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for e in std::fs::read_dir(fixtures()).unwrap() {
            let e = e.unwrap();
            let name = e.file_name().into_string().unwrap();
            if e.file_type().unwrap().is_file() && name.ends_with(".json") && name != "latest.json" {
                std::fs::copy(e.path(), dir.join(&name)).unwrap();
            }
        }
        assert!(dir.join("page-new.json").exists(), "the copy has the page file");
        let mut nf = FakeSource::load(&dir).unwrap();
        nf.delay = Duration::ZERO;
        nf.fail.clear();
        let srcs = sources(nf);
        let (mut m, t) = open(&srcs, NavPage::New);
        assert!(m.home.head.feeds.is_empty());
        assert_eq!(names(&m, ServiceId::Netflix), ["本週新上架", "本週熱門"]);
        m.feed_check(t);
        assert!(m.out.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A failed request for more rows keeps the rows and stops asking (one log line, no more
    /// requests).
    #[test]
    fn failed_more_keeps_the_rows() {
        let (mut m, t) = open(&sources(netflix()), NavPage::Shows);
        // The request for more rows fails: a source whose genre sections fail.
        let mut bad = netflix();
        bad.fail = vec![FakeFail { op: "genre".into(), from: Duration::ZERO, to: Duration::from_secs(3600) }];
        let srcs = sources(bad);
        m.feed_check(t);
        settle(&mut m, &srcs, t);
        assert_eq!(names(&m, ServiceId::Netflix).len(), 3, "the rows stay");
        assert!(m.home.head.feeds[&ServiceId::Netflix].more.is_none() && !m.home.head.feeds[&ServiceId::Netflix].busy);
        assert_eq!(logged(&m, "error page=shows more"), 1, "{:?}", m.logs);
        m.feed_check(t);
        assert!(m.out.is_empty());
    }

    /// REQ-UX-060 (1): the 類型 menu opens on a click and closes on a second click or `Esc` (the
    /// page stays); the arrows move the highlight; a pick closes the menu and opens the page of
    /// the genre, and `Esc` there brings the 節目 page back as it was.
    #[test]
    fn menu_opens_on_click_and_a_pick_opens_the_genre() {
        let srcs = sources(netflix());
        let (mut m, t) = open(&srcs, NavPage::Shows);
        assert!(!m.feed_menu_open(), "hover only: closed");
        m.feed_menu_toggle(ServiceId::Netflix, t);
        assert!(m.feed_menu_open());
        m.feed_menu_toggle(ServiceId::Netflix, t);
        assert!(!m.feed_menu_open());
        m.feed_menu_toggle(ServiceId::Netflix, t);
        m.escape(t);
        assert_eq!((m.feed_menu_open(), m.nav.tab, m.stack.len()), (false, Some(NavPage::Shows), 1), "Esc closes the menu, the page stays");
        // Arrows: Down twice, Up once; the ends stay.
        m.feed_menu_toggle(ServiceId::Netflix, t);
        for (dir, at) in [(Dir::Down, 1), (Dir::Down, 2), (Dir::Down, 2), (Dir::Up, 1)] {
            assert!(m.feed_menu_key(dir, t));
            assert_eq!(m.home.head.feeds[&ServiceId::Netflix].menu, Some(at), "{dir:?}");
        }
        m.feed_menu_enter(t);
        assert!(!m.feed_menu_open());
        assert!(matches!(m.out.as_slice(), [(Job::Genre { id: 8002, service: ServiceId::Netflix, .. }, _)]), "{:?}", m.out);
        assert_eq!(m.links.take_pressed().map(|l| (l.kind.name(), l.id)), Some(("genre", 8002)));
        assert_eq!((m.nav.tab, m.stack.len()), (Some(NavPage::Shows), 1), "the page stays until the reply");
        settle(&mut m, &srcs, t);
        assert_eq!((m.nav.tab, m.stack.len(), m.page()), (Some(NavPage::Genre), 2, PageKind::Home));
        assert_eq!(m.links.genre_name(), Some("喜劇"), "the heading is the menu name");
        assert!(!m.home.rows.is_empty() && m.home.rows[0].row.name != "熱門影集");
        m.escape(t);
        assert_eq!((m.nav.tab, m.stack.len()), (Some(NavPage::Shows), 1));
        assert_eq!(names(&m, ServiceId::Netflix), ["熱門影集", "新上架影集", "影集精選"], "the page is back as it was");
        assert!(!m.nav.parked.contains_key(&Some(NavPage::Genre)));
        let log = m.logs.join("\n");
        assert!(!log.contains("喜劇") && !log.contains("8002"), "no name, no id: {log}");
    }

    /// A pick whose page opens after the user went to another page is dropped.
    #[test]
    fn pick_reply_after_leaving_the_page_is_dropped() {
        let srcs = sources(netflix());
        let (mut m, t) = open(&srcs, NavPage::Shows);
        m.feed_menu_toggle(ServiceId::Netflix, t);
        m.feed_menu_enter(t);
        m.show_home_tab(t);
        settle(&mut m, &srcs, t);
        assert_eq!((m.nav.tab, m.stack.len()), (None, 1));
        assert!(m.logs.iter().any(|l| l.contains("drop reply of a link that is not open")), "{:?}", m.logs);
    }

    /// Without a genre file the Netflix fake gives the rows of its page file (`Source::page`):
    /// no feed, no menu, no `PageMore`.
    #[test]
    fn page_without_a_feed_is_a_plain_page() {
        let dir = std::env::temp_dir().join(format!("omniplay-uxnavgenre-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for e in std::fs::read_dir(fixtures()).unwrap() {
            let e = e.unwrap();
            let name = e.file_name().into_string().unwrap();
            if e.file_type().unwrap().is_file() && name.ends_with(".json") && name != "genre-83.json" {
                std::fs::copy(e.path(), dir.join(&name)).unwrap();
            }
        }
        let mut nf = FakeSource::load(&dir).unwrap();
        nf.delay = Duration::ZERO;
        nf.fail.clear();
        let srcs = sources(nf);
        let (mut m, t) = open(&srcs, NavPage::Shows);
        assert!(m.home.head.feeds.is_empty() && m.home.head.shown().is_none());
        assert_eq!(names(&m, ServiceId::Netflix)[0], "熱門影集");
        m.feed_check(t);
        assert!(m.out.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
