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
//!   first goes back to the home page. 首頁 scrolls the home page to its top. 我的清單 is not
//!   there yet (UX-MYLIST): it is dimmed and only shows "之後的版本提供". 搜尋 opens search (as
//!   `/`). 設定檔 opens the switch menu of P2 (as `P`).
//! - The top bar pages (UX-NAV-BAR, REQ-UX-060, `browse_nav`): 節目, 電影, 最新熱門, 我的頁面,
//!   按照語言瀏覽 (`Nav::Page`), each shown when a service has it (`Nav::items`).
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
    /// A top bar page (UX-NAV-BAR).
    Page(NavPage),
    MyList,
    Search,
    Profile,
}

impl Nav {
    /// The items of the top bar, left to right, with the pages of `pages` (REQ-UX-060): 首頁,
    /// 節目, 電影, 最新熱門, 我的清單, 我的頁面, 按照語言瀏覽, 搜尋, 設定檔.
    pub fn items(pages: &[NavPage]) -> Vec<Nav> {
        let page = |k: NavPage| pages.contains(&k).then_some(Nav::Page(k));
        let mut out = vec![Nav::Home];
        out.extend([NavPage::Shows, NavPage::Movies, NavPage::New].into_iter().filter_map(page));
        out.push(Nav::MyList);
        out.extend([NavPage::My, NavPage::Languages].into_iter().filter_map(page));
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
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Nav::Home => "home",
            Nav::Page(k) => k.name(),
            Nav::MyList => "mylist",
            Nav::Search => "search",
            Nav::Profile => "profile",
        }
    }

    fn width(self) -> f32 {
        match self {
            Nav::Home => 72.0,
            Nav::Page(k) => (k.label().chars().count() as f32 * 18.0 + 24.0).max(72.0),
            Nav::MyList => 104.0,
            Nav::Search => 88.0,
            Nav::Profile => 108.0,
        }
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
        if self.page() != PageKind::Home {
            return false;
        }
        let bb = self.home.head.shown().is_some();
        let first = |bb: bool| if bb { Some(Focus::Billboard(BbButton::Play)) } else { None };
        let next = match (self.home.head.focus, dir) {
            (None, Dir::Up) if self.home.focus == 0 => first(bb).or(Some(Focus::Nav(Nav::Home))),
            (None, _) => return false,
            (Some(Focus::Nav(n)), Dir::Left | Dir::Right) => {
                let items = Nav::items(&self.nav_pages());
                let i = items.iter().position(|x| *x == n).unwrap_or(0);
                let i = if dir == Dir::Left { i.saturating_sub(1) } else { (i + 1).min(items.len() - 1) };
                Some(Focus::Nav(items[i]))
            }
            (Some(Focus::Nav(n)), Dir::Up) => Some(Focus::Nav(n)),
            (Some(Focus::Nav(_)), Dir::Down) => first(bb),
            (Some(Focus::Billboard(_)), Dir::Left) => Some(Focus::Billboard(BbButton::Play)),
            (Some(Focus::Billboard(_)), Dir::Right) => Some(Focus::Billboard(BbButton::Info)),
            (Some(Focus::Billboard(_)), Dir::Up) => Some(Focus::Nav(Nav::Home)),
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
        let key = TitleKey::new(service, item.id.clone());
        self.open_details(service, item, now);
        if b == BbButton::Play {
            self.home.head.play_pending = Some(key);
            self.billboard_play_check(now);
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
    /// The top bar pages (UX-NAV-BAR, `Model::nav_pages`).
    pub pages: Vec<NavPage>,
    /// The page shown in the home view (None: the home).
    pub tab: Option<NavPage>,
}

/// A click in the top bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarHit {
    Back,
    Nav(Nav),
}

/// The top bar (REQ-UX-002) in `r`.
pub fn draw_bar(ui: &mut egui::Ui, r: Rect, v: &BarView) -> Option<BarHit> {
    ui.painter().rect_filled(r, 0.0, BAR_BG);
    let mut hit = None;
    let mut x = r.left() + 16.0;
    if v.back {
        let b = Rect::from_min_size(Pos2::new(x, r.top() + 10.0), Vec2::new(72.0, 32.0));
        if ui.put(b, egui::Button::new("返回")).clicked() {
            hit = Some(BarHit::Back);
        }
        x += 88.0;
    }
    for n in Nav::items(&v.pages) {
        let b = Rect::from_min_size(Pos2::new(x, r.top() + 10.0), Vec2::new(n.width(), 32.0));
        x += n.width() + 8.0;
        let active = match (n, v.page) {
            (Nav::Home, PageKind::Home) => v.tab.is_none(),
            (Nav::Page(k), PageKind::Home) => v.tab == Some(k),
            (Nav::Search, PageKind::Search) => true,
            _ => false,
        };
        let enabled = match n {
            Nav::MyList => false,
            Nav::Profile => v.profiles,
            _ => true,
        };
        let text = egui::RichText::new(n.label()).color(if enabled { Color32::WHITE } else { DIM });
        let resp = ui.put(b, egui::Button::selectable(active, text));
        let resp = if n == Nav::MyList { resp.on_hover_text(MYLIST_LATER) } else { resp };
        if v.focus == Some(n) {
            ui.painter().rect_stroke(b, 4.0, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
        }
        if resp.clicked() && (enabled || n == Nav::MyList) {
            hit = Some(BarHit::Nav(n));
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
        assert_eq!(p.rows.len() + 1, h.rows.len());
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
}
