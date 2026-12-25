//! The 按照語言瀏覽 page of the Netflix catalog (UX-NAV-LANG, REQ-UX-060 (3), lead decisions 176
//! point 3 and 180 point 2, `docs/qa/NF-OBS-BATCH1.md` item 72, `docs/qa/NF-OBS-BATCH3.md` item
//! 76, `docs/design/UX-NAV-LANG.md`).
//!
//! The page is a grid of cards under 2 menus: the kind (原音, 配音, 字幕) and the language. This
//! file has the parts that need no network (the data of the page, the `path` values of the
//! Falcor request, the state of the 2 menus and how the grid becomes rows of the home view) and
//! the drawing of the 2 menus. `Catalog::languages` and `Catalog::languages_more` send the
//! requests.
//!
//! - The page: GET `/browse/original-audio`, one read of the `falcorCache` of the page
//!   (`netflix_latest::falcor_cache`, shared with 最新熱門). It has the options in
//!   `genres[<id>].subgenres[<n>]` (`id`, `name`, `languageCode`; an item without a value is not
//!   listed) and the first list in `genres[<id>].su`. The page does not read HTML links.
//! - The 3 genres that have `subgenres` are the 3 kinds. Which one is which kind **[不確定]**:
//!   the order of their ids, the smallest first (原音, 配音, 字幕), as the 3 ids of the web page
//!   are in the menu (`parse_page`). qa checks it with Netflix.
//! - A menu opens with no request. A pick sends one Falcor `pathEvaluator` request for the genre
//!   of the option (`paths` with `from` 0); the cards go to the first 49 items of its `su`. The
//!   next items come when the page is scrolled to its last line (`paths` with `from` the number
//!   of cards).
//! - Nothing here logs a name, a title or an id of the service: the callers log counts only.

use crate::browse::{Job, Model};
use crate::browse_feed::MenuHit;
use crate::catalog::{field, get_path, item_summary_title, list_entries, parse_title, ref_id, resolve, FeedPage, GenreMore, GenrePage, Subgenre, TitleRef};
use crate::service::{NavPage, PageError, ServiceId};
use crate::theme::genre_menu as gm;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use serde_json::{json, Value};
use std::time::Instant;

/// The names of the 3 kinds, in the order of the first menu (REQ-UX-060 (3)).
pub const KIND_LABELS: [&str; 3] = ["原音", "配音", "字幕"];
/// The label of the language menu while no language is picked: the page lists every language.
pub const ALL_LANGUAGES: &str = "所有語言";
/// The last item of the first request of a list (the web page asks for 0 to 48).
pub const FIRST_LAST: usize = 48;
/// The items of each request after the first one (the web page asks for 49 to 96).
pub const MORE_COUNT: usize = 48;
/// `GenreMore::page_id` of a list starts with this, then the genre id. `GenreMore::after` is the
/// number of cards the page has, or `RESET` for the first request of a picked option.
pub const MORE_PREFIX: &str = "genres:";
/// `GenreMore::after` of the request that a pick of a menu sends: its reply replaces the cards.
pub const RESET: &str = "0";

/// A kind of the first menu: the genre that has its languages as `subgenres`.
#[derive(Debug, Clone, PartialEq)]
pub struct LangKind {
    pub id: u64,
    pub languages: Vec<Subgenre>,
}

/// What `Source::feed` gives for the page: the 2 menus and the first cards.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LangFeed {
    pub kinds: Vec<LangKind>,
    pub items: Vec<TitleRef>,
}

/// The data of `/browse/original-audio`: the genre of the first list (`current`), the menus and
/// the cards of the first list.
#[derive(Debug, Clone, PartialEq)]
pub struct LangPage {
    pub current: Option<u64>,
    pub kinds: Vec<LangKind>,
    pub items: Vec<TitleRef>,
}

/// The cursor of the cards after the first `loaded` ones of genre `genre`.
pub fn cursor(genre: u64, loaded: usize) -> GenreMore {
    GenreMore { page_id: format!("{MORE_PREFIX}{genre}"), after: loaded.to_string() }
}

/// The genre and the number of cards of a cursor made by `cursor`.
pub fn parse_cursor(more: &GenreMore) -> Option<(u64, usize)> {
    Some((more.page_id.strip_prefix(MORE_PREFIX)?.parse().ok()?, more.after.parse().ok()?))
}

/// The cards of the list `su` of genre `genre` in a Falcor graph (the cache of the page or the
/// `jsonGraph` of the request), in the order of the list. An item without a title is left out.
pub fn su_items(g: &Value, genre: u64) -> Vec<TitleRef> {
    let Some(list) = get_path(g, &["genres", genre.to_string().as_str(), "su"]) else { return Vec::new() };
    list_entries(g, list).into_iter().filter_map(|(_, e)| ref_id(e).and_then(|id| item_summary_title(g, id)).or_else(|| parse_title(g, e))).collect()
}

/// A number that the cache gives as a number or as text.
fn number(v: Option<&Value>) -> Option<u64> {
    let v = v?;
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

/// The options of `genres[<id>].subgenres`: an item that has no id or no name (its atom has no
/// value) is not listed.
fn subgenres(g: &Value, node: &Value) -> Vec<Subgenre> {
    let Some(list) = field(g, node, "subgenres") else { return Vec::new() };
    list_entries(g, list)
        .into_iter()
        .filter_map(|(_, e)| {
            let e = resolve(g, e)?;
            let id = number(field(g, e, "id"))?;
            let name = field(g, e, "name")?.as_str()?.trim();
            (!name.is_empty()).then(|| Subgenre { id, name: name.to_string() })
        })
        .collect()
}

/// The menus and the first list of the `falcorCache` of the page. The genres that have options
/// are the kinds, the smallest id first (at most 3); the first genre that has a list `su` with
/// cards is the page's own. Err: the page has no readable `falcorCache` (the text says which part).
pub fn parse_page(html: &str) -> Result<LangPage, &'static str> {
    let g = crate::netflix_latest::falcor_cache(html).ok_or("no falcorCache")?.map_err(|_| "falcorCache is not JSON")?;
    let genres = g.get("genres").and_then(Value::as_object);
    let mut nodes: Vec<(u64, &Value)> = genres.into_iter().flatten().filter_map(|(k, v)| Some((k.parse().ok()?, resolve(&g, v)?))).collect();
    nodes.sort_by_key(|(id, _)| *id);
    let kinds: Vec<LangKind> = nodes.iter().filter_map(|(id, n)| Some(LangKind { id: *id, languages: subgenres(&g, n) }).filter(|k| !k.languages.is_empty())).take(KIND_LABELS.len()).collect();
    let current = nodes.iter().map(|(id, _)| *id).find(|id| !su_items(&g, *id).is_empty());
    let items = current.map(|id| su_items(&g, id)).unwrap_or_default();
    Ok(LangPage { current, kinds, items })
}

/// The `path` values of the web page for the items of genre `genre`: from the first item of the
/// list (`from` 0, a new option) with the fields of the genre and its `requestId`, else the next
/// items from `from` (the page scrolled).
pub fn paths(genre: u64, from: usize) -> Vec<Value> {
    let range = if from == 0 { json!({"from": 0, "to": FIRST_LAST}) } else { json!({"from": from, "to": from + MORE_COUNT - 1}) };
    let mut out = Vec::new();
    if from == 0 {
        out.push(json!(["genres", genre, ["id", "listId", "name", "requestId", "trackIds"]]));
        out.push(json!(["genres", genre, "su", "requestId"]));
    }
    out.push(json!(["genres", genre, "su", range, "itemSummary"]));
    out.push(json!(["genres", genre, "su", range, "reference", ["availability", "episodeCount", "inRemindMeList", "queue", "summary"]]));
    out
}

/// The number of cards a request asks for, from `from` on: a request that gives fewer cards ends
/// the list.
pub const fn asked(from: usize) -> usize {
    if from == 0 { FIRST_LAST + 1 } else { MORE_COUNT }
}

/// The reply for `cards` of genre `genre` that had `loaded` cards before: one row of cards (the
/// model puts them in the grid) and the cursor of the next ones. A request that gives all the
/// cards it asked for may have more after them; one that gives fewer ends the list.
pub fn reply(genre: u64, loaded: usize, cards: Vec<TitleRef>) -> GenrePage {
    let more = (cards.len() >= asked(loaded)).then(|| cursor(genre, loaded + cards.len()));
    let rows = if cards.is_empty() { Vec::new() } else { vec![crate::catalog::Row { rank: 0, id: crate::catalog::RowId { generation: 0, list_id: format!("genres-{genre}") }, context: "grid".into(), name: String::new(), length: cards.len(), items: cards }] };
    GenrePage { home: crate::catalog::Home { generation: 0, rows, billboard: None }, more }
}

/// The first reply: the menus and the first cards of the page, and the cursor of the next ones.
pub fn first(page: LangPage) -> FeedPage {
    let more = page.current.filter(|_| page.items.len() >= asked(0)).map(|id| cursor(id, page.items.len()));
    FeedPage { page: GenrePage { home: crate::catalog::Home { generation: 0, rows: Vec::new(), billboard: None }, more }, genres: Vec::new(), lang: Some(LangFeed { kinds: page.kinds, items: page.items }) }
}

// ---------------------------------------------------------------------------------------------
// The state of the page

/// One of the 2 menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Kind,
    Language,
}

impl Which {
    pub fn name(self) -> &'static str {
        match self {
            Which::Kind => "kind",
            Which::Language => "language",
        }
    }
}

/// The page of one service on the 按照語言瀏覽 tab (`Feed::lang`).
#[derive(Debug, Default)]
pub struct LangState {
    pub kinds: Vec<LangKind>,
    /// The kind and the language shown. None: every language of the kind.
    pub kind: usize,
    pub language: Option<usize>,
    /// The cards, as the list gives them. The grid is `rows` of the home view (`Model::lang_sync`).
    pub items: Vec<TitleRef>,
    /// The open menu and the item the keyboard marks.
    pub menu: Option<(Which, usize)>,
    /// The kind and the language that a pick asked for, until its reply is there.
    pub pending: Option<(usize, Option<usize>)>,
    /// The first request of the pick that is in flight. A reply of another request is dropped.
    pub want: Option<GenreMore>,
    /// The columns and the cards the rows of the home view were made for (`lang_sync`).
    pub built: (usize, usize),
}

impl LangState {
    /// The languages of the shown kind.
    pub fn languages(&self) -> &[Subgenre] {
        self.kinds.get(self.kind).map_or(&[], |k| k.languages.as_slice())
    }

    /// The names of the items of menu `which`.
    pub fn names(&self, which: Which) -> Vec<&str> {
        match which {
            Which::Kind => (0..self.kinds.len()).map(|i| KIND_LABELS[i.min(KIND_LABELS.len() - 1)]).collect(),
            Which::Language => self.languages().iter().map(|l| l.name.as_str()).collect(),
        }
    }

    /// The text of the button of menu `which`.
    pub fn label(&self, which: Which) -> &str {
        match which {
            Which::Kind => KIND_LABELS[self.kind.min(KIND_LABELS.len() - 1)],
            Which::Language => self.language.and_then(|i| self.languages().get(i)).map_or(ALL_LANGUAGES, |l| l.name.as_str()),
        }
    }
}

impl Model {
    /// The state of the 按照語言瀏覽 page that is on the screen.
    fn lang(&self) -> Option<(ServiceId, &LangState)> {
        // Only the state of this tab has a `LangState` (`self.home` is the state of the tab shown,
        // or of the tab a reply is for: `with_tab`).
        self.home.head.feeds.iter().find_map(|(s, f)| f.lang.as_ref().map(|l| (*s, l)))
    }

    fn lang_mut(&mut self) -> Option<(ServiceId, &mut LangState)> {
        self.home.head.feeds.iter_mut().find_map(|(s, f)| f.lang.as_mut().map(|l| (*s, l)))
    }

    /// The page on the screen is the grid page: its cards are a grid, not rows with titles.
    pub fn lang_grid(&self) -> bool {
        self.lang().is_some()
    }

    /// The state of the page for the drawing: the menus, their buttons and the open menu.
    pub fn lang_view(&self) -> Option<&LangState> {
        self.lang().map(|(_, l)| l)
    }

    /// A menu is open.
    pub fn lang_menu_open(&self) -> bool {
        self.lang().is_some_and(|(_, l)| l.menu.is_some())
    }

    /// The first reply of the page (`Source::feed`), with the state of the page as `self.home`
    /// (`with_tab`): the menus, the first cards, the cursor of the next ones.
    pub(crate) fn lang_ready(&mut self, service: ServiceId, more: Option<GenreMore>, feed: LangFeed, now: Instant) {
        let Some(since) = self.home.sections.iter().find(|s| s.service == service).map(|s| s.since) else { return };
        if let Some(sec) = self.home.sections.iter_mut().find(|s| s.service == service) {
            sec.load = crate::browse::Load::Ready;
        }
        let (items, kinds, has_more) = (feed.items.len(), feed.kinds.len(), more.is_some());
        let state = LangState { kinds: feed.kinds, items: feed.items, ..LangState::default() };
        self.home.head.feeds.insert(service, crate::browse_feed::Feed { more, lang: Some(state), ..Default::default() });
        self.home.focus = 0;
        self.lang_sync();
        self.scroll_to(0.0);
        self.log(now, format!("page=languages ready ms={} service={} items={items} kinds={kinds} more={}", now.saturating_duration_since(since).as_millis(), service.name(), if has_more { "yes" } else { "no" }));
    }

    /// The reply of `Source::genre_more` for the page (`Job::PageMore`), with the state of the page
    /// as `self.home` (`with_tab`). The reply of a pick (`more.after` is `RESET`) replaces the
    /// cards; the others add to them. A reply of another request than the pick in flight is
    /// dropped. A failure keeps the cards and the picks (one log line).
    pub(crate) fn lang_more_done(&mut self, service: ServiceId, more: &GenreMore, r: Result<GenrePage, PageError>, now: Instant) {
        let Some(feed) = self.home.head.feeds.get_mut(&service) else { return };
        let Some(lang) = feed.lang.as_mut() else { return };
        if lang.want.as_ref().is_some_and(|w| w != more) {
            self.log(now, "drop reply of a pick that is not the last one");
            return;
        }
        let reset = more.after == RESET;
        lang.want = None;
        feed.busy = false;
        match r {
            Ok(p) => {
                feed.more = p.more;
                let cards: Vec<TitleRef> = p.home.rows.into_iter().flat_map(|r| r.items).collect();
                let n = cards.len();
                if reset {
                    if let Some((kind, language)) = lang.pending.take() {
                        (lang.kind, lang.language) = (kind, language);
                    }
                    lang.items = cards;
                } else {
                    lang.items.extend(cards);
                }
                lang.built = (0, 0);
                let total = lang.items.len();
                self.lang_sync();
                if reset {
                    // The first card has the focus.
                    let start = self.rows_of(service).start;
                    self.home.focus = start;
                    if let Some(r) = self.home.rows.get_mut(start) {
                        r.col = 0;
                    }
                    self.scroll_to(0.0);
                    self.log(now, format!("page=languages pick ready items={total}"));
                } else {
                    self.log(now, format!("page=languages more ready items={n} total={total}"));
                }
            }
            Err(e) => {
                lang.pending = None;
                self.log(now, format!("error page=languages {} ({e})", if reset { "pick" } else { "more" }));
            }
        }
    }

    /// Every frame of the page, after the drawing set the columns (`HomeState::vis_cols`): the
    /// cards are the rows of the home view, as many in a row as the window shows. The rows are
    /// made again when the columns or the cards changed; the focused card stays the focused card.
    pub fn lang_sync(&mut self) {
        let cols = self.home.vis_cols.max(1);
        let Some((service, lang)) = self.lang() else { return };
        if lang.built == (cols, lang.items.len()) {
            return;
        }
        let (old_cols, n) = (lang.built.0.max(1), lang.items.len());
        let range = self.rows_of(service);
        let focus = (self.home.focus >= range.start && self.home.focus < range.end).then(|| (self.home.focus - range.start) * old_cols + self.home.rows[self.home.focus].col);
        let Some((_, lang)) = self.lang_mut() else { return };
        lang.built = (cols, n);
        let items = lang.items.clone();
        let rows: Vec<crate::browse::RowState> = items
            .chunks(cols)
            .enumerate()
            .map(|(i, c)| crate::browse::RowState {
                service,
                next: None,
                row: crate::catalog::Row { rank: i, id: crate::catalog::RowId { generation: 0, list_id: format!("lang-{i}") }, context: "grid".into(), name: String::new(), length: c.len(), items: c.to_vec() },
                loading: false,
                failed: false,
                col: 0,
                left: 0,
                asked: None,
                end_wait: false,
                svc: Vec::new(),
            })
            .collect();
        let anchor = self.anchor();
        self.home.rows.splice(range.clone(), rows);
        match focus {
            Some(f) => {
                let f = f.min(n.saturating_sub(1));
                self.home.focus = range.start + f / cols;
                if let Some(r) = self.home.rows.get_mut(self.home.focus) {
                    r.col = f % cols;
                }
            }
            None => self.home.focus = self.home.focus.min(self.home.rows.len().saturating_sub(1)),
        }
        self.restore(anchor);
    }

    // ---- the menus ----

    /// A click on the button of menu `which`: open it, close it when it is open, or open it and
    /// close the other one (no request, REQ-UX-060 (3)).
    pub fn lang_menu_toggle(&mut self, which: Which, now: Instant) {
        let Some((_, lang)) = self.lang_mut() else { return };
        let n = lang.names(which).len();
        if n == 0 {
            return;
        }
        let open = lang.menu.map(|m| m.0) != Some(which);
        lang.menu = open.then_some((which, 0));
        self.log(now, if open { format!("menu={} open items={n}", which.name()) } else { format!("menu={} close via=button", which.name()) });
    }

    /// Close the open menu. True: one was open.
    pub fn lang_menu_close(&mut self, via: &str, now: Instant) -> bool {
        let mut closed = None;
        for f in self.home.head.feeds.values_mut() {
            if let Some(l) = f.lang.as_mut() {
                closed = closed.or(l.menu.take());
            }
        }
        if let Some((which, _)) = closed {
            self.log(now, format!("menu={} close via={via}", which.name()));
        }
        closed.is_some()
    }

    /// `↑` `↓` while a menu is open: the highlight moves; the ends stay. True: the key was the menu's.
    pub fn lang_menu_key(&mut self, dir: crate::browse::Dir, now: Instant) -> bool {
        use crate::browse::Dir;
        let Some((_, lang)) = self.lang_mut() else { return false };
        let Some((which, i)) = lang.menu else { return false };
        let n = lang.names(which).len();
        let j = match dir {
            Dir::Up => i.saturating_sub(1),
            Dir::Down => (i + 1).min(n.saturating_sub(1)),
            Dir::Left | Dir::Right => i,
        };
        lang.menu = Some((which, j));
        if j != i {
            self.log(now, format!("focus menu={} index={j}", which.name()));
        }
        true
    }

    /// `Enter` while a menu is open: pick the highlighted item.
    pub fn lang_menu_enter(&mut self, now: Instant) {
        if let Some((_, l)) = self.lang()
            && let Some((which, i)) = l.menu
        {
            self.lang_pick(which, i, now);
        }
    }

    /// Item `i` of menu `which` (a click or `Enter`): the menu closes and one request asks for the
    /// list of its genre (`paths` from the first item). The cards stay until the reply is there;
    /// the shown kind and language change with it. The item that is shown already: no request.
    pub fn lang_pick(&mut self, which: Which, i: usize, now: Instant) {
        let Some((service, lang)) = self.lang_mut() else { return };
        lang.menu = None;
        let (kind, language, genre) = match which {
            Which::Kind => (i, None, lang.kinds.get(i).map(|k| k.id)),
            Which::Language => (lang.kind, Some(i), lang.languages().get(i).map(|l| l.id)),
        };
        let Some(genre) = genre else { return };
        if (kind, language) == (lang.kind, lang.language) {
            return;
        }
        let more = cursor(genre, 0);
        lang.pending = Some((kind, language));
        lang.want = Some(more.clone());
        if let Some(f) = self.home.head.feeds.get_mut(&service) {
            f.busy = true;
        }
        self.log(now, format!("menu={} pick index={i}", which.name()));
        self.send(Job::PageMore { service, kind: NavPage::Languages, more }, false);
    }
}

/// The space under the heading line of the grid page, so that an open card of the first line
/// (`CARD_SCALE` times the size of the tile, centred on it) does not cover the 2 buttons: it
/// grows `(CARD_SCALE - 1) / 2` of the tile height up. `line_h` is the height of a line of the grid (`HomeState::grid_h`).
pub fn head_gap(line_h: f32) -> f32 {
    (line_h - crate::theme::grid::ROW_GAP) * (crate::browse_home::CARD_SCALE - 1.0) / 2.0 + 4.0
}

// ---------------------------------------------------------------------------------------------
// The 2 buttons and their menus (`docs/design/UX-NAV-LANG.md` section 2)

/// The rectangles of the 2 buttons after the heading that ends at `heading_right`, centred on `cy`.
pub fn button_rects(heading_right: f32, cy: f32) -> [Rect; 2] {
    let kind = Rect::from_min_size(Pos2::new(heading_right + gm::BTN_GAP, cy - gm::BTN_H / 2.0), Vec2::new(gm::BTN_W, gm::BTN_H));
    let language = Rect::from_min_size(Pos2::new(kind.right() + crate::theme::lang_grid::BTN_SPACE, kind.top()), Vec2::new(crate::theme::lang_grid::LANGUAGE_BTN_W, gm::BTN_H));
    [kind, language]
}

/// A button of the page: the label and a down arrow in a pill, as the 類型 button
/// (`browse_feed::draw_button`). Returns the response; hover alone opens nothing.
pub fn draw_button(ui: &mut egui::Ui, r: Rect, label: &str, open: bool, id: &str) -> egui::Response {
    use crate::theme::home::{BAR_BG_HOVER, BAR_BG_SELECTED, BAR_TEXT_SELECTED, RADIUS_BAR_ITEM};
    let resp = ui.interact(r, egui::Id::unique(("lang-menu-button", id)), Sense::click());
    let p = ui.painter();
    if open {
        p.rect_filled(r, RADIUS_BAR_ITEM, BAR_BG_SELECTED);
    } else if resp.hovered() {
        p.rect_filled(r, RADIUS_BAR_ITEM, BAR_BG_HOVER);
    }
    p.rect_stroke(r, RADIUS_BAR_ITEM, Stroke::new(1.0, BAR_TEXT_SELECTED), StrokeKind::Inside);
    // The label is cut at the arrow (the longest language names are 6 characters).
    let text = r.shrink2(Vec2::new(14.0, 0.0)).with_max_x(r.right() - 36.0);
    p.with_clip_rect(text).text(Pos2::new(text.left(), r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(gm::FONT), BAR_TEXT_SELECTED);
    let c = Pos2::new(r.right() - 20.0, r.center().y);
    p.add(egui::Shape::convex_polygon(vec![c + Vec2::new(-5.0, -3.0), c + Vec2::new(5.0, -3.0), c + Vec2::new(0.0, 4.0)], BAR_TEXT_SELECTED, Stroke::NONE));
    resp
}

/// The open menu of `names` under `btn`, with item `highlight` marked for the keyboard and item
/// `shown` marked as the one in use (the shape and the items of the 類型 menu). Returns the click.
pub fn draw_menu(ui: &mut egui::Ui, btn: Rect, names: &[&str], highlight: usize, shown: Option<usize>) -> Option<MenuHit> {
    use crate::theme::home::{BAR_BG_SELECTED, FOCUS, FOCUS_W, MENU_BG, RADIUS_MENU, RADIUS_MENU_FOCUS};
    let area = crate::browse_feed::menu_area(btn, names.len());
    let mut hit = None;
    egui::Area::new(egui::Id::unique("lang-menu")).order(egui::Order::Foreground).fixed_pos(area.min).show(ui.ctx(), |ui| {
        ui.painter().rect_filled(area.expand(gm::PAD), RADIUS_MENU, MENU_BG);
        for (i, name) in names.iter().enumerate() {
            let ir = crate::browse_feed::item_rect(btn, i);
            let resp = ui.interact(ir, egui::Id::unique(("lang-item", i)), Sense::click());
            if shown == Some(i) {
                ui.painter().rect_filled(ir, RADIUS_MENU_FOCUS, BAR_BG_SELECTED);
            }
            if resp.hovered() {
                ui.painter().rect_filled(ir, RADIUS_MENU_FOCUS, crate::theme::home::BAR_BG_HOVER);
            }
            ui.painter().text(Pos2::new(ir.left() + 16.0, ir.center().y), Align2::LEFT_CENTER, name, FontId::proportional(gm::FONT), Color32::WHITE);
            if i == highlight {
                ui.painter().rect_stroke(ir.shrink(1.0), RADIUS_MENU_FOCUS, Stroke::new(FOCUS_W, FOCUS), StrokeKind::Inside);
            }
            if resp.clicked() {
                hit = Some(MenuHit::Pick(i));
            }
        }
    });
    // A click anywhere else closes the menu (a click on a button toggles its menu).
    let outside = ui.ctx().input(|i| i.pointer.primary_released() && i.pointer.interact_pos().is_some_and(|p| !area.expand(gm::PAD).contains(p) && !btn.contains(p)));
    if hit.is_none() && outside {
        hit = Some(MenuHit::Close);
    }
    hit
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atom(v: Value) -> Value {
        json!({"$type": "atom", "value": v})
    }

    fn video(id: u64) -> Value {
        json!({"itemSummary": atom(json!({"title": format!("t{id}"), "type": "movie", "boxArt": {"url": format!("https://img.invalid/{id}.jpg"), "width": 665, "height": 375}}))})
    }

    fn html(cache: &Value) -> String {
        format!("<html><script>netflix.falcorCache = {cache};</script></html>")
    }

    /// 3 kinds (ids given out of order), each with `names` as languages; the page's own genre has `n` cards.
    fn cache(n: u64) -> Value {
        let su: serde_json::Map<String, Value> = (0..n).map(|i| (i.to_string(), json!({"$type": "ref", "value": ["videos", (100 + i).to_string()]}))).collect();
        let videos: serde_json::Map<String, Value> = (0..n).map(|i| ((100 + i).to_string(), video(100 + i))).collect();
        let sub = |base: u64| {
            json!({"subgenres": {
                "0": {"id": atom(json!(base)), "name": atom(json!(format!("a{base}"))), "languageCode": atom(json!("ja"))},
                // The atom has no value: no name, not listed. An id given as text is read.
                "1": {"id": atom(json!(base + 1)), "name": {"$type": "atom"}, "languageCode": atom(json!("ko"))},
                "2": {"id": atom(json!((base + 2).to_string())), "name": atom(json!(format!("c{base}")))},
                "3": {"id": atom(json!(base + 3)), "name": atom(json!("  "))}
            }})
        };
        json!({"genres": {"81586478": sub(300), "81555714": sub(100), "81586477": sub(200), "107548": {"id": atom(json!(107548)), "su": su}}, "videos": videos})
    }

    #[test]
    fn page_gives_the_kinds_the_options_and_the_first_cards() {
        let p = parse_page(&html(&cache(3))).unwrap();
        // The smallest id first: 原音, 配音, 字幕. An option without a value is not listed.
        assert_eq!(p.kinds.iter().map(|k| k.id).collect::<Vec<_>>(), [81555714, 81586477, 81586478]);
        assert_eq!(p.kinds[0].languages, [Subgenre { id: 100, name: "a100".into() }, Subgenre { id: 102, name: "c100".into() }]);
        assert_eq!(p.kinds[2].languages.len(), 2);
        assert_eq!(p.current, Some(107548));
        assert_eq!(p.items.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["100", "101", "102"]);
        // 3 kinds and the 4th genre (the page's own, no `subgenres`) is no kind.
        assert_eq!(p.kinds.len(), 3);
    }

    #[test]
    fn page_without_cache_genres_or_cards() {
        assert_eq!(parse_page("<html></html>"), Err("no falcorCache"));
        assert_eq!(parse_page("<script>netflix.falcorCache = {oops};</script>"), Err("falcorCache is not JSON"));
        let p = parse_page(&html(&json!({"genres": {}}))).unwrap();
        assert_eq!((p.current, p.kinds.len(), p.items.len()), (None, 0, 0));
    }

    /// The `path` values are those of the web page (`docs/qa/NF-OBS-BATCH1.md` item 72): the
    /// fields of the genre and the `requestId` with the first 49 cards, then the next ones.
    #[test]
    fn paths_are_the_web_ones() {
        let r = ["availability", "episodeCount", "inRemindMeList", "queue", "summary"];
        assert_eq!(
            paths(81555714, 0),
            vec![
                json!(["genres", 81555714, ["id", "listId", "name", "requestId", "trackIds"]]),
                json!(["genres", 81555714, "su", "requestId"]),
                json!(["genres", 81555714, "su", {"from": 0, "to": 48}, "itemSummary"]),
                json!(["genres", 81555714, "su", {"from": 0, "to": 48}, "reference", r]),
            ]
        );
        assert_eq!(paths(107548, 49), vec![json!(["genres", 107548, "su", {"from": 49, "to": 96}, "itemSummary"]), json!(["genres", 107548, "su", {"from": 49, "to": 96}, "reference", r])]);
        // From the number of cards loaded, so no card is skipped.
        assert_eq!(paths(1, 24)[0], json!(["genres", 1, "su", {"from": 24, "to": 71}, "itemSummary"]));
    }

    #[test]
    fn cursor_and_the_end_of_a_list() {
        assert_eq!(parse_cursor(&cursor(107548, 49)), Some((107548, 49)));
        assert_eq!(parse_cursor(&GenreMore { page_id: "locos:x".into(), after: "4".into() }), None);
        let cards = |n: u64| (0..n).map(|i| TitleRef { id: i.to_string(), kind: crate::catalog::Kind::Movie, title: String::new(), poster: None, runtime_s: None, bookmark_s: None, logo: None }).collect::<Vec<_>>();
        // A full request may have more after it; a short one, or none, ends the list.
        assert_eq!(reply(7, 0, cards(49)).more, Some(cursor(7, 49)));
        assert_eq!(reply(7, 49, cards(48)).more, Some(cursor(7, 97)));
        assert!(reply(7, 0, cards(48)).more.is_none());
        assert!(reply(7, 49, cards(47)).more.is_none());
        assert!(reply(7, 0, Vec::new()).home.rows.is_empty());
        // The first reply: 49 cards of the page's genre, else no cursor.
        let page = |n| LangPage { current: Some(5), kinds: Vec::new(), items: cards(n) };
        assert_eq!(first(page(49)).page.more, Some(cursor(5, 49)));
        assert!(first(page(24)).page.more.is_none());
    }

    #[test]
    fn items_of_a_falcor_answer() {
        let g = json!({"genres": {"9": {"su": {"0": {"$type": "ref", "value": ["videos", "1"]}, "1": {"$type": "ref", "value": ["videos", "2"]}}}}, "videos": {"1": video(1), "2": video(2)}});
        assert_eq!(su_items(&g, 9).iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["1", "2"]);
        assert!(su_items(&g, 10).is_empty());
    }

    // ---- the page in the browse model ----

    use crate::browse::{run_job, Done, FakeSource, Reply, Sources};
    use crate::catalog::CatalogError;
    use crate::service::Source;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::Duration;

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse")
    }

    fn sources() -> Sources {
        let mut nf = FakeSource::load(&fixtures()).unwrap();
        nf.delay = Duration::ZERO;
        nf.fail.clear();
        let nf: Arc<dyn Source> = Arc::new(nf);
        Sources::from([(ServiceId::Netflix, nf)])
    }

    fn settle(m: &mut Model, srcs: &Sources, now: Instant) {
        while !m.out.is_empty() {
            for (job, pgen) in std::mem::take(&mut m.out) {
                let reply = run_job(srcs[&job.service()].as_ref(), &job);
                m.apply(Done { job, pgen, reply }, now);
            }
        }
    }

    /// The home, then 按照語言瀏覽 open and loaded.
    fn open() -> (Model, Sources, Instant) {
        let srcs = sources();
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t);
        for (s, src) in &srcs {
            m.set_pages(*s, src.pages());
        }
        settle(&mut m, &srcs, t);
        m.open_page(NavPage::Languages, t);
        settle(&mut m, &srcs, t);
        (m, srcs, t)
    }

    fn lang(m: &Model) -> &LangState {
        m.lang_view().expect("the grid page")
    }

    fn logged(m: &Model, what: &str) -> usize {
        m.logs.iter().filter(|l| l.contains(what)).count()
    }

    fn cards_in_rows(m: &Model) -> usize {
        m.home.rows.iter().map(|r| r.row.items.len()).sum()
    }

    /// REQ-UX-060 (3): the page is a grid under 2 menus; the first 49 cards come with the page, a
    /// menu opens with no request, and the next cards come when the page is scrolled to its end.
    #[test]
    fn page_is_a_grid_with_2_menus_and_loads_more_at_its_end() {
        let (mut m, srcs, t) = open();
        let l = lang(&m);
        assert_eq!((l.items.len(), l.kinds.len(), l.kind, l.language), (49, 3, 0, None));
        assert_eq!((l.label(Which::Kind), l.label(Which::Language)), ("原音", ALL_LANGUAGES));
        // The names are those of the file; a language without a name is not listed.
        assert_eq!(l.names(Which::Kind), ["原音", "配音", "字幕"]);
        assert_eq!(l.names(Which::Language).len(), 12);
        assert_eq!(l.names(Which::Language)[..3], ["日語", "韓語", "法語"]);
        // Rows of the window's columns, no row title.
        assert_eq!((m.home.rows.len(), cards_in_rows(&m), m.home.vis_cols), (10, 49, 5));
        assert!(m.home.rows.iter().all(|r| r.row.name.is_empty() && r.next.is_none() && r.row.items.len() <= 5));
        assert_eq!(logged(&m, "page=languages ready"), 1, "{:?}", m.logs);
        assert!(m.logs.iter().any(|l| l.contains("items=49 kinds=3 more=yes")), "{:?}", m.logs);
        // A menu opens and closes with no request.
        m.lang_menu_toggle(Which::Language, t);
        assert!(m.lang_menu_open() && m.feed_menu_open());
        m.lang_menu_toggle(Which::Kind, t);
        assert_eq!(lang(&m).menu, Some((Which::Kind, 0)), "the other menu takes its place");
        assert!(m.feed_menu_close("esc", t) && !m.lang_menu_open());
        assert!(m.out.is_empty());
        // Not at the end of the page: no request. At the end: one, the cards after the 49.
        m.scroll_to(0.0);
        m.feed_check(t);
        assert!(m.out.is_empty(), "{:?}", m.out);
        m.scroll_to(1.0e6);
        m.feed_check(t);
        m.feed_check(t);
        assert!(matches!(m.out.as_slice(), [(Job::PageMore { kind: NavPage::Languages, more, .. }, _)] if parse_cursor(more) == Some((107548, 49))), "{:?}", m.out);
        settle(&mut m, &srcs, t);
        assert_eq!((lang(&m).items.len(), cards_in_rows(&m)), (60, 60));
        // The list gave fewer cards than asked for: the end.
        m.feed_check(t);
        assert!(m.out.is_empty());
        assert_eq!(logged(&m, "page=languages more ready items=11 total=60"), 1, "{:?}", m.logs);
        let log = m.logs.join("\n");
        assert!(!log.contains("日語") && !log.contains("107548"), "counts only: {log}");
    }

    /// A pick is one request for the genre of the option; the cards are replaced when the reply is
    /// there. The item that is shown already sends nothing.
    #[test]
    fn a_pick_sends_one_request_and_replaces_the_cards() {
        let (mut m, srcs, t) = open();
        m.lang_pick(Which::Language, 1, t);
        assert!(matches!(m.out.as_slice(), [(Job::PageMore { kind: NavPage::Languages, more, .. }, _)] if *more == cursor(90000101, 0)), "{:?}", m.out);
        assert_eq!(lang(&m).label(Which::Language), ALL_LANGUAGES, "the buttons change with the reply");
        settle(&mut m, &srcs, t);
        let l = lang(&m);
        assert_eq!((l.items.len(), l.label(Which::Language), l.label(Which::Kind)), (18, "韓語", "原音"));
        assert_eq!((cards_in_rows(&m), m.home.focus, m.home.scroll), (18, 0, 0.0));
        // 18 cards are fewer than asked for: no request for more.
        m.feed_check(t);
        assert!(m.out.is_empty());
        // The same item again: nothing.
        m.lang_pick(Which::Language, 1, t);
        assert!(m.out.is_empty());
        // The kind 字幕: its own genre, and no language picked.
        m.lang_pick(Which::Kind, 2, t);
        assert!(matches!(m.out.as_slice(), [(Job::PageMore { more, .. }, _)] if *more == cursor(81586478, 0)), "{:?}", m.out);
        settle(&mut m, &srcs, t);
        let l = lang(&m);
        assert_eq!((l.items.len(), l.label(Which::Kind), l.label(Which::Language), l.names(Which::Language).len()), (49, "字幕", ALL_LANGUAGES, 7));
        // 130 cards: 49 with the pick, 48 and 33 when the page is scrolled to its end, then no more.
        for total in [97, 130] {
            m.scroll_to(1.0e6);
            m.feed_check(t);
            assert_eq!(m.out.len(), 1, "{total}: {:?}", m.out);
            settle(&mut m, &srcs, t);
            assert_eq!(lang(&m).items.len(), total);
        }
        m.scroll_to(1.0e6);
        m.feed_check(t);
        assert!(m.out.is_empty());
    }

    /// The reply of a pick that is not the last one is dropped.
    #[test]
    fn the_reply_of_an_older_pick_is_dropped() {
        let (mut m, srcs, t) = open();
        m.lang_pick(Which::Language, 0, t);
        let first = std::mem::take(&mut m.out);
        m.lang_pick(Which::Language, 1, t);
        let second = std::mem::take(&mut m.out);
        for (job, pgen) in first {
            let reply = run_job(srcs[&job.service()].as_ref(), &job);
            m.apply(Done { job, pgen, reply }, t);
        }
        assert_eq!((lang(&m).items.len(), logged(&m, "drop reply of a pick")), (49, 1), "{:?}", m.logs);
        assert!(m.home.head.feeds[&ServiceId::Netflix].busy, "the last pick is still asked for");
        for (job, pgen) in second {
            let reply = run_job(srcs[&job.service()].as_ref(), &job);
            m.apply(Done { job, pgen, reply }, t);
        }
        assert_eq!((lang(&m).items.len(), lang(&m).label(Which::Language)), (18, "韓語"));
        assert!(!m.home.head.feeds[&ServiceId::Netflix].busy);
    }

    /// A failed pick keeps the cards and the shown options (one log line); a later pick works.
    #[test]
    fn a_failed_pick_keeps_the_cards() {
        let (mut m, srcs, t) = open();
        m.lang_pick(Which::Kind, 1, t);
        for (job, pgen) in std::mem::take(&mut m.out) {
            m.apply(Done { job, pgen, reply: Reply::Genre(Err(PageError::Failed(CatalogError::Network))) }, t);
        }
        let l = lang(&m);
        assert_eq!((l.items.len(), l.label(Which::Kind), l.pending), (49, "原音", None));
        assert_eq!(logged(&m, "error page=languages pick"), 1, "{:?}", m.logs);
        assert!(!m.home.head.feeds[&ServiceId::Netflix].busy);
        m.lang_pick(Which::Kind, 1, t);
        settle(&mut m, &srcs, t);
        assert_eq!((lang(&m).items.len(), lang(&m).label(Which::Kind)), (20, "配音"));
    }

    /// The rows follow the columns of the window, and the focused card stays the focused card.
    #[test]
    fn rows_follow_the_columns_and_keep_the_focus() {
        let (mut m, _srcs, _t) = open();
        m.home.focus = 1;
        m.home.rows[1].col = 2;
        // Card 7 with 5 columns; with 3 it is the 2nd of row 2.
        m.home.vis_cols = 3;
        m.lang_sync();
        assert_eq!((m.home.rows.len(), cards_in_rows(&m), m.home.focus, m.home.rows[m.home.focus].col), (17, 49, 2, 1));
        m.home.vis_cols = 6;
        m.lang_sync();
        assert_eq!((m.home.rows.len(), m.home.focus, m.home.rows[m.home.focus].col), (9, 1, 1));
        // The same columns and cards: nothing is made again.
        let built = lang(&m).built;
        m.lang_sync();
        assert_eq!(lang(&m).built, built);
    }

    /// Menu keys: `↓` `↑` move the mark (the ends stay), `Enter` picks it.
    #[test]
    fn menu_keys_move_and_pick() {
        use crate::browse::Dir;
        let (mut m, srcs, t) = open();
        assert!(!m.lang_menu_key(Dir::Down, t), "no menu: not the menu's key");
        m.lang_menu_toggle(Which::Kind, t);
        for _ in 0..5 {
            assert!(m.feed_menu_key(Dir::Down, t));
        }
        assert_eq!(lang(&m).menu, Some((Which::Kind, 2)));
        assert!(m.feed_menu_key(Dir::Up, t));
        m.feed_menu_enter(t);
        assert!(!m.lang_menu_open());
        settle(&mut m, &srcs, t);
        assert_eq!(lang(&m).label(Which::Kind), "配音");
    }
}
