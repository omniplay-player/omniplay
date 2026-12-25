//! The service switch of a top bar page that has more than one service (UX-NAV-SVC-SWITCH,
//! REQ-UX-091, lead decision 183, `docs/design/UX-NAV-SVC-SWITCH.md`): 節目, 電影 and 我的清單.
//!
//! - The page shows one service at a time. A switch of plain service names is at the top of the
//!   page area. It does not scroll with the page, so the services below a long Netflix page stay
//!   in reach.
//! - Only the shown service is in `HomeState::sections`, `rows` and `head`: every other part of
//!   the browse code sees a page of one service. The other services wait in `Switch::stash` with
//!   their rows, scroll position, focus and grid tabs (`Parked`). A switch exchanges the two.
//! - A service is asked for (`Source::page`) when the page first selects it (`Switch::asked`).
//!   Selecting it again later sends nothing.
//! - A reply for a service that is not shown goes to its parked state: `Model::dispatch_page`
//!   brings it in for the call and puts the shown one back.
//! - Each page keeps the service chosen last for the run (`NavState::chosen`).

use crate::browse::{HomeState, Job, Model, RowState, Section};
use crate::browse_feed::Feed;
use crate::browse_grid::Grid;
use crate::catalog::Billboard;
use crate::service::{NavPage, ServiceId};
use crate::theme::switch as st;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

/// The pages that have the switch when they have 2 or more services (REQ-UX-091 (1)).
pub fn has_switch(kind: NavPage) -> bool {
    matches!(kind, NavPage::Shows | NavPage::Movies | NavPage::My)
}

/// What a service that is not shown keeps (`Switch::stash`).
pub struct Parked {
    section: Option<Section>,
    rows: Vec<RowState>,
    scroll: f32,
    top: usize,
    focus: usize,
    moved: bool,
    billboard: Option<Billboard>,
    feed: Option<Feed>,
    grid: Option<Grid>,
}

impl Parked {
    /// A service that was not asked for yet: its section only.
    fn fresh(section: Section) -> Parked {
        Parked { section: Some(section), rows: Vec::new(), scroll: 0.0, top: 0, focus: 0, moved: false, billboard: None, feed: None, grid: None }
    }
}

/// The switch of one page state (`HomeState::switch`).
pub struct Switch {
    /// The services of the page, in the order of the home (REQ-MSV-002).
    pub order: Vec<ServiceId>,
    /// The service in `HomeState::sections`.
    pub selected: ServiceId,
    /// The services asked for (`Job::Page` sent), the shown one included.
    asked: BTreeSet<ServiceId>,
    stash: BTreeMap<ServiceId, Parked>,
    /// The merged pages (UX-MERGED-PAGES): every service is in `sections` and `rows`, the stash
    /// is empty and the switch is not drawn.
    pub merged: bool,
}

impl Switch {
    /// The switch is drawn: 2 services or more.
    pub fn shown(&self) -> bool {
        self.order.len() >= 2 && !self.merged
    }
}

impl HomeState {
    /// Take the shown service out: its section, rows, view position and head parts.
    fn park(&mut self, service: ServiceId) -> Parked {
        let section = self.sections.iter().position(|s| s.service == service).map(|i| self.sections.remove(i));
        let mut feed = self.head.feeds.remove(&service);
        if let Some(f) = feed.as_mut() {
            f.menu = None;
        }
        Parked {
            section,
            rows: std::mem::take(&mut self.rows),
            scroll: self.scroll,
            top: self.top,
            focus: self.focus,
            moved: self.moved,
            billboard: self.head.billboards.remove(&service),
            feed,
            grid: self.head.grids.remove(&service),
        }
    }

    /// Take one service out of a page that shows all of them (back from the merged pages).
    fn park_part(&mut self, service: ServiceId) -> Parked {
        let section = self.sections.iter().position(|s| s.service == service).map(|i| self.sections.remove(i));
        let range = self.rows.partition_point(|x| x.service < service)..self.rows.partition_point(|x| x.service <= service);
        let rows: Vec<RowState> = self.rows.drain(range.clone()).collect();
        if self.focus >= range.end {
            self.focus -= range.len();
        } else if self.focus >= range.start {
            self.focus = range.start;
        }
        self.focus = self.focus.min(self.rows.len().saturating_sub(1));
        let mut feed = self.head.feeds.remove(&service);
        if let Some(f) = feed.as_mut() {
            f.menu = None;
        }
        Parked { section, rows, scroll: 0.0, top: 0, focus: 0, moved: false, billboard: self.head.billboards.remove(&service), feed, grid: self.head.grids.remove(&service) }
    }

    /// Show a parked service.
    fn unpark(&mut self, service: ServiceId, p: Parked) {
        self.sections.extend(p.section);
        self.rows = p.rows;
        self.scroll = p.scroll;
        self.top = p.top;
        self.focus = p.focus;
        self.moved = p.moved;
        if let Some(b) = p.billboard {
            self.head.billboards.insert(service, b);
        }
        if let Some(f) = p.feed {
            self.head.feeds.insert(service, f);
        }
        if let Some(g) = p.grid {
            self.head.grids.insert(service, g);
        }
        self.head.focus = None;
    }
}

/// Make `state` (a new page state with a section for each of `services`) a state with the
/// switch: `selected` stays, the others are parked.
pub(crate) fn setup(state: &mut HomeState, services: &[ServiceId], selected: ServiceId) {
    let mut stash = BTreeMap::new();
    for &s in services.iter().filter(|s| **s != selected) {
        if let Some(i) = state.sections.iter().position(|x| x.service == s) {
            stash.insert(s, Parked::fresh(state.sections.remove(i)));
        }
    }
    state.switch = Some(Switch { order: services.to_vec(), selected, asked: BTreeSet::from([selected]), stash, merged: false });
}

impl Model {
    /// The service of the page on the screen that the switch shows, when it is drawn.
    pub fn switch_selected(&self) -> Option<ServiceId> {
        self.home.switch.as_ref().filter(|s| s.shown()).map(|s| s.selected)
    }

    /// The items of the switch of the page on the screen: None when it is not drawn.
    pub fn switch_items(&self) -> Option<Vec<ServiceId>> {
        if self.page() != crate::browse::PageKind::Home {
            return None;
        }
        self.home.switch.as_ref().filter(|s| s.shown()).map(|s| s.order.clone())
    }

    /// The service a page opens with: the one chosen last on this page, else the first.
    pub(crate) fn switch_first(&self, kind: NavPage, services: &[ServiceId]) -> ServiceId {
        self.nav.chosen.get(&kind).copied().filter(|s| services.contains(s)).unwrap_or(services[0])
    }

    /// The merged pages follow the display mode (UX-MERGED-PAGES): in merged mode the parked
    /// services come back into the page (the ones not asked for yet are asked for now) and the
    /// switch is not drawn; in split mode all but the selected service are parked again. No
    /// request for a service asked for before.
    pub(crate) fn switch_sync(&mut self) {
        let Some(kind) = self.nav.tab else { return };
        let Some(sw) = self.home.switch.as_ref().filter(|s| s.order.len() >= 2) else { return };
        let want = self.merged_pages();
        if sw.merged == want {
            return;
        }
        let now = Instant::now();
        let Some(mut sw) = self.home.switch.take() else { return };
        let mut ask = Vec::new();
        if want {
            let at = self.home.rows.get(self.home.focus).map(|r| (r.service, self.home.focus - self.rows_of(r.service).start));
            for (service, p) in std::mem::take(&mut sw.stash) {
                if let Some(mut sec) = p.section {
                    if sw.asked.insert(service) {
                        sec.since = now;
                        ask.push(service);
                    }
                    self.home.sections.push(sec);
                }
                self.home.rows.extend(p.rows);
                if let Some(b) = p.billboard {
                    self.home.head.billboards.insert(service, b);
                }
                if let Some(f) = p.feed {
                    self.home.head.feeds.insert(service, f);
                }
                if let Some(g) = p.grid {
                    self.home.head.grids.insert(service, g);
                }
            }
            self.home.sections.sort_by_key(|s| s.service);
            self.home.rows.sort_by_key(|r| r.service);
            if let Some((s, off)) = at {
                self.home.focus = self.rows_of(s).start + off;
            }
            self.home.focus = self.home.focus.min(self.home.rows.len().saturating_sub(1));
        } else {
            if !self.home.sections.iter().any(|s| s.service == sw.selected)
                && let Some(s) = self.home.sections.first()
            {
                sw.selected = s.service;
            }
            for s in sw.order.clone().into_iter().filter(|s| *s != sw.selected) {
                if self.home.sections.iter().any(|x| x.service == s) {
                    let p = self.home.park_part(s);
                    sw.stash.insert(s, p);
                }
            }
        }
        sw.merged = want;
        self.home.switch = Some(sw);
        self.home.head.focus = None;
        for service in ask {
            self.send(Job::Page { service, kind }, false);
        }
        self.scroll_to(self.home.scroll);
    }

    /// Exchange the shown service with the parked `to`. False: nothing to do.
    fn switch_swap(&mut self, to: ServiceId) -> bool {
        let Some(mut sw) = self.home.switch.take() else { return false };
        let cur = sw.selected;
        let done = match sw.stash.remove(&to) {
            Some(inn) if cur != to => {
                let out = self.home.park(cur);
                self.home.unpark(to, inn);
                sw.stash.insert(cur, out);
                sw.selected = to;
                true
            }
            Some(inn) => {
                sw.stash.insert(to, inn);
                false
            }
            None => false,
        };
        self.home.switch = Some(sw);
        done
    }

    /// An item of the switch (click, or `Enter` on it): show `service`. The first time, its
    /// page is asked for. The focus goes to the first card in view, and the page is where it
    /// was when the service was shown last (REQ-UX-091 (4)).
    pub fn switch_to(&mut self, service: ServiceId, now: Instant) {
        let Some(kind) = self.nav.tab.filter(|k| has_switch(*k)) else { return };
        let Some(sw) = self.home.switch.as_ref().filter(|s| s.shown() && s.order.contains(&service) && s.selected != service) else { return };
        let cached = sw.asked.contains(&service);
        if !self.switch_swap(service) {
            return;
        }
        self.nav.chosen.insert(kind, service);
        self.home.head.focus = None;
        self.nav.menu = None;
        if let Some(sw) = self.home.switch.as_mut()
            && sw.asked.insert(service)
        {
            // The time of the first reply counts from this request, not from the page open.
            if let Some(sec) = self.home.sections.iter_mut().find(|s| s.service == service) {
                sec.since = now;
            }
            self.send(Job::Page { service, kind }, false);
        }
        // The first card in view: the first one of the page when it was not shown before.
        let at = self.home.top.min(self.home.rows.len().saturating_sub(1));
        self.home.focus = at;
        if let Some(r) = self.home.rows.get_mut(at) {
            r.col = r.left.min(r.row.items.len().saturating_sub(1));
        }
        self.log(now, format!("service switch page={} service={} cached={}", kind.name(), service.name(), u8::from(cached)));
        if self.ui_layout {
            self.logs.push(format!("[ui] service switch page={} service={} cached={}", kind.name(), service.name(), u8::from(cached)));
        }
        self.log_focus(now);
    }

    /// Run the reply `d` of a top bar page job. With the switch, a reply for a service that is
    /// not shown goes to its parked state: it comes in for the call and the shown one goes back.
    /// A service the reply removes (`Unsupported`) leaves the switch.
    pub(crate) fn dispatch_page(&mut self, d: crate::browse::Done, now: Instant) {
        let service = d.job.service();
        let page_job = matches!(d.job.tab(), Some(Some(_)));
        let Some(orig) = self.home.switch.as_ref().filter(|_| page_job).map(|s| s.selected) else { return self.dispatch(d, now) };
        let swapped = self.switch_swap(service);
        self.dispatch(d, now);
        if swapped {
            self.switch_swap(orig);
        }
        self.switch_prune(now);
    }

    /// Drop the services with no section (`Source::page` said `Unsupported`) from the switch.
    /// No service left: back to the home, as a page without a section.
    fn switch_prune(&mut self, now: Instant) {
        let Some(sw) = self.home.switch.as_ref() else { return };
        let gone: Vec<ServiceId> = sw
            .order
            .iter()
            .copied()
            .filter(|s| !self.home.sections.iter().any(|x| x.service == *s) && sw.stash.get(s).is_none_or(|p| p.section.is_none()))
            .collect();
        if gone.is_empty() {
            return;
        }
        let mut sw = self.home.switch.take().expect("checked above");
        sw.order.retain(|s| !gone.contains(s));
        for s in &gone {
            sw.stash.remove(s);
        }
        if gone.contains(&sw.selected) {
            match sw.order.first().copied() {
                Some(next) if sw.merged => sw.selected = next,
                Some(next) => {
                    let inn = sw.stash.remove(&next).expect("every service of the order is parked or shown");
                    self.home.unpark(next, inn);
                    sw.selected = next;
                    if sw.asked.insert(next)
                        && let Some(kind) = self.nav.tab
                    {
                        self.send(Job::Page { service: next, kind }, false);
                    }
                }
                None => {
                    if let Some(kind) = self.nav.tab {
                        self.show_home_tab(now);
                        self.nav.parked.remove(&Some(kind));
                    }
                    return;
                }
            }
        }
        self.home.switch = Some(sw);
    }

    /// The item next to `from` in the direction of `dir` (the last item stays).
    pub(crate) fn switch_neighbour(&self, from: ServiceId, dir: crate::browse::Dir) -> Option<ServiceId> {
        let order = &self.home.switch.as_ref()?.order;
        let i = order.iter().position(|s| *s == from)?;
        let j = if dir == crate::browse::Dir::Left { i.saturating_sub(1) } else { (i + 1).min(order.len() - 1) };
        order.get(j).copied()
    }
}
/// The switch bar of `items`, in `bar` (the strip of the switch with its side margin applied by
/// the caller). Returns the item clicked, and the rectangle of each item.
pub struct SwitchOut {
    pub hit: Option<ServiceId>,
    pub rects: Vec<Rect>,
}

/// Draw the switch: a pill with one segment for each service, the selected one filled.
/// `left`: the x of the pill. `focus`: the item with the keyboard focus.
pub fn draw(ui: &mut egui::Ui, bar: Rect, left: f32, items: &[ServiceId], selected: ServiceId, focus: Option<ServiceId>) -> SwitchOut {
    let labels: Vec<&str> = items.iter().map(|s| s.label()).collect();
    let (hit, rects) = draw_pill(ui, bar, left, &labels, items.iter().position(|s| *s == selected), focus.and_then(|f| items.iter().position(|s| *s == f)), "service-switch");
    SwitchOut { hit: hit.map(|i| items[i]), rects }
}

/// The pill with one segment for each of `labels` (plain text): the switch of the services, and
/// the filter of the merged lists (UX-MERGED-LIST, `merge::ListFilter`). Returns the item
/// clicked and the rectangle of each item.
pub fn draw_pill(ui: &mut egui::Ui, bar: Rect, left: f32, labels: &[&str], selected: Option<usize>, focus: Option<usize>, salt: &'static str) -> (Option<usize>, Vec<Rect>) {
    use crate::theme::home::{BAR_BG_HOVER, BAR_BG_SELECTED, BAR_TEXT, BAR_TEXT_SELECTED};
    let font = FontId::proportional(st::FONT);
    let widths: Vec<f32> = labels.iter().map(|s| ui.fonts_mut(|f| f.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE).size().x) + 2.0 * st::PAD_X).collect();
    let total: f32 = widths.iter().sum::<f32>() + st::GAP * widths.len().saturating_sub(1) as f32 + 2.0 * st::INSET;
    let top = bar.top() + (bar.height() - st::H) / 2.0;
    let pill = Rect::from_min_size(Pos2::new(left, top), Vec2::new(total, st::H));
    let p = ui.painter_at(bar.expand(4.0));
    p.rect_filled(pill, st::RADIUS, BAR_BG_HOVER);
    let (mut hit, mut rects) = (None, Vec::new());
    let mut x = pill.left() + st::INSET;
    for (i, s) in labels.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(x, pill.top() + st::INSET), Vec2::new(widths[i], st::H - 2.0 * st::INSET));
        x += widths[i] + st::GAP;
        rects.push(r);
        let resp = ui.interact(r, egui::Id::unique((salt, i)), Sense::click());
        let sel = selected == Some(i);
        let r_item = st::RADIUS - st::INSET;
        if sel {
            p.rect_filled(r, r_item, BAR_BG_SELECTED);
            p.rect_stroke(r, r_item, Stroke::new(1.0, BAR_TEXT_SELECTED), StrokeKind::Inside);
        } else if resp.hovered() {
            p.rect_filled(r, r_item, BAR_BG_SELECTED);
        }
        p.text(r.center(), Align2::CENTER_CENTER, *s, font.clone(), if sel || resp.hovered() { BAR_TEXT_SELECTED } else { BAR_TEXT });
        if focus == Some(i) {
            crate::browse_home::focus_ring(&p, r, r_item);
        }
        if resp.clicked() {
            hit = Some(i);
        }
    }
    (hit, rects)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browse_home::Focus;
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

    /// Run every job in `m.out`, and the jobs their replies send. Returns each job (a copy).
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

    fn page_jobs(jobs: &[Job]) -> Vec<(ServiceId, NavPage)> {
        jobs.iter().filter_map(|j| if let Job::Page { service, kind } = j { Some((*service, *kind)) } else { None }).collect()
    }

    fn shown(m: &Model) -> Vec<ServiceId> {
        m.home.sections.iter().map(|s| s.service).collect()
    }

    /// The first open of a page shows the first service of the home and asks only for it
    /// (REQ-UX-091 (3), (4)).
    #[test]
    fn first_service_selected_and_only_it_asked() {
        let srcs = sources();
        let (mut m, t) = ready(&srcs);
        m.open_page(NavPage::Movies, t);
        assert_eq!(page_jobs(&settle(&mut m, &srcs, t)), [(ServiceId::Netflix, NavPage::Movies)]);
        assert_eq!(m.switch_items(), Some(vec![ServiceId::Netflix, ServiceId::Disney]));
        assert_eq!(m.switch_selected(), Some(ServiceId::Netflix));
        assert_eq!(shown(&m), [ServiceId::Netflix]);
        assert!(m.home.rows.iter().all(|r| r.service == ServiceId::Netflix) && !m.home.rows.is_empty());
    }

    /// The first selection asks for the service; a return sends nothing and finds the page as
    /// it was (REQ-UX-091 (4)).
    #[test]
    fn selection_asks_once_and_back_is_cached() {
        let srcs = sources();
        let (mut m, t) = ready(&srcs);
        m.open_page(NavPage::Movies, t);
        settle(&mut m, &srcs, t);
        let nf_rows = m.home.rows.len();
        m.scroll_to(300.0);
        let nf_scroll = m.home.scroll;
        assert!(nf_scroll > 0.0);
        m.switch_to(ServiceId::Disney, t);
        assert_eq!(page_jobs(&settle(&mut m, &srcs, t)), [(ServiceId::Disney, NavPage::Movies)]);
        assert_eq!(shown(&m), [ServiceId::Disney]);
        assert!(m.home.head.grids.contains_key(&ServiceId::Disney), "the grid page of Disney+");
        assert!(m.logs.iter().any(|l| l.contains("service switch page=movies service=disney cached=0")), "{:?}", m.logs);
        assert_eq!(m.home.scroll, 0.0, "a service shown the first time starts at the top");
        m.logs.clear();
        m.switch_to(ServiceId::Netflix, t);
        assert!(m.out.is_empty(), "no request: {:?}", m.out.len());
        assert_eq!((m.home.rows.len(), m.home.scroll), (nf_rows, nf_scroll));
        assert!(m.logs.iter().any(|l| l.contains("service switch page=movies service=netflix cached=1")), "{:?}", m.logs);
        m.switch_to(ServiceId::Disney, t);
        assert!(m.out.is_empty(), "no request");
        assert!(m.home.head.grids.contains_key(&ServiceId::Disney), "its grid tabs are kept");
        assert_eq!(m.nav.chosen.get(&NavPage::Movies), Some(&ServiceId::Disney));
    }

    /// The focus goes to the first card in view after a switch (REQ-UX-091 (4)).
    #[test]
    fn focus_on_first_card() {
        let srcs = sources();
        let (mut m, t) = ready(&srcs);
        m.open_page(NavPage::Movies, t);
        settle(&mut m, &srcs, t);
        m.home.head.focus = Some(Focus::Switch(ServiceId::Netflix));
        m.switch_to(ServiceId::Disney, t);
        settle(&mut m, &srcs, t);
        assert_eq!((m.home.focus, m.home.head.focus), (0, None));
        assert_eq!(m.home.rows[0].col, 0);
    }

    /// Each page remembers its service; a page of one service has no switch (REQ-UX-091 (3), (6), (7)).
    #[test]
    fn each_page_keeps_its_choice() {
        let srcs = sources();
        let (mut m, t) = ready(&srcs);
        m.open_page(NavPage::Movies, t);
        settle(&mut m, &srcs, t);
        m.switch_to(ServiceId::Disney, t);
        settle(&mut m, &srcs, t);
        m.open_page(NavPage::Shows, t);
        settle(&mut m, &srcs, t);
        assert_eq!(m.switch_selected(), Some(ServiceId::Netflix), "the 節目 page has its own choice");
        m.open_page(NavPage::Movies, t);
        assert_eq!(m.switch_selected(), Some(ServiceId::Disney), "the 電影 page shows the last one chosen");
        assert!(m.out.is_empty(), "shown again, no request");
        m.open_page(NavPage::My, t);
        assert_eq!(m.switch_items().map(|v| v.len()), Some(2));
        m.open_page(NavPage::New, t);
        assert_eq!(m.switch_items(), None, "最新熱門 has no switch");
        m.open_page(NavPage::Languages, t);
        assert_eq!(m.switch_items(), None, "按照語言瀏覽 has no switch");
    }

    /// One service left (removed): no switch, its page shown at once (REQ-UX-091 (7)).
    #[test]
    fn no_switch_with_one_service() {
        let srcs = sources();
        let (mut m, t) = ready(&srcs);
        m.remove_service(ServiceId::Disney, t);
        m.open_page(NavPage::Movies, t);
        settle(&mut m, &srcs, t);
        assert_eq!(m.switch_items(), None);
        assert!(m.home.switch.is_none());
        assert_eq!(shown(&m), [ServiceId::Netflix]);
        assert!(!m.home.rows.is_empty());
        m.add_service(ServiceId::Disney, t);
        m.load_service(ServiceId::Disney, t);
        settle(&mut m, &srcs, t);
        m.open_page(NavPage::Movies, t);
        settle(&mut m, &srcs, t);
        assert_eq!(m.switch_items().map(|v| v.len()), Some(2), "the switch is back");
    }

    /// A reply for the service that is not shown goes to its parked state (a switch while the
    /// request is in flight).
    #[test]
    fn reply_for_parked_service() {
        let srcs = sources();
        let (mut m, t) = ready(&srcs);
        m.open_page(NavPage::Movies, t);
        settle(&mut m, &srcs, t);
        m.switch_to(ServiceId::Disney, t);
        // The request of Disney+ is out; the user goes back to Netflix before its reply.
        let pending = std::mem::take(&mut m.out);
        assert_eq!(pending.len(), 1);
        m.switch_to(ServiceId::Netflix, t);
        let nf_rows = m.home.rows.len();
        for (job, pgen) in pending {
            let reply = run_job(srcs[&job.service()].as_ref(), &job);
            m.apply(Done { job, pgen, reply }, t);
        }
        assert_eq!(shown(&m), [ServiceId::Netflix]);
        assert_eq!(m.home.rows.len(), nf_rows, "the rows of Netflix did not change");
        assert!(m.home.head.grids.is_empty(), "the grid of Disney+ is parked");
        settle(&mut m, &srcs, t);
        m.switch_to(ServiceId::Disney, t);
        assert!(m.out.is_empty());
        assert!(m.home.head.grids.contains_key(&ServiceId::Disney));
        assert!(!m.home.rows.is_empty(), "its first tab was read while parked");
    }

    /// A service that says `Unsupported` leaves the switch.
    #[test]
    fn unsupported_service_leaves() {
        let srcs = sources();
        let (mut m, t) = ready(&srcs);
        // Disney+ has no 最新熱門 page; use 節目 with the page of Disney+ made unsupported.
        m.set_pages(ServiceId::Disney, vec![NavPage::Shows, NavPage::Movies, NavPage::My]);
        m.open_page(NavPage::Shows, t);
        let jobs = std::mem::take(&mut m.out);
        let (job, pgen) = jobs.into_iter().next().unwrap();
        m.apply(Done { job, pgen, reply: crate::browse::Reply::Page(Err(crate::service::PageError::Unsupported)) }, t);
        assert_eq!(m.switch_selected(), None, "one service left: no switch");
        assert_eq!(shown(&m), [ServiceId::Disney]);
        assert_eq!(page_jobs(&settle(&mut m, &srcs, t)), [(ServiceId::Disney, NavPage::Shows)]);
    }

    /// The arrow keys of the switch focus (REQ-UX-091 (5), (9)).
    #[test]
    fn keys_move_between_items() {
        let srcs = sources();
        let (mut m, t) = ready(&srcs);
        m.open_page(NavPage::Movies, t);
        settle(&mut m, &srcs, t);
        let up = |m: &mut Model| m.head_key(crate::browse::Dir::Up, t);
        m.home.focus = 0;
        assert!(up(&mut m) || m.home.head.focus.is_some());
        assert!(matches!(m.home.head.focus, Some(Focus::Switch(ServiceId::Netflix)) | Some(Focus::Billboard(_))), "{:?}", m.home.head.focus);
        while !matches!(m.home.head.focus, Some(Focus::Switch(_))) {
            assert!(up(&mut m));
        }
        assert!(m.head_key(crate::browse::Dir::Right, t));
        assert_eq!(m.home.head.focus, Some(Focus::Switch(ServiceId::Disney)));
        assert!(m.head_key(crate::browse::Dir::Right, t));
        assert_eq!(m.home.head.focus, Some(Focus::Switch(ServiceId::Disney)), "the last item stays");
        assert!(m.head_key(crate::browse::Dir::Left, t));
        assert_eq!(m.home.head.focus, Some(Focus::Switch(ServiceId::Netflix)));
        assert!(m.head_key(crate::browse::Dir::Right, t));
        m.switch_to(ServiceId::Disney, t);
        assert_eq!(m.home.head.focus, None, "the focus is on the cards after the switch");
    }

    /// After a switch, the grid page of a service that is shown again keeps its tab.
    #[test]
    fn grid_tab_kept() {
        let srcs = sources();
        let (mut m, t) = ready(&srcs);
        m.open_page(NavPage::Movies, t);
        settle(&mut m, &srcs, t);
        m.switch_to(ServiceId::Disney, t);
        settle(&mut m, &srcs, t);
        m.grid_select(ServiceId::Disney, 1, t);
        settle(&mut m, &srcs, t);
        assert_eq!(m.home.head.grids[&ServiceId::Disney].sel, 1);
        m.switch_to(ServiceId::Netflix, t);
        m.switch_to(ServiceId::Disney, t);
        assert!(m.out.is_empty());
        assert_eq!(m.home.head.grids[&ServiceId::Disney].sel, 1);
    }
}
