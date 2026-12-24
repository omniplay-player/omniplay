//! The links of the details page (UX-DETAIL-LINKS, REQ-UX-087, `docs/design/UX-DETAIL-LINKS.md`):
//! a name of the cast, a director, a writer, a genre or a trait opens a page of its service.
//!
//! - A person (cast, director, writer) opens a person page (`PageKind::Person`): a grid of the
//!   titles the service lists for the person, no loading of more (`Source::person`).
//! - A genre or a trait opens a genre page: the rows of `Source::genre`, more rows when the
//!   page is scrolled to its end (`Source::genre_more`). The page is a `Home` entry of the page
//!   stack, shown by the home view with the state of its own tab (`NavPage::Genre`): the rows,
//!   cards, hover card, scroll and focus are those of the home (REQ-UX-087 (3)). The tab it was
//!   opened from waits in `NavState` as for every top bar page.
//! - The page opens when its first reply is there. Until then the details page stays and takes
//!   other input; a failed request leaves it where it is with one log line (REQ-UX-087 (6)).
//!   A new click replaces the request in flight; a reply for a click that is not the last one,
//!   or for a page that is not the details page any more, is dropped.
//! - The details page it came from waits under the new page (`Model::details_prev`) and comes
//!   back as it was, scroll position and keyboard focus included (`Model::back`).
//! - Log lines have no name, no id and no title: `page=<person|genre> open ...` has counts only.

use crate::browse::{Dir, HomeState, Job, Load, Model, PageKind, RowState, Section};
use crate::browse_nav::new_state;
use crate::catalog::{GenreMore, GenrePage, PersonPage, TitleRef};
use crate::service::{NavPage, PageError, ServiceId};
use std::time::Instant;

/// What a link of the details page is (REQ-UX-087): the kind of the id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkKind {
    /// A cast member, director or writer: a person page.
    Person,
    /// A genre of the title: a genre page.
    Genre,
    /// A trait of the title (`moodTags[]`, 節目性質 or 電影性質): a genre page too, with the
    /// id of the trait.
    Mood,
}

impl LinkKind {
    /// The name in the log and in `[ui] detail link kind=<name>`.
    pub fn name(self) -> &'static str {
        match self {
            LinkKind::Person => "person",
            LinkKind::Genre => "genre",
            LinkKind::Mood => "mood",
        }
    }
}

/// A link of a details page: its kind and the id the service gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageLink {
    pub kind: LinkKind,
    pub id: u64,
}

/// The person page that is open, one per `PageKind::Person` of the page stack.
#[derive(Debug)]
pub struct PersonState {
    pub service: ServiceId,
    /// The name for the heading. Never logged.
    pub name: String,
    pub items: Vec<TitleRef>,
    /// The focused card.
    pub focus: usize,
    /// The first visible card line (`PersonState::lines`).
    pub top: usize,
    /// Cards in a line and lines in view, set by the drawing of the last frame.
    pub cols: usize,
    pub view_lines: usize,
}

impl PersonState {
    /// The number of card lines.
    pub fn lines(&self) -> usize {
        self.items.len().div_ceil(self.cols.max(1))
    }

    /// Scroll so the focused card's line is in view.
    pub fn show_focus(&mut self) {
        let line = self.focus / self.cols.max(1);
        let view = self.view_lines.max(1);
        if line < self.top {
            self.top = line;
        } else if line >= self.top + view {
            self.top = line + 1 - view;
        }
        self.top = self.top.min(self.lines().saturating_sub(view));
    }
}

/// The genre page that is open, one per genre `Home` entry of the page stack.
struct GenreEntry {
    serial: u64,
    service: ServiceId,
    /// `Model::stack.len()` with the page on top: the entry the page is.
    depth: usize,
    /// The view state the page replaced: the tab it was opened from (`prev_tab`) is parked in
    /// `NavState`; `displaced` is the state of another genre page when this one was opened from a
    /// details page over it.
    prev_tab: Option<NavPage>,
    displaced: Option<HomeState>,
    /// Where `genre_more` goes on. None: the last sections.
    more: Option<GenreMore>,
    /// A `GenreMore` request is in flight.
    busy: bool,
    /// Rank of the next section (the rows keep their order).
    rank: usize,
    /// The heading of the page: the name of the genre or trait link. Never logged.
    name: String,
}

/// The link pages of a window (`Model::links`).
#[derive(Default)]
pub struct Links {
    serial: u64,
    /// The click whose request is in flight: its serial and the title of the details page.
    /// Without a title (None): the click is a pick of the 類型 menu of a 節目 or 電影 page.
    pending: Option<(u64, Option<crate::service::TitleKey>)>,
    /// The name of the clicked link: the heading of the genre page. Never logged.
    pending_name: String,
    pub persons: Vec<PersonState>,
    genres: Vec<GenreEntry>,
    /// The link of the last press, for the `[ui] detail link` line (`take_pressed`).
    pressed: Option<PageLink>,
}

impl Links {
    /// The page at stack depth `depth` is a genre page.
    pub fn is_genre_at(&self, depth: usize) -> bool {
        self.genres.last().is_some_and(|g| g.depth == depth)
    }

    /// The heading of the genre page on top (its name), when the page on top is one.
    pub fn genre_name(&self) -> Option<&str> {
        self.genres.last().map(|g| g.name.as_str())
    }

    /// No link page is open.
    pub fn is_empty(&self) -> bool {
        self.persons.is_empty() && self.genres.is_empty()
    }

    /// The link pressed since the last call (for `NFVIEW_UI_LAYOUT=1`: `[ui] detail link
    /// kind=<kind> id=<id>`, REQ-UX-087). The id is a number of the service, never a name.
    pub fn take_pressed(&mut self) -> Option<PageLink> {
        self.pressed.take()
    }

    /// The open person page: the top of the stack, else the last one opened (the one a details
    /// page over it waits for).
    pub fn person(&self) -> Option<&PersonState> {
        self.persons.last()
    }
}

impl Model {
    /// Link `i` of the details page (a click or `Enter`, REQ-UX-087 (1), (2), (6)): its page is
    /// asked for, and opens when the reply is there. The details page stays until then.
    pub fn link_press(&mut self, i: usize, now: Instant) {
        if self.page() != PageKind::Details {
            return;
        }
        let Some(d) = self.details.as_mut() else { return };
        d.link_focus = Some(i);
        d.list_focus = false;
        d.trailer_focus = false;
        d.more_focus = false;
        d.season_focus = false;
        d.card_focus = None;
        let key = d.key.clone();
        let Some((link, name)) = crate::browse_details::page_link_names(d).get(i).cloned() else { return };
        self.links.pending_name = name;
        self.links.serial += 1;
        let serial = self.links.serial;
        self.links.pending = Some((serial, Some(key.clone())));
        self.bump(crate::browse::Slot::Link);
        self.links.pressed = Some(link);
        self.log(now, format!("details link kind={} index={i}", link.kind.name()));
        let service = key.service;
        match link.kind {
            LinkKind::Person => self.send(Job::Person { service, id: link.id, serial }, false),
            LinkKind::Genre | LinkKind::Mood => self.send(Job::Genre { service, id: link.id, serial }, false),
        }
    }

    /// A genre picked in the 類型 menu of a 節目 or 電影 page (UX-NAV-GENRE): its page is asked
    /// for, and opens when the reply is there, as the page of a genre link (`genre_done`). The
    /// page the menu is on stays until then.
    pub(crate) fn link_menu_genre(&mut self, service: ServiceId, id: u64, name: String, now: Instant) {
        self.links.pending_name = name;
        self.links.serial += 1;
        let serial = self.links.serial;
        self.links.pending = Some((serial, None));
        self.bump(crate::browse::Slot::Link);
        self.links.pressed = Some(PageLink { kind: LinkKind::Genre, id });
        self.log(now, "menu genre link");
        self.send(Job::Genre { service, id, serial }, false);
    }

    /// `Enter` on the focused link of the details page (REQ-UX-087 (5)).
    pub fn link_enter(&mut self, now: Instant) {
        if let Some(i) = self.details.as_ref().and_then(|d| d.link_focus) {
            self.link_press(i, now);
        }
    }

    /// `←` `→` on a focused link (REQ-UX-087 (5)): the link before or after it in the order of
    /// `page_links`; the ends stay. Log `details focus=link index=<i>`.
    pub fn link_step(&mut self, forward: bool, now: Instant) {
        let Some(d) = self.details.as_mut() else { return };
        let Some(i) = d.link_focus else { return };
        let n = crate::browse_details::page_links(d).len();
        let to = if forward { (i + 1).min(n.saturating_sub(1)) } else { i.saturating_sub(1) };
        if to == i {
            return;
        }
        d.link_focus = Some(to);
        self.log(now, format!("details focus=link index={to}"));
        self.details_reveal(now);
    }

    /// The click is still the last one, and the details page it came from is the page.
    fn link_pending(&mut self, serial: u64, service: ServiceId) -> bool {
        let ok = match &self.links.pending {
            Some((s, Some(k))) if *s == serial => k.service == service && self.page() == PageKind::Details && self.details.as_ref().is_some_and(|d| d.key == *k),
            // A pick of the 類型 menu: the 節目 or 電影 page it was picked on is still the page.
            Some((s, None)) if *s == serial => self.stack.len() == 1 && crate::browse_feed::is_feed_tab(self.nav.tab) && self.home.head.feeds.contains_key(&service),
            _ => false,
        };
        if ok {
            self.links.pending = None;
        }
        ok
    }

    /// The details page goes under the page that opens: it comes back as it was (`back`).
    fn link_suspend(&mut self) {
        self.bump(crate::browse::Slot::Details);
        self.bump(crate::browse::Slot::Episodes);
        if let Some(d) = self.details.take() {
            self.details_prev.push(d);
        }
    }

    /// The reply of `Source::person`.
    pub(crate) fn person_done(&mut self, service: ServiceId, _id: u64, serial: u64, r: Result<PersonPage, PageError>, now: Instant) {
        if !self.link_pending(serial, service) {
            self.log(now, "drop reply of a link that is not open");
            return;
        }
        match r {
            Ok(p) => {
                self.link_suspend();
                self.stack.push(PageKind::Person);
                let n = p.items.len();
                self.links.persons.push(PersonState { service, name: p.name, items: p.items, focus: 0, top: 0, cols: 5, view_lines: 3 });
                self.log(now, format!("page=person open items={n}"));
            }
            Err(e) => {
                if matches!(e, PageError::Failed(crate::catalog::CatalogError::NotLoggedIn(_))) {
                    self.mark_expired(service, "page", now);
                }
                self.log(now, format!("error page=person ({e})"));
            }
        }
    }

    /// The person page closed (`Model::back`): the details page under it comes back.
    pub(crate) fn person_closed(&mut self, now: Instant) {
        self.links.persons.pop();
        self.bump(crate::browse::Slot::Link);
        self.links_back(now, "person");
    }

    /// After a link page closed: the details page under it comes back as it was, and the log
    /// line names the page now on top.
    fn links_back(&mut self, now: Instant, left: &str) {
        if self.stack.last() == Some(&PageKind::Details) {
            self.details_resume(now);
        }
        let _ = left;
    }

    /// An arrow key on the person page: the card next to the focused one, as the search results.
    pub(crate) fn person_move(&mut self, dir: Dir, now: Instant) {
        let Some(p) = self.links.persons.last_mut() else { return };
        let (n, cols) = (p.items.len(), p.cols.max(1));
        if n == 0 {
            return;
        }
        let f = p.focus.min(n - 1);
        let to = match dir {
            Dir::Left => f.saturating_sub(1),
            Dir::Right => (f + 1).min(n - 1),
            Dir::Up => f.checked_sub(cols).unwrap_or(f),
            Dir::Down => (f + cols).min(n - 1),
        };
        if to != p.focus {
            p.focus = to;
            p.show_focus();
            self.log(now, format!("focus page=person card={to}"));
        }
    }

    /// `Enter` on the focused card of the person page: its details page opens over this page.
    pub(crate) fn person_enter(&mut self, now: Instant) {
        let Some(p) = self.links.persons.last() else { return };
        let Some(t) = p.items.get(p.focus).cloned() else { return };
        let service = p.service;
        self.open_details(service, t, now);
    }

    /// A click on card `i` of the person page.
    pub fn person_click(&mut self, i: usize, now: Instant) {
        let Some(p) = self.links.persons.last_mut() else { return };
        if i >= p.items.len() {
            return;
        }
        p.focus = i;
        self.person_enter(now);
    }

    /// The reply of `Source::genre`: the genre page opens as a `Home` entry of the stack, with
    /// the rows of the reply as the rows of its tab.
    pub(crate) fn genre_done(&mut self, service: ServiceId, _id: u64, serial: u64, r: Result<GenrePage, PageError>, now: Instant) {
        if !self.link_pending(serial, service) {
            self.log(now, "drop reply of a link that is not open");
            return;
        }
        let page = match r {
            Ok(p) => p,
            Err(e) => {
                if matches!(e, PageError::Failed(crate::catalog::CatalogError::NotLoggedIn(_))) {
                    self.mark_expired(service, "page", now);
                }
                self.log(now, format!("error page=genre ({e})"));
                return;
            }
        };
        self.link_suspend();
        let prev_tab = self.nav.tab;
        let mut state = new_state(&[service], now);
        state.sections = vec![Section { service, load: Load::Ready, since: now, expired: None }];
        let displaced = if prev_tab == Some(NavPage::Genre) {
            // Over a details page over another genre page: that page's state waits here.
            Some(std::mem::replace(&mut self.home, state))
        } else {
            self.nav.parked.insert(Some(NavPage::Genre), state);
            self.switch_tab(Some(NavPage::Genre), now);
            None
        };
        self.stack.push(PageKind::Home);
        let rank = page.home.rows.len();
        self.set_rows(service, page.home, None);
        self.home.focus = 0;
        self.home.head.focus = None;
        self.home.moved = false;
        self.scroll_to(0.0);
        let n = self.home.rows.len();
        let name = std::mem::take(&mut self.links.pending_name);
        self.links.genres.push(GenreEntry { serial, service, depth: self.stack.len(), prev_tab, displaced, more: page.more, busy: false, rank, name });
        self.log(now, format!("page=genre open rows={n}"));
        self.log_focus(now);
    }

    /// The genre page closed (`Model::back`): the view state of the tab it was opened from (or
    /// of the genre page under the details page it was opened over) is back.
    pub(crate) fn genre_closed(&mut self, now: Instant) {
        let Some(g) = self.links.genres.pop() else { return };
        self.bump(crate::browse::Slot::Link);
        match g.displaced {
            Some(s) => self.home = s,
            None => {
                // A top bar item may have shown another tab already (`open_page`, the home item).
                if self.nav.tab == Some(NavPage::Genre) {
                    self.switch_tab(g.prev_tab, now);
                }
                self.nav.parked.remove(&Some(NavPage::Genre));
            }
        }
        self.links_back(now, "genre");
    }

    /// Every frame of a genre page: when the rows in view reach the last row and the page has
    /// more sections, ask for them (REQ-UX-087 (3), REQ-UX-060 (1)). One request at a time.
    pub fn genre_check(&mut self, now: Instant) {
        if self.page() != PageKind::Home || self.nav.tab != Some(NavPage::Genre) {
            return;
        }
        let rows_in_view = (self.home.view_h / self.home.row_h.max(1.0)).ceil() as usize;
        let near_end = self.home.top + rows_in_view + 1 >= self.home.rows.len();
        let Some(g) = self.links.genres.last_mut().filter(|g| near_end && !g.busy) else { return };
        let Some(more) = g.more.clone() else { return };
        g.busy = true;
        let (service, serial) = (g.service, g.serial);
        self.log(now, "page=genre more");
        self.send(Job::GenreMore { service, more, serial }, false);
    }

    /// The reply of `Source::genre_more`: its rows are added under the rows of the page. A
    /// failure keeps the rows and stops asking (the page shows what it has, one log line).
    pub(crate) fn genre_more_done(&mut self, service: ServiceId, serial: u64, r: Result<GenrePage, PageError>, now: Instant) {
        let on_top = self.nav.tab == Some(NavPage::Genre) && self.links.genres.last().is_some_and(|g| g.serial == serial);
        if !on_top {
            self.log(now, "drop reply of a link that is not open");
            return;
        }
        let Some(g) = self.links.genres.last_mut() else { return };
        g.busy = false;
        match r {
            Ok(p) => {
                g.more = p.more;
                let mut rank = g.rank;
                let n = p.home.rows.len();
                for mut row in p.home.rows {
                    row.rank = rank;
                    rank += 1;
                    self.home.rows.push(RowState { service, next: None, row, loading: false, failed: false, col: 0, left: 0, asked: None, end_wait: false, svc: Vec::new() });
                }
                if let Some(g) = self.links.genres.last_mut() {
                    g.rank = rank;
                }
                let total = self.home.rows.len();
                self.log(now, format!("page=genre more ready rows={n} total={total}"));
            }
            Err(e) => {
                g.more = None;
                if matches!(e, PageError::Failed(crate::catalog::CatalogError::NotLoggedIn(_))) {
                    self.mark_expired(service, "page", now);
                }
                self.log(now, format!("error page=genre more ({e})"));
            }
        }
    }

    /// Test: `Enter` on the focused card of the home view.
    #[cfg(test)]
    pub(crate) fn open_focused_for_test(&mut self, now: Instant) {
        self.enter(now);
    }

    /// Close every link page (a profile switch, a service removed or added): the pages above the
    /// first details page go, the stack is the home again.
    pub(crate) fn close_links(&mut self, now: Instant) {
        self.links.pending = None;
        if self.links.is_empty() {
            return;
        }
        while self.stack.len() > 1 {
            self.back(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browse::{run_job, Done, FakeFail, FakeSource, Source};
    use crate::browse_details::{link_sets, page_links};
    use std::path::PathBuf;
    use std::time::Duration;

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse")
    }

    fn fake() -> FakeSource {
        let mut f = FakeSource::load(&fixtures()).unwrap();
        f.delay = Duration::ZERO;
        f.fail.clear();
        f
    }

    fn settle(m: &mut Model, src: &dyn Source, now: Instant) {
        while !m.out.is_empty() {
            for (job, pgen) in std::mem::take(&mut m.out) {
                let reply = run_job(src, &job);
                m.apply(Done { job, pgen, reply }, now);
            }
        }
    }

    /// The home, then the details page of title `id` (`連結測試…`), all loaded.
    fn open(f: &FakeSource, id: &str) -> (Model, Instant) {
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t);
        m.home.vis_cols = 5;
        m.home.view_h = crate::browse::VIEW_H;
        settle(&mut m, f, t);
        let item = f.search("連結測試", 0).unwrap().items.into_iter().find(|x| x.id == id).unwrap();
        m.open_details(ServiceId::Netflix, item, t);
        settle(&mut m, f, t);
        (m, t)
    }

    fn kinds(m: &Model) -> Vec<(&'static str, u64)> {
        page_links(m.details.as_ref().unwrap()).iter().map(|l| (l.kind.name(), l.id)).collect()
    }

    fn logged(m: &Model, what: &str) -> usize {
        m.logs.iter().filter(|l| l.contains(what)).count()
    }

    /// REQ-UX-087 (1), (5): the links of a movie, in the order of the keyboard focus: the right
    /// column (3 cast, 3 genres, 2 traits), then 關於 (director, writer, 13 cast, 3 genres, 2
    /// traits). A show has no director and writer. Names without an id are no links.
    #[test]
    fn links_in_page_order() {
        let f = fake();
        let (m, _) = open(&f, "90101");
        let k = kinds(&m);
        assert_eq!(k.len(), 8 + 20);
        assert_eq!(&k[..8], [("person", 7001), ("person", 7002), ("person", 7003), ("genre", 8001), ("genre", 8002), ("genre", 8003), ("mood", 8101), ("mood", 8102)]);
        assert_eq!(&k[8..12], [("person", 7101), ("person", 7102), ("person", 7001), ("person", 7002)]);
        assert_eq!(&k[8 + 2 + 13..], [("genre", 8001), ("genre", 8002), ("genre", 8003), ("mood", 8101), ("mood", 8102)]);
        let s = link_sets(m.details.as_ref().unwrap());
        assert_eq!((s.cast.len(), s.directors.len(), s.writers.len()), (13, 1, 1));
        let (m, _) = open(&f, "90102");
        assert_eq!(kinds(&m).len(), (3 + 2 + 1) + (5 + 2 + 1), "a show: no director, no writer");
        let (m, _) = open(&f, "90103");
        assert!(kinds(&m).is_empty(), "no ids: text");
        let s = link_sets(m.details.as_ref().unwrap());
        assert_eq!(s.cast.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["林測試", "陳範例", "王假名"]);
    }

    /// REQ-UX-087 (1), (4), (6): a click on a name asks for the person page and the details page
    /// stays; the reply opens the page over it; `Esc` brings the details page back as it was,
    /// then the home. The log has no name and no id.
    #[test]
    fn person_page_opens_and_esc_returns() {
        let f = fake();
        let (mut m, t) = open(&f, "90101");
        m.details.as_mut().unwrap().ep_top = 2;
        m.link_press(0, t);
        assert!(matches!(m.out.as_slice(), [(Job::Person { id: 7001, .. }, _)]), "{:?}", m.out);
        assert_eq!((m.page(), m.details.is_some()), (PageKind::Details, true), "the page stays until the reply");
        assert_eq!(m.links.take_pressed().map(|l| (l.kind.name(), l.id)), Some(("person", 7001)));
        settle(&mut m, &f, t);
        assert_eq!((m.page(), m.stack.len(), m.details.is_none(), m.details_prev.len()), (PageKind::Person, 3, true, 1));
        let p = m.links.person().unwrap();
        assert_eq!((p.name.as_str(), p.items.len()), ("林測試", 8));
        // The cards open a details page over this one; Esc comes back here.
        m.person_click(1, t);
        settle(&mut m, &f, t);
        assert_eq!((m.page(), m.details.as_ref().unwrap().key.id.as_str()), (PageKind::Details, "90112"));
        m.back(t);
        assert_eq!((m.page(), m.links.persons.len(), m.links.person().unwrap().focus), (PageKind::Person, 1, 1));
        m.escape(t);
        assert_eq!((m.page(), m.details.as_ref().unwrap().key.id.as_str(), m.details.as_ref().unwrap().ep_top), (PageKind::Details, "90101", 2));
        assert!(m.details_prev.is_empty() && m.links.persons.is_empty());
        m.escape(t);
        assert_eq!((m.page(), m.stack.len()), (PageKind::Home, 1));
        let log = m.logs.join("\n");
        assert!(!log.contains("林測試") && !log.contains("7001"), "{log}");
    }

    /// REQ-UX-087 (4): arrows and `Enter` on the person page.
    #[test]
    fn person_page_keys() {
        let f = fake();
        let (mut m, t) = open(&f, "90101");
        m.link_press(0, t);
        settle(&mut m, &f, t);
        m.links.persons.last_mut().unwrap().cols = 3;
        m.links.persons.last_mut().unwrap().view_lines = 2;
        for (dir, focus, top) in [(Dir::Right, 1, 0), (Dir::Down, 4, 0), (Dir::Down, 7, 1), (Dir::Down, 7, 1), (Dir::Left, 6, 1), (Dir::Up, 3, 1), (Dir::Up, 0, 0), (Dir::Up, 0, 0)] {
            m.move_focus(dir, t);
            let p = m.links.person().unwrap();
            assert_eq!((p.focus, p.top), (focus, top), "{dir:?}");
        }
        m.move_focus(Dir::Right, t);
        m.enter(t);
        settle(&mut m, &f, t);
        assert_eq!((m.page(), m.details.as_ref().unwrap().key.id.as_str()), (PageKind::Details, "90112"));
    }

    /// REQ-UX-087 (2), (3), (4), REQ-UX-060 (1): a genre opens the genre page (the rows of the
    /// reply, in the home view); at its last row more rows come, until there are none. `Esc`
    /// brings the details page back and the view state of the tab before.
    #[test]
    fn genre_page_rows_more_and_back() {
        let f = fake();
        let (mut m, t) = open(&f, "90101");
        let tab = m.nav.tab;
        m.link_press(3, t);
        assert!(matches!(m.out.as_slice(), [(Job::Genre { id: 8001, .. }, _)]), "{:?}", m.out);
        assert_eq!(m.links.take_pressed().map(|l| (l.kind.name(), l.id)), Some(("genre", 8001)));
        settle(&mut m, &f, t);
        assert_eq!((m.page(), m.stack.len(), m.nav.tab, m.details.is_none()), (PageKind::Home, 3, Some(NavPage::Genre), true));
        assert_eq!(m.links.genre_name(), Some("測試動作"), "the heading is the name of the link");
        let names = |m: &Model| m.home.rows.iter().map(|r| r.row.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&m), ["測試類型的熱門", "測試類型的新作", "測試類型的經典"]);
        assert!(m.home.rows.iter().all(|r| r.next.is_none()), "no row pages");
        assert!(m.home.sections.iter().all(|s| s.load == Load::Ready));
        // The page is short: the last row is in view, so more come; one request at a time.
        m.genre_check(t);
        m.genre_check(t);
        assert_eq!(m.out.len(), 1, "{:?}", m.out);
        settle(&mut m, &f, t);
        assert_eq!(names(&m)[3..], ["更多一", "更多二"]);
        m.genre_check(t);
        settle(&mut m, &f, t);
        assert_eq!((m.home.rows.len(), m.home.rows.iter().map(|r| r.row.rank).collect::<Vec<_>>()), (6, vec![0, 1, 2, 3, 4, 5]));
        m.genre_check(t);
        assert!(m.out.is_empty(), "no more sections: no request");
        assert_eq!(logged(&m, "page=genre more"), 4, "{:?}", m.logs);
        // A card opens its details page; Esc comes back to the page.
        m.open_focused_for_test(t);
        assert_eq!(m.page(), PageKind::Details);
        m.escape(t);
        assert_eq!((m.page(), m.nav.tab, m.home.rows.len()), (PageKind::Home, Some(NavPage::Genre), 6));
        m.escape(t);
        assert_eq!((m.page(), m.details.as_ref().unwrap().key.id.as_str(), m.nav.tab, m.stack.len()), (PageKind::Details, "90101", tab, 2));
        assert!(!m.nav.parked.contains_key(&Some(NavPage::Genre)));
        assert!(m.home.rows.len() > 1 && m.home.rows.len() != 6 && m.home.rows[0].row.name != "測試類型的熱門", "the home state is back");
        m.escape(t);
        assert_eq!(m.stack.len(), 1);
    }

    /// UX-RELOGIN-VISIBLE: the genre page of a link says "not logged in": the page does not open,
    /// the section goes to the expired state (no screen, no request, the titles stay, one log
    /// line), and the details page stays.
    #[test]
    fn genre_not_logged_in_marks_the_section() {
        let f = fake();
        let (mut m, t) = open(&f, "90101");
        let titles: Vec<String> = m.home.rows.iter().map(|r| r.row.name.clone()).collect();
        m.link_press(3, t);
        let (job, pgen) = m.out.pop().unwrap();
        assert!(matches!(job, Job::Genre { .. }));
        let reply = crate::browse::Reply::Genre(Err(PageError::Failed(crate::catalog::CatalogError::NotLoggedIn("netflix"))));
        m.apply(Done { job, pgen, reply }, t);
        assert_eq!((m.page(), m.nav.tab), (PageKind::Details, None));
        assert!(m.expired(ServiceId::Netflix).is_some());
        assert!(m.relogin.is_none() && m.out.is_empty(), "{:?}", m.out);
        assert_eq!(m.home.rows.iter().map(|r| r.row.name.clone()).collect::<Vec<_>>(), titles);
        assert_eq!(logged(&m, "login expired service=netflix part=page"), 1, "{:?}", m.logs);
    }

    /// REQ-UX-087 (2): a trait opens the same kind of page; it has no more sections, so a scroll
    /// to its end sends nothing (the same as the web UI).
    #[test]
    fn mood_page_has_no_more() {
        let f = fake();
        let (mut m, t) = open(&f, "90101");
        m.link_press(6, t);
        assert_eq!(m.links.take_pressed().map(|l| (l.kind.name(), l.id)), Some(("mood", 8101)));
        assert_eq!(m.links.pending_name, "測試性質一");
        settle(&mut m, &f, t);
        assert_eq!((m.page(), m.home.rows.len()), (PageKind::Home, 2));
        m.genre_check(t);
        assert!(m.out.is_empty());
    }

    /// REQ-UX-087 (6): a failed request leaves the details page where it is, one log line, no
    /// name. A reply for a click that is not the last one, or that came after `Esc`, is dropped.
    #[test]
    fn failed_stale_and_replaced_clicks() {
        let mut f = fake();
        f.fail = vec![FakeFail { op: "person".into(), from: Duration::ZERO, to: Duration::from_secs(3600) }];
        let (mut m, t) = open(&f, "90101");
        m.link_press(0, t);
        settle(&mut m, &f, t);
        assert_eq!((m.page(), m.details.as_ref().unwrap().key.id.as_str(), m.stack.len()), (PageKind::Details, "90101", 2));
        assert_eq!(logged(&m, "error page=person"), 1, "{:?}", m.logs);
        assert!(!m.logs.join("\n").contains("林測試"));
        // `Esc` before the reply: it is dropped.
        let f = fake();
        let (mut m, t) = open(&f, "90101");
        m.link_press(0, t);
        let jobs = std::mem::take(&mut m.out);
        m.back(t);
        for (job, pgen) in jobs {
            let reply = run_job(&f, &job);
            m.apply(Done { job, pgen, reply }, t);
        }
        assert_eq!((m.page(), m.stack.len(), m.links.persons.len()), (PageKind::Home, 1, 0));
        // Two clicks: the first reply is dropped, the second one opens its page.
        let (mut m, t) = open(&f, "90101");
        m.link_press(0, t);
        let first = std::mem::take(&mut m.out);
        m.link_press(8, t);
        for (job, pgen) in first.into_iter().chain(std::mem::take(&mut m.out)) {
            let reply = run_job(&f, &job);
            m.apply(Done { job, pgen, reply }, t);
        }
        assert_eq!((m.page(), m.links.persons.len(), m.links.person().map(|p| p.items.len())), (PageKind::Person, 1, Some(2)), "the director's page");
    }

    /// REQ-UX-087 (4): from a genre page a title's details page opens; its links open pages
    /// over it; `Esc` goes back one page at a time, each as it was.
    #[test]
    fn pages_nest_and_unwind() {
        let f = fake();
        let (mut m, t) = open(&f, "90101");
        m.link_press(3, t);
        settle(&mut m, &f, t);
        m.open_focused_for_test(t);
        settle(&mut m, &f, t);
        assert_eq!(m.page(), PageKind::Details);
        // That page is a movie of the page list: no ids, no links.
        assert!(kinds(&m).is_empty());
        m.escape(t);
        assert_eq!((m.page(), m.nav.tab), (PageKind::Home, Some(NavPage::Genre)));
        m.escape(t);
        assert_eq!(m.details.as_ref().unwrap().key.id, "90101");
        m.link_press(0, t);
        settle(&mut m, &f, t);
        assert_eq!(m.stack, [PageKind::Home, PageKind::Details, PageKind::Person]);
        m.go_home(t);
        assert_eq!((m.stack.len(), m.nav.tab, m.links.is_empty(), m.details.is_none(), m.details_prev.len()), (1, None, true, true, 0));
    }

    /// REQ-UX-087 (5): `Tab` visits the links in page order, 更多 after the cast links; `Enter`
    /// on a link is a click; `←` `→` move to the next link.
    #[test]
    fn keyboard_focus_on_links() {
        let f = fake();
        let (mut m, t) = open(&f, "90101");
        let mut seen = Vec::new();
        for _ in 0..40 {
            m.details_tab_next(t);
            let d = m.details.as_ref().unwrap();
            seen.push(match d.link_focus {
                Some(i) => format!("link{i}"),
                None if d.more_focus => "more".to_string(),
                None if d.list_focus => "mylist".to_string(),
                None => "play".to_string(),
            });
        }
        let first: Vec<&str> = seen.iter().take(8).map(String::as_str).collect();
        // The fake has no 我的清單 button: play, then the links.
        assert_eq!(first, ["link0", "link1", "link2", "more", "link3", "link4", "link5", "link6"]);
        assert!(seen.iter().position(|s| s == "link27").is_some_and(|i| seen[i + 1] == "play"), "the 關於 links come last, then play: {seen:?}");
        // Enter on the focus.
        m.details.as_mut().unwrap().link_focus = Some(9);
        m.enter(t);
        assert!(matches!(m.out.as_slice(), [(Job::Person { id: 7102, .. }, _)]), "{:?}", m.out);
        settle(&mut m, &f, t);
        m.escape(t);
        assert_eq!(m.details.as_ref().unwrap().link_focus, Some(9), "the focus is where it was");
        m.move_focus(Dir::Right, t);
        assert_eq!(m.details.as_ref().unwrap().link_focus, Some(10));
        m.move_focus(Dir::Left, t);
        m.move_focus(Dir::Left, t);
        assert_eq!(m.details.as_ref().unwrap().link_focus, Some(8));
    }

    /// Disney+: no links (its names have no ids), and the source has no person and genre pages.
    #[test]
    fn disney_has_no_link_pages() {
        let d = FakeSource::load_disney(&fixtures()).unwrap().unwrap();
        assert_eq!(d.person(7001), Err(PageError::Unsupported));
        assert_eq!(d.genre(8001, 20, 20), Err(PageError::Unsupported));
        let n = fake();
        assert_eq!(n.person(1).map(|p| p.items.len()), Err(PageError::Failed(crate::catalog::CatalogError::Api("person: no such person".into()))));
    }
}
