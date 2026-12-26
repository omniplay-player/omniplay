//! The top bar pages other than the home (UX-NAV-BAR, REQ-UX-060, docs/ux-flow/research-nav.md
//! section 6): 節目, 電影, 最新熱門, 我的清單 (`NavPage::My`, UX-NAV-BAR2), 按照語言瀏覽.
//!
//! - A page is shown in the home view, with the rows, tiles, scrolling, focus and details page
//!   of the home (lead decision 4): the view shows one `HomeState` at a time, the one of its
//!   tab (`NavState::tab`). The states of the other tabs wait in `NavState`.
//! - The top bar shows a page when at least one service has it (`Source::pages`, no request).
//!   A page has one section per service that has it.
//! - `Source::page` runs only when the user opens the page (lead decision 96). A page seen
//!   before is shown again as it was, without a request.
//! - `Esc` on the home view (the home or a page) stays there (UX-NAV-BAR2, REQ-UX-060 (6)):
//!   `Model::escape`. Above it (details, search), `Esc` goes back as before.
//! - A profile switch, a removed or an added service drops every page (they load again at the
//!   next visit) and shows the home. A service whose profile is not set yet (held at the start,
//!   or added back) has no page until `Model::load_service`; that call drops the pages too.
//!
//! For the tasks that implement `Source::page` for a real service (review N1, N2 of #257):
//! - `row_op` of a page row must not answer `RowOutcome::Refreshed` with the home: `row_done`
//!   puts those rows into the page. On `StaleRow`, fetch the page again (not the home), or
//!   change `dispatch` so that a page row's `Refreshed` reloads the page.
//! - A service whose login expired: its page fails with `NotLoggedIn` and the section shows
//!   the error, not the login prompt of the home (M5). Decide this when the real page is there.

use crate::browse::{HomeState, Job, Load, Model, Section};
use crate::browse_home::{Focus, Nav};
use crate::catalog::{CatalogError, Home};
use crate::service::{NavPage, PageError, ServiceId};
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

/// The content of the home view: None the home, else a top bar page.
pub type Tab = Option<NavPage>;

/// The top bar pages: what each service has, and the states of the tabs not shown.
#[derive(Default)]
pub struct NavState {
    /// The tab the home view shows.
    pub tab: Tab,
    /// The pages of each service (`Source::pages`).
    pages: BTreeMap<ServiceId, Vec<NavPage>>,
    /// The tabs not shown: the home while a page is shown, and the pages opened before.
    pub(crate) parked: HashMap<Tab, HomeState>,
    /// Services whose profile is not set yet (`Model::held`, `add_service`): not in any page.
    pub(crate) held: Vec<ServiceId>,
    /// The 瀏覽 menu of the top bar is open, with the keyboard highlight on this menu item
    /// (UX-NAV-BAR2, `browse_home::BarLayout`).
    pub menu: Option<usize>,
    /// The width for the top bar items (`browse_home::bar_room`). None: not drawn yet, every
    /// item fits.
    pub(crate) bar_room: Option<f32>,
    /// The window buttons are at the right end of the top bar (UX-CSD-TITLEBAR): the keyboard
    /// focus goes on to them from 設定檔.
    pub(crate) win_buttons: bool,
    /// The last logged split of the top bar (`Model::set_bar_room`).
    pub(crate) bar_line: String,
    /// The service each page with a service switch showed last (UX-NAV-SVC-SWITCH, REQ-UX-091
    /// (3)). Kept for the run.
    pub(crate) chosen: HashMap<NavPage, ServiceId>,
    /// The YouTube pages (`browse_youtube`, REQ-YT-060): the bar has the YouTube item while
    /// this is there. None on Windows and in a `--fake` directory without `youtube-home.json`.
    pub yt: Option<crate::browse_youtube::Yt>,
    /// The YouTube pages are shown instead of the home view.
    pub youtube_on: bool,
}

impl NavState {
    /// A page was opened (shown or not).
    pub fn has_pages(&self) -> bool {
        self.parked.keys().any(|t| t.is_some())
    }

    /// The pages of the top bar for `services`: those that one of them has, in `NavPage` order.
    pub fn available(&self, services: &[ServiceId]) -> Vec<NavPage> {
        NavPage::ALL.into_iter().filter(|k| !self.services_of(*k, services).is_empty()).collect()
    }

    /// The services of `services` that have page `kind`, in the given order.
    pub fn services_of(&self, kind: NavPage, services: &[ServiceId]) -> Vec<ServiceId> {
        services.iter().copied().filter(|s| !self.held.contains(s) && self.pages.get(s).is_some_and(|p| p.contains(&kind))).collect()
    }
}

/// An empty view state with one loading section per service of `services`.
pub(crate) fn new_state(services: &[ServiceId], now: Instant) -> HomeState {
    let sections = services.iter().map(|&service| Section { service, load: Load::Loading, since: now, expired: None }).collect();
    HomeState { sections, rows: Vec::new(), focus: 0, scroll: 0.0, top: 0, moved: false, view_h: crate::browse::VIEW_H, vis_cols: 5, row_h: crate::browse::ROW_H, grid_h: crate::browse::GRID_H, head: Default::default(), switch: None, mix: Default::default() }
}

impl Model {
    /// The pages `service` has (`Source::pages`, at the start).
    pub fn set_pages(&mut self, service: ServiceId, pages: Vec<NavPage>) {
        self.nav.pages.insert(service, pages);
    }

    /// The state of the home tab, shown or not.
    pub fn home_tab(&self) -> &HomeState {
        match self.nav.tab {
            None => &self.home,
            Some(_) => self.nav.parked.get(&None).unwrap_or(&self.home),
        }
    }

    /// The services of the window (the sections of the home tab), in `ServiceId` order.
    pub fn home_services(&self) -> Vec<ServiceId> {
        self.home_tab().sections.iter().map(|s| s.service).collect()
    }

    /// The top bar pages: those of the services of the window.
    pub fn nav_pages(&self) -> Vec<NavPage> {
        self.nav.available(&self.home_services())
    }

    /// Show `tab` in the home view; the state shown before waits in `NavState`.
    pub(crate) fn switch_tab(&mut self, tab: Tab, now: Instant) -> bool {
        if self.nav.tab == tab {
            return false;
        }
        let new = match self.nav.parked.remove(&tab) {
            Some(s) => s,
            None => new_state(&[], now),
        };
        let mut old = std::mem::replace(&mut self.home, new);
        // Back on it later, the focus is on its rows (not on a top bar item, review N3).
        old.head.focus = None;
        self.nav.parked.insert(self.nav.tab, old);
        self.nav.tab = tab;
        true
    }

    /// Run `f` with the state of `tab` as `self.home` (a reply for a tab not shown). None: the
    /// tab has no state any more (its reply is dropped).
    pub(crate) fn with_tab<R>(&mut self, tab: Tab, f: impl FnOnce(&mut Model) -> R) -> Option<R> {
        if self.nav.tab == tab {
            return Some(f(self));
        }
        let state = self.nav.parked.remove(&tab)?;
        let shown = std::mem::replace(&mut self.home, state);
        let r = f(self);
        let state = std::mem::replace(&mut self.home, shown);
        self.nav.parked.insert(tab, state);
        Some(r)
    }

    /// A page item of the top bar (click or `Enter`): close the pages above the home view, then
    /// show page `kind` at its top. The first time, its sections load (`Source::page`).
    pub fn open_page(&mut self, kind: NavPage, now: Instant) {
        let services = self.nav.services_of(kind, &self.home_services());
        if services.is_empty() {
            self.log(now, format!("page={} not shown: no service has it", kind.name()));
            return;
        }
        while self.stack.len() > 1 {
            self.back_now(now);
        }
        let first = self.nav.tab != Some(kind) && self.nav.parked.get(&Some(kind)).is_none_or(|s| s.sections.is_empty());
        // A page of 2 services or more shows one at a time (UX-NAV-SVC-SWITCH).
        // In merged mode 我的清單 is one list of the services with a filter, not the switch
        // (UX-MERGED-LIST): every service is asked for at once.
        let merged_list = kind == NavPage::My && self.view_mode == crate::browse_settings::ViewMode::Merged;
        let multi = crate::browse_switch::has_switch(kind) && services.len() >= 2 && !merged_list;
        let selected = if multi { self.switch_first(kind, &services) } else { services[0] };
        if first {
            let mut state = new_state(&services, now);
            if multi {
                crate::browse_switch::setup(&mut state, &services, selected);
            }
            self.nav.parked.insert(Some(kind), state);
        }
        self.switch_tab(Some(kind), now);
        self.scroll_to(0.0);
        self.home.focus = 0;
        self.home.head.focus = None;
        if first {
            let names: Vec<&str> = services.iter().map(|s| s.name()).collect();
            self.log(now, format!("page={} open services={}", kind.name(), names.join(",")));
            // With the switch, only the service shown is asked for (REQ-UX-091 (4)).
            for service in services.into_iter().filter(|s| !multi || *s == selected) {
                self.send(Job::Page { service, kind }, false);
            }
        } else {
            let rows = self.home.rows.len();
            self.log(now, format!("page={} shown rows={rows}", kind.name()));
        }
        // The merged pages (UX-MERGED-PAGES): all the services of the page, no switch.
        self.switch_sync();
    }

    /// `Esc` (UX-NAV-BAR2, REQ-UX-060 (6)): close the 瀏覽 menu when it is open; else back from
    /// the details or search page; on the home view (the home or a page) stay there.
    pub fn escape(&mut self, now: Instant) {
        if self.nav.menu.is_some() {
            self.menu_close("esc", now);
        } else if self.feed_menu_close("esc", now) {
            // The 類型 menu of 節目 or 電影 closed (UX-NAV-GENRE); the page stays.
        } else if self.stack.len() > 1 {
            self.back(now);
        } else {
            let tab = self.nav.tab.map_or("home", NavPage::name);
            self.log(now, format!("page={tab} esc stay"));
        }
    }

    /// The window buttons of the top bar are shown or not (UX-CSD-TITLEBAR). A keyboard focus on
    /// one that goes (fullscreen) moves to 設定檔: `Enter` must not press a button nobody sees.
    pub(crate) fn set_win_buttons(&mut self, on: bool) {
        self.nav.win_buttons = on;
        if !on && matches!(self.home.head.focus, Some(Focus::Nav(Nav::Window(_)))) {
            self.home.head.focus = Some(Focus::Nav(Nav::Profile));
        }
    }

    /// The home item of the top bar: the home in the home view.
    pub fn show_home_tab(&mut self, now: Instant) {
        if self.switch_tab(None, now) {
            self.log(now, "page=home shown");
        }
    }

    /// A profile switch, or a service removed or added: the home in the home view, and every
    /// page goes (it loads again at its next visit). Replies of the pages in flight are
    /// dropped by their generation.
    pub(crate) fn nav_reset(&mut self, now: Instant) {
        // The person and genre pages of the details links go first (UX-DETAIL-LINKS).
        self.close_links(now);
        self.show_home_tab(now);
        if !self.nav.parked.is_empty() {
            self.nav.parked.clear();
            self.log(now, "pages dropped");
        }
        self.drop_page_replies();
    }

    /// The reply of `Source::page` for page `kind` of `service`. Runs with the state of the page
    /// as `self.home` (`with_tab`).
    pub(crate) fn page_done(&mut self, service: ServiceId, kind: NavPage, r: Result<Home, PageError>, now: Instant) {
        let Some(since) = self.home.sections.iter().find(|s| s.service == service).map(|s| s.since) else { return };
        match r {
            Ok(h) => {
                let was_empty = self.home.rows.is_empty();
                self.set_rows(service, h, None);
                if let Some(sec) = self.home.sections.iter_mut().find(|s| s.service == service) {
                    sec.load = Load::Ready;
                }
                if was_empty || !self.home.moved {
                    self.home.focus = 0;
                    self.scroll_to(0.0);
                }
                let n = self.rows_of(service).len();
                self.log(now, format!("page={} ready ms={} service={} rows={n}", kind.name(), now.saturating_duration_since(since).as_millis(), service.name()));
            }
            Err(PageError::Unsupported) => {
                // `pages` said yes: no section for it here.
                self.home.sections.retain(|s| s.service != service);
                self.log(now, format!("page={} service={} unsupported", kind.name(), service.name()));
                // No section left: back to the home when the page is shown. A page not shown
                // stays empty and loads again at its next visit (`open_page`).
                if self.home.sections.is_empty() && self.home.switch.is_none() && self.nav.tab == Some(kind) {
                    self.show_home_tab(now);
                    self.nav.parked.remove(&Some(kind));
                }
            }
            // The login expired: the bar of the section, not an error box (REQ-MSV-040 (3)).
            Err(PageError::Failed(CatalogError::NotLoggedIn(_))) => {
                if let Some(sec) = self.home.sections.iter_mut().find(|s| s.service == service) {
                    sec.load = Load::Ready;
                }
                self.mark_expired(service, "page", now);
            }
            Err(PageError::Failed(e)) => {
                if let Some(sec) = self.home.sections.iter_mut().find(|s| s.service == service) {
                    sec.load = Load::Failed(crate::browse::failed_text(&e));
                }
                self.log(now, format!("error page={} service={} retry ({e})", kind.name(), service.name()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browse::{fake_page_file, run_job, Dir, Done, FakeSource, PageKind, Sources};
    use crate::browse_home::Nav;
    use crate::service::Source;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::Duration;

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse")
    }

    fn no_delay(mut f: FakeSource) -> FakeSource {
        f.delay = Duration::ZERO;
        f.fail.clear();
        f
    }

    fn sources(dir: &Path) -> Sources {
        let nf: Arc<dyn Source> = Arc::new(no_delay(FakeSource::load(dir).unwrap()));
        let ds: Arc<dyn Source> = Arc::new(no_delay(FakeSource::load_disney(dir).unwrap().unwrap()));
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

    /// The home of both fakes, with the pages of each (as `browse::run` sets them).
    fn ready(srcs: &Sources) -> (Model, Instant) {
        let t = Instant::now();
        let services: Vec<ServiceId> = srcs.keys().copied().collect();
        let mut m = Model::new(&services, t);
        for (s, src) in srcs {
            m.set_pages(*s, src.pages());
        }
        settle(&mut m, srcs, t);
        (m, t)
    }

    fn row_names(m: &Model) -> Vec<(ServiceId, String)> {
        m.home.rows.iter().map(|r| (r.service, r.row.name.clone())).collect()
    }

    /// The fixture rows of page file `file` (names only).
    fn file_rows(file: &str) -> Vec<String> {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(fixtures().join(file)).unwrap()).unwrap();
        v["rows"].as_array().unwrap().iter().map(|r| r["name"].as_str().unwrap().to_string()).collect()
    }

    /// A copy of the fixtures without `drop` (files only, no subdirectories but the images).
    fn fixtures_without(drop: &[&str], tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("omniplay-uxnavbar-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for e in std::fs::read_dir(fixtures()).unwrap() {
            let e = e.unwrap();
            let name = e.file_name().into_string().unwrap();
            if e.file_type().unwrap().is_file() && name.ends_with(".json") && !drop.contains(&name.as_str()) {
                std::fs::copy(e.path(), dir.join(&name)).unwrap();
            }
        }
        dir
    }

    #[test]
    fn fake_pages_from_files() {
        let srcs = sources(&fixtures());
        assert_eq!(srcs[&ServiceId::Netflix].pages(), NavPage::ALL.to_vec());
        assert_eq!(srcs[&ServiceId::Disney].pages(), [NavPage::Shows, NavPage::Movies, NavPage::My]);
        assert_eq!(srcs[&ServiceId::Disney].page(NavPage::New, 20, 20), Err(PageError::Unsupported));
        let (m, _) = ready(&srcs);
        assert_eq!(m.nav_pages(), NavPage::ALL.to_vec());
        let labels: Vec<&str> = Nav::items(&m.nav_pages()).iter().map(|n| n.label()).collect();
        assert_eq!(labels, ["首頁", "節目", "電影", "最新熱門", "我的清單", "按照語言瀏覽", "搜尋 /", "設定檔 P"]);
    }

    /// UX-NAV-BAR2 (REQ-UX-060, lead decision 106 point 3): 8 items, no 我的頁面 and no 遊戲;
    /// 我的清單 opens `NavPage::My` with a section of each fake.
    #[test]
    fn eight_items_my_list_opens_my_page() {
        let srcs = sources(&fixtures());
        let (mut m, t) = ready(&srcs);
        let items = Nav::items(&m.nav_pages());
        let pages = [NavPage::Shows, NavPage::Movies, NavPage::New, NavPage::My, NavPage::Languages].map(Nav::Page);
        let want = [Nav::Home, pages[0], pages[1], pages[2], pages[3], pages[4], Nav::Search, Nav::Profile];
        assert_eq!(items, want);
        for n in &items {
            assert!(!n.label().contains("我的頁面") && !n.label().contains("遊戲"), "{}", n.label());
            for s in [ServiceId::Netflix, ServiceId::Disney] {
                assert!(!n.label().contains(s.label()), "{}", n.label());
            }
        }
        assert_eq!(Nav::Page(NavPage::My).label(), "我的清單");
        m.open_page(NavPage::My, t);
        settle(&mut m, &srcs, t);
        assert_eq!(m.nav.tab, Some(NavPage::My));
        // The page shows one service at a time (UX-NAV-SVC-SWITCH): the first, then the other.
        assert_eq!(m.home.sections.iter().map(|s| s.service).collect::<Vec<_>>(), [ServiceId::Netflix]);
        let want: Vec<(ServiceId, String)> = file_rows("page-my.json").into_iter().map(|n| (ServiceId::Netflix, n)).collect();
        assert_eq!(row_names(&m), want);
        m.switch_to(ServiceId::Disney, t);
        settle(&mut m, &srcs, t);
        assert_eq!(m.home.sections.iter().map(|s| s.service).collect::<Vec<_>>(), [ServiceId::Disney]);
        let want: Vec<(ServiceId, String)> = file_rows("disney-page-my.json").into_iter().map(|n| (ServiceId::Disney, n)).collect();
        assert_eq!(row_names(&m), want);
        // Only the Disney+ fake has it: 我的清單 still opens the page, with one section.
        let dir = fixtures_without(&[&fake_page_file(ServiceId::Netflix, NavPage::My)], "my");
        let srcs = sources(&dir);
        let (mut m, t) = ready(&srcs);
        assert!(Nav::items(&m.nav_pages()).contains(&Nav::Page(NavPage::My)));
        m.open_page(NavPage::My, t);
        settle(&mut m, &srcs, t);
        assert_eq!(m.home.sections.iter().map(|s| s.service).collect::<Vec<_>>(), [ServiceId::Disney]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// REQ-UX-060 (6): `Esc` on the home view stays on the page shown; above it, it goes back.
    #[test]
    fn escape_stays_on_page() {
        let srcs = sources(&fixtures());
        let (mut m, t) = ready(&srcs);
        m.escape(t);
        assert_eq!((m.nav.tab, m.page(), m.stack.len()), (None, PageKind::Home, 1));
        assert!(m.logs.iter().any(|l| l.contains("page=home esc stay")), "{:?}", m.logs);
        for kind in NavPage::ALL {
            m.open_page(kind, t);
            settle(&mut m, &srcs, t);
            m.move_focus(crate::browse::Dir::Down, t);
            let focus = m.home.focus;
            m.escape(t);
            assert_eq!((m.nav.tab, m.page(), m.stack.len(), m.home.focus), (Some(kind), PageKind::Home, 1, focus));
            assert!(m.logs.iter().any(|l| l.ends_with(&format!("page={} esc stay", kind.name()))), "{:?}", m.logs);
            // The details page above it: Esc back to the page.
            m.enter(t);
            settle(&mut m, &srcs, t);
            assert_eq!(m.page(), PageKind::Details);
            m.escape(t);
            assert_eq!((m.nav.tab, m.page()), (Some(kind), PageKind::Home));
        }
        assert!(m.out.is_empty());
    }

    #[test]
    fn no_page_without_any_service() {
        // The default `Source` (no pages): the top bar is the one of REQ-UX-002.
        let mut nav = NavState::default();
        assert!(nav.available(&[ServiceId::Netflix, ServiceId::Disney]).is_empty());
        let items = Nav::items(&[]);
        assert_eq!(items, [Nav::Home, Nav::MyList, Nav::Search, Nav::Profile]);
        // A page only one service has: shown while that service is in the window.
        nav.pages.insert(ServiceId::Disney, vec![NavPage::Movies]);
        assert_eq!(nav.available(&[ServiceId::Netflix, ServiceId::Disney]), [NavPage::Movies]);
        assert!(nav.available(&[ServiceId::Netflix]).is_empty());
        // Opening a page no service has does nothing and sends nothing.
        let srcs = sources(&fixtures());
        let (mut m, t) = ready(&srcs);
        m.set_pages(ServiceId::Netflix, Vec::new());
        m.set_pages(ServiceId::Disney, Vec::new());
        assert!(m.nav_pages().is_empty());
        m.open_page(NavPage::Shows, t);
        assert!(m.out.is_empty() && m.nav.tab.is_none());
    }

    #[test]
    fn page_file_removed_hides_item() {
        let dir = fixtures_without(&[&fake_page_file(ServiceId::Netflix, NavPage::New)], "new");
        let srcs = sources(&dir);
        let (m, _) = ready(&srcs);
        assert_eq!(m.nav_pages(), [NavPage::Shows, NavPage::Movies, NavPage::My, NavPage::Languages]);
        assert!(!Nav::items(&m.nav_pages()).contains(&Nav::Page(NavPage::New)));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// UX-NAV-LANG, REQ-UX-060 (7): without the page file of 按照語言瀏覽 the item is not in the bar,
    /// whatever `languages.json` says, and nothing fails.
    #[test]
    fn languages_page_file_removed_hides_item() {
        let dir = fixtures_without(&[&fake_page_file(ServiceId::Netflix, NavPage::Languages)], "languages");
        assert!(dir.join("languages.json").exists());
        let srcs = sources(&dir);
        let (m, _) = ready(&srcs);
        assert_eq!(m.nav_pages(), [NavPage::Shows, NavPage::Movies, NavPage::New, NavPage::My]);
        assert!(!Nav::items(&m.nav_pages()).contains(&Nav::Page(NavPage::Languages)));
        assert!(!m.failed() && !m.logs.iter().any(|l| l.contains("error")), "{:?}", m.logs);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn page_sections_of_supporting_services_only() {
        let srcs = sources(&fixtures());
        let (mut m, t) = ready(&srcs);
        let home = row_names(&m);
        // Both services have 節目: a section each, shown one at a time (UX-NAV-SVC-SWITCH).
        m.open_page(NavPage::Shows, t);
        settle(&mut m, &srcs, t);
        assert_eq!(m.nav.tab, Some(NavPage::Shows));
        assert_eq!(m.home.sections.iter().map(|s| s.service).collect::<Vec<_>>(), [ServiceId::Netflix]);
        let want: Vec<(ServiceId, String)> = file_rows("page-shows.json").into_iter().map(|n| (ServiceId::Netflix, n)).collect();
        let netflix = row_names(&m);
        m.switch_to(ServiceId::Disney, t);
        settle(&mut m, &srcs, t);
        // The Disney+ 影集 page is a grid page (UX-NAV-DSN-GRID): lines of cards with no title,
        // 7 cards in the first tab of the fake.
        let disney = row_names(&m);
        assert_eq!(netflix, want);
        assert_eq!(disney.len(), 7usize.div_ceil(m.home.vis_cols));
        assert!(disney.iter().all(|(_, n)| n.is_empty()));
        // Only the Netflix fake has 按照語言瀏覽: one section.
        m.open_page(NavPage::Languages, t);
        settle(&mut m, &srcs, t);
        assert_eq!(m.home.sections.iter().map(|s| s.service).collect::<Vec<_>>(), [ServiceId::Netflix]);
        assert!(m.home.sections.iter().all(|s| s.load == Load::Ready));
        // The page is the grid of `languages.json` (UX-NAV-LANG): its first 49 cards, in rows of the home view.
        let lang = m.lang_view().expect("the grid page");
        assert_eq!((lang.items.len(), lang.kinds.len()), (49, 3));
        assert_eq!(m.home.rows.iter().map(|r| r.row.items.len()).sum::<usize>(), 49);
        // The home is as it was, and 節目 shows again without a request.
        m.show_home_tab(t);
        assert_eq!(row_names(&m), home);
        m.open_page(NavPage::Shows, t);
        assert!(m.out.is_empty());
        // The page shows the service chosen last (Disney+), as it was.
        assert_eq!(row_names(&m).len(), 7usize.div_ceil(m.home.vis_cols));
        m.switch_to(ServiceId::Netflix, t);
        assert!(m.out.is_empty());
        assert_eq!(row_names(&m), want);
    }

    #[test]
    fn page_rows_load_more_into_their_page() {
        // Without `languages.json` 按照語言瀏覽 is the rows of its page file (UX-NAV-LANG).
        let srcs = sources(&fixtures_without(&["languages.json"], "rows"));
        let (mut m, t) = ready(&srcs);
        m.open_page(NavPage::Languages, t);
        settle(&mut m, &srcs, t);
        // Row 0 of 按照語言瀏覽 has 22 titles, 20 at first (the Netflix 節目 and 電影 pages are genre pages whose rows do not page, UX-NAV-GENRE).
        assert_eq!((m.home.rows[0].row.items.len(), m.home.rows[0].row.length), (20, 22));
        for _ in 0..16 {
            m.move_focus(Dir::Right, t);
        }
        let job = m.out.iter().find(|(j, _)| matches!(j, Job::PageRow { .. })).cloned();
        assert!(matches!(job, Some((Job::PageRow { kind: NavPage::Languages, index: 0, from: 20, .. }, _))), "{job:?}");
        // The reply comes after the user went back to the home: it goes to the page.
        let home_first = m.home_tab().rows[0].row.items.len();
        m.show_home_tab(t);
        settle(&mut m, &srcs, t);
        assert_eq!(m.home.rows[0].row.items.len(), home_first);
        m.open_page(NavPage::Languages, t);
        let r = &m.home.rows[0];
        assert!(r.row.items.len() > 20 && !r.loading, "{}", r.row.items.len());
        assert_eq!(r.row.items[20].id, "81110");
    }

    #[test]
    fn home_reply_while_page_shown_goes_to_home() {
        let srcs = sources(&fixtures());
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        for (s, src) in &srcs {
            m.set_pages(*s, src.pages());
        }
        // The homes are still loading when 電影 opens.
        let homes = std::mem::take(&mut m.out);
        m.open_page(NavPage::Movies, t);
        settle(&mut m, &srcs, t);
        for (job, pgen) in homes {
            let reply = run_job(srcs[&job.service()].as_ref(), &job);
            m.apply(Done { job, pgen, reply }, t);
        }
        assert_eq!(m.nav.tab, Some(NavPage::Movies));
        // The Netflix rows, then the lines of the 31 cards of the first tab of the Disney+ grid.
        assert_eq!(row_names(&m).len(), file_rows("page-movies.json").len());
        m.switch_to(ServiceId::Disney, t);
        settle(&mut m, &srcs, t);
        assert_eq!(row_names(&m).len(), 31usize.div_ceil(m.home.vis_cols));
        assert!(m.home_tab().sections.iter().all(|s| s.load == Load::Ready));
        assert!(!m.home_tab().rows.is_empty());
    }

    #[test]
    fn profile_switch_drops_pages() {
        let srcs = sources(&fixtures());
        let (mut m, t) = ready(&srcs);
        m.open_page(NavPage::Shows, t);
        // A page reply in flight is dropped after the switch.
        let inflight = std::mem::take(&mut m.out);
        m.profile_changed(ServiceId::Netflix, t);
        assert_eq!(m.nav.tab, None);
        for (job, pgen) in inflight {
            let reply = run_job(srcs[&job.service()].as_ref(), &job);
            m.apply(Done { job, pgen, reply }, t);
        }
        settle(&mut m, &srcs, t);
        assert_eq!(m.nav.tab, None);
        // The page loads again at its next visit.
        m.open_page(NavPage::Shows, t);
        assert_eq!(m.out.len(), 1, "only the service shown is asked for");
        settle(&mut m, &srcs, t);
        assert!(m.home.sections.iter().all(|s| s.load == Load::Ready));
    }

    /// Review F1 of #257: a service whose profile is not set yet (held) has no page; its
    /// `load_service` while a page is shown leaves no section loading and drops the page.
    #[test]
    fn held_service_has_no_page_until_loaded() {
        let srcs = sources(&fixtures());
        let t = Instant::now();
        let both = [ServiceId::Netflix, ServiceId::Disney];
        let mut m = Model::held(&both, &both, t);
        for (s, src) in &srcs {
            m.set_pages(*s, src.pages());
        }
        // Both held: no page in the top bar, opening one sends nothing.
        assert!(m.nav_pages().is_empty());
        m.open_page(NavPage::Shows, t);
        assert!(m.out.is_empty() && m.nav.tab.is_none());
        // Disney+ is set first: 節目 has only its section, no `Job::Page` for Netflix.
        m.load_service(ServiceId::Disney, t);
        settle(&mut m, &srcs, t);
        assert_eq!(m.nav_pages(), [NavPage::Shows, NavPage::Movies, NavPage::My]);
        m.open_page(NavPage::Shows, t);
        assert!(m.out.iter().all(|(j, _)| matches!(j, Job::Page { service: ServiceId::Disney, .. })), "{:?}", m.out);
        settle(&mut m, &srcs, t);
        assert_eq!(m.home.sections.iter().map(|s| s.service).collect::<Vec<_>>(), [ServiceId::Disney]);
        // Netflix is set while the page is shown: the page goes, the home section of Netflix
        // loads (not a page section), and no section stays loading.
        let t2 = t + Duration::from_millis(250);
        m.load_service(ServiceId::Netflix, t2);
        assert_eq!(m.nav.tab, None);
        assert_eq!(m.home.sections.iter().find(|s| s.service == ServiceId::Netflix).map(|s| s.since), Some(t2));
        settle(&mut m, &srcs, t2);
        assert!(m.home.sections.iter().all(|s| s.load == Load::Ready));
        // 節目 again: read again, now with a Netflix section too.
        m.open_page(NavPage::Shows, t2);
        let sent: Vec<ServiceId> = m.out.iter().map(|(j, _)| j.service()).collect();
        assert_eq!(sent, [ServiceId::Netflix], "the switch shows Netflix first and asks for it only");
        settle(&mut m, &srcs, t2);
        assert!(m.home.sections.iter().all(|s| s.load == Load::Ready));
        assert_eq!(m.switch_items(), Some(vec![ServiceId::Netflix, ServiceId::Disney]));
    }

    #[test]
    fn home_focus_back_on_rows() {
        let srcs = sources(&fixtures());
        let (mut m, t) = ready(&srcs);
        m.home.head.focus = Some(crate::browse_home::Focus::Nav(Nav::Page(NavPage::Shows)));
        m.open_page(NavPage::Shows, t);
        m.profile_changed(ServiceId::Disney, t);
        assert_eq!((m.nav.tab, m.home.head.focus), (None, None));
    }

    /// UX-RELOGIN-VISIBLE (REQ-MSV-040 (3)): a page of the top bar says "not logged in": the
    /// section goes to the expired state in every tab, with no error box (`Load::Failed`), no
    /// screen, no request; the titles of the home stay; one log line.
    #[test]
    fn page_not_logged_in_is_the_expired_bar() {
        let srcs = sources(&fixtures());
        let (mut m, t) = ready(&srcs);
        let home_rows = row_names(&m);
        m.open_page(NavPage::Shows, t);
        m.switch_to(ServiceId::Disney, t);
        let (job, pgen) = m.out.iter().find(|(j, _)| j.service() == ServiceId::Disney).cloned().unwrap();
        m.out.clear();
        let nli = || crate::browse::Reply::Page(Err(PageError::Failed(CatalogError::NotLoggedIn("disney"))));
        m.apply(Done { job: job.clone(), pgen, reply: nli() }, t);
        let sec = m.home.sections.iter().find(|s| s.service == ServiceId::Disney).unwrap();
        assert_eq!((sec.load.clone(), sec.expired.is_some()), (Load::Ready, true));
        assert!(!m.failed(), "no error box, no retry");
        assert!(m.relogin.is_none() && m.out.is_empty(), "{:?}", m.out);
        // The home tab, parked now, shows the bar too, with its titles.
        let home = m.home_tab();
        assert!(home.sections.iter().any(|s| s.service == ServiceId::Disney && s.expired.is_some()));
        assert!(home.sections.iter().all(|s| s.service != ServiceId::Netflix || s.expired.is_none()));
        let n = |m: &Model| m.logs.iter().filter(|l| l.contains("login expired service=disney part=page")).count();
        assert_eq!(n(&m), 1, "{:?}", m.logs);
        // Again: no second line.
        m.apply(Done { job, pgen, reply: nli() }, t);
        assert_eq!(n(&m), 1);
        m.show_home_tab(t);
        assert_eq!(row_names(&m), home_rows);
    }

    #[test]
    fn failed_page_retries_its_page() {
        let srcs = sources(&fixtures());
        let (mut m, t) = ready(&srcs);
        m.open_page(NavPage::New, t);
        let (job, pgen) = m.out.pop().unwrap();
        m.apply(Done { job, pgen, reply: crate::browse::Reply::Page(Err(PageError::Failed(crate::catalog::CatalogError::Network))) }, t);
        assert!(m.failed());
        m.retry("test", t);
        assert!(matches!(m.out.as_slice(), [(Job::Page { kind: NavPage::New, service: ServiceId::Netflix }, _)]));
        settle(&mut m, &srcs, t);
        assert!(!m.failed());
        // 最新熱門 is the page of `/latest` (UX-NAV-NEW): the first rows of `latest.json` are its page.
        assert_eq!(row_names(&m).len(), crate::netflix_latest::CACHED_ROWS.min(file_rows("latest.json").len()));
    }
}
