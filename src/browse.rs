//! Browse pages (B3): home rows, details, seasons and episodes, search.
//!
//! - Data comes from a `Source`: `Catalog` (real account, qa only) or `FakeSource` (JSON files,
//!   with a delay and failure windows, for development and tests).
//! - Services (TD-MULTISRC): a title is a `TitleKey` (service and id). The window holds one
//!   `Source` and one optional `Opener` per `ServiceId` (`Services`). A request goes to the
//!   source of its service; a title plays with the opener of its service (license and progress
//!   reports too, M3). A play start logs `play service=<name>` (REQ-MSV-020). A service
//!   without an opener shows `NOT_WIRED` and sends no play request.
//! - Search (M2, REQ-MSV-010～012): a term goes to every service at once (one search lane per
//!   service). The results are grouped by service, in the home section order, under the plain
//!   service name; the same title in two services stays in both groups. Each group shows when
//!   its own reply comes; a failed group shows "<service> 搜尋失敗" while the others show their
//!   results. A reply for an older term is dropped (one generation per service).
//! - Retry by key (review N2, REQ-UX-050): `F5` sends the failed parts of the page again (home
//!   sections, details, search groups), also while other sections or groups have content.
//! - Home sections (M1, REQ-MSV-001～004): one section per service, in `ServiceId` order
//!   (Netflix, then Disney+). Its title is the plain service name (`ServiceId::label`) in the
//!   normal text colour. Each section loads on its own (home and row requests have one worker
//!   lane per service): the first one ready shows first, the others show "載入中…", and a failed
//!   one shows its error and retry button while the others work. The same title in two services
//!   stays two titles, one in each section (REQ-MSV-003). Rows are ordered by `Row::rank`; the
//!   rank is never an index (D1-CATALOG review N4).
//! - Every catalog call runs on a worker thread. The UI thread never blocks: results come back
//!   on a channel and wake the UI with `request_repaint`. At most one request of each kind is
//!   in flight; a newer one waits and replaces any older waiting one.
//! - Each request carries the generation of its page. A result whose generation is no longer
//!   current (the user left the page, picked another season, typed another term, or the home
//!   was loaded again) is dropped. The home page stays in memory while details or search are
//!   open, so row pages for it are kept.
//! - Repaint only on input, on a finished request, on the search debounce timer, on the next
//!   `NFVIEW_UI_SCRIPT` action, and every 100 ms while a visible poster is still loading
//!   (REQ-BRW-061). The only animation is the spinner of the loading screen (REQ-UX-070).
//! - Neutral colours (REQ-BRW-072): greys and the `ACCENT` light grey of `ui.rs`. No title
//!   logo images are requested.
//! - Playback (B3-PLAY): Enter on the details page (or a click on an episode or the play
//!   button) opens the title on a worker thread (`Opener`, then `Engine::start`) while the
//!   window shows the loading screen instead of the page (REQ-UX-070, lead decision 132:
//!   opaque black, one spinner, no text; `Esc` cancels). Then the playback screen
//!   (`ui::Player`) runs in this window; it keeps the spinner until its first frame. Back on the details page (`Esc`, `Q`, end of the last episode), `Engine::finish`
//!   has released the license, so the same title can play again at once (no E123).
//! - A YouTube video plays in a second window (`Popup`, REQ-YT-140..145, lead decision 247): an
//!   immediate viewport with the loading screen, the player, the error and the end screen. This
//!   window stays as it is and keeps its input. One player window at most.
//! - End of a movie (REQ-UX-034, DEF-PLAY-END-MOVIE): the player shows its post-play screen
//!   and keeps the engine (as while paused). "返回瀏覽", `Esc` or `Enter` there close it like
//!   `Esc` above; `Q` (`ui::QUIT`) finishes the engine (license released), then ends the
//!   program.
//! - Next episode (REQ-UX-035, DEF-UX-NEXT-TRANSITION): when the player closes with a next
//!   episode, the window keeps its fullscreen state and shows only the loading screen
//!   (`Transit`, REQ-UX-070) until the next player opens: no details page, no episode list, no
//!   page input. `Esc` goes back to the details page; a failed start shows the error
//!   with "重試" and "返回". The log has one `next transition frame=` line per frame with the
//!   page draws since the start (0).
//! - Retry after E123 (G7-RETRY): the E123 screen of the player has a retry button (`Enter`).
//!   The player is dropped, then a start worker finishes the old engine (threads joined) and
//!   only then opens the title and starts a new engine (`retry_work`), with the loading screen
//!   (`Esc` cancels and goes back to the details page). A retry waits `ui::RETRY_GAP` after the start
//!   of the failed attempt.
//! - Ctrl-C (`interrupt`): on a browse page the program ends at once; while a title starts or
//!   plays, the start is cancelled or the engine is stopped and finished (license released)
//!   first; a second press then only prints a message (DEF-BROWSE-CTRLC). Exit code 130.
//! - Logs start with `[browse] t=<secs>`. They never contain a search term, an image URL query
//!   string, a cookie or a catalog response body. Catalog responses stay in memory (REQ-BRW-071).

use crate::browse_relogin::{self, Auth, Auths, Watch};
use crate::catalog_cache::{self, Cached};
use crate::catalog::{Billboard, CatalogError, CurrentEp, Details, Episode, Home, Image, Kind, Page, Row, RowId, RowOutcome, Season, Similar, TitleRef, PAGE};
use crate::engine::{self, Engine};
use crate::playreport::{self, PlayReport};
use crate::poster::{self, Posters};
pub use crate::service::{Res, Source};
use crate::browse_pagekeys::PageKey;
use crate::service::{NavPage, PageError, PageEvent, PageUpdate, Profile, ProfileError, Secret, ServiceId, TitleKey};
use crate::subs_render;
use crate::browse_details as details;
use crate::browse_home::{self as home, BarHit, BarView, Focus, Head, Lists, Nav};
use crate::browse_nav::{NavState, Tab};
use crate::browse_notify as notify;
use crate::browse_profile::{self as profile, MenuKey, Profiles};
use crate::browse_services::{self as svcset, Change, ServiceSet, SetKey};
use crate::browse_accounts as acct;
use crate::browse_settings as bset;
use crate::{nfsource, ui};
use crate::theme::browse::{
    ACCENT, BG, DIM, FONT_ERROR, FONT_NOTICE, FONT_RELOGIN_BUTTON, FONT_RETRY_BUTTON, FONT_ROW_COUNT, FONT_ROW_PLACEHOLDER, 
    FONT_SEARCH_FIELD, FONT_SEARCH_GROUP_TITLE, FONT_SEARCH_STATUS, FONT_SECTION_STATUS, FONT_SECTION_TITLE,
    EXPIRED_BAR_BOX_H, EXPIRED_BAR_H, EXPIRED_BG, EXPIRED_BUTTON, EXPIRED_EDGE, EXPIRED_PAD, EXPIRED_RADIUS, FONT_EXPIRED_NOTE, FONT_EXPIRED_TITLE,
    FONT_STATUS, FONT_TILE_TITLE, FONT_TRANSIT_BUTTON, FONT_TRANSIT_ERROR, FONT_TRANSIT_HINT, FONT_TRANSIT_TITLE, GAP, MARGIN,
    NOTICE_BG, PAGE_PAD, PROFILE_BUTTON_W, RADIUS_NOTICE, RADIUS_PROGRESS, RADIUS_TILE, RADIUS_TRANSIT_BUTTON,
    RETRY_BUTTON, ROW_PLACEHOLDER_BG, SEARCH_FIELD_H, SEARCH_FIELD_MAX_W, SEARCH_STATUS_H, SECTION_BOX_H, SECTION_H, SELECTION_BG,
    TILE_BAND, TILE_BG, TILE_H, TILE_W, TOP_BAR, TRACK, TRANSIT_BUTTON, TRANSIT_BUTTON_H, TRANSIT_BUTTON_HOVER,
    TRANSIT_BUTTON_W, WIDGET_ACTIVE, WIDGET_HOVERED, WIDGET_INACTIVE, WINDOW_FILL,
};
use anyhow::{anyhow, bail, Context as _, Result};
use eframe::egui::{self, Align2, Color32, Event, FontId, Key, Modifiers, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, Vec2};
use crate::browse_external as external;
use eframe::egui_wgpu::{self, wgpu};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Rows asked for on the home page, and items per row in the first page.
pub const HOME_ROWS: usize = 20;
pub const PER_ROW: usize = 20;
/// Search is sent this long after the last edit (REQ-BRW-032).
pub const DEBOUNCE: Duration = Duration::from_millis(300);
/// Poll interval while a visible poster is loading (`Posters` has no completion callback).
const POSTER_POLL: Duration = Duration::from_millis(100);
/// A failed playback start shows its message this long.
const NOTICE_FOR: Duration = Duration::from_secs(5);
/// Uploaded poster textures kept beyond the ones drawn in the current frame (665x375 RGBA is 1 MB each).
const TEX_KEEP: usize = 48;
/// Message of a play request on a title of a service without an opener (M1; M3 adds it).
pub const NOT_WIRED: &str = "這個來源的播放還沒有接上";

// Colours and sizes: `theme::browse` (neutral colours only, REQ-BRW-072).
/// `HomeState::row_h` until the renderer sets it: a home row in the default window width.
pub const ROW_H: f32 = crate::theme::home::row_h(crate::theme::WINDOW_SIZE_DEFAULT[0]);
/// `HomeState::view_h` until the renderer sets it: a section title and 3 rows.
/// The default of `HomeState::grid_h`: a line of grid cards at the default window width.
pub const GRID_H: f32 = ROW_H - crate::theme::home::ROW_GAP - crate::theme::home::ROW_TITLE_GAP - crate::theme::home::band_style(crate::theme::WINDOW_SIZE_DEFAULT[0]).row_title_h + crate::theme::grid::ROW_GAP;
pub const VIEW_H: f32 = PAGE_PAD + SECTION_H + 3.0 * ROW_H;
/// Search (M2): one row of result tiles.
const SEARCH_ROW_H: f32 = TILE_H + 24.0;

// ---------------------------------------------------------------------------------------------
// Sources

/// Requests of `op` (`home`, `row`, `details`, `seasons`, `episodes`, `search`, `continue`,
/// `list` or `all`) started between `from` and `to` after the source was created fail with
/// `CatalogError::Network` (the error `Catalog` returns after its 3 retries).
/// `op` may start with a service id (`disney.search`, `netflix.home`, M2): the window is for the
/// fake of that service. Without one it is for the Netflix fake (`FakeFail::of`).
#[derive(Debug, Clone, PartialEq)]
pub struct FakeFail {
    pub op: String,
    pub from: Duration,
    pub to: Duration,
}

impl FakeFail {
    /// `[<service>.]<op>:<from_s>:<to_s>`, for example `home:0:30` or `disney.search:0:60`.
    pub fn parse(s: &str) -> Result<FakeFail> {
        let p: Vec<&str> = s.split(':').collect();
        let secs = |x: &str| x.parse::<f64>().ok().and_then(|v| Duration::try_from_secs_f64(v).ok());
        match p.as_slice() {
            [op, a, b] => match (secs(a), secs(b)) {
                (Some(from), Some(to)) => {
                    let f = FakeFail { op: op.to_string(), from, to };
                    f.service()?;
                    Ok(f)
                }
                _ => bail!("bad fail window {s:?} (want [<service>.]<op>:<from_s>:<to_s>)"),
            },
            _ => bail!("bad fail window {s:?} (want [<service>.]<op>:<from_s>:<to_s>)"),
        }
    }

    /// The service of the window and the op without its service prefix.
    fn service(&self) -> Result<(ServiceId, &str)> {
        match self.op.split_once('.') {
            None => Ok((ServiceId::Netflix, &self.op)),
            Some((name, op)) => match [ServiceId::Netflix, ServiceId::Disney].into_iter().find(|s| s.name() == name) {
                Some(s) => Ok((s, op)),
                None => bail!("fail window op {:?}: unknown service {name:?} (netflix, disney)", self.op),
            },
        }
    }

    /// The windows of `all` for the fake of `service`, without the service prefix.
    pub fn of(all: &[FakeFail], service: ServiceId) -> Vec<FakeFail> {
        all.iter()
            .filter_map(|f| match f.service() {
                Ok((s, op)) if s == service => Some(FakeFail { op: op.to_string(), from: f.from, to: f.to }),
                _ => None,
            })
            .collect()
    }
}

struct FakeTitle {
    item: TitleRef,
    details: Details,
    seasons: Vec<(Season, Vec<Episode>)>,
    /// `content` of the title: the test content its episodes play (`FakeSource::content`).
    content: Option<String>,
    /// The trailers and the `content` each plays (`FakeSource::trailer_content`): `trailer`
    /// (UX-TRAILER-BTN, one item with an id only) or `trailers` (UX-TRAILER-LIST, items with a
    /// title, length and picture). Given by `detail_more`, as the `DetailModal` of Netflix
    /// (DEF-TRAILER-NOID). The Disney+ fake too (UX-TRAILER-DSN): its `trailer` keeps its
    /// `title`, and its picture is the backdrop.
    trailers: Vec<(crate::catalog::Trailer, String)>,
    /// The trailers come from `trailers`: `detail_more` gives them as `DetailModal::trailers`
    /// (else only the first id, as `promoVideo`).
    trailer_list: bool,
    /// `similars` (UX-DETAIL-SIMILAR): ids of other titles of the fake, in order.
    similars: Vec<String>,
    /// `collection` (UX-DETAIL-COLLECTION): the series name and the cards of its members, given
    /// by `detail_more` for a movie, as `PreviewModalVideoTitleGroup` of Netflix.
    collection: Option<crate::catalog::Collection>,
}

impl FakeTitle {
    /// The title as a card of the "類似影片" or "選集" section (UX-DETAIL-SIMILAR,
    /// UX-DETAIL-COLLECTION).
    fn card(&self) -> Similar {
        let (d, e) = (&self.details, &self.details.extra);
        let facts = crate::catalog::TitleFacts { year: d.year, maturity: d.maturity.clone(), maturity_reason: e.maturity_reason.clone(), quality: e.quality.clone(), kind_text: e.kind_text.clone(), runtime_s: d.runtime_s };
        Similar { item: self.item.clone(), facts, synopsis: Some(d.synopsis.clone()).filter(|s| !s.is_empty()) }
    }
}

#[derive(Clone)]
struct FakeRow {
    /// `rank` of the row in the file, else its position.
    rank: usize,
    context: String,
    name: String,
    items: Vec<TitleRef>,
}

/// Catalog from JSON files (see `tests/fixtures/browse/gen.py`): `titles.json` (and more titles
/// in any `titles-*.json`; search finds them), `home.json`, `config.json` (`delay_ms`, `fail` list of `{op, from_s, to_s}`). Image paths are files
/// relative to the directory (`poster::Config::allow_files`). No network.
/// The Disney+ fake (`load_disney`, M1): `disney-titles.json` and `disney-home.json`, string
/// ids, no delay. Its failure windows are the `fail` entries of `config.json` whose `op` starts
/// with `disney.` (M2, review N5). Ids are numbers or strings.
/// Profiles (P2, Netflix fake only): `profiles.json` (see `tests/fixtures/browse/gen-profiles.py`)
/// lists the profiles, each with its own home file. The fake session starts on the first one
/// (its home is `home.json`). Without the file, the fake has no profiles (`Unsupported`).
pub struct FakeSource {
    titles: HashMap<String, FakeTitle>,
    order: Vec<String>,
    /// The rows of `home.json`.
    rows: Arc<Vec<FakeRow>>,
    profiles: Option<FakeProfiles>,
    /// The top bar pages (UX-NAV-BAR): the rows of `page-<name>.json` (Netflix) or
    /// `disney-page-<name>.json` (Disney+), one file per page. No file: no such page.
    pages: BTreeMap<NavPage, Arc<Vec<FakeRow>>>,
    /// The grid pages of the Disney+ fake: `disney-grid-<name>.json` (UX-NAV-DSN-GRID).
    grids: BTreeMap<NavPage, Arc<FakeGrid>>,
    /// The billboard of `FAKE_HOME_UX` (UX-HOME), given with every home of the Netflix fake.
    billboard: Option<Box<Billboard>>,
    pub delay: Duration,
    pub fail: Vec<FakeFail>,
    t0: Instant,
    generation: AtomicU64,
    /// The service of this fake (catalog cache log lines).
    service: ServiceId,
    /// Catalog cache base (M5, `catalog::cache_base`): each home overwrites the cache of the
    /// fake session's current profile (`current_profile`). None: no cache (tests).
    pub cache_base: Option<std::path::PathBuf>,
    /// My list of each profile (index, 0 without profiles) after its first change (UX-MYLIST):
    /// the items of its `queue` row. In memory only, never written (REQ-CLI-063).
    lists: Mutex<HashMap<usize, Vec<TitleRef>>>,
    /// Ids rated 讚 in the Netflix fake after a press (UX-RATING-NF). In memory only.
    thumbs: Mutex<HashSet<String>>,
    /// The reminders set or taken off in this session, by title id (UX-REMIND). In memory only.
    reminders: Mutex<HashMap<String, bool>>,
    /// Ids whose `DetailModal` the Netflix fake gave (UX-HOVERCARD-NF): the cache of the real
    /// catalog; the second read logs no request.
    modals: Mutex<HashSet<String>>,
    /// The person pages and genre pages of the Netflix fake (UX-DETAIL-LINKS, `link_pages`), by
    /// the id of the link: a person's name and titles; a genre's first sections and the sections
    /// of each later `genre_more`.
    persons: HashMap<u64, (String, Vec<TitleRef>)>,
    genres: HashMap<u64, Vec<Vec<FakeRow>>>,
    /// What a genre file adds when its genre is a top bar page (UX-NAV-GENRE, `feed`): the
    /// billboard (`"billboard": <title id>`) and the genres of the 類型 menu (`"genres":
    /// [{"id", "name"}]`).
    feeds: HashMap<u64, FakeFeed>,
    /// The rows of the 最新熱門 page of the Netflix fake (UX-NAV-NEW, `latest.json`): the first
    /// `catalog::netflix_latest::CACHED_ROWS` come with the page, the others with one request.
    latest: Option<Vec<FakeRow>>,
    /// The 按照語言瀏覽 page of the Netflix fake (UX-NAV-LANG, `languages.json`): the menus and the
    /// lists. None: the page is the rows of its page file.
    lang: Option<FakeLang>,
    /// The page events of the Netflix fake (REQ-UX-089, `config.json` `page_events`, `update_page`).
    page: FakePage,
    /// The notifications of the Netflix fake (UX-NOTIFY, `FAKE_NOTIFICATIONS`). None: no file.
    notifications: Option<Vec<crate::catalog_pinot::Notification>>,
    /// When the fake home was read last: the timeout event is `timeout_s` after it.
    loaded: Mutex<Instant>,
    /// Rows changed by the fake `UpdatePage` answer: row index in `rows` -> items. Cleared when
    /// the page is read again.
    updated: Mutex<HashMap<usize, Vec<TitleRef>>>,
}

/// The fake page events (REQ-UX-089). `config.json`:
/// `"page_events": {"exit_player": true, "timeout_s": 3600}` and, for the answer of `UpdatePage`,
/// `"update_page": {"context": "continueWatching", "items": ["<id>", ...]}` (a `modifiedPage` that
/// gives the first row with that context again, with these items). No `update_page`: the answer
/// has no `modifiedPage`. A failing `UpdatePage` is the `fail` op `update`.
#[derive(Default, Clone)]
struct FakePage {
    exit_player: bool,
    timeout_s: Option<f64>,
    modified: Option<(String, Vec<TitleRef>)>,
}

/// `Row::context` of the my list row (the `queue` row of the home, UX-MYLIST).
pub const LIST_CONTEXT: &str = "queue";

/// Profile id in the catalog cache path (`catalog::cache_dir`) of a fake without profiles (the
/// Disney+ fake, or a Netflix fake without `profiles.json`).
pub const FAKE_PROFILE: &str = "fake";

struct FakeProfile {
    profile: Profile,
    /// Fake test PIN of the fixture.
    pin: Option<String>,
    rows: Arc<Vec<FakeRow>>,
    /// Search finds every title (else only the titles of its home rows).
    search_all: bool,
}

struct FakeProfiles {
    list: Vec<FakeProfile>,
    /// The profile of the fake session, and the home generation of the last switch: rows of an
    /// older home answer `StaleRow` (as `Catalog` does after a switch).
    current: Mutex<(usize, u64)>,
}

fn read_json(dir: &Path, name: &str) -> Result<Value> {
    let p = dir.join(name);
    let s = std::fs::read_to_string(&p).with_context(|| format!("read {}", p.display()))?;
    serde_json::from_str(&s).with_context(|| format!("parse {}", p.display()))
}

fn ju64(v: &Value, k: &str) -> Option<u64> {
    v.get(k).and_then(Value::as_u64)
}

fn ju32(v: &Value, k: &str) -> Option<u32> {
    ju64(v, k).and_then(|n| u32::try_from(n).ok())
}

/// A `[start, end]` pair of seconds with start < end (`intro_s`, UX-SKIP; `recap_s`,
/// UX-SKIP-RECAP-NF). Else None.
fn jrange(v: &Value, k: &str) -> Option<(u32, u32)> {
    let a = v.get(k)?.as_array()?;
    let n = |i: usize| a.get(i).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok());
    let (s, e) = (n(0)?, n(1)?);
    (a.len() == 2 && s < e).then_some((s, e))
}

fn jstr(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

/// An id: a JSON number (Netflix fake) or string (Disney+ fake).
fn jid_value(v: &Value) -> Option<String> {
    v.as_u64().map(|n| n.to_string()).or_else(|| v.as_str().filter(|s| !s.is_empty()).map(str::to_string))
}

fn jid(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(jid_value)
}

/// The rows of the 最新熱門 page of the Netflix fake (UX-NAV-NEW); the format of a page file.
pub const FAKE_LATEST: &str = "latest.json";
/// `GenreMore::page_id` of the rows after the first ones of the fake 最新熱門 page.
const FAKE_LATEST_MORE: &str = "locos:fake";

/// The 按照語言瀏覽 page of the Netflix fake (UX-NAV-LANG): the file `languages.json` of the format
/// `{"current": <genre id>, "kinds": [{"id", "languages": [{"id", "name"}]}], "lists": {"<genre
/// id>": [title ids]}}`. `current` is the genre of the first list; `kinds` are the genres of the 3
/// kinds; a language without a `name` is not listed, as in the page.
pub const FAKE_LANGUAGES: &str = "languages.json";

struct FakeLang {
    current: u64,
    kinds: Vec<crate::netflix_lang::LangKind>,
    lists: HashMap<u64, Vec<TitleRef>>,
}

/// The billboard and the 類型 menu of a fake genre page that is a top bar page (`FakeSource::feeds`).
struct FakeFeed {
    billboard: Option<Box<Billboard>>,
    genres: Vec<crate::catalog::Subgenre>,
}

/// The grid page of a Disney+ fake (UX-NAV-DSN-GRID, `disney-grid-<name>.json`): the name of the
/// page, the text of an empty tab and the tabs with all their cards.
struct FakeGrid {
    title: String,
    empty: String,
    tabs: Vec<(String, Vec<TitleRef>)>,
}

/// The cursor of the fake `set` reply: `fake-cursor-<offset>`.
const FAKE_CURSOR: &str = "fake-cursor-";

/// The line of a section with no rows (UX-NAV-DSN lead decision 6): 我的清單 is the watchlist.
fn empty_text(tab: Option<NavPage>) -> &'static str {
    if tab == Some(NavPage::My) { "片單中沒有內容" } else { "沒有內容" }
}

/// The file of top bar page `kind` of the fake of `service` (UX-NAV-BAR).
pub fn fake_page_file(service: ServiceId, kind: NavPage) -> String {
    match service {
        ServiceId::Netflix => format!("page-{}.json", kind.name()),
        ServiceId::Disney => format!("disney-page-{}.json", kind.name()),
        ServiceId::YouTube => format!("youtube-page-{}.json", kind.name()),
    }
}

/// Home file of the Disney+ fake (`FakeSource::load_disney`).
pub const FAKE_DISNEY_HOME: &str = "disney-home.json";
/// Profiles of the Netflix fake (P2).
pub const FAKE_PROFILES: &str = "profiles.json";
/// Home of the Netflix fake (and of its first profile).
const FAKE_HOME: &str = "home.json";
/// Additions to `FAKE_HOME` (UX-HOME), optional: `{"billboard": <title id>, "rows": [rows as in
/// `FAKE_HOME`, put after its rows]}`. Without the file the fake home is as before.
/// `billboard` may also be `{"entity": <Pinot promoted entity>, "availability": <Falcor
/// availability>}` (DEF-BILLBOARD-UNAVAILABLE, `FAKE_BILLBOARD_VARIANTS`): the entity goes
/// through the same mapping as Pinot (`catalog_pinot::promoted_entity`), `availability` through
/// `catalog::availability`.
pub const FAKE_HOME_UX: &str = "home-ux.json";
/// The notifications of the Netflix fake (UX-NOTIFY), when the fake dir has the file.
pub const FAKE_NOTIFICATIONS: &str = "notifications.json";
/// `billboard` values for `FAKE_HOME_UX` to test the billboard of a season and of a title that is
/// not out yet (DEF-BILLBOARD-UNAVAILABLE). Not read by the fake itself.
pub const FAKE_BILLBOARD_VARIANTS: &str = "billboard-variants.json";
/// The card test titles (UX-CARD, `gen-ux-card.py`): the "continue watching" row of `home.json`
/// ends with 2 of them.
pub const FAKE_TITLES_CARD: &str = "titles-ux-card.json";
/// Width and height of a fake title logo (`logo`, UX-DETAIL-HERO, `gen-ux-hero.py`).
pub const FAKE_LOGO_W: u32 = 600;
pub const FAKE_LOGO_H: u32 = 160;
/// The titles of the long row of `home.json` (UX-ROW-PREFETCH, `gen-long-row.py`).
#[cfg(test)]
const FAKE_TITLES_LONG: &str = "titles-long-row.json";

impl FakeSource {
    /// The `content` field of the title `id`, or of the show of the episode `id` (PLAY-NEXT-AUDIO:
    /// `angel` plays Angel One, with 5 audio languages). None: no field (Sintel).
    pub fn content(&self, id: &str) -> Option<&str> {
        self.titles
            .values()
            .find(|t| t.details.id == id || t.seasons.iter().any(|(_, eps)| eps.iter().any(|e| e.id == id)))
            .and_then(|t| t.content.as_deref())
    }

    /// The `content` of the trailer whose id is `id` (UX-TRAILER-BTN, UX-TRAILER-LIST): `clear`
    /// (public content without encryption) or `encrypted` (Sintel). None: no such trailer. The
    /// fake trailer opener calls it once per play: `[fake] trailer id=<id> content=<content>`
    /// (a fake id; the real catalog logs no trailer id).
    pub fn trailer_content(&self, id: &str) -> Option<&str> {
        let c = self.titles.values().flat_map(|t| &t.trailers).find(|(t, _)| t.id == id).map(|(_, c)| c.as_str());
        eprintln!("[fake] trailer id={id} content={}", c.unwrap_or("-"));
        c
    }

    /// The Netflix fake of `dir`.
    pub fn load(dir: &Path) -> Result<FakeSource> {
        let dir = dir.canonicalize().with_context(|| format!("fake dir {}", dir.display()))?;
        let files = Self::title_files(&dir, "titles")?;
        Self::load_files(&dir, &files, FAKE_HOME, ServiceId::Netflix)
    }

    /// `<base>.json`, then more titles in `<base>-*.json` (UX-NEXT: one file per added test
    /// title), in name order.
    fn title_files(dir: &Path, base: &str) -> Result<Vec<String>> {
        let prefix = format!("{base}-");
        let mut extra: Vec<String> = std::fs::read_dir(dir)?
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.starts_with(&prefix) && n.ends_with(".json"))
            .collect();
        extra.sort();
        Ok(std::iter::once(format!("{base}.json")).chain(extra).collect())
    }

    /// The Disney+ fake of `dir` (M1). None when `dir` has no `FAKE_DISNEY_HOME`.
    pub fn load_disney(dir: &Path) -> Result<Option<FakeSource>> {
        let dir = dir.canonicalize().with_context(|| format!("fake dir {}", dir.display()))?;
        if !dir.join(FAKE_DISNEY_HOME).exists() {
            return Ok(None);
        }
        let files = Self::title_files(&dir, "disney-titles")?;
        Self::load_files(&dir, &files, FAKE_DISNEY_HOME, ServiceId::Disney).map(Some)
    }

    /// Titles of `title_files`, rows of `home_file`, and the `config.json` settings of `service`
    /// (`delay_ms` is for Netflix only).
    fn load_files(dir: &Path, title_files: &[String], home_file: &str, service: ServiceId) -> Result<FakeSource> {
        let img = |v: &Value, k: &str, w: u32, h: u32| {
            v.get(k).and_then(Value::as_str).map(|p| Image { url: dir.join(p).to_string_lossy().into_owned(), width: w, height: h })
        };
        let mut titles = HashMap::new();
        let mut order = Vec::new();
        let mut collections: Vec<(String, String, Vec<String>)> = Vec::new();
        let files = title_files.iter().map(|n| Ok((n.clone(), read_json(dir, n)?))).collect::<Result<Vec<_>>>()?;
        let all = files.iter().map(|(name, tj)| Ok(tj.get("titles").and_then(Value::as_array).ok_or_else(|| anyhow!("{name}: no titles"))?.iter().map(move |t| (name, t))));
        for (name, t) in all.collect::<Result<Vec<_>>>()?.into_iter().flatten() {
            let id = jid(t, "id").ok_or_else(|| anyhow!("{name}: title without id"))?;
            if titles.contains_key(&id) {
                bail!("{name}: title id {id} is already in an earlier file");
            }
            let kind = if jstr(t, "kind") == "show" { Kind::Show } else { Kind::Movie };
            // `card_kind`: the kind of the home and search tile when it is not the kind of the
            // details (DEF-DSN-SHOWKIND: a Disney+ show whose card says movie).
            let card_kind = match jstr(t, "card_kind").as_str() {
                "" => kind,
                "show" => Kind::Show,
                _ => Kind::Movie,
            };
            let title = jstr(t, "title");
            let runtime_s = ju32(t, "runtime_s");
            let mut seasons = Vec::new();
            for s in t.get("seasons").and_then(Value::as_array).into_iter().flatten() {
                let number = ju32(s, "number").unwrap_or(0);
                let eps: Vec<Episode> = s
                    .get("episodes")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(|e| Episode {
                        id: jid(e, "id").unwrap_or_else(|| "0".into()),
                        season: number,
                        number: ju32(e, "number").unwrap_or(0),
                        title: jstr(e, "title"),
                        runtime_s: ju32(e, "runtime_s"),
                        bookmark_s: ju32(e, "bookmark_s"),
                        credits_offset_s: ju32(e, "credits_offset_s"),
                        intro_s: jrange(e, "intro_s"),
                        recap_s: jrange(e, "recap_s"),
                        still: img(e, "still", 665, 375),
                        synopsis: e.get("synopsis").and_then(Value::as_str).map(str::to_string),
                        // REQ-UX-071: `"unreleased": true`, and its text `"availability_text"`.
                        unreleased: e.get("unreleased").and_then(Value::as_bool).unwrap_or(false),
                        avail_text: Some(jstr(e, "availability_text")).filter(|s| !s.is_empty()),
                    })
                    .collect();
                let season = Season { id: jid(s, "id").unwrap_or_else(|| "0".into()), number, short_name: jstr(s, "short_name"), episode_count: eps.len() as u32 };
                seasons.push((season, eps));
            }
            let details = Details {
                id: id.clone(),
                kind,
                title: title.clone(),
                synopsis: jstr(t, "synopsis"),
                year: ju64(t, "year").and_then(|y| u16::try_from(y).ok()),
                maturity: t.get("maturity").and_then(Value::as_str).map(str::to_string),
                runtime_s,
                season_count: (kind == Kind::Show).then_some(seasons.len() as u32),
                episode_count: (kind == Kind::Show).then(|| seasons.iter().map(|(s, _)| s.episode_count).sum()),
                bookmark_s: ju32(t, "bookmark_s"),
                credits_offset_s: ju32(t, "credits_offset_s"),
                intro_s: jrange(t, "intro_s"),
                recap_s: jrange(t, "recap_s"),
                request_id: None,
                track_id: None,
                backdrop: img(t, "backdrop", 1920, 1080),
                // `current_episode`: an episode id of the title (as Falcor `current`, UX-DETAILS).
                current_episode: jid(t, "current_episode").map(|id| crate::catalog::EpisodeRef {
                    season: seasons.iter().find(|(_, eps)| eps.iter().any(|e| e.id == id)).map(|(s, _)| s.number),
                    id,
                }),
                // REQ-UX-078 (UX-DETAIL-FILL): the info line texts of the fake.
                extra: {
                    let text = |k: &str| t.get(k).and_then(Value::as_str).map(str::to_string);
                    // UX-DETAIL-LINKS: a name is a string (no id, text) or `{"name", "id"}` (a link).
                    let linked = |k: &str| -> Vec<crate::catalog::Linked> {
                        t.get(k)
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .filter_map(|v| match v {
                                Value::String(n) => Some(crate::catalog::Linked { name: n.clone(), id: None }),
                                o => Some(crate::catalog::Linked { name: o.get("name")?.as_str()?.to_string(), id: ju64(o, "id") }),
                            })
                            .collect()
                    };
                    let names = |l: &[crate::catalog::Linked]| l.iter().map(|x| x.name.clone()).collect::<Vec<String>>();
                    let links = crate::catalog::DetailLinks { cast: linked("cast"), directors: linked("directors"), writers: linked("writers"), genres: linked("genres"), traits: linked("traits") };
                    Box::new(crate::catalog::DetailsExtra {
                        kind_text: text("kind_text"),
                        quality: text("quality"),
                        maturity_reason: text("maturity_reason"),
                        cast: names(&links.cast),
                        genres: names(&links.genres),
                        traits: names(&links.traits),
                        links,
                        // UX-DETAIL-HERO (REQ-UX-084): a PNG drawn for the test, 600x160.
                        logo: img(t, "logo", FAKE_LOGO_W, FAKE_LOGO_H),
                        // UX-REMIND: `"playable": false` is a title not out yet; `"in_remind_list"`.
                        playable: t.get("playable").and_then(Value::as_bool),
                        in_remind_list: t.get("in_remind_list").and_then(Value::as_bool),
                        // UX-DETAIL-DSN: `"credits": [{"heading", "names"}]`.
                        credit_groups: t
                            .get("credits")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .filter_map(|g| {
                                let names = g.get("names")?.as_array()?.iter().filter_map(|n| n.as_str().map(str::to_string)).collect();
                                Some(crate::catalog::CreditGroup { heading: g.get("heading")?.as_str()?.to_string(), names })
                            })
                            .collect(),
                    })
                },
            };
            // UX-CARD-ART (REQ-UX-063, 064): the card's title logo, `title_logo` (no badge) and
            // `title_logo_badged` (with the service badge). Netflix has none: its card picture
            // has the title on it (lead decision 176 point 4), so it has no version choice.
            let logo = (service != ServiceId::Netflix)
                .then(|| {
                    let versions: Vec<(Image, bool)> = [("title_logo_badged", true), ("title_logo", false)]
                        .into_iter()
                        .filter_map(|(k, badged)| img(t, k, FAKE_LOGO_W, FAKE_LOGO_H).map(|i| (i, badged)))
                        .collect();
                    crate::catalog::pick_unbadged(&versions).cloned()
                })
                .flatten();
            let item = TitleRef { id: id.clone(), kind: card_kind, title, poster: img(t, "poster", 665, 375), runtime_s, bookmark_s: None, logo };
            order.push(id.clone());
            let content = t.get("content").and_then(Value::as_str).map(str::to_string);
            // `trailer` (one item, id only) or `trailers` (UX-TRAILER-LIST: a list with titles).
            let trailer_list = t.get("trailers").is_some();
            let trailers = t
                .get("trailers")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_else(|| t.get("trailer").into_iter().cloned().collect())
                .iter()
                .filter_map(|tr| {
                    // UX-TRAILER-DSN: a Disney+ item without `image` shows the title's backdrop,
                    // as `disney_catalog::page_trailer`.
                    let image = img(tr, "image", 242, 137).or_else(|| details.backdrop.clone().filter(|_| service == ServiceId::Disney));
                    let item = crate::catalog::Trailer { id: jid(tr, "id")?, title: tr.get("title").and_then(Value::as_str).map(str::to_string), runtime_s: ju32(tr, "runtime_s"), image };
                    Some((item, jstr(tr, "content")))
                })
                .collect();
            let similars = t.get("similars").and_then(Value::as_array).into_iter().flatten().filter_map(jid_value).collect();
            // `collection` (UX-DETAIL-COLLECTION): the series name and its member ids; the cards
            // are made once every title is read.
            if let Some(c) = t.get("collection") {
                let members: Vec<String> = c.get("members").and_then(Value::as_array).into_iter().flatten().filter_map(jid_value).collect();
                collections.push((id.clone(), jstr(c, "name"), members));
            }
            titles.insert(id, FakeTitle { item, details, seasons, content, trailers, trailer_list, similars, collection: None });
        }
        for (id, t) in &titles {
            if let Some(s) = t.similars.iter().find(|s| !titles.contains_key(*s)) {
                bail!("title {id}: unknown similar title {s}");
            }
        }
        for (id, name, members) in collections {
            let cards = members.iter().map(|m| titles.get(m).map(FakeTitle::card).ok_or_else(|| anyhow!("title {id}: unknown collection title {m}"))).collect::<Result<Vec<_>>>()?;
            if let Some(t) = titles.get_mut(&id) {
                t.collection = Some(crate::catalog::Collection { name, cards });
            }
        }
        let rows = Arc::new(Self::home_rows(dir, home_file, &titles)?);
        let profiles = if service == ServiceId::Netflix && dir.join(FAKE_PROFILES).exists() { Some(Self::load_profiles(dir, &titles)?) } else { None };
        let mut pages = BTreeMap::new();
        for k in NavPage::ALL {
            let file = fake_page_file(service, k);
            if dir.join(&file).exists() {
                pages.insert(k, Arc::new(Self::home_rows(dir, &file, &titles)?));
            }
        }
        let grids = if service == ServiceId::Disney { Self::grid_pages(dir, &titles)? } else { BTreeMap::new() };
        let billboard = if service == ServiceId::Netflix { Self::billboard(dir, &titles)? } else { None };
        let (persons, genres, feeds) = if service == ServiceId::Netflix { Self::link_pages(dir, &titles)? } else { Default::default() };
        let latest = if service == ServiceId::Netflix && dir.join(FAKE_LATEST).exists() { Some(Self::home_rows(dir, FAKE_LATEST, &titles)?) } else { None };
        let lang = if service == ServiceId::Netflix && dir.join(FAKE_LANGUAGES).exists() { Some(Self::load_lang(dir, &titles)?) } else { None };
        let notifications = if service == ServiceId::Netflix { Self::fake_notifications(dir, &std::env::var("NFVIEW_FAKE_NOTIFICATIONS").unwrap_or_else(|_| FAKE_NOTIFICATIONS.to_string()))? } else { None };
        let mut src = FakeSource { titles, order, rows, profiles, pages, grids, billboard, delay: Duration::ZERO, fail: Vec::new(), t0: Instant::now(), generation: AtomicU64::new(0), service, cache_base: None, lists: Mutex::new(HashMap::new()), thumbs: Mutex::new(HashSet::new()), reminders: Mutex::new(HashMap::new()), modals: Mutex::new(HashSet::new()), persons, genres, feeds, latest, lang, page: FakePage::default(), notifications, loaded: Mutex::new(Instant::now()), updated: Mutex::new(HashMap::new()) };
        if dir.join("config.json").exists() {
            let c = read_json(dir, "config.json")?;
            if service == ServiceId::Netflix {
                src.delay = Duration::from_millis(ju64(&c, "delay_ms").unwrap_or(0));
            }
            let mut all = Vec::new();
            for f in c.get("fail").and_then(Value::as_array).into_iter().flatten() {
                let secs = |k: &str| {
                    let v = f.get(k).and_then(Value::as_f64).ok_or_else(|| anyhow!("config.json: fail entry without number {k}"))?;
                    Duration::try_from_secs_f64(v).map_err(|e| anyhow!("config.json: fail {k}={v}: {e}"))
                };
                let w = FakeFail { op: jstr(f, "op"), from: secs("from_s")?, to: secs("to_s")? };
                w.service().map_err(|e| anyhow!("config.json: {e}"))?;
                all.push(w);
            }
            src.fail = FakeFail::of(&all, service);
            if service == ServiceId::Netflix {
                src.page = Self::fake_page(&c, &src.titles)?;
            }
        }
        Ok(src)
    }

    /// The grid pages of `dir` (UX-NAV-DSN-GRID): `disney-grid-shows.json`, `disney-grid-movies.json`:
    /// `{"title", "empty", "tabs": [{"name", "count", "from": [title ids]}]}`. A tab has `count`
    /// cards, the titles of `from` in turn (so a tab of 100 cards needs a few titles only).
    fn grid_pages(dir: &Path, titles: &HashMap<String, FakeTitle>) -> Result<BTreeMap<NavPage, Arc<FakeGrid>>> {
        let mut grids = BTreeMap::new();
        for kind in [NavPage::Shows, NavPage::Movies] {
            let file = format!("disney-grid-{}.json", kind.name());
            if !dir.join(&file).exists() {
                continue;
            }
            let g = read_json(dir, &file)?;
            let mut tabs = Vec::new();
            for t in g.get("tabs").and_then(Value::as_array).ok_or_else(|| anyhow!("{file}: no tabs"))? {
                let from: Vec<&FakeTitle> = t
                    .get("from")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(jid_value)
                    .map(|id| titles.get(&id).ok_or_else(|| anyhow!("{file}: unknown title {id}")))
                    .collect::<Result<Vec<_>>>()?;
                let count = ju64(t, "count").and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
                if count > 0 && from.is_empty() {
                    bail!("{file}: a tab with cards needs `from`");
                }
                let cards = (0..count).map(|i| from[i % from.len()].item.clone()).collect();
                tabs.push((jstr(t, "name"), cards));
            }
            grids.insert(kind, Arc::new(FakeGrid { title: jstr(&g, "title"), empty: jstr(&g, "empty"), tabs }));
        }
        Ok(grids)
    }

    /// The notifications of the Netflix fake (UX-NOTIFY): the file `FAKE_NOTIFICATIONS`, or the
    /// file `NFVIEW_FAKE_NOTIFICATIONS` names (a file name in `dir`, to test other data). None:
    /// no such file. `{"notifications": [{"id", "isRead", "header", "body", "image" (a file),
    /// "titleId" (a number or none)}]}`, in the order shown.
    fn fake_notifications(dir: &Path, name: &str) -> Result<Option<Vec<crate::catalog_pinot::Notification>>> {
        if name.contains(['/', '\\']) || !dir.join(name).exists() {
            return Ok(None);
        }
        let list = read_json(dir, name)?;
        let items = list.get("notifications").and_then(Value::as_array).ok_or_else(|| anyhow!("{name}: no notifications"))?;
        items
            .iter()
            .map(|n| {
                let image = n.get("image").and_then(Value::as_str).map(|p| Image { url: dir.join(p).to_string_lossy().into_owned(), width: crate::catalog_pinot::NOTIFICATION_IMAGE.0, height: crate::catalog_pinot::NOTIFICATION_IMAGE.1 });
                Ok(crate::catalog_pinot::Notification {
                    id: jid(n, "id").ok_or_else(|| anyhow!("{name}: notification without id"))?,
                    is_read: n.get("isRead").and_then(Value::as_bool).unwrap_or(false),
                    header: jstr(n, "header"),
                    body: jstr(n, "body"),
                    image,
                    title_id: ju64(n, "titleId"),
                })
            })
            .collect::<Result<Vec<_>>>()
            .map(Some)
    }

    /// The page events of `config.json` (`FakePage`).
    fn fake_page(c: &Value, titles: &HashMap<String, FakeTitle>) -> Result<FakePage> {
        let mut page = FakePage::default();
        if let Some(e) = c.get("page_events") {
            page.exit_player = e.get("exit_player").and_then(Value::as_bool).unwrap_or(false);
            page.timeout_s = e.get("timeout_s").and_then(Value::as_f64);
        }
        if let Some(u) = c.get("update_page") {
            let items = u
                .get("items")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(jid_value)
                .map(|id| titles.get(&id).map(|t| t.item.clone()).ok_or_else(|| anyhow!("config.json: update_page: unknown title {id}")))
                .collect::<Result<Vec<_>>>()?;
            page.modified = Some((jstr(u, "context"), items));
        }
        Ok(page)
    }

    /// The billboard of `FAKE_HOME_UX` (UX-HOME): the title's poster item, synopsis and backdrop.
    fn billboard(dir: &Path, titles: &HashMap<String, FakeTitle>) -> Result<Option<Box<Billboard>>> {
        if !dir.join(FAKE_HOME_UX).exists() {
            return Ok(None);
        }
        match read_json(dir, FAKE_HOME_UX)?.get("billboard") {
            Some(b) => Self::billboard_of(b, titles),
            None => Ok(None),
        }
    }

    /// The billboard of `billboard` value `b` of `FAKE_HOME_UX`: a title id, or an entity and
    /// availability (see `FAKE_HOME_UX`). A season without a show link: no billboard.
    fn billboard_of(b: &Value, titles: &HashMap<String, FakeTitle>) -> Result<Option<Box<Billboard>>> {
        let (id, playable) = match b.get("entity") {
            Some(e) => {
                let id = match crate::catalog_pinot::promoted_entity(&Value::Null, e) {
                    Some(crate::catalog_pinot::Promoted::Video(id) | crate::catalog_pinot::Promoted::ShowOf(id)) => id.to_string(),
                    _ => return Ok(None),
                };
                (id, crate::catalog::availability(b).map(|a| a.playable))
            }
            None => match jid_value(b) {
                Some(id) => (id, None),
                None => return Ok(None),
            },
        };
        let t = titles.get(&id).ok_or_else(|| anyhow!("{FAKE_HOME_UX}: unknown billboard title {id}"))?;
        Ok(Some(Box::new(Billboard { item: t.item.clone(), synopsis: t.details.synopsis.clone(), backdrop: t.details.backdrop.clone(), playable, in_remind_list: b.get("inRemindMeList").and_then(Value::as_bool) })))
    }

    /// The rows of `home_file`, with titles of `titles`. `FAKE_HOME` gets the rows of
    /// `FAKE_HOME_UX` after its own.
    fn home_rows(dir: &Path, home_file: &str, titles: &HashMap<String, FakeTitle>) -> Result<Vec<FakeRow>> {
        let hj = read_json(dir, home_file)?;
        let mut all: Vec<(&str, Value)> = hj.get("rows").and_then(Value::as_array).ok_or_else(|| anyhow!("{home_file}: no rows"))?.iter().map(|r| (home_file, r.clone())).collect();
        if home_file == FAKE_HOME && dir.join(FAKE_HOME_UX).exists() {
            let ux = read_json(dir, FAKE_HOME_UX)?;
            all.extend(ux.get("rows").and_then(Value::as_array).into_iter().flatten().map(|r| (FAKE_HOME_UX, r.clone())));
        }
        Self::rows_from(&all, titles)
    }

    /// The rows of `all` (`(file name, row value)`, the file for the error text), with titles of
    /// `titles`: `{context, name, items: [ids], rank, progress}`.
    fn rows_from(all: &[(&str, Value)], titles: &HashMap<String, FakeTitle>) -> Result<Vec<FakeRow>> {
        let mut rows = Vec::new();
        for (file, r) in all {
            let progress = r.get("progress");
            let mut items = Vec::new();
            for id in r.get("items").and_then(Value::as_array).into_iter().flatten().filter_map(jid_value) {
                let t = titles.get(&id).ok_or_else(|| anyhow!("{file}: unknown title {id}"))?;
                let mut item = t.item.clone();
                if let Some(p) = progress.and_then(|p| p.get(&id)).and_then(Value::as_array) {
                    item.bookmark_s = p.first().and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok());
                    item.runtime_s = p.get(1).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok());
                }
                items.push(item);
            }
            let rank = ju64(r, "rank").and_then(|n| usize::try_from(n).ok()).unwrap_or(rows.len());
            rows.push(FakeRow { rank, context: jstr(r, "context"), name: jstr(r, "name"), items });
        }
        Ok(rows)
    }

    /// The person pages and genre pages of the Netflix fake (UX-DETAIL-LINKS): `person-<id>.json`
    /// is `{"name", "items": [title ids]}`; `genre-<id>.json` is `{"rows": [...]}` (the first
    /// sections, as a page file) and `"more": [{"rows": [...]}, ...]` (one entry for each
    /// `FetchMoreSections`). A page of a title the fake does not have is an error.
    #[allow(clippy::type_complexity)]
    fn link_pages(dir: &Path, titles: &HashMap<String, FakeTitle>) -> Result<(HashMap<u64, (String, Vec<TitleRef>)>, HashMap<u64, Vec<Vec<FakeRow>>>, HashMap<u64, FakeFeed>)> {
        let mut persons = HashMap::new();
        let mut genres = HashMap::new();
        let mut feeds = HashMap::new();
        let mut files: Vec<String> = std::fs::read_dir(dir)?.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect();
        files.sort();
        for name in files {
            let Some((kind, id)) = name.strip_suffix(".json").and_then(|n| n.split_once('-')).filter(|(k, _)| matches!(*k, "person" | "genre")) else { continue };
            let Ok(id) = id.parse::<u64>() else { continue };
            let j = read_json(dir, &name)?;
            if kind == "person" {
                let items = j.get("items").and_then(Value::as_array).into_iter().flatten().filter_map(jid_value).map(|t| titles.get(&t).map(|x| x.item.clone()).ok_or_else(|| anyhow!("{name}: unknown title {t}"))).collect::<Result<Vec<_>>>()?;
                persons.insert(id, (jstr(&j, "name"), items));
            } else {
                let batch = |v: &Value| -> Result<Vec<FakeRow>> {
                    let rows: Vec<(&str, Value)> = v.get("rows").and_then(Value::as_array).ok_or_else(|| anyhow!("{name}: no rows"))?.iter().map(|r| (name.as_str(), r.clone())).collect();
                    Self::rows_from(&rows, titles)
                };
                let mut batches = vec![batch(&j)?];
                for m in j.get("more").and_then(Value::as_array).into_iter().flatten() {
                    batches.push(batch(m)?);
                }
                genres.insert(id, batches);
                if j.get("billboard").is_some() || j.get("genres").is_some() {
                    let billboard = match j.get("billboard") {
                        Some(b) => Self::billboard_of(b, titles)?,
                        None => None,
                    };
                    let menu = j.get("genres").and_then(Value::as_array).into_iter().flatten().filter_map(|g| Some(crate::catalog::Subgenre { id: ju64(g, "id")?, name: jstr(g, "name") })).collect();
                    feeds.insert(id, FakeFeed { billboard, genres: menu });
                }
            }
        }
        Ok((persons, genres, feeds))
    }

    /// `FAKE_PROFILES`: `{"profiles":[{id, name, kids, pin (null or digits), home, search}]}`.
    fn load_profiles(dir: &Path, titles: &HashMap<String, FakeTitle>) -> Result<FakeProfiles> {
        let pj = read_json(dir, FAKE_PROFILES)?;
        let mut list = Vec::new();
        for p in pj.get("profiles").and_then(Value::as_array).ok_or_else(|| anyhow!("{FAKE_PROFILES}: no profiles"))? {
            let id = jstr(p, "id");
            if id.is_empty() {
                bail!("{FAKE_PROFILES}: profile without id");
            }
            let pin = p.get("pin").and_then(Value::as_str).map(str::to_string);
            let home = jstr(p, "home");
            let profile = Profile { id, name: jstr(p, "name"), kids: p.get("kids").and_then(Value::as_bool).unwrap_or(false), pin: pin.is_some(), avatar: None };
            list.push(FakeProfile { profile, pin, rows: Arc::new(Self::home_rows(dir, &home, titles)?), search_all: jstr(p, "search") == "all" });
        }
        if list.is_empty() {
            bail!("{FAKE_PROFILES}: empty list");
        }
        Ok(FakeProfiles { list, current: Mutex::new((0, 0)) })
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// The home rows of the session's profile, its search scope, and the generation of the last
    /// profile switch.
    fn now_rows(&self) -> (Arc<Vec<FakeRow>>, bool, u64) {
        match &self.profiles {
            Some(ps) => {
                let (i, g) = *ps.current.lock().unwrap_or_else(|e| e.into_inner());
                let p = &ps.list[i];
                (p.rows.clone(), p.search_all, g)
            }
            None => (self.rows.clone(), true, 0),
        }
    }

    /// The index of the fake session's current profile (0 without profiles).
    fn profile_index(&self) -> usize {
        self.profiles.as_ref().map_or(0, |ps| ps.current.lock().unwrap_or_else(|e| e.into_inner()).0)
    }

    /// `rows` with the my list of the session's profile (UX-MYLIST), each with its index in
    /// `rows` (its row id, so the ids of the other rows do not change). The first `queue` row
    /// has the items of the list once the list was changed. An empty `queue` row is not given
    /// (the real catalog drops empty rows). `append`: a list with no row gets one after the last
    /// row (the home and the 我的清單 page).
    fn listed(&self, rows: &[FakeRow], append: bool) -> Vec<(usize, FakeRow)> {
        let lists = self.lists.lock().unwrap_or_else(|e| e.into_inner());
        let list = lists.get(&self.profile_index());
        let mut seen = false;
        let mut out = Vec::new();
        for (i, r) in rows.iter().enumerate() {
            let mut r = r.clone();
            if r.context == LIST_CONTEXT && !seen {
                seen = true;
                if let Some(l) = list {
                    r.items = l.clone();
                }
            }
            if r.context == LIST_CONTEXT && r.items.is_empty() {
                continue;
            }
            out.push((i, r));
        }
        if let Some(l) = list.filter(|l| append && !seen && !l.is_empty()) {
            let rank = rows.iter().map(|r| r.rank + 1).max().unwrap_or(0);
            out.push((rows.len(), FakeRow { rank, context: LIST_CONTEXT.into(), name: NavPage::My.label().into(), items: l.clone() }));
        }
        out
    }

    /// `listed` of the home rows, with the items of the rows the fake `UpdatePage` changed.
    fn home_listed(&self, rows: &[FakeRow]) -> Vec<(usize, FakeRow)> {
        let updated = self.updated.lock().unwrap_or_else(|e| e.into_inner());
        let mut v = self.listed(rows, true);
        for (i, r) in v.iter_mut() {
            if let Some(items) = updated.get(i) {
                r.items = items.clone();
            }
        }
        v
    }

    /// The id of the fake session's current profile (P2), or `FAKE_PROFILE` without profiles:
    /// the catalog cache of a home goes to this profile (M5).
    pub fn current_profile(&self) -> String {
        match &self.profiles {
            Some(ps) => {
                let (i, _) = *ps.current.lock().unwrap_or_else(|e| e.into_inner());
                ps.list[i].profile.id.clone()
            }
            None => FAKE_PROFILE.to_string(),
        }
    }

    /// Wait `delay`, then fail when a window covers `op` at the start time.
    fn gate(&self, op: &str) -> Res<()> {
        let at = self.t0.elapsed();
        std::thread::sleep(self.delay);
        if self.fail.iter().any(|f| (f.op == op || f.op == "all") && at >= f.from && at < f.to) {
            eprintln!("[fake] {op} failed (injected) at {:.3}s", at.as_secs_f64());
            return Err(CatalogError::Network);
        }
        Ok(())
    }

    /// Sections `batch` of genre `id` (0: the first page); `more` points to the next batch.
    fn genre_batch(&self, id: u64, batch: usize) -> Result<crate::catalog::GenrePage, PageError> {
        self.genre_batch_of(id, batch, "genre")
    }

    /// `languages.json` (UX-NAV-LANG): the menus and the lists of the 按照語言瀏覽 page. A title the
    /// fake does not have is an error.
    fn load_lang(dir: &Path, titles: &HashMap<String, FakeTitle>) -> Result<FakeLang> {
        let v = read_json(dir, FAKE_LANGUAGES)?;
        let current = ju64(&v, "current").ok_or_else(|| anyhow!("{FAKE_LANGUAGES}: no current"))?;
        let kinds = v
            .get("kinds")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|k| {
                let id = ju64(k, "id").ok_or_else(|| anyhow!("{FAKE_LANGUAGES}: a kind has no id"))?;
                let languages = k
                    .get("languages")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|l| Some(crate::catalog::Subgenre { id: ju64(l, "id")?, name: l.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty())?.to_string() }))
                    .collect();
                Ok(crate::netflix_lang::LangKind { id, languages })
            })
            .collect::<Result<Vec<_>>>()?;
        let mut lists = HashMap::new();
        for (genre, ids) in v.get("lists").and_then(Value::as_object).into_iter().flatten() {
            let genre: u64 = genre.parse().map_err(|_| anyhow!("{FAKE_LANGUAGES}: list {genre} is no genre id"))?;
            let mut items = Vec::new();
            for id in ids.as_array().into_iter().flatten().filter_map(jid_value) {
                items.push(titles.get(&id).ok_or_else(|| anyhow!("{FAKE_LANGUAGES}: unknown title {id}"))?.item.clone());
            }
            lists.insert(genre, items);
        }
        Ok(FakeLang { current, kinds, lists })
    }

    /// The 按照語言瀏覽 page of the Netflix fake (UX-NAV-LANG): the page file `page-languages.json`
    /// is the page; `languages.json` gives the menus and the first cards, as the `falcorCache` of
    /// `/browse/original-audio` does. One line for the page read (`[fake] languages page get
    /// items=<n>`), as the one GET of the real catalog. Without the file or without the page file:
    /// `Unsupported`. Failure window op: `page`.
    fn feed_languages(&self) -> Result<crate::catalog::FeedPage, PageError> {
        let (Some(l), true) = (&self.lang, self.pages.contains_key(&NavPage::Languages)) else { return Err(PageError::Unsupported) };
        self.gate("page")?;
        let items: Vec<TitleRef> = l.lists.get(&l.current).into_iter().flatten().take(crate::netflix_lang::FIRST_LAST + 1).cloned().collect();
        eprintln!("[fake] languages page get items={}", items.len());
        Ok(crate::netflix_lang::first(crate::netflix_lang::LangPage { current: Some(l.current), kinds: l.kinds.clone(), items }))
    }

    /// The cards of genre `genre` from card `from` on: the Falcor request of the web page (`[fake]
    /// languages falcor genre=<id> from=<n> to=<n> items=<n>`). `from` 0 is the first request of
    /// a picked option (49 cards); the others have 48.
    fn languages_more(&self, genre: u64, from: usize) -> Result<crate::catalog::GenrePage, PageError> {
        let l = self.lang.as_ref().ok_or_else(|| CatalogError::Api("languages: no such page".into()))?;
        self.gate("page")?;
        let (count, to) = if from == 0 { (crate::netflix_lang::FIRST_LAST + 1, crate::netflix_lang::FIRST_LAST) } else { (crate::netflix_lang::MORE_COUNT, from + crate::netflix_lang::MORE_COUNT - 1) };
        let cards: Vec<TitleRef> = l.lists.get(&genre).into_iter().flatten().skip(from).take(count).cloned().collect();
        eprintln!("[fake] languages falcor genre={genre} from={from} to={to} items={}", cards.len());
        Ok(crate::netflix_lang::reply(genre, from, cards))
    }

    /// The 最新熱門 page of the Netflix fake (UX-NAV-NEW): the page file `page-new.json` is the
    /// page; `latest.json` gives its rows, as the `falcorCache` of `/latest` and the Falcor
    /// request do. One line for the page read (`[fake] latest page get rows=<n>`), as the one GET
    /// of the real catalog. No billboard and no 類型 menu. Without the file or without the page
    /// file: `Unsupported`. Failure window op: `page`.
    fn feed_latest(&self) -> Result<crate::catalog::FeedPage, PageError> {
        let (Some(all), true) = (&self.latest, self.pages.contains_key(&NavPage::New)) else { return Err(PageError::Unsupported) };
        self.gate("page")?;
        let cached = crate::netflix_latest::CACHED_ROWS.min(all.len());
        eprintln!("[fake] latest page get rows={cached}");
        let more = (all.len() > cached).then(|| crate::catalog::GenreMore { page_id: FAKE_LATEST_MORE.into(), after: cached.to_string() });
        let rows = self.latest_rows(0, cached);
        Ok(crate::catalog::FeedPage { page: crate::catalog::GenrePage { home: Home { generation: 0, rows, billboard: None }, more }, genres: Vec::new(), lang: None })
    }

    /// The rows after the first ones of the 最新熱門 page: the Falcor request of the web page
    /// (`[fake] latest locos path from=4 to=50 rows=<n>`).
    fn latest_more(&self) -> Result<crate::catalog::GenrePage, PageError> {
        let all = self.latest.as_ref().ok_or_else(|| CatalogError::Api("latest: no such page".into()))?;
        self.gate("page")?;
        let from = crate::netflix_latest::CACHED_ROWS.min(all.len());
        let rows = self.latest_rows(from, all.len().min(crate::netflix_latest::LAST_RANK + 1));
        eprintln!("[fake] latest locos path from={from} to={} rows={}", crate::netflix_latest::LAST_RANK, rows.len());
        Ok(crate::catalog::GenrePage { home: Home { generation: 0, rows, billboard: None }, more: None })
    }

    /// Rows `from..to` of `latest.json`.
    fn latest_rows(&self, from: usize, to: usize) -> Vec<Row> {
        let all = self.latest.as_deref().unwrap_or_default();
        all[from..to].iter().enumerate().map(|(i, r)| Row { rank: from + i, id: RowId { generation: 0, list_id: format!("fake-latest-{}", from + i) }, context: r.context.clone(), name: r.name.clone(), length: r.items.len(), items: r.items.clone() }).collect()
    }

    /// `genre_batch` whose failure window op is `op`.
    fn genre_batch_of(&self, id: u64, batch: usize, op: &str) -> Result<crate::catalog::GenrePage, PageError> {
        if self.service != ServiceId::Netflix {
            return Err(PageError::Unsupported);
        }
        self.gate(op)?;
        let all = self.genres.get(&id).ok_or_else(|| CatalogError::Api("genre: no such genre".into()))?;
        let rows: Vec<Row> = all
            .get(batch)
            .ok_or_else(|| CatalogError::Api("genre: no such sections".into()))?
            .iter()
            .enumerate()
            .map(|(i, r)| Row { rank: r.rank, id: RowId { generation: 0, list_id: format!("fake-genre-{id}-{batch}-{i}") }, context: r.context.clone(), name: r.name.clone(), length: r.items.len(), items: r.items.clone() })
            .collect();
        eprintln!("[fake] genre sections batch={batch} rows={}", rows.len());
        let more = (batch + 1 < all.len()).then(|| crate::catalog::GenreMore { page_id: format!("fake-genre-{id}"), after: (batch + 1).to_string() });
        Ok(crate::catalog::GenrePage { home: Home { generation: 0, rows, billboard: None }, more })
    }

    fn row_id(&self, i: usize) -> RowId {
        RowId { generation: self.generation.load(Ordering::Relaxed), list_id: format!("fake-{i}") }
    }

    fn page<T: Clone>(all: &[T], from: u32, size: usize) -> Page<T> {
        let from = (from as usize).min(all.len());
        let end = (from + size).min(all.len());
        Page { items: all[from..end].to_vec(), next: (end < all.len()).then_some(end as u32) }
    }
}

impl Source for FakeSource {
    fn home(&self, rows: usize, per_row: usize) -> Res<Home> {
        self.gate("home")?;
        let generation = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        let (now_rows, _, _) = self.now_rows();
        *self.loaded.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
        let rows = self
            .home_listed(&now_rows)
            .into_iter()
            .take(rows)
            .map(|(i, r)| Row {
                rank: r.rank,
                id: RowId { generation, list_id: format!("fake-{i}") },
                context: r.context.clone(),
                name: r.name.clone(),
                length: r.items.len(),
                items: r.items.iter().take(per_row).cloned().collect(),
            })
            .collect();
        let home = Home { generation, rows, billboard: self.billboard.clone() };
        if let Some(base) = &self.cache_base {
            let dir = crate::catalog::cache_dir(base, self.service, &self.current_profile());
            catalog_cache::store(Some(dir), self.service, &home);
        }
        Ok(home)
    }

    fn row_op(&self, old: &Row, from: u32, _rows: usize, _per_row: usize) -> Res<RowOutcome> {
        self.gate("row")?;
        let (rows, _, switched) = self.now_rows();
        if old.id.generation <= switched {
            return Err(CatalogError::StaleRow);
        }
        // Home rows are `fake-<i>`, page rows `fake-<page name>-<i>` (UX-NAV-BAR).
        let id = old.id.list_id.strip_prefix("fake-").unwrap_or_default();
        let (rows, i, append) = match id.split_once('-') {
            Some((name, i)) => match NavPage::ALL.into_iter().find(|k| k.name() == name).and_then(|k| Some((k, self.pages.get(&k)?))) {
                Some((k, p)) => (p.clone(), i, k == NavPage::My),
                None => return Err(CatalogError::StaleRow),
            },
            None => (rows, id, true),
        };
        let listed = if id.contains('-') { self.listed(&rows, append) } else { self.home_listed(&rows) };
        let Some((_, r)) = i.parse::<usize>().ok().and_then(|i| listed.iter().find(|(j, _)| *j == i)) else { return Err(CatalogError::StaleRow) };
        Ok(RowOutcome::Page(Self::page(&r.items, from, PAGE as usize)))
    }

    fn details(&self, id: &str) -> Res<Details> {
        self.gate("details")?;
        let mut d = self.titles.get(id).map(|t| t.details.clone()).ok_or_else(|| CatalogError::Api(format!("no data for video {id}")))?;
        if let Some(on) = self.reminders.lock().unwrap_or_else(|e| e.into_inner()).get(id) {
            d.extra.in_remind_list = Some(*on);
        }
        Ok(d)
    }

    fn seasons(&self, show_id: &str) -> Res<Vec<Season>> {
        self.gate("seasons")?;
        Ok(self.titles.get(show_id).map(|t| t.seasons.iter().map(|(s, _)| s.clone()).collect()).unwrap_or_default())
    }

    fn episodes(&self, season_id: &str, from: u32) -> Res<Page<Episode>> {
        self.gate("episodes")?;
        let eps = self.titles.values().flat_map(|t| &t.seasons).find(|(s, _)| s.id == season_id).map(|(_, e)| e.as_slice()).unwrap_or(&[]);
        Ok(Self::page(eps, from, PAGE as usize))
    }

    fn search(&self, term: &str, from: u32) -> Res<Page<TitleRef>> {
        self.gate("search")?;
        let term = term.trim().to_lowercase();
        if term.is_empty() {
            return Ok(Page { items: Vec::new(), next: None });
        }
        // A profile other than the first one finds only the titles of its home (P2).
        let (rows, all, _) = self.now_rows();
        let scope: HashSet<&str> = if all { HashSet::new() } else { rows.iter().flat_map(|r| r.items.iter().map(|t| t.id.as_str())).collect() };
        let hits: Vec<TitleRef> = self
            .order
            .iter()
            .filter(|id| all || scope.contains(id.as_str()))
            .filter_map(|id| self.titles.get(id))
            .filter(|t| t.item.title.to_lowercase().contains(&term))
            .map(|t| t.item.clone())
            .take(47)
            .collect();
        Ok(Self::page(&hits, from, PAGE as usize))
    }

    fn continue_watching(&self) -> Res<Option<Row>> {
        self.gate("continue")?;
        let (rows, _, _) = self.now_rows();
        Ok(self.home_listed(&rows).into_iter().find(|(_, r)| r.context == "continueWatching").map(|(i, r)| Row {
            rank: r.rank,
            id: self.row_id(i),
            context: r.context.clone(),
            name: r.name.clone(),
            length: r.items.len(),
            items: r.items.iter().take(PAGE as usize).cloned().collect(),
        }))
    }

    fn notifications(&self) -> Option<Vec<crate::catalog_pinot::Notification>> {
        self.notifications.clone()
    }

    fn page_events(&self) -> crate::service::PageEvents {
        let loaded = self.loaded.lock().unwrap_or_else(|e| e.into_inner()).elapsed();
        let timeout_in = self.page.timeout_s.and_then(|s| Duration::try_from_secs_f64(s).ok()).and_then(|d| d.checked_sub(loaded)).filter(|d| !d.is_zero());
        crate::service::PageEvents { exit_player: self.page.exit_player, timeout_in }
    }

    /// The fake `UpdatePage` (REQ-UX-089): no delay, so the answer is as fast as a real one. The
    /// `fail` op `update` fails it. `Timeout` reads the page again (`home`).
    fn update_page(&self, event: crate::service::PageEvent, rows: usize, per_row: usize) -> Res<crate::service::PageUpdate> {
        let at = self.t0.elapsed();
        if self.fail.iter().any(|f| (f.op == "update" || f.op == "all") && at >= f.from && at < f.to) {
            eprintln!("[fake] update failed (injected) at {:.3}s", at.as_secs_f64());
            return Err(CatalogError::Network);
        }
        if event == PageEvent::Timeout {
            self.updated.lock().unwrap_or_else(|e| e.into_inner()).clear();
            self.modals.lock().unwrap_or_else(|e| e.into_inner()).clear();
            return Ok(PageUpdate::Reloaded(Source::home(self, rows, per_row)?));
        }
        let Some((context, items)) = &self.page.modified else { return Ok(PageUpdate::Unchanged) };
        let (now_rows, _, _) = self.now_rows();
        let Some((i, r)) = self.home_listed(&now_rows).into_iter().find(|(_, r)| &r.context == context) else { return Ok(PageUpdate::Unchanged) };
        self.updated.lock().unwrap_or_else(|e| e.into_inner()).insert(i, items.clone());
        self.modals.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let row = Row { rank: r.rank, id: self.row_id(i), context: r.context, name: r.name, length: items.len(), items: items.iter().take(per_row).cloned().collect() };
        Ok(PageUpdate::Modified(Home { generation: self.generation.load(Ordering::Relaxed), rows: vec![row], billboard: None }))
    }

    fn profiles(&self) -> Result<Vec<Profile>, ProfileError> {
        let Some(ps) = &self.profiles else { return Err(ProfileError::Unsupported) };
        self.gate("profiles")?;
        Ok(ps.list.iter().map(|p| p.profile.clone()).collect())
    }

    /// As `Catalog::switch_profile`: the current profile needs no request and no PIN; a profile
    /// with a PIN needs the fixture's PIN (`WrongPin` otherwise, nothing switched).
    fn switch_profile(&self, id: &str, pin: Option<Secret>) -> Result<(), ProfileError> {
        let Some(ps) = &self.profiles else { return Err(ProfileError::Unsupported) };
        self.gate("switch")?;
        let Some(i) = ps.list.iter().position(|p| p.profile.id == id) else {
            return Err(ProfileError::Failed(CatalogError::Api("profile switch: unknown profile".into())));
        };
        let mut cur = ps.current.lock().unwrap_or_else(|e| e.into_inner());
        if cur.0 != i {
            if let Some(want) = &ps.list[i].pin
                && pin.as_ref().is_none_or(|p| p.expose() != want.as_str())
            {
                return Err(ProfileError::WrongPin);
            }
            *cur = (i, self.generation.fetch_add(1, Ordering::Relaxed) + 1);
        }
        Ok(())
    }

    fn pages(&self) -> Vec<NavPage> {
        self.pages.keys().copied().collect()
    }

    /// The rows of the page file, as `home` gives the home rows (UX-NAV-BAR).
    fn page(&self, kind: NavPage, rows: usize, per_row: usize) -> Result<Home, PageError> {
        let Some(page) = self.pages.get(&kind) else { return Err(PageError::Unsupported) };
        self.gate("page")?;
        let generation = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        let rows = self
            .listed(page, kind == NavPage::My)
            .into_iter()
            .take(rows)
            .map(|(i, r)| Row {
                rank: r.rank,
                id: RowId { generation, list_id: format!("fake-{}-{i}", kind.name()) },
                context: r.context.clone(),
                name: r.name.clone(),
                length: r.items.len(),
                items: r.items.iter().take(per_row).cloned().collect(),
            })
            .collect();
        Ok(Home { generation, rows, billboard: None })
    }

    /// The `current_episode` of each show of `ids` (UX-CARD), with the season, number, title,
    /// runtime and bookmark of that episode in the title file. One line `[fake] current ids=<n>`
    /// per call (one call is one request of the real catalog).
    fn current(&self, ids: &[String]) -> Res<Vec<(String, CurrentEp)>> {
        eprintln!("[fake] current ids={}", ids.len());
        self.gate("current")?;
        Ok(ids
            .iter()
            .filter_map(|id| {
                let t = self.titles.get(id)?;
                let cur = t.details.current_episode.as_ref()?;
                let (s, e) = t.seasons.iter().find_map(|(s, eps)| Some((s, eps.iter().find(|e| e.id == cur.id)?)))?;
                let ep = CurrentEp { id: e.id.clone(), season: Some(s.number).filter(|&n| n > 0), number: Some(e.number).filter(|&n| n > 0), title: e.title.clone(), runtime_s: e.runtime_s, bookmark_s: e.bookmark_s };
                Some((id.clone(), ep))
            })
            .collect())
    }

    /// The Netflix fake has a my list (UX-MYLIST); the Disney+ fake has none, as the real
    /// Disney+ catalog (its pages show no 我的清單 button).
    fn list_supported(&self) -> bool {
        self.service == ServiceId::Netflix
    }

    /// Add `id` to the front of the list of the session's profile, or remove it (UX-MYLIST).
    /// The list starts as the first `queue` row of the profile's home. In memory only
    /// (REQ-CLI-063). One line `[fake] list id=<id> add=<bool> items=<n>` per call (one call is
    /// one request of a real catalog). Failure window op: `list`.
    fn set_in_list(&self, id: &str, add: bool) -> Res<bool> {
        if !self.list_supported() {
            return Err(CatalogError::Api(crate::service::LIST_UNSUPPORTED.into()));
        }
        self.gate("list")?;
        let item = self.titles.get(id).map(|t| t.item.clone()).ok_or_else(|| CatalogError::Api(format!("no data for video {id}")))?;
        let (rows, _, _) = self.now_rows();
        let mut lists = self.lists.lock().unwrap_or_else(|e| e.into_inner());
        let list = lists.entry(self.profile_index()).or_insert_with(|| rows.iter().find(|r| r.context == LIST_CONTEXT).map(|r| r.items.clone()).unwrap_or_default());
        let at = list.iter().position(|t| t.id == id);
        match (add, at) {
            (true, None) => list.insert(0, item),
            (false, Some(i)) => {
                list.remove(i);
            }
            _ => {}
        }
        eprintln!("[fake] list id={id} add={add} items={}", list.len());
        Ok(add)
    }

    /// The Netflix fake has reminders (UX-REMIND); the Disney+ fake has none.
    fn remind_supported(&self) -> bool {
        self.service == ServiceId::Netflix
    }

    /// Set the reminder of `id`, or take it off (UX-REMIND). In memory only. One line
    /// `[fake] remind id=<id> add=<bool>` per call (one call is one request of a real catalog).
    /// Failure window op: `remind`.
    fn set_reminder(&self, id: &str, add: bool) -> Res<crate::service::Reminder> {
        if !self.remind_supported() {
            return Err(CatalogError::Api(crate::service::REMIND_UNSUPPORTED.into()));
        }
        self.gate("remind")?;
        if !self.titles.contains_key(id) {
            return Err(CatalogError::Api(format!("no data for video {id}")));
        }
        self.reminders.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string(), add);
        eprintln!("[fake] remind id={id} add={add}");
        Ok(crate::service::Reminder { on: add, in_list: None })
    }

    /// The Netflix fake has a rating (UX-RATING-NF); the Disney+ fake has none.
    fn thumb_supported(&self) -> bool {
        self.service == ServiceId::Netflix
    }

    /// Rate `id` 讚 or take it back (UX-RATING-NF). In memory only. One line
    /// `[fake] thumb id=<id> up=<bool>` per call. Failure window op: `thumb`.
    fn set_thumb(&self, id: &str, up: bool) -> Res<bool> {
        if !self.thumb_supported() {
            return Err(CatalogError::Api(crate::service::THUMB_UNSUPPORTED.into()));
        }
        self.gate("thumb")?;
        if !self.titles.contains_key(id) {
            return Err(CatalogError::Api(format!("no data for video {id}")));
        }
        let mut set = self.thumbs.lock().unwrap_or_else(|e| e.into_inner());
        if up { set.insert(id.to_string()) } else { set.remove(id) };
        eprintln!("[fake] thumb id={id} up={up}");
        Ok(up)
    }

    /// The `DetailModal` of the open card (UX-HOVERCARD-NF), Netflix fake only: one request
    /// (`[fake] detailmodal id=<id>`), once per title. The entity has the fields the card reads:
    /// `contentAdvisory.certificationValue`, `numSeasonsLabel`, `displayRuntimeSec`,
    /// `playbackBadges`; the genres come as `moodTags`. Failure window op: `similars`.
    fn card_modal(&self, id: &str) -> Res<Option<crate::catalog::DetailModal>> {
        if self.service != ServiceId::Netflix {
            return Ok(None);
        }
        self.gate("similars")?;
        if self.modals.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string()) {
            eprintln!("[fake] detailmodal id={id}");
        }
        let Some(t) = self.titles.get(id) else { return Err(CatalogError::Api(format!("no data for video {id}"))) };
        let d = &t.details;
        let mut e = serde_json::json!({"__typename": if d.kind == Kind::Show { "Show" } else { "Movie" }});
        if let Some(m) = &d.maturity {
            e["contentAdvisory"] = serde_json::json!({"certificationValue": m});
        }
        if d.kind == Kind::Show {
            if let Some(n) = d.season_count {
                e["numSeasonsLabel"] = serde_json::json!(format!("{n} 季"));
            }
        } else if let Some(s) = d.runtime_s {
            e["displayRuntimeSec"] = serde_json::json!(s);
        }
        if d.extra.quality.is_some() {
            e["playbackBadges"] = serde_json::json!(["HD"]);
        }
        let thumb_rating = Some(if self.thumbs.lock().unwrap_or_else(|e| e.into_inner()).contains(id) { "THUMBS_UP" } else { "THUMBS_UNRATED" }.to_string());
        Ok(Some(crate::catalog::DetailModal { entity: e, traits: d.extra.genres.clone(), thumb_rating, ..Default::default() }))
    }
    /// The person page (UX-DETAIL-LINKS): the name and titles of `person-<id>.json`. Failure window
    /// op: `person`. No file: an error, as the real catalog for an id it does not know.
    fn person(&self, id: u64) -> Result<crate::catalog::PersonPage, PageError> {
        if self.service != ServiceId::Netflix {
            return Err(PageError::Unsupported);
        }
        self.gate("person")?;
        let (name, items) = self.persons.get(&id).ok_or_else(|| CatalogError::Api("person: no such person".into()))?;
        eprintln!("[fake] person titles={}", items.len());
        Ok(crate::catalog::PersonPage { name: name.clone(), items: items.clone() })
    }

    /// The genre page (UX-DETAIL-LINKS): the first sections of `genre-<id>.json`, and the cursor
    /// of the next ones when the file has `more`. Failure window op: `genre`.
    fn genre(&self, id: u64, _rows: usize, _per_row: usize) -> Result<crate::catalog::GenrePage, PageError> {
        self.genre_batch(id, 0)
    }

    /// The 節目 and 電影 pages of the Netflix fake (UX-NAV-GENRE): the genre files of the genres
    /// 83 and 34399 (`catalog::feed_genre`), with the billboard and the menu genres they give.
    /// Without such a file: `Unsupported`, the page file gives the rows (`page`). Failure
    /// window op: `page`.
    /// The tabs of the grid page file (UX-NAV-DSN-GRID). One log line for each request of the real
    /// catalog: `[fake] gridpage page=<name> tabs=<n>`. Failure window op: `page`. No file:
    /// `Unsupported`.
    fn grid(&self, kind: NavPage) -> Result<crate::disney_grid::GridPage, PageError> {
        let Some(g) = self.grids.get(&kind) else { return Err(PageError::Unsupported) };
        self.gate("page")?;
        eprintln!("[fake] gridpage page={} tabs={}", kind.name(), g.tabs.len());
        let tabs = g
            .tabs
            .iter()
            .enumerate()
            .map(|(i, (name, _))| crate::disney_grid::GridTab {
                name: name.clone(),
                set: crate::disney_grid::GridSetRef { id: format!("fake-grid-{}-{i}", kind.name()), params: vec![("pageId".into(), format!("fake-page-{}", kind.name()))] },
            })
            .collect();
        Ok(crate::disney_grid::GridPage { title: g.title.clone(), empty: g.empty.clone(), tabs })
    }

    /// 48 cards of a tab from `after` (`FAKE_CURSOR` and the offset; None: from 0). One log line
    /// for each request of the real catalog: `[fake] gridset tab=<n> after=<yes|no> items=<n>`.
    /// An `after` that is not the cursor of the batch before is an error. Failure window op:
    /// `gridset`.
    fn grid_set(&self, tab: &crate::disney_grid::GridSetRef, after: Option<&str>) -> Res<crate::disney_grid::GridSet> {
        self.gate("gridset")?;
        let bad = || CatalogError::Api("getSet: bad after".into());
        let rest = tab.id.strip_prefix("fake-grid-").ok_or_else(bad)?;
        let (name, n) = rest.rsplit_once('-').ok_or_else(bad)?;
        let n: usize = n.parse().map_err(|_| bad())?;
        let (_, cards) = NavPage::ALL.into_iter().find(|k| k.name() == name).and_then(|k| self.grids.get(&k)).and_then(|g| g.tabs.get(n)).ok_or_else(bad)?;
        let from = match after {
            None => 0,
            Some(a) => a.strip_prefix(FAKE_CURSOR).and_then(|o| o.parse::<usize>().ok()).ok_or_else(bad)?,
        };
        let items: Vec<TitleRef> = cards.iter().skip(from).take(crate::disney_grid::LIMIT as usize).cloned().collect();
        let end = from + items.len();
        eprintln!("[fake] gridset tab={n} after={} items={}", if after.is_some() { "yes" } else { "no" }, items.len());
        let more = end < cards.len();
        Ok(crate::disney_grid::GridSet { items, more, next: more.then(|| format!("{FAKE_CURSOR}{end}")) })
    }

    fn feed(&self, kind: NavPage, _rows: usize, _per_row: usize) -> Result<crate::catalog::FeedPage, PageError> {
        let id = match kind {
            NavPage::Shows => crate::catalog::GENRE_SHOWS,
            NavPage::Movies => crate::catalog::GENRE_MOVIES,
            NavPage::New => return self.feed_latest(),
            NavPage::Languages => return self.feed_languages(),
            _ => return Err(PageError::Unsupported),
        };
        if self.service != ServiceId::Netflix || !self.genres.contains_key(&id) {
            return Err(PageError::Unsupported);
        }
        let mut page = self.genre_batch_of(id, 0, "page")?;
        let extra = self.feeds.get(&id);
        page.home.billboard = extra.and_then(|f| f.billboard.clone());
        Ok(crate::catalog::FeedPage { page, genres: extra.map(|f| f.genres.clone()).unwrap_or_default(), lang: None })
    }

    fn genre_more(&self, more: &crate::catalog::GenreMore, _rows: usize, _per_row: usize) -> Result<crate::catalog::GenrePage, PageError> {
        if more.page_id == FAKE_LATEST_MORE {
            return self.latest_more();
        }
        if let Some((genre, from)) = crate::netflix_lang::parse_cursor(more) {
            return self.languages_more(genre, from);
        }
        let id = more.page_id.strip_prefix("fake-genre-").and_then(|n| n.parse().ok()).ok_or_else(|| CatalogError::Api("genre: bad cursor".into()))?;
        self.genre_batch(id, more.after.parse().map_err(|_| CatalogError::Api("genre: bad cursor".into()))?)
    }

    /// After the details of title `id` (DEF-TRAILER-NOID, DEF-SIMILAR-IDS), as Netflix: one
    /// `DetailModal` (`[fake] detailmodal id=<id>`; the trailer id and the similar ids), then,
    /// when there are similar ids, one similars request (`[fake] similars id=<id> n=<n>`): each
    /// card's item, the info texts of its details (as `catalog::title_facts` gives them) and its
    /// synopsis. Then, for a movie with a `collection`, one title group request (`[fake]
    /// titlegroup id=<id> n=<n>`; `DetailModal::collection`). One log line is one request of the
    /// real catalog. Failure window ops: `similars` (the `DetailModal`: nothing), `titlegroup`
    /// (the title group request: no 選集 section, the rest stays).
    fn detail_more(&self, id: &str) -> Res<crate::catalog::DetailMore> {
        self.gate("similars")?;
        if self.modals.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string()) {
            eprintln!("[fake] detailmodal id={id}");
        }
        let t = self.titles.get(id);
        let ids: Vec<&String> = t.into_iter().flat_map(|t| &t.similars).collect();
        let list: Vec<Similar> = ids
            .iter()
            .filter_map(|s| self.titles.get(*s))
            .map(FakeTitle::card)
            .collect();
        if ids.is_empty() {
            eprintln!("[fake] similars not sent: no similars");
        } else {
            eprintln!("[fake] similars id={id} n={}", list.len());
        }
        let mut modal = t.filter(|t| t.details.kind == Kind::Movie).and_then(|t| t.collection.as_ref()).map(|c| {
            let collection = self.gate("titlegroup").map(|()| {
                eprintln!("[fake] titlegroup id={id} n={}", c.cards.len());
                c.clone()
            });
            let ids = c.cards.iter().map(|s| s.item.id.clone()).collect();
            crate::catalog::DetailModal { title_group: Some(crate::catalog::TitleGroup { name: c.name.clone(), ids }), collection: Some(collection), ..Default::default() }
        });
        let trailer_id = t.and_then(|t| t.trailers.first()).map(|(x, _)| x.id.clone());
        // UX-TRAILER-LIST: a `trailers` list comes as the `DetailModal` list (its first id as
        // `promoVideo`); a `trailer` as `promoVideo` alone.
        // UX-TRAILER-DSN: a Disney+ `trailer` keeps its title (`visuals.displayText`).
        if let Some(t) = t.filter(|t| t.trailer_list || (self.service == ServiceId::Disney && !t.trailers.is_empty())) {
            let m = modal.get_or_insert_with(Default::default);
            m.trailer_id = trailer_id.clone();
            m.trailers = t.trailers.iter().map(|(x, _)| x.clone()).collect();
        }
        if self.thumbs.lock().unwrap_or_else(|e| e.into_inner()).contains(id) {
            modal.get_or_insert_with(Default::default).thumb_rating = Some("THUMBS_UP".to_string());
        }
        Ok(crate::catalog::DetailMore { modal, trailer_id, similars: Ok(list) })
    }
}

// ---------------------------------------------------------------------------------------------
// Services (TD-MULTISRC)

/// The catalog of each service.
pub type Sources = BTreeMap<ServiceId, Arc<dyn Source>>;

/// One service of the browse window: its catalog, and how its titles open for playback (the
/// opener also gives the license and the progress reports, `Opened::link`). No opener: its
/// titles show `NOT_WIRED` instead of playing (a service whose playback is not there yet).
#[derive(Clone)]
pub struct Service {
    pub source: Arc<dyn Source>,
    pub opener: Option<Opener>,
    /// Opens a trailer (UX-TRAILER-BTN, `crate::trailer`). None: the details page of the service
    /// shows no trailer section.
    pub trailer: Option<crate::trailer::TrailerOpener>,
}

/// The services of the browse window. A title plays with the opener of its `TitleKey::service`.
pub type Services = BTreeMap<ServiceId, Service>;

/// The key of catalog id `id` (a title or a season) of `service`.
fn key(service: ServiceId, id: &str) -> TitleKey {
    TitleKey::new(service, id)
}

/// `src` of `service` with the `NFVIEW_INJECT_NET_ERR` scope `catalog.<service id>` (M2,
/// REQ-MSV-011): inside the window every request fails with `CatalogError::Network` before it
/// reaches `src`. Real and fake catalogs alike. Outside the window, or without the variable,
/// the request goes to `src`.
pub fn inject(service: ServiceId, src: Arc<dyn Source>) -> Arc<dyn Source> {
    Arc::new(Injected { service, inner: src })
}

struct Injected {
    service: ServiceId,
    inner: Arc<dyn Source>,
}

impl Injected {
    fn gate(&self, op: &str) -> Res<()> {
        if crate::netinject::check_catalog(self.service).is_err() {
            eprintln!("[netinject] catalog.{} {op} failed (injected)", self.service.name());
            return Err(CatalogError::Network);
        }
        Ok(())
    }
}

impl Source for Injected {
    fn home(&self, rows: usize, per_row: usize) -> Res<Home> {
        self.gate("home")?;
        self.inner.home(rows, per_row)
    }
    fn page_events(&self) -> crate::service::PageEvents {
        self.inner.page_events()
    }
    fn notifications(&self) -> Option<Vec<crate::catalog_pinot::Notification>> {
        self.inner.notifications()
    }
    fn update_page(&self, event: crate::service::PageEvent, rows: usize, per_row: usize) -> Res<crate::service::PageUpdate> {
        self.gate("update")?;
        self.inner.update_page(event, rows, per_row)
    }
    fn row_op(&self, old: &Row, from: u32, rows: usize, per_row: usize) -> Res<RowOutcome> {
        self.gate("row")?;
        self.inner.row_op(old, from, rows, per_row)
    }
    fn details(&self, id: &str) -> Res<Details> {
        self.gate("details")?;
        self.inner.details(id)
    }
    fn seasons(&self, show_id: &str) -> Res<Vec<Season>> {
        self.gate("seasons")?;
        self.inner.seasons(show_id)
    }
    fn episodes(&self, season_id: &str, from: u32) -> Res<Page<Episode>> {
        self.gate("episodes")?;
        self.inner.episodes(season_id, from)
    }
    fn search(&self, term: &str, from: u32) -> Res<Page<TitleRef>> {
        self.gate("search")?;
        self.inner.search(term, from)
    }
    fn continue_watching(&self) -> Res<Option<Row>> {
        self.gate("continue")?;
        self.inner.continue_watching()
    }
    fn after_play(&self, id: &str) {
        self.inner.after_play(id)
    }
    fn profiles(&self) -> Result<Vec<Profile>, ProfileError> {
        self.inner.profiles()
    }
    fn switch_profile(&self, id: &str, pin: Option<Secret>) -> Result<(), ProfileError> {
        self.inner.switch_profile(id, pin)
    }
    fn pages(&self) -> Vec<NavPage> {
        self.inner.pages()
    }
    fn page(&self, kind: NavPage, rows: usize, per_row: usize) -> Result<Home, PageError> {
        self.gate("page")?;
        self.inner.page(kind, rows, per_row)
    }
    fn feed(&self, kind: NavPage, rows: usize, per_row: usize) -> Result<crate::catalog::FeedPage, PageError> {
        self.gate("page")?;
        self.inner.feed(kind, rows, per_row)
    }
    fn grid(&self, kind: NavPage) -> Result<crate::disney_grid::GridPage, PageError> {
        // A page that is no grid page goes on as a genre or rows page, which has its own gate: no
        // second injected failure for the same page.
        if self.service != ServiceId::Disney || crate::disney_grid::grid_ref(kind).is_none() {
            return Err(PageError::Unsupported);
        }
        self.gate("page")?;
        self.inner.grid(kind)
    }
    fn grid_set(&self, tab: &crate::disney_grid::GridSetRef, after: Option<&str>) -> Res<crate::disney_grid::GridSet> {
        self.gate("gridset")?;
        self.inner.grid_set(tab, after)
    }
    fn postplay(&self, id: &str) -> Option<crate::catalog::PostPlay> {
        self.gate("postplay").ok()?;
        self.inner.postplay(id)
    }
    fn current(&self, ids: &[String]) -> Res<Vec<(String, CurrentEp)>> {
        self.gate("current")?;
        self.inner.current(ids)
    }
    fn list_supported(&self) -> bool {
        self.inner.list_supported()
    }
    fn set_in_list(&self, id: &str, add: bool) -> Res<bool> {
        self.gate("list")?;
        self.inner.set_in_list(id, add)
    }
    fn remind_supported(&self) -> bool {
        self.inner.remind_supported()
    }
    fn set_reminder(&self, id: &str, add: bool) -> Res<crate::service::Reminder> {
        self.gate("list")?;
        self.inner.set_reminder(id, add)
    }
    fn thumb_supported(&self) -> bool {
        self.inner.thumb_supported()
    }
    fn set_thumb(&self, id: &str, up: bool) -> Res<bool> {
        self.gate("thumb")?;
        self.inner.set_thumb(id, up)
    }
    fn detail_more(&self, id: &str) -> Res<crate::catalog::DetailMore> {
        self.gate("similars")?;
        self.inner.detail_more(id)
    }
    fn card_modal(&self, id: &str) -> Res<Option<crate::catalog::DetailModal>> {
        self.gate("similars")?;
        self.inner.card_modal(id)
    }
    fn person(&self, id: u64) -> Result<crate::catalog::PersonPage, PageError> {
        self.gate("person")?;
        self.inner.person(id)
    }
    fn genre(&self, id: u64, rows: usize, per_row: usize) -> Result<crate::catalog::GenrePage, PageError> {
        self.gate("genre")?;
        self.inner.genre(id, rows, per_row)
    }
    fn genre_more(&self, more: &crate::catalog::GenreMore, rows: usize, per_row: usize) -> Result<crate::catalog::GenrePage, PageError> {
        self.gate("genre")?;
        self.inner.genre_more(more, rows, per_row)
    }
}

// ---------------------------------------------------------------------------------------------
// Requests

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Home(ServiceId),
    /// More items for home row `index` (`row` is the row as the home gave it).
    Row { service: ServiceId, index: usize, row: Row, from: u32 },
    Details(TitleKey),
    Seasons(TitleKey),
    /// Episodes of a season (the key of the season).
    Episodes { season: TitleKey, from: u32 },
    Search { service: ServiceId, term: String },
    /// Re-login check (M5, REQ-MSV-042): reload the login data (`Auth::reload`), then the home.
    Relogin(ServiceId),
    /// The rows of top bar page `kind` (UX-NAV-BAR, `Source::page`).
    Page { service: ServiceId, kind: NavPage },
    /// The sections after those of a genre page `kind` (`Source::genre_more`, UX-NAV-GENRE,
    /// `browse_feed`): the page scrolled to its end. Reply: `Reply::Genre`.
    PageMore { service: ServiceId, kind: NavPage, more: crate::catalog::GenreMore },
    /// The cards of tab `tab` of the grid page `kind` (`Source::grid_set`, UX-NAV-DSN-GRID,
    /// `browse_grid`): the first batch, or the next one with `after`. Reply: `Reply::GridSet`.
    GridSet { service: ServiceId, kind: NavPage, tab: usize, set: crate::disney_grid::GridSetRef, after: Option<String> },
    /// More items for row `index` of page `kind` (as `Row` for the home).
    PageRow { service: ServiceId, kind: NavPage, index: usize, row: Row, from: u32 },
    /// The current episode of shows `ids` for their cards (UX-CARD, `Source::current`). Not in a
    /// lane: each one starts at once, so none is replaced by a later one.
    Current { service: ServiceId, ids: Vec<String> },
    /// Add `item` to my list (`add`) or remove it (UX-MYLIST, `Source::set_in_list`). Not in a
    /// lane, as `Current`: one per press of the button (the button waits for the reply).
    List { service: ServiceId, item: TitleRef, add: bool },
    /// Rate `item` 讚 (`up`) or take the rating back (UX-RATING-NF, `Source::set_thumb`). Not in a
    /// lane, as `List`.
    Thumb { service: ServiceId, item: TitleRef, up: bool },
    /// Set the reminder of `item` (`add`) or take it off (UX-REMIND, `Source::set_reminder`). As
    /// `List`: not in a lane, one per press of the bell, in the slot of `List`.
    Remind { service: ServiceId, item: TitleRef, add: bool },
    /// What the details page gets after its details (`Source::detail_more`): the trailer id
    /// (DEF-TRAILER-NOID) and the "類似影片" (UX-DETAIL-SIMILAR). Sent once the details are there.
    /// Its own lane; the generation of the details page.
    Similars(TitleKey),
    /// The details of a title for its open card (DEF-HOVERCARD-META, `Source::details`): rating,
    /// seasons or length, genres. Not in a lane, as `Current`, and apart from `Details`: its
    /// reply does not change the details page.
    CardDetails(TitleKey),
    /// The person page of the link `id` of a details page (UX-DETAIL-LINKS, `Source::person`).
    /// `serial`: the click (`browse_links`); a reply of an older click is dropped.
    Person { service: ServiceId, id: u64, serial: u64 },
    /// The genre page of the link `id` (`Source::genre`), and the sections after it
    /// (`Source::genre_more`, the page scrolled to its end).
    Genre { service: ServiceId, id: u64, serial: u64 },
    GenreMore { service: ServiceId, more: crate::catalog::GenreMore, serial: u64 },
    /// A page event of the home (REQ-UX-089, `Source::update_page`): `UpdatePage` after a playback,
    /// or the page read again at its timeout. The lane and generation of the home of `service`:
    /// a home read that goes out after it drops its reply.
    PageUpdate { service: ServiceId, event: PageEvent },
}

/// Job kind, and the service for the kinds with one lane per service.
type Lane = (usize, Option<ServiceId>);

/// A row of a row job: its service, page (None: the home) and index among the service's rows.
type RowKey = (ServiceId, Tab, usize);

impl Job {
    fn kind(&self) -> usize {
        match self {
            Job::Home(_) => 0,
            Job::Row { .. } => 1,
            Job::Details(_) => 2,
            Job::Seasons(_) => 3,
            Job::Episodes { .. } => 4,
            Job::Search { .. } => 5,
            Job::Relogin(_) => 6,
            Job::PageRow { .. } => 7,
            Job::Page { kind, .. } => 8 + NavPage::ALL.iter().position(|k| k == kind).unwrap_or(0),
            Job::Current { .. } => 8 + NavPage::ALL.len(),
            Job::List { .. } => 9 + NavPage::ALL.len(),
            Job::Similars(_) => 10 + NavPage::ALL.len(),
            Job::CardDetails(_) => 11 + NavPage::ALL.len(),
            Job::PageUpdate { .. } => 12 + NavPage::ALL.len(),
            Job::Person { .. } => 13 + NavPage::ALL.len(),
            Job::Genre { .. } => 14 + NavPage::ALL.len(),
            Job::Thumb { .. } => 19 + NavPage::ALL.len(),
            Job::GenreMore { .. } => 15 + NavPage::ALL.len(),
            Job::PageMore { .. } => 16 + NavPage::ALL.len(),
            Job::GridSet { .. } => 17 + NavPage::ALL.len(),
            Job::Remind { .. } => 18 + NavPage::ALL.len(),
        }
    }

    /// The tab of the home view whose state the reply changes (UX-NAV-BAR). None: a job of
    /// another page (details, search).
    pub(crate) fn tab(&self) -> Option<Tab> {
        match self {
            Job::Home(_) | Job::Row { .. } | Job::Relogin(_) | Job::PageUpdate { .. } => Some(None),
            Job::Page { kind, .. } | Job::PageRow { kind, .. } | Job::PageMore { kind, .. } | Job::GridSet { kind, .. } => Some(Some(*kind)),
            _ => None,
        }
    }

    /// A row job: its service, page (None: the home) and row index. Home and page rows share
    /// the row lane and queue of their service.
    fn row_key(&self) -> Option<RowKey> {
        match self {
            Job::Row { service, index, .. } => Some((*service, None, *index)),
            Job::PageRow { service, kind, index, .. } => Some((*service, Some(*kind), *index)),
            _ => None,
        }
    }

    /// Jobs of one lane run one at a time. Home and search jobs have one lane per service, so a
    /// slow service does not hold up another (REQ-MSV-002, REQ-MSV-010). The other kinds have
    /// one lane each. Row jobs do not use their lane in the `Loader`: they run by `ROW_JOBS`.
    fn lane(&self) -> Lane {
        match self {
            Job::Home(s) | Job::Row { service: s, .. } | Job::Search { service: s, .. } | Job::Relogin(s) | Job::Page { service: s, .. } | Job::PageUpdate { service: s, .. } => (self.kind(), Some(*s)),
            // The row lane of the service (the kind of `Job::Row`).
            Job::PageRow { service: s, .. } => (1, Some(*s)),
            _ => (self.kind(), None),
        }
    }

    /// The service whose `Source` runs the job.
    pub(crate) fn service(&self) -> ServiceId {
        match self {
            Job::Home(s)
            | Job::Row { service: s, .. }
            | Job::Search { service: s, .. }
            | Job::Relogin(s)
            | Job::Page { service: s, .. }
            | Job::PageRow { service: s, .. }
            | Job::PageMore { service: s, .. }
            | Job::GridSet { service: s, .. }
            | Job::Current { service: s, .. }
            | Job::Thumb { service: s, .. }
            | Job::Person { service: s, .. }
            | Job::Genre { service: s, .. }
            | Job::GenreMore { service: s, .. }
            | Job::List { service: s, .. }
            | Job::Remind { service: s, .. }
            | Job::PageUpdate { service: s, .. } => *s,
            Job::Details(k) | Job::Seasons(k) | Job::Episodes { season: k, .. } | Job::Similars(k) | Job::CardDetails(k) => k.service,
        }
    }

    fn slot(&self) -> Slot {
        match self {
            Job::Home(_) | Job::Row { .. } | Job::Relogin(_) | Job::PageUpdate { .. } => Slot::Home,
            Job::Details(_) | Job::Seasons(_) | Job::Similars(_) => Slot::Details,
            Job::Episodes { .. } => Slot::Episodes,
            Job::Search { .. } => Slot::Search,
            Job::Page { .. } | Job::PageRow { .. } | Job::PageMore { .. } | Job::GridSet { .. } => Slot::Nav,
            Job::Current { .. } | Job::CardDetails(_) => Slot::Card,
            Job::List { .. } | Job::Thumb { .. } | Job::Remind { .. } => Slot::List,
            Job::Person { .. } | Job::Genre { .. } | Job::GenreMore { .. } => Slot::Link,
        }
    }

    /// Runs at once, outside the lanes (`Loader::submit`).
    fn unqueued(&self) -> bool {
        matches!(self, Job::Current { .. } | Job::List { .. } | Job::Thumb { .. } | Job::Remind { .. } | Job::CardDetails(_))
    }
}

#[derive(Debug)]
pub enum Reply {
    Home(Res<Home>),
    Row(Res<RowOutcome>),
    Details(Res<Details>),
    Seasons(Res<Vec<Season>>),
    Episodes(Res<Page<Episode>>),
    Search(Res<Page<TitleRef>>),
    /// The rows of a top bar page (UX-NAV-BAR).
    Page(Result<Home, PageError>),
    /// A top bar page that is a genre page (UX-NAV-GENRE, `Source::feed`).
    PageFeed(Result<crate::catalog::FeedPage, PageError>),
    /// A top bar page that is a grid page: its tabs (UX-NAV-DSN-GRID, `Source::grid`).
    PageGrid(Result<crate::disney_grid::GridPage, PageError>),
    /// The cards of a tab of a grid page (`Source::grid_set`).
    GridSet(Result<crate::disney_grid::GridSet, PageError>),
    /// The home of a service whose login expired (M5): its catalog cache, when there is one
    Thumb(Res<bool>),
    /// not older than 7 days.
    Expired(Option<Cached>),
    Current(Res<Vec<(String, CurrentEp)>>),
    /// Whether the title is in my list after the change (UX-MYLIST).
    List(Res<bool>),
    /// Whether the reminder is set after the change (UX-REMIND).
    Remind(Res<crate::service::Reminder>),
    /// Boxed: `DetailMore` is the largest reply (clippy `large_enum_variant`).
    Similars(Res<Box<crate::catalog::DetailMore>>),
    /// What the open card shows of its title (UX-HOVERCARD-NF): the `DetailModal` of Netflix,
    /// else the details.
    Card(Res<home::CardMeta>),
    /// A person page (UX-DETAIL-LINKS).
    Person(Result<crate::catalog::PersonPage, PageError>),
    /// A genre page, or the sections after it (UX-DETAIL-LINKS).
    Genre(Result<crate::catalog::GenrePage, PageError>),
    /// The result of a page event of the home (REQ-UX-089).
    PageUpdate(Res<PageUpdate>),
}

/// A finished request: the job, the generation it was sent with, and the result.
#[derive(Debug)]
pub struct Done {
    pub job: Job,
    pub pgen: u64,
    pub reply: Reply,
}

pub(crate) fn run_job(src: &dyn Source, job: &Job) -> Reply {
    match job {
        Job::Home(_) | Job::Relogin(_) => Reply::Home(src.home(HOME_ROWS, PER_ROW)),
        Job::Row { row, from, .. } => Reply::Row(src.row_op(row, *from, HOME_ROWS, PER_ROW)),
        Job::Details(k) => Reply::Details(src.details(&k.id)),
        Job::Seasons(k) => Reply::Seasons(src.seasons(&k.id)),
        Job::Episodes { season, from } => Reply::Episodes(src.episodes(&season.id, *from)),
        Job::Search { term, .. } => Reply::Search(src.search(term, 0)),
        // A genre page first (UX-NAV-GENRE); a service without one gives the rows of `page`.
        // A grid page first (UX-NAV-DSN-GRID), then a genre page.
        Job::Page { kind, .. } => match src.grid(*kind) {
            Err(PageError::Unsupported) => match src.feed(*kind, HOME_ROWS, PER_ROW) {
                Err(PageError::Unsupported) => Reply::Page(src.page(*kind, HOME_ROWS, PER_ROW)),
                r => Reply::PageFeed(r),
            },
            r => Reply::PageGrid(r),
        },
        Job::GridSet { set, after, .. } => Reply::GridSet(src.grid_set(set, after.as_deref()).map_err(PageError::Failed)),
        Job::PageMore { more, .. } => Reply::Genre(src.genre_more(more, HOME_ROWS, PER_ROW)),
        Job::PageRow { row, from, .. } => Reply::Row(src.row_op(row, *from, HOME_ROWS, PER_ROW)),
        Job::Current { ids, .. } => Reply::Current(src.current(ids)),
        Job::List { item, add, .. } => Reply::List(src.set_in_list(&item.id, *add)),
        Job::Thumb { item, up, .. } => Reply::Thumb(src.set_thumb(&item.id, *up)),
        Job::Remind { item, add, .. } => Reply::Remind(src.set_reminder(&item.id, *add)),
        Job::Similars(k) => Reply::Similars(src.detail_more(&k.id).map(Box::new)),
        Job::Person { id, .. } => Reply::Person(src.person(*id)),
        Job::Genre { id, .. } => Reply::Genre(src.genre(*id, HOME_ROWS, PER_ROW)),
        Job::GenreMore { more, .. } => Reply::Genre(src.genre_more(more, HOME_ROWS, PER_ROW)),
        Job::PageUpdate { event, .. } => Reply::PageUpdate(src.update_page(*event, HOME_ROWS, PER_ROW)),
        Job::CardDetails(k) => Reply::Card(match src.card_modal(&k.id) {
            Ok(Some(m)) => Ok(home::CardMeta::from_modal(&m)),
            Ok(None) => src.details(&k.id).map(|d| home::CardMeta::from_details(&d)),
            Err(e) => Err(e),
        }),
    }
}

fn error_reply(job: &Job, e: CatalogError) -> Reply {
    match job {
        Job::Home(_) | Job::Relogin(_) => Reply::Home(Err(e)),
        Job::Row { .. } => Reply::Row(Err(e)),
        Job::Details(_) => Reply::Details(Err(e)),
        Job::Thumb { .. } => Reply::Thumb(Err(e)),
        Job::Seasons(_) => Reply::Seasons(Err(e)),
        Job::Episodes { .. } => Reply::Episodes(Err(e)),
        Job::Search { .. } => Reply::Search(Err(e)),
        Job::Page { .. } => Reply::Page(Err(PageError::Failed(e))),
        Job::GridSet { .. } => Reply::GridSet(Err(PageError::Failed(e))),
        Job::PageRow { .. } => Reply::Row(Err(e)),
        Job::Current { .. } => Reply::Current(Err(e)),
        Job::List { .. } => Reply::List(Err(e)),
        Job::Remind { .. } => Reply::Remind(Err(e)),
        Job::Similars(_) => Reply::Similars(Err(e)),
        Job::CardDetails(_) => Reply::Card(Err(e)),
        Job::Person { .. } => Reply::Person(Err(PageError::Failed(e))),
        Job::Genre { .. } | Job::GenreMore { .. } | Job::PageMore { .. } => Reply::Genre(Err(PageError::Failed(e))),
        Job::PageUpdate { .. } => Reply::PageUpdate(Err(e)),
    }
}

/// `run_job` with the login hooks of the service (M5). Home: a not-logged-in reply becomes the
/// catalog cache (`Reply::Expired`). Relogin: reload the login data first.
fn run_auth_job(src: &dyn Source, job: &Job, auth: Option<&Auth>) -> Reply {
    let Some(a) = auth else { return run_job(src, job) };
    match job {
        Job::Home(s) => match src.home(HOME_ROWS, PER_ROW) {
            Err(CatalogError::NotLoggedIn(_)) => Reply::Expired(catalog_cache::load(*s, (a.cache_dir)(), catalog_cache::unix_now())),
            r => Reply::Home(r),
        },
        Job::Relogin(s) => {
            eprintln!("[browse] service={} login reload", s.name());
            (a.reload)();
            Reply::Home(src.home(HOME_ROWS, PER_ROW))
        }
        _ => run_job(src, job),
    }
}

/// Row requests running at once, all rows together (REQ-BRW-013). More wait in the row queue
/// of the `Loader`, in the order they were sent.
pub const ROW_JOBS: usize = 2;

/// A row asks for its next page when fewer than this many screens of loaded cards are right
/// of the view (REQ-BRW-013).
pub const PREFETCH_SCREENS: usize = 2;

/// Loaded cards right of the view: the view starts at column `left` and shows `vis` cards.
pub fn ahead(left: usize, vis: usize, loaded: usize) -> usize {
    loaded.saturating_sub(left + vis)
}

/// Whether a row asks for its next page (REQ-BRW-013): `left` is the first column of the
/// row's scroll target, `vis` the cards of one screen, `loaded` the loaded cards, `more` the
/// service has a next page, `busy` a request of the row is on its way or failed. Whether the
/// request waits (`ROW_JOBS` run) is the `Loader`'s decision (`Loader::submit`).
pub fn prefetch(left: usize, vis: usize, loaded: usize, more: bool, busy: bool) -> bool {
    let vis = vis.max(1);
    more && !busy && ahead(left, vis, loaded) < PREFETCH_SCREENS * vis
}

/// Runs jobs on worker threads, at most one per lane (`Job::lane`) at a time.
/// - Row pages (REQ-BRW-013): at most `ROW_JOBS` at once, all services together, and one per
///   row. The others wait in a FIFO queue with at most one waiting job per row of a service (a
///   newer job for the same row replaces the waiting one), so every row that asked for a page
///   gets an answer. A new home request of a service removes the waiting rows of that service:
///   those rows are replaced when the home comes back.
/// - Other lanes: one waiting job; a newer one replaces it (only the latest matters).
pub struct Loader {
    sources: Sources,
    /// Login hooks (M5): the catalog cache of an expired service, and the re-login reload.
    auth: Auths,
    tx: Sender<Done>,
    rx: Receiver<Done>,
    busy: HashSet<Lane>,
    queued: HashMap<Lane, (Job, u64)>,
    rows: VecDeque<(Job, u64)>,
    /// The rows (`Job::row_key`) whose page job runs.
    rows_run: Vec<RowKey>,
    wake: Arc<dyn Fn() + Send + Sync>,
    /// Test: the next thread start fails.
    #[cfg(test)]
    fail_spawn: bool,
}

impl Loader {
    pub fn new(sources: Sources, wake: Arc<dyn Fn() + Send + Sync>) -> Loader {
        let (tx, rx) = mpsc::channel();
        Loader {
            sources,
            auth: Auths::new(),
            tx,
            rx,
            busy: HashSet::new(),
            queued: HashMap::new(),
            rows: VecDeque::new(),
            rows_run: Vec::new(),
            wake,
            #[cfg(test)]
            fail_spawn: false,
        }
    }

    /// The login hooks of the services (`run_auth_job`).
    pub fn set_auth(&mut self, auth: Auths) {
        self.auth = auth;
    }

    /// Send `job`. True: it waits (its lane runs a job, or `ROW_JOBS` row jobs run).
    pub fn submit(&mut self, job: Job, pgen: u64) -> bool {
        if let Job::Home(s) | Job::Relogin(s) = job {
            // The rows of the home only: page rows stay (UX-NAV-BAR).
            self.rows.retain(|(j, _)| j.row_key().is_none_or(|(rs, tab, _)| rs != s || tab.is_some()));
        }
        let lane = job.lane();
        if let Some(key) = job.row_key() {
            // A waiting row job that could run has started already (`start_rows`).
            if self.row_free(key) {
                self.start(job, pgen);
                return false;
            }
            match self.rows.iter_mut().find(|(j, _)| j.row_key() == Some(key)) {
                Some(w) => *w = (job, pgen),
                None => self.rows.push_back((job, pgen)),
            }
            true
        } else if job.unqueued() || !self.busy.contains(&lane) {
            self.start(job, pgen);
            false
        } else {
            self.queued.insert(lane, (job, pgen));
            true
        }
    }

    /// Drop the waiting row jobs that `keep` refuses (TD-LOADER-STALE, `Model::drop_stale_rows`).
    /// Running jobs go on. Returns the dropped jobs.
    pub fn drop_stale(&mut self, keep: impl Fn(&Job, u64) -> bool) -> Vec<(Job, u64)> {
        let (kept, dropped): (VecDeque<_>, VecDeque<_>) = std::mem::take(&mut self.rows).into_iter().partition(|(j, g)| keep(j, *g));
        self.rows = kept;
        dropped.into()
    }

    /// `service` was removed (M6): its waiting jobs go. A job of it that runs now ends on its
    /// own; its reply is dropped by its generation (`Model::remove_service`).
    pub fn drop_service(&mut self, service: ServiceId) {
        self.rows.retain(|(j, _)| j.service() != service);
        self.queued.retain(|_, (j, _)| j.service() != service);
    }

    /// Jobs waiting for a free worker of their lane.
    pub fn waiting(&self) -> usize {
        self.rows.len() + self.queued.len()
    }

    /// A page job of row `key` can start: fewer than `ROW_JOBS` run, none of this row.
    fn row_free(&self, key: RowKey) -> bool {
        self.rows_run.len() < ROW_JOBS && !self.rows_run.contains(&key)
    }

    /// Start the waiting row jobs that can run, oldest first.
    fn start_rows(&mut self) {
        while let Some(i) = self.rows.iter().position(|(j, _)| j.row_key().is_some_and(|k| self.row_free(k))) {
            let Some((job, pgen)) = self.rows.remove(i) else { break };
            self.start(job, pgen);
        }
    }

    /// The job is not running any more: its lane or row is free.
    fn finished(&mut self, job: &Job) {
        match job.row_key() {
            Some(key) => self.rows_run.retain(|k| *k != key),
            None => {
                self.busy.remove(&job.lane());
            }
        }
    }

    fn start(&mut self, job: Job, pgen: u64) {
        let lane = job.lane();
        if let Some(key) = job.row_key() {
            self.rows_run.push(key);
        } else if !job.unqueued() {
            self.busy.insert(lane);
        }
        let (src, tx, wake) = (self.sources.get(&job.service()).cloned(), self.tx.clone(), self.wake.clone());
        let auth = self.auth.get(&job.service()).cloned();
        let failed = job.clone();
        let work = move || {
            let reply = match src {
                Some(src) => std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_auth_job(src.as_ref(), &job, auth.as_ref())))
                    .unwrap_or_else(|_| error_reply(&job, CatalogError::Api("request thread panicked".into()))),
                None => error_reply(&job, CatalogError::Api(format!("no source for service {}", job.service().name()))),
            };
            let _ = tx.send(Done { job, pgen, reply });
            wake();
        };
        #[cfg(test)]
        let r = if std::mem::take(&mut self.fail_spawn) {
            drop(work);
            Err(std::io::Error::other("test: spawn fails"))
        } else {
            std::thread::Builder::new().name("browse-req".into()).spawn(work).map(drop)
        };
        #[cfg(not(test))]
        let r = std::thread::Builder::new().name("browse-req".into()).spawn(work).map(drop);
        if let Err(e) = r {
            // The kind is free again; the page gets an error (retry button), and the next
            // waiting job starts at the next `poll` (B3 review N7).
            eprintln!("[browse] cannot start a request thread: {e}");
            self.finished(&failed);
            let reply = error_reply(&failed, CatalogError::Api(format!("cannot start a request thread: {e}")));
            let _ = self.tx.send(Done { job: failed, pgen, reply });
            (self.wake)();
        }
    }

    /// Finished requests. Starts the waiting job of each kind that became free.
    pub fn poll(&mut self) -> Vec<Done> {
        let mut out = Vec::new();
        while let Ok(d) = self.rx.try_recv() {
            if d.job.unqueued() {
                out.push(d);
                continue;
            }
            let lane = d.job.lane();
            let service = d.job.service();
            self.finished(&d.job);
            if matches!(d.reply, Reply::Row(Ok(RowOutcome::Refreshed { .. }))) {
                // Every row of the service is replaced by its new home (or page): the waiting
                // row jobs carry old rows and would each reset the rows again (B3 review N6).
                let tab = d.job.row_key().map(|(_, t, _)| t);
                self.rows.retain(|(j, _)| j.row_key().is_none_or(|(rs, t, _)| rs != service || Some(t) != tab));
            }
            if d.job.row_key().is_some() {
                self.start_rows();
            } else if let Some((job, pgen)) = self.queued.remove(&lane) {
                self.start(job, pgen);
            }
            out.push(d);
        }
        out
    }

    pub fn idle(&self) -> bool {
        self.busy.is_empty() && self.rows_run.is_empty()
    }
}

// ---------------------------------------------------------------------------------------------
// Page state (no egui: unit tested)

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKind {
    Home,
    Details,
    Search,
    /// A person page over a details page (UX-DETAIL-LINKS, `browse_links`). A genre page is a
    /// `Home` entry of the stack with the view state of `NavPage::Genre`.
    Person,
}

impl PageKind {
    fn name(self) -> &'static str {
        match self {
            PageKind::Home => "home",
            PageKind::Details => "details",
            PageKind::Search => "search",
            PageKind::Person => "person",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Load {
    Loading,
    Ready,
    Failed(String),
}

/// Generation groups: a result is kept only when its slot's generation is unchanged. The home
/// slot has one generation per service (`GenKey`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Slot {
    Home = 0,
    Details = 1,
    Episodes = 2,
    Search = 3,
    /// The top bar pages (UX-NAV-BAR): one generation for all of them.
    Nav = 4,
    /// The current episodes of show cards (UX-CARD): one generation per service, new with each
    /// home of the service (the cache goes with it).
    Card = 5,
    /// My list changes (UX-MYLIST): one generation per service, new at a profile switch or a
    /// removed service (a reply for the profile before is dropped).
    List = 6,
    /// The person and genre pages of the links of a details page (UX-DETAIL-LINKS): one
    /// generation for all of them.
    Link = 7,
}

pub struct RowState {
    /// The service the row comes from.
    pub service: ServiceId,
    pub row: Row,
    /// `from` of the next page; None at the end of the row.
    pub next: Option<u32>,
    pub loading: bool,
    pub failed: bool,
    /// Focused column of this row (each row keeps its own).
    pub col: usize,
    /// First visible column: the target of the row's scroll animation (REQ-BRW-013).
    pub left: usize,
    /// When the request of the next page went out (the `loaded ms=` log, REQ-BRW-013).
    pub asked: Option<Instant>,
    /// The view reached the last loaded card before the next page came: `end wait` is logged
    /// once per request (REQ-BRW-013).
    pub end_wait: bool,
    /// The service of each card of a merged row (UX-MERGED-HOME). Empty: all cards come from
    /// `service`.
    pub svc: Vec<ServiceId>,
}

impl RowState {
    /// The service of card `ci`.
    pub fn service_at(&self, ci: usize) -> ServiceId {
        self.svc.get(ci).copied().unwrap_or(self.service)
    }
}

/// One home section: the rows of one service (M1).
pub struct Section {
    pub service: ServiceId,
    pub load: Load,
    pub(crate) since: Instant,
    /// The login of the service expired (M5, REQ-MSV-040). The rows of the section, if any,
    /// come from the catalog cache.
    pub expired: Option<Expired>,
}

/// An expired section: the fetch time of its catalog cache (Unix seconds). None: no cache, or
/// older than 7 days; the section shows only the login prompt and the "重新登入" button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Expired {
    pub fetched: Option<u64>,
}

/// Where the re-login screen came from: what happens when it closes (DEF-RELOGIN-DETAIL).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReloginFrom {
    /// The home: a title of an expired section, the "重新登入" button, or the `L` key.
    Home,
    /// A reply of the details page said "not logged in". Cancel closes the details page; a
    /// good check reads the details page again.
    Details,
    /// A search reply said "not logged in". Cancel leaves the group failed; a good check
    /// searches that service again.
    Search,
    /// The details read of an open card said "not logged in" (DEF-CARD-RELOGIN). Cancel closes
    /// the card; a good check closes it too and it expands again (the failed read is cleared).
    Card,
}

/// The re-login screen (M5, REQ-MSV-041～043).
#[derive(Clone, Debug, PartialEq)]
pub struct Relogin {
    pub service: ServiceId,
    pub from: ReloginFrom,
    /// The title the user picked (None: the "重新登入" button). It plays after the login.
    pub title: Option<TitleRef>,
    /// A check (reload, then home) is running.
    pub checking: bool,
    /// The line under the command.
    pub status: String,
}

/// Status line of the re-login screen while it waits.
pub const RELOGIN_WAIT: &str = "登入後會自動檢查（每 2 秒）。也可以按「重新檢查」。";
pub const RELOGIN_CHECKING: &str = "檢查中…";
/// Search group text after the re-login screen is cancelled (no raw error).
pub const RELOGIN_SEARCH_CANCELLED: &str = "登入已失效，搜尋結果無法顯示";
pub const RELOGIN_STILL: &str = "還沒有登入。請在終端機執行上面的指令，再按「重新檢查」。";

pub struct HomeState {
    /// One per service, in `ServiceId` order (REQ-MSV-002).
    pub sections: Vec<Section>,
    /// The rows of all ready sections, in section order: the rows of a service are together.
    pub rows: Vec<RowState>,
    pub focus: usize,
    /// Page position (REQ-BRW-011): points the page is scrolled down from its top. Change it
    /// with `Model::scroll_to`, which keeps it in range and sets `top`.
    pub scroll: f32,
    /// First row at least partly in view (from `scroll`, set by `Model::scroll_to`).
    pub top: usize,
    /// The user moved the focus (keys, wheel, click). Until then, a section that comes in
    /// later puts the focus back on the first row of the page.
    pub moved: bool,
    /// Height of the page area, the fully visible columns and the height of one row (set by
    /// the renderer; the row height follows the window width, REQ-STY-003).
    pub view_h: f32,
    pub vis_cols: usize,
    pub row_h: f32,
    /// The height of a line of grid cards (UX-NAV-DSN-GRID, `browse_grid`): the card and the
    /// space under it. Set by the renderer, as `row_h`.
    pub grid_h: f32,
    /// Billboard and the focus above the rows (UX-HOME, `browse_home`).
    pub head: Head,
    /// The merged rows of the merged home (UX-MERGED-HOME, `browse_home::MixState`).
    pub mix: crate::browse_home::MixState,
    /// The service switch of a page of 2 services or more (UX-NAV-SVC-SWITCH, `browse_switch`).
    pub switch: Option<crate::browse_switch::Switch>,
}

pub struct DetailsState {
    /// The title of the page (`item` with its service).
    pub key: TitleKey,
    pub item: TitleRef,
    since: Instant,
    pub load: Load,
    pub data: Option<Details>,
    pub seasons: Vec<Season>,
    pub seasons_load: Option<Load>,
    pub season: usize,
    pub episodes: Vec<Episode>,
    pub ep_load: Option<Load>,
    ep_since: Instant,
    pub ep_focus: usize,
    /// The page's scroll position, in episode lines (UX-DETAIL-EPROWS: the whole page scrolls,
    /// `details::PageFit`); the animation goes to it.
    pub ep_top: usize,
    /// The page geometry of the last frame (`draw_details`).
    pub fit: details::PageFit,
    /// The episode of the play button of a show (REQ-UX-011, `Model::settle_pick`).
    pub pick: Option<details::Pick>,
    /// The page may still switch once to the season of the pick (`settle_pick`).
    pub auto_season: bool,
    /// The show's current episode as the page found it (DEF-DSN-EPISODE-ROW): the episode of
    /// `pick` when the pick comes from `Details::current_episode` (`Pick::auto`,
    /// DEF-EPISODE-ROW-STALE), kept when the season changes; none when the details have no
    /// current episode (`settle_pick`). The left column and the progress line use it when the
    /// card cache has none (Disney+ has no `Source::current`). Never logged.
    pub own_current: Option<CurrentEp>,
    /// The page switched to the next season because the current episode, the last one of its
    /// season, is watched (DEF-EPISODE-ROW-STALE): the pick of that season is `Pick::auto`.
    pub auto_next: bool,
    /// The keyboard focus is on the 我的清單 button (`Tab`, UX-MYLIST): `Enter` presses it.
    pub list_focus: bool,
    /// The keyboard focus is on the 提醒我 bell (`Tab`, UX-REMIND): `Enter` presses it.
    pub remind_focus: bool,
    /// The keyboard focus is on the trailer item (`Tab`, UX-TRAILER-BTN): `Enter` plays it.
    pub trailer_focus: bool,
    /// Loaded for a direct play from the home page (DEF-PLAY-OPENS-DETAIL, lead decision 133):
    /// only data, not on the page stack. The play ends back on the home page.
    pub direct: bool,
    /// The "類似影片" section (UX-DETAIL-SIMILAR, `browse_similar`).
    pub similar: crate::browse_similar::Similars,
    /// The `DetailModal` of the title (Netflix, DEF-TRAILER-NOID), kept for the later readers
    /// (UX-DETAIL-COLLECTION part 2, lead decision 139). None: not there yet, failed, or none.
    pub modal: Option<crate::catalog::DetailModal>,
    /// The items of the "預告及更多資訊" section (UX-TRAILER-BTN, UX-TRAILER-LIST, REQ-UX-072;
    /// DEF-TRAILER-NOID lead decision 138, 141): `DetailModal::trailers`, else the one
    /// `promoVideo.id` item (`detail_more_done`). Here, next to `modal`, not in the details: a
    /// new read of the details (after a play) does not clear it, and the `DetailModal` is not
    /// sent again (review B1). Empty: not there yet, failed, or no trailer (no section). Never
    /// logged.
    pub trailers: Vec<crate::catalog::Trailer>,
    /// The current item of `trailers` (UX-TRAILER-LIST): the one with the keyboard focus or
    /// played last; the focus comes back to it after the play.
    pub trailer_at: usize,
    /// The keyboard focus is on 更多 of the right column (`Tab`, REQ-UX-080): `Enter` presses it.
    pub more_focus: bool,
    /// The keyboard focus is on the season drop-down list (`Tab`, REQ-UX-085 (4)): `Enter` opens
    /// it, `←` `→` switch the season.
    pub season_focus: bool,
    /// The season list is open (REQ-UX-085 (4)), with its highlighted season: `↑` `↓` move it,
    /// `Enter` takes it, `Esc` closes the list only.
    pub season_menu: Option<usize>,
    /// The keyboard focus is on card `.1` of a card section (`Tab`, REQ-UX-085 (1)-(3)): the
    /// arrows move in its grid, `Enter` opens or plays it.
    pub card_focus: Option<(details::Cards, usize)>,
    /// The keyboard focus is on link `.0` of the names of the page (`Tab`, UX-DETAIL-LINKS,
    /// REQ-UX-087 (5)): `Enter` opens its page. The index is that of `details::page_links`.
    pub link_focus: Option<usize>,
    /// Top and bottom of each link of the last drawn frame, from the content top, in the order
    /// of `details::page_links` (`PageFit::more` for a link). A link that is not shown (cut by
    /// the row limit of the right column) has `(0, 0)`.
    pub link_rects: Vec<(f32, f32)>,
}

impl DetailsState {
    /// Start position of the movie (REQ-BRW-023): the details bookmark, else the bookmark of the
    /// opened item ("continue watching"); 0 when watched (`playreport::start_position_s`).
    pub fn movie_start_s(&self) -> u32 {
        let data = self.data.as_ref();
        let bookmark = data.and_then(|x| x.bookmark_s).or(self.item.bookmark_s);
        let runtime = data.and_then(|x| x.runtime_s).or(self.item.runtime_s);
        playreport::start_position_s(bookmark, data.and_then(|x| x.credits_offset_s), runtime)
    }

    /// The keyboard focus is on the button row (play or 我的清單) and its episode line: on none
    /// of the other parts of the page.
    pub fn row_focus(&self) -> bool {
        !self.trailer_focus && !self.more_focus && !self.season_focus && self.card_focus.is_none() && self.link_focus.is_none()
    }

    /// Scroll the page the least so the focused episode is wholly visible.
    pub fn show_focus(&mut self) {
        self.ep_top = self.fit.line_for_row(self.ep_focus, self.ep_top, self.episodes.len());
    }
}

/// The search results of one service (M2, REQ-MSV-012).
pub struct SearchGroup {
    pub service: ServiceId,
    pub load: Load,
    pub results: Vec<TitleRef>,
    since: Instant,
}

pub struct SearchState {
    pub text: String,
    last_edit: Option<Instant>,
    /// Term of the last search sent (to every service).
    pub sent: Option<String>,
    /// One group per service in `ServiceId` order (the order of the home sections), from the
    /// first search sent on; empty before.
    pub groups: Vec<SearchGroup>,
    /// None: the text field has the focus. Else result `.1` of group `.0`.
    pub focus: Option<(usize, usize)>,
    /// First visible line (`search_lines`).
    pub top: usize,
    pub cols: usize,
    /// The results are one merged list (UX-MERGED-LIST, REQ-MSV-074): merged mode and 2
    /// services or more. Set by `Model::search_sync`.
    pub merged: bool,
    /// The filter of the merged list (a copy of `Model::list_filter`).
    pub filter: crate::merge::ListFilter,
    /// The cards of the merged list before the filter, in the order shown: service and title id.
    order: Vec<(ServiceId, String)>,
    /// When the merged list first had a card. Within `MIX_GRACE` a service that comes later is
    /// interleaved as if both came together; after it the shown cards stay in place.
    since: Option<Instant>,
    /// The keyboard focus is on this item of the filter (between the text field and the results).
    pub filter_focus: Option<crate::merge::ListFilter>,
    /// The last `merged list` line (a line only when it changes).
    last_log: Option<(crate::merge::ListFilter, usize)>,
}

/// A group of the search results as drawn: one service (split), or the merged list.
pub struct Shown<'a> {
    /// The title of the group. None: the merged list, and the notes of its failed services.
    pub title: Option<ServiceId>,
    /// The service of a note (a failed search); the first service of the merged list.
    pub service: ServiceId,
    pub load: Load,
    /// The cards, each with its service.
    pub results: Vec<(ServiceId, &'a TitleRef)>,
}

impl SearchState {
    fn new() -> SearchState {
        SearchState { text: String::new(), last_edit: None, sent: None, groups: Vec::new(), focus: None, top: 0, cols: 5, merged: false, filter: Default::default(), order: Vec::new(), since: None, filter_focus: None, last_log: None }
    }

    /// The groups as drawn. Split: one for each service. Merged: a note for each service of the
    /// filter whose search failed (REQ-MSV-011), then the one list of the cards.
    pub fn shown(&self) -> Vec<Shown<'_>> {
        if !self.merged {
            return self.groups.iter().map(|g| Shown { title: Some(g.service), service: g.service, load: g.load.clone(), results: g.results.iter().map(|t| (g.service, t)).collect() }).collect();
        }
        let allowed: Vec<&SearchGroup> = self.groups.iter().filter(|g| self.filter.allows(g.service)).collect();
        let mut out: Vec<Shown> = allowed.iter().filter(|g| matches!(g.load, Load::Failed(_))).map(|g| Shown { title: None, service: g.service, load: g.load.clone(), results: Vec::new() }).collect();
        let cards: Vec<(ServiceId, &TitleRef)> = self
            .order
            .iter()
            .filter(|(s, _)| self.filter.allows(*s))
            .filter_map(|(s, id)| Some((*s, self.groups.iter().find(|g| g.service == *s)?.results.iter().find(|t| t.id == *id)?)))
            .collect();
        let loading = allowed.iter().any(|g| g.load == Load::Loading);
        let failed = allowed.iter().any(|g| matches!(g.load, Load::Failed(_)));
        if !cards.is_empty() || loading || !failed {
            let load = if cards.is_empty() && loading { Load::Loading } else { Load::Ready };
            out.push(Shown { title: None, service: allowed.first().map_or(ServiceId::Netflix, |g| g.service), load, results: cards });
        }
        out
    }

    /// The filter is drawn: merged results.
    pub fn filter_shown(&self) -> bool {
        self.merged
    }

    /// Result `i` of group `g` (as drawn) with its service.
    pub fn result(&self, (g, i): (usize, usize)) -> Option<(ServiceId, TitleRef)> {
        let shown = self.shown();
        let (service, t) = shown.get(g)?.results.get(i)?;
        Some((*service, (*t).clone()))
    }
}

/// Generation key: the slot, and the service for the home slot.
type GenKey = (Slot, Option<ServiceId>);

pub struct Model {
    pub(crate) t0: Instant,
    pub stack: Vec<PageKind>,
    pub home: HomeState,
    pub details: Option<DetailsState>,
    pub search: SearchState,
    gens: HashMap<GenKey, u64>,
    next_gen: u64,
    /// Jobs to send (drained by the app into the `Loader`).
    pub out: Vec<(Job, u64)>,
    /// The `request` lines in `logs` whose row job has not gone to the `Loader` yet: the
    /// line, and the row (`row_submitted`).
    req_lines: Vec<(usize, RowKey)>,
    /// The browse view is not shown (play starts or runs): no waiting row job is needed
    /// (`drop_stale_rows`). Set by the app.
    pub away: bool,
    /// Log lines not yet printed.
    pub logs: Vec<String>,
    /// `NFVIEW_UI_LAYOUT=1`: the lines for the layout tests (`[disney] grid set`, REQ-UX-090).
    pub ui_layout: bool,
    /// Playback asked for (B3-PLAY), taken by the app.
    pub play: Option<PlayReq>,
    /// Message at the bottom of the page (a failed playback start), and when it was set.
    pub notice: Option<(String, Instant)>,
    /// The only service this run may play (`playguard::from_env`, DEF-LEASE-SVC-GUARD); `None`: all.
    pub play_only: Option<String>,
    /// An episode of another season (UX-NEXT: episode 0 of the next season; UX-DETAILS: the pick
    /// of the play button): play episode `.1` of season index `.0` of the details page once its
    /// episodes are loaded, with the `Episodes::unattended` count `.2`.
    pub play_first: Option<(usize, usize, u32)>,
    /// The episodes of the next season (`play_first`) did not load: the error, for the
    /// transition screen (REQ-UX-035). Taken by the app.
    pub next_failed: Option<String>,
    /// `Episodes::unattended` of `play` (REQ-UX-033): set only by `play_next`; every other play
    /// request (`request_play` from the page) sets 0. Taken with `play`.
    pub play_unattended: u32,
    /// The re-login screen, when open (M5).
    pub relogin: Option<Relogin>,
    /// Services whose expired-login bar the user closed with 「稍後」: no bar for them until the
    /// next start (REQ-MSV-085).
    pub bar_later: Vec<ServiceId>,
    /// Play this title once its details page is ready (after a re-login, REQ-MSV-043).
    pub play_when_ready: Option<TitleKey>,
    /// Services whose profile flow must run again after a re-login (DEF-DSN-NOPLAYBACK): the new
    /// login may be of another profile than the chosen one. Taken by the app (`take_reprofile`).
    reprofile: Vec<ServiceId>,
    /// The open card closes (DEF-CARD-RELOGIN: its re-login screen ended). Taken by the app.
    card_close: bool,
    /// The card that is open now (set by `want_card_details`, kept by the app every frame): a
    /// details reply of another card does not open the re-login screen (DEF-CARD-RELOGIN-LATE).
    pub card_open: Option<TitleKey>,
    /// Services whose profile flow runs again (the app set it): the title picked at the re-login
    /// screen waits for the flow (`play_if_waiting`, `profile_settled`).
    profile_wait: Vec<ServiceId>,
    /// Services added back (M6) whose first home has not come yet: an expired one opens the
    /// re-login screen (REQ-MSV-052).
    pub thumbs: home::Thumbs,
    added: Vec<ServiceId>,
    /// The top bar pages (UX-NAV-BAR, `browse_nav`).
    pub nav: NavState,
    /// Merged or split display (UX-MERGED-MODE). A new model is split (the page before this
    /// feature); the app sets the saved choice at the start.
    pub view_mode: crate::browse_settings::ViewMode,
    /// The filter of the merged lists of 我的清單 and the search results (UX-MERGED-LIST). Kept
    /// for the run; not written to `settings.json`.
    pub list_filter: crate::merge::ListFilter,
    /// The current episode of show cards (UX-CARD, lead decision 112), by title, until the home
    /// of the service loads again. Shared by the open cards and the "continue watching" row.
    pub cur: HashMap<TitleKey, Cur>,
    /// The details of open cards (DEF-HOVERCARD-META, lead decision 154): read once per title
    /// when its card starts to open, kept until the home of the service loads again.
    pub card_meta: HashMap<TitleKey, Meta>,
    /// My list (UX-MYLIST, `browse_home`): the services that have one, the changes in flight.
    pub lists: Lists,
    /// The 提醒我 bell state (UX-REMIND, `browse_remind`).
    pub reminders: crate::browse_remind::Reminders,
    /// The details pages under the shown one, oldest first (UX-DETAIL-SIMILAR: a "類似影片" card
    /// opens its details page over the one it is on). One per `PageKind::Details` of `stack`
    /// below the top; `back` brings the last one back.
    pub details_prev: Vec<DetailsState>,
    /// The open and close transition of the details page (UX-DETAIL-ANIM).
    pub anim: crate::browse_anim::Anim,
    /// The person and genre pages opened from details pages (UX-DETAIL-LINKS, `browse_links`).
    pub links: crate::browse_links::Links,
    /// The notification bell and its list (UX-NOTIFY).
    pub notify: crate::browse_notify::Notify,
    /// The services whose login expired (REQ-MSV-040): at the start, or when a request after
    /// the start said "not logged in". Their sections, in every tab, show the "登入已失效" bar.
    /// Cleared when the home of the service comes again.
    pub lost: std::collections::BTreeSet<ServiceId>,
    /// Services that were logged in again in this reply (`after_relogin` runs after it).
    relogged: Vec<ServiceId>,
}

/// The current episode of a show card (`Model::cur`).
#[derive(Clone, Debug, PartialEq)]
pub enum Cur {
    /// Asked for (`Job::Current`).
    Pending,
    /// None: the show has none.
    Ready(Option<CurrentEp>),
    /// The request failed: the card shows no progress and no episode (not asked again until the
    /// home loads again).
    Failed,
}

/// The details of an open card (`Model::card_meta`).
#[derive(Clone, Debug, PartialEq)]
pub enum Meta {
    /// Asked for (`Job::CardDetails`).
    Pending,
    Ready(home::CardMeta),
    /// The request failed: the card keeps its kind and length text (not asked again until the
    /// home loads again).
    Failed,
}

/// The "continue watching" row (`Row::context`).
pub const CONTINUE: &str = "continueWatching";

/// A title to play from the details page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayReq {
    /// What to play: the movie, or the episode.
    pub id: TitleKey,
    /// The title of the details page (the show of an episode).
    pub title: TitleKey,
    /// `id` is the trailer of `title` (UX-TRAILER-BTN): opened with `Service::trailer`, no
    /// progress reports, the player closes at the end.
    pub trailer: bool,
}

impl PlayReq {
    /// The id in the `[browse]` play lines: `trailer` for a trailer (REQ-UX-072: the log has
    /// no trailer id), else `id`.
    pub fn log_id(&self) -> &str {
        if self.trailer { "trailer" } else { &self.id.id }
    }
}

/// Fraction watched of a "continue watching" item, when both times are known.
pub fn progress(t: &TitleRef) -> Option<f32> {
    watched(t.bookmark_s, t.runtime_s).map(|w| w.0)
}

/// Fraction watched, watched seconds and total seconds, when both times are known.
pub fn watched(bookmark_s: Option<u32>, runtime_s: Option<u32>) -> Option<(f32, u32, u32)> {
    match (bookmark_s, runtime_s) {
        (Some(b), Some(r)) if r > 0 => Some(((b as f32 / r as f32).clamp(0.0, 1.0), b.min(r), r)),
        _ => None,
    }
}

fn ms(d: Duration) -> u128 {
    d.as_millis()
}

impl Model {
    /// The home page with one section per service of `services` (any order, at least one).
    pub fn new(services: &[ServiceId], now: Instant) -> Model {
        Self::held(services, &[], now)
    }

    /// As `new`, but the sections of `held` load only at `load_service` (P2: after the profile
    /// of the service is set). They show "載入中…" until then.
    pub fn held(services: &[ServiceId], held: &[ServiceId], now: Instant) -> Model {
        let mut list = services.to_vec();
        list.sort();
        list.dedup();
        let sections = list.iter().map(|&service| Section { service, load: Load::Loading, since: now, expired: None }).collect();
        let mut m = Model {
            t0: now,
            stack: vec![PageKind::Home],
            home: HomeState { sections, rows: Vec::new(), focus: 0, scroll: 0.0, top: 0, moved: false, view_h: VIEW_H, vis_cols: 5, row_h: ROW_H, grid_h: GRID_H, head: Head::default(), switch: None, mix: Default::default() },
            details: None,
            search: SearchState::new(),
            gens: HashMap::new(),
            next_gen: 0,
            out: Vec::new(),
            req_lines: Vec::new(),
            away: false,
            logs: Vec::new(),
            ui_layout: std::env::var("NFVIEW_UI_LAYOUT").is_ok_and(|v| v == "1"),
            play: None,
            notice: None,
            thumbs: home::Thumbs::default(),
            play_only: crate::playguard::from_env(),
            play_first: None,
            next_failed: None,
            play_unattended: 0,
            relogin: None,
            bar_later: Vec::new(),
            play_when_ready: None,
            reprofile: Vec::new(),
            card_close: false,
            card_open: None,
            profile_wait: Vec::new(),
            added: Vec::new(),
            nav: NavState::default(),
            view_mode: crate::browse_settings::ViewMode::Split,
            list_filter: Default::default(),
            cur: HashMap::new(),
            card_meta: HashMap::new(),
            lists: Lists::default(),
            reminders: Default::default(),
            details_prev: Vec::new(),
            anim: Default::default(),
            links: Default::default(),
            notify: Default::default(),
            lost: Default::default(),
            relogged: Vec::new(),
        };
        // Held services have no profile yet: no page of theirs opens before `load_service`.
        m.nav.held = held.iter().copied().filter(|s| list.contains(s)).collect();
        for s in list.into_iter().filter(|s| !held.contains(s)) {
            m.send(Job::Home(s), true);
        }
        m
    }

    /// The open card closes (its re-login screen ended).
    pub fn take_card_close(&mut self) -> bool {
        std::mem::take(&mut self.card_close)
    }

    /// The services whose profile flow must run again (after a re-login).
    pub fn take_reprofile(&mut self) -> Vec<ServiceId> {
        std::mem::take(&mut self.reprofile)
    }

    /// The profile flow of `service` runs again: a title picked at the re-login screen plays
    /// after `profile_settled`.
    pub fn profile_wait(&mut self, service: ServiceId) {
        if !self.profile_wait.contains(&service) {
            self.profile_wait.push(service);
        }
    }

    /// The profile flow of `service` is over (its home loads again).
    pub fn profile_settled(&mut self, service: ServiceId) {
        self.profile_wait.retain(|s| *s != service);
    }

    /// Load the home section of `service` (a held one, or again after a profile switch).
    /// The top bar pages opened before are dropped (UX-NAV-BAR, REQ-PRF-013): they load again,
    /// with this profile, at their next visit. The section is the one of the home.
    pub fn load_service(&mut self, service: ServiceId, now: Instant) {
        self.nav.held.retain(|s| *s != service);
        if self.nav.tab.is_some() || self.nav.has_pages() {
            self.nav_reset(now);
        }
        let found = self.with_tab(None, |m| {
            let Some(sec) = m.section_mut(service) else { return false };
            sec.load = Load::Loading;
            sec.since = now;
            true
        });
        if found == Some(true) {
            self.send(Job::Home(service), true);
        }
    }

    /// The profile of `service` changed (P2, REQ-PRF-013, REQ-PRF-032): the browse cache of the
    /// service goes. Its rows are dropped and its home and search generations change, so a
    /// reply sent for the profile before is dropped (`apply`). Its home loads again, and a search
    /// that was sent goes again to this service only. Other services keep their sections and
    /// search groups.
    pub fn profile_changed(&mut self, service: ServiceId, now: Instant) {
        self.nav_reset(now);
        if self.section_mut(service).is_none() {
            return;
        }
        self.drop_rows(service);
        if self.details.as_ref().is_some_and(|d| d.key.service == service) {
            self.bump(Slot::Details);
            self.bump(Slot::Episodes);
        }
        self.bump_key((Slot::Search, Some(service)));
        self.drop_list_replies(service);
        self.log(now, format!("section={} profile changed: reload", service.name()));
        self.load_service(service, now);
        if let Some(term) = self.search.sent.clone()
            && let Some(g) = self.search.groups.iter_mut().find(|g| g.service == service)
        {
            g.results.clear();
            g.load = Load::Loading;
            g.since = now;
            self.search.focus = None;
            self.send(Job::Search { service, term }, true);
        }
    }

    /// Drop the rows of `service`. The focus and the first visible row stay on the same rows
    /// of the other services.
    fn drop_rows(&mut self, service: ServiceId) {
        let range = self.rows_of(service);
        let (s, e) = (range.start, range.end);
        let anchor = self.anchor();
        self.home.rows.drain(s..e);
        self.home.head.billboards.remove(&service);
        let shift = |i: usize| if i >= e { i - (e - s) } else { i.min(s) };
        let last = self.home.rows.len().saturating_sub(1);
        self.home.focus = shift(self.home.focus).min(last);
        self.restore(anchor.map(|(r, off)| (shift(r).min(last), off)));
    }

    /// `service` was removed (M6, REQ-MSV-050): its section, rows and search group go. Its home,
    /// row and search generations change, so a reply that comes later is dropped (`apply`). A
    /// details page of the service goes too (its replies are dropped the same way).
    pub fn remove_service(&mut self, service: ServiceId, now: Instant) {
        self.nav_reset(now);
        self.unmix();
        let Some(i) = self.home.sections.iter().position(|s| s.service == service) else { return };
        self.drop_rows(service);
        self.home.sections.remove(i);
        self.bump_key((Slot::Home, Some(service)));
        self.bump_key((Slot::Search, Some(service)));
        self.drop_list_replies(service);
        if self.search.groups.iter().any(|g| g.service == service) {
            self.search.groups.retain(|g| g.service != service);
            self.search.focus = None;
            self.search.top = 0;
        }
        if self.details.as_ref().is_some_and(|d| d.key.service == service) {
            self.bump(Slot::Details);
            self.bump(Slot::Episodes);
            self.details = None;
            self.details_prev.clear();
            self.stack.retain(|p| *p != PageKind::Details);
        }
        self.added.retain(|s| *s != service);
        if self.play_when_ready.as_ref().is_some_and(|k| k.service == service) {
            self.play_when_ready = None;
        }
        // Its re-login screen closes (the app stops the login file check with it).
        if self.relogin.as_ref().is_some_and(|r| r.service == service) {
            self.relogin = None;
            self.log(now, format!("relogin closed service={}: removed", service.name()));
        }
        self.log(now, format!("section={} removed", service.name()));
    }

    /// `service` was added back (M6, REQ-MSV-052): its section is back at its place, "載入中…"
    /// until `load_service` (after its profile is set, as at start). A search that was sent
    /// goes to it too.
    pub fn add_service(&mut self, service: ServiceId, now: Instant) {
        self.nav_reset(now);
        if self.section_mut(service).is_some() {
            return;
        }
        let i = self.home.sections.partition_point(|s| s.service < service);
        self.home.sections.insert(i, Section { service, load: Load::Loading, since: now, expired: None });
        self.added.push(service);
        // Its profile is set at `load_service` (as at start): no page of it opens before.
        if !self.nav.held.contains(&service) {
            self.nav.held.push(service);
        }
        self.log(now, format!("section={} added", service.name()));
        if let Some(term) = self.search.sent.clone() {
            let g = self.search.groups.partition_point(|g| g.service < service);
            self.search.groups.insert(g, SearchGroup { service, load: Load::Loading, results: Vec::new(), since: now });
            self.search.focus = None;
            self.send(Job::Search { service, term }, true);
        }
    }

    pub fn page(&self) -> PageKind {
        *self.stack.last().unwrap_or(&PageKind::Home)
    }

    pub(crate) fn log(&mut self, now: Instant, msg: impl AsRef<str>) {
        self.logs.push(format!("[browse] t={:.3} {}", now.saturating_duration_since(self.t0).as_secs_f64(), msg.as_ref()));
    }

    fn gen_key(job: &Job) -> GenKey {
        match job.slot() {
            s @ (Slot::Home | Slot::Search | Slot::Card | Slot::List) => (s, Some(job.service())),
            s => (s, None),
        }
    }

    /// The services of the window, in `ServiceId` order.
    fn services(&self) -> Vec<ServiceId> {
        self.home_services()
    }

    /// Drop every top bar page reply in flight (`nav_reset`).
    pub(crate) fn drop_page_replies(&mut self) {
        self.bump(Slot::Nav);
    }

    /// Drop the my list replies of `service` in flight (UX-MYLIST): its buttons take a press again.
    fn drop_list_replies(&mut self, service: ServiceId) {
        self.bump_key((Slot::List, Some(service)));
        self.lists.busy.retain(|k, _| k.service != service);
        self.thumbs.busy.retain(|k, _| k.service != service);
        self.drop_reminders(service);
    }

    /// Drop every search reply in flight (search has one generation per service).
    fn bump_search(&mut self) {
        for s in self.services() {
            self.bump_key((Slot::Search, Some(s)));
        }
    }

    fn generation(&self, k: GenKey) -> u64 {
        self.gens.get(&k).copied().unwrap_or(0)
    }

    fn bump_key(&mut self, k: GenKey) {
        self.next_gen += 1;
        self.gens.insert(k, self.next_gen);
    }

    /// A new generation of a slot that has one for all services.
    pub(crate) fn bump(&mut self, slot: Slot) {
        self.bump_key((slot, None));
    }

    /// Queue `job` with its slot's generation, after a new generation when `fresh`.
    pub(crate) fn send(&mut self, job: Job, fresh: bool) {
        let k = Self::gen_key(&job);
        if fresh {
            self.bump_key(k);
        }
        self.out.push((job, self.generation(k)));
    }

    // ---- results ----

    pub fn apply(&mut self, d: Done, now: Instant) {
        let k = Self::gen_key(&d.job);
        let (slot, cur) = (k.0, self.generation(k));
        if d.pgen != cur {
            self.log(now, format!("drop stale {slot:?} pgen={} now={cur}", d.pgen));
            self.billboard_play_check(now);
            return;
        }
        // Replies for the home or a page go to the state of their tab, shown or not (UX-NAV-BAR).
        match d.job.tab() {
            Some(tab) if tab != self.nav.tab => {
                if self.with_tab(tab, |m| m.dispatch_page(d, now)).is_none() {
                    self.log(now, "drop reply of a page not loaded");
                }
            }
            _ => self.dispatch_page(d, now),
        }
        self.sync_expired();
        self.after_relogin(now);
        self.billboard_play_check(now);
        self.sync_mix();
    }

    pub(crate) fn dispatch(&mut self, d: Done, now: Instant) {
        // A reply that changes rows works on the rows as the services gave them; the merged
        // rows come back after it (`sync_mix`, UX-MERGED-HOME).
        if matches!(d.job, Job::Home(_) | Job::Relogin(_) | Job::Row { .. } | Job::Page { .. } | Job::PageRow { .. } | Job::PageUpdate { .. } | Job::List { .. }) {
            self.unmix();
        }
        match (d.job, d.reply) {
            (Job::Home(service), Reply::Home(r)) => self.home_done(service, r, now),
            (Job::Home(service), Reply::Expired(c)) => self.expired_done(service, c, now),
            (Job::Relogin(service), Reply::Home(r)) => self.relogin_done(service, r, now),
            (Job::Row { service, index, from, .. }, Reply::Row(r)) => self.row_done(service, index, from, r, now),
            (Job::Details(_), Reply::Details(r)) => self.details_done(r, now),
            (Job::Seasons(_), Reply::Seasons(r)) => self.seasons_done(r, now),
            (Job::Thumb { service, item, up }, Reply::Thumb(r)) => self.thumb_done(service, item, up, r, now),
            (Job::Episodes { season, from }, Reply::Episodes(r)) => self.episodes_done(season, from, r, now),
            (Job::Search { service, term }, Reply::Search(r)) => self.search_done(service, term, r, now),
            (Job::Page { service, kind }, Reply::Page(r)) => self.page_done(service, kind, r, now),
            (Job::Page { service, kind }, Reply::PageFeed(r)) => self.feed_done(service, kind, r, now),
            (Job::Page { service, kind }, Reply::PageGrid(r)) => self.grid_done(service, kind, r, now),
            (Job::GridSet { service, kind, tab, after, .. }, Reply::GridSet(r)) => self.grid_set_done(service, kind, tab, after.is_some(), r, now),
            (Job::PageMore { service, kind, more }, Reply::Genre(r)) => self.feed_more_done(service, kind, &more, r, now),
            (Job::PageRow { service, index, from, .. }, Reply::Row(r)) => self.row_done(service, index, from, r, now),
            (Job::Current { service, ids }, Reply::Current(r)) => self.current_done(service, ids, r, now),
            (Job::CardDetails(k), Reply::Card(r)) => self.card_details_done(k, r, now),
            (Job::Person { service, id, serial }, Reply::Person(r)) => self.person_done(service, id, serial, r, now),
            (Job::Genre { service, id, serial }, Reply::Genre(r)) => self.genre_done(service, id, serial, r, now),
            (Job::GenreMore { service, serial, .. }, Reply::Genre(r)) => self.genre_more_done(service, serial, r, now),
            (Job::PageUpdate { service, event }, Reply::PageUpdate(r)) => self.page_update_done(service, event, r, now),
            (Job::List { service, item, add }, Reply::List(r)) => self.list_done(service, item, add, r, now),
            (Job::Remind { service, item, add }, Reply::Remind(r)) => self.remind_done(service, item, add, r, now),
            (Job::Similars(k), Reply::Similars(r)) => {
                let mut r = r.map(|b| *b);
                self.collection_done(&k, &mut r, now);
                self.detail_more_done(k, r, now)
            }
            (j, r) => self.log(now, format!("reply does not match its job: {j:?} {r:?}")),
        }
    }

    /// The rows of `service` in `home.rows` (an empty range at its place when it has none).
    pub fn rows_of(&self, service: ServiceId) -> std::ops::Range<usize> {
        let r = &self.home.rows;
        r.partition_point(|x| x.service < service)..r.partition_point(|x| x.service <= service)
    }

    /// Replace the rows of `service` with the rows of `home`, ordered by rank (review N4). The
    /// focus and the first visible row stay on the same rows of the other services. `index`:
    /// a row of `home` (as given); returns its place among the new rows of the service.
    pub(crate) fn set_rows(&mut self, service: ServiceId, home: Home, index: Option<usize>) -> Option<usize> {
        let mut rows: Vec<(usize, Row)> = home.rows.into_iter().enumerate().collect();
        rows.sort_by_key(|(_, r)| r.rank);
        let index = index.and_then(|i| rows.iter().position(|(j, _)| *j == i));
        let new: Vec<RowState> = rows
            .into_iter()
            .map(|(_, row)| {
                let n = row.items.len();
                RowState { service, next: (n < row.length).then_some(n as u32), row, loading: false, failed: false, col: 0, left: 0, asked: None, end_wait: false, svc: Vec::new() }
            })
            .collect();
        let n = new.len();
        let range = self.rows_of(service);
        let (s, e) = (range.start, range.end);
        let anchor = self.anchor();
        self.home.rows.splice(s..e, new);
        let shift = |i: usize| if i >= e { i - (e - s) + n } else { i };
        self.home.focus = shift(self.home.focus);
        self.restore(anchor.map(|(r, off)| (shift(r), off)));
        index
    }

    fn section_mut(&mut self, service: ServiceId) -> Option<&mut Section> {
        self.home.sections.iter_mut().find(|s| s.service == service)
    }

    fn home_done(&mut self, service: ServiceId, r: Res<Home>, now: Instant) {
        let Some(since) = self.section_mut(service).map(|s| s.since) else { return };
        self.added.retain(|s| *s != service);
        match r {
            Ok(mut h) => {
                self.lost.remove(&service);
                let was_empty = self.home.rows.is_empty();
                let focus = self.home.focus;
                self.set_billboard(service, h.billboard.take(), now);
                self.set_rows(service, h, None);
                self.home_current(service, now);
                if let Some(sec) = self.section_mut(service) {
                    sec.load = Load::Ready;
                    sec.expired = None;
                }
                if was_empty || !self.home.moved {
                    self.home.focus = 0;
                    self.scroll_to(0.0);
                }
                let range = self.rows_of(service);
                let n = range.len();
                let per = self.home.rows[range.clone()].iter().map(|r| r.row.items.len()).min().unwrap_or(0);
                self.log(now, format!("section={} ready title={} rows={n}", service.name(), service.label()));
                self.log(now, format!("page=home ready ms={} rows={n} min_items={per}", ms(now - since)));
                if let Some((ri, cw)) = self.home.rows.iter().enumerate().skip(range.start).take(n).find(|(_, r)| r.row.context == "continueWatching") {
                    let lines: Vec<String> = cw
                        .row
                        .items
                        .iter()
                        .take(5)
                        .enumerate()
                        .map(|(i, t)| format!("progress row={ri} col={i} id={} pct={}", t.id, progress(t).map_or("-".into(), |p| format!("{:.1}", p * 100.0))))
                        .collect();
                    for l in lines {
                        self.log(now, l);
                    }
                }
                if was_empty || self.home.focus != focus {
                    self.log_focus(now);
                }
            }
            Err(e) => {
                if let Some(sec) = self.section_mut(service) {
                    sec.load = Load::Failed(e.to_string());
                }
                self.log(now, format!("section={} failed title={}", service.name(), service.label()));
                self.log(now, format!("error page=home retry ({e})"));
            }
        }
    }

    // ---- page events (REQ-UX-089) ----

    /// Run page event `event` of `service`'s home: one request. The timeout logs its line now
    /// (`[<service>] page refresh event=timeout`); the exit-player line has the result, so it
    /// comes with the reply (`page_update_done`). No row name in either.
    pub fn page_event(&mut self, service: ServiceId, event: PageEvent) {
        if event == PageEvent::Timeout {
            self.logs.push(format!("[{}] page refresh event={}", service.name(), event.name()));
        }
        self.send(Job::PageUpdate { service, event }, false);
    }

    fn page_update_done(&mut self, service: ServiceId, event: PageEvent, r: Res<PageUpdate>, now: Instant) {
        if self.section_mut(service).is_none() {
            return;
        }
        let result = match &r {
            Ok(PageUpdate::Unchanged) => "unchanged",
            Ok(_) => "modified",
            Err(_) => "error",
        };
        if event == PageEvent::ExitPlayer {
            let kind = match &r {
                Err(CatalogError::PageUpdate(k)) => format!(" kind={k}"),
                Err(CatalogError::Network) => " kind=network".to_string(),
                Err(_) => " kind=other".to_string(),
                Ok(_) => String::new(),
            };
            self.logs.push(format!("[{}] page update event={} result={result}{kind}", service.name(), event.name()));
        }
        match r {
            Ok(PageUpdate::Modified(h)) => self.rows_modified(service, h, now),
            Ok(PageUpdate::Reloaded(h)) => self.rows_reloaded(service, h, now),
            Err(CatalogError::NotLoggedIn(_)) => self.mark_expired(service, "update", now),
            Ok(PageUpdate::Unchanged) | Err(_) => {}
        }
    }

    /// Back from a play: the progress the player knows (`pos_s`, the stop position; `ended`: the
    /// play reached its end) goes into the home at once (REQ-UX-089 (7), lead decision 168 item 2).
    /// Netflix only. The title's cards in all rows get the progress, a show's card the episode
    /// that played (`cur`). The title moves to the first place of the "continue watching" row, or
    /// is inserted there; no such row: none is added. Watched (`start_position_s` 0, or ended):
    /// the bar is full. The card of a row keeps its place under the focus as in `rows_modified`.
    /// Data of the service that comes later (`UpdatePage` rows, a page read again) replaces it.
    /// Returns whether the home changed.
    pub fn local_progress(&mut self, req: &PlayReq, pos_s: u32, ended: bool) -> bool {
        let service = req.title.service;
        if service != ServiceId::Netflix {
            return false;
        }
        // Stopped within the first second: no progress to show (0 would read as watched).
        if pos_s == 0 && !ended {
            return false;
        }
        // The rows as Netflix gave them; the merged rows come back sorted again (REQ-MSV-071).
        self.unmix();
        self.home.mix.resort = true;
        let tid = req.title.id.clone();
        let episode = (req.id != req.title).then(|| self.details.as_ref().and_then(|d| d.episodes.iter().find(|e| key(d.key.service, &e.id) == req.id).cloned())).flatten();
        let home_item = self.home.rows.iter().filter(|r| r.service == service).flat_map(|r| &r.row.items).find(|t| t.id == tid).cloned();
        let item = home_item.or_else(|| self.details.as_ref().map(|d| d.item.clone()).filter(|i| i.id == tid));
        let Some(item) = item else { return false };
        let runtime = match (&episode, req.id != req.title) {
            (Some(e), _) => e.runtime_s,
            (None, true) => None,
            (None, false) => item.runtime_s,
        };
        let start = playreport::start_position_s(Some(pos_s), None, runtime);
        let done = ended || start == 0;
        let bookmark = if done { runtime.or(Some(pos_s)) } else { Some(start) };
        let range = self.rows_of(service);
        let apply = |t: &mut TitleRef| {
            t.bookmark_s = bookmark;
            if runtime.is_some() {
                t.runtime_s = runtime;
            }
        };
        for ri in range.clone() {
            self.home.rows[ri].row.items.iter_mut().filter(|t| t.id == tid).for_each(apply);
        }
        if let Some(e) = &episode {
            self.cur.insert(key(service, &tid), Cur::Ready(Some(CurrentEp { id: e.id.clone(), season: Some(e.season), number: Some(e.number), title: e.title.clone(), runtime_s: e.runtime_s, bookmark_s: bookmark })));
        }
        let mut row = "none";
        if let Some(cw) = range.clone().find(|&ri| self.home.rows[ri].row.context == CONTINUE) {
            let rs = &mut self.home.rows[cw];
            // The row keeps its column on the same card.
            let kept = rs.row.items.get(rs.col).map(|t| t.id.clone());
            let mut moved = match rs.row.items.iter().position(|t| t.id == tid) {
                Some(i) => {
                    row = "moved";
                    rs.row.items.remove(i)
                }
                None => {
                    row = "inserted";
                    rs.row.length += 1;
                    item
                }
            };
            apply(&mut moved);
            rs.row.items.insert(0, moved);
            rs.next = (rs.row.items.len() < rs.row.length).then_some(rs.row.items.len() as u32);
            if let Some(id) = kept {
                match rs.row.items.iter().position(|t| t.id == id) {
                    Some(c) => (rs.col, rs.left) = (c, rs.left.min(c)),
                    None => (rs.col, rs.left) = (0, 0),
                }
            }
        }
        self.logs.push(format!("[{}] home progress local pos={pos_s} watched={} row={row}", service.name(), u8::from(done)));
        true
    }

    /// New rows for some rows of `service` (the same list id): each is replaced where it is. The
    /// focus and the scroll stay. In the row that has the focus, the focus stays on its card when
    /// the card is in the new row, else it goes to the first card.
    fn rows_modified(&mut self, service: ServiceId, home: Home, now: Instant) {
        let range = self.rows_of(service);
        let focus = self.home.focus;
        let mut focus_moved = false;
        for row in home.rows {
            let Some(ri) = range.clone().find(|&i| self.home.rows[i].row.id.list_id == row.id.list_id) else { continue };
            let old = &self.home.rows[ri];
            let (col, left) = if ri == focus {
                match old.row.items.get(old.col).and_then(|c| row.items.iter().position(|t| t.id == c.id)) {
                    Some(c) => (c, old.left.min(c)),
                    None => (0, 0),
                }
            } else {
                (0, 0)
            };
            focus_moved |= ri == focus && col != old.col;
            let n = row.items.len();
            self.home.rows[ri] = RowState { service, next: (n < row.length).then_some(n as u32), row, loading: false, failed: false, col, left, asked: None, end_wait: false, svc: Vec::new() };
        }
        self.home_current(service, now);
        if focus_moved {
            self.log_focus(now);
        }
    }

    /// The home of `service` was read again (the timeout): its rows replace the old ones. A row
    /// that has the same cards keeps its column and scroll; the row with the focus keeps it on
    /// its card, or on its first card (`rows_modified`).
    fn rows_reloaded(&mut self, service: ServiceId, mut home: Home, now: Instant) {
        let range = self.rows_of(service);
        let ids = |r: &RowState| r.row.items.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
        let old: HashMap<String, (Vec<String>, usize, usize)> = self.home.rows[range].iter().map(|r| (r.row.id.list_id.clone(), (ids(r), r.col, r.left))).collect();
        let focused = self.home.rows.get(self.home.focus).filter(|r| r.service == service).map(|r| (r.row.id.list_id.clone(), r.row.items.get(r.col).map(|t| t.id.clone())));
        self.set_billboard(service, home.billboard.take(), now);
        self.set_rows(service, home, None);
        let range = self.rows_of(service);
        for ri in range.clone() {
            let rs = &mut self.home.rows[ri];
            if let Some((_, col, left)) = old.get(&rs.row.id.list_id).filter(|(i, _, _)| *i == ids(rs)) {
                (rs.col, rs.left) = (*col, *left);
            }
        }
        if let Some((list, card)) = focused
            && let Some(ri) = range.clone().find(|&i| self.home.rows[i].row.id.list_id == list)
        {
            self.home.focus = ri;
            let rs = &mut self.home.rows[ri];
            if !old.get(&list).is_some_and(|(i, _, _)| *i == ids(rs)) {
                match card.and_then(|c| rs.row.items.iter().position(|t| t.id == c)) {
                    Some(c) => (rs.col, rs.left) = (c, rs.left.min(c)),
                    None => (rs.col, rs.left) = (0, 0),
                }
            }
        }
        let h = &mut self.home;
        if range.contains(&h.focus) || h.focus >= h.rows.len() {
            h.focus = h.focus.min(range.end.saturating_sub(1)).min(h.rows.len().saturating_sub(1));
        }
        self.home_current(service, now);
        self.log_focus(now);
    }

    // ---- login expired (M5) ----

    /// The section of `service` in the shown state is expired.
    pub(crate) fn expired_section(&self, service: ServiceId) -> bool {
        self.home.sections.iter().any(|s| s.service == service && s.expired.is_some())
    }

    /// The expired state of the section of `service`.
    pub fn expired(&self, service: ServiceId) -> Option<Expired> {
        self.home_tab().sections.iter().find(|s| s.service == service).and_then(|s| s.expired)
    }

    /// A request of `service` after the start said "not logged in" (REQ-MSV-040 (2)): every
    /// section of the service goes to the expired state (`sync_expired`, after the reply). Only
    /// the state changes: no screen opens, nothing is asked, the titles stay. One log line, the
    /// first time; `part` is the kind of the request. No timer asks for the login (REQ-MSV-040 (5)).
    pub(crate) fn mark_expired(&mut self, service: ServiceId, part: &str, now: Instant) {
        if self.lost.insert(service) {
            self.log(now, format!("login expired service={} part={part}", service.name()));
        }
    }

    /// Every section of an expired service in every tab shows the bar (a section that loads
    /// keeps loading; a failed one has nothing to show but the bar).
    fn sync_expired(&mut self) {
        if self.lost.is_empty() {
            return;
        }
        let lost = &self.lost;
        let states = std::iter::once(&mut self.home).chain(self.nav.parked.values_mut());
        for st in states {
            for sec in st.sections.iter_mut().filter(|s| lost.contains(&s.service) && s.expired.is_none()) {
                sec.expired = Some(Expired { fetched: None });
                if matches!(sec.load, Load::Failed(_)) {
                    sec.load = Load::Ready;
                }
            }
        }
    }

    /// After a good re-login (`relogin_done`): the pages of the service in the other tabs read
    /// again, at their next visit; the shown one now (REQ-MSV-043). The bar goes with the state.
    fn after_relogin(&mut self, now: Instant) {
        for service in std::mem::take(&mut self.relogged) {
            let stale = |st: &HomeState| st.sections.iter().any(|s| s.service == service && s.expired.is_some());
            let drop: Vec<Tab> = self.nav.parked.iter().filter(|(t, st)| t.is_some_and(|k| k != NavPage::Genre) && stale(st)).map(|(t, _)| *t).collect();
            for t in drop {
                self.nav.parked.remove(&t);
                self.log(now, format!("page={} dropped after relogin service={}", t.map_or("home", NavPage::name), service.name()));
            }
            for st in self.nav.parked.values_mut() {
                for sec in st.sections.iter_mut().filter(|s| s.service == service) {
                    sec.expired = None;
                }
            }
            if stale(&self.home)
                && let Some(kind) = self.nav.tab.filter(|k| *k != NavPage::Genre)
                && let Some(sec) = self.home.sections.iter_mut().find(|s| s.service == service)
            {
                sec.expired = None;
                sec.load = Load::Loading;
                sec.since = now;
                self.log(now, format!("page={} reload after relogin service={}", kind.name(), service.name()));
                self.send(Job::Page { service, kind }, false);
            }
            for sec in self.home.sections.iter_mut().filter(|s| s.service == service) {
                sec.expired = None;
            }
        }
    }

    /// The home of `service` said "not logged in" (REQ-MSV-040): the section shows the cached
    /// titles (`cached`), else only the login prompt. The other sections do not change.
    fn expired_done(&mut self, service: ServiceId, cached: Option<Cached>, now: Instant) {
        if self.section_mut(service).is_none() {
            return;
        }
        let was_empty = self.home.rows.is_empty();
        let fetched = cached.as_ref().map(|c| c.fetched);
        let home = cached.map_or(Home { generation: 0, rows: Vec::new(), billboard: None }, |c| c.home);
        self.set_rows(service, home, None);
        if let Some(sec) = self.section_mut(service) {
            sec.load = Load::Ready;
            sec.expired = Some(Expired { fetched });
        }
        if was_empty || !self.home.moved {
            self.home.focus = 0;
            self.scroll_to(0.0);
        }
        if self.lost.insert(service) {
            self.log(now, format!("login expired service={} part=start", service.name()));
        }
        let n = self.rows_of(service).len();
        let cache = fetched.map_or("none".to_string(), |t| format!("fetched={t} ({})", catalog_cache::local_text(t)));
        self.log(now, format!("section={} expired service={} rows={n} cache={cache}", service.name(), service.name()));
        // Added back with an expired login (M6, REQ-MSV-052): the re-login screen of M5.
        if let Some(i) = self.added.iter().position(|s| *s == service) {
            self.added.remove(i);
            if self.page() == PageKind::Home {
                self.open_relogin(service, None, now);
            }
        }
    }

    /// Open the re-login screen of `service` (REQ-MSV-041). `title`: the title to play after it.
    pub fn open_relogin(&mut self, service: ServiceId, title: Option<TitleRef>, now: Instant) {
        self.open_relogin_from(service, title, ReloginFrom::Home, now);
    }

    fn open_relogin_from(&mut self, service: ServiceId, title: Option<TitleRef>, from: ReloginFrom, now: Instant) {
        if self.relogin.is_some() {
            return;
        }
        let id = title.as_ref().map_or("-".to_string(), |t| t.id.clone());
        self.log(now, format!("relogin open service={} id={id} from={from:?}", service.name()));
        self.relogin = Some(Relogin { service, from, title, checking: false, status: RELOGIN_WAIT.into() });
    }

    /// A reply of the details page or of a search said "not logged in" (DEF-RELOGIN-DETAIL,
    /// REQ-MSV-041): the re-login screen of `service`, at once, in place of the raw error. The
    /// part stays "loading" under the screen.
    fn page_login_expired(&mut self, service: ServiceId, part: &str, from: ReloginFrom, now: Instant) {
        self.log(now, format!("login expired service={} part={part}", service.name()));
        self.open_relogin_from(service, None, from, now);
    }

    /// The details page of `service` reads its details, seasons and episodes again, as when it
    /// was opened (after a good re-login check).
    fn reload_details(&mut self, service: ServiceId, now: Instant) {
        let Some(d) = self.details.as_ref().filter(|d| d.key.service == service && self.page() == PageKind::Details) else { return };
        let (item, direct) = (d.item.clone(), d.direct);
        self.log(now, format!("relogin reload details service={} id={}", service.name(), item.id));
        self.load_details(service, item, direct, now);
    }

    /// The search of `service` again, for the term sent last (after a good re-login check).
    fn resend_search(&mut self, service: ServiceId, now: Instant) {
        let Some(term) = self.search.sent.clone().filter(|_| self.page() == PageKind::Search) else { return };
        let Some(g) = self.search.groups.iter_mut().find(|g| g.service == service) else { return };
        g.load = Load::Loading;
        g.since = now;
        self.log(now, format!("relogin reload search service={} term_len={}", service.name(), term.chars().count()));
        self.send(Job::Search { service, term }, true);
    }

    /// 「稍後」 on the expired-login bar of `service`: the bar goes away for this run (REQ-MSV-085).
    pub fn bar_later(&mut self, service: ServiceId) {
        if !self.bar_later.contains(&service) {
            self.bar_later.push(service);
        }
        if self.home.head.bar == Some(service) {
            self.home.head.bar = None;
        }
    }

    /// The expired-login bar of the section is on the screen (not closed with 「稍後」).
    fn bar_on(&self, sec: &Section) -> bool {
        sec.expired.is_some() && !self.bar_later.contains(&sec.service)
    }

    /// The `L` key on the home page: the re-login screen of the focused row's service when it
    /// is expired, else of the first expired section.
    pub fn relogin_key(&mut self, now: Instant) {
        if self.page() != PageKind::Home || self.relogin.is_some() {
            return;
        }
        let focused = self.home.rows.get(self.home.focus).map(|r| r.service_at(r.col)).filter(|s| self.expired(*s).is_some());
        let first = self.home_tab().sections.iter().find(|s| s.expired.is_some()).map(|s| s.service);
        if let Some(s) = focused.or(first) {
            self.open_relogin(s, None, now);
        }
    }

    /// "重新檢查" (`via` button, enter, mtime): reload the login data, then ask for the home
    /// once (REQ-MSV-042). One check at a time.
    pub fn relogin_check(&mut self, via: &str, now: Instant) {
        let Some(r) = self.relogin.as_mut() else { return };
        if r.checking {
            return;
        }
        r.checking = true;
        r.status = RELOGIN_CHECKING.into();
        let service = r.service;
        self.log(now, format!("relogin check service={} via={via}", service.name()));
        self.send(Job::Relogin(service), true);
    }

    /// "取消": back to the page under the screen.
    pub fn relogin_cancel(&mut self, now: Instant) {
        if let Some(r) = self.relogin.take() {
            self.log(now, format!("relogin cancel service={}", r.service.name()));
            match r.from {
                ReloginFrom::Home => {}
                // Back to the page the details were opened from, the focus on its card.
                ReloginFrom::Details => {
                    if self.page() == PageKind::Details {
                        self.back(now);
                    }
                }
                ReloginFrom::Card => self.card_close = true,
                ReloginFrom::Search => {
                    if let Some(g) = self.search.groups.iter_mut().find(|g| g.service == r.service && g.load == Load::Loading) {
                        // Fixed text for the group; the raw error goes to the log only.
                        let raw = CatalogError::NotLoggedIn(r.service.name()).to_string();
                        g.load = Load::Failed(RELOGIN_SEARCH_CANCELLED.into());
                        self.log(now, format!("relogin cancel search service={} error={raw}", r.service.name()));
                    }
                }
            }
        }
    }

    /// The result of a re-login check. Logged in: the section shows the new home, the screen
    /// closes, and the picked title opens and plays (REQ-MSV-043). Else the screen stays.
    fn relogin_done(&mut self, service: ServiceId, r: Res<Home>, now: Instant) {
        let open = self.relogin.as_ref().is_some_and(|x| x.service == service);
        match r {
            Ok(h) => {
                self.home_done(service, Ok(h), now);
                self.relogged.push(service);
                self.log(now, format!("relogin ok service={}", service.name()));
                // The new login may be of another profile: the app runs the profile flow again.
                self.reprofile.push(service);
                if !open {
                    return;
                }
                let closed = self.relogin.take();
                // The cards ask again for the details that failed while the login was expired.
                self.card_meta.retain(|k, m| !(k.service == service && matches!(m, Meta::Failed)));
                match closed.as_ref().map(|x| x.from) {
                    Some(ReloginFrom::Details) => return self.reload_details(service, now),
                    Some(ReloginFrom::Search) => return self.resend_search(service, now),
                    // The card closes; the pointer is still on its tile, so it expands again and
                    // asks for its details.
                    Some(ReloginFrom::Card) => {
                        self.card_close = true;
                        return;
                    }
                    _ => {}
                }
                let picked = closed.and_then(|x| x.title);
                if let Some(t) = picked {
                    // The title as the new home gives it (the cache has no kind), else as picked.
                    let range = self.rows_of(service);
                    let t = self.home.rows[range].iter().flat_map(|r| r.row.items.iter()).find(|x| x.id == t.id).cloned().unwrap_or(t);
                    while self.page() != PageKind::Home {
                        self.back_now(now);
                    }
                    self.open_details(service, t, now);
                    self.play_when_ready = self.details.as_ref().map(|d| d.key.clone());
                }
            }
            Err(e) => {
                let still = matches!(e, CatalogError::NotLoggedIn(_));
                self.log(now, format!("relogin failed service={} still_expired={still} ({e})", service.name()));
                if let Some(x) = self.relogin.as_mut().filter(|_| open) {
                    x.checking = false;
                    x.status = if still { RELOGIN_STILL.into() } else { format!("檢查失敗：{e}") };
                }
            }
        }
    }

    /// After a re-login: play the title of the details page once it can play.
    fn play_if_waiting(&mut self, now: Instant) {
        let Some(d) = self.details.as_ref() else { return };
        if self.play_when_ready.as_ref() != Some(&d.key) || self.profile_wait.contains(&d.key.service) {
            return;
        }
        let ready = if d.item.kind == Kind::Show { d.ep_load == Some(Load::Ready) } else { d.load == Load::Ready };
        if ready {
            self.play_when_ready = None;
            self.log(now, "relogin play picked title");
            self.request_play(None, now);
        }
    }

    /// Row `index` of the rows of `service`, and its index in `home.rows`.
    fn service_row(&mut self, service: ServiceId, index: usize) -> Option<(usize, &mut RowState)> {
        let range = self.rows_of(service);
        let gi = range.start + index;
        if gi >= range.end {
            return None;
        }
        self.home.rows.get_mut(gi).map(|r| (gi, r))
    }

    /// A row page of row `index` of `service` (logs name the row by its index in `home.rows`).
    fn row_done(&mut self, service: ServiceId, index: usize, from: u32, r: Res<RowOutcome>, now: Instant) {
        let mut ms = 0;
        if let Some((_, rs)) = self.service_row(service, index) {
            rs.loading = false;
            rs.end_wait = false;
            ms = rs.asked.take().map_or(0, |t| now.saturating_duration_since(t).as_millis());
        }
        let gi = self.rows_of(service).start + index;
        match r {
            Ok(RowOutcome::Page(p)) => {
                let Some((index, rs)) = self.service_row(service, index) else { return };
                if from as usize != rs.row.items.len() {
                    return;
                }
                let count = p.items.len();
                rs.row.items.extend(p.items);
                rs.next = p.next.filter(|_| rs.row.items.len() < rs.row.length && count > 0);
                let (total, next, left, col) = (rs.row.items.len(), rs.next, rs.left, rs.col);
                let next = next.map_or("-".into(), |n| n.to_string());
                self.log(now, format!("row={index} loaded from={from} count={count} ms={ms} total={total} next={next} left={left} col={col}"));
                self.row_current(gi, from as usize, now);
            }
            Ok(RowOutcome::Refreshed { mut home, index: ni, matched, page }) => {
                // The home came again: its billboard too (UX-HOME review nit 3).
                self.set_billboard(service, home.billboard.take(), now);
                let local = self.set_rows(service, home, Some(ni));
                let range = self.rows_of(service);
                if matched
                    && let Some(li) = local
                    && let Some((_, rs)) = self.service_row(service, li)
                    && from as usize == rs.row.items.len()
                {
                    rs.row.items.extend(page.items);
                    rs.next = page.next.filter(|_| rs.row.items.len() < rs.row.length);
                }
                let h = &mut self.home;
                if range.contains(&h.focus) || h.focus >= h.rows.len() {
                    h.focus = h.focus.min(range.end.saturating_sub(1)).min(h.rows.len().saturating_sub(1));
                }
                let new_row = range.start + local.unwrap_or(ni);
                self.log(now, format!("row={gi} home refreshed matched={matched} new_row={new_row}"));
                self.home_current(service, now);
                self.log_focus(now);
            }
            Err(e) => {
                let expired = matches!(e, CatalogError::NotLoggedIn(_));
                if expired {
                    self.mark_expired(service, "row", now);
                }
                if let Some((_, rs)) = self.service_row(service, index) {
                    // The titles stay; a login that expired is not a row to try again.
                    rs.failed = !expired;
                }
                self.log(now, format!("error page=home row={gi} ({e})"));
            }
        }
    }

    // ---- current episodes of show cards (UX-CARD) ----

    /// The home of `service` came (again): its current episodes go (lead decision 112), and the
    /// shows of its "continue watching" rows without progress in the home data are asked for.
    fn home_current(&mut self, service: ServiceId, now: Instant) {
        self.cur.retain(|k, _| k.service != service);
        self.card_meta.retain(|k, _| k.service != service);
        self.bump_key((Slot::Card, Some(service)));
        for ri in self.rows_of(service) {
            self.row_current(ri, 0, now);
        }
    }

    /// Items `from..` of home row `ri` came: when it is the "continue watching" row, one request
    /// for the current episode of its shows that have no progress in the home data and no
    /// entry yet (lead decision 112 supplement: one request per page, this row only).
    fn row_current(&mut self, ri: usize, from: usize, now: Instant) {
        let Some(rs) = self.home.rows.get(ri).filter(|rs| rs.row.context == CONTINUE) else { return };
        let service = rs.service;
        let ids: Vec<String> = rs.row.items.iter().skip(from).filter(|t| t.kind == Kind::Show && progress(t).is_none()).map(|t| t.id.clone()).collect();
        self.want_current(service, ids, "row", now);
    }

    /// One request for the current episode of the shows `ids` of `service` that have no entry
    /// yet. `why`: `row` (the "continue watching" row) or `card` (a card opens). The log line
    /// has the number of ids only (no title).
    pub(crate) fn want_current(&mut self, service: ServiceId, ids: Vec<String>, why: &str, now: Instant) {
        let ids: Vec<String> = ids.into_iter().filter(|id| !self.cur.contains_key(&key(service, id))).collect();
        if ids.is_empty() {
            return;
        }
        for id in &ids {
            self.cur.insert(key(service, id), Cur::Pending);
        }
        self.log(now, format!("card current request service={} why={why} ids={}", service.name(), ids.len()));
        self.send(Job::Current { service, ids }, false);
    }

    /// The details of title `id` of `service` for its open card, once (DEF-HOVERCARD-META):
    /// nothing when it has an entry. The log line has the id only (no title).
    pub(crate) fn want_card_details(&mut self, service: ServiceId, id: &str, now: Instant) {
        let k = key(service, id);
        if self.card_meta.contains_key(&k) {
            return;
        }
        self.card_meta.insert(k.clone(), Meta::Pending);
        self.card_open = Some(k.clone());
        self.log(now, format!("card details request service={} id={id}", service.name()));
        self.send(Job::CardDetails(k), false);
    }

    fn card_details_done(&mut self, k: TitleKey, r: Res<home::CardMeta>, now: Instant) {
        let service = k.service.name();
        match r {
            Ok(m) => {
                let yn = |b: bool| if b { "yes" } else { "no" };
                self.log(now, format!("card details ready service={service} id={} maturity={} seasons={} hd={} genres={}", k.id, yn(m.maturity.is_some()), yn(m.seasons.is_some()), yn(m.hd), m.genres.len()));
                self.thumb_seen(&k, m.thumb);
                self.card_meta.insert(k, Meta::Ready(m));
            }
            Err(CatalogError::NotLoggedIn(_)) => {
                self.log(now, format!("card details login expired service={service} id={}", k.id));
                self.mark_expired(k.service, "card", now);
                // The reply came late (the card is closed or another card is open): only the
                // state changes; the next click on the service opens the screen (DEF-CARD-RELOGIN-LATE).
                if self.card_open.as_ref() != Some(&k) {
                    self.log(now, format!("card details login expired late service={service} id={}: no screen", k.id));
                    self.card_meta.insert(k, Meta::Failed);
                    return;
                }
                // The user opened the card: the re-login screen, as on the home (DEF-CARD-RELOGIN).
                let title = self.home.rows[self.rows_of(k.service)].iter().flat_map(|r| r.row.items.iter()).find(|t| t.id == k.id).cloned();
                let service = k.service;
                self.card_meta.insert(k, Meta::Failed);
                if self.page() == PageKind::Home {
                    self.open_relogin_from(service, title, ReloginFrom::Card, now);
                }
            }
            Err(e) => {
                self.log(now, format!("card details failed service={service} id={} ({e})", k.id));
                self.card_meta.insert(k, Meta::Failed);
            }
        }
    }

    /// The first text line of the open card of `t` (DEF-HOVERCARD-META): `card_line` with its
    /// details when they came.
    pub fn card_facts(&self, service: ServiceId, t: &TitleRef) -> home::CardLine {
        let meta = match self.card_meta.get(&key(service, &t.id)) {
            Some(Meta::Ready(m)) => Some(m),
            _ => None,
        };
        home::card_line(service, t.kind, t.runtime_s, meta)
    }

    /// The text lines of the open card (UX-HOVERCARD-NF, REQ-UX-004 (4)): a title with progress
    /// (`progress`) shows its episode and progress only, no rating and genres; a show waits for
    /// its current episode (`Cur::Pending`), so that the lines do not change twice. Else
    /// `card_facts`.
    pub fn card_text(&self, service: ServiceId, t: &TitleRef, progress: bool) -> home::CardLine {
        let waits = t.kind == Kind::Show && matches!(self.cur.get(&key(service, &t.id)), Some(Cur::Pending));
        if progress || waits {
            home::card_line(service, t.kind, t.runtime_s, None)
        } else {
            self.card_facts(service, t)
        }
    }

    fn current_done(&mut self, service: ServiceId, ids: Vec<String>, r: Res<Vec<(String, CurrentEp)>>, now: Instant) {
        match r {
            Ok(list) => {
                let mut got: HashMap<String, CurrentEp> = list.into_iter().collect();
                let found = ids.iter().filter(|id| got.contains_key(*id)).count();
                for id in ids.iter() {
                    self.cur.insert(key(service, id), Cur::Ready(got.remove(id)));
                }
                self.log(now, format!("card current ready service={} ids={} found={found}", service.name(), ids.len()));
            }
            Err(e) => {
                if matches!(e, CatalogError::NotLoggedIn(_)) {
                    self.mark_expired(service, "card", now);
                }
                for id in ids.iter() {
                    self.cur.insert(key(service, id), Cur::Failed);
                }
                self.log(now, format!("card current failed service={} ids={} ({e})", service.name(), ids.len()));
            }
        }
    }

    /// The progress of title `t` of `service` on a card: fraction, watched and total seconds,
    /// and for a show its current episode (REQ-UX-004, 006, lead decision 112).
    /// - A movie: the home data (bookmark and runtime).
    /// - A show: its current episode, when read (`cur`). In the "continue watching" row (`cw`)
    ///   the home data comes first. A tile of another row (`open` false) shows no progress for
    ///   a show.
    pub fn card_progress(&self, service: ServiceId, t: &TitleRef, cw: bool, open: bool) -> (Option<(f32, u32, u32)>, Option<&CurrentEp>) {
        if t.kind != Kind::Show {
            return (watched(t.bookmark_s, t.runtime_s), None);
        }
        let ep = match self.cur.get(&key(service, &t.id)) {
            Some(Cur::Ready(Some(e))) => Some(e),
            _ => None,
        };
        let ep_prog = ep.and_then(|e| watched(e.bookmark_s, e.runtime_s));
        let home = watched(t.bookmark_s, t.runtime_s).filter(|_| cw);
        match (open, cw) {
            (false, false) => (None, None),
            (false, true) => (home.or(ep_prog), None),
            (true, _) => match ep_prog {
                Some(p) => (Some(p), ep),
                None => (home, None),
            },
        }
    }

    fn details_done(&mut self, r: Res<Details>, now: Instant) {
        let Some(d) = self.details.as_mut() else { return };
        let mut changed = None;
        let mut trailer_line = false;
        let line = match r {
            Ok(x) => {
                d.load = Load::Ready;
                // The kind of the details wins over the kind of the card (DEF-DSN-SHOWKIND): a
                // Disney+ card can say movie (a `runtime` part) for a show. Netflix gives both
                // from the same field, so nothing changes there.
                let card = d.item.kind;
                if x.kind == Kind::Show && card != Kind::Show {
                    d.item.kind = Kind::Show;
                    d.seasons_load = Some(Load::Loading);
                    changed = Some(("show", card, d.key.clone()));
                } else if x.kind == Kind::Movie && card == Kind::Show {
                    d.item.kind = Kind::Movie;
                    d.seasons.clear();
                    d.episodes.clear();
                    d.seasons_load = None;
                    d.ep_load = None;
                    changed = Some(("movie", card, d.key.clone()));
                }
                d.data = Some(x);
                trailer_line = true;
                format!("page=details ready ms={} id={}", ms(now - d.since), d.key.id)
            }
            Err(CatalogError::NotLoggedIn(_)) if !d.direct => {
                let service = d.key.service;
                self.page_login_expired(service, "details", ReloginFrom::Details, now);
                return;
            }
            Err(e) => {
                d.load = Load::Failed(e.to_string());
                format!("error page=details retry ({e})")
            }
        };
        if trailer_line {
            self.similars_request(now);
        }
        self.log(now, line);
        if let Some((kind, card, id)) = changed {
            let card = format!("{card:?}").to_lowercase();
            self.log(now, format!("page=details kind={kind} (card={card}) id={}", id.id));
            if kind == "show" {
                self.send(Job::Seasons(id), false);
            }
        }
        self.settle_pick(now);
        self.play_if_waiting(now);
    }

    fn seasons_done(&mut self, r: Res<Vec<Season>>, now: Instant) {
        // Not a show any more (the details said movie): the seasons asked for the card stay out.
        let Some(d) = self.details.as_mut().filter(|d| d.item.kind == Kind::Show) else { return };
        match r {
            Ok(s) => {
                let n = s.len();
                d.seasons = s;
                d.seasons_load = Some(Load::Ready);
                // The season of the service's current episode when the details are there (else
                // `settle_pick` may switch to it later).
                let cur = d.data.as_ref().and_then(|x| x.current_episode.as_ref()).and_then(|c| c.season);
                let first = cur.and_then(|n| d.seasons.iter().position(|s| s.number == n)).unwrap_or(0);
                self.log(now, format!("seasons count={n}"));
                if n > 0 {
                    self.select_season(first, now);
                }
            }
            Err(CatalogError::NotLoggedIn(_)) if !d.direct => {
                let service = d.key.service;
                self.page_login_expired(service, "seasons", ReloginFrom::Details, now);
            }
            Err(e) => {
                d.seasons_load = Some(Load::Failed(e.to_string()));
                self.log(now, format!("error page=details seasons retry ({e})"));
            }
        }
    }

    fn episodes_done(&mut self, season: TitleKey, from: u32, r: Res<Page<Episode>>, now: Instant) {
        let Some(d) = self.details.as_mut() else { return };
        if d.seasons.get(d.season).map(|s| key(d.key.service, &s.id)).as_ref() != Some(&season) {
            return;
        }
        match r {
            Ok(p) => {
                if from as usize != d.episodes.len() {
                    return;
                }
                d.episodes.extend(p.items);
                if let Some(next) = p.next {
                    self.send(Job::Episodes { season, from: next }, false);
                    return;
                }
                d.ep_load = Some(Load::Ready);
                let number = d.seasons[d.season].number;
                let line = format!("page=episodes ready ms={} season={number} count={}", ms(now - d.ep_since), d.episodes.len());
                let first = self.play_first.take_if(|(s, _, _)| *s == d.season);
                // REQ-UX-071: the unreleased episodes of the season, once per read.
                let unreleased = format!("episodes season={} unavailable={}", d.seasons[d.season].id, d.episodes.iter().filter(|e| e.unreleased).count());
                self.log(now, line);
                self.log(now, unreleased);
                if let Some((_, ep, unattended)) = first {
                    self.request_play(Some(ep), now);
                    self.play_unattended = unattended;
                }
                self.settle_pick(now);
                self.play_if_waiting(now);
            }
            Err(CatalogError::NotLoggedIn(_)) if !d.direct => {
                let service = d.key.service;
                self.page_login_expired(service, "episodes", ReloginFrom::Details, now);
            }
            Err(e) => {
                d.ep_load = Some(Load::Failed(e.to_string()));
                self.log(now, format!("error page=details episodes retry ({e})"));
                if self.play_first.take().is_some() {
                    self.log(now, "play next: the next season did not load");
                    self.next_failed = Some(e.to_string());
                }
            }
        }
    }

    /// The result of one service shows at once, whatever the others do (REQ-MSV-010, 011). A
    /// reply for another term than the one sent last is dropped (`apply` drops it first by its
    /// generation).
    fn search_done(&mut self, service: ServiceId, term: String, r: Res<Page<TitleRef>>, now: Instant) {
        if self.search.sent.as_deref() != Some(term.as_str()) {
            self.log(now, format!("drop stale search service={}", service.name()));
            return;
        }
        let Some(g) = self.search.groups.iter_mut().find(|g| g.service == service) else { return };
        let took = ms(now - g.since);
        let line = match r {
            Ok(p) => {
                g.results = p.items;
                g.load = Load::Ready;
                let n = g.results.len();
                format!("page=search ready service={} ms={took} count={n}{}", service.name(), if n == 0 { " (沒有結果)" } else { "" })
            }
            // The screen is open already (for another service): this group fails as with any
            // error, and F5 sends it again.
            Err(e @ CatalogError::NotLoggedIn(_)) if self.relogin.is_some() => {
                g.results.clear();
                g.load = Load::Failed(e.to_string());
                format!("error page=search service={} ms={took} retry ({e})", service.name())
            }
            Err(CatalogError::NotLoggedIn(_)) => {
                g.results.clear();
                self.page_login_expired(service, "search", ReloginFrom::Search, now);
                return;
            }
            Err(e) => {
                g.results.clear();
                g.load = Load::Failed(e.to_string());
                format!("error page=search service={} ms={took} retry ({e})", service.name())
            }
        };
        self.log(now, line);
    }

    // ---- actions ----

    pub(crate) fn log_focus(&mut self, now: Instant) {
        let (r, c) = (self.home.focus, self.home.rows.get(self.home.focus).map_or(0, |r| r.col));
        self.log(now, format!("focus row={r} col={c}"));
    }

    /// Arrow key or wheel step on the current page.
    pub fn move_focus(&mut self, dir: Dir, now: Instant) {
        match self.page() {
            PageKind::Home => self.home_move(dir, now),
            PageKind::Details => self.details_move(dir, now),
            PageKind::Search => self.search_move(dir, now),
            PageKind::Person => self.person_move(dir, now),
        }
    }

    fn home_move(&mut self, dir: Dir, now: Instant) {
        if self.home.rows.is_empty() {
            return;
        }
        self.fix_mixed(self.home.focus);
        // The merged pages: the rows of 2 services are in turn on the screen (REQ-MSV-075).
        let order = self.merged_pages().then(|| self.row_order());
        let h = &mut self.home;
        h.moved = true;
        h.head.focus = None;
        h.head.bar = None;
        match dir {
            Dir::Up | Dir::Down if order.is_some() => {
                let order = order.unwrap_or_default();
                if let Some(p) = order.iter().position(|&r| r == h.focus) {
                    let to = if dir == Dir::Up { p.saturating_sub(1) } else { (p + 1).min(order.len() - 1) };
                    h.focus = order[to];
                }
            }
            Dir::Up => h.focus = h.focus.saturating_sub(1),
            Dir::Down => h.focus = (h.focus + 1).min(h.rows.len() - 1),
            Dir::Left => {
                let r = &mut h.rows[h.focus];
                r.col = r.col.saturating_sub(1);
            }
            Dir::Right => {
                let r = &mut h.rows[h.focus];
                if r.failed && r.col + 1 >= r.row.items.len() {
                    r.failed = false; // explicit retry at the end of the row
                }
                r.col = (r.col + 1).min(r.row.items.len().saturating_sub(1));
            }
        }
        self.ensure_visible();
        self.log_focus(now);
        let f = self.home.focus;
        if matches!(dir, Dir::Left | Dir::Right) || self.moved_sideways(f) {
            self.maybe_more(f, now);
        }
    }

    /// The scroll targets for the smooth scrolling (UX-SMOOTH-SCROLL): the page, each home row,
    /// the episode list of the details page (its title and season).
    pub(crate) fn scroll_targets(&self) -> crate::browse_scroll::Targets {
        crate::browse_scroll::Targets {
            page_key: self.nav.tab.map_or("home", NavPage::name).to_string(),
            page: self.home.scroll,
            rows: self.home.rows.iter().map(|r| r.left as f32).collect(),
            ep: self.details.as_ref().map(|d| (format!("{}:{}:{}", d.key.service.name(), d.key.id, d.season), d.ep_top as f32)),
        }
    }

    /// The home shows the services merged (UX-MERGED-MODE, REQ-MSV-070): the home tab or the
    /// 我的清單 page (UX-MERGED-LIST), merged mode, two or more services. The other pages are
    /// the same in both modes for now.
    pub fn merged_home(&self) -> bool {
        self.view_mode == crate::browse_settings::ViewMode::Merged && matches!(self.nav.tab, None | Some(NavPage::My)) && self.home.sections.len() > 1
    }

    /// The 節目 and 電影 pages show the services merged (UX-MERGED-PAGES, REQ-MSV-075): merged
    /// mode, two or more services on the page shown.
    pub fn merged_pages(&self) -> bool {
        self.merged_tab(self.nav.tab)
    }

    /// `merged_pages` for the page `tab`, whose state is `self.home` (`with_tab`).
    pub(crate) fn merged_tab(&self, tab: Option<NavPage>) -> bool {
        self.view_mode == crate::browse_settings::ViewMode::Merged && matches!(tab, Some(NavPage::Shows | NavPage::Movies)) && (self.home.sections.len() > 1 || self.home.switch.as_ref().is_some_and(|s| s.order.len() >= 2))
    }

    /// The rows of `home.rows` in the order of the screen, top to bottom. The rows of a service
    /// are together in `home.rows`; the merged pages show them in turn.
    pub(crate) fn row_order(&self) -> Vec<usize> {
        home_layout(self).into_iter().filter_map(|(l, _)| if let Line::Row(r) = l { Some(r) } else { None }).collect()
    }

    /// The first row of the screen (the row `Up` leaves for the billboard).
    pub(crate) fn first_row(&self) -> usize {
        if self.merged_pages() { self.row_order().first().copied().unwrap_or(0) } else { 0 }
    }

    /// Show `mode` (a layout change only: no request, no reload). The focus stays on its row;
    /// the page is scrolled to keep it in view.
    pub fn set_view_mode(&mut self, mode: crate::browse_settings::ViewMode) {
        if mode != self.view_mode && (self.nav.parked.contains_key(&Some(NavPage::My)) || self.nav.tab == Some(NavPage::My)) {
            // The 我的清單 page is built for one mode (a list of both services, or the service
            // switch): it loads again at its next visit. No request now.
            let now = Instant::now();
            if self.nav.tab == Some(NavPage::My) {
                self.show_home_tab(now);
            }
            self.nav.parked.remove(&Some(NavPage::My));
        }
        self.view_mode = mode;
        self.switch_sync();
        self.sync_mix();
        self.scroll_to(self.home.scroll);
        self.ensure_visible();
    }

    /// Scroll so the focused tile is fully visible. The page scrolls only when the focused row
    /// is not fully in view (REQ-BRW-011): up to the row (with its section title, or to the page
    /// top for the first row), or down until its bottom is in view.
    pub fn ensure_visible(&mut self) {
        let lay = home_layout(self);
        let f = self.home.focus;
        if let Some(i) = lay.iter().position(|&(l, _)| l == Line::Row(f)) {
            let y = lay[i].1;
            let (s, v) = (self.home.scroll, self.home.view_h);
            if y < s {
                // The first line of a section: its title goes with it, over its expired bar and
                // tab bar (UX-RELOGIN-VISIBLE, UX-NAV-DSN-GRID).
                let mut j = i;
                while j > 0 && matches!(lay[j - 1].0, Line::Expired(_) | Line::Tabs(_)) {
                    j -= 1;
                }
                let block = match j.checked_sub(1).map(|k| lay[k]) {
                    _ if f == 0 => 0.0,
                    Some((Line::Title(_), ty)) => ty,
                    _ => y,
                };
                self.scroll_to(block);
            } else if y + self.row_height(f) > s + v {
                self.scroll_to(y + self.row_height(f) - v);
            }
        }
        self.fit_col(f);
    }

    /// Scroll row `ri` sideways so its focused tile is fully visible.
    fn fit_col(&mut self, ri: usize) {
        let vc = self.home.vis_cols.max(1);
        if let Some(r) = self.home.rows.get_mut(ri) {
            if r.col < r.left {
                r.left = r.col;
            } else if r.col >= r.left + vc {
                r.left = r.col + 1 - vc;
            }
        }
    }

    /// Set the page position to `y` points, kept between the page top and the end of the page,
    /// and `HomeState::top` with it.
    pub fn scroll_to(&mut self, y: f32) {
        let lay = home_layout(self);
        let end = lay.last().map_or(0.0, |&(l, ly)| ly + l.height(self)) + PAGE_PAD;
        let s = y.min(end - self.home.view_h).max(0.0);
        self.home.scroll = s;
        self.home.top = lay
            .iter()
            .find_map(|&(l, ly)| match l {
                Line::Row(r) if ly + self.row_height(r) > s => Some(r),
                _ => None,
            })
            .unwrap_or(0);
    }

    /// The first row in view, and the page position relative to the top of that row. None at
    /// the page top: the page stays at its top when lines above change.
    pub(crate) fn anchor(&self) -> Option<(usize, f32)> {
        if self.home.scroll <= 0.0 {
            return None;
        }
        let y = row_y(self, self.home.top)?;
        Some((self.home.top, self.home.scroll - y))
    }

    /// After lines above changed (rows or a billboard came or went): row `anchor.0` at the
    /// same place in view as before (`anchor`).
    pub(crate) fn restore(&mut self, anchor: Option<(usize, f32)>) {
        let y = anchor.and_then(|(r, off)| Some(row_y(self, r)? + off)).unwrap_or(self.home.scroll);
        self.scroll_to(y);
    }

    /// The height of row `ri` in the page: a line of grid cards (UX-NAV-DSN-GRID) is lower than
    /// a row with a title.
    pub(crate) fn row_height(&self, ri: usize) -> f32 {
        if self.home.rows.get(ri).is_some_and(|r| r.row.context == crate::browse_grid::GRID_CONTEXT) { self.home.grid_h } else { self.home.row_h }
    }

    /// Whether row `ri` is fully in view.
    pub fn row_in_view(&self, ri: usize) -> bool {
        let (s, v, h) = (self.home.scroll, self.home.view_h, self.row_height(ri));
        row_y(self, ri).is_some_and(|y| y >= s && y + h <= s + v)
    }

    /// Vertical wheel on the home page or a top bar page (REQ-BRW-011, lead decision 105): the
    /// page scrolls by `dy` points (positive: down). The focus stays, unless its row (or the
    /// billboard) went fully out of view (`focus_into_view`).
    pub fn wheel_scroll(&mut self, dy: f32, now: Instant) {
        self.wheel_scroll_from(self.home.scroll, dy, now);
    }

    /// `wheel_scroll` from `from` instead of the current target: a wheel notch the other way
    /// while the page moves goes back from where it stops (DEF-WHEEL-INERTIA, lead decision
    /// 130). Returns the new target.
    pub fn wheel_scroll_from(&mut self, from: f32, dy: f32, now: Instant) -> f32 {
        if self.page() != PageKind::Home || self.home.sections.is_empty() {
            return self.home.scroll;
        }
        let before = self.home.scroll;
        self.scroll_to(from + dy);
        if self.home.scroll != before {
            self.home.moved = true;
        }
        if dy != 0.0 {
            self.focus_into_view(dy > 0.0, "wheel", now);
        }
        let h = &self.home;
        let (c, left) = h.rows.get(h.focus).map_or((0, 0), |r| (r.col, r.left));
        let line = format!("wheel dy={dy:.0} scroll={:.0} top={} focus row={} col={c} left={left}", h.scroll, h.top, h.focus);
        self.log(now, line);
        self.home.scroll
    }

    /// A drag or fling of the page (UX-FLICK-SCROLL, REQ-UX-069): the page position to `y`
    /// points, kept in range (`scroll_to`). The focus as for the wheel (REQ-BRW-011, lead
    /// decision 105). Returns the position.
    pub fn drag_page(&mut self, y: f32, now: Instant) -> f32 {
        if self.page() != PageKind::Home || self.home.sections.is_empty() {
            return self.home.scroll;
        }
        let before = self.home.scroll;
        self.scroll_to(y);
        let s = self.home.scroll;
        if s != before {
            self.home.moved = true;
            self.focus_into_view(s > before, "drag", now);
        }
        s
    }

    /// A drag or fling of row `ri` (UX-FLICK-SCROLL): its first column to `c` (columns, may be
    /// between two cards), kept between the row's two ends. The target `RowState::left` is the
    /// nearest whole card. When the focused card of the row goes out of view, the focus goes to
    /// the row's first card in view (REQ-UX-069). Returns the kept position.
    pub fn drag_row(&mut self, ri: usize, c: f32, now: Instant) -> f32 {
        let vis = self.home.vis_cols.max(1);
        let Some(r) = self.home.rows.get_mut(ri) else { return c.max(0.0) };
        let len = r.row.items.len();
        let c = c.clamp(0.0, len.saturating_sub(vis) as f32);
        let left = c.round() as usize;
        if left != r.left {
            r.left = left;
            if r.col < left || r.col >= left + vis {
                r.col = left.min(len.saturating_sub(1));
            }
            let col = r.col;
            self.log(now, format!("row={ri} drag left={left} col={col}"));
            self.maybe_more(ri, now);
        }
        c
    }

    /// A drag or fling of the episode list of the details page (UX-FLICK-SCROLL): its first
    /// line to `e` (lines, may be between two), kept in range. The target `ep_top` is the
    /// nearest whole line; the focused episode stays in view. Returns the kept position.
    pub fn drag_ep(&mut self, e: f32, now: Instant) -> f32 {
        self.ep_to(e, "drag", now)
    }

    /// The vertical wheel of the details page (DEF-WHEEL-INERTIA, lead decision 130): the
    /// episode list's first line to `e` (lines), as for a drag. The focused episode stays in
    /// view; the wheel does not move it otherwise. Returns the new target `ep_top`.
    pub fn wheel_ep(&mut self, e: f32, now: Instant) -> f32 {
        self.ep_to(e, "wheel", now);
        self.details.as_ref().map_or(0.0, |d| d.ep_top as f32)
    }

    /// `drag_ep` and `wheel_ep` (`via` for the log).
    fn ep_to(&mut self, e: f32, via: &str, now: Instant) -> f32 {
        let Some(d) = self.details.as_mut() else { return 0.0 };
        let len = d.episodes.len();
        let e = e.clamp(0.0, d.fit.max_line(len) as f32);
        let top = e.round() as usize;
        if top != d.ep_top {
            d.ep_top = top;
            // The focus into the lines wholly in view; none in view: it stays.
            if let Some((a, b)) = d.fit.rows_in_view(top, len) {
                d.ep_focus = d.ep_focus.clamp(a, b);
            }
            let f = d.ep_focus;
            self.log(now, format!("details {via} top={top} focus={f}"));
        }
        e
    }

    /// After a wheel scroll or a drag (`via`): when the focused row is fully out of view, the focus goes to the
    /// first fully visible row (`down`) or the last one, at the same place in the row (the last
    /// tile of a shorter row). The page does not scroll. A focus on the billboard goes the same
    /// way once the billboard is fully out of view; a focus on the top bar stays.
    fn focus_into_view(&mut self, down: bool, via: &str, now: Instant) {
        let (s, v) = (self.home.scroll, self.home.view_h);
        match self.home.head.focus {
            Some(Focus::Billboard(_)) if s >= home::BILLBOARD_H => {}
            Some(_) => return,
            None => {
                let f = self.home.focus;
                if row_y(self, f).is_none_or(|y| y + self.row_height(f) > s && y < s + v) {
                    return;
                }
            }
        }
        let rows: Vec<(usize, f32, f32)> = home_layout(self)
            .into_iter()
            .filter_map(|(l, y)| match l {
                Line::Row(r) => Some((r, y, self.row_height(r))),
                _ => None,
            })
            .collect();
        let pick = |want: &dyn Fn((f32, f32)) -> bool| if down { rows.iter().find(|r| want((r.1, r.2))) } else { rows.iter().rev().find(|r| want((r.1, r.2))) }.map(|r| r.0);
        let full = |(y, h): (f32, f32)| y >= s && y + h <= s + v;
        let part = |(y, h): (f32, f32)| y + h > s && y < s + v;
        let Some(ri) = pick(&full).or_else(|| pick(&part)) else { return };
        let col = self.home.rows.get(self.home.focus).map_or(0, |r| r.col);
        let r = &mut self.home.rows[ri];
        r.col = col.min(r.row.items.len().saturating_sub(1));
        self.home.focus = ri;
        self.home.head.focus = None;
        self.fit_col(ri);
        let c = self.home.rows[ri].col;
        self.log(now, format!("focus row={ri} col={c} via={via}"));
        if self.moved_sideways(ri) {
            self.maybe_more(ri, now);
        }
    }

    /// Row `ri` is not at its first card. Only such a row, or a sideways move, asks for more
    /// cards: not a row the focus or the page only passes (REQ-BRW-013).
    fn moved_sideways(&self, ri: usize) -> bool {
        self.home.rows.get(ri).is_some_and(|r| r.left > 0)
    }

    /// After a sideways move of row `i` (keys, wheel, arrows, drag and fling): ask for its next
    /// page when fewer than 2 screens of loaded cards are right of the view (REQ-BRW-013,
    /// `prefetch`). `left` is the target of the scroll animation, so a smooth scroll or a fling
    /// asks before it ends. The view at the last loaded card while the page is on its way: one
    /// `end wait` line. The `request` line gets ` queued` when the `Loader` queues the job
    /// (`row_submitted`).
    pub fn maybe_more(&mut self, i: usize, now: Instant) {
        if self.mixed_row(i) {
            self.mixed_more(i, now);
            return;
        }
        let vc = self.home.vis_cols.max(1);
        let Some(service) = self.home.rows.get(i).map(|r| r.service) else { return };
        // A Disney+ tab of the merged pages: its next cards come from the grid (UX-MERGED-PAGES).
        if self.home.rows[i].row.context == crate::browse_grid::GRID_TAB_CONTEXT {
            return self.grid_tab_more(i, now);
        }
        let start = self.rows_of(service).start;
        let Some(r) = self.home.rows.get_mut(i) else { return };
        let len = r.row.items.len();
        if r.loading && r.left + vc >= len && !r.end_wait {
            r.end_wait = true;
            self.log(now, format!("row={i} end wait"));
            return;
        }
        let Some(from) = r.next else { return };
        if !prefetch(r.left, vc, len, true, r.loading || r.failed) {
            return;
        }
        r.loading = true;
        r.asked = Some(now);
        r.end_wait = false;
        let ahead = ahead(r.left, vc, len);
        // The row job names the row by its index among the rows of its service: rows of
        // another service may come in before it while it runs.
        let (index, row) = (i - start, r.row.clone());
        let job = match self.nav.tab {
            None => Job::Row { service, index, row, from },
            Some(kind) => Job::PageRow { service, kind, index, row, from },
        };
        let key = job.row_key();
        self.send(job, false);
        self.log(now, format!("row={i} request from={from} ahead={ahead}"));
        if let Some(k) = key {
            self.req_lines.push((self.logs.len() - 1, k));
        }
    }

    /// Send the jobs of `out` to `loader`, after its waiting row jobs that are not needed any
    /// more went (`drop_stale_rows`; before: a new home request removes them without a line).
    pub fn submit_jobs(&mut self, loader: &mut Loader, now: Instant) {
        self.drop_stale_rows(loader, now);
        for (job, pgen) in std::mem::take(&mut self.out) {
            let key = job.row_key();
            let queued = loader.submit(job, pgen);
            if let Some(k) = key {
                self.row_submitted(k, queued);
            }
        }
        self.sync_mix();
    }

    /// The `Loader` took the row job of `key` (`Loader::submit`): its `request` line ends with
    /// ` queued` when the job waits (all rows together, TD-LOADER-STALE).
    fn row_submitted(&mut self, key: RowKey, queued: bool) {
        let Some(i) = self.req_lines.iter().position(|(_, k)| *k == key) else { return };
        let (line, _) = self.req_lines.remove(i);
        if queued && let Some(l) = self.logs.get_mut(line) {
            l.push_str(" queued");
        }
    }

    /// The log lines not yet printed. The `request` lines are final: take them after the jobs
    /// went to the `Loader`.
    pub fn take_logs(&mut self) -> Vec<String> {
        self.req_lines.clear();
        std::mem::take(&mut self.logs)
    }

    /// A waiting row job is still needed (TD-LOADER-STALE): its generation is the current one,
    /// its tab is shown, and the browse view is shown (`away` false).
    fn row_wanted(&self, job: &Job, pgen: u64) -> bool {
        !self.away && job.tab() == Some(self.nav.tab) && pgen == self.generation(Self::gen_key(job))
    }

    /// Drop the waiting row jobs that are not needed any more (`row_wanted`): after a page
    /// switch, a profile switch, or when the browse view is left (play). Runs at each
    /// `submit_jobs` (each frame), so every one of these times is covered. A running job is not
    /// stopped: its reply is applied or dropped by its generation as before. A dropped row of
    /// the current generation is not loading any more, so it asks again when it moves right
    /// past the threshold (also back on its tab). One log line when a job goes.
    fn drop_stale_rows(&mut self, loader: &mut Loader, now: Instant) {
        let dropped = loader.drop_stale(|j, g| self.row_wanted(j, g));
        if dropped.is_empty() {
            return;
        }
        self.log(now, format!("loader drop stale rows={}", dropped.len()));
        self.unmix();
        for (job, pgen) in dropped {
            let (Some(tab), Some((service, _, index))) = (job.tab(), job.row_key()) else { continue };
            if pgen != self.generation(Self::gen_key(&job)) {
                // A new home or page replaces the rows (or they are gone).
                continue;
            }
            self.with_tab(tab, |m| {
                m.unmix();
                if let Some((_, rs)) = m.service_row(service, index) {
                    rs.loading = false;
                    rs.end_wait = false;
                    rs.asked = None;
                }
            });
        }
    }

    /// Click on a home tile (or `click=<row>,<col>`): focus it and open its details.
    pub fn click_home(&mut self, row: usize, col: usize, now: Instant) {
        if self.page() != PageKind::Home || self.relogin.is_some() {
            return;
        }
        self.fix_mixed(row);
        let Some(r) = self.home.rows.get_mut(row) else { return };
        if col >= r.row.items.len() {
            return;
        }
        r.col = col;
        self.home.focus = row;
        self.home.moved = true;
        self.home.head.focus = None;
        self.ensure_visible();
        self.log_focus(now);
        self.open_focused(now);
    }

    /// Enter: open the focused title, or retry on an error page.
    pub fn enter(&mut self, now: Instant) {
        if self.relogin.is_some() {
            self.relogin_check("enter", now);
            return;
        }
        if let Some(s) = self.home.head.bar.take().filter(|_| self.page() == PageKind::Home) {
            self.open_relogin(s, None, now);
            return;
        }
        if self.page() == PageKind::Home && self.home.rows.is_empty() && self.home.sections.iter().any(|s| s.expired.is_some()) {
            self.relogin_key(now);
            return;
        }
        if self.failed() {
            self.retry("enter", now);
            return;
        }
        self.open_focused(now);
    }

    fn open_focused(&mut self, now: Instant) {
        match self.page() {
            PageKind::Home => {
                self.fix_mixed(self.home.focus);
                let h = &self.home;
                if let Some((service, t)) = h.rows.get(h.focus).and_then(|r| Some((r.service_at(r.col), r.row.items.get(r.col)?.clone()))) {
                    // A title of an expired service: the re-login screen (REQ-MSV-041).
                    if self.expired(service).is_some() {
                        self.open_relogin(service, Some(t), now);
                    } else {
                        self.open_details(service, t, now);
                    }
                }
            }
            PageKind::Search if self.search.filter_focus.is_some() => {
                if let Some(f) = self.search.filter_focus {
                    self.set_list_filter(f, now);
                }
            }
            PageKind::Search => match self.search.focus {
                Some(f) => {
                    if let Some((service, t)) = self.search.result(f) {
                        self.open_details(service, t, now);
                    }
                }
                // From the text field: the first result.
                None => self.search_move(Dir::Down, now),
            },
            // The season list and the cards (REQ-UX-085 (3), (4)).
            PageKind::Details if self.details.as_ref().is_some_and(|d| d.season_menu.is_some()) => self.season_menu_enter(now),
            PageKind::Details if self.details.as_ref().is_some_and(|d| d.season_focus) => self.season_menu_open(now),
            PageKind::Details if self.details.as_ref().is_some_and(|d| d.card_focus.is_some()) => self.card_enter(now),
            PageKind::Details if self.details.as_ref().is_some_and(|d| d.row_focus() && d.remind_focus) => self.details_remind_press(now),
            PageKind::Details if self.details.as_ref().is_some_and(|d| d.list_focus) => self.details_list_press(now),
            PageKind::Details if self.details.as_ref().is_some_and(|d| d.trailer_focus) => self.trailer_press(now),
            PageKind::Details if self.details.as_ref().is_some_and(|d| d.more_focus) => self.more_press(now),
            PageKind::Details if self.details.as_ref().is_some_and(|d| d.link_focus.is_some()) => self.link_enter(now),
            PageKind::Details => self.request_play(None, now),
            PageKind::Person => self.person_enter(now),
        }
    }

    /// Play the movie of the details page, or episode `ep` (default: the focused one) of the show.
    pub fn request_play(&mut self, ep: Option<usize>, now: Instant) {
        self.play_unattended = 0;
        let Some(service) = self.details.as_ref().map(|d| d.key.service) else { return };
        if self.play_refused(service, now) {
            return;
        }
        let Some(d) = self.details.as_mut() else { return };
        let title = d.key.clone();
        let direct = if d.direct { " direct=true" } else { "" };
        let id = if d.item.kind == Kind::Show {
            let i = ep.unwrap_or(d.ep_focus);
            let Some(e) = d.episodes.get(i).filter(|_| d.ep_load == Some(Load::Ready)) else {
                self.log(now, "play: no episode to play yet");
                return;
            };
            // An unreleased episode does not play, no request, no change on the page (REQ-UX-071).
            if e.unreleased {
                let line = format!("episode unavailable id={}", e.id);
                self.log(now, line);
                return;
            }
            let id = key(d.key.service, &e.id);
            if d.ep_focus != i {
                d.ep_focus = i;
                self.log(now, format!("focus page=details episode={i}"));
            }
            id
        } else {
            title.clone()
        };
        self.log(now, format!("play request id={} title={}{direct}", id.id, title.id));
        self.play = Some(PlayReq { id, title, trailer: false });
    }

    /// A play of `service` is not allowed in this run (`play_only`, DEF-LEASE-SVC-GUARD): the line
    /// `[play] refused service=<service> only=<value>`, the notice, and a direct play goes back
    /// to the home page (`after_direct`). No play request.
    pub(crate) fn play_refused(&mut self, service: ServiceId, now: Instant) -> bool {
        let Err(e) = crate::playguard::check(self.play_only.as_deref(), service.name()) else { return false };
        self.logs.push(e.log_line());
        self.notice = Some((e.message(), now));
        self.after_direct(now);
        true
    }

    /// What the progress reports need about `req` (B4-WIRE), from the details page: catalog ids,
    /// and the start position (REQ-BRW-023). Movie: the details bookmark, else the bookmark of
    /// the opened item ("continue watching"). Episode: its own bookmark. Both: from 0 when
    /// watched (`playreport::start_position_s`: credits and runtime, B4-FIX N5).
    /// The reports are Netflix's: `video_id` is the Netflix id of `req.id` (0 for another service).
    pub fn play_title(&self, req: &PlayReq) -> playreport::Title {
        let mut t = playreport::Title { video_id: req.id.netflix_id().unwrap_or_default(), ..Default::default() };
        let Some(d) = self.details.as_ref() else { return t };
        let data = d.data.as_ref();
        t.track_id = data.and_then(|x| x.track_id);
        t.request_id = data.and_then(|x| x.request_id.clone());
        t.start_s = if req.id == req.title {
            d.movie_start_s()
        } else {
            let e = d.episodes.iter().find(|e| key(d.key.service, &e.id) == req.id);
            playreport::start_position_s(e.and_then(|e| e.bookmark_s), e.and_then(|e| e.credits_offset_s), e.and_then(|e| e.runtime_s))
        };
        t
    }

    /// The start of episode `req` played as the next episode (REQ-UX-036): its bookmark when it
    /// is valid, else the seamless start of `seamless` (`(next id, ms)` of the episode before)
    /// when it names `req` and `next` (not a pick in the episode panel), else 0
    /// (`playreport::next_start`).
    pub fn next_start(&self, req: &PlayReq, seamless: Option<(&str, u64)>, next: bool) -> playreport::Start {
        let e = self.details.as_ref().and_then(|d| d.episodes.iter().find(|e| key(d.key.service, &e.id) == req.id));
        let bookmark = e.and_then(|e| e.bookmark_s);
        let watched = playreport::start_position_s(bookmark, e.and_then(|e| e.credits_offset_s), e.and_then(|e| e.runtime_s)) == 0;
        playreport::next_start(bookmark, watched, seamless, &req.id.id, next)
    }

    /// The episodes for the playing screen of `req` (UX-NEXT): the season of the details page
    /// (where `req` was picked), the position of `req` in it, and its credits position. None
    /// for a movie. Only data already on the page (no new request).
    pub fn play_episodes(&self, req: &PlayReq, unattended: u32) -> Option<crate::player_next::Episodes> {
        use crate::player_next::{EpisodeItem, Episodes};
        let d = self.details.as_ref()?;
        if req.id == req.title || d.ep_load != Some(Load::Ready) {
            return None;
        }
        let current = d.episodes.iter().position(|e| key(d.key.service, &e.id) == req.id)?;
        let name = |i| details::season_name(d, i);
        Some(Episodes {
            season: name(d.season).unwrap_or_default(),
            list: d.episodes.iter().map(|e| EpisodeItem { number: e.number, title: e.title.clone(), runtime_s: e.runtime_s, unreleased: e.unreleased_label() }).collect(),
            current,
            next_season: name(d.season + 1),
            credits_s: d.episodes[current].credits_offset_s,
            late_credits: Default::default(),
            unattended,
        })
    }

    /// The intro of `req` (UX-SKIP, REQ-UX-030), for the "跳過片頭" button: the movie's
    /// `Details::intro_s`, or the episode's. Only data already on the page (no new request).
    pub fn play_intro(&self, req: &PlayReq) -> Option<(u32, u32)> {
        let d = self.details.as_ref()?;
        if req.id == req.title {
            return d.data.as_ref()?.intro_s;
        }
        d.episodes.iter().find(|e| key(d.key.service, &e.id) == req.id)?.intro_s
    }

    /// The recap of `req` (UX-SKIP-RECAP-NF, REQ-UX-037): as `play_intro`, `recap_s`.
    pub fn play_recap(&self, req: &PlayReq) -> Option<(u32, u32)> {
        let d = self.details.as_ref()?;
        if req.id == req.title {
            return d.data.as_ref()?.recap_s;
        }
        d.episodes.iter().find(|e| key(d.key.service, &e.id) == req.id)?.recap_s
    }

    /// The player closed with an episode to play (UX-NEXT): play it like a pick on this page.
    /// The next season: load its episodes first (the request of a season pick), then play its
    /// first episode. `unattended`: the count for that episode (`NextPlay::unattended`).
    pub fn play_next(&mut self, pick: crate::player_next::NextPick, unattended: u32, now: Instant) {
        use crate::player_next::NextPick;
        let Some(d) = self.details.as_ref() else { return };
        match pick {
            NextPick::Episode(i) => {
                self.log(now, format!("play next episode index={i}"));
                self.request_play(Some(i), now);
                if self.play.is_some() {
                    self.play_unattended = unattended;
                }
            }
            NextPick::NextSeason => {
                let s = d.season + 1;
                if s >= d.seasons.len() {
                    return;
                }
                self.log(now, format!("play next season index={s} episode=0 (after its episodes load)"));
                self.play_season_first(s, unattended, now);
            }
        }
    }

    /// Load the episodes of season `s`, then play its first one (`play_first`).
    pub fn play_season_first(&mut self, s: usize, unattended: u32, now: Instant) {
        self.select_season(s, now);
        self.play_first = Some((s, 0, unattended));
    }

    /// The name of the episode `pick` plays, for the transition screen (REQ-UX-035): the
    /// control bar text (title, season and episode, episode name). The next season: its first
    /// episode, without a name (its episodes are not loaded yet).
    pub fn next_label(&self, pick: crate::player_next::NextPick) -> String {
        use crate::player_next::NextPick;
        let Some(d) = self.details.as_ref() else { return String::new() };
        let name = d.data.as_ref().map_or(&d.item.title, |x| &x.title);
        let mut t = ui::BarTitle::movie(name.clone());
        match pick {
            NextPick::Episode(i) => {
                if let Some(e) = d.episodes.get(i) {
                    t.season = Some(e.season);
                    t.episode = Some(e.number);
                    t.episode_title = Some(e.title.clone());
                }
            }
            NextPick::NextSeason => {
                if let Some(s) = d.seasons.get(d.season + 1) {
                    t.season = Some(s.number);
                    t.episode = Some(1);
                }
            }
        }
        t.text()
    }

    /// Control bar text of `req` (REQ-UX-020): the details page's title, and for an episode
    /// its season, number and name from the episode list. Data already loaded only.
    pub fn bar_title(&self, req: &PlayReq) -> ui::BarTitle {
        let Some(d) = self.details.as_ref() else { return ui::BarTitle::default() };
        let name = d.data.as_ref().map_or(&d.item.title, |x| &x.title);
        let mut t = ui::BarTitle::movie(name.clone());
        if req.id != req.title
            && let Some(e) = d.episodes.iter().find(|e| key(d.key.service, &e.id) == req.id)
        {
            t.season = Some(e.season);
            t.episode = Some(e.number);
            t.episode_title = Some(e.title.clone());
        }
        t
    }

    /// Back on the details page after a playback (or a cancelled or failed start): read the
    /// details again (the cache was cleared by `Source::after_play`). Page, season and focus
    /// stay as they were. A direct play (`DetailsState::direct`): back on the home page as it
    /// was, its details dropped; from a 選集 card (UX-DETAIL-COLLECTION): back on the details page
    /// it was played from.
    pub fn after_play(&mut self, now: Instant) {
        if self.details.as_ref().is_some_and(|d| d.direct) {
            let id = self.drop_direct();
            if self.direct_resume(&id, now) {
                return;
            }
            self.log(now, format!("page=home back from play id={id} top={}", self.home.top));
            self.log_focus(now);
            return;
        }
        self.after_play_next(now);
    }

    /// `after_play` when the next episode plays from here (UX-NEXT): the details stay, also those
    /// of a direct play (the next episode reads them), and are read again.
    pub fn after_play_next(&mut self, now: Instant) {
        let Some(d) = self.details.as_mut() else { return };
        let id = d.key.clone();
        d.since = now;
        let line = if d.direct {
            format!("details kept for the next episode id={} (direct)", id.id)
        } else {
            format!("page=details back from play id={} season={} episode={}", id.id, d.season, d.ep_focus)
        };
        self.log(now, line);
        self.send(Job::Details(id), false);
    }

    /// A start of a direct play failed: back on the home page (`after_play`). Else nothing.
    pub fn after_direct(&mut self, now: Instant) {
        if self.details.as_ref().is_some_and(|d| d.direct) {
            self.after_play(now);
        }
    }

    /// A direct play waits for its details (and episodes) or for the app to take its request:
    /// the loading screen, not the page (REQ-UX-070).
    pub fn direct_wait(&self) -> bool {
        self.details.as_ref().is_some_and(|d| d.direct) && (self.home.head.play_pending.is_some() || self.play.is_some())
    }

    /// `Esc` while a direct play waits for its details: no play, the home page as it was.
    pub fn direct_cancel(&mut self, now: Instant) {
        if !self.direct_wait() {
            return;
        }
        let id = self.drop_direct();
        self.log(now, format!("play direct cancel id={id}"));
        self.direct_resume(&id, now);
    }

    /// After `drop_direct`: a direct play of a 選集 card (UX-DETAIL-COLLECTION) came from a details
    /// page, which waits under it (`details_prev`): it comes back as it was. Returns whether it did.
    fn direct_resume(&mut self, id: &str, now: Instant) -> bool {
        if self.details.is_some() || self.page() != PageKind::Details || self.details_prev.is_empty() {
            return false;
        }
        self.log(now, format!("page=details back from play id={id}"));
        self.details_resume(now);
        true
    }

    /// Drop the details of a direct play (and its requests in flight). Returns its id.
    fn drop_direct(&mut self) -> String {
        self.bump(Slot::Details);
        self.bump(Slot::Episodes);
        self.home.head.play_pending = None;
        self.play = None;
        self.play_first = None;
        self.details.take().map(|d| d.key.id).unwrap_or_default()
    }

    /// Back on the details page under the one closed (UX-DETAIL-SIMILAR): it comes back with its
    /// season, focus and sections. Requests of the closed page not sent yet are dropped; a part
    /// of the page under it that was still loading is asked for again (its reply was dropped by
    /// the generation of the page over it).
    pub(crate) fn details_resume(&mut self, now: Instant) {
        self.out.retain(|(j, _)| !matches!(j.slot(), Slot::Details | Slot::Episodes));
        let Some(mut d) = self.details_prev.pop() else { return };
        let k = d.key.clone();
        let (details, seasons, episodes) = (d.load == Load::Loading, d.seasons_load == Some(Load::Loading), d.ep_load == Some(Load::Loading));
        let season = d.seasons.get(d.season).map(|s| key(d.key.service, &s.id));
        if episodes {
            d.episodes.clear();
        }
        let similars = d.similar.resume();
        let card = d.card_focus;
        self.details = Some(d);
        self.log(now, format!("page=details resume id={}", k.id));
        // The keyboard focus on the card it left from (REQ-UX-085 (3)).
        if let Some((c, i)) = card {
            self.log(now, format!("details focus={} index={i}", c.name()));
        }
        if details {
            self.send(Job::Details(k.clone()), false);
        }
        if seasons {
            self.send(Job::Seasons(k.clone()), false);
        }
        if let Some(season) = season.filter(|_| episodes && !seasons) {
            self.send(Job::Episodes { season, from: 0 }, false);
        }
        if similars {
            self.send(Job::Similars(k), false);
        }
    }

    pub fn open_details(&mut self, service: ServiceId, t: TitleRef, now: Instant) {
        let (id, show) = self.load_details(service, t, false, now);
        self.anim.begin_open(self.page() == PageKind::Details, service == ServiceId::Disney);
        self.stack.push(PageKind::Details);
        self.log(now, format!("page=details open id={} kind={}", id.id, if show { "show" } else { "movie" }));
    }

    /// Read the details of `t` (and the seasons of a show) into `details`; `direct`: for a
    /// direct play, not shown. Returns its key and whether it is a show.
    pub(crate) fn load_details(&mut self, service: ServiceId, t: TitleRef, direct: bool, now: Instant) -> (TitleKey, bool) {
        self.play_first = None;
        self.home.head.play_pending = None;
        self.bump(Slot::Details);
        self.bump(Slot::Episodes);
        let id = key(service, &t.id);
        let show = t.kind == Kind::Show;
        self.details = Some(DetailsState {
            key: id.clone(),
            item: t,
            since: now,
            load: Load::Loading,
            data: None,
            seasons: Vec::new(),
            seasons_load: show.then_some(Load::Loading),
            season: 0,
            episodes: Vec::new(),
            ep_load: None,
            ep_since: now,
            ep_focus: 0,
            ep_top: 0,
            fit: details::PageFit::default(),
            pick: None,
            auto_season: true,
            own_current: None,
            auto_next: false,
            list_focus: false,
            remind_focus: false,
            trailer_focus: false,
            direct,
            similar: crate::browse_similar::Similars::NotAsked,
            modal: None,
            trailers: Vec::new(),
            trailer_at: 0,
            more_focus: false,
            season_focus: false,
            season_menu: None,
            card_focus: None,
            link_focus: None,
            link_rects: Vec::new(),
        });
        self.send(Job::Details(id.clone()), false);
        if show {
            // The current episode (REQ-UX-067, 077): the cache of the cards (lead decision 112),
            // asked for only when the cards have not asked yet, and not for a direct play (the
            // page is not shown).
            if !direct {
                self.want_current(service, vec![id.id.clone()], "details", now);
            }
            self.send(Job::Seasons(id.clone()), false);
        }
        (id, show)
    }

    pub fn select_season(&mut self, i: usize, now: Instant) {
        self.play_first = None;
        let Some(d) = self.details.as_mut() else { return };
        let Some(s) = d.seasons.get(i) else { return };
        let (id, number) = (key(d.key.service, &s.id), s.number);
        d.season = i;
        d.episodes.clear();
        d.ep_load = Some(Load::Loading);
        d.ep_since = now;
        d.ep_focus = 0;
        // The page stays, at most where the "集數" heading shows (UX-DETAIL-EPROWS).
        d.ep_top = d.ep_top.min(d.fit.heading_line());
        self.log(now, format!("season index={i} number={number}"));
        self.send(Job::Episodes { season: id, from: 0 }, true);
    }

    fn details_move(&mut self, dir: Dir, now: Instant) {
        let Some(d) = self.details.as_mut() else { return };
        // The open season list, then the card grid (REQ-UX-085 (2), (4)): the arrows stay in it.
        if d.season_menu.is_some() {
            self.season_menu_step(dir);
            return;
        }
        if d.card_focus.is_some() {
            self.card_step(dir, now);
            return;
        }
        // On a link: `←` `→` move to the next one (REQ-UX-087 (5)); `↑` `↓` as on 更多.
        if d.link_focus.is_some() && matches!(dir, Dir::Left | Dir::Right) {
            self.link_step(dir == Dir::Right, now);
            return;
        }
        match dir {
            Dir::Left | Dir::Right => {
                // On a trailer item (UX-TRAILER-LIST): the item before or after it.
                if d.trailer_focus {
                    self.trailer_step(dir == Dir::Right, now);
                    return;
                }
                // The button row first (REQ-UX-079): on 我的清單, or no season to switch.
                if d.list_focus || d.remind_focus || d.seasons.len() < 2 {
                    self.details_side(dir, now);
                    return;
                }
                let i = if dir == Dir::Left { d.season.saturating_sub(1) } else { (d.season + 1).min(d.seasons.len() - 1) };
                if i != d.season {
                    self.select_season(i, now);
                }
            }
            Dir::Up | Dir::Down => {
                // On the season list (closed): no episode pick (design 4).
                if d.episodes.is_empty() || d.season_focus {
                    return;
                }
                d.ep_focus = if dir == Dir::Up { d.ep_focus.saturating_sub(1) } else { (d.ep_focus + 1).min(d.episodes.len() - 1) };
                d.show_focus();
                let f = d.ep_focus;
                self.log(now, format!("focus page=details episode={f}"));
            }
        }
    }

    /// The merged list of the search results follows the mode and the services (UX-MERGED-LIST,
    /// REQ-MSV-074): the cards of both services in one order. A service that comes later fills
    /// in after the shown cards (`merge::settle`). Runs at every `sync_mix`; cheap.
    pub(crate) fn search_sync(&mut self) {
        let merged = self.view_mode == crate::browse_settings::ViewMode::Merged && self.search.groups.len() > 1;
        let s = &mut self.search;
        if s.merged != merged {
            s.merged = merged;
            s.focus = None;
            s.top = 0;
            s.filter_focus = None;
            s.order.clear();
            s.since = None;
            s.last_log = None;
        }
        s.filter = self.list_filter;
        if !merged {
            return;
        }
        let ids = |svc: ServiceId| -> Vec<(ServiceId, String)> { s.groups.iter().find(|g| g.service == svc).map_or_else(Vec::new, |g| g.results.iter().map(|t| (svc, t.id.clone())).collect()) };
        let (a, b) = (ids(ServiceId::Netflix), ids(ServiceId::Disney));
        // The user is on the results, or they showed a moment: the cards stay in place.
        let settled = s.focus.is_some() || s.since.is_some_and(|t| t.elapsed() >= home::MIX_GRACE);
        let order = crate::merge::settle(&s.order, a, b, settled);
        if order != s.order {
            s.order = order;
        }
        if s.since.is_none() && !s.order.is_empty() {
            s.since = Some(Instant::now());
        }
        let items = s.order.iter().filter(|(svc, _)| s.filter.allows(*svc)).count();
        let sig = (s.filter, items);
        if items > 0 && s.last_log != Some(sig) {
            s.last_log = Some(sig);
            self.logs.push(format!("[ui] merged list page=search filter={} items={items}", sig.0.name()));
        }
    }

    /// Arrow keys on the search page. The results are a grid per group; up and down go on to
    /// the nearest row of the group above or below that has results (same column, or its
    /// last tile). Up from the first row of the first group goes to the text field.
    fn search_move(&mut self, dir: Dir, now: Instant) {
        // The filter of the merged list, between the text field and the results.
        if let Some(f) = self.search.filter_focus {
            match dir {
                Dir::Left | Dir::Right => {
                    let n = f.neighbour(dir == Dir::Right);
                    self.search.filter_focus = Some(n);
                    self.log(now, format!("focus page=search filter={}", n.name()));
                    return;
                }
                Dir::Up => {
                    self.search.filter_focus = None;
                    self.log(now, "focus page=search field");
                    return;
                }
                Dir::Down => self.search.filter_focus = None,
            }
        } else if self.search.focus.is_none() && dir == Dir::Down && self.search.filter_shown() {
            let f = self.list_filter;
            self.search.filter_focus = Some(f);
            self.log(now, format!("focus page=search filter={}", f.name()));
            return;
        }
        let shown = self.search.shown();
        let lens: Vec<usize> = shown.iter().map(|g| g.results.len()).collect();
        let titles: Vec<&'static str> = shown.iter().map(|g| g.title.map_or("merged", |s| s.name())).collect();
        drop(shown);
        let s = &mut self.search;
        let cols = s.cols.max(1);
        let with = |g: &usize| lens[*g] > 0;
        let next = match (s.focus, dir) {
            (None, Dir::Down) => match (0..lens.len()).find(with) {
                Some(g) => Some((g, 0)),
                None => return,
            },
            (None, _) => return,
            (Some((g, i)), Dir::Up) if i >= cols => Some((g, i - cols)),
            (Some((g, i)), Dir::Up) => (0..g).rev().find(with).map(|h| (h, ((lens[h] - 1) / cols * cols + i % cols).min(lens[h] - 1))),
            (Some((g, i)), Dir::Down) if i / cols < lens[g].saturating_sub(1) / cols => Some((g, (i + cols).min(lens[g] - 1))),
            (Some((g, i)), Dir::Down) => Some((g + 1..lens.len()).find(with).map_or((g, i), |h| (h, (i % cols).min(lens[h] - 1)))),
            (Some((g, i)), Dir::Left) => Some((g, if i % cols > 0 { i - 1 } else { i })),
            (Some((g, i)), Dir::Right) => Some((g, if i % cols + 1 < cols && i + 1 < lens[g] { i + 1 } else { i })),
        };
        if next.is_none() && dir == Dir::Up && s.focus.is_some() && s.filter_shown() {
            // Up from the first row of the results: the filter.
            s.focus = None;
            s.top = 0;
            s.filter_focus = Some(self.list_filter);
            let f = self.list_filter;
            self.log(now, format!("focus page=search filter={}", f.name()));
            return;
        }
        s.focus = next;
        match next {
            Some((g, i)) => {
                let all = search_all(s);
                if let Some(li) = all.iter().position(|l| *l == SLine::Row(g, i / cols))
                    && li < s.top
                {
                    // Show the group title with its first row.
                    s.top = if li > 0 && all[li - 1] == SLine::Title(g) { li - 1 } else { li };
                }
                let line = format!("focus page=search service={} row={} col={}", titles[g], i / cols, i % cols);
                self.log(now, line);
            }
            None => {
                s.top = 0;
                self.log(now, "focus page=search field");
            }
        }
    }

    pub fn open_search(&mut self, now: Instant) {
        // Another page: the 瀏覽 menu of the top bar closes (review F2 of #271).
        self.menu_close("page", now);
        if self.page() == PageKind::Search {
            return;
        }
        self.bump_search();
        self.search = SearchState::new();
        self.search_sync();
        self.stack.push(PageKind::Search);
        self.log(now, "page=search open");
    }

    /// Text field changed.
    pub fn search_edit(&mut self, text: String, now: Instant) {
        // Typing closes the 瀏覽 menu (review F3 of #271): the next Enter is the search's.
        if text != self.search.text {
            self.menu_close("text", now);
        }
        self.search.text = text;
        self.search.last_edit = Some(now);
    }

    /// Esc or the back button. A details page first runs its close animation (UX-DETAIL-ANIM):
    /// `back_now` pops it when that is over.
    pub fn back(&mut self, now: Instant) {
        if self.page() == PageKind::Details && self.stack.len() > 1 && self.details.as_ref().is_some_and(|d| !d.direct) && self.anim.begin_close(self.details.as_ref().is_some_and(|d| d.key.service == ServiceId::Disney)) {
            return;
        }
        self.back_now(now);
    }

    /// `back` without the animation.
    pub fn back_now(&mut self, now: Instant) {
        if self.stack.len() < 2 {
            return;
        }
        // A genre page is a `Home` entry of the stack (UX-DETAIL-LINKS).
        let genre = self.links.is_genre_at(self.stack.len());
        let left = self.stack.pop().unwrap_or(PageKind::Home);
        match left {
            PageKind::Details => {
                self.bump(Slot::Details);
                self.bump(Slot::Episodes);
                self.anim.pop_origin();
                self.details = None;
                self.play_when_ready = None;
                // The details page under it (UX-DETAIL-SIMILAR) comes back as it was.
                if self.stack.last() == Some(&PageKind::Details) {
                    self.details_resume(now);
                }
            }
            PageKind::Search => {
                self.bump_search();
                self.search = SearchState::new();
            }
            PageKind::Home if genre => self.genre_closed(now),
            PageKind::Home => {}
            PageKind::Person => self.person_closed(now),
        }
        let page = self.page();
        let top = if page == PageKind::Home { format!(" top={}", self.home.top) } else { String::new() };
        self.log(now, format!("page={} back{top}", page.name()));
        if page == PageKind::Home {
            self.log_focus(now);
        }
    }

    /// Enter retries (instead of opening a title): the page has a failed part and nothing to open.
    pub fn failed(&self) -> bool {
        match self.page() {
            // A failed section with no other rows to open: Enter retries.
            PageKind::Home => self.home.rows.is_empty() && self.any_failed(),
            PageKind::Details => self.any_failed(),
            // A failed group and no result to open.
            PageKind::Search => self.any_failed() && self.search.groups.iter().all(|g| g.results.is_empty()),
            PageKind::Person => false,
        }
    }

    /// The page has a failed part that `retry` sends again (the `F5` key, review N2, REQ-UX-050):
    /// a home section, a part of the details page, or a search group.
    pub fn any_failed(&self) -> bool {
        match self.page() {
            PageKind::Home => self.home.sections.iter().any(|s| matches!(s.load, Load::Failed(_))),
            PageKind::Details => self.details.as_ref().is_some_and(|d| {
                matches!(d.load, Load::Failed(_)) || matches!(d.seasons_load, Some(Load::Failed(_))) || matches!(d.ep_load, Some(Load::Failed(_)))
            }),
            PageKind::Search => self.search.groups.iter().any(|g| matches!(g.load, Load::Failed(_))),
            PageKind::Person => false,
        }
    }

    /// The retry button (or Enter on an error page): send the failed requests again.
    pub fn retry(&mut self, via: &str, now: Instant) {
        let page = self.page();
        self.log(now, format!("retry page={} via={via}", page.name()));
        match page {
            PageKind::Home => {
                let mut failed = Vec::new();
                for s in self.home.sections.iter_mut().filter(|s| matches!(s.load, Load::Failed(_))) {
                    s.load = Load::Loading;
                    s.since = now;
                    failed.push(s.service);
                }
                for s in failed {
                    match self.nav.tab {
                        None => self.send(Job::Home(s), true),
                        Some(kind) => self.send(Job::Page { service: s, kind }, false),
                    }
                }
            }
            PageKind::Details => {
                let Some(d) = self.details.as_mut() else { return };
                let id = d.key.clone();
                let mut jobs = Vec::new();
                if matches!(d.load, Load::Failed(_)) {
                    d.load = Load::Loading;
                    d.since = now;
                    jobs.push(Job::Details(id.clone()));
                }
                if matches!(d.seasons_load, Some(Load::Failed(_))) {
                    d.seasons_load = Some(Load::Loading);
                    jobs.push(Job::Seasons(id));
                }
                let ep = matches!(d.ep_load, Some(Load::Failed(_))).then_some(d.season);
                for j in jobs {
                    self.send(j, false);
                }
                if let Some(i) = ep {
                    self.select_season(i, now);
                }
            }
            PageKind::Search => {
                // Only the failed groups; the others keep their results.
                let Some(term) = self.search.sent.clone() else { return };
                let mut failed = Vec::new();
                for g in self.search.groups.iter_mut().filter(|g| matches!(g.load, Load::Failed(_))) {
                    g.load = Load::Loading;
                    g.since = now;
                    failed.push(g.service);
                }
                for service in failed {
                    self.log(now, format!("search send term_len={} service={}", term.chars().count(), service.name()));
                    self.send(Job::Search { service, term: term.clone() }, true);
                }
            }
            // A person page has nothing that fails after it is open.
            PageKind::Person => {}
        }
    }

    /// Search `term` in every service at once (REQ-MSV-010): one job per service, each on its
    /// own lane, each shown when it comes back.
    fn send_search(&mut self, term: String, now: Instant) {
        let services = self.services();
        self.search.sent = Some(term.clone());
        self.search.focus = None;
        self.search.top = 0;
        self.search.groups = services.iter().map(|&service| SearchGroup { service, load: Load::Loading, results: Vec::new(), since: now }).collect();
        // The merged list starts again; the filter stays (REQ-MSV-074).
        self.search.order.clear();
        self.search.since = None;
        self.search.last_log = None;
        self.search.filter_focus = None;
        self.search_sync();
        // Length only: the term itself may be personal data.
        let names: Vec<&str> = services.iter().map(|s| s.name()).collect();
        self.log(now, format!("search send term_len={} services={}", term.chars().count(), names.join(",")));
        for service in services {
            self.send(Job::Search { service, term: term.clone() }, true);
        }
    }

    /// Timers: the search debounce. Returns the time until the next timer, if any.
    pub fn tick(&mut self, now: Instant) -> Option<Duration> {
        if self.page() != PageKind::Search {
            return None;
        }
        let at = self.search.last_edit?;
        let due = at + DEBOUNCE;
        if now < due {
            return Some(due - now);
        }
        self.search.last_edit = None;
        let term = self.search.text.trim().to_string();
        if term.is_empty() {
            self.bump_search();
            self.search.sent = None;
            self.search.groups.clear();
            self.search.focus = None;
            self.search.top = 0;
        } else if self.search.sent.as_deref() != Some(term.as_str()) {
            self.send_search(term, now);
        }
        None
    }
}

// ---------------------------------------------------------------------------------------------
// Page parts shared with `browse_details`

pub(crate) fn status(ui: &egui::Ui, area: Rect, msg: &str) {
    ui.painter().text(area.center(), Align2::CENTER_CENTER, msg, FontId::proportional(FONT_STATUS), DIM);
}

/// Message and retry button. Returns true when the button was clicked.
pub(crate) fn error_box(ui: &mut egui::Ui, area: Rect, msg: &str) -> bool {
    let p = ui.painter();
    let g = p.layout(format!("載入失敗：{msg}"), FontId::proportional(FONT_ERROR), Color32::WHITE, area.width() * 0.7);
    let top = area.center().y - g.size().y - 12.0;
    p.galley(Pos2::new(area.center().x - g.size().x / 2.0, top), g, Color32::WHITE);
    let b = Rect::from_center_size(Pos2::new(area.center().x, area.center().y + 30.0), RETRY_BUTTON);
    ui.put(b, egui::Button::new(egui::RichText::new("重試（F5）").size(FONT_RETRY_BUTTON))).clicked()
}

// ---------------------------------------------------------------------------------------------
// Home layout (M1; no egui: unit tested)

/// One line of the home page, top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// The title of section `i` (`HomeState::sections`).
    Title(usize),
    /// Section `i` has no rows: loading, failed or empty.
    Status(usize),
    /// The "登入已失效" bar of the expired section `i`, under its title (UX-RELOGIN-VISIBLE).
    Expired(usize),
    /// The tab bar of the grid page of section `i` (UX-NAV-DSN-GRID).
    Tabs(usize),
    /// Row `i` of `HomeState::rows`.
    Row(usize),
}

impl Line {
    /// The height of the line in `m`: a row is `row_h` high (`HomeState::row_h`), a line of grid
    /// cards `grid_h`.
    pub(crate) fn height(self, m: &Model) -> f32 {
        match self {
            Line::Title(_) => SECTION_H,
            Line::Status(_) => SECTION_BOX_H,
            Line::Expired(_) => EXPIRED_BAR_H,
            Line::Tabs(_) => crate::theme::grid::TABS_H,
            Line::Row(r) => m.row_height(r),
        }
    }
}

/// Every line of the home page with its top in page points (0 is the page top). The
/// billboard (UX-HOME) is above the first line. A section title shows above the first row of
/// its section; a section without rows has a status line.
pub fn home_layout(m: &Model) -> Vec<(Line, f32)> {
    let h = &m.home;
    let merged = m.merged_home();
    let grid = m.lang_grid();
    let mut y = PAGE_PAD + if h.head.shown().is_some() { home::BILLBOARD_H } else { 0.0 };
    let mut all = Vec::new();
    let mut seq: Vec<Line> = Vec::new();
    if m.merged_pages() {
        seq = merged_page_lines(m);
    } else {
        for (si, sec) in h.sections.iter().enumerate() {
            let range = m.rows_of(sec.service);
            // The merged home has no service section: a section with rows and a valid login has no
            // title (UX-MERGED-MODE). A section without rows or with an expired login keeps it:
            // its status, error or "重新登入" bar must say which service it is.
            let mixed_out = merged && range.is_empty() && m.mixed_service(sec.service);
            let titled = (!merged || range.is_empty() || sec.expired.is_some()) && !(mixed_out && sec.expired.is_none());
            if titled {
                seq.push(Line::Title(si));
            }
            // An expired section has the bar under its title, with or without rows; the bar also
            // says what a status line would (UX-RELOGIN-VISIBLE).
            if m.bar_on(sec) {
                seq.push(Line::Expired(si));
            }
            // A grid page: the tab bar is under the title, also while the tab has no card.
            if h.head.grids.contains_key(&sec.service) {
                seq.push(Line::Tabs(si));
            }
            if range.is_empty() && sec.expired.is_none() && !mixed_out {
                seq.push(Line::Status(si));
            }
            seq.extend(range.map(Line::Row));
        }
    }
    for l in seq {
        all.push((l, y));
        y += l.height(m);
        // The language page (UX-NAV-LANG): room under its 2 buttons for an open card.
        if grid && matches!(l, Line::Title(_)) {
            y += crate::netflix_lang::head_gap(h.grid_h);
        }
    }
    all
}

/// The lines of the 節目 and 電影 pages in merged mode (UX-MERGED-PAGES, REQ-MSV-075): the heading
/// of the genre feed, then the rows of the services in turn (the first row of the first service
/// first). A service with no rows has its title and status under the rows.
fn merged_page_lines(m: &Model) -> Vec<Line> {
    let h = &m.home;
    let (mut head, mut tail, mut groups) = (Vec::new(), Vec::new(), Vec::new());
    for (si, sec) in h.sections.iter().enumerate() {
        let range = m.rows_of(sec.service);
        let mut own = Vec::new();
        // The heading of a genre feed (the page name and the 類型 button) is the heading of the page.
        if h.head.feeds.contains_key(&sec.service) || range.is_empty() || sec.expired.is_some() {
            own.push(Line::Title(si));
        }
        if m.bar_on(sec) {
            own.push(Line::Expired(si));
        }
        if range.is_empty() && sec.expired.is_none() {
            own.push(Line::Status(si));
        }
        if range.is_empty() { tail.extend(own) } else { head.extend(own) }
        groups.push(range.collect::<Vec<usize>>());
    }
    let order = groups.into_iter().fold(Vec::new(), crate::merge::interleave);
    head.into_iter().chain(order.into_iter().map(Line::Row)).chain(tail).collect()
}

/// Top of row `ri` in page points.
fn row_y(m: &Model, ri: usize) -> Option<f32> {
    home_layout(m).into_iter().find(|&(l, _)| l == Line::Row(ri)).map(|(_, y)| y)
}

/// The lines of the home page at least partly in view (`HomeState::scroll`, `view_h`), each
/// with its top on screen, where the page top at scroll 0 is `y0`.
pub fn home_lines(m: &Model, y0: f32) -> Vec<(Line, f32)> {
    home_lines_at(m, y0, m.home.scroll)
}

/// `home_lines` with the page scrolled to `s` points (the animated position, UX-SMOOTH-SCROLL).
pub fn home_lines_at(m: &Model, y0: f32, s: f32) -> Vec<(Line, f32)> {
    let v = m.home.view_h;
    home_layout(m).into_iter().filter(|&(l, y)| y + l.height(m) > s && y < s + v).map(|(l, y)| (l, y0 + y - s)).collect()
}

/// One line of the search results (M2), top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SLine {
    /// The title of group `g` (the plain service name, like a home section).
    Title(usize),
    /// Group `g` has no results: searching, failed or none found.
    Status(usize),
    /// Tile row `r` of group `g`.
    Row(usize, usize),
}

impl SLine {
    fn height(self) -> f32 {
        match self {
            SLine::Title(_) => SECTION_H,
            SLine::Status(_) => SEARCH_STATUS_H,
            SLine::Row(..) => SEARCH_ROW_H,
        }
    }
}

/// Every line of the search results.
fn search_all(s: &SearchState) -> Vec<SLine> {
    let cols = s.cols.max(1);
    let mut all = Vec::new();
    for (g, grp) in s.shown().iter().enumerate() {
        // The merged list has no group title: each card has its source (REQ-MSV-074).
        if grp.title.is_some() {
            all.push(SLine::Title(g));
        }
        if grp.results.is_empty() {
            all.push(SLine::Status(g));
        }
        all.extend((0..grp.results.len().div_ceil(cols)).map(|r| SLine::Row(g, r)));
    }
    all
}

/// The lines of the search results from the first visible one (`SearchState::top`) down, each
/// with its top `y`; the first starts at `y0`.
pub fn search_lines(s: &SearchState, y0: f32) -> Vec<(SLine, f32)> {
    let all = search_all(s);
    let mut y = y0;
    all.into_iter()
        .skip(s.top)
        .map(|l| {
            let at = y;
            y += l.height();
            (l, at)
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Playback start (B3-PLAY; no egui: unit tested)

/// What to play: the engine source, the playback screen settings, and where the progress
/// reports go (B4-WIRE).
pub struct Opened {
    pub source: nfsource::Source,
    pub cfg: ui::Config,
    pub link: playreport::Link,
    /// Disney+: where the default audio language came from (`disney_play::default_audio`), for
    /// the `[disney] audio default` line. None: no such line (Netflix, trailers, test content).
    pub audio_source: Option<&'static str>,
    /// YouTube: the video formats the user may pick and how to set one (`ui::Player::set_quality_hook`,
    /// Y-QUALITY-MENU). None: no quality menu.
    pub quality: Option<ui::QualityHook>,
    /// YouTube: the stages of the play (Y-ADS-PLAY-2B). `source` is the first one.
    pub ads: Option<AdPlan>,
}

/// Gives the source of a stage when the stage starts. Err: the message for the user.
pub type StageSource = Box<dyn FnOnce() -> StartResult<nfsource::Source> + Send>;

/// One stage of a YouTube play: an ad, or the video.
pub struct PlanStage {
    pub source: StageSource,
    /// `Some((n, m))`: ad `n` of `m`. None: the video.
    pub ad: Option<(usize, usize)>,
    /// The video goes on here (µs) after the ads of a mid-roll break. None: the start of the play.
    pub start_us: Option<i64>,
    pub cfg: ui::Config,
    pub link: playreport::Link,
    pub quality: Option<ui::QualityHook>,
    /// The video: how its link ends the stage at a mid-roll break.
    pub at_break: Option<AtBreak>,
}

/// The stages of a YouTube play: the first one is `Opened::source`; `rest` is the other pre-roll
/// ads, then the video. Each stage is an engine of its own, the next one starts when the
/// stage ends (`PlayerState::NextStage`) or the user skips the ad.
pub struct AdPlan {
    /// The pre-roll ads. None: no ads before the video.
    pub run: Option<Arc<crate::youtube_ads::AdRun>>,
    /// The first stage is ad `n` of `m`. None: the video.
    pub first: Option<(usize, usize)>,
    /// `PlanStage::at_break` of the first stage.
    pub at_break: Option<AtBreak>,
    pub rest: VecDeque<PlanStage>,
    pub end: PlayEnd,
}

/// The ads of a mid-roll break as stages, then the video from there (Y-ADS-MIDROLL-BROWSE).
pub struct Break {
    pub run: Arc<crate::youtube_ads::AdRun>,
    pub stages: VecDeque<PlanStage>,
    /// Where the video goes on, in seconds.
    pub resume_s: f64,
}

/// Ends a stage of the video at a mid-roll break. The link of the stage sets it on a player pass.
#[derive(Clone, Default)]
pub struct AtBreak {
    /// `ui::Player::set_stage_over`.
    over: Arc<AtomicBool>,
    next: Arc<Mutex<Option<Break>>>,
}

impl AtBreak {
    /// The video is at a break: its stage is over, `b` is next.
    pub fn set(&self, b: Break) {
        *self.next.lock().unwrap_or_else(|e| e.into_inner()) = Some(b);
        self.over.store(true, Ordering::SeqCst);
    }

    pub fn is_over(&self) -> bool {
        self.over.load(Ordering::SeqCst)
    }

    pub(crate) fn take(&self) -> Option<Break> {
        self.next.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

/// Runs its function once when the whole play is over, on every path: the video's engine can end
/// at a mid-roll break, so the end of an engine does not tell it.
pub struct PlayEnd(Option<Box<dyn FnOnce() + Send>>);

impl PlayEnd {
    pub fn new(f: impl FnOnce() + Send + 'static) -> PlayEnd {
        PlayEnd(Some(Box::new(f)))
    }
}

impl Drop for PlayEnd {
    fn drop(&mut self) {
        if let Some(f) = self.0.take() {
            f();
        }
    }
}

/// The stages of the YouTube play that runs.
struct AdState {
    /// The ads that play, or played last.
    run: Option<Arc<crate::youtube_ads::AdRun>>,
    /// The stage that plays: ad `n` of `m`. None: the video.
    cur: Option<(usize, usize)>,
    rest: VecDeque<PlanStage>,
    /// The transport of an ad stage failed: the whole play stops (REQ-YT-084).
    failed: Arc<AtomicBool>,
    /// False when the stage is over (the watch thread ends).
    alive: Arc<AtomicBool>,
    /// The title of the video stage after the pre-roll ads (its start position).
    title: Option<playreport::Title>,
    /// The video stage that plays: its mid-roll break.
    at_break: Option<AtBreak>,
    /// Where the video goes on after the last mid-roll break, in seconds.
    resume_s: Option<f64>,
    /// The choices of the user in the video before the break, for the player after it.
    kept: Option<Kept>,
    /// The user skipped an ad while it was paused: the video starts paused.
    paused: bool,
    /// Dropped after the engine is finished.
    _end: PlayEnd,
}

/// What the player of the video keeps over a mid-roll break.
struct Kept {
    tracks: crate::player_next::NextTracks,
    quality: Option<u32>,
    speed: f64,
}

impl AdState {
    /// Where the play stopped, for the resume position (REQ-UX-089). `last`: the last state of
    /// the player. In an ad it is not a position of the video: a pre-roll ad has none, an ad of a
    /// break has the place where the video goes on. So has the video until it is back there.
    fn stopped(&self, last: Option<playreport::Snapshot>) -> Option<playreport::Snapshot> {
        let back = self.resume_s.map(|s| playreport::Snapshot { position_s: Some(s), ..Default::default() });
        let before = |s: &playreport::Snapshot| s.seeks == 0 && self.resume_s.is_some_and(|r| s.position_s.is_some_and(|p| p < r - 1.0));
        last.filter(|s| self.cur.is_none() && !before(s)).or(back)
    }

    /// Sets up the player of the stage that starts: an ad, or the video up to its next break.
    fn set_player(&mut self, player: &mut ui::Player) {
        if let (Some((n, m)), Some(run)) = (self.cur, &self.run) {
            player.set_ad_stage(n, m);
            player.set_ad_run(Some(run.clone()));
            return;
        }
        if let Some(b) = &self.at_break {
            player.set_stage_over(b.over.clone());
        }
        if let Some(k) = self.kept.take() {
            player.carry_tracks(k.tracks);
            player.quality_pick = k.quality;
            player.view.set_speed(k.speed);
        }
        if std::mem::take(&mut self.paused) {
            player.view.pause(true);
        }
    }
}

impl Drop for AdState {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::SeqCst);
    }
}

/// Watches an ad stage: the engine paused on a transport error would wait for ever, so the
/// first error ends the stage and marks the play as failed (as `omniplay yt-play`).
fn watch_ad(stopper: engine::Stopper, failed: Arc<AtomicBool>, alive: Arc<AtomicBool>) {
    let s = stopper.clone();
    watch_ad_with(move || s.net_error(), move || stopper.stop(), failed, alive);
}

/// `watch_ad` with the network error of the engine and its stop.
fn watch_ad_with(net_error: impl Fn() -> Option<String> + Send + 'static, stop: impl FnOnce() + Send + 'static, failed: Arc<AtomicBool>, alive: Arc<AtomicBool>) {
    let r = std::thread::Builder::new().name("yt-ad-watch".into()).spawn(move || {
        while alive.load(Ordering::SeqCst) {
            if let Some(e) = net_error() {
                eprintln!("[browse] ad stage failed: {e}: stop (REQ-YT-084)");
                failed.store(true, Ordering::SeqCst);
                stop();
                return;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    });
    if let Err(e) = r {
        eprintln!("[browse] ad watch: none (no thread: {e})");
    }
}

/// Opens a title of its service for playback (`netflix::open_title`, `disney_play::open`, or the
/// test content with `--fake`).
/// Runs on a worker thread. The error text is the message for the user (the opener logs the detail).
pub type Opener = Arc<dyn Fn(&TitleKey) -> Result<Opened> + Send + Sync>;

/// Result of a playback start. `Err`: the message for the user.
pub type StartResult<T> = std::result::Result<T, String>;

struct StartSlot<T> {
    cancelled: bool,
    result: Option<StartResult<T>>,
}

/// A playback start on a worker thread that can be cancelled at any time.
/// - Not cancelled: the result goes to `poll`.
/// - `cancel` returns a result that has already arrived (the caller finishes its engine). A
///   result that arrives after `cancel` goes to `orphan` on the worker thread (it finishes the
///   engine there). So every started engine is finished exactly once.
pub struct Starter<T: Send + 'static> {
    slot: Arc<Mutex<StartSlot<T>>>,
    /// Set by `cancel`; the work checks it between its steps.
    flag: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    pub req: PlayReq,
    pub since: Instant,
}

impl<T: Send + 'static> Starter<T> {
    pub fn spawn(
        req: PlayReq,
        now: Instant,
        work: impl FnOnce(&AtomicBool) -> StartResult<T> + Send + 'static,
        orphan: impl FnOnce(T) + Send + 'static,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> StartResult<Starter<T>> {
        let slot = Arc::new(Mutex::new(StartSlot { cancelled: false, result: None }));
        let flag = Arc::new(AtomicBool::new(false));
        let (s, f) = (slot.clone(), flag.clone());
        let thread = std::thread::Builder::new()
            .name("play-start".into())
            .spawn(move || {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&f))).unwrap_or_else(|_| Err("播放準備異常結束，請重新播放。".into()));
                let mut g = s.lock().unwrap_or_else(|e| e.into_inner());
                if g.cancelled {
                    drop(g);
                    if let Ok(t) = r {
                        orphan(t);
                    }
                } else {
                    g.result = Some(r);
                    drop(g);
                }
                // Also after a cancel: a start waiting for this thread to end goes on (review N3).
                wake();
            })
            .map_err(|e| format!("無法開始播放（{e}）。"))?;
        Ok(Starter { slot, flag, thread: Some(thread), req, since: now })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, StartSlot<T>> {
        self.slot.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The result, once it has arrived.
    pub fn poll(&mut self) -> Option<StartResult<T>> {
        self.lock().result.take()
    }

    /// Cancel the start. Returns a result that had already arrived, and the worker thread
    /// (it may still run the start, then `orphan`).
    pub fn cancel(mut self) -> (Option<T>, Option<JoinHandle<()>>) {
        self.flag.store(true, Ordering::SeqCst);
        let t = {
            let mut g = self.lock();
            g.cancelled = true;
            g.result.take().and_then(|r| r.ok())
        };
        (t, self.thread.take())
    }
}

impl<T: Send + 'static> Drop for Starter<T> {
    /// Dropped without `cancel` (the result was taken, or the app ends): a later result
    /// still goes to `orphan`.
    fn drop(&mut self) {
        self.flag.store(true, Ordering::SeqCst);
        self.lock().cancelled = true;
    }
}

/// A started engine and what the playback screen needs.
pub struct Started {
    engine: Engine,
    view: engine::View,
    cfg: ui::Config,
    /// Finished with the engine (`finish_engine`), on every path.
    report: PlayReport,
    /// The license of this engine, for the `play end` line.
    license: LicenseLog,
    /// Language codes of the engine's audio tracks, in its order (`Player::carry`).
    audio_langs: Vec<String>,
    /// The quality menu of the video (`Opened::quality`).
    quality: Option<ui::QualityHook>,
    /// The choice carried from the episode before (REQ-PLAY-063), for `Player::carry_tracks`.
    tracks: Option<crate::player_next::NextTracks>,
    /// The intro of the title (UX-SKIP), for `Player::set_skips`.
    intro: Option<(u32, u32)>,
    /// The recap of the title (UX-SKIP-RECAP-NF), for `Player::set_skips`.
    recap: Option<(u32, u32)>,
    /// YouTube: the stages (`Opened::ads`). None: a play of 1 engine.
    ads: Option<AdState>,
}

/// Log line with the browse time base, printed at once (worker threads).
fn log_at(t0: Instant, msg: impl AsRef<str>) {
    eprintln!("[browse] t={:.3} {}", t0.elapsed().as_secs_f64(), msg.as_ref());
}

/// The work of a playback start: open the title, then start the engine (its CDM thread asks
/// for the license). Stops between the steps when cancelled.
/// Then seeks to the start position (REQ-BRW-023). A new `PlayReport` for each start (no
/// state of an earlier playback); finished here when no engine starts.
/// `episodes`: `ui::Config::episodes` of the playing screen (UX-NEXT).
/// `carry`: the next episode of a show starts with the choice of the episode before
/// (REQ-PLAY-063, `carry_audio`). `intro`, `recap`: `Started::intro`, `Started::recap` (UX-SKIP).
#[allow(clippy::too_many_arguments)]
fn start_work(
    opener: Opener,
    key: TitleKey,
    title: playreport::Title,
    bar: ui::BarTitle,
    episodes: Option<crate::player_next::Episodes>,
    carry: Option<crate::player_next::Carry>,
    intro: Option<(u32, u32)>,
    recap: Option<(u32, u32)>,
    t0: Instant,
    log_id: String,
) -> impl FnOnce(&AtomicBool) -> StartResult<Started> + Send + 'static {
    move |cancelled| {
        let id = &log_id;
        let start_s = title.start_s;
        if key.service == ServiceId::YouTube {
            crate::youtube_open::set_start(&key.id, start_s);
        }
        let mut opened = opener(&key).map_err(|e| e.to_string())?;
        let plan = opened.ads.take();
        let video_title = title.clone();
        // YouTube has no details page: its opener names the video (`youtube_open`).
        if key.service != ServiceId::YouTube {
            opened.cfg.bar_title = bar;
        }
        opened.cfg.episodes = episodes;
        // The catalog's intro wins; else the one the service gave (Netflix manifest, UX-SKIP-NF).
        let intro = intro.or(opened.cfg.intro);
        let recap = recap.or(opened.cfg.recap);
        let report = PlayReport::new(opened.link, title);
        if cancelled.load(Ordering::SeqCst) {
            report.end();
            return Err("cancelled".into());
        }
        let no_audio = crate::userenv::flag(crate::userenv::NO_AUDIO);
        let license = LicenseLog::default();
        let mut content = opened.source;
        content.license = license.track(content.license, t0, id);
        let tracks = carry.map(|c| carry_audio(&mut content.audio, c));
        if let Some(line) = opened.audio_source.map(|s| crate::disney_play::audio_default_line(s, tracks.as_ref(), &content.audio)) {
            eprintln!("{line}");
        }
        let audio_langs = content.audio.iter().map(|a| a.lang.clone()).collect();
        let opts = engine::Options { limit_secs: f64::INFINITY, no_audio, inject_decode_err: Vec::new(), content };
        let (engine, mut view) = Engine::start(opts).map_err(|e| {
            report.end();
            log_at(t0, format!("play engine start failed id={id} ({})", crate::seek_index::redact_queries(&format!("{e:#}"))));
            let text = crate::engine::start_error_text(&e, "無法開始下載影片。請檢查網路後重新播放。");
            if plan.as_ref().is_some_and(|p| p.first.is_some()) { ui::ad_error_text(&text).into() } else { text }
        })?;
        // When the first stage is an ad, the start position belongs to the video stage.
        let ads = plan.map(|p| {
            let title = p.first.is_some().then_some(video_title);
            let st = AdState { run: p.run, cur: p.first, rest: p.rest, failed: Arc::default(), alive: Arc::new(AtomicBool::new(true)), title, at_break: p.at_break, resume_s: None, kept: None, paused: false, _end: p.end };
            if st.cur.is_some() {
                watch_ad(engine.stopper(), st.failed.clone(), st.alive.clone());
            }
            st
        });
        if start_s > 0 && ads.as_ref().is_none_or(|a| a.cur.is_none()) {
            view.seek(f64::from(start_s));
            log_at(t0, format!("play start position id={id} start_s={start_s} (bookmark)"));
        }
        // The actual start: the engine clamps the seek to the movie (review N6).
        report.clamp_start(view.duration());
        Ok(Started { engine, view, cfg: opened.cfg, report, license, audio_langs, tracks, intro, recap, quality: opened.quality, ads })
    }
}

/// The work of the next stage of a play with ads (`Browse::next_stage`): the engine of `stage`,
/// with its own report link. The video stage takes the title (start position) of the play, or goes
/// on after a mid-roll break (`PlanStage::start_us`).
/// `broken`: the engine of the ad before had an error, seen when it was finished: its message;
/// nothing starts (REQ-YT-084, lead decision 240).
fn stage_work(stage: PlanStage, mut ads: AdState, broken: Arc<OnceLock<&'static str>>, t0: Instant, log_id: String) -> impl FnOnce(&AtomicBool) -> StartResult<Started> + Send + 'static {
    move |cancelled| {
        let id = &log_id;
        let PlanStage { source, ad, start_us, cfg, link, quality, at_break } = stage;
        let title = if ad.is_none() { ads.title.take().unwrap_or_default() } else { playreport::Title::default() };
        let start_s = title.start_s;
        let report = PlayReport::new(link, title);
        if let Some(msg) = broken.get() {
            report.end();
            return Err(msg.to_string());
        }
        if cancelled.load(Ordering::SeqCst) {
            report.end();
            return Err("cancelled".into());
        }
        let no_audio = crate::userenv::flag(crate::userenv::NO_AUDIO);
        let license = LicenseLog::default();
        let mut content = source().inspect_err(|_| report.end())?;
        content.license = license.track(content.license, t0, id);
        let audio_langs = content.audio.iter().map(|a| a.lang.clone()).collect();
        let opts = engine::Options { limit_secs: f64::INFINITY, no_audio, inject_decode_err: Vec::new(), content };
        let (engine, mut view) = Engine::start(opts).map_err(|e| {
            report.end();
            log_at(t0, format!("play engine start failed id={id} ({})", crate::seek_index::redact_queries(&format!("{e:#}"))));
            let text = crate::engine::start_error_text(&e, "無法開始下載影片。請檢查網路後重新播放。");
            if ad.is_some() { ui::ad_error_text(&text).into() } else { text }
        })?;
        if ad.is_none() && start_s > 0 {
            view.seek(f64::from(start_s));
            log_at(t0, format!("play start position id={id} start_s={start_s} (bookmark)"));
        }
        if let Some(us) = start_us {
            view.seek(us as f64 / 1e6);
            log_at(t0, format!("play goes on id={id} at_ms={} (after a mid-roll break)", us / 1000));
        }
        report.clamp_start(view.duration());
        (ads.cur, ads.at_break) = (ad, at_break);
        // An ad stage has a watch of its own.
        if ad.is_some() {
            ads.alive = Arc::new(AtomicBool::new(true));
            watch_ad(engine.stopper(), ads.failed.clone(), ads.alive.clone());
        }
        Ok(Started { engine, view, cfg, report, license, audio_langs, tracks: None, intro: None, recap: None, quality, ads: Some(ads) })
    }
}

/// The audio track of the carried choice (`player_next::pick_audio`) goes first in `audio`: the
/// engine starts with `audio[0]`, the default track of the source (both services). The other
/// tracks keep their order. Every track counts as regular (`Player::carry`).
fn carry_audio(audio: &mut Vec<nfsource::AudioSource>, c: crate::player_next::Carry) -> crate::player_next::NextTracks {
    use crate::player_next::{pick_audio, AudioKind, AudioPick, NextTracks};
    let tracks: Vec<AudioPick> = audio.iter().map(|a| AudioPick { lang: a.lang.clone(), kind: AudioKind::Regular }).collect();
    let (i, audio_match) = pick_audio(c.audio.as_ref(), &tracks, 0);
    if i < audio.len() {
        let a = audio.remove(i);
        audio.insert(0, a);
    }
    NextTracks { audio: audio.first().map_or_else(|| "-".into(), |a| a.lang.clone()), audio_match, subs: c.subs }
}

/// The error of a play request on a service that is not in `Services`.
fn no_service_msg(req: &PlayReq) -> String {
    format!("no player for service {}", req.id.service.name())
}

/// The work of a retry after E123 (G7-RETRY): finish the engine of the failed attempt first
/// (`finish`: its threads are joined, a held license is released once), then run `start`. So
/// the old and the new engine (and their CDMs) never exist at the same time
/// (DEF-CDM-EARLY-DESTROY). The old engine is finished also when the retry was cancelled
/// before the work ran; then nothing new starts.
pub fn retry_work<E: Send + 'static, T>(
    old: E,
    finish: impl FnOnce(E) + Send + 'static,
    start: impl FnOnce(&AtomicBool) -> StartResult<T> + Send + 'static,
) -> impl FnOnce(&AtomicBool) -> StartResult<T> + Send + 'static {
    move |cancelled| {
        finish(old);
        if cancelled.load(Ordering::SeqCst) {
            return Err("cancelled".into());
        }
        start(cancelled)
    }
}

/// A start has finished (review F1): set the stopper first, then check for Ctrl-C. A Ctrl-C
/// whose handler ran before the stopper was set saw none to stop; this check sees it. One that
/// runs after `set_stopper` stops the engine through the stopper. Returns true when the
/// playback screen may open; false: finish the engine and end as after Ctrl-C.
pub(crate) fn open_after_start(set_stopper: impl FnOnce(), interrupted: impl FnOnce() -> bool) -> bool {
    set_stopper();
    !interrupted()
}

/// Stop the engine: joins its threads; the CDM thread releases the license first.
/// The progress reports are ended first (B4-WIRE): `engage` + `stop` are queued, not waited for
/// (TD-NF-FINISH-WAIT). `events::wait_sent` waits for them (at most `events::FINISH_WAIT`, 3 s)
/// after the playback screen has closed: before the next start (`omniplay browse` wraps the
/// opener) and before the program ends.
/// `play end` gives both times: `report_ms` (`PlayReport::end`), `release_ms` (`Engine::finish`),
/// and what happened to the license (`LicenseEnd`, DEF-RELEASE-LOG).
/// Returns the error the engine stopped on.
fn finish_engine(engine: Engine, events: &PlayReport, license: &LicenseLog, t0: Instant, id: &str, via: &str) -> Option<String> {
    let t = Instant::now();
    events.end();
    let report_ms = t.elapsed().as_millis();
    let t = Instant::now();
    let report = engine.finish();
    let release_ms = t.elapsed().as_millis();
    print!("{report}");
    if let Some(e) = &report.error {
        log_at(t0, format!("play stopped on an error id={id}: {e}"));
    }
    // Read after `Engine::finish`: the CDM thread has ended, the state is final.
    log_at(t0, play_end_line(id, via, license.end(), report_ms, release_ms));
    report.error
}

/// What the window does after the player closed and its engine was finished (`end_play`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AfterClose {
    /// Back to the page before the play (the details page), or the next episode.
    Back,
    /// The program ends already (window closed, Ctrl-C).
    Ends,
    /// `Q` on the post-play screen (`ui::QUIT`): end the program now.
    Quit,
}

/// `end_play` ways of `Player::close_for_video`: the next (true) or the previous video.
const NEXT_VIDEO: &str = "next-video";
const PREV_VIDEO: &str = "prev-video";
/// `end_play` way of the player window when the browse window plays another video (REQ-YT-143).
const REPLACE: &str = "replace";
/// Close way of the player window when the window system did not open it (REQ-YT-142 (h)).
const OPEN_FAILED: &str = "error";

fn video_step(via: &str) -> Option<bool> {
    match via {
        NEXT_VIDEO => Some(true),
        PREV_VIDEO => Some(false),
        _ => None,
    }
}

fn after_close(via: &str) -> AfterClose {
    match via {
        "exit" | "Ctrl-C" => AfterClose::Ends,
        v if v == ui::QUIT => AfterClose::Quit,
        _ => AfterClose::Back,
    }
}

/// The `play end` line (without the time stamp).
fn play_end_line(id: &str, via: &str, end: LicenseEnd, report_ms: u128, release_ms: u128) -> String {
    format!("play end id={id} via={via} {} report_ms={report_ms} release_ms={release_ms}", end.text())
}

/// The license of one engine, as its `LicenseProvider` saw it (`track`).
#[derive(Clone, Default)]
struct LicenseLog(Arc<AtomicU8>);

const LICENSE_NONE: u8 = 0;
const LICENSE_GOT: u8 = 1;
const LICENSE_RELEASED: u8 = 2;
const LICENSE_RELEASE_FAILED: u8 = 3;

/// End of the license of one engine, in the `play end` line. Only `Released` writes
/// `license released`: `tools/nflease.py` and qa read that text as "the license is released".
#[derive(Clone, Copy, Debug, PartialEq)]
enum LicenseEnd {
    /// The license was installed and released (or it had no release link).
    Released,
    /// No license: the start was cancelled before the request, or the request failed (E123).
    NoLicense,
    /// The license was installed, but the release request failed, or `release` did not run
    /// (the CDM thread ended abnormally).
    ReleaseFailed,
}

impl LicenseEnd {
    fn text(self) -> &'static str {
        match self {
            LicenseEnd::Released => "license released",
            LicenseEnd::NoLicense => "no license",
            LicenseEnd::ReleaseFailed => "license release failed",
        }
    }
}

impl LicenseLog {
    /// Wrap the engine's license provider: it records its calls here.
    /// `t0`, `id`: the time base and the title of the `license request` line.
    fn track(&self, inner: Box<dyn nfsource::LicenseProvider>, t0: Instant, id: &str) -> Box<dyn nfsource::LicenseProvider> {
        Box::new(TrackedLicense { inner, log: self.clone(), t0, id: id.to_string() })
    }

    fn end(&self) -> LicenseEnd {
        match self.0.load(Ordering::SeqCst) {
            LICENSE_NONE => LicenseEnd::NoLicense,
            LICENSE_RELEASED => LicenseEnd::Released,
            _ => LicenseEnd::ReleaseFailed,
        }
    }
}

/// A `LicenseProvider` that records into a `LicenseLog`: `license` returned `Ok`, and the
/// result of `release`.
struct TrackedLicense {
    inner: Box<dyn nfsource::LicenseProvider>,
    log: LicenseLog,
    t0: Instant,
    id: String,
}

impl nfsource::LicenseProvider for TrackedLicense {
    fn license(&mut self, c: &mut crate::cdm::Cdm, pssh: &[u8]) -> Result<()> {
        // UX-NEXT: shows that the license of the previous episode was released before this request.
        log_at(self.t0, format!("license request id={}", self.id));
        self.inner.license(c, pssh)?;
        self.log.0.store(LICENSE_GOT, Ordering::SeqCst);
        Ok(())
    }

    fn release(&mut self) -> bool {
        let ok = self.inner.release();
        self.log.0.store(if ok { LICENSE_RELEASED } else { LICENSE_RELEASE_FAILED }, Ordering::SeqCst);
        ok
    }

    // UX-TRAILER-BTN: the clear trailer path depends on it (`engine::clear_path`).
    fn clear_manifest(&self) -> bool {
        self.inner.clear_manifest()
    }

    // DEF-PAUSE-EXPIRE condition A.
    fn manifest_expiry(&self) -> Option<f64> {
        self.inner.manifest_expiry()
    }
}

/// Ctrl-C and SIGTERM in the browse window.
/// - First press on a browse page: the window closes, the program exits with 130.
/// - First press while a title plays: the engine stops and is finished (the license is
///   released), then the window closes and the program exits with 130.
/// - First press while a title starts (the loading screen, also while a cancelled start has not ended):
///   the start is cancelled and its thread joined (a started engine is finished, its license
///   released), then as above (DEF-BROWSE-CTRLC).
/// - Second press: during that release only a message (the release goes on); otherwise exit
///   at once. Third press: exit at once (`crate::interrupt::on_press`).
pub mod interrupt {
    use super::*;
    use crate::interrupt::{Action, Presses};

    /// Exit code after Ctrl-C / SIGTERM (128 + SIGINT).
    pub const EXIT: i32 = 130;
    static PRESSES: Presses = Presses::new();
    /// A playback start runs, or a cancelled one has not been joined (it may hold a license).
    /// Set by the window (`App::sync_starting`); the handler reads it (DEF-BROWSE-CTRLC).
    pub(super) static STARTING: AtomicBool = AtomicBool::new(false);
    /// The running engine's stopper, and the window to wake.
    static HOOK: Mutex<(Option<engine::Stopper>, Option<egui::Context>)> = Mutex::new((None, None));

    fn hook() -> std::sync::MutexGuard<'static, (Option<engine::Stopper>, Option<egui::Context>)> {
        HOOK.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn install() {
        let r = ctrlc::set_handler(|| {
            let h = hook();
            let starting = STARTING.load(Ordering::SeqCst);
            match PRESSES.press(h.0.is_some() || starting) {
                // _exit skips static destructors, which would crash a CDM still in use (DEF-EXIT-SEGV).
                Action::Exit => crate::platform::exit_now(EXIT),
                Action::Notify => eprintln!("[browse] finishing license release; press Ctrl-C again to quit now"),
                Action::Stop => match &h.0 {
                    Some(s) => {
                        eprintln!("[browse] stopping: the license is released first; press Ctrl-C twice more to quit now");
                        s.stop();
                    }
                    None if starting => {
                        eprintln!("[browse] stopping: the playback start is cancelled, its license is released first; press Ctrl-C twice more to quit now")
                    }
                    None => eprintln!("[browse] stopping"),
                },
            }
            if let Some(c) = &h.1 {
                c.request_repaint();
            }
        });
        if let Err(e) = r {
            eprintln!("[browse] Ctrl-C handler not installed: {e}");
        }
    }

    pub fn interrupted() -> bool {
        PRESSES.interrupted()
    }

    pub(super) fn set_stopper(s: Option<engine::Stopper>) {
        hook().0 = s;
    }

    pub(super) fn set_ctx(c: egui::Context) {
        hook().1 = Some(c);
    }
}

// ---------------------------------------------------------------------------------------------
// Window

/// Poster textures: uploads decoded posters once and keeps the recently drawn ones.
struct Art {
    /// None while a title plays (REQ-BRW-062: the decoded posters are freed).
    posters: Option<Posters>,
    /// Settings to make `posters` again.
    poster_cfg: poster::Config,
    tex: HashMap<poster::Key, (TextureHandle, u64)>,
    frame: u64,
    /// Visible posters still loading in this frame, and in the last frame.
    loading: usize,
    shown: usize,
    was_loading: usize,
}

/// Top bit of a poster cache id that is not a Netflix id.
const POSTER_OTHER: u64 = 1 << 63;

/// Poster cache id of a title, with its service (TD-MULTISRC review note N1, M1). A Netflix
/// title: its Netflix id (the cache file names stay as before). Any other title (another
/// service, or a Netflix id that is not a number): an FNV-1a hash of `<service>:<id>` with the
/// top bit set, so it never equals a Netflix id below 2^63, and the same id in two services
/// gives two keys.
fn poster_id(key: &TitleKey) -> u64 {
    if let Some(n) = key.netflix_id().filter(|n| n & POSTER_OTHER == 0) {
        return n;
    }
    let text = format!("{}:{}", key.service.name(), key.id);
    POSTER_OTHER | text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

impl Art {
    /// The texture for `img` of title `id`, if it is ready; queues the download otherwise.
    fn texture(&mut self, ctx: &egui::Context, id: &TitleKey, img: &Image) -> Option<egui::TextureId> {
        let key = poster::Key { video_id: poster_id(id), width: img.width, height: img.height };
        self.shown += 1;
        if let Some((t, used)) = self.tex.get_mut(&key) {
            *used = self.frame;
            return Some(t.id());
        }
        let posters = self.posters.get_or_insert_with(|| Posters::new(copy_cfg(&self.poster_cfg)));
        match posters.get(key, &img.url) {
            poster::State::Ready(d) => {
                let ci = egui::ColorImage::from_rgba_unmultiplied([d.width as usize, d.height as usize], &d.rgba);
                let t = ctx.load_texture(format!("poster-{key}"), ci, egui::TextureOptions::LINEAR);
                let id = t.id();
                self.tex.insert(key, (t, self.frame));
                Some(id)
            }
            poster::State::Loading => {
                self.loading += 1;
                None
            }
            poster::State::Failed => None,
        }
    }

    /// A title plays: free the textures and the decoded posters (their files stay in the disk
    /// cache; the next `texture` call makes the cache again and reads them from there).
    fn free(&mut self) {
        self.tex.clear();
        self.posters = None;
    }

    fn end_frame(&mut self) {
        if self.tex.len() > TEX_KEEP {
            let mut old: Vec<(poster::Key, u64)> = self.tex.iter().filter(|(_, (_, u))| *u != self.frame).map(|(k, (_, u))| (*k, *u)).collect();
            old.sort_by_key(|(_, u)| *u);
            let drop = self.tex.len() - TEX_KEEP;
            for (k, _) in old.into_iter().take(drop) {
                self.tex.remove(&k);
            }
        }
    }
}

/// The playback screen in this window.
struct Playing {
    player: ui::Player,
    engine: Engine,
    req: PlayReq,
    report: PlayReport,
    license: LicenseLog,
    /// `Started::audio_langs`.
    audio_langs: Vec<String>,
    /// `Started::ads`.
    ads: Option<AdState>,
}

impl Playing {
    /// The ad that plays failed (REQ-YT-084), and its message: the engine has an error, or
    /// `watch_ad` saw one.
    fn ad_error(&self) -> Option<&'static str> {
        let seen = self.ads.as_ref().is_some_and(|a| a.cur.is_some() && a.failed.load(Ordering::SeqCst));
        self.player.ad_error().or(seen.then_some(crate::youtube_ads::AD_FAILED_MSG))
    }
}

enum Mode {
    Browse,
    /// The loading screen: a cancelled start has not ended yet; this one starts after it (one
    /// license at a time), without blocking the UI (review N3).
    Waiting(PlayReq),
    /// The loading screen while the title starts (REQ-UX-070).
    Starting(Starter<Started>),
    Playing(Box<Playing>),
    /// The title plays in a window of the platform (`Options::external`).
    External(Box<External>),
}

/// Playback in a window of the platform (X1-WIN-PLAY-TEST, `browse_external`).
struct External {
    req: PlayReq,
    session: Box<dyn external::Session>,
    /// The player has its first frame.
    playing: bool,
    /// The error screen: the player has ended with this message.
    failed: Option<String>,
}

/// The transition to the next episode (REQ-UX-035, lead decision 88): from the close of the
/// player (countdown end, "下一集", `N`, panel pick, natural end, "繼續播放") to the next
/// player. The window keeps its fullscreen state and shows only the loading screen
/// (REQ-UX-070): no details page, no episode list, no page input (`Esc` cancels). A failed
/// start or season load shows the error, the name of the next episode, "重試" and "返回".
struct Transit {
    since: Instant,
    label: String,
    pick: crate::player_next::NextPick,
    unattended: u32,
    /// A pick in the episode panel (`NextPlay::picked`): no seamless start (REQ-UX-036).
    picked: bool,
    /// The audio and subtitle choice of the episode before (REQ-PLAY-063).
    carry: Option<crate::player_next::Carry>,
    /// The play request of the next episode, once made (a retry starts it again).
    req: Option<PlayReq>,
    /// The start failed: the message (retry and back shown).
    failed: Option<String>,
    /// Highlighted button of the failure screen: 0 retry, 1 back.
    hi: usize,
    /// Frames drawn in the transition, and the page draws (`Flow::draws`) at its start.
    frames: u64,
    draws: (u64, u64),
}

/// The reopen after an expired license (DEF-PAUSE-EXPIRE 3.2): at most one per play request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Reopened {
    /// The play request reopened once: no second reopen.
    used: bool,
    /// The start that runs is the reopen itself.
    starting: bool,
}

impl Reopened {
    /// The player of a start that finished: None, the first playback of the request
    /// (`Player::enable_reopen`); Some(log), after the reopen (`Player::after_reopen`), `log`
    /// for the reopen start itself. The reopen start is over.
    fn player_round(&mut self) -> Option<bool> {
        let r = self.used.then_some(self.starting);
        self.starting = false;
        r
    }
}

/// The start position of the reopen: the position of the expiry in whole seconds.
pub(crate) fn reopen_start_s(pos: Option<f64>) -> u32 {
    pos.unwrap_or(0.0).max(0.0).floor() as u32
}

/// Next-episode transition state of the window.
#[derive(Default)]
struct Flow {
    /// `Options::external`.
    external: Option<external::Player>,
    transit: Option<Transit>,
    /// Draws of the details page and of its episode list since the window opened (the
    /// transition logs how many happened during it: REQ-UX-035 wants 0).
    draws: (u64, u64),
    /// `NFVIEW_UI_SCRIPT` test actions: the next starts fail (`start-fail`), or the next start
    /// waits this long first (`start-delay=<secs>`).
    fail_starts: u32,
    delay_start: Option<Duration>,
    /// The postplay data of the episode that plays (REQ-UX-036), read on a worker thread after
    /// its player opened (`App::prefetch_postplay`).
    postplay: Arc<Mutex<PostplaySlot>>,
    /// The credits slot of the episode that is starting, when its credits position is not known
    /// (`App::start_work`, `App::prefetch_credits`).
    late_credits: Option<(TitleKey, crate::player_next::LateCredits)>,
    /// The start of the last next-episode request (`App::next_start`): a retry after E123
    /// starts the same episode at the same position.
    next_start: Option<(TitleKey, u32)>,
    /// The second that a YouTube watch page asked to start at (a chapter, `yt_take_play`).
    yt_start: Option<(TitleKey, u32)>,
    /// While a stage after a mid-roll break starts: where the video goes on, in seconds.
    yt_resume: Option<f64>,
    /// The YouTube video that is in an ad, or between two stages of its ads (`App::yt_set_ad`).
    yt_ad: Option<TitleKey>,
    /// The opener of YouTube videos (`Options::youtube_opener`).
    yt_opener: Option<Opener>,
    /// The choice carried to the last next-episode request (`App::next_start`, REQ-PLAY-063):
    /// a retry after E123 starts with it again.
    carry: Option<(TitleKey, crate::player_next::Carry)>,
}

/// The postplay read of one play: `play` names the play (a newer play drops an older answer),
/// `value` is None while the request runs.
#[derive(Default)]
struct PostplaySlot {
    play: u64,
    value: Option<Option<crate::catalog::PostPlay>>,
}

/// The credits position of episode `id` with the service's `details` (Netflix: the Falcor video
/// request, cached by id in the catalog), put in `slot` (lead decision 166). Log
/// `[browse] credits id=<id> source=falcor ms=<ms>`. A failure or no value: the slot stays empty
/// (no countdown), the play goes on; one log line without the error text.
fn read_credits(src: &dyn Source, id: &str, slot: &crate::player_next::LateCredits, t0: Instant) {
    let at = Instant::now();
    match src.details(id).map(|d| d.credits_offset_s.filter(|&c| c > 0)) {
        Ok(Some(c)) => {
            slot.set(c);
            eprintln!("[browse] t={:.3} credits id={id} source=falcor ms={}", t0.elapsed().as_secs_f64(), ms(Instant::now() - at));
        }
        Ok(None) => eprintln!("[browse] t={:.3} credits id={id} source=falcor none", t0.elapsed().as_secs_f64()),
        Err(_) => eprintln!("[browse] t={:.3} credits id={id} source=falcor failed", t0.elapsed().as_secs_f64()),
    }
}

/// Text of the window focus for the logs (`None`: the window system did not say).
fn focus_text(f: Option<bool>) -> &'static str {
    match f {
        Some(true) => "true",
        Some(false) => "false",
        None => "unknown",
    }
}

/// A start with the test actions of `Flow`: wait `delay` first (cancel checked every 50 ms),
/// then fail when `fail`, else run `work`.
fn injected<T>(fail: bool, delay: Option<Duration>, work: impl FnOnce(&AtomicBool) -> StartResult<T> + Send + 'static) -> impl FnOnce(&AtomicBool) -> StartResult<T> + Send + 'static {
    move |cancelled| {
        if let Some(d) = delay {
            let end = Instant::now() + d;
            while Instant::now() < end && !cancelled.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(50).min(end.saturating_duration_since(Instant::now())));
            }
        }
        if cancelled.load(Ordering::SeqCst) {
            return Err("cancelled".into());
        }
        if fail {
            return Err("測試注入的啟動失敗。".into());
        }
        work(cancelled)
    }
}

/// The page events of one service's home (`Source::page_events`), with the time of the timeout.
#[derive(Clone, Copy)]
struct PageTimer {
    exit_player: bool,
    timeout_at: Option<Instant>,
}

/// The id of the player window.
fn player_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("omniplay-player")
}

/// The player window (Y-POPUP-PLAY, REQ-YT-140 to 145): YouTube plays in a window of its own, the
/// browse window stays as it is. It is an immediate viewport: drawn in the pass of the browse
/// window, with input and commands of its own. It is open while `App::popup`.
#[derive(Default)]
struct Popup {
    /// How the window was opened. The same on each frame: a change would be sent to the window.
    /// None: closed.
    window: Option<egui::ViewportBuilder>,
    /// The play did not start, or an ad failed: the error screen with this message.
    failed: Option<String>,
    /// How the play was closed last, for the log (`popup_via`).
    via: &'static str,
    winstate: Option<crate::window_state::Tracker>,
    chrome: crate::app_window::Chrome,
    /// The style of the player (`ui::set_style`). The style is one for all windows, so it is
    /// changed for the time of this window's pass.
    style: Option<Arc<egui::Style>>,
    /// Test actions (`run_script`) go to this window: it opened last, as the keyboard focus.
    script: bool,
    /// As `App::inject`.
    inject: VecDeque<Vec<Event>>,
    /// The file of a `shot=` action, taken in the next pass of this window.
    shot: Option<String>,
}

/// A `[ui] player window` line (lead decision 247). Tests read them from `POPUP_LOG`.
fn popup_log(line: String) {
    eprintln!("[ui] player window {line}");
    #[cfg(test)]
    POPUP_LOG.with_borrow_mut(|l| l.push(line));
}

#[cfg(test)]
thread_local! {
    static POPUP_LOG: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The `via=` of the `player window close` line (lead decision 247) for a close way of the player.
fn popup_via(via: &str) -> &'static str {
    match via {
        "x" => "x",
        "wm" => "wm",
        "Q" => "q",
        "Backspace" => "backspace",
        "Esc" => "esc",
        "exit" | "Ctrl-C" => "quit",
        OPEN_FAILED => "error",
        // The back buttons, the right-click menu, and a play of another service.
        _ => "back",
    }
}

/// The panic of `Context::show_viewport_immediate` when the backend did not call the ui.
fn no_window_panic(e: &(dyn std::any::Any + Send)) -> bool {
    let text = e.downcast_ref::<&str>().copied().or_else(|| e.downcast_ref::<String>().map(String::as_str));
    text.is_some_and(|t| t.contains("the user callback was never called"))
}

/// What the raw input of the player window goes through before egui sees it: `raw_input_hook` is
/// only for the browse window. `App::popup_frame` puts it in `POPUP_INPUT` for one pass, `PopupHook`
/// uses it, the pass takes it back.
struct PopupInput {
    chrome: crate::app_window::Chrome,
    inject: VecDeque<Vec<Event>>,
    play: Option<Box<Playing>>,
    layout_log: bool,
}

thread_local! {
    static POPUP_INPUT: std::cell::RefCell<Option<PopupInput>> = const { std::cell::RefCell::new(None) };
}

struct PopupHook;

impl egui::Plugin for PopupHook {
    fn debug_name(&self) -> &'static str {
        "player-window-input"
    }

    fn input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if raw.viewport_id != player_id() {
            return;
        }
        POPUP_INPUT.with_borrow_mut(|p| {
            let Some(p) = p else { return };
            if let Some(group) = p.inject.pop_front() {
                raw.events.extend(group);
                ctx.request_repaint();
            }
            edge_resize(&mut p.chrome, ctx, raw, true, p.layout_log);
            if let Some(play) = &mut p.play {
                play.player.raw_input(raw);
            }
        });
    }
}

/// A press on an edge of the window of `raw` resizes it (REQ-UX-102), before any widget sees it.
fn edge_resize(chrome: &mut crate::app_window::Chrome, ctx: &egui::Context, raw: &mut egui::RawInput, on: bool, log: bool) {
    let normal = !raw.viewport().maximized.unwrap_or(false) && !raw.viewport().fullscreen.unwrap_or(false);
    let window = raw.screen_rect.unwrap_or_else(|| ctx.input_for(raw.viewport_id, |i| i.content_rect()));
    if let Some(e) = chrome.edge_input(&mut raw.events, window, on && normal) {
        if log {
            eprintln!("[ui] window resize start edge={}", e.name());
        }
        ctx.send_viewport_cmd_to(raw.viewport_id, egui::ViewportCommand::BeginResize(e.direction()));
    }
}

/// The resize cursor on an edge of the window that is drawn. After the page or the player set theirs.
fn edge_cursor(chrome: &crate::app_window::Chrome, ctx: &egui::Context) {
    let normal = ctx.input(|i| !i.viewport().maximized.unwrap_or(false) && !i.viewport().fullscreen.unwrap_or(false));
    if let Some(e) = chrome.hover_edge(ctx.content_rect(), normal)
        && !ctx.input(|i| i.pointer.any_down())
    {
        ctx.set_cursor_icon(e.cursor());
    }
}

struct App {
    /// Remembers the window state of the browse and player screens (REQ-UX-096). None in tests.
    winstate: Option<crate::window_state::Tracker>,
    /// The title bar parts of the app: edges, drag of the top bar (UX-CSD-TITLEBAR).
    chrome: crate::app_window::Chrome,
    /// The player window of YouTube (Y-POPUP-PLAY).
    pop: Popup,
    model: Model,
    loader: Loader,
    /// Catalog and opener of each service: a title plays with those of its service.
    services: Services,
    mode: Mode,
    /// Worker threads of cancelled starts that may still finish an engine. Joined before the
    /// next start (one license at a time) and at the end.
    pending: Vec<JoinHandle<()>>,
    /// True while a start runs or `pending` is not empty: Ctrl-C then waits for the license
    /// release (`interrupt::STARTING`; a flag of its own in tests).
    starting: &'static AtomicBool,
    /// Attempt number of the current play request (1, then +1 per retry after E123).
    attempt: u32,
    /// The reopen after an expired license of the current play request (DEF-PAUSE-EXPIRE).
    reopen: Reopened,
    /// `Episodes::unattended` of the current play request (REQ-UX-033): `Model::play_unattended`,
    /// taken with the request. 0 after a cancelled or failed start.
    unattended: u32,
    /// The page events of each service's home now (REQ-UX-089): read again after each home
    /// answer and each page update.
    events: HashMap<ServiceId, PageTimer>,
    x11: bool,
    /// The window close was asked for after Ctrl-C.
    closing: bool,
    /// X11: the window left fullscreen when the player closed; put it back (review N1).
    restore: Option<ui::FsRestore>,
    art: Art,
    ctx: egui::Context,
    t0: Instant,
    script: VecDeque<(Duration, String)>,
    /// Pointer events of `tap=` actions, one group per frame (`raw_input_hook`).
    inject: VecDeque<Vec<Event>>,
    wheel: f32,
    /// Horizontal wheel lines not yet used (smooth scrolling, DEF-BRW-HWHEEL).
    hwheel: f32,
    /// Page and home row of `hwheel`.
    hwheel_at: (PageKind, usize),
    /// Login hooks of the services (M5): the login data file of the re-login screen.
    auth: Auths,
    /// The login data file check while the re-login screen is open (REQ-MSV-042).
    watch: Option<Watch>,
    /// The login data file of Disney+ replaced by another program while the window runs
    /// (DEF-DSN-NOPLAYBACK).
    login_watch: profile::LoginWatch,
    /// Profile menus (P2, `browse_profile`).
    profiles: Profiles,
    profile_worker: profile::Worker,
    /// Removed services and the remove and add screens (M6, `browse_services`).
    set: ServiceSet,
    /// Windows self-update (X1-WIN-AUTOUPDATE): the check, the download, the replace.
    upd: crate::update::Updater,
    /// The settings screen (UX-MERGED-MODE), when open.
    settings_ui: Option<bset::Screen>,
    /// The account hub (UX-ACCOUNT-HUB), when open, and the logout that runs for it.
    accounts_ui: Option<acct::Hub>,
    logout_rx: Option<(ServiceId, std::sync::mpsc::Receiver<Result<(), String>>)>,
    /// The transition to the next episode (REQ-UX-035).
    flow: Flow,
    /// The home tile under the mouse and its card (UX-CARD, `hover_card`).
    hover: Option<home::Hover>,
    /// The card's rectangle in the last frame.
    card_rect: Option<Rect>,
    /// The card that shrinks after the mouse left it (REQ-UX-004, `hover_card`).
    card_closing: Option<home::Closing>,
    /// `hover_card` ran in this frame (else the card closes).
    card_frame: bool,
    /// The button of the open card with the keyboard focus (`Tab`, UX-MYLIST, REQ-UX-051).
    card_focus: Option<home::CardHit>,
    /// `Tab` presses taken from the raw input (`raw_input_hook`), `true` with Shift: on the
    /// details page and an open card the app moves the focus, not egui.
    tabs: Vec<bool>,
    /// The hand pointer is shown (REQ-UX-065, `cursor`).
    hand: bool,
    /// `NFVIEW_UI_LAYOUT=1`: layout and pointer lines for tests (REQ-UX-063, 065, 066).
    layout_log: bool,
    last_layout: HashMap<&'static str, String>,
    /// The loading screen shows (REQ-UX-070): the kind of its start (`play`, `next`) for the
    /// `[ui] loading` lines; None once it ended or a player took it over.
    loading: Option<&'static str>,
    /// Smooth scrolling of the page, the home rows and the episode list (UX-SMOOTH-SCROLL).
    scroll: crate::browse_scroll::Scrolls,
    /// Drag and fling (UX-FLICK-SCROLL).
    flick: crate::browse_scroll::Flick,
    /// The right-click menu (UX-CONTEXT-MENU-BROWSE, REQ-UX-073 to 075).
    ctxmenu: crate::context_menu::Host<CtxTarget>,
    /// A place right-clicked in this frame, and the pointer (`context_frame`).
    ctx_right: Option<(CtxTarget, Pos2)>,
    /// The focused place in this frame and its rectangle: the menu key and Shift+F10 open its
    /// menu at its top left.
    ctx_focus: Option<(CtxTarget, Rect)>,
}

/// What a right-click menu is for (UX-CONTEXT-MENU-BROWSE).
#[derive(Clone, Debug)]
enum CtxTarget {
    /// A card: a home or page tile, the open card, or a search result.
    Card { service: ServiceId, item: TitleRef, at: CardAt },
    /// Episode `i` of the details page.
    Episode(usize),
}

/// Where a card of a right-click menu is: its `details` item clicks it there.
#[derive(Clone, Copy, Debug)]
enum CardAt {
    /// Home row and column (of the shown tab).
    Home(usize, usize),
    /// Search group and result.
    Search(usize, usize),
}

pub struct Options {
    pub posters: poster::Config,
    pub title: String,
    /// Login hooks per service (M5): catalog cache, re-login screen. A service without them
    /// shows a not-logged-in home as an error.
    pub auth: Auths,
    /// Play in a window of the platform instead of this window (`browse --fake` on Windows,
    /// X1-WIN-PLAY-TEST). None: the engine plays in this window.
    pub external: Option<external::Player>,
    /// The catalog of the YouTube pages (Y-UI). None: no YouTube item in the top bar.
    pub youtube: Option<Arc<dyn crate::browse_youtube::YtSource>>,
    /// Opens a YouTube video for playback (Y-UI-WATCH-PLAY, `youtube_open`). YouTube is not a
    /// service of the home (`Services`), so its opener is here. None: a YouTube play shows
    /// `NOT_WIRED`.
    pub youtube_opener: Option<Opener>,
}

/// Open the browse window and run until it closes. The home page has one section per service
/// of `services`; search asks every service.
pub fn run(services: Services, opts: Options) -> Result<()> {
    let list: Vec<ServiceId> = services.keys().copied().collect();
    if list.is_empty() {
        bail!("browse: no service");
    }
    let mut wgpu_options = egui_wgpu::WgpuConfiguration::default();
    if let egui_wgpu::WgpuSetup::CreateNew(c) = &mut wgpu_options.wgpu_setup {
        c.power_preference = wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::LowPower);
        // Vulkan only, GL when Vulkan has no adapter: GL costs about 16 MiB PSS (TD-PSS-VULKAN).
        c.instance_descriptor.backends = crate::gpu_select::backends();
    }
    // The window opens in the remembered state of the browse screen (REQ-UX-096).
    let win = crate::window_state::Startup::load();
    if let Some(s) = win.browse_screen() {
        crate::window_state::log_restore(crate::window_state::Which::Browse, &s, win.source);
    } else {
        let [w, h] = crate::theme::window_size();
        eprintln!("[ui] window restore screen=browse state=normal size={w}x{h} pos=- source=env");
    }
    let native = eframe::NativeOptions {
        // No narrower than the narrowest top bar (review F1 of #271, `home::bar_min_width`).
        viewport: crate::app_window::browse_viewport(opts.title.clone(), win.browse_screen().as_ref()).with_min_inner_size([home::bar_min_width(), 0.0]),
        wgpu_options,
        ..Default::default()
    };
    let mut opts = Some(opts);
    interrupt::install();
    eframe::run_native(
        "omniplay",
        native,
        Box::new(move |cc| {
            subs_render::install_fonts(&cc.egui_ctx);
            set_style(&cc.egui_ctx);
            let mut opts = opts.take().expect("app created once");
            let ctx = cc.egui_ctx.clone();
            let wake_ctx = ctx.clone();
            let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || wake_ctx.request_repaint());
            let mut loader = Loader::new(sources(&services), wake.clone());
            loader.set_auth(opts.auth.clone());
            let wake_for_update = wake.clone();
            let wake_for_yt = wake.clone();
            let profile_worker = profile::Worker::new(sources(&services), wake);
            interrupt::set_ctx(ctx.clone());
            let now = Instant::now();
            // Removed services (M6): no section, no request, no profile flow.
            let mut set = ServiceSet::load(&list, crate::userenv::services_file());
            for l in set.logs.drain(..) {
                eprintln!("[browse] {l}");
            }
            let enabled = set.enabled();
            let mut model = Model::held(&enabled, &enabled, now);
            // The display mode (UX-MERGED-MODE, REQ-MSV-070): one log line, a warning for a bad value.
            let (mode, source, warn) = bset::read(crate::settings::Settings::load(&crate::settings::file()));
            if let Some(w) = warn {
                eprintln!("{w}");
            }
            eprintln!("{}", bset::log_line(mode, source));
            model.view_mode = mode;
            // The YouTube pages (Y-UI): a page of the top bar, not a service of the home.
            model.nav.yt = opts.youtube.take().map(|s| crate::browse_youtube::Yt::new(s, wake_for_yt));
            model.anim.enable(std::env::var("NFVIEW_UI_LAYOUT").is_ok_and(|v| v == "1"));
            // The top bar pages of each service (UX-NAV-BAR): no request.
            for (id, s) in &services {
                model.set_pages(*id, s.source.pages());
                // My list (UX-MYLIST): no request.
                if s.source.list_supported() {
                    model.lists.supported.insert(*id);
                }
                // The 提醒我 bell (UX-REMIND): no request.
                if s.source.remind_supported() {
                    model.reminders.supported.insert(*id);
                    model.home.head.remind.insert(*id);
                }
                // 讚 (UX-RATING-NF): no request.
                if s.source.thumb_supported() {
                    model.thumbs.supported.insert(*id);
                }
            }
            // Only Disney+: its login data is replaced by `omniplay login disney` while the window
            // runs (DEF-DSN-NOPLAYBACK). The Netflix profile flow is as before.
            let login_watch = {
                let ctx = ctx.clone();
                let files = opts.auth.iter().filter(|(s, _)| **s == ServiceId::Disney).map(|(s, a)| (*s, a.file.clone())).collect::<Vec<_>>();
                profile::LoginWatch::start(files, Arc::new(move || ctx.request_repaint()))
            };
            let art = Art { posters: None, poster_cfg: opts.posters, tex: HashMap::new(), frame: 0, loading: 0, shown: 0, was_loading: 0 };
            Ok(Box::new(App {
                pop: Popup::default(),
                winstate: Some({
                    let t = crate::window_state::Tracker::new(&win, crate::settings::file());
                    t.register();
                    t
                }),
                chrome: Default::default(),
                // Each home loads once the profile of its service is set (P2).
                model,
                loader,
                services: services.clone(),
                mode: Mode::Browse,
                pending: Vec::new(),
                starting: &interrupt::STARTING,
                attempt: 1,
                reopen: Reopened::default(),
                unattended: 0,
            events: HashMap::new(),
                x11: ui::is_x11(cc),
                closing: false,
                restore: None,
                art,
                ctx,
                t0: now,
                script: parse_script(&std::env::var("NFVIEW_UI_SCRIPT").unwrap_or_default()),
                inject: VecDeque::new(),
                wheel: 0.0,
                hwheel: 0.0,
                hwheel_at: (PageKind::Home, 0),
                login_watch,
                auth: opts.auth,
                watch: None,
                profiles: Profiles::new(&enabled, crate::userenv::services_file()),
                profile_worker,
                set,
                upd: crate::update::Updater::start(wake_for_update),
                settings_ui: None,
                accounts_ui: None,
                logout_rx: None,
                flow: Flow { external: opts.external, yt_opener: opts.youtube_opener, ..Flow::default() },
                hover: None,
                card_rect: None,
                card_closing: None,
                card_frame: false,
                card_focus: None,
                tabs: Vec::new(),
                hand: false,
                layout_log: std::env::var("NFVIEW_UI_LAYOUT").is_ok_and(|v| v == "1"),
                last_layout: HashMap::new(),
                loading: None,
                scroll: Default::default(),
                flick: Default::default(),
                ctxmenu: crate::context_menu::Host::new(std::env::var("NFVIEW_UI_LAYOUT").is_ok_and(|v| v == "1")),
                ctx_right: None,
                ctx_focus: None,
            }))
        }),
    )
    .map_err(|e| anyhow!("eframe: {e}"))
}

/// The catalog of each service.
fn sources(services: &Services) -> Sources {
    services.iter().map(|(id, s)| (*id, s.source.clone())).collect()
}

/// A copy of the poster settings (`poster::Config` has no `Clone`).
fn copy_cfg(c: &poster::Config) -> poster::Config {
    poster::Config {
        cache_dir: c.cache_dir.clone(),
        disk_limit: c.disk_limit,
        mem_limit: c.mem_limit,
        ttl: c.ttl,
        workers: c.workers,
        queue_limit: c.queue_limit,
        max_bytes: c.max_bytes,
        max_dim: c.max_dim,
        retry_delay: c.retry_delay,
        fail_backoff: c.fail_backoff,
        read_timeout: c.read_timeout,
        allow_http: c.allow_http,
        allow_files: c.allow_files,
        debug: c.debug,
        log: c.log.clone(),
    }
}

/// `rrggbbaa` of `c` (not premultiplied), for the `NFVIEW_UI_LAYOUT` lines.
fn rgba(c: Color32) -> String {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    format!("{r:02x}{g:02x}{b:02x}{a:02x}")
}

fn set_style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.selection.bg_fill = SELECTION_BG;
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    for (w, g) in [(&mut v.widgets.inactive, WIDGET_INACTIVE), (&mut v.widgets.hovered, WIDGET_HOVERED), (&mut v.widgets.active, WIDGET_ACTIVE)] {
        w.weak_bg_fill = g;
        w.bg_fill = g;
        w.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    }
    v.text_cursor.stroke = Stroke::new(2.0, ACCENT);
    v.window_fill = WINDOW_FILL;
    v.panel_fill = BG;
    ctx.set_visuals(v);
}

/// The player window (Y-POPUP-PLAY).
impl App {
    /// A YouTube video starts, plays or shows its error: the player window is open.
    fn popup(&self) -> bool {
        let req = match &self.mode {
            Mode::Waiting(req) => req,
            Mode::Starting(s) => &s.req,
            Mode::Playing(p) => &p.req,
            Mode::Browse => return self.pop.failed.is_some(),
            Mode::External(_) => return false,
        };
        req.id.service == ServiceId::YouTube
    }

    /// The browse window shows the browse view and takes its keys: nothing plays, or it plays in
    /// the player window (REQ-YT-144).
    fn browsing(&self) -> bool {
        matches!(self.mode, Mode::Browse) || self.popup()
    }

    /// Open or close the player window after a change of `popup`.
    fn popup_sync(&mut self, now: Instant) {
        match (self.popup(), self.pop.window.is_some()) {
            (true, false) => {
                let (winstate, saved) = self.winstate.as_ref().map(|w| w.popup(now)).unzip();
                self.pop.window = Some(crate::app_window::player_viewport("omniplay 播放", saved.flatten().as_ref()));
                self.pop.winstate = winstate;
                self.pop.chrome = Default::default();
                self.pop.chrome.set_decorated(!self.chrome.client());
                self.pop.script = true;
                let browse = self.ctx.global_style();
                ui::set_style(&self.ctx);
                self.pop.style = Some(self.ctx.global_style());
                self.ctx.set_global_style(browse);
                self.ctx.add_plugin(PopupHook);
                popup_log("open service=youtube".into());
            }
            (false, true) => {
                popup_log(format!("close via={}", popup_via(self.pop.via)));
                self.pop = Popup::default();
                if let Some(y) = self.model.nav.yt.as_mut() {
                    y.play_over();
                }
                // The keyboard focus goes back to the browse window (REQ-YT-142 (c)).
                self.ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
            }
            _ => {}
        }
    }

    /// End what the player window shows. The window closes, unless another video starts at once.
    fn popup_close(&mut self, via: &'static str, now: Instant) {
        self.pop.via = via;
        self.pop.failed = None;
        self.cancel_start(via, now);
        self.end_play(via);
    }

    /// One pass of the player window.
    fn popup_frame(&mut self, frame: &mut eframe::Frame, now: Instant) {
        self.popup_sync(now);
        let Some(window) = self.pop.window.clone() else { return };
        let play = match std::mem::replace(&mut self.mode, Mode::Browse) {
            Mode::Playing(p) => Some(p),
            m => {
                self.mode = m;
                None
            }
        };
        let input = PopupInput { chrome: std::mem::take(&mut self.pop.chrome), inject: std::mem::take(&mut self.pop.inject), play, layout_log: self.layout_log };
        POPUP_INPUT.set(Some(input));
        let ctx = self.ctx.clone();
        let browse = ctx.global_style();
        if let Some(s) = &self.pop.style {
            ctx.set_global_style(s.clone());
        }
        // eframe does not call the ui when the window could not be made, and egui panics on that.
        // - Read in egui 0.38: the panic is the `out.expect(...)` of `show_viewport_immediate`. No lock
        //   is held there (only a shared borrow of the renderer, which the unwind gives back).
        // - `Cargo.toml` must not set `panic = "abort"`: the panic could not be caught and the
        //   program would end.
        // - On an egui update, read this code and the test `no_player_window_ends_the_play_once` again.
        let shown = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ctx.show_viewport_immediate(player_id(), window, |ui, _| self.popup_ui(ui, frame, now))));
        ctx.set_global_style(browse);
        if let Err(e) = shown {
            // Any other panic is a bug and goes on.
            if !no_window_panic(e.as_ref()) {
                std::panic::resume_unwind(e);
            }
            self.popup_open_failed(POPUP_INPUT.take().and_then(|i| i.play));
        }
        self.popup_sync(now);
    }

    /// The player window could not be made: the play ends as when the window closes, and is not
    /// tried again (REQ-YT-142 (h)). `play`: what `popup_frame` took out of the mode.
    fn popup_open_failed(&mut self, play: Option<Box<Playing>>) {
        popup_log("open failed".into());
        if let Some(p) = play {
            self.mode = Mode::Playing(p);
        }
        self.popup_close(OPEN_FAILED, Instant::now());
        // The error of an ad (`end_play`) would open the window again.
        self.pop.failed = None;
        // The engine finish can take a while: the notice has its full time.
        self.model.notice = Some(("無法開啟播放視窗".into(), Instant::now()));
    }

    fn popup_ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame, now: Instant) {
        if let Some(i) = POPUP_INPUT.take() {
            self.pop.chrome = i.chrome;
            self.pop.inject = i.inject;
            if let Some(p) = i.play {
                self.mode = Mode::Playing(p);
            }
        }
        let ctx = self.ctx.clone();
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, Color32::BLACK);
        if let Some(w) = &mut self.pop.winstate {
            w.frame(&ctx, crate::window_state::Which::YouTube, now);
        }
        if let Some(path) = self.pop.shot.take() {
            self.screenshot(&path);
        }
        // The window system closes the window; `Alt`+`F4` too, where the app gets the key.
        let asked = ctx.input(|i| i.viewport().close_requested());
        if asked {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if asked || ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::F4)) {
            return self.popup_close("wm", now);
        }
        let mut buttons = true;
        if let Mode::Playing(p) = &mut self.mode {
            // The playlist panel can come after the start (REQ-YT-092).
            p.player.set_plays_on(self.model.nav.yt.as_ref().is_some_and(|y| y.can_autoplay()));
            p.player.set_chapters(self.model.nav.yt.as_ref().map_or(&[], |y| y.playing_chapters(&p.req.id.id)));
            p.player.set_title_bar(self.pop.chrome.client());
            let state = p.player.update(ui, frame);
            buttons = p.player.window_buttons_shown();
            match state {
                ui::PlayerState::Running => {
                    if let Some(next) = p.player.take_video_step() {
                        self.yt_step(next, now);
                    }
                }
                // `Q` on the end screen closes only this window (REQ-YT-142 (f)).
                ui::PlayerState::Closed(ui::QUIT) => return self.popup_close("Q", now),
                ui::PlayerState::Closed(via) => return self.popup_close(via, now),
                ui::PlayerState::Retry => return self.retry_play(now),
                ui::PlayerState::Reopen => return self.reopen_play(now),
                ui::PlayerState::NextStage => return self.next_stage(now),
            }
        } else if let Some(via) = self.popup_wait(ui, full, now) {
            return self.popup_close(via, now);
        }
        if buttons {
            self.popup_buttons(full, now);
        }
        edge_cursor(&self.pop.chrome, &ctx);
    }

    /// The player window without a player: the loading screen, or the error of the start. Gives
    /// the way it is closed (REQ-YT-142 (f)).
    fn popup_wait(&mut self, ui: &mut egui::Ui, full: Rect, now: Instant) -> Option<&'static str> {
        let key = [(Key::Escape, "Esc"), (Key::Q, "Q"), (Key::Backspace, "Backspace")].into_iter().find(|(k, _)| self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, *k)));
        if let Some((_, via)) = key {
            return Some(via);
        }
        if self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F)) {
            let on = !self.window_flags().1;
            self.say(now, format!("player window fullscreen {} via=F", if on { "on" } else { "off" }));
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
        }
        match &self.pop.failed {
            Some(msg) => {
                ui::draw_message(ui, msg);
                ui::draw_back_to_browse(ui).then_some("button")
            }
            None => {
                ui::paint_loading(ui, full, true);
                None
            }
        }
    }

    /// The window buttons at the top right of the player window, as in the browse window. Not in
    /// fullscreen, not with a system title bar.
    fn popup_buttons(&mut self, full: Rect, now: Instant) {
        use crate::app_window::WinButton as W;
        let (max, fullscreen) = self.window_flags();
        if !self.pop.chrome.client() || fullscreen {
            return;
        }
        let bar = Rect::from_min_size(full.min, Vec2::new(full.width(), TOP_BAR));
        match crate::app_window::draw_buttons(&self.ctx, bar, home::bar_pad(bar.width()), max, None, None) {
            Some(W::Minimize) => self.ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
            Some(W::Maximize) => self.ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max)),
            Some(W::Close) => self.popup_close("x", now),
            None => {}
        }
    }

    /// The window that the test actions work on.
    fn script_window(&self) -> egui::ViewportId {
        if self.pop.script { player_id() } else { egui::ViewportId::ROOT }
    }

    /// The waiting pointer and key events of the test actions for that window.
    fn script_queue(&mut self) -> &mut VecDeque<Vec<Event>> {
        if self.pop.script { &mut self.pop.inject } else { &mut self.inject }
    }
}

impl App {
    fn secs(&self, now: Instant) -> f64 {
        now.saturating_duration_since(self.t0).as_secs_f64()
    }

    /// Log line, printed at once (keeps the order with the engine and player lines).
    fn say(&mut self, now: Instant, msg: impl AsRef<str>) {
        self.model.log(now, msg);
        for l in self.model.logs.drain(..) {
            eprintln!("{l}");
        }
    }

    fn join_pending(&mut self) {
        for h in self.pending.drain(..) {
            if !h.is_finished() {
                log_at(self.t0, "waiting for a cancelled playback start to end");
            }
            let _ = h.join();
        }
        self.sync_starting();
    }

    /// The loading screen of a start shows instead of the page (REQ-UX-070), from the press of
    /// a direct play on (its details load first, `direct_wait`). The transition has its own
    /// (`transit_frame`).
    fn starting_screen(&self) -> bool {
        self.flow.transit.is_none() && ((matches!(self.mode, Mode::Starting(_) | Mode::Waiting(_)) && !self.popup()) || self.direct_wait())
    }

    /// A direct play from the home page waits for its details (DEF-PLAY-OPENS-DETAIL).
    fn direct_wait(&self) -> bool {
        self.flow.transit.is_none() && self.browsing() && self.model.direct_wait()
    }

    /// The loading screen of a start of `kind` (`play`, `next`) shows (REQ-UX-070):
    /// `NFVIEW_UI_LAYOUT=1` logs it once, not again while it shows.
    fn loading_show(&mut self, kind: &'static str, now: Instant) {
        if self.loading.replace(kind).is_none() && self.layout_log {
            eprintln!("[ui] loading show kind={kind} t={:.3} epoch={:.3}", self.secs(now), ui::epoch());
        }
    }

    /// The loading screen ends without a player: `reason` is `cancel` or `error`. Once a
    /// player opens, it ends the screen at its first frame (`ui::Player::set_loading`).
    fn loading_hide(&mut self, reason: &str, now: Instant) {
        if self.loading.take().is_some() && self.layout_log {
            eprintln!("[ui] loading hide reason={reason} t={:.3} epoch={:.3}", self.secs(now), ui::epoch());
        }
    }

    /// Set the start flag of Ctrl-C from the state: a start runs (the loading screen) or a cancelled
    /// start has not been joined. Runs after each change of these (DEF-BROWSE-CTRLC); the
    /// flag is set before a start thread is made (`spawn_start`).
    fn sync_starting(&self) {
        let on = matches!(self.mode, Mode::Starting(_) | Mode::Waiting(_) | Mode::External(_)) || !self.pending.is_empty();
        self.starting.store(on, Ordering::SeqCst);
    }

    /// Join the cancelled starts that have ended. Returns true when none is left.
    fn pending_done(&mut self) -> bool {
        let (done, running): (Vec<_>, Vec<_>) = self.pending.drain(..).partition(|h| h.is_finished());
        for h in done {
            let _ = h.join();
        }
        self.pending = running;
        self.sync_starting();
        self.pending.is_empty()
    }

    /// Start opening `req` on a worker thread (the loading screen). While a cancelled start has
    /// not ended, wait for it in `poll_start` (it may still hold a license).
    fn start_play(&mut self, req: PlayReq, now: Instant) {
        // REQ-UX-072 (3): `[ui] trailer start` (a model line) before `[ui] loading show`.
        if req.trailer {
            for l in self.model.take_logs() {
                eprintln!("{l}");
            }
        }
        self.pop.failed = None;
        self.loading_show(if self.flow.transit.is_some() { "next" } else { "play" }, now);
        if !self.pending_done() {
            self.say(now, format!("play waits for a cancelled start id={}", req.log_id()));
            self.mode = Mode::Waiting(req);
            return;
        }
        if self.services.get(&req.id.service).is_some_and(|s| if req.trailer { s.trailer.is_none() } else { s.opener.is_none() })
            || (req.id.service == ServiceId::YouTube && self.flow.yt_opener.is_none())
        {
            return self.not_wired(req, now);
        }
        if let Some(start) = self.flow.external.clone() {
            return self.start_external(start, req, now);
        }
        self.attempt = 1;
        self.reopen = Reopened::default();
        self.say(now, format!("play service={} id={}", req.id.service.name(), req.log_id()));
        self.say(now, format!("play prepare id={}", req.log_id()));
        self.next_start(&req, now);
        let Some(work) = self.start_work(&req) else { return self.no_service(req, now) };
        let fail = self.flow.fail_starts > 0;
        self.flow.fail_starts = self.flow.fail_starts.saturating_sub(1);
        let delay = self.flow.delay_start.take();
        if fail || delay.is_some() {
            self.say(now, format!("play start test action id={} fail={fail} delay_ms={}", req.log_id(), delay.map_or(0, |d| d.as_millis())));
        }
        self.spawn_start(req, now, injected(fail, delay, work));
    }

    /// Start `req` in a window of the platform (`Options::external`): no opener, no engine.
    fn start_external(&mut self, start: external::Player, req: PlayReq, now: Instant) {
        self.say(now, format!("play service={} id={} external", req.id.service.name(), req.log_id()));
        let req_start = external::Start { title: self.model.bar_title(&req).text(), fullscreen: self.window_state().0, play: self.model.play_title(&req) };
        let wake_ctx = self.ctx.clone();
        let session = start(req_start, Arc::new(move || wake_ctx.request_repaint()));
        self.mode = Mode::External(Box::new(External { req, session, playing: false, failed: None }));
        self.sync_starting();
    }

    /// The events of the external player. Runs from `logic`, so also while this window is
    /// hidden under the player window.
    fn poll_external(&mut self, now: Instant) {
        loop {
            let Mode::External(x) = &mut self.mode else { return };
            let Some(e) = x.session.poll() else { return };
            match e {
                external::Event::Playing => {
                    x.playing = true;
                    let line = format!("playing id={} title={}", x.req.log_id(), x.req.title.id);
                    if !x.req.trailer {
                        crate::play_history::record_async(x.req.title.service, &x.req.title.id, &x.req.id.id);
                    }
                    self.say(now, line);
                    self.art.free();
                    self.loading_hide("playing", now);
                    self.transit_done(now);
                }
                external::Event::Ended(via) => {
                    self.end_external(via, now);
                    // `Q` on the post-play screen ends the program, as in this window.
                    if after_close(via) == AfterClose::Quit {
                        self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                external::Event::Failed(msg) => {
                    x.failed = Some(msg.clone());
                    let line = format!("play error id={} ({msg})", x.req.log_id());
                    self.say(now, line);
                    self.loading_hide("error", now);
                    self.transit_done(now);
                }
            }
            self.ctx.request_repaint();
        }
    }

    /// Stop the external player (its session closes) and go back to the page before the play.
    fn end_external(&mut self, via: &str, now: Instant) {
        // Any other mode stays: `replace` would drop it (a start, so never cancelled).
        if !matches!(self.mode, Mode::External(_)) {
            return;
        }
        let Mode::External(x) = std::mem::replace(&mut self.mode, Mode::Browse) else { return };
        let External { req, session, failed, .. } = *x;
        drop(session);
        self.loading_hide("cancel", now);
        self.unattended = 0;
        self.say(now, format!("play end id={} via={via}", req.log_id()));
        self.sync_starting();
        // The program ends: no new catalog request.
        if matches!(via, "exit" | "Ctrl-C") {
            return;
        }
        if req.trailer {
            self.model.trailer_end(if failed.is_some() { "error" } else { crate::trailer::end_reason(via) });
            for l in self.model.take_logs() {
                eprintln!("{l}");
            }
            self.model.trailer_back(now);
        } else {
            if let Some(svc) = self.services.get(&req.id.service) {
                svc.source.after_play(&req.id.id);
            }
            self.model.after_play(now);
        }
        self.flush();
    }

    /// The browse window while the external player is open: its keys go to the player once it
    /// plays. `Esc` or `Q` cancels while it loads, and leaves the error screen after a failure.
    fn external_frame(&mut self, ui: &mut egui::Ui, now: Instant) {
        let keys: Vec<Key> = external::KEYS.into_iter().filter(|k| self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, *k))).collect();
        let Mode::External(x) = &mut self.mode else { return };
        let mut back = None;
        for k in keys {
            // While it loads and on the error screen the player takes no command: stop here.
            if x.playing && x.failed.is_none() {
                if let Some(c) = external::command(k) {
                    x.session.send(c);
                }
            } else if matches!(k, Key::Escape | Key::Q) {
                back = Some(if k == Key::Q { "Q" } else { "Esc" });
            }
        }
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, Color32::BLACK);
        match &x.failed {
            Some(m) => ui::draw_message(ui, m),
            None if x.playing => ui::draw_message(ui, "正在播放視窗中播放。按 Esc 返回。"),
            None => ui::paint_loading(ui, full, true),
        }
        if let Some((t, _)) = self.script.front() {
            self.ctx.request_repaint_after((self.t0 + *t).saturating_duration_since(now));
        }
        if let Some(via) = back {
            self.end_external(via, now);
            self.ctx.request_repaint();
        }
    }

    /// The start work of `req` with the opener of its service.
    fn start_work(&mut self, req: &PlayReq) -> Option<impl FnOnce(&AtomicBool) -> StartResult<Started> + Send + 'static> {
        let opener = if req.id.service == ServiceId::YouTube {
            self.flow.yt_opener.clone()?
        } else {
            let svc = self.services.get(&req.id.service)?;
            if req.trailer { crate::trailer::opener(svc.trailer.clone()?, req.title.clone()) } else { svc.opener.clone()? }
        };
        let mut title = self.model.play_title(req);
        if let Some((_, s)) = self.flow.next_start.as_ref().filter(|(k, _)| *k == req.id) {
            title.start_s = *s;
        }
        if let Some((_, s)) = self.flow.yt_start.take_if(|(k, _)| *k == req.id) {
            title.start_s = s;
        }
        let carry = self.flow.carry.as_ref().filter(|(k, _)| *k == req.id).map(|(_, c)| c.clone());
        let episodes = self.model.play_episodes(req, self.unattended);
        // Lead decision 166: no credits position (the GraphQL episode list has none): read it
        // while the episode plays (`App::prefetch_credits`).
        self.flow.late_credits = episodes.as_ref().filter(|e| e.credits_s.is_none()).map(|e| (req.id.clone(), e.late_credits.clone()));
        let work = start_work(opener, req.id.clone(), title, self.model.bar_title(req), episodes, carry, self.model.play_intro(req), self.model.play_recap(req), self.t0, req.log_id().to_string());
        let trailer = req.trailer;
        Some(move |c: &AtomicBool| {
            let r = work(c);
            if trailer && let Ok(st) = &r {
                crate::trailer::log_path(st.view.clear());
            }
            r
        })
    }

    /// The start of `req` when it is the next episode (the transition is on, REQ-UX-035):
    /// `playreport::next_start` with the postplay data of the episode before, as far as it has
    /// come (no wait, REQ-UX-036). One log line. Another play: no next start.
    fn next_start(&mut self, req: &PlayReq, now: Instant) {
        self.flow.next_start = None;
        self.flow.carry = None;
        let Some((next, carry)) = self.flow.transit.as_ref().map(|t| (!t.picked, t.carry.clone())) else { return };
        if req.id == req.title {
            return;
        }
        // Every way to the next episode carries the choice, also the panel (REQ-PLAY-063).
        self.flow.carry = carry.map(|c| (req.id.clone(), c));
        let pp = match &self.flow.postplay.lock().unwrap_or_else(|e| e.into_inner()).value {
            Some(v) => v.clone(),
            None => {
                eprintln!("[browse] postplay: none (not read yet)");
                None
            }
        };
        let start = self.model.next_start(req, pp.as_ref().map(|p| (p.next_id.as_str(), p.next_start_ms)), next);
        self.say(now, start.line());
        self.flow.next_start = Some((req.id.clone(), start.s));
    }

    /// Read the postplay data of the episode `req` that now plays, on a worker thread
    /// (REQ-UX-036: before its countdown). A movie: nothing. The slot holds None until the
    /// answer comes; an answer of an older play is dropped.
    fn prefetch_postplay(&mut self, req: &PlayReq) {
        if req.id == req.title {
            return;
        }
        let Some(src) = self.services.get(&req.id.service).map(|s| s.source.clone()) else { return };
        let slot = self.flow.postplay.clone();
        let play = {
            let mut g = slot.lock().unwrap_or_else(|e| e.into_inner());
            g.play += 1;
            g.value = None;
            g.play
        };
        let id = req.id.id.clone();
        let r = std::thread::Builder::new().name("postplay".into()).spawn(move || {
            let v = src.postplay(&id);
            let mut g = slot.lock().unwrap_or_else(|e| e.into_inner());
            if g.play == play {
                g.value = Some(v);
            }
        });
        if let Err(e) = r {
            eprintln!("[browse] postplay: none (no thread: {e})");
        }
    }

    /// Read the credits position of the episode `req` that now plays, when it was not known at
    /// the start (lead decision 166), on a worker thread (`read_credits`).
    fn prefetch_credits(&mut self, req: &PlayReq) {
        let Some((_, slot)) = self.flow.late_credits.take().filter(|(k, _)| *k == req.id) else { return };
        let Some(src) = self.services.get(&req.id.service).map(|s| s.source.clone()) else { return };
        let (id, t0) = (req.id.id.clone(), self.t0);
        let r = std::thread::Builder::new().name("credits".into()).spawn(move || read_credits(src.as_ref(), &id, &slot, t0));
        if let Err(e) = r {
            eprintln!("[browse] credits: none (no thread: {e})");
        }
    }

    /// A title of a service without an opener (M1): one neutral line, no play request, the
    /// details page stays.
    fn not_wired(&mut self, req: PlayReq, now: Instant) {
        self.loading_hide("error", now);
        self.unattended = 0;
        self.say(now, format!("play not wired service={} id={}", req.id.service.name(), req.log_id()));
        if self.flow.transit.is_some() {
            return self.transit_fail(NOT_WIRED.to_string(), now);
        }
        if let Some(y) = self.model.nav.yt.as_mut().filter(|_| req.id.service == ServiceId::YouTube) {
            y.play_over();
        }
        // A direct play: back on the home page, the notice over it.
        self.model.after_direct(now);
        self.model.notice = Some((NOT_WIRED.to_string(), now));
    }

    fn no_service(&mut self, req: PlayReq, now: Instant) {
        let msg = no_service_msg(&req);
        self.play_failed(req, &msg, now);
    }

    /// Retry after E123 (G7-RETRY): drop the player, then on a worker thread finish the old
    /// engine and start a new one (`retry_work`). The loading screen shows meanwhile; `Esc`
    /// cancels.
    fn retry_play(&mut self, now: Instant) {
        let Mode::Playing(p) = std::mem::replace(&mut self.mode, Mode::Browse) else { return };
        self.loading_show("play", now);
        let Playing { mut player, engine, req, report, license, ads, .. } = *p;
        self.restore = player.take_fs_restore();
        drop(player);
        // The old engine is finished on the start thread: busy before the stopper goes.
        self.starting.store(true, Ordering::SeqCst);
        interrupt::set_stopper(None);
        set_style(&self.ctx);
        // No cancelled start is left here: this play began after `pending_done` (review N3).
        self.attempt += 1;
        eprintln!("[play] retry after E123 (attempt {})", self.attempt);
        self.say(now, format!("play retry id={} attempt={}", req.log_id(), self.attempt));
        let t0 = self.t0;
        // The E123 attempt had no license, so its `PlayReport` has no `Reporter` (no events);
        // the new attempt gets a new one from `start_work` (B4-WIRE).
        let id = req.log_id().to_string();
        // A YouTube play is over (`PlayEnd`) after its engine.
        let old = (engine, report, license, ads);
        let finish = move |(e, r, l, _ads): (Engine, PlayReport, LicenseLog, Option<AdState>)| {
            finish_engine(e, &r, &l, t0, &id, "retry");
        };
        match self.start_work(&req) {
            Some(start) => {
                let work = retry_work(old, finish, start);
                self.spawn_start(req, now, work);
            }
            None => {
                // No opener: the old engine is still finished on the start thread (never on the
                // UI thread), then the start fails with the
                // `no_service` message (TD-MULTISRC review N1).
                let msg = no_service_msg(&req);
                let work = retry_work(old, finish, move |_: &AtomicBool| -> StartResult<Started> { Err(msg) });
                self.spawn_start(req, now, work);
            }
        }
    }

    /// An ad stage is over (it ended, or the user skipped it; Y-ADS-PLAY-2B), or the video is at a
    /// mid-roll break (Y-ADS-MIDROLL-BROWSE): finish its engine, then start the next stage on a start
    /// worker (the next ad, or the video). After a skip the other ads do not play. A failed ad
    /// stage ends the whole play (REQ-YT-084).
    fn next_stage(&mut self, now: Instant) {
        let (has_ads, failed) = match &self.mode {
            Mode::Playing(p) => (p.ads.is_some(), p.ad_error().is_some()),
            _ => return,
        };
        if !has_ads {
            return self.end_play("ended");
        }
        if failed {
            return self.end_play("error");
        }
        let Mode::Playing(p) = std::mem::replace(&mut self.mode, Mode::Browse) else { return };
        let Playing { mut player, engine, req, report, license, ads, audio_langs } = *p;
        let Some(mut ads) = ads else { return };
        ads.alive.store(false, Ordering::SeqCst);
        ads.paused = player.skipped_paused();
        let was_ad = ads.cur.is_some();
        if was_ad {
            // An ad that played to its end: `completePings`. A skipped one has sent `skipPings`.
            if let Some(run) = ads.run.as_ref().filter(|r| r.phase() == crate::youtube_ads::Phase::Ad) {
                run.stage_ended();
            }
        } else if let Some(b) = ads.at_break.take().and_then(|b| b.take()) {
            // The video is not over: no end of its statistics, no resume position.
            ads.run = Some(b.run);
            ads.rest = b.stages;
            ads.resume_s = Some(b.resume_s);
            let c = player.carry(&audio_langs);
            ads.kept = Some(Kept { tracks: crate::player_next::NextTracks { audio: c.audio.map_or_else(|| "-".into(), |a| a.lang), audio_match: true, subs: c.subs }, quality: player.quality_pick, speed: player.view.speed() });
        }
        let skipped = ads.run.as_ref().is_none_or(|r| r.phase() != crate::youtube_ads::Phase::Ad);
        let stage = loop {
            match ads.rest.pop_front() {
                Some(s) if s.ad.is_some() && skipped => {}
                other => break other,
            }
        };
        self.restore = player.take_fs_restore();
        drop(player);
        interrupt::set_stopper(None);
        let (t0, id) = (self.t0, req.log_id().to_string());
        let Some(stage) = stage else {
            finish_engine(engine, &report, &license, t0, &id, "error");
            return;
        };
        self.flow.yt_resume = ads.resume_s;
        self.loading_show("play", now);
        self.starting.store(true, Ordering::SeqCst);
        set_style(&self.ctx);
        eprintln!("[play] next stage after {}", if was_ad { "the ad" } else { "the video at a mid-roll break" });
        self.say(now, format!("play next stage id={}", req.log_id()));
        let fid = id.clone();
        let broken: Arc<OnceLock<&'static str>> = Arc::default();
        let b = broken.clone();
        let finish = move |(e, r, l): (Engine, PlayReport, LicenseLog)| {
            let net = e.stopper().net_error();
            // Only an ad: the video has played up to its break, so an error of its engine is late.
            if let Some(e) = finish_engine(e, &r, &l, t0, &fid, "stage").or(net).filter(|_| was_ad) {
                b.get_or_init(|| ui::ad_error_text(&e));
            }
        };
        let work = retry_work((engine, report, license), finish, stage_work(stage, ads, broken, t0, id));
        self.spawn_start(req, now, work);
    }

    /// The license or the stream URLs expired (DEF-PAUSE-EXPIRE 3.2): as `retry_play`, the old
    /// engine is finished first (its license released once, its progress reports ended), then
    /// the title starts again at the position of the expiry (whole seconds) with the same audio
    /// and subtitles (`Player::carry`). The loading screen shows meanwhile; `Esc` cancels. Once
    /// per play request.
    fn reopen_play(&mut self, now: Instant) {
        let Mode::Playing(p) = std::mem::replace(&mut self.mode, Mode::Browse) else { return };
        self.loading_show("play", now);
        let Playing { mut player, engine, req, report, license, audio_langs, ads } = *p;
        let start_s = reopen_start_s(player.reopen_at());
        let carry = player.carry(&audio_langs);
        self.restore = player.take_fs_restore();
        drop(player);
        self.starting.store(true, Ordering::SeqCst);
        interrupt::set_stopper(None);
        set_style(&self.ctx);
        self.reopen = Reopened { used: true, starting: true };
        eprintln!("[play] reopen after expiry id={} start_s={start_s}", req.log_id());
        // `start_work` takes the position and the choice of this request.
        self.flow.next_start = Some((req.id.clone(), start_s));
        self.flow.carry = Some((req.id.clone(), carry));
        let (t0, id) = (self.t0, req.log_id().to_string());
        let finish = move |(e, r, l, _ads): (Engine, PlayReport, LicenseLog, Option<AdState>)| {
            finish_engine(e, &r, &l, t0, &id, "expired");
        };
        // A YouTube play is over (`PlayEnd`) after its engine.
        let old = (engine, report, license, ads);
        match self.start_work(&req) {
            Some(start) => {
                let work = retry_work(old, finish, start);
                self.spawn_start(req, now, work);
            }
            None => {
                let msg = no_service_msg(&req);
                let work = retry_work(old, finish, move |_: &AtomicBool| -> StartResult<Started> { Err(msg) });
                self.spawn_start(req, now, work);
            }
        }
    }

    fn spawn_start(&mut self, req: PlayReq, now: Instant, work: impl FnOnce(&AtomicBool) -> StartResult<Started> + Send + 'static) {
        let wake_ctx = self.ctx.clone();
        let t0 = self.t0;
        let id = req.log_id().to_string();
        let orphan = move |st: Started| {
            drop(st.view);
            finish_engine(st.engine, &st.report, &st.license, t0, &id, "cancel");
        };
        // Before the thread exists: a Ctrl-C from now on waits for its license release.
        self.starting.store(true, Ordering::SeqCst);
        match Starter::spawn(req.clone(), now, work, orphan, Arc::new(move || wake_ctx.request_repaint())) {
            Ok(s) => self.mode = Mode::Starting(s),
            Err(m) => self.play_failed(req, &m, now),
        }
        self.sync_starting();
    }

    /// Esc (or Ctrl-C, or the window closing) while the title starts.
    fn cancel_start(&mut self, via: &str, now: Instant) {
        let s = match std::mem::replace(&mut self.mode, Mode::Browse) {
            Mode::Starting(s) => s,
            Mode::Waiting(req) => {
                self.say(now, format!("play cancel id={} via={via} (not started)", req.log_id()));
                self.loading_hide("cancel", now);
                self.sync_starting();
                return;
            }
            m => {
                self.mode = m;
                return;
            }
        };
        let req = s.req.clone();
        self.unattended = 0;
        self.say(now, format!("play cancel id={} via={via}", req.log_id()));
        // Left between 2 stages after a mid-roll break: the place where the video goes on.
        if let Some(at) = self.flow.yt_resume.take().filter(|_| via != REPLACE) {
            self.yt_set_position(&req, Some(&playreport::Snapshot { position_s: Some(at), ..Default::default() }));
        }
        self.loading_hide("cancel", now);
        if req.trailer {
            self.model.trailer_end("back");
        }
        let (arrived, thread) = s.cancel();
        if let Some(st) = arrived {
            drop(st.view);
            finish_engine(st.engine, &st.report, &st.license, self.t0, req.log_id(), "cancel");
        }
        self.pending.extend(thread);
        self.sync_starting();
    }

    fn play_failed(&mut self, req: PlayReq, msg: &str, now: Instant) {
        self.loading_hide("error", now);
        self.unattended = 0;
        if req.trailer {
            self.model.trailer_end("error");
        }
        self.say(now, format!("play error id={} ({msg})", req.log_id()));
        if self.flow.transit.is_some() {
            return self.transit_fail(msg.to_string(), now);
        }
        let text = format!("無法播放：{msg}");
        if req.id.service == ServiceId::YouTube {
            // On the error screen of the player window; the browse view stays (REQ-YT-140).
            self.pop.failed = Some(text);
            return;
        }
        self.model.after_direct(now);
        self.model.notice = Some((text, now));
    }

    /// The start has finished: open the playback screen, or show the error. `rs`: the wgpu
    /// state of the window (`eframe::Frame::wgpu_render_state`).
    fn poll_start(&mut self, rs: Option<&egui_wgpu::RenderState>, now: Instant) {
        self.poll_start_inner(rs, now);
        // Every engine of an ended start is finished or plays (its stopper set) by now.
        self.sync_starting();
    }

    fn poll_start_inner(&mut self, rs: Option<&egui_wgpu::RenderState>, now: Instant) {
        if matches!(self.mode, Mode::Waiting(_))
            && !interrupt::interrupted()
            && self.pending_done()
            && let Mode::Waiting(req) = std::mem::replace(&mut self.mode, Mode::Browse)
        {
            self.start_play(req, now);
        }
        let Mode::Starting(s) = &mut self.mode else { return };
        let Some(r) = s.poll() else { return };
        let (req, since, ms) = (s.req.clone(), s.since, (now - s.since).as_millis());
        self.mode = Mode::Browse;
        self.flow.yt_resume = None;
        match r {
            Ok(mut st) => match rs {
                Some(rs) => {
                    let stopper = st.engine.stopper();
                    if !open_after_start(|| interrupt::set_stopper(Some(stopper)), interrupt::interrupted) {
                        // Ctrl-C came while the start ended: no screen; `check_interrupt` ends.
                        drop(st.view);
                        finish_engine(st.engine, &st.report, &st.license, self.t0, req.log_id(), "Ctrl-C");
                        interrupt::set_stopper(None);
                        self.loading_hide("cancel", now);
                        return;
                    }
                    self.say(now, format!("playing id={} title={} start_ms={ms} attempt={}", req.log_id(), req.title.id, self.attempt));
                    if !req.trailer && req.title.service != ServiceId::YouTube {
                        crate::play_history::record_async(req.title.service, &req.title.id, &req.id.id);
                    }
                    // Posters are not drawn while the title plays: free them (REQ-BRW-062).
                    // Not under the player window: the browse view goes on.
                    let youtube = req.id.service == ServiceId::YouTube;
                    if !youtube {
                        self.art.free();
                    }
                    let mut player = ui::Player::new(st.view, st.cfg, rs, self.ctx.clone(), self.x11, true);
                    // The player keeps the loading screen until its first frame (REQ-UX-070).
                    if self.loading.take().is_some() {
                        player.set_loading();
                    }
                    if let Some(q) = st.quality {
                        player.set_quality_hook(q);
                    }
                    player.enable_retry(since);
                    // An ad stage: no seek, no reopen; its end starts the next stage.
                    if st.ads.as_ref().is_none_or(|a| a.cur.is_none()) {
                        match self.reopen.player_round() {
                            None => player.enable_reopen(),
                            Some(log) => player.after_reopen(log),
                        }
                    }
                    if let Some(a) = &mut st.ads {
                        a.set_player(&mut player);
                    }
                    player.set_report(st.report.clone());
                    if let Some(t) = st.tracks {
                        player.carry_tracks(t);
                    }
                    player.set_skips(st.intro, st.recap);
                    if youtube {
                        player.set_windowed();
                        // The new player set its own: this one is for the browse window.
                        set_style(&self.ctx);
                    }
                    if req.trailer {
                        player.close_at_end();
                    } else {
                        self.prefetch_postplay(&req);
                        self.prefetch_credits(&req);
                    }
                    self.mode = Mode::Playing(Box::new(Playing { player, engine: st.engine, req, report: st.report, license: st.license, audio_langs: st.audio_langs, ads: st.ads }));
                    self.transit_done(now);
                }
                None => {
                    drop(st.view);
                    finish_engine(st.engine, &st.report, &st.license, self.t0, req.log_id(), "error");
                    self.play_failed(req, "wgpu not available", now);
                }
            },
            Err(_) if std::mem::take(&mut self.reopen.starting) => {
                eprintln!("[play] reopen failed (start)");
                self.play_failed(req, engine::EXPIRED_MESSAGE, now)
            }
            Err(m) => self.play_failed(req, &m, now),
        }
    }

    /// The playback screen closed (`via` = Esc, Q, ended, a post-play way): finish the engine
    /// (the license is released), then back to the same details page. `ui::QUIT` (`Q` on the
    /// post-play screen): the program ends after the finish.
    fn end_play(&mut self, via: &str) {
        let popup = self.popup();
        let Mode::Playing(p) = std::mem::replace(&mut self.mode, Mode::Browse) else { return };
        let ad_error = p.ad_error();
        let Playing { mut player, engine, req, report, license, audio_langs, ads } = *p;
        // An ad stage that is left: its end pings (REQ-YT-082, 084).
        let in_ad = ads.as_ref().is_some_and(|a| a.cur.is_some());
        if let Some(a) = &ads {
            a.alive.store(false, Ordering::SeqCst);
            if let Some(run) = a.run.as_ref().filter(|r| in_ad && r.phase() == crate::youtube_ads::Phase::Ad) {
                if ad_error.is_some() { run.fail() } else { run.close() }
            }
        }
        // Where the play stopped, before the report ends (REQ-UX-089, local progress).
        let stopped = match &ads {
            Some(a) => a.stopped(report.last()),
            None => report.last(),
        };
        self.restore = player.take_fs_restore();
        // The episode to play next (UX-NEXT), after this engine is finished, with the audio and
        // subtitle choice of this one (REQ-PLAY-063).
        let next = player.take_next().map(|n| (n, player.carry(&audio_langs)));
        drop(player);
        // The stopper ends the play like the end of the title: name the cause (review N4).
        let via = if via == "ended" && interrupt::interrupted() { "Ctrl-C" } else { via };
        // The network error of an ad is no error of the engine, but the play failed (REQ-YT-084).
        let error = finish_engine(engine, &report, &license, self.t0, req.log_id(), via);
        // The last statistics go out and the connection closes before the pages load again.
        drop(ads);
        let ad_error = ad_error.or(error.as_deref().filter(|_| in_ad).map(ui::ad_error_text));
        let failed = error.is_some() || ad_error.is_some();
        interrupt::set_stopper(None);
        if req.trailer {
            // After the release (`play end`): the end line, then the details page as it was (no
            // progress changed, no new request). Left from the error screen: `error`.
            self.model.trailer_end(if failed { "error" } else { crate::trailer::end_reason(via) });
            for l in self.model.take_logs() {
                eprintln!("{l}");
            }
            match after_close(via) {
                AfterClose::Quit => self.ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                AfterClose::Ends => {}
                AfterClose::Back => {
                    set_style(&self.ctx);
                    self.model.trailer_back(Instant::now());
                    self.flush();
                }
            }
            return;
        }
        if let Some(svc) = self.services.get(&req.id.service) {
            svc.source.after_play(&req.id.id);
        }
        // Another video, or another place of this one, was asked for: the page has its position.
        if !failed && via != REPLACE {
            self.yt_set_position(&req, stopped.as_ref());
        }
        if req.title != req.id
            && let Some(svc) = self.services.get(&req.title.service)
        {
            svc.source.after_play(&req.title.id);
        }
        match after_close(via) {
            AfterClose::Quit => {
                eprintln!("[browse] t={:.3} quit via=Q (post-play screen)", self.secs(Instant::now()));
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            // The program ends: no new catalog request (review N2).
            AfterClose::Ends => return,
            AfterClose::Back => {}
        }
        set_style(&self.ctx);
        // After the finish (it can take a while): its own time.
        let now = Instant::now();
        if popup {
            // The browse view went on during the play: it stays as it is (REQ-YT-142 (c)).
        } else if next.is_some() {
            self.model.after_play_next(now);
        } else {
            // Back on the home: the merged "continue watching" row reads the play history again.
            self.model.replay_sort();
            if let Some(s) = stopped.filter(|_| !failed) {
                self.model.local_progress(&req, s.position_s.unwrap_or(0.0).max(0.0) as u32, s.ended);
            }
            self.model.after_play(now);
            self.page_after_play(req.id.service, now);
        }
        self.unattended = 0;
        // `Shift`+`N`, `Shift`+`P` on a YouTube video (REQ-PLAY-075, `yt_step`).
        if let Some(next) = video_step(via).filter(|_| !failed)
            && self.model.nav.yt.as_mut().is_some_and(|y| y.step_video(next))
        {
            self.yt_logs(now);
            self.yt_take_play(now);
        }
        // A YouTube video of a playlist that played to its end: the next one starts at once
        // (REQ-YT-092). No count down. Esc and errors do not go on.
        if via == "ended" && !failed && req.id.service == ServiceId::YouTube && self.model.nav.yt.as_mut().is_some_and(|y| y.autoplay_next()) {
            self.say(now, "youtube playlist autoplay");
            self.yt_logs(now);
            self.yt_take_play(now);
        }
        if let Some((n, carry)) = next {
            // `license released` is in the `play end` line above; the next start comes after it.
            self.say(now, format!("play next from id={} pick={:?} unattended={}", req.id.id, n.pick, n.unattended));
            self.say(now, format!("next carry audio={} subs={}", carry.audio.as_ref().map_or("-", |a| a.lang.as_str()), match &carry.subs {
                crate::player_next::SubPick::Off => "off",
                crate::player_next::SubPick::On { lang, .. } => lang.as_str(),
            }));
            self.transit_start(n, Some(carry), now);
        }
        // Not when the user closed the window: they saw the ad stop.
        if let Some(msg) = ad_error.filter(|_| matches!(via, "error" | "ended")) {
            self.pop.failed = Some(msg.to_string());
        }
        self.flush();
    }

    /// Read the page events of `service` again (`Source::page_events`: no request).
    fn sync_events(&mut self, service: ServiceId, now: Instant) {
        let Some(svc) = self.services.get(&service) else { return };
        let e = svc.source.page_events();
        self.events.insert(service, PageTimer { exit_player: e.exit_player, timeout_at: e.timeout_in.map(|d| now + d) });
    }

    /// Read the notifications of `service` again (`Source::notifications`: no request). Only
    /// Netflix has a bell.
    fn sync_notify(&mut self, service: ServiceId, now: Instant) {
        if service != ServiceId::Netflix {
            return;
        }
        let Some(svc) = self.services.get(&service) else { return };
        let list = svc.source.notifications();
        self.model.notify_set(list, now);
    }

    /// A timeout of a page that came while the browse view is shown: the page is read again
    /// (REQ-UX-089 (2)). While a play runs nothing happens: `page_after_play` does it.
    fn page_timers(&mut self, now: Instant) {
        if !self.browsing() {
            return;
        }
        let mut due = Vec::new();
        for (s, t) in self.events.iter_mut() {
            match t.timeout_at {
                Some(at) if at <= now => {
                    t.timeout_at = None;
                    due.push(*s);
                }
                Some(at) => self.ctx.request_repaint_after(at - now),
                None => {}
            }
        }
        for s in due {
            self.model.page_event(s, PageEvent::Timeout);
            self.flush();
        }
    }

    /// Back from a play of `service` to the browse view (REQ-UX-089): the page timed out during
    /// the play: it is read again. Else `UpdatePage` when the page has an exit-player event.
    fn page_after_play(&mut self, service: ServiceId, now: Instant) {
        let Some(t) = self.events.get_mut(&service) else { return };
        let event = if t.timeout_at.is_some_and(|at| at <= now) {
            t.timeout_at = None;
            PageEvent::Timeout
        } else if t.exit_player {
            PageEvent::ExitPlayer
        } else {
            return;
        };
        self.model.page_event(service, event);
    }

    /// The screen the browse window shows, for the window state memory. The player window has a
    /// tracker of its own (`Popup::winstate`).
    fn window_screen(&self) -> crate::window_state::Which {
        use crate::window_state::Which;
        match &self.mode {
            Mode::Browse if self.flow.transit.is_none() => Which::Browse,
            _ if self.popup() => Which::Browse,
            _ => Which::Player,
        }
    }

    /// The window state for the transition logs: fullscreen, and focus.
    fn window_state(&self) -> (bool, Option<bool>) {
        self.ctx.input(|i| (i.viewport().fullscreen.unwrap_or(false), i.viewport().focused))
    }

    /// The player closed with a next episode (`end_play`): the transition screen instead of the
    /// details page, then the play request of the pick (REQ-UX-035).
    fn transit_start(&mut self, n: crate::player_next::NextPlay, carry: Option<crate::player_next::Carry>, now: Instant) {
        let (fs, focused) = self.window_state();
        let label = self.model.next_label(n.pick);
        self.say(now, format!("next transition start pick={:?} label={label} fullscreen={fs} focused={} epoch={:.3}", n.pick, focus_text(focused), ui::epoch()));
        self.loading_show("next", now);
        self.flow.transit = Some(Transit { since: now, label, pick: n.pick, unattended: n.unattended, picked: n.picked, carry, req: None, failed: None, hi: 0, frames: 0, draws: self.flow.draws });
        self.model.play_next(n.pick, n.unattended, now);
        if self.model.play.is_none() && self.model.play_first.is_none() {
            self.transit_fail("找不到下一集。".into(), now);
        }
    }

    /// The start of the next episode failed (or its season did not load): the error screen.
    fn transit_fail(&mut self, msg: String, now: Instant) {
        let Some(t) = self.flow.transit.as_mut() else { return };
        let ms = (now - t.since).as_millis();
        t.failed = Some(msg.clone());
        t.hi = 0;
        self.loading_hide("error", now);
        self.say(now, format!("next transition failed ms={ms} ({msg}); retry or back"));
    }

    /// The next player is open: the transition ends.
    fn transit_done(&mut self, now: Instant) {
        let Some(t) = self.flow.transit.take() else { return };
        let (fs, focused) = self.window_state();
        let (d, l) = (self.flow.draws.0 - t.draws.0, self.flow.draws.1 - t.draws.1);
        let id = t.req.as_ref().map_or("-", |r| r.id.id.as_str()).to_string();
        self.say(now, format!("next transition end id={id} label={} ms={} frames={} details_draws={d} list_draws={l} fullscreen={fs} focused={}", t.label, (now - t.since).as_millis(), t.frames, focus_text(focused)));
    }

    /// Retry after a failed start or season load.
    fn transit_retry(&mut self, via: &str, now: Instant) {
        let Some(t) = self.flow.transit.as_mut().filter(|t| t.failed.is_some()) else { return };
        t.failed = None;
        let (req, pick, unattended) = (t.req.clone(), t.pick, t.unattended);
        self.loading_show("next", now);
        self.say(now, format!("next transition retry via={via} pick={pick:?} epoch={:.3}", ui::epoch()));
        match req {
            Some(req) if matches!(self.mode, Mode::Browse) => {
                self.unattended = unattended;
                self.start_play(req, now);
            }
            Some(_) => {}
            // The season did not load: load it again, then play its first episode.
            None => match self.model.details.as_ref().map(|d| d.season) {
                Some(s) if pick == crate::player_next::NextPick::NextSeason => self.model.play_season_first(s, unattended, now),
                _ => self.model.play_next(pick, unattended, now),
            },
        }
        if self.flow.transit.as_ref().is_some_and(|t| t.failed.is_none()) && matches!(self.mode, Mode::Browse) && self.model.play.is_none() && self.model.play_first.is_none() {
            self.transit_fail("找不到下一集。".into(), now);
        }
    }

    /// Leave the transition (`Esc`, "返回"): cancel the start, leave fullscreen, back on the
    /// details page.
    fn transit_back(&mut self, via: &str, now: Instant) {
        if self.flow.transit.is_none() {
            return;
        }
        self.cancel_start(via, now);
        self.loading_hide("cancel", now);
        self.model.play = None;
        self.model.play_first = None;
        self.unattended = 0;
        if let Some(t) = self.flow.transit.take() {
            self.say(now, format!("next transition back via={via} ms={} frames={}", (now - t.since).as_millis(), t.frames));
        }
        if self.window_state().0 {
            self.say(now, format!("fullscreen off via={via} (back from the transition)"));
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
        self.model.after_play(now);
    }

    /// Keys of the transition: `Esc` back; on the error screen also arrows and `Enter`.
    fn transit_input(&mut self, now: Instant) {
        let Some(t) = self.flow.transit.as_ref() else { return };
        let failed = t.failed.is_some();
        let take = |k: Key| self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let (esc, enter, left, right) = (take(Key::Escape), take(Key::Enter), take(Key::ArrowLeft) | take(Key::ArrowUp), take(Key::ArrowRight) | take(Key::ArrowDown));
        if esc {
            return self.transit_back("Esc", now);
        }
        if !failed {
            return;
        }
        if let Some(t) = self.flow.transit.as_mut() {
            if left {
                t.hi = 0;
            }
            if right {
                t.hi = 1;
            }
        }
        if enter {
            match self.flow.transit.as_ref().map_or(0, |t| t.hi) {
                0 => self.transit_retry("Enter", now),
                _ => self.transit_back("Enter", now),
            }
        }
    }

    /// One frame of the transition screen: the loading screen (REQ-UX-070), and after a failure
    /// opaque black with the next episode's name, the error, "重試" and "返回". Logs the page
    /// draws since its start.
    fn transit_frame(&mut self, ui: &mut egui::Ui, full: Rect, now: Instant) {
        let Some(t) = self.flow.transit.as_mut() else { return };
        t.frames += 1;
        let (d, l) = (self.flow.draws.0 - t.draws.0, self.flow.draws.1 - t.draws.1);
        let line = format!("next transition frame={} details_draws={d} list_draws={l}{}", t.frames, if t.failed.is_some() { " (error shown)" } else { "" });
        let (label, failed, hi) = (t.label.clone(), t.failed.clone(), t.hi);
        self.model.log(now, line);
        let Some(msg) = failed else {
            ui::paint_loading(ui, full, true);
            return;
        };
        let p = ui.painter();
        p.rect_filled(full, 0.0, Color32::BLACK);
        let c = full.center();
        p.text(c - Vec2::new(0.0, 40.0), Align2::CENTER_CENTER, &label, FontId::proportional(FONT_TRANSIT_TITLE), Color32::WHITE);
        let g = p.layout(format!("無法播放：{msg}"), FontId::proportional(FONT_TRANSIT_ERROR), Color32::WHITE, full.width() * 0.7);
        p.galley(Pos2::new(c.x - g.size().x / 2.0, c.y), g, Color32::WHITE);
        let (w, h) = (TRANSIT_BUTTON_W, TRANSIT_BUTTON_H);
        let y = c.y + 56.0;
        let mut act = None;
        for (i, (text, x)) in [("重試", c.x - 8.0 - w), ("返回", c.x + 8.0)].into_iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h));
            let resp = ui.interact(r, egui::Id::unique(("next-transit", i)), Sense::click());
            let p = ui.painter();
            p.rect_filled(r, RADIUS_TRANSIT_BUTTON, if resp.hovered() { TRANSIT_BUTTON_HOVER } else { TRANSIT_BUTTON });
            if i == hi {
                p.rect_stroke(r, RADIUS_TRANSIT_BUTTON, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
            }
            p.text(r.center(), Align2::CENTER_CENTER, text, FontId::proportional(FONT_TRANSIT_BUTTON), Color32::WHITE);
            if resp.clicked() {
                act = Some(i);
            }
        }
        ui.painter().text(Pos2::new(c.x, y + h + 24.0), Align2::CENTER_CENTER, "←→ 選擇　Enter 確定　Esc 返回", FontId::proportional(FONT_TRANSIT_HINT), DIM);
        match act {
            Some(0) => self.transit_retry("click", now),
            Some(_) => self.transit_back("click", now),
            None => {}
        }
    }

    /// After Ctrl-C: finish a playing engine (the license is released), or cancel a start and
    /// join it, then close the window (the command exits with 130). Runs from `logic`, so also
    /// while the window is hidden (minimized, covered): then eframe calls no `ui`, and the
    /// player never reports its end (DEF-BROWSE-SIGTERM, DEF-PLAY-SIGTERM-HIDDEN). `logic`
    /// comes first in each pass: the play ends here, not through `PlayerState::Closed`.
    fn check_interrupt(&mut self, now: Instant) {
        if !interrupt::interrupted() || self.closing {
            return;
        }
        // The handler has stopped the engine (its stopper); `end_play` finishes it. Only when
        // playing: `end_play` puts any other mode (a start) away unseen.
        if self.popup() {
            self.popup_close("Ctrl-C", now);
            self.popup_sync(now);
        }
        if matches!(self.mode, Mode::Playing(_)) {
            self.end_play("Ctrl-C");
        }
        self.end_external("Ctrl-C", now);
        self.cancel_start("Ctrl-C", now);
        self.join_pending();
        // After the release: its own time.
        self.say(Instant::now(), "interrupted; closing");
        self.closing = true;
        self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        // The close takes effect in the next pass: a hidden window gets one only on request.
        self.ctx.request_repaint();
    }

    /// Profile replies in, profile requests out; homes to load or reload (P2).
    fn sync_profiles(&mut self, now: Instant) {
        for r in self.profile_worker.poll() {
            // A switch rewrites the login data file: it is not a replacement by another program.
            if let profile::Reply::Switched { service, .. } = &r {
                self.login_watch.rebase(*service);
            }
            self.profiles.reply(r);
        }
        // The login was replaced (re-login done, or another program wrote the file): list the
        // profiles again and switch back to the remembered one before the home loads again.
        if self.model.take_card_close() {
            self.close_card("relogin", now);
        }
        self.model.card_open = self.hover.as_ref().filter(|h| h.open.is_some()).map(|h| key(h.service, &h.item.id));
        let mut again = self.model.take_reprofile();
        for s in self.login_watch.poll() {
            // The re-login screen has its own check (`relogin_screen`).
            if self.model.relogin.as_ref().is_some_and(|r| r.service == s) {
                self.login_watch.rebase(s);
            } else if !again.contains(&s) {
                self.model.log(now, format!("login file replaced service={}", s.name()));
                again.push(s);
            }
        }
        for s in again {
            self.login_watch.rebase(s);
            if self.profiles.recheck(s) {
                self.model.profile_wait(s);
            }
        }
        self.profiles.tick(now);
        for r in self.profiles.reqs.drain(..) {
            self.profile_worker.run(r);
        }
        for s in std::mem::take(&mut self.profiles.ready) {
            self.model.profile_settled(s);
            self.model.load_service(s, now);
        }
        for s in std::mem::take(&mut self.profiles.changed) {
            self.model.profile_settled(s);
            self.model.profile_changed(s, now);
        }
        for l in std::mem::take(&mut self.profiles.logs) {
            self.model.log(now, l);
        }
    }

    /// A service removed or added back (M6): the page, the waiting requests and the profile
    /// state follow. An added service loads after its profile is set (`sync_profiles`).
    fn apply_change(&mut self, c: Option<Change>, now: Instant) {
        match c {
            Some(Change::Removed(s)) => {
                self.model.remove_service(s, now);
                self.loader.drop_service(s);
                self.profiles.remove(s);
                // The login file check of its re-login screen stops (the thread ends on drop).
                if self.watch.as_ref().is_some_and(|w| w.service == s) {
                    self.watch = None;
                    self.model.log(now, format!("relogin watch stopped service={}", s.name()));
                }
            }
            Some(Change::Added(s)) => {
                self.model.add_service(s, now);
                self.profiles.add(s);
            }
            None => {}
        }
        for l in std::mem::take(&mut self.set.logs) {
            self.model.log(now, l);
        }
        self.sync_profiles(now);
    }

    /// The service of the focused home row, else the first section: the service that `Delete`
    /// removes.
    fn remove_target(&self) -> Option<ServiceId> {
        let focused = self.model.home.rows.get(self.model.home.focus).map(|r| r.service_at(r.col));
        focused.or_else(|| self.model.home.sections.first().map(|s| s.service))
    }

    /// Open the confirm screen of `service` or the add screen (home page only).
    fn open_set(&mut self, remove: Option<ServiceId>, now: Instant) {
        if self.model.page() != PageKind::Home || !self.browsing() || self.profiles.menu.is_some() {
            return;
        }
        self.model.menu_close("dialog", now);
        match remove {
            Some(s) => self.set.open_remove(s),
            None => self.set.open_add(),
        };
        self.apply_change(None, now);
    }

    /// Open the settings screen (from the profile menu, UX-MERGED-MODE).
    fn open_settings(&mut self) {
        if self.settings_ui.is_none() {
            let mut sc = bset::Screen::open(self.model.view_mode, &self.model.home_services());
            // Windows only (REQ-XPL-037): the 檢查新版 row.
            sc.update_on = self.upd.active().then(|| self.upd.enabled());
            self.settings_ui = Some(sc);
        }
    }

    /// Apply a choice or a close of the settings screen: the display changes at once, the file is
    /// written, a failed write only prints a warning (REQ-MSV-070).
    fn settings_act(&mut self, a: Option<bset::Action>) {
        match a {
            Some(bset::Action::Close) => self.settings_ui = None,
            Some(bset::Action::Choose(m)) => {
                self.settings_ui = None;
                self.model.set_view_mode(m);
                eprintln!("{}", bset::log_line(m, "switch"));
                if let Err(w) = bset::save(&crate::settings::file(), m) {
                    eprintln!("{w}");
                }
            }
            Some(bset::Action::ToggleUpdate) => {
                let on = !self.upd.enabled();
                if self.upd.set_enabled(on) {
                    eprintln!("[update] switch on={on}");
                    if let Some(sc) = self.settings_ui.as_mut() {
                        sc.update_on = Some(on);
                    }
                } else {
                    eprintln!("[update] switch not saved: settings.json cannot be written");
                }
            }
            Some(bset::Action::OpenAccounts) => {
                self.settings_ui = None;
                self.open_accounts();
            }
            None => {}
        }
    }

    /// The rows of the account hub, read from the files of the services now.
    fn account_rows(&self) -> Vec<acct::Row> {
        acct::rows(&acct::Dirs::current(), |s| self.model.expired_section(s))
    }

    /// Open the account hub (UX-ACCOUNT-HUB, REQ-MSV-086).
    fn open_accounts(&mut self) {
        self.accounts_ui = Some(acct::Hub::open(self.account_rows(), acct::now(), acct::local_offset()));
    }

    /// What the account hub asked for: back to the settings, the login of a service (its re-login
    /// screen), or a logout on its own thread (it may wait up to 5 s for the browser to close).
    fn accounts_act(&mut self, a: Option<acct::Action>, now: Instant) {
        match a {
            Some(acct::Action::Back) => {
                self.accounts_ui = None;
                self.open_settings();
            }
            Some(acct::Action::Login(s)) => {
                self.accounts_ui = None;
                eprintln!("[accounts] login service={}", s.name());
                self.model.open_relogin(s, None, now);
            }
            Some(acct::Action::Logout(s)) => {
                eprintln!("[accounts] logout start service={}", s.name());
                let (tx, rx) = std::sync::mpsc::channel();
                let ctx = self.ctx.clone();
                // After the files are gone the service drops the login it holds in memory
                // (Netflix, Disney+). YouTube reads its cookie file for each request.
                let reload = self.auth.get(&s).map(|a| a.reload.clone());
                std::thread::spawn(move || {
                    let r = acct::logout(&acct::Dirs::current(), s, &acct::close_own_browser, acct::LOGOUT_WAIT, &|| {
                        if let Some(f) = &reload {
                            f();
                        }
                    });
                    let _ = tx.send(r);
                    ctx.request_repaint();
                });
                self.logout_rx = Some((s, rx));
            }
            None => {}
        }
    }

    /// The end of a logout: the rows are read again, a failure shows its reason.
    fn accounts_poll(&mut self) {
        let Some((s, rx)) = self.logout_rx.as_ref() else { return };
        let Ok(r) = rx.try_recv() else { return };
        let s = *s;
        self.logout_rx = None;
        eprintln!("[accounts] logout end service={} ok={}", s.name(), r.is_ok());
        let rows = self.account_rows();
        if let Some(h) = self.accounts_ui.as_mut() {
            h.done(s, r, rows);
        }
    }

    /// Keys of the account hub.
    fn accounts_input(&mut self, now: Instant) {
        let keys = [(Key::ArrowUp, acct::Key::Up), (Key::ArrowDown, acct::Key::Down), (Key::ArrowLeft, acct::Key::Left), (Key::ArrowRight, acct::Key::Right), (Key::Enter, acct::Key::Enter), (Key::Escape, acct::Key::Esc)];
        let hit: Vec<acct::Key> = keys.iter().filter(|(k, _)| self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, *k))).map(|(_, s)| *s).collect();
        for k in hit {
            let a = self.accounts_ui.as_mut().and_then(|h| h.key(k));
            self.accounts_act(a, now);
        }
        if self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Q)) {
            eprintln!("[browse] quit via=Q");
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Keys of the settings screen.
    fn settings_input(&mut self) {
        let keys = [(Key::ArrowLeft, bset::Key::Left), (Key::ArrowRight, bset::Key::Right), (Key::Enter, bset::Key::Enter), (Key::Escape, bset::Key::Esc), (Key::U, bset::Key::Update), (Key::A, bset::Key::Accounts)];
        let hit: Vec<bset::Key> = keys.iter().filter(|(k, _)| self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, *k))).map(|(_, s)| *s).collect();
        for k in hit {
            let a = self.settings_ui.as_mut().and_then(|s| s.key(k));
            self.settings_act(a);
        }
        if self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Q)) {
            eprintln!("[browse] quit via=Q");
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Keys of the remove and add screens.
    fn set_input(&mut self, now: Instant) {
        let keys = [(Key::ArrowUp, SetKey::Up), (Key::ArrowDown, SetKey::Down), (Key::Enter, SetKey::Enter), (Key::Escape, SetKey::Esc)];
        let hit: Vec<SetKey> = keys.iter().filter(|(k, _)| self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, *k))).map(|(_, s)| *s).collect();
        for k in hit {
            let c = self.set.key(k);
            self.apply_change(c, now);
        }
        if self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Q)) {
            eprintln!("[browse] quit via=Q");
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// The service whose profile menu the top bar and the `P` key open: the service of the
    /// focused home row when it has profiles, else the first service with profiles.
    fn profile_target(&self) -> Option<ServiceId> {
        self.model.profile_target(|s| self.profiles.supported(s))
    }

    /// Open the switch menu of `service` (home page only: the other pages hold data of the
    /// current profile).
    fn open_profiles(&mut self, service: Option<ServiceId>) {
        if self.model.page() == PageKind::Home
            && self.browsing()
            && let Some(s) = service
        {
            self.model.menu_close("dialog", Instant::now());
            self.profiles.open_switch(s);
        }
    }

    fn flush(&mut self) {
        // Play starts or runs: the waiting row jobs are not needed (TD-LOADER-STALE).
        self.model.away = !self.browsing();
        self.model.submit_jobs(&mut self.loader, Instant::now());
        for l in self.model.take_logs() {
            eprintln!("{l}");
        }
    }

    /// `NFVIEW_UI_SCRIPT` actions that are due (syntax at `parse_script`). Key and text actions
    /// become input events, so they go the same way as real input.
    fn run_script(&mut self, now: Instant) {
        while self.script.front().is_some_and(|(at, _)| now - self.t0 >= *at) {
            let (_, a) = self.script.pop_front().unwrap();
            let (verb, arg) = a.split_once('=').unwrap_or((a.as_str(), ""));
            // Text is not printed (a search term may be personal data).
            // Keys in the PIN box are not printed either (REQ-PRF-016).
            let shown = if verb == "text" {
                format!("text len={}", arg.chars().count())
            } else if verb == "key" && self.profiles.pin_open() {
                "key (PIN box)".to_string()
            } else {
                a.clone()
            };
            eprintln!("[browse] t={:.3} script {shown}", self.secs(now));
            match verb {
                "key" => match key_arg(arg) {
                    Some((key, modifiers)) => {
                        let ev = Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
                        if self.pop.script { self.pop.inject.push_back(vec![ev]) } else { self.ctx.input_mut(|i| i.events.push(ev)) }
                    }
                    None => eprintln!("[browse] script: unknown key {arg}"),
                },
                "text" => {
                    let ev = Event::Text(arg.to_string());
                    if self.pop.script { self.pop.inject.push_back(vec![ev]) } else { self.ctx.input_mut(|i| i.events.push(ev)) }
                }
                "click" => match arg.split_once(',').and_then(|(r, c)| Some((r.trim().parse().ok()?, c.trim().parse().ok()?))) {
                    Some((r, c)) => self.model.click_home(r, c, now),
                    None => eprintln!("[browse] script: bad click {arg}"),
                },
                "wheel" | "hwheel" => match wheel_arg(arg) {
                    // One `Line` event per notch, one frame each, through the normal input.
                    Some(n) => {
                        let d = if n < 0 { -1.0 } else { 1.0 };
                        let delta = if verb == "hwheel" { Vec2::new(d, 0.0) } else { Vec2::new(0.0, d) };
                        let ev = Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::NONE };
                        self.script_queue().extend((0..n.unsigned_abs()).map(|_| vec![ev.clone()]));
                        self.ctx.request_repaint();
                    }
                    None => eprintln!("[browse] script: bad wheel {arg}"),
                },
                "hover" => match tap_arg(arg) {
                    Some(pos) => {
                        self.script_queue().push_back(vec![Event::PointerMoved(pos)]);
                        self.ctx.request_repaint();
                    }
                    None => eprintln!("[browse] script: bad hover {arg}"),
                },
                "tap" | "rtap" => match tap_arg(arg) {
                    Some(pos) => {
                        let button = if verb == "rtap" { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
                        self.script_queue().extend(click_events(pos, button));
                        // The events go in at the next frame (`raw_input_hook`): make one now.
                        self.ctx.request_repaint();
                    }
                    None => eprintln!("[browse] script: bad {verb} {arg}"),
                },
                // The window loses or gets the keyboard focus (UX-CONTEXT-MENU-BROWSE: `reason=focus`).
                "window-focus" => match arg {
                    "on" | "off" => {
                        self.script_queue().push_back(vec![Event::WindowFocused(arg == "on")]);
                        self.ctx.request_repaint();
                    }
                    _ => eprintln!("[browse] script: bad window-focus {arg}"),
                },
                // Drag and touchpad input (UX-FLICK-SCROLL): one group per frame; moves due in
                // the same frame go into one group (the last position counts).
                "press" | "release" => match tap_arg(arg) {
                    Some(pos) => {
                        let pressed = verb == "press";
                        let button = Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                        if pressed {
                            self.script_queue().push_back(vec![Event::PointerMoved(pos)]);
                        }
                        self.script_queue().push_back(vec![button]);
                        self.ctx.request_repaint();
                    }
                    None => eprintln!("[browse] script: bad {verb} {arg}"),
                },
                "move" => match tap_arg(arg) {
                    Some(pos) => self.inject_merged(Event::PointerMoved(pos)),
                    None => eprintln!("[browse] script: bad move {arg}"),
                },
                "pan" => match pan_arg(arg) {
                    Some((phase, delta)) => {
                        let ev = Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, phase, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::NONE };
                        if phase == egui::TouchPhase::Move {
                            self.inject_merged(ev);
                        } else {
                            self.script_queue().push_back(vec![ev]);
                            self.ctx.request_repaint();
                        }
                    }
                    None => eprintln!("[browse] script: bad pan {arg}"),
                },
                // The browse window full screen or back (REQ-UX-069 (9): the same drag rules).
                "fullscreen" => match arg {
                    "on" | "off" => self.ctx.send_viewport_cmd_to(self.script_window(), egui::ViewportCommand::Fullscreen(arg == "on")),
                    _ => eprintln!("[browse] script: bad fullscreen {arg}"),
                },
                "size" => match tap_arg(arg).filter(|p| p.x >= 200.0 && p.y >= 200.0) {
                    // The window's least width (`with_min_inner_size`): the compositor keeps a user
                    // resize to it, but not a resize the program asks for, so clamp here too.
                    Some(p) => {
                        let w = p.x.max(home::bar_min_width());
                        if w > p.x {
                            eprintln!("[browse] script: size width {} below the least width, {w}", p.x);
                        }
                        self.ctx.send_viewport_cmd_to(self.script_window(), egui::ViewportCommand::InnerSize(Vec2::new(w, p.y)));
                    }
                    None => eprintln!("[browse] script: bad size {arg}"),
                },
                "retry" => self.model.retry("script", now),
                // Test actions of the next-episode transition (REQ-UX-035).
                "start-fail" => self.flow.fail_starts += 1,
                "start-delay" => match arg.trim().parse::<f64>().ok().and_then(|v| Duration::try_from_secs_f64(v).ok()) {
                    Some(d) => self.flow.delay_start = Some(d),
                    None => eprintln!("[browse] script: bad start-delay {arg}"),
                },
                "shot" if self.pop.script => self.pop.shot = Some(arg.to_string()),
                "shot" => self.screenshot(arg),
                "window" => match arg {
                    "player" | "browse" => self.pop.script = arg == "player" && self.pop.window.is_some(),
                    _ => eprintln!("[browse] script: bad window {arg}"),
                },
                "close" => self.ctx.send_viewport_cmd_to(self.script_window(), egui::ViewportCommand::Close),
                // DEF-BROWSE-SIGTERM: a hidden window gets no `ui` call, so the script cannot
                // act at the signal time itself: a thread sends SIGTERM to this process later.
                "minimize" => self.ctx.send_viewport_cmd_to(self.script_window(), egui::ViewportCommand::Minimized(true)),
                #[cfg(unix)]
                "term" => match arg.trim().parse::<f64>().ok().and_then(|v| Duration::try_from_secs_f64(v).ok()) {
                    Some(d) => {
                        let t0 = self.t0;
                        std::thread::spawn(move || {
                            std::thread::sleep(d);
                            log_at(t0, "script: SIGTERM sent");
                            // SAFETY: kill(2) on this process; the handler (`interrupt::install`) takes it.
                            unsafe { libc::kill(libc::getpid(), libc::SIGTERM) };
                        });
                    }
                    None => eprintln!("[browse] script: bad term {arg}"),
                },
                // Windows: Ctrl-C comes as a console event, not as SIGTERM.
                #[cfg(not(unix))]
                "term" => eprintln!("[browse] script: term not supported"),
                _ => eprintln!("[browse] script: unknown action {a}"),
            }
        }
    }

    /// Inject `ev` (a pointer move or a touchpad move) at the next frame: into the last waiting
    /// group when that has only the same kind of event, so the moves do not lag behind.
    fn inject_merged(&mut self, ev: Event) {
        let kind = |e: &Event| match e {
            Event::PointerMoved(_) => 1,
            Event::MouseWheel { phase: egui::TouchPhase::Move, unit: egui::MouseWheelUnit::Point, .. } => 2,
            _ => 0,
        };
        let k = kind(&ev);
        let queue = self.script_queue();
        match queue.back_mut() {
            Some(g) if k != 0 && !g.is_empty() && g.iter().all(|e| kind(e) == k) => g.push(ev),
            _ => queue.push_back(vec![ev]),
        }
        self.ctx.request_repaint();
    }

    /// Program-internal screenshot of the next frame to a PNG file (no desktop capture).
    /// While a title plays, only of public test content (`--fake`): a Netflix frame is refused
    /// (`ui::shot`).
    fn screenshot(&self, path: &str) {
        let allowed = match &self.mode {
            Mode::Playing(p) => p.player.test_content(),
            _ => true,
        };
        ui::shot(&self.ctx, path, allowed, "browse", self.t0);
    }

    /// The input of this frame. Smooth scrolling (UX-SMOOTH-SCROLL): targets changed before
    /// (data, script clicks) jump; the ones the input changes move in `STEP`.
    fn scrolled_input(&mut self, now: Instant) {
        // The YouTube pages take the keys and the wheel (they have no rows, no details page).
        if self.yt_front() {
            self.yt_input(now);
            return;
        }
        self.scroll.sync(&self.model.scroll_targets(), None, now);
        // The loading screen takes no drag (REQ-UX-070).
        if !self.starting_screen() {
            self.flick_input(now);
        }
        if self.flow.transit.is_some() {
            // The transition takes the keys; the page takes none (REQ-UX-035).
            self.transit_input(now);
        } else {
            let field_focused = self.model.page() == PageKind::Search && self.model.search.focus.is_none() && self.model.search.filter_focus.is_none();
            self.input(now, field_focused);
        }
        self.scroll.sync(&self.model.scroll_targets(), Some(crate::theme::scroll::STEP), now);
    }

    /// Drag and fling (UX-FLICK-SCROLL, REQ-UX-069, `docs/design/UX-FLICK-SCROLL.md`): the
    /// presses, moves and releases of the primary button, and the touchpad sequences (wheel
    /// events from `Start` to `End`). Those wheel events are taken out of the input, so the
    /// wheel code (`input`) does not see them. A press, a wheel event or a key stops a fling.
    /// Not on the playback screen (`ui` returns before this) and not under a menu or dialog.
    fn flick_input(&mut self, now: Instant) {
        use crate::browse_scroll::{Gesture, Src};
        use egui::TouchPhase;
        self.flick.no_click = false;
        let page = self.model.page();
        let ok = self.browsing()
            && self.flow.transit.is_none()
            && self.profiles.menu.is_none()
            && self.set.dialog.is_none()
            && self.settings_ui.is_none()
            && self.accounts_ui.is_none()
            && self.model.relogin.is_none()
            && self.model.nav.menu.is_none()
            && !self.ctxmenu.is_open()
            && page != PageKind::Search;
        if !ok {
            self.drop_gesture(now);
            self.flick.stopped = false;
            return;
        }
        // The touchpad fingers left without `End` (lead decision 115).
        if let Some(g) = self.flick.g.as_ref().filter(|g| g.pad) {
            let due = g.last + crate::theme::flick::PAN_TIMEOUT;
            if now >= due {
                let last = g.last;
                self.release(Src::Timeout, last, now);
            } else {
                self.ctx.request_repaint_after(due - now);
            }
        }
        let (home, details) = (page == PageKind::Home && !self.model.home.sections.is_empty(), page == PageKind::Details);
        let hover = self.ctx.input(|i| i.pointer.latest_pos());
        let pad_ok = hover.is_some_and(|p| self.flick.under(p, home, details).any());
        let pad_on = self.flick.g.as_ref().is_some_and(|g| g.pad);
        let line_px = self.ctx.options(|o| o.input_options.line_scroll_speed);
        let page_px = self.model.home.view_h;
        // The events of this frame in order; the touchpad's are taken out.
        let (events, stop) = self.ctx.input_mut(|i| {
            let (mut out, mut stop, mut pad) = (Vec::new(), None, pad_on);
            i.events.retain(|e| match e {
                Event::PointerButton { button: egui::PointerButton::Primary, .. } | Event::PointerMoved(_) => {
                    out.push(e.clone());
                    true
                }
                Event::MouseWheel { phase: TouchPhase::Start, .. } if pad_ok => {
                    pad = true;
                    out.push(e.clone());
                    false
                }
                Event::MouseWheel { phase, .. } if pad => {
                    if matches!(phase, TouchPhase::End | TouchPhase::Cancel) {
                        pad = false;
                    }
                    out.push(e.clone());
                    false
                }
                // The vertical wheel goes on from a fling of the page or the episode list
                // (lead decision 130 補充): it stops the row flings only.
                Event::MouseWheel { delta, modifiers, .. } if !modifiers.shift && delta.y.abs() >= delta.x.abs() => {
                    stop = stop.or(Some(true));
                    true
                }
                // The page keys add to the movement of the page too (REQ-PLAY-079).
                e if page == PageKind::Home && PageKey::pressed(e) => {
                    stop = stop.or(Some(true));
                    true
                }
                Event::MouseWheel { .. } | Event::Key { pressed: true, .. } => {
                    stop = Some(false);
                    true
                }
                _ => true,
            });
            (out, stop)
        });
        if let Some(rows) = stop {
            self.stop_flings(rows, now);
        }
        for e in events {
            match e {
                Event::PointerButton { pos, pressed: true, .. } => {
                    // A press on a wheel fling stops it and still clicks (DEF-FLING-CLICK); on a
                    // fling of a drag or the touchpad it only stops (REQ-UX-069).
                    self.flick.stopped = self.stop_flings(false, now) == Some(crate::browse_scroll::Origin::Drag);
                    self.drop_gesture(now);
                    let u = self.flick.under(pos, home, details);
                    self.flick.g = u.any().then(|| Gesture::press(pos.to_vec2(), u, now));
                }
                Event::PointerMoved(pos) => {
                    if let Some(g) = self.flick.g.as_mut().filter(|g| !g.pad) {
                        let d = g.to(pos.to_vec2(), now);
                        self.drag_move(d, now);
                    }
                }
                Event::PointerButton { pressed: false, .. } => {
                    if self.flick.g.as_ref().is_some_and(|g| !g.pad) {
                        self.release(Src::Drag, now, now);
                    }
                    // Dragged, or the press only stopped a fling: no click (REQ-UX-069).
                    self.flick.no_click |= self.flick.stopped;
                    self.flick.stopped = false;
                }
                Event::MouseWheel { phase: TouchPhase::Start, .. } => {
                    self.stop_flings(false, now);
                    self.drop_gesture(now);
                    let u = hover.map_or_else(Default::default, |p| self.flick.under(p, home, details));
                    self.flick.g = Some(Gesture::pan(u, now));
                }
                Event::MouseWheel { phase: TouchPhase::Move, unit, delta, .. } => {
                    let f = match unit {
                        egui::MouseWheelUnit::Point => 1.0,
                        egui::MouseWheelUnit::Line => line_px,
                        egui::MouseWheelUnit::Page => page_px,
                    };
                    if let Some(g) = self.flick.g.as_mut().filter(|g| g.pad) {
                        let cur = g.cur() + delta * f;
                        let d = g.to(cur, now);
                        if self.layout_log {
                            eprintln!("[ui] pan dx={:.1} dy={:.1} t={:.3}", delta.x * f, delta.y * f, self.secs(now));
                        }
                        self.drag_move(d, now);
                    }
                }
                Event::MouseWheel { .. } if self.flick.g.as_ref().is_some_and(|g| g.pad) => self.release(Src::Ended, now, now),
                _ => {}
            }
        }
    }

    /// End a gesture without a release (another press, a dialog): a row or the episode list
    /// held between two cards aligns.
    fn drop_gesture(&mut self, now: Instant) {
        if let Some(Some(s)) = self.flick.g.take().and_then(|g| g.on)
            && let Some(a) = self.flick_anim(s)
        {
            a.snap(crate::theme::scroll::STEP, now);
        }
    }

    /// The units of `s` in points: a row's card column, an episode line.
    fn flick_unit(&self, s: crate::browse_scroll::Scroller) -> f32 {
        use crate::browse_scroll::Scroller;
        match s {
            Scroller::Page => 1.0,
            Scroller::Row(_) => self.flick.step.max(1.0),
            Scroller::Ep => crate::theme::detail::EP_H,
        }
    }

    /// The animation of `s`.
    fn flick_anim(&mut self, s: crate::browse_scroll::Scroller) -> Option<&mut crate::browse_scroll::ScrollAnim> {
        use crate::browse_scroll::Scroller;
        match s {
            Scroller::Page => Some(&mut self.scroll.page),
            Scroller::Row(ri) => self.scroll.rows.get_mut(ri),
            Scroller::Ep => Some(&mut self.scroll.ep),
        }
    }

    /// The gesture moved; `decided`: the drag started in this move (`Gesture::to`). The
    /// scroller follows the pointer: no animation (`ScrollAnim::jump`, `hold`).
    fn drag_move(&mut self, decided: Option<Option<crate::browse_scroll::Scroller>>, now: Instant) {
        use crate::browse_scroll::Scroller;
        if let Some(d) = decided {
            let start = d.and_then(|s| self.flick_anim(s).map(|a| a.pos(now)));
            if let Some(g) = self.flick.g.as_mut() {
                g.start = start.unwrap_or(0.0);
            }
            if self.layout_log {
                let what = match d {
                    Some(Scroller::Page) => "page".to_string(),
                    Some(Scroller::Row(ri)) => format!("row={ri}"),
                    Some(Scroller::Ep) => "details".to_string(),
                    None => "none".to_string(),
                };
                eprintln!("[ui] drag {what} t={:.3}", self.secs(now));
            }
            // No card while it drags (REQ-UX-004).
            self.close_card("drag", now);
        }
        let Some((Some(Some(s)), start, off)) = self.flick.g.as_ref().map(|g| (g.on, g.start, g.offset())) else { return };
        let x = start + off / self.flick_unit(s);
        self.scroll_at(s, x, now);
    }

    /// `s` at `x` (its units), kept in range by the model; the animation holds there.
    fn scroll_at(&mut self, s: crate::browse_scroll::Scroller, x: f32, now: Instant) {
        use crate::browse_scroll::Scroller;
        match s {
            Scroller::Page => {
                let y = self.model.drag_page(x, now);
                self.scroll.page.jump(y);
            }
            Scroller::Row(ri) => {
                let c = self.model.drag_row(ri, x, now);
                let left = self.model.home.rows.get(ri).map_or(0.0, |r| r.left as f32);
                if let Some(a) = self.scroll.rows.get_mut(ri) {
                    a.hold(c, left);
                }
            }
            Scroller::Ep => {
                let e = self.model.drag_ep(x, now);
                let top = self.model.details.as_ref().map_or(0.0, |d| d.ep_top as f32);
                self.scroll.ep.hold(e, top);
            }
        }
    }

    /// The gesture ended (`src`), its speed taken up to `end`. Fast enough: a fling, slowing
    /// down to a stop in `FLING` at most, at an end of the page or row sooner. A row or the
    /// episode list goes straight to the card nearest to the fling's natural end, in one move
    /// (lead decision 135, `docs/design/UX-FLICK-SCROLL.md` section 3.3); a card behind the
    /// release aligns in `STEP`. Else it stays (a row aligns).
    fn release(&mut self, src: crate::browse_scroll::Src, end: Instant, now: Instant) {
        use crate::browse_scroll::{fling_end, fling_time, Scroller};
        use crate::theme::flick::{FLING, MAX_SPEED, MIN_SPEED, SPEED_WINDOW};
        let Some(g) = self.flick.g.take() else { return };
        if !g.pad {
            self.flick.no_click = self.flick.stopped || g.on.is_some();
        }
        let Some(Some(s)) = g.on else { return };
        let v = g.speed(end, SPEED_WINDOW).clamp(-MAX_SPEED, MAX_SPEED);
        if self.layout_log {
            eprintln!("[ui] fling v={:.0} src={} t={:.3} last={:.3}", v.abs(), src.name(), self.secs(now), self.secs(g.last));
        }
        let unit = self.flick_unit(s);
        let Some(p) = self.flick_anim(s).map(|a| a.pos(now)) else { return };
        let what = match s {
            Scroller::Page => "page".to_string(),
            Scroller::Row(ri) => format!("row={ri}"),
            Scroller::Ep => "details".to_string(),
        };
        self.model.log(now, format!("drag end {what} pos={:.1} v={v:.0} src={}", p * unit, src.name()));
        let step = crate::theme::scroll::STEP;
        if v.abs() < MIN_SPEED {
            if let Some(a) = self.flick_anim(s) {
                a.snap(step, now);
            }
            return;
        }
        let vu = v / unit;
        let to = fling_end(p, vu, FLING);
        let kept = match s {
            Scroller::Page => self.model.drag_page(to, now),
            Scroller::Row(ri) => self.model.drag_row(ri, to, now),
            Scroller::Ep => self.model.drag_ep(to, now),
        };
        let target = match s {
            Scroller::Page => kept,
            Scroller::Row(ri) => self.model.home.rows.get(ri).map_or(kept, |r| r.left as f32),
            Scroller::Ep => self.model.details.as_ref().map_or(kept, |d| d.ep_top as f32),
        };
        // The page: `target` is `kept`, at most `FLING`. A card after the natural end: a little
        // longer, at most `FLING` + `STEP`.
        let fd = fling_time(p, target, vu, FLING + step);
        if let Some(a) = self.flick_anim(s) {
            if fd.is_zero() {
                a.snap(step, now);
            } else {
                a.fling(target, fd, now);
            }
        }
    }

    /// Stop every fling where it is (REQ-UX-069): the page stays there, a row or the episode
    /// list aligns from there. `rows`: the row flings only (a vertical wheel). The wheel
    /// inertia is a fling too. Returns what started the stopped flings (`ScrollAnim::origin`;
    /// `Drag` when one of them came from a drag or the touchpad), None when none ran.
    fn stop_flings(&mut self, rows: bool, now: Instant) -> Option<crate::browse_scroll::Origin> {
        use crate::browse_scroll::{Origin, Scroller};
        let mut any: Option<Origin> = None;
        let mut list = if rows { vec![] } else { vec![Scroller::Page, Scroller::Ep] };
        list.extend((0..self.scroll.rows.len()).map(Scroller::Row));
        for s in list {
            let Some((p, o)) = self.flick_anim(s).and_then(|a| Some((a.pos(now), a.origin()?))) else { continue };
            any = Some(if any == Some(Origin::Drag) { Origin::Drag } else { o });
            self.scroll_at(s, p, now);
            if let Some(a) = self.flick_anim(s) {
                a.snap(crate::theme::scroll::STEP, now);
            }
        }
        if let Some(o) = any {
            self.model.log(now, format!("fling stop src={}", o.name()));
        }
        any
    }

    /// A drag or a fling is on: no card opens (REQ-UX-004).
    fn flicking(&self) -> bool {
        self.flick.dragging() || self.scroll.page.flinging() || self.scroll.ep.flinging() || self.scroll.rows.iter().any(|a| a.flinging())
    }

    /// The vertical wheel (DEF-WHEEL-SLOW, lead decision 157, `docs/design/DEF-WHEEL-SLOW.md`):
    /// `s` (the page or the episode list) `d` of its units forward (points, lines). Each notch
    /// adds to the target and the movement stops in 200 ms; a notch the other way first stops
    /// it, then goes back from there. A drag or touchpad fling ends: one notch from where it is,
    /// at its speed.
    fn wheel_inertia(&mut self, s: crate::browse_scroll::Scroller, d: f32, now: Instant) {
        use crate::browse_scroll::Scroller;
        let unit = self.flick_unit(s);
        let Some(a) = self.flick_anim(s) else { return };
        let (base, from) = a.wheel_from(d, unit, now);
        let to = match s {
            Scroller::Page => self.model.wheel_scroll_from(from, d, now),
            Scroller::Ep => self.model.wheel_ep(from + d, now),
            Scroller::Row(_) => return,
        };
        let Some(a) = self.flick_anim(s) else { return };
        a.wheel_to(to, base, unit, now);
    }

    /// One focus step per wheel notch: vertical between rows, horizontal (or Shift) in a row.
    fn wheel_steps(&mut self, n: i32, horizontal: bool, now: Instant) {
        for _ in 0..n.unsigned_abs() {
            let dir = match (horizontal, n < 0) {
                (false, true) => Dir::Down,
                (false, false) => Dir::Up,
                (true, true) => Dir::Right,
                (true, false) => Dir::Left,
            };
            self.model.move_focus(dir, now);
        }
    }

    fn input(&mut self, now: Instant, field_focused: bool) {
        if matches!(self.mode, Mode::Starting(_) | Mode::Waiting(_)) && !self.popup() {
            // The loading screen: only Esc (cancel); other keys wait for the playback screen.
            if self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.cancel_start("Esc", now);
                self.model.after_play(now);
            }
            return;
        }
        if self.direct_wait() {
            // The loading screen while the details of a direct play load: the same keys.
            if self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.loading_hide("cancel", now);
                self.model.direct_cancel(now);
            }
            return;
        }
        // A full-screen menu (profiles, with its PIN box) or dialog takes the keys: the 瀏覽 menu
        // closes, whatever opened the screen (review F3 of #271).
        if self.profiles.menu.is_some() || self.set.dialog.is_some() || self.settings_ui.is_some() || self.accounts_ui.is_some() {
            self.model.menu_close("dialog", now);
        }
        if self.accounts_ui.is_some() {
            self.accounts_input(now);
            return;
        }
        if self.settings_ui.is_some() {
            self.settings_input();
            return;
        }
        if self.profiles.menu.is_some() {
            self.profile_input();
            return;
        }
        if self.set.dialog.is_some() {
            self.set_input(now);
            return;
        }
        // `Tab` (UX-MYLIST, REQ-UX-051): the focus between the buttons of the details page or of
        // the open card. Presses from the window come through `raw_input_hook`, script presses
        // here.
        let tabs = std::mem::take(&mut self.tabs);
        if self.model.relogin.is_none() && (self.model.page() == PageKind::Details || self.card_full()) {
            let mut tabs = tabs;
            if self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
                tabs.push(false);
            }
            for back in tabs {
                if self.model.page() == PageKind::Details {
                    self.model.details_tab_next(now);
                    self.model.details_reveal(now);
                } else {
                    self.card_tab(back, now);
                }
            }
        }
        let take = |k: Key| self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        if self.model.relogin.is_some() {
            // The re-login screen: Enter checks again, Esc cancels, Q ends the program as in the
            // rest of the browse window (lead decision 104, REQ-MSV-041). The screen has no text
            // field, so Q is never typed text here. Other keys do nothing.
            if take(Key::Enter) {
                self.model.relogin_check("enter", now);
            }
            if take(Key::Escape) {
                self.model.relogin_cancel(now);
            }
            if take(Key::Q) {
                let s = self.model.relogin.as_ref().map_or("", |r| r.service.name());
                eprintln!("[browse] t={:.3} quit via=Q relogin={s}", self.secs(now));
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        let page = self.model.page();
        let mut keys = vec![Key::ArrowUp, Key::ArrowDown, Key::Enter, Key::F5];
        // An open egui pop-up closes on Esc first (the season list of the details page is the
        // app's own: `Model::season_menu_close`, UX-DETAIL-KEYNAV).
        if !egui::Popup::is_any_open(&self.ctx) {
            keys.push(Key::Escape);
        }
        if page == PageKind::Home {
            keys.extend([Key::P, Key::Delete, Key::A]);
            keys.extend(PageKey::waiting(&self.ctx).into_iter().map(|(k, _)| k));
            if self.upd.active() {
                keys.push(Key::U);
            }
        }
        if !(page == PageKind::Search && field_focused) {
            keys.extend([Key::ArrowLeft, Key::ArrowRight, Key::Slash, Key::Q, Key::L]);
        }
        let mut hit: Vec<Key> = keys.into_iter().filter(|k| take(*k)).collect();
        // A details page opens or closes: no key but Esc (and Q) does anything (REQ-UX-088 (5)).
        if page == PageKind::Details && self.model.anim.busy() {
            hit.retain(|k| matches!(k, Key::Escape | Key::Q));
        }
        for k in hit {
            // The 瀏覽 menu takes the arrows, Enter and Esc only: another key closes it first,
            // then does what it does (review F2 of #271).
            if self.model.nav.menu.is_some() && closes_menu(k) {
                self.model.menu_close("key", now);
            }
            // The notification list takes the same keys (UX-NOTIFY): another key closes it first.
            if self.model.notify_is_open() && closes_menu(k) {
                self.model.notify_close("key", now);
            }
            // The 類型 menu of the 節目 and 電影 pages takes the same keys (UX-NAV-GENRE).
            if self.model.feed_menu_open() && closes_menu(k) {
                self.model.feed_menu_close("key", now);
            }
            if let Some(p) = PageKey::of(k) {
                let from = self.scroll.page.page_from(p.target(0.0, self.model.home.view_h, 0.0), now);
                let to = self.model.page_key(p, from, now);
                self.scroll.page.page_to(to, now);
                continue;
            }
            let dir = match k {
                Key::ArrowUp => Some(Dir::Up),
                Key::ArrowDown => Some(Dir::Down),
                Key::ArrowLeft => Some(Dir::Left),
                Key::ArrowRight => Some(Dir::Right),
                _ => None,
            };
            if let Some(d) = dir {
                // The top bar and the billboard first (UX-HOME), then the rows as before.
                if !self.model.head_key(d, now) {
                    self.model.move_focus(d, now);
                }
                continue;
            }
            match k {
                // The focused button of the open card (`Tab`, UX-MYLIST).
                Key::Enter if page == PageKind::Home && self.card_focus.is_some() && self.card_full() => self.card_enter(now),
                // The notification list stays open: Enter opens the highlighted notification.
                Key::Enter if self.model.notify_sticky() => self.model.notify_enter(now),
                // The 瀏覽 menu is open: Enter opens its highlighted item (UX-NAV-BAR2).
                Key::Enter if self.model.nav.menu.is_some() => {
                    if let Some(n) = self.model.menu_pick(now) {
                        self.nav(n, "menu-enter", now);
                    }
                }
                // The 類型 menu is open: Enter opens the page of its highlighted genre.
                Key::Enter if self.model.feed_menu_open() => self.model.feed_menu_enter(now),
                Key::Enter if page == PageKind::Home && self.model.home.head.focus.is_some() => match self.model.home.head.focus {
                    Some(Focus::Nav(n)) => self.nav(n, "enter", now),
                    Some(Focus::Billboard(b)) => self.model.billboard_press(b, now),
                    Some(Focus::Switch(s)) => self.model.switch_to(s, now),
                    Some(Focus::Filter(f)) => self.model.set_list_filter(f, now),
                    None => {}
                },
                // Every service removed: Enter opens the add screen (REQ-MSV-053).
                Key::Enter if page == PageKind::Home && self.model.home.sections.is_empty() => self.open_set(None, now),
                Key::Enter => self.model.enter(now),
                // The notification list closes first (UX-NOTIFY, REQ-UX-061 (5)).
                Key::Escape if self.model.notify_close("esc", now) => {}
                // An open season list closes first; the page stays (REQ-UX-085 (4)).
                Key::Escape if self.model.season_menu_close(now) => {}
                // Closes the 瀏覽 menu; on the home view (the home or a page) stays (REQ-UX-060 (6)).
                Key::Escape => self.model.escape(now),
                Key::F5 if self.model.any_failed() => self.model.retry("F5", now),
                Key::Slash if page == PageKind::Home => self.model.open_search(now),
                Key::L if page == PageKind::Home => self.model.relogin_key(now),
                Key::P => self.open_profiles(self.profile_target()),
                Key::U => self.upd.request_download(),
                Key::Delete => {
                    if let Some(s) = self.remove_target() {
                        self.open_set(Some(s), now);
                    }
                }
                Key::A => self.open_set(None, now),
                Key::Q => {
                    eprintln!("[browse] t={:.3} quit via=Q", self.secs(now));
                    self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                _ => {}
            }
        }
        // Wheel: raw events. Steps of the focus: one per line (about 50 points for pixel
        // wheels). Page scroll (`py`, REQ-BRW-011): points as sent, a line is one notch of the
        // wheel inertia (`WHEEL_NOTCH`, 120 points), a page the page height.
        let line_px = crate::browse_scroll::WHEEL_NOTCH;
        let page_px = self.model.home.view_h;
        let (dy, dx, py) = self.ctx.input(|i| {
            i.events.iter().fold((0.0, 0.0, 0.0), |(y, x, py), e| match e {
                Event::MouseWheel { unit, delta, modifiers, .. } => {
                    let (f, px) = match unit {
                        egui::MouseWheelUnit::Point => (1.0 / 50.0, 1.0),
                        egui::MouseWheelUnit::Line => (1.0, line_px),
                        egui::MouseWheelUnit::Page => (3.0, page_px),
                    };
                    if modifiers.shift { (y, x + (delta.y + delta.x) * f, py) } else { (y + delta.y * f, x + delta.x * f, py + delta.y * px) }
                }
                _ => (y, x, py),
            })
        });
        // Horizontal lines left over belong to one page and row. Checked on every frame, so
        // another row, or a page opened and closed again (details, search), starts from 0.
        let at = (self.model.page(), self.model.home.focus);
        if self.hwheel_at != at {
            self.hwheel = 0.0;
            self.hwheel_at = at;
        }
        // The wheel over the notification list scrolls the list (UX-NOTIFY), not the page.
        let over_list = self.model.notify.panel().zip(self.ctx.pointer_hover_pos()).is_some_and(|(r, p)| r.contains(p));
        let (dy, dx, py) = if over_list { (0.0, 0.0, 0.0) } else { (dy, dx, py) };
        if page != PageKind::Search && (dy != 0.0 || dx != 0.0) {
            if dx.abs() > dy.abs() {
                // Same as vertical, and a change of direction starts again from 0 (smooth
                // scrolling sends about 0.2 to 0.4 lines per event).
                if self.hwheel * dx < 0.0 {
                    self.hwheel = 0.0;
                }
                self.hwheel += dx;
                let n = self.hwheel.trunc() as i32;
                self.hwheel -= n as f32;
                self.wheel_steps(n, true, now);
            } else if page == PageKind::Home {
                // The page scrolls with inertia; the focus stays (lead decisions 105, 130).
                // Positive `py`: up.
                self.wheel_inertia(crate::browse_scroll::Scroller::Page, -py, now);
            } else if page == PageKind::Person {
                // The person page: one line of cards per notch (as the search results).
                self.wheel += dy;
                let n = self.wheel.trunc() as i32;
                self.wheel -= n as f32;
                self.wheel_steps(n, false, now);
            } else {
                // The episode list of the details page: one line per notch, with inertia.
                self.wheel += dy;
                let n = self.wheel.trunc() as i32;
                self.wheel -= n as f32;
                if n != 0 {
                    self.wheel_inertia(crate::browse_scroll::Scroller::Ep, -n as f32, now);
                }
            }
        }
    }

    /// Keys of the profile menu. Digits come from key events only (text events are dropped
    /// while the PIN box is open, `raw_input_hook`).
    fn profile_input(&mut self) {
        // `Q` ends the program from the menu too (not in the PIN box).
        if !self.profiles.pin_open() && self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Q)) {
            eprintln!("[browse] quit via=Q");
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        // `S` opens the settings screen (not in the PIN box, not at the first choice).
        if !self.profiles.pin_open() && self.profiles.menu.as_ref().is_some_and(|m| !m.first) && self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::S)) {
            self.profiles.close();
            self.open_settings();
            return;
        }
        let mut keys = vec![
            (Key::ArrowUp, MenuKey::Up),
            (Key::ArrowDown, MenuKey::Down),
            (Key::ArrowLeft, MenuKey::Left),
            (Key::ArrowRight, MenuKey::Right),
            (Key::Enter, MenuKey::Enter),
            (Key::Escape, MenuKey::Esc),
            (Key::Backspace, MenuKey::Backspace),
        ];
        let digits = [Key::Num0, Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
        keys.extend(digits.iter().enumerate().map(|(d, k)| (*k, MenuKey::Digit(d as u8))));
        // In the order pressed (digits of a PIN typed in one frame keep their order).
        let hit: Vec<MenuKey> = self.ctx.input_mut(|i| {
            let mut out = Vec::new();
            i.events.retain(|e| match e {
                Event::Key { key, pressed: true, modifiers, .. } if modifiers.is_none() => match keys.iter().find(|(k, _)| k == key) {
                    Some((_, m)) => {
                        out.push(*m);
                        false
                    }
                    None => true,
                },
                _ => true,
            });
            out
        });
        for k in hit {
            self.profiles.key(k);
        }
    }

    // ---- the YouTube pages (Y-UI, `browse_youtube`) ----

    /// The YouTube item of the top bar (click or `Enter`): the pages replace the home view; the
    /// pages above the home view close. The home view keeps its state.
    fn yt_enter(&mut self, now: Instant) {
        if self.model.nav.yt.is_none() {
            return;
        }
        self.model.go_home(now);
        self.model.home.head.focus = None;
        self.model.nav.youtube_on = true;
        if let Some(y) = self.model.nav.yt.as_mut() {
            y.bar_focus = false;
            y.enter();
        }
        self.yt_logs(now);
    }

    /// Another top bar item: the home view is shown again.
    fn yt_leave(&mut self, now: Instant) {
        if self.model.nav.youtube_on {
            self.model.nav.youtube_on = false;
            if let Some(y) = self.model.nav.yt.as_mut() {
                y.leave();
            }
            self.yt_logs(now);
            self.say(now, "youtube leave");
        }
    }

    /// The watch page asked to play (the play button or a chapter): the play request of the
    /// YouTube video. Without an opener of YouTube (`Services`) the window says it is not
    /// supported and the page stays (`start_play`, `not_wired`).
    fn yt_take_play(&mut self, mut now: Instant) {
        self.yt_jump(now);
        let Some((id, start)) = self.model.nav.yt.as_mut().and_then(|y| y.take_play()) else { return };
        let key = TitleKey::new(ServiceId::YouTube, id);
        self.flow.yt_start = (start > 0).then(|| (key.clone(), start));
        // A new play: the ads of the one before it are over.
        self.flow.yt_ad = None;
        self.say(now, format!("youtube play start_s={start}"));
        if self.popup() {
            // The old play is over before the new one starts; the window stays (REQ-YT-143).
            self.popup_close(REPLACE, now);
            popup_log("replace service=youtube".into());
            if self.ctx.input_for(player_id(), |i| i.viewport().minimized == Some(true)) {
                self.ctx.send_viewport_cmd_to(player_id(), egui::ViewportCommand::Minimized(false));
            }
            self.ctx.send_viewport_cmd_to(player_id(), egui::ViewportCommand::Focus);
            self.pop.script = true;
            // The engine finish took a while.
            now = Instant::now();
        }
        self.start_play(PlayReq { id: key.clone(), title: key, trailer: false }, now);
    }

    /// A chapter or a timestamp of the video that plays was pressed: the player goes there, the
    /// play is not started again (REQ-YT-068 (e)). In an ad or after the end of the video: nothing.
    /// A play that has ended or failed starts again at that second (`yt_take_play`).
    fn yt_jump(&mut self, now: Instant) {
        let Some(w) = self.model.nav.yt.as_mut().and_then(|y| y.watch.as_mut()) else { return };
        let done = if let Some(s) = self.flow.yt_ad.as_ref().and_then(|k| w.take_jump(&k.id)) {
            w.undo_jump();
            format!("youtube jump ignored start={s} reason=ad")
        } else {
            let Mode::Playing(p) = &mut self.mode else { return };
            if p.req.id.service != ServiceId::YouTube || p.player.view.ended() || p.player.view.error().is_some() {
                return;
            }
            let Some(s) = w.take_jump(&p.req.id.id) else { return };
            if p.player.view.duration().is_some_and(|d| d > 0.0 && f64::from(s) > d) {
                w.undo_jump();
                format!("youtube jump ignored start={s} reason=after-end")
            } else {
                p.player.seek_to(f64::from(s), "timestamp");
                format!("youtube jump start={s}")
            }
        };
        self.say(now, done);
    }

    /// Tells the watch page whether an ad of its video plays (REQ-YT-070), from the stage of the
    /// play (`AdState`). The start of a stage after an ad or at a mid-roll break is part of the ads.
    fn yt_set_ad(&mut self) {
        let was = self.flow.yt_ad.take();
        self.flow.yt_ad = match &self.mode {
            Mode::Playing(p) => p.ads.as_ref().is_some_and(|a| a.cur.is_some()).then(|| p.req.id.clone()),
            Mode::Starting(Starter { req, .. }) | Mode::Waiting(req) => (self.flow.yt_resume.is_some() || was.as_ref() == Some(&req.id)).then(|| req.id.clone()),
            Mode::Browse | Mode::External(_) => None,
        };
        if let Some(w) = self.model.nav.yt.as_mut().and_then(|y| y.watch.as_mut()) {
            w.set_ad(self.flow.yt_ad.as_ref().is_some_and(|k| k.id == w.card.video_id));
        }
    }

    /// A #tag of the watch page was pressed: the search page with its text (REQ-YT-068 (c)).
    fn yt_search(&mut self, now: Instant) {
        let Some(y) = self.model.nav.yt.as_mut() else { return };
        let Some(term) = y.watch.as_mut().and_then(|w| w.take_search()) else { return };
        y.open_search();
        y.query = term;
        y.submit();
        self.ctx.request_repaint();
        self.yt_logs(now);
    }

    /// `Shift`+`N` (`next`) or `Shift`+`P` while a YouTube video plays (REQ-PLAY-075): when the
    /// watch page below knows such a video, the player closes and `end_play` starts it. Else the
    /// playback goes on.
    fn yt_step(&mut self, next: bool, now: Instant) {
        let via = if next { NEXT_VIDEO } else { PREV_VIDEO };
        if !self.model.nav.yt.as_ref().is_some_and(|y| y.can_step(next)) {
            return self.say(now, format!("youtube {via} none"));
        }
        if let Mode::Playing(p) = &mut self.mode {
            p.player.close_for_video(via);
        }
    }

    /// A YouTube play ended: the watch page below gets the last position, and its current chapter
    /// follows (REQ-YT-066). The position is the one the player reported (`PlayReport::last`).
    fn yt_set_position(&mut self, req: &PlayReq, stopped: Option<&playreport::Snapshot>) {
        if req.id.service != ServiceId::YouTube {
            return;
        }
        let Some(p) = stopped.and_then(|s| s.position_s) else { return };
        if let Some(y) = self.model.nav.yt.as_mut() {
            y.set_position(p);
        }
    }

    /// The log lines of the YouTube pages.
    fn yt_logs(&mut self, now: Instant) {
        let lines: Vec<String> = self.model.nav.yt.as_mut().map(|y| std::mem::take(&mut y.logs)).unwrap_or_default();
        for l in lines {
            self.say(now, l);
        }
    }

    /// The replies of the YouTube requests, each frame.
    fn yt_poll(&mut self, now: Instant) {
        if let Some(y) = self.model.nav.yt.as_mut()
            && y.poll()
        {
            self.ctx.request_repaint();
        }
        self.yt_logs(now);
        self.yt_set_ad();
        self.yt_take_play(now);
    }

    /// The YouTube pages take the keys: they are shown, and no screen over them takes them.
    fn yt_front(&self) -> bool {
        self.model.nav.youtube_on
            && self.browsing()
            && self.flow.transit.is_none()
            && self.profiles.menu.is_none()
            && self.set.dialog.is_none()
            && self.settings_ui.is_none()
            && self.accounts_ui.is_none()
            && self.model.relogin.is_none()
            && !self.ctxmenu.is_open()
            && self.model.page() == PageKind::Home
    }

    /// The keys and the wheel of the YouTube pages. The top bar has the focus when
    /// `Focus::Nav` is set: `←` `→` move in the bar, `↓` goes back to the pages.
    fn yt_input(&mut self, now: Instant) {
        // The scrolling first: it sees the keys too, as a key stops a fling (Y-SCROLL-PARITY).
        // Not under the 瀏覽 menu, nor with the pointer over the notification list.
        let over_list = self.model.notify.panel().zip(self.ctx.pointer_hover_pos()).is_some_and(|(r, p)| r.contains(p));
        let on = self.model.nav.menu.is_none() && !over_list;
        let t0 = self.layout_log.then_some(self.t0);
        if let Some(y) = self.model.nav.yt.as_mut() {
            y.scroll_input(&self.ctx, now, on, t0);
        }
        let editing = self.model.nav.yt.as_ref().is_some_and(|y| y.editing);
        let take = |k: Key| self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        use crate::browse_youtube::Key as Yk;
        let mut want = vec![(Key::ArrowUp, Yk::Up), (Key::ArrowDown, Yk::Down), (Key::Enter, Yk::Enter), (Key::Escape, Yk::Esc), (Key::F5, Yk::Retry)];
        if !editing {
            want.extend([(Key::ArrowLeft, Yk::Left), (Key::ArrowRight, Yk::Right), (Key::Slash, Yk::Search)]);
            want.extend(PageKey::waiting(&self.ctx).into_iter().map(|(k, p)| (k, Yk::Page(p))));
        }
        let keys: Vec<Yk> = want.into_iter().filter(|(k, _)| take(*k)).map(|(_, y)| y).collect();
        if !editing && take(Key::Q) {
            eprintln!("[browse] t={:.3} quit via=Q youtube", self.secs(now));
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        for k in keys {
            // The 瀏覽 menu of the bar takes the arrows, `Enter` and `Esc`.
            if self.model.nav.menu.is_some() {
                match k {
                    Yk::Up => drop(self.model.head_key(Dir::Up, now)),
                    Yk::Down => drop(self.model.head_key(Dir::Down, now)),
                    Yk::Enter => {
                        if let Some(n) = self.model.menu_pick(now) {
                            self.nav(n, "menu-enter", now);
                        }
                    }
                    _ => self.model.menu_close("key", now),
                }
                continue;
            }
            if matches!(k, Yk::Page(_)) {
                // The page scrolls and takes the focus from the bar.
                self.model.home.head.focus = None;
            }
            if let Some(Focus::Nav(n)) = self.model.home.head.focus {
                match k {
                    Yk::Left => drop(self.model.head_key(Dir::Left, now)),
                    Yk::Right => drop(self.model.head_key(Dir::Right, now)),
                    Yk::Enter => self.nav(n, "enter", now),
                    // As on the home (REQ-PLAY-078).
                    Yk::Search => {
                        self.model.home.head.focus = None;
                        if let Some(y) = self.model.nav.yt.as_mut() {
                            y.open_search();
                        }
                    }
                    Yk::Down | Yk::Esc => self.model.home.head.focus = None,
                    Yk::Retry => {
                        if let Some(y) = self.model.nav.yt.as_mut() {
                            y.retry();
                        }
                    }
                    _ => {}
                }
                continue;
            }
            let out = self.model.nav.yt.as_mut().map(|y| y.key(k));
            if out == Some(crate::browse_youtube::KeyOut::Bar) {
                if let Some(y) = self.model.nav.yt.as_mut() {
                    y.editing = false;
                }
                self.model.home.head.focus = Some(Focus::Nav(Nav::YouTube));
                self.say(now, "focus bar=youtube");
            }
        }
        let bar = self.model.home.head.focus.is_some();
        if let Some(y) = self.model.nav.yt.as_mut() {
            y.bar_focus = bar;
        }
        self.yt_logs(now);
    }

    /// Draw the YouTube pages in `area`.
    fn draw_youtube(&mut self, ui: &mut egui::Ui, area: Rect, now: Instant) {
        self.yt_set_ad();
        let bar = self.model.home.head.focus.is_some();
        let Some(y) = self.model.nav.yt.as_mut() else { return };
        y.bar_focus = bar;
        let art = &mut self.art;
        let mut tex = |ctx: &egui::Context, id: &str, url: &str| art.texture(ctx, &TitleKey::new(ServiceId::YouTube, id), &Image { url: url.to_string(), width: 320, height: 180 });
        y.draw(ui, area, now, &mut tex);
        if self.layout_log
            && let Some(line) = y.layout_line.take()
        {
            self.layout("youtube", line);
        }
        if self.model.nav.yt.as_ref().is_some_and(|y| y.watch.as_ref().is_some_and(|w| w.wants_play())) {
            // A click on the player box or a chapter: the next frame starts the player.
            self.ctx.request_repaint();
        }
        self.yt_search(now);
    }

    // ---- drawing ----

    /// The top bar (UX-HOME, REQ-UX-002, `browse_home::draw_bar`).
    fn top_bar(&mut self, ui: &mut egui::Ui, r: Rect, now: Instant) {
        let page = self.model.page();
        let focus = match self.model.home.head.focus {
            Some(Focus::Nav(n)) if page == PageKind::Home => Some(n),
            _ => None,
        };
        let back = self.model.stack.len() > 1;
        // The add button (M6): while a service is removed.
        let add = page == PageKind::Home && !self.set.removed().is_empty();
        let buttons_w = if self.model.nav.win_buttons { crate::app_window::BUTTONS_W } else { 0.0 };
        let reserve = buttons_w + if add { home::ADD_W } else { 0.0 };
        self.model.set_bar_room(home::bar_room(r.width(), back, reserve), now);
        // The page under the bar (under the details page: the page it opened from) scrolled
        // down: the bar is black (REQ-STY-002).
        let under = match page {
            PageKind::Details => self.model.stack.iter().rev().nth(1).copied().unwrap_or(PageKind::Home),
            p => p,
        };
        let scrolled = match under {
            PageKind::Home if self.model.nav.youtube_on => self.model.nav.yt.as_ref().is_some_and(|y| y.scrolled()),
            PageKind::Home => self.model.home.scroll > 0.0,
            PageKind::Search => self.model.search.top > 0,
            PageKind::Person => self.model.links.person().is_some_and(|p| p.top > 0),
            PageKind::Details => false,
        };
        let v = BarView { back, page: home::bar_page(&self.model.stack), profiles: self.profile_target().is_some(), focus, tab: self.model.nav.tab, layout: self.model.bar_layout(), menu: self.model.nav.menu, scrolled, reserve, notify_unread: self.model.notify_unread(), notify_open: self.model.notify_is_open(), youtube: self.model.nav.youtube_on };
        let (hit, items) = home::draw_bar(ui, r, &v);
        if self.layout_log {
            let f = |r: Rect| format!("{:.0},{:.0},{:.0},{:.0}", r.left(), r.top(), r.width(), r.height());
            let list: Vec<String> = items.iter().map(|i| format!("{}@{}:{:.0}{}", i.name, f(i.rect), i.text_w, if i.selected { ":sel" } else { "" })).collect();
            let focus = items.iter().find(|i| v.focus.is_some_and(|n| n.name() == i.name)).map_or("-".to_string(), |i| f(i.rect));
            let line = format!(
                "[ui] layout bar rect={} pad={:.0} bg={} font={:.0} radius={:.0} gap={:.0} text={} sel_text={} sel_bg={} focus={focus} ring={:.0}:{} items={}",
                f(r),
                home::bar_pad(r.width()),
                if scrolled { rgba(crate::theme::home::BAR_SCROLLED) } else { format!("shade:{}", rgba(crate::theme::home::BAR_SHADE)) },
                crate::theme::home::FONT_BAR,
                crate::theme::home::RADIUS_BAR_ITEM,
                home::BAR_GAP,
                rgba(crate::theme::home::BAR_TEXT),
                rgba(crate::theme::home::BAR_TEXT_SELECTED),
                rgba(crate::theme::home::BAR_BG_SELECTED),
                crate::theme::home::FOCUS_W,
                rgba(crate::theme::home::FOCUS),
                list.join(" ")
            );
            self.layout("bar", line);
        }
        match hit {
            Some(BarHit::Back) => self.model.back(now),
            Some(BarHit::Nav(n)) => self.nav(n, "click", now),
            Some(BarHit::Menu(n)) => self.nav(n, "menu-click", now),
            Some(BarHit::MenuClose) => self.model.menu_close("click", now),
            None => {}
        }
        if add {
            let b = home::add_rect(r, buttons_w);
            if svcset::add_button(ui, b) {
                self.open_set(None, now);
            }
        }
        self.notify_bar(ui.ctx(), r, &items, now);
    }

    /// The notification list (UX-NOTIFY, REQ-UX-061) under the bell of the bar `r`: the mouse on
    /// the bell opens it, a click outside closes the one that stays. The list is drawn over the
    /// page, in a layer of its own. `items`: the drawn bar items.
    fn notify_bar(&mut self, ctx: &egui::Context, r: Rect, items: &[home::BarItem], now: Instant) {
        let Some(bell) = items.iter().find(|i| i.name == "notify") else {
            // No bell (none on this page, or the bar is too narrow): no list.
            self.model.notify_close("no-bell", now);
            return;
        };
        let (bell_rect, over_bell) = (bell.rect, bell.hovered);
        let pointer = ctx.pointer_hover_pos();
        let panel = self.model.notify.panel();
        let in_list = panel.zip(pointer).is_some_and(|(p, m)| p.contains(m) || notify::gap_rect(bell_rect, p).contains(m));
        if let Some(wait) = self.model.notify_hover(over_bell, in_list, now) {
            ctx.request_repaint_after(wait);
        }
        let mut open = self.model.notify_is_open();
        if self.layout_log {
            let line = format!(
                "[ui] layout notify bell={:.0},{:.0},{:.0},{:.0} dot={} count={}",
                bell_rect.left(),
                bell_rect.top(),
                bell_rect.width(),
                bell_rect.height(),
                self.model.notify_unread(),
                self.model.notify.list().map_or(0, <[_]>::len)
            );
            self.layout("notify", line);
        }
        if !open {
            return;
        }
        let list = self.model.notify.list().map(<[_]>::to_vec).unwrap_or_default();
        let reveal = self.model.notify_take_reveal();
        let art = &mut self.art;
        let out = notify::draw_panel(
            ctx,
            bell_rect,
            r.union(ctx.content_rect()),
            &list,
            self.model.notify_sel(),
            reveal,
            self.model.notify.serial(),
            &mut |n| n.image.as_ref().and_then(|img| art.texture(ctx, &TitleKey::new(ServiceId::Netflix, format!("notify-{}", n.id)), img)),
        );
        self.model.notify_drawn(out.rect);
        if self.layout_log {
            let line = format!("[ui] layout notify panel={:.0},{:.0},{:.0},{:.0} rows={}", out.rect.left(), out.rect.top(), out.rect.width(), out.rect.height(), list.len());
            self.layout("notify-panel", line);
        }
        if let Some(i) = out.clicked {
            self.model.notify_activate(i, "click", now);
            open = self.model.notify_is_open();
        }
        // A press outside the bell and the list closes a list that stays.
        let outside = ctx.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| !bell_rect.contains(p) && !out.rect.contains(p)));
        if open && outside && self.model.notify_sticky() {
            self.model.notify_close("outside", now);
        }
    }

    /// A top bar item (click or `Enter`): each goes to the home page first. 瀏覽 opens or closes
    /// its menu; any other item closes it.
    fn nav(&mut self, n: Nav, via: &str, now: Instant) {
        self.say(now, format!("nav={} via={via}", n.name()));
        if n != Nav::Browse {
            self.model.menu_close("nav", now);
        }
        match n {
            Nav::Browse => self.model.menu_toggle(now),
            Nav::Home => {
                self.yt_leave(now);
                self.model.show_home_tab(now);
                self.model.go_home(now);
                self.say(now, "page=home top");
            }
            Nav::Page(kind) => {
                self.yt_leave(now);
                self.model.open_page(kind, now)
            }
            Nav::YouTube => self.yt_enter(now),
            // The search of the YouTube pages asks YouTube only (REQ-YT-063).
            Nav::Search if self.model.nav.youtube_on => {
                self.model.home.head.focus = None;
                if let Some(y) = self.model.nav.yt.as_mut() {
                    y.open_search();
                }
                self.yt_logs(now);
            }
            Nav::MyList => self.model.notice = Some((home::MYLIST_LATER.to_string(), now)),
            Nav::Notify => self.model.notify_press(via, now),
            Nav::Window(b) => self.window_button(b),
            Nav::Search => self.model.nav_search(now),
            Nav::Profile => {
                let target = self.model.nav_profile(|s| self.profiles.supported(s), now);
                self.open_profiles(target);
            }
        }
    }

    /// A tile: its picture, and its title by `home::card_title` (UX-CARD-ART, REQ-UX-063): none
    /// on a Netflix picture (the picture has the title on it), the title's logo over the bottom
    /// of the picture of another service, else the title as text on a band (on a grey box when
    /// there is no picture). `bar`: the progress bar. `home`: the corner radius of a home card
    /// (REQ-STY-003), whose progress bar is inside the picture (REQ-STY-004); None: a search tile,
    /// the bar under the picture. `focused`: the keyboard focus ring (REQ-STY-010).
    #[allow(clippy::too_many_arguments)]
    fn tile(art: &mut Art, ui: &mut egui::Ui, clip: Rect, r: Rect, service: ServiceId, t: &TitleRef, bar: Option<f32>, focused: bool, home: Option<f32>, id: egui::Id) -> (egui::Response, home::CardTitle) {
        let p = ui.painter_at(clip);
        let radius = home.unwrap_or(RADIUS_TILE);
        let tex = t.poster.as_ref().and_then(|img| art.texture(ui.ctx(), &key(service, &t.id), img));
        let kind = home::card_title(service, t.poster.is_some(), t.logo.is_some());
        match tex {
            Some(tex) => home::rounded_image(&p, tex, r, radius),
            None => {
                p.rect_filled(r, radius, TILE_BG);
            }
        }
        match kind {
            home::CardTitle::None => {}
            home::CardTitle::Logo => {
                // Over the bottom of the picture, above the progress bar; the picture as it is.
                if let Some(img) = t.logo.as_ref()
                    && let Some(lt) = art.texture(ui.ctx(), &key(service, &t.id), img)
                {
                    let above = bar.map(|_| home::progress_rect(r).top()).filter(|_| home.is_some());
                    p.with_clip_rect(r.intersect(clip)).image(lt, home::logo_rect(r, img.width as f32, img.height as f32, above), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                }
            }
            home::CardTitle::Text => {
                let band = Rect::from_min_max(Pos2::new(r.left(), r.bottom() - 26.0), r.max);
                let r8 = radius.round() as u8;
                p.rect_filled(band, egui::CornerRadius { nw: 0, ne: 0, sw: r8, se: r8 }, TILE_BAND);
                let g = p.layout_no_wrap(t.title.clone(), FontId::proportional(FONT_TILE_TITLE), Color32::WHITE);
                p.with_clip_rect(band.intersect(clip)).galley(Pos2::new(band.left() + 8.0, band.center().y - g.size().y / 2.0), g, Color32::WHITE);
            }
        }
        match (bar, home) {
            (Some(f), Some(_)) => home::draw_progress(&p, home::progress_rect(r), f),
            (Some(f), None) => {
                let track = Rect::from_min_size(Pos2::new(r.left(), r.bottom() + 6.0), Vec2::new(r.width(), 5.0));
                p.rect_filled(track, RADIUS_PROGRESS, TRACK);
                p.rect_filled(Rect::from_min_size(track.min, Vec2::new(track.width() * f, track.height())), RADIUS_PROGRESS, ACCENT);
            }
            (None, _) => {}
        }
        if focused {
            home::focus_ring(&p, r, radius);
        }
        (ui.interact(r.intersect(clip), id, Sense::click()), kind)
    }

    /// `NFVIEW_UI_LAYOUT=1`: print `line` when it differs from the last line of its `kind`.
    fn layout(&mut self, kind: &'static str, line: String) {
        if self.last_layout.get(kind) != Some(&line) {
            eprintln!("{line}");
            self.last_layout.insert(kind, line);
        }
    }

    /// The card of the tile under the mouse (UX-CARD, REQ-UX-004). `under`: the home tile the
    /// mouse is on in this frame (None: no tile); `ok`: a card may be open on this page. The
    /// card opens `CARD_WAIT` after the mouse stops on a tile and grows for `CARD_GROW`; it
    /// stays while the mouse is on it. When the mouse leaves it, it shrinks back in `CARD_GROW`
    /// (`home::Closing`, only drawn); the mouse back on it while it shrinks: it grows again from
    /// its size, without the wait. When it starts to open, a show without an entry asks for its
    /// current episode, and a title without an entry for its details (DEF-HOVERCARD-META): one
    /// request each, not for a mouse that only passes. Returns a click on the card.
    fn hover_card(&mut self, ctx: &egui::Context, area: Rect, under: Option<home::Hover>, ok: bool, now: Instant) -> Option<(ServiceId, TitleRef, home::CardHit)> {
        /// What the card of `h` shows (`focus`: the keyboard focus of the full card).
        fn view(model: &Model, art: &mut Art, ctx: &egui::Context, h: &home::Hover, focus: Option<home::CardHit>) -> home::CardView {
            let (prog, ep) = model.card_progress(h.service, &h.item, h.cw, true);
            home::CardView {
                tex: h.item.poster.as_ref().and_then(|img| art.texture(ctx, &key(h.service, &h.item.id), img)),
                title: h.item.title.clone(),
                facts: model.card_text(h.service, &h.item, prog.is_some()),
                episode: ep.filter(|_| prog.is_some()).map(home::episode_text),
                episode_pending: h.item.kind == Kind::Show && matches!(model.cur.get(&key(h.service, &h.item.id)), Some(Cur::Pending)),
                progress: prog.map(|(f, w, t)| (f, home::minutes_text(w, t))),
                list: model.list_button(&key(h.service, &h.item.id)),
                thumb: model.thumb_button(&key(h.service, &h.item.id)),
                focus,
            }
        }
        self.card_frame = true;
        if !ok {
            self.close_card("page", now);
            return None;
        }
        let pointer = ctx.pointer_hover_pos();
        let in_card = self.hover.as_ref().is_some_and(|h| h.open.is_some()) && self.card_rect.zip(pointer).is_some_and(|(r, p)| r.contains(p));
        let same = |h: &home::Hover, u: &home::Hover| (h.row, h.col, h.service, &h.item.id) == (u.row, u.col, u.service, &u.item.id);
        match under {
            _ if in_card => {}
            Some(u) => match &mut self.hover {
                Some(h) if same(h, &u) => h.tile = u.tile,
                _ => {
                    self.close_card("leave", now);
                    // Back on the card that shrinks: it grows again from its size. A card already
                    // back at its tile is a new card (it waits `CARD_WAIT`).
                    self.hover = Some(match self.card_closing.take_if(|c| !c.done(now) && same(&c.hover, &u)) {
                        Some(c) => {
                            let h = home::Hover { tile: u.tile, ..c.reopen(now) };
                            self.model.log(now, format!("card open again row={} col={} id={} grow={:.2}", h.row, h.col, h.item.id, h.grow(now)));
                            h
                        }
                        None => u,
                    });
                }
            },
            None => self.close_card("leave", now),
        }
        // The card that shrinks: drawn under the card of the tile under the mouse.
        if let Some(c) = self.card_closing.clone() {
            let t = c.grow(now);
            let v = view(&self.model, &mut self.art, ctx, &c.hover, None);
            let (frame, alpha, _, _) = home::draw_card(ctx, area, &c.hover, &v, t, false);
            if self.layout_log {
                eprintln!("{}", home::grow_line(t, frame, alpha, false, (now - c.since).as_secs_f64() * 1e3));
            }
            if c.done(now) {
                self.card_closing = None;
            } else {
                ctx.request_repaint();
            }
        }
        let h = self.hover.as_mut()?;
        if h.open.is_none() {
            let at = h.since + home::CARD_WAIT;
            if now < at {
                // The last part of the wait frame by frame: the card starts on a display frame.
                match (at - now).checked_sub(home::CARD_WAIT_FRAMES) {
                    Some(d) if !d.is_zero() => ctx.request_repaint_after(d),
                    _ => ctx.request_repaint(),
                }
                return None;
            }
            h.open = Some(now);
            let h = h.clone();
            self.model.log(now, format!("card open start row={} col={} id={} wait_ms={}", h.row, h.col, h.item.id, ms(now - h.since)));
            if h.item.kind == Kind::Show {
                self.model.want_current(h.service, vec![h.item.id.clone()], "card", now);
            }
            self.model.want_card_details(h.service, &h.item.id, now);
        }
        let h = self.hover.clone()?;
        let v = view(&self.model, &mut self.art, ctx, &h, self.card_focus.filter(|_| h.full));
        let list = v.list;
        let t = h.grow(now);
        let (rect, alpha, hit, rects) = home::draw_card(ctx, area, &h, &v, t, true);
        self.card_rect = Some(rect);
        // A right click on the card (it covers its tile): the card's menu (REQ-UX-074).
        if let Some(p) = ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Secondary).then(|| i.pointer.interact_pos()).flatten()).filter(|p| rect.contains(*p)) {
            self.ctx_right = Some((CtxTarget::Card { service: h.service, item: h.item.clone(), at: CardAt::Home(h.row, h.col) }, p));
        }
        // One line a frame until the card is at its full size (not again for the same `t`).
        if self.layout_log && self.last_layout.get("card-grow").is_none_or(|l| *l != format!("{t:.3}")) {
            let o = h.open.map_or(0.0, |o| (now - o).as_secs_f64() * 1e3);
            eprintln!("{}", home::grow_line(t, rect, alpha, true, o));
            self.last_layout.insert("card-grow", format!("{t:.3}"));
        }
        if t < 1.0 {
            ctx.request_repaint();
        }
        // Full: its buttons take clicks from `CARD_LIVE` on (lead decision 131, supplement).
        if home::card_live(t) && !h.full {
            if let Some(x) = self.hover.as_mut() {
                x.full = true;
            }
            self.model.log(now, format!("card open full row={} col={} id={} ms={} t={t:.3} progress={} episode={}", h.row, h.col, h.item.id, ms(now - h.since), v.progress.is_some(), v.episode.is_some()));
        }
        if self.layout_log && h.full {
            let r = |r: Rect| format!("{:.0},{:.0},{:.0},{:.0}", r.left(), r.top(), r.width(), r.height());
            let btns: Vec<String> = rects.iter().map(|(b, x)| format!("{}={}", b.name(), r(*x))).collect();
            use crate::theme::home as th;
            let style = format!(
                "radius={:.0} shadow={}:0,{}:{} bg={} btn_bg={} play_bg={} text={} font={:.0}",
                th::RADIUS_CARD,
                rgba(th::CARD_SHADOW),
                th::CARD_SHADOW_Y,
                th::CARD_SHADOW_BLUR,
                rgba(th::CARD_BG),
                rgba(th::CARD_BTN_BG),
                rgba(th::CARD_PLAY_BG),
                rgba(th::CARD_TEXT),
                th::FONT_CARD_LINE
            );
            let focus = v.focus.and_then(|f| rects.iter().find(|(b, _)| *b == f)).map_or("-".to_string(), |(b, x)| format!("{}:{}", b.name(), r(x.expand(th::CARD_FOCUS_GAP + th::FOCUS_W))));
            self.layout("card", format!("[ui] layout card row={} col={} card={} {} {style} focus={focus}", h.row, h.col, r(rect), btns.join(" ")));
            // The first line under the buttons (DEF-HOVERCARD-META): rating, seasons or length,
            // genres. No title.
            self.layout("card-facts", format!("[ui] card facts id={} text={} genres={}", h.item.id, home::card_line_text(&v.facts), v.facts.genres));
            // The 我的清單 button (UX-MYLIST): its state and the keyboard focus.
            let focus = v.focus.map_or("-", |f| f.name());
            let line = format!("[ui] mylist card id={} button={} focus={focus}", h.item.id, list.map_or("none", |b| b.name()));
            self.layout("mylist-card", line);
        }
        let b = hit?;
        // 我的清單 keeps the card open: its button shows the new state. A direct play keeps it
        // under the loading screen: the home page comes back as it was (DEF-PLAY-OPENS-DETAIL).
        if !keeps_card(b) {
            self.close_card("click", now);
        }
        Some((h.service, h.item, b))
    }

    /// A click in this frame on the card while it grows (DEF-CARD-CLICK-THROUGH): the card takes
    /// it and does nothing (`home::card_click`). Logs `card click eaten`.
    fn card_eats(&mut self, ctx: &egui::Context, now: Instant) -> bool {
        let Some(p) = ctx.input(|i| i.pointer.primary_clicked().then(|| i.pointer.interact_pos()).flatten()) else { return false };
        let (Some(h), Some(frame)) = (self.hover.as_ref(), self.card_rect) else { return false };
        if h.open.is_none() || home::card_click(p, frame, h.full) != home::CardClick::Eat {
            return false;
        }
        self.model.log(now, format!("card click eaten row={} col={} id={} at={:.0},{:.0} grow={:.2}", h.row, h.col, h.item.id, p.x, p.y, h.grow(now)));
        true
    }

    /// The card is fully open (its buttons take `Tab` and `Enter`).
    fn card_full(&self) -> bool {
        self.hover.as_ref().is_some_and(|h| h.full) && self.model.page() == PageKind::Home
    }

    /// `Tab` (`back`: Shift+`Tab`) on the fully open card: the keyboard focus goes to its next
    /// button (REQ-UX-051).
    fn card_tab(&mut self, back: bool, now: Instant) {
        let Some(h) = self.hover.as_ref() else { return };
        let k = key(h.service, &h.item.id);
        let (list, thumb) = (self.model.list_button(&k).is_some(), self.model.thumb_button(&k).is_some());
        self.card_focus = home::card_tab(&home::card_buttons(list, thumb), self.card_focus, back);
        let line = format!("card focus id={} button={}", h.item.id, self.card_focus.map_or("-", |b| b.name()));
        self.model.log(now, line);
    }

    /// `Enter` on the focused button of the open card: as a click on it.
    fn card_enter(&mut self, now: Instant) {
        let (Some(h), Some(b)) = (self.hover.clone(), self.card_focus) else { return };
        if !keeps_card(b) {
            self.close_card("enter", now);
        }
        self.model.card_press(h.service, h.item, b, now);
    }

    /// Close the card (and forget the tile under the mouse). `via`: `leave`, `page`, `click`,
    /// `enter`. `leave`: an open card shrinks back (`home::Closing`, drawn by `hover_card`); the
    /// others close it at once, with a card that still shrinks.
    fn close_card(&mut self, via: &str, now: Instant) {
        self.card_focus = None;
        if via != "leave" {
            self.card_closing = None;
        }
        if let Some(h) = self.hover.take()
            && h.open.is_some()
        {
            self.model.log(now, format!("card close row={} col={} id={} via={via}", h.row, h.col, h.item.id));
            if via == "leave" {
                self.card_closing = Some(h.close(now));
            }
        }
        self.card_rect = None;
    }

    /// The mouse pointer on the browse pages (REQ-UX-065): a hand on what takes a click, the
    /// normal pointer elsewhere. "What takes a click" is the widget a click would go to (egui's
    /// hit test), except the layer and the panel of the details page (they only take the
    /// clicks around and between its buttons). A widget that set its own pointer (the text
    /// field) keeps it. `NFVIEW_UI_LAYOUT=1`: one line `[ui] cursor <pointer|default>` when it
    /// changes.
    fn cursor(&mut self) {
        let hand = self.ctx.viewport(|v| v.hits.click.as_ref().is_some_and(|w| w.enabled && !details::no_hand(w.id)));
        let hand = hand && self.ctx.output(|o| o.cursor_icon) == egui::CursorIcon::Default;
        if hand {
            self.ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if self.layout_log && self.hand != hand {
            eprintln!("[ui] cursor {}", if hand { "pointer" } else { "default" });
        }
        self.hand = hand;
    }

    // ---- the title bar parts of the app (UX-CSD-TITLEBAR, `app_window`) ----

    /// Maximized and fullscreen, as the window system says.
    fn window_flags(&self) -> (bool, bool) {
        self.ctx.input(|i| (i.viewport().maximized.unwrap_or(false), i.viewport().fullscreen.unwrap_or(false)))
    }

    /// Whether the window system draws a title bar, each frame (REQ-UX-100): one log line when
    /// it is new. With one, the app has no window buttons, no drag and no edges. Not asked in
    /// fullscreen: KWin says server-side there, for a window without a title bar.
    fn chrome_frame(&mut self, frame: &eframe::Frame) {
        let full = self.window_flags().1;
        if let Some(w) = frame.winit_window()
            && (!full || !self.chrome.known())
            && self.chrome.set_decorated(w.is_decorated() && !full)
        {
            let platform = if cfg!(windows) {
                "windows"
            } else if cfg!(target_os = "macos") {
                "macos"
            } else if self.x11 {
                "x11"
            } else {
                "wayland"
            };
            eprintln!("[ui] window decorations={} platform={platform}", if self.chrome.client() { "client" } else { "server" });
            #[cfg(windows)]
            crate::platform::windows::snap::install(frame, &self.ctx);
        }
        self.model.set_win_buttons(self.chrome.client() && !full);
    }

    /// The free part of the top bar `r` (REQ-UX-101 (a), (b)): a drag moves the window, a double
    /// click maximizes or restores it. Before the page draws, so the items of the bar, and
    /// what a full-screen page has there, are above it and take their own presses.
    fn chrome_bar(&mut self, ui: &egui::Ui, r: Rect) {
        use crate::app_window::{BarAct, BarFrame};
        let (max, full) = self.window_flags();
        if !self.chrome.client() || full {
            return;
        }
        let resp = ui.interact(r, egui::Id::unique("window-bar"), egui::Sense::click());
        let (on, double_clicked) = (resp.is_pointer_button_down_on(), resp.double_clicked());
        let f = self.ctx.input(|i| BarFrame {
            pressed: (on && i.pointer.primary_pressed()).then(|| i.pointer.press_origin()).flatten(),
            held: i.pointer.primary_down().then(|| i.pointer.latest_pos()).flatten(),
            gone: i.events.iter().any(|e| matches!(e, Event::PointerGone)),
            double_clicked,
        });
        match self.chrome.bar_input(f) {
            Some(BarAct::Move) => {
                if self.layout_log {
                    eprintln!("[ui] window move start");
                }
                self.ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                // The window system has the mouse now and keeps the release: without this one
                // egui holds the button down after the move.
                if let Some(pos) = f.held {
                    self.inject.push_back(vec![Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
                    self.ctx.request_repaint();
                }
            }
            Some(BarAct::ToggleMaximize) => {
                if self.layout_log {
                    eprintln!("[ui] window toggle maximize");
                }
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
            }
            None => {}
        }
    }

    /// The window buttons in the top bar `r`, on every page and over everything (REQ-UX-101 (c)).
    fn chrome_buttons(&mut self, r: Rect, now: Instant) {
        use crate::app_window::{WinButton, button_rect, draw_buttons};
        let shown = self.model.nav.win_buttons;
        let pad = home::bar_pad(r.width());
        #[cfg(windows)]
        let over = {
            let s = self.ctx.pixels_per_point();
            let b = button_rect(r, pad, WinButton::Maximize);
            let px = [b.left(), b.top(), b.right(), b.bottom()].map(|v| (v * s).round() as i32);
            crate::platform::windows::snap::set(shown.then_some(px)).then_some(WinButton::Maximize)
        };
        #[cfg(not(windows))]
        let over = None;
        if !shown {
            return;
        }
        let max = self.window_flags().0;
        let focus = match self.model.home.head.focus {
            Some(Focus::Nav(Nav::Window(b))) if self.bar_page_shown() => Some(b),
            _ => None,
        };
        let hit = draw_buttons(&self.ctx, r, pad, max, focus, over);
        if self.layout_log {
            let list = WinButton::ALL.map(|b| {
                let q = button_rect(r, pad, b);
                format!("{}@{:.0},{:.0},{:.0},{:.0}", if b == WinButton::Maximize && max { "restore" } else { b.name() }, q.left(), q.top(), q.width(), q.height())
            });
            let line = format!("[ui] layout window-buttons focus={} items={}", focus.map_or("-", WinButton::name), list.join(" "));
            self.layout("window-buttons", line);
        }
        if let Some(b) = hit {
            self.say(now, format!("nav={} via=click", b.name()));
            self.window_button(b);
        }
    }

    /// The top bar with the keyboard focus is on the screen: the home view, with nothing over it.
    fn bar_page_shown(&self) -> bool {
        self.model.page() == PageKind::Home && self.profiles.menu.is_none() && self.set.dialog.is_none() && self.settings_ui.is_none() && self.accounts_ui.is_none() && self.model.relogin.is_none()
    }

    fn window_button(&mut self, b: crate::app_window::WinButton) {
        use crate::app_window::WinButton as W;
        // Not shown (fullscreen, a system title bar): no press.
        if !self.model.nav.win_buttons {
            return;
        }
        let c = match b {
            W::Minimize => egui::ViewportCommand::Minimized(true),
            W::Maximize => egui::ViewportCommand::Maximized(!self.window_flags().0),
            W::Close => egui::ViewportCommand::Close,
        };
        self.ctx.send_viewport_cmd(c);
    }

    /// The window keys. `Alt+F4` closes the window on every screen, for a window system that
    /// does not take it itself. `F` on the browse screen: fullscreen and back, not while a text
    /// field has the keyboard (REQ-UX-101 (d), (h)).
    fn chrome_keys(&mut self, now: Instant) {
        if self.ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::F4)) {
            self.say(now, "quit via=Alt+F4");
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let typing = self.ctx.text_edit_focused() || self.profiles.pin_open() || (self.model.nav.youtube_on && self.model.nav.yt.as_ref().is_some_and(|y| y.editing));
        if self.browsing() && self.flow.transit.is_none() && !typing && !self.ctxmenu.is_open() && self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F)) {
            let on = !self.window_flags().1;
            self.say(now, format!("fullscreen {} via=F", if on { "on" } else { "off" }));
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
        }
    }

    /// The re-login screen (M5) over `area`, and the login data file check while it is open.
    fn relogin_screen(&mut self, ui: &mut egui::Ui, area: Rect, now: Instant) {
        let want = self.model.relogin.as_ref().map(|r| r.service);
        if self.watch.as_ref().map(|w| w.service) != want {
            self.watch = None;
            if let Some((s, a)) = want.and_then(|s| Some((s, self.auth.get(&s)?))) {
                let ctx = self.ctx.clone();
                self.watch = Some(Watch::start(s, a.file.clone(), browse_relogin::CHECK_EVERY, Arc::new(move || ctx.request_repaint())));
                self.model.log(now, format!("relogin watch service={} every_s={}", s.name(), browse_relogin::CHECK_EVERY.as_secs()));
            }
        }
        let checking = self.model.relogin.as_ref().is_some_and(|r| r.checking);
        if !checking && self.watch.as_ref().is_some_and(|w| w.take_changed()) {
            self.model.relogin_check("mtime", now);
        }
        let Some(r) = &self.model.relogin else { return };
        match browse_relogin::draw(ui, area, r.service, &r.status) {
            browse_relogin::Action::Check => self.model.relogin_check("button", now),
            browse_relogin::Action::Cancel => self.model.relogin_cancel(now),
            browse_relogin::Action::None => {}
        }
    }

    fn draw_home(&mut self, ui: &mut egui::Ui, area: Rect, now: Instant) {
        self.flick.area = None;
        self.flick.rows.clear();
        if self.model.home.sections.is_empty() {
            // Every service removed (REQ-MSV-053): a message and the add button, no error.
            if svcset::draw_empty(ui, area) {
                self.open_set(None, now);
            }
            return;
        }
        // The service switch of a page with 2 services or more: a strip at the top of the page
        // area that does not scroll (UX-NAV-SVC-SWITCH). The page is under it.
        let mut switch_hit = None;
        let mut filter_hit = None;
        let area = match self.model.switch_items() {
            Some(items) => {
                let strip = Rect::from_min_size(area.min, Vec2::new(area.width(), crate::theme::switch::STRIP_H));
                let selected = self.model.switch_selected().unwrap_or(items[0]);
                let focus = match self.model.home.head.focus {
                    Some(Focus::Switch(s)) => Some(s),
                    _ => None,
                };
                let edge = crate::theme::home::band_style(area.width()).left;
                let out = crate::browse_switch::draw(ui, strip, area.left() + edge, &items, selected, focus);
                switch_hit = out.hit;
                if self.layout_log {
                    let rects: Vec<String> = out.rects.iter().map(|r| format!("{:.0},{:.0},{:.0},{:.0}", r.left(), r.top(), r.width(), r.height())).collect();
                    self.layout("switch", format!("[ui] layout switch items={} sel={} strip={:.0},{:.0},{:.0},{:.0} rects={}", items.len(), items.iter().position(|s| *s == selected).unwrap_or(0), strip.left(), strip.top(), strip.width(), strip.height(), rects.join(";")));
                }
                Rect::from_min_max(Pos2::new(area.left(), strip.bottom()), area.max)
            }
            // The merged 我的清單 page: the filter of the list in the same strip (UX-MERGED-LIST).
            None if self.model.filter_shown() => {
                let strip = Rect::from_min_size(area.min, Vec2::new(area.width(), crate::theme::switch::STRIP_H));
                let labels: Vec<&str> = crate::merge::ListFilter::ALL.iter().map(|f| f.label()).collect();
                let at = |f: crate::merge::ListFilter| crate::merge::ListFilter::ALL.iter().position(|x| *x == f);
                let focus = match self.model.home.head.focus {
                    Some(Focus::Filter(f)) => at(f),
                    _ => None,
                };
                let edge = crate::theme::home::band_style(area.width()).left;
                let (hit, rects) = crate::browse_switch::draw_pill(ui, strip, area.left() + edge, &labels, at(self.model.list_filter), focus, "list-filter");
                filter_hit = hit.map(|i| crate::merge::ListFilter::ALL[i]);
                if self.layout_log {
                    let rs: Vec<String> = rects.iter().map(|r| format!("{:.0},{:.0},{:.0},{:.0}", r.left(), r.top(), r.width(), r.height())).collect();
                    self.layout("filter", format!("[ui] layout filter page=my sel={} strip={:.0},{:.0},{:.0},{:.0} rects={}", at(self.model.list_filter).unwrap_or(0), strip.left(), strip.top(), strip.width(), strip.height(), rs.join(";")));
                }
                Rect::from_min_max(Pos2::new(area.left(), strip.bottom()), area.max)
            }
            None => area,
        };
        // The grid page (UX-NAV-LANG): its cards are rows of as many cards as the window shows.
        self.model.home.vis_cols = home::card_size(area.width()).1;
        self.model.lang_sync();
        let h = &mut self.model.home;
        h.view_h = area.height();
        // 16:9 cards from the band table, the next one partly in view at the right end
        // (REQ-STY-003, REQ-UX-063). The page is as wide as the window.
        let win_w = area.width();
        let band = crate::theme::home::band_style(win_w);
        let (tile, vis) = home::card_size(win_w);
        let (gap, edge) = (crate::theme::home::CARD_GAP, band.left);
        h.vis_cols = vis;
        h.row_h = crate::theme::home::row_h(win_w);
        h.grid_h = tile.y + crate::theme::grid::ROW_GAP;
        let row_h = h.row_h;
        let mut titles = Vec::new();
        let mut bars = Vec::new();
        // Home cards in view by title kind (none, logo, text; UX-CARD-ART), for the layout log.
        let mut card_titles = [0usize; 3];
        let mut expired_bars = Vec::new();
        let mut focus_ring = None;
        let mut row_tops = Vec::new();
        // A card opens only for the mouse on the home rows of this page (REQ-UX-004), not while
        // a drag or fling moves them (UX-FLICK-SCROLL).
        let hover_ok = ui.is_enabled() && self.model.page() != PageKind::Search && self.model.nav.menu.is_none() && !self.model.feed_menu_open() && !self.model.notify_is_open() && self.browsing() && !self.flicking() && !self.ctxmenu.is_open();
        // Drags start on this area, sideways on a row's cards (UX-FLICK-SCROLL).
        self.flick.area = Some(area);
        self.flick.step = tile.x + gap;
        let mut under = None;
        // The window size or the page may have changed: keep the page position in range.
        self.model.scroll_to(self.model.home.scroll);
        // Drawn at the animated position (UX-SMOOTH-SCROLL); a target changed in this frame
        // outside the input (the range kept above) jumps.
        self.scroll.page.follow(self.model.home.scroll);
        let scroll = self.scroll.page.pos(now);
        if self.layout_log
            && let Some(f) = self.scroll.page.frame(now)
        {
            eprintln!("{}", crate::browse_scroll::log_line("page", f, 1.0));
        }
        let lines = home_lines_at(&self.model, area.top(), scroll);
        // Lines partly scrolled out of the area are cut at its edges (also their buttons).
        let clip = ui.clip_rect();
        ui.set_clip_rect(clip.intersect(area));
        let mut pressed = None;
        // The billboard (UX-HOME) is above the first section and scrolls with the page.
        if scroll < home::BILLBOARD_H
            && let Some((service, bb)) = self.model.home.head.shown()
        {
            let r = Rect::from_min_size(Pos2::new(area.left(), area.top() - scroll), Vec2::new(area.width(), home::BILLBOARD_H));
            let tex = bb.backdrop.as_ref().and_then(|img| self.art.texture(ui.ctx(), &key(service, &bb.item.id), img));
            let focus = match self.model.home.head.focus {
                Some(Focus::Billboard(b)) => Some(b),
                _ => None,
            };
            pressed = home::draw_billboard(ui, area, r, bb, tex, focus, self.model.billboard_remind());
        }
        let mut clicked = None;
        let mut retry = false;
        let mut relogin = None;
        let mut later = None;
        let mut switch = None;
        let mut remove = None;
        let mut arrow = None;
        // The 類型 button of a 節目 or 電影 page, and what the click on it or its menu did.
        let mut genre_btn: Option<(ServiceId, Rect)> = None;
        let mut genre_toggle = None;
        // The 2 buttons of the 按照語言瀏覽 page, and the click on one of them.
        let mut lang_btns: Vec<(crate::netflix_lang::Which, Rect)> = Vec::new();
        let mut lang_toggle = None;
        // The tab bar of a grid page (UX-NAV-DSN-GRID): the tab clicked, where the bar moved to,
        // and the layout line.
        let mut grid_hit: Option<(ServiceId, usize)> = None;
        let mut grid_move: Option<(ServiceId, f32)> = None;
        let mut grid_line: Option<String> = None;
        let empty = empty_text(self.model.nav.tab);
        let merged = self.model.merged_home() || self.model.merged_pages();
        let h = &self.model.home;
        for (line, y) in lines {
            if y > area.bottom() {
                break;
            }
            let p = ui.painter_at(area);
            match line {
                Line::Title(si) => {
                    // Plain text in the normal text colour (REQ-MSV-004, 062).
                    let service = h.sections[si].service;
                    // A genre or trait page (UX-DETAIL-LINKS): the heading is its name, with no
                    // service entries (profile, remove).
                    if self.model.nav.tab == Some(NavPage::Genre) {
                        let name = self.model.links.genre_name().unwrap_or_default();
                        p.text(Pos2::new(area.left() + edge, y + SECTION_H / 2.0 - 8.0), Align2::LEFT_CENTER, name, FontId::proportional(crate::theme::person::FONT_HEAD), Color32::WHITE);
                        continue;
                    }
                    // The 按照語言瀏覽 page (UX-NAV-LANG): the heading and 2 menu buttons.
                    if let Some(lang) = self.model.lang_view() {
                        use crate::netflix_lang::Which;
                        let cy = y + SECTION_H / 2.0 - 8.0;
                        let label = self.model.nav.tab.map_or("", NavPage::label);
                        let r = p.text(Pos2::new(area.left() + edge, cy), Align2::LEFT_CENTER, label, FontId::proportional(crate::theme::person::FONT_HEAD), Color32::WHITE);
                        let [kb, lb] = crate::netflix_lang::button_rects(r.right(), cy);
                        for (which, b, any) in [(Which::Kind, kb, !lang.kinds.is_empty()), (Which::Language, lb, !lang.languages().is_empty())] {
                            if any {
                                let open = lang.menu.map(|m| m.0) == Some(which);
                                if crate::netflix_lang::draw_button(ui, b, lang.label(which), open, which.name()).clicked() {
                                    lang_toggle = Some(which);
                                }
                                lang_btns.push((which, b));
                            }
                        }
                        continue;
                    }
                    // The 電影 and 影集 pages of a service that gives grid pages (UX-NAV-DSN-GRID):
                    // the heading is the name of the page, the tab bar is the line under it.
                    if let Some(grid) = h.head.grids.get(&service) {
                        let name = if grid.title.is_empty() { self.model.nav.tab.map_or("", NavPage::label) } else { grid.title.as_str() };
                        p.text(Pos2::new(area.left() + edge, y + SECTION_H / 2.0 - 8.0), Align2::LEFT_CENTER, name, FontId::proportional(crate::theme::person::FONT_HEAD), Color32::WHITE);
                        continue;
                    }
                    // The 節目 and 電影 pages of a service that gives genre pages (UX-NAV-GENRE):
                    // the heading is the name of the page with the 類型 button, no service name
                    // and no service entries.
                    if crate::browse_feed::is_feed_tab(self.model.nav.tab)
                        && let Some(feed) = h.head.feeds.get(&service)
                    {
                        let cy = y + SECTION_H / 2.0 - 8.0;
                        let label = self.model.nav.tab.map_or("", NavPage::label);
                        let r = p.text(Pos2::new(area.left() + edge, cy), Align2::LEFT_CENTER, label, FontId::proportional(crate::theme::person::FONT_HEAD), Color32::WHITE);
                        if !feed.genres.is_empty() {
                            use crate::theme::genre_menu as gm;
                            let b = Rect::from_min_size(Pos2::new(r.right() + gm::BTN_GAP, cy - gm::BTN_H / 2.0), Vec2::new(gm::BTN_W, gm::BTN_H));
                            if crate::browse_feed::draw_button(ui, b, feed.menu.is_some()).clicked() {
                                genre_toggle = Some(service);
                            }
                            genre_btn = Some((service, b));
                        }
                        continue;
                    }
                    let r = p.text(Pos2::new(area.left() + edge, y + SECTION_H / 2.0), Align2::LEFT_CENTER, service.label(), FontId::proportional(FONT_SECTION_TITLE), Color32::WHITE);
                    // The switch entry of this service (REQ-PRF-013): its own menu.
                    let mut x = r.right() + 16.0;
                    if self.profiles.supported(service) {
                        let name = self.profiles.current_name(service).unwrap_or("未選擇");
                        let b = Rect::from_min_size(Pos2::new(x, y + 4.0), Vec2::new(PROFILE_BUTTON_W, SECTION_H - 8.0));
                        if ui.put(b, egui::Button::new(format!("設定檔：{name}　切換"))).clicked() {
                            switch = Some(service);
                        }
                        x = b.right() + 12.0;
                    }
                    // M6: next to the profile entry.
                    let rb = svcset::remove_button(ui, x, y + 4.0, SECTION_H - 8.0);
                    if rb.clicked() {
                        remove = Some(service);
                    }
                }
                Line::Expired(si) => {
                    // The "登入已失效" bar (REQ-MSV-040, UX-RELOGIN-VISIBLE): plain grey, the
                    // plain service name only, with the button at its right end.
                    let sec = &h.sections[si];
                    let bar = Rect::from_min_size(Pos2::new(area.left() + edge, y + 4.0), Vec2::new((area.width() - 2.0 * edge).max(EXPIRED_BUTTON.x + 2.0 * EXPIRED_PAD), EXPIRED_BAR_BOX_H));
                    p.rect_filled(bar, EXPIRED_RADIUS, EXPIRED_BG);
                    p.rect_stroke(bar, EXPIRED_RADIUS, Stroke::new(1.0, EXPIRED_EDGE), StrokeKind::Inside);
                    let cy = bar.center().y;
                    let mut right = bar.right() - EXPIRED_PAD;
                    if browse_relogin::has_background_refresh(sec.service) {
                        // After a failed background update (REQ-MSV-085): 2 lines, 2 buttons.
                        let [l1, l2] = browse_relogin::expired_lines(sec.service);
                        p.text(Pos2::new(bar.left() + EXPIRED_PAD, cy - 11.0), Align2::LEFT_CENTER, l1, FontId::proportional(FONT_EXPIRED_TITLE), Color32::WHITE);
                        p.text(Pos2::new(bar.left() + EXPIRED_PAD, cy + 11.0), Align2::LEFT_CENTER, l2, FontId::proportional(FONT_EXPIRED_NOTE), DIM);
                        let lb = Rect::from_min_size(Pos2::new(right - 80.0, cy - EXPIRED_BUTTON.y / 2.0), Vec2::new(80.0, EXPIRED_BUTTON.y));
                        if ui.put(lb, egui::Button::new(egui::RichText::new(browse_relogin::BAR_LATER).size(FONT_RELOGIN_BUTTON))).clicked() {
                            later = Some(sec.service);
                        }
                        right = lb.left() - 12.0;
                    } else {
                        let t = p.text(Pos2::new(bar.left() + EXPIRED_PAD, cy), Align2::LEFT_CENTER, "登入已失效", FontId::proportional(FONT_EXPIRED_TITLE), Color32::WHITE);
                        let note = match sec.expired {
                            Some(Expired { fetched: Some(t) }) => format!("目錄取得時間 {}", catalog_cache::local_text(t)),
                            _ if self.model.rows_of(sec.service).is_empty() => format!("請重新登入 {}", sec.service.label()),
                            _ => String::new(),
                        };
                        if !note.is_empty() {
                            p.text(Pos2::new(t.right() + 16.0, cy), Align2::LEFT_CENTER, note, FontId::proportional(FONT_EXPIRED_NOTE), DIM);
                        }
                    }
                    let (bw, label) = if browse_relogin::has_background_refresh(sec.service) { (100.0, browse_relogin::BAR_RELOGIN) } else { (EXPIRED_BUTTON.x, "重新登入（L）") };
                    let b = Rect::from_min_size(Pos2::new(right - bw, cy - EXPIRED_BUTTON.y / 2.0), Vec2::new(bw, EXPIRED_BUTTON.y));
                    if ui.put(b, egui::Button::new(egui::RichText::new(label).size(FONT_RELOGIN_BUTTON))).clicked() {
                        relogin = Some(sec.service);
                    }
                    // The keyboard focus on the button (Up from the first row of the section).
                    if h.head.bar == Some(sec.service) && h.head.focus.is_none() {
                        p.rect_stroke(b.expand(2.0), RADIUS_TRANSIT_BUTTON, Stroke::new(crate::theme::home::FOCUS_W, ACCENT), StrokeKind::Outside);
                    }
                    expired_bars.push(format!("{}@{:.0},{:.0},{:.0},{:.0},btn={:.0},{:.0},{:.0},{:.0}", sec.service.name(), bar.left(), bar.top(), bar.width(), bar.height(), b.left(), b.top(), b.width(), b.height()));
                }
                Line::Tabs(si) => {
                    let service = h.sections[si].service;
                    if let Some(grid) = h.head.grids.get(&service) {
                        let bar = Rect::from_min_max(Pos2::new(area.left() + edge, y), Pos2::new(area.right() - edge, y + crate::theme::grid::TABS_H));
                        let out = crate::browse_grid::draw_tabs(ui, bar, grid);
                        if self.layout_log {
                            let rects: Vec<String> = out.rects.iter().map(|r| if *r == Rect::NOTHING { "-".to_string() } else { format!("{:.0},{:.0},{:.0},{:.0}", r.left(), r.top(), r.width(), r.height()) }).collect();
                            grid_line = Some(format!("[ui] layout grid tabs={} sel={} bar={:.0},{:.0},{:.0},{:.0} rects={}", grid.tabs.len(), grid.sel, bar.left(), bar.top(), bar.width(), bar.height(), rects.join(";")));
                        }
                        grid_hit = grid_hit.or(out.hit.map(|i| (service, i)));
                        grid_move = grid_move.or(out.x.map(|x| (service, x)));
                    }
                }
                Line::Status(si) => {
                    let r = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), SECTION_BOX_H));
                    // Loading and empty: one line under the title, so it shows even when only
                    // the top of the box is in view.
                    let line = |msg: &str| {
                        p.text(Pos2::new(area.left() + edge, y + 20.0), Align2::LEFT_CENTER, msg, FontId::proportional(FONT_SECTION_STATUS), DIM);
                    };
                    let sec = &h.sections[si];
                    match &sec.load {
                        Load::Loading => line("載入中…"),
                        Load::Failed(m) => {
                            let m = m.clone();
                            if error_box(ui, r, &m) {
                                retry = true;
                            }
                        }
                        // A grid page: loading until its first batch is there, then the text of its
                        // empty tab (REQ-UX-090 (7)).
                        Load::Ready => match h.head.grids.get(&sec.service) {
                            Some(g) if g.shown().is_some_and(|t| !t.loaded) => line("載入中…"),
                            Some(g) => line(&g.empty),
                            None => line(empty),
                        },
                    }
                }
                Line::Row(ri) => {
                    let rs = &h.rows[ri];
                    let mixed_row = h.mix.is_mixed(ri);
                    // A line of grid cards (UX-NAV-DSN-GRID) has no title: the cards start at its top.
                    let grid_row = rs.row.context == crate::browse_grid::GRID_CONTEXT;
                    if !grid_row {
                        // The merged home: the plain source name after the row name (REQ-MSV-072).
                        let row_title = if merged && !mixed_row { format!("{}　{}", rs.row.name, rs.service.label()) } else { rs.row.name.clone() };
                        // The row title (REQ-STY-003): at L, centred in its line, `ROW_TITLE_GAP` above the cards.
                        let tr = p.text(Pos2::new(area.left() + edge, y + band.row_title_h / 2.0), Align2::LEFT_CENTER, &row_title, FontId::proportional(band.font_row), Color32::WHITE);
                        titles.push(format!("{ri}@{:.0},{:.0},{:.0}", tr.left(), tr.top(), tr.height()));
                        // The row count is test information: only with `NFVIEW_UI_LAYOUT=1` (REQ-UX-066).
                        if self.layout_log {
                            p.text(Pos2::new(area.right() - edge, y + band.row_title_h / 2.0), Align2::RIGHT_CENTER, format!("#{}  {}/{}", rs.row.rank, rs.row.items.len(), rs.row.length), FontId::proportional(FONT_ROW_COUNT), DIM);
                        }
                    }
                    let ty = if grid_row { y } else { y + band.row_title_h + crate::theme::home::ROW_TITLE_GAP };
                    row_tops.push(format!("{ri}@{ty:.0}"));
                    let cw = rs.row.context == CONTINUE;
                    // The animated first column (UX-SMOOTH-SCROLL): from its whole part on, the
                    // first card moved left by the rest (cut at the page edge).
                    let step = tile.x + gap;
                    let c = match self.scroll.rows.get_mut(ri) {
                        Some(a) => {
                            a.follow(rs.left as f32);
                            if self.layout_log
                                && let Some(f) = a.frame(now)
                            {
                                eprintln!("{}", crate::browse_scroll::log_line(&format!("row={ri}"), f, step));
                            }
                            a.pos(now).max(0.0)
                        }
                        None => rs.left as f32,
                    };
                    let first = c.floor() as usize;
                    let mut x = area.left() + edge - (c - first as f32) * step;
                    for ci in first..rs.row.items.len() {
                        if x > area.right() {
                            break;
                        }
                        let r = Rect::from_min_size(Pos2::new(x, ty), tile);
                        // One focus: not on a card while it is on a "重新登入" button.
                        let focused = h.head.focus.is_none() && h.head.bar.is_none() && ri == h.focus && ci == rs.col;
                        let t = &rs.row.items[ci];
                        let svc = rs.service_at(ci);
                        let bar = self.model.card_progress(svc, t, cw, false).0.map(|w| w.0);
                        if let Some(f) = bar.filter(|_| self.layout_log && r.right() <= area.right()) {
                            let b = home::progress_rect(r);
                            bars.push(format!("{ri}:{ci}@{:.1},{:.1},{:.1},{:.1}:{:.1}:{f:.3}", b.left(), b.top(), b.width(), b.height(), b.width() * f.clamp(0.0, 1.0)));
                        }
                        if focused {
                            focus_ring = Some(r);
                        }
                        let (resp, title_kind) = Self::tile(&mut self.art, ui, area, r, svc, t, bar, focused, Some(band.radius_card), egui::Id::unique(("tile", ri, ci)));
                        if r.right() <= area.right() && r.left() >= area.left() {
                            card_titles[title_kind as usize] += 1;
                        }
                        // The source name on every card of a merged row, also a card cut by the page edge (the painter is clipped).
                        if mixed_row {
                            home::source_tag(&p, r, svc);
                        }
                        if resp.clicked() {
                            clicked = Some((ri, ci));
                        }
                        // The right-click menu of the card (REQ-UX-074); not a click.
                        let target = || CtxTarget::Card { service: svc, item: t.clone(), at: CardAt::Home(ri, ci) };
                        if ui.is_enabled()
                            && resp.secondary_clicked()
                            && let Some(p) = resp.interact_pointer_pos()
                        {
                            self.ctx_right = Some((target(), p));
                        }
                        if focused && ui.is_enabled() && area.intersects(r) {
                            self.ctx_focus = Some((target(), r.intersect(area)));
                        }
                        if hover_ok && resp.hovered() {
                            under = Some(home::Hover { row: ri, col: ci, service: svc, item: t.clone(), cw, tile: r, since: now, open: None, full: false });
                        }
                        if let Some(n) = home::rank_of(&rs.row.context, ci) {
                            home::draw_rank(&p, r, n);
                        }
                        x += step;
                    }
                    // A Disney+ tab not read yet, empty or failed (UX-MERGED-PAGES): a grey line.
                    if let Some(note) = self.model.tab_row_note(ri) {
                        p.text(Pos2::new(area.left() + edge, ty + tile.y / 2.0), Align2::LEFT_CENTER, note, FontId::proportional(FONT_ROW_PLACEHOLDER), DIM);
                    }
                    // A next page on its way shows nothing at the row end (REQ-BRW-013).
                    if x <= area.right() && rs.failed && !rs.loading {
                        let r = Rect::from_min_size(Pos2::new(x, ty), tile);
                        p.rect_filled(r, band.radius_card, ROW_PLACEHOLDER_BG);
                        p.text(r.center(), Align2::CENTER_CENTER, "載入失敗，按 → 重試", FontId::proportional(FONT_ROW_PLACEHOLDER), DIM);
                    }
                    // Row arrows (UX-HOME, REQ-UX-003), after the tiles so they take the click.
                    let row = Rect::from_min_max(Pos2::new(area.left(), y), Pos2::new(area.right(), y + if grid_row { h.grid_h } else { row_h })).intersect(area);
                    let band = Rect::from_min_size(Pos2::new(area.left(), ty), Vec2::new(area.width(), tile.y));
                    if !grid_row {
                        self.flick.rows.push((ri, band.intersect(area)));
                    }
                    let vis = h.vis_cols.max(1);
                    // The right arrow also shows at the last loaded card while the service has
                    // more (REQ-BRW-013). A line of grid cards does not move sideways.
                    let (can_l, can_r) = (rs.left > 0, rs.left + vis < rs.row.items.len() || (rs.next.is_some() && !rs.failed));
                    if !grid_row && let Some(right) = home::row_arrows(ui, row, band, can_l, can_r, egui::Id::unique(("row-arrow", ri))) {
                        arrow = Some((ri, right));
                    }
                }
            }
        }
        ui.set_clip_rect(clip);
        // The open 類型 menu, over the rows (UX-NAV-GENRE).
        let mut genre_pick = None;
        let mut genre_close = false;
        let mut genre_line = None;
        if let Some((service, b)) = genre_btn
            && let Some(feed) = self.model.home.head.feeds.get(&service)
        {
            if self.layout_log {
                let items: Vec<String> = (0..feed.genres.len()).filter(|_| feed.menu.is_some()).map(|i| crate::browse_feed::item_rect(b, i)).map(|r| format!("{:.0},{:.0},{:.0},{:.0}", r.left(), r.top(), r.width(), r.height())).collect();
                genre_line = Some(format!("[ui] layout genre button={:.0},{:.0},{:.0},{:.0} genres={} open={} items={}", b.left(), b.top(), b.width(), b.height(), feed.genres.len(), feed.menu.is_some(), items.join(";")));
            }
            if let Some(sel) = feed.menu {
                match crate::browse_feed::draw_menu(ui, b, &feed.genres, sel) {
                    Some(crate::browse_feed::MenuHit::Pick(i)) => genre_pick = Some((service, i)),
                    Some(crate::browse_feed::MenuHit::Close) => genre_close = true,
                    None => {}
                }
            }
        }
        if let Some(line) = genre_line {
            self.layout("genre", line);
        }
        // The open menu of the 按照語言瀏覽 page, over the cards (UX-NAV-LANG).
        let mut lang_pick = None;
        let mut lang_close = false;
        let mut lang_line = None;
        if let Some(lang) = self.model.lang_view() {
            let rect = |w: crate::netflix_lang::Which| lang_btns.iter().find(|(x, _)| *x == w).map(|(_, r)| *r);
            if self.layout_log {
                let f = |r: Option<Rect>| r.map_or("-".to_string(), |r| format!("{:.0},{:.0},{:.0},{:.0}", r.left(), r.top(), r.width(), r.height()));
                let items: Vec<String> = lang.menu.and_then(|(w, _)| rect(w).map(|b| (0..lang.names(w).len()).map(|i| crate::browse_feed::item_rect(b, i)).map(|r| f(Some(r))).collect())).unwrap_or_default();
                lang_line = Some(format!(
                    "[ui] layout lang kind={} language={} open={} items={} cards={} cols={vis}",
                    f(rect(crate::netflix_lang::Which::Kind)),
                    f(rect(crate::netflix_lang::Which::Language)),
                    lang.menu.map_or("none", |m| m.0.name()),
                    items.join(";"),
                    lang.items.len()
                ));
            }
            if let Some((which, hl)) = lang.menu
                && let Some(b) = rect(which)
            {
                let shown = if which == crate::netflix_lang::Which::Kind { Some(lang.kind) } else { lang.language };
                match crate::netflix_lang::draw_menu(ui, b, &lang.names(which), hl, shown) {
                    Some(crate::browse_feed::MenuHit::Pick(i)) => lang_pick = Some((which, i)),
                    Some(crate::browse_feed::MenuHit::Close) => lang_close = true,
                    None => {}
                }
            }
        }
        if let Some(line) = lang_line {
            self.layout("lang", line);
        }
        if let Some(w) = lang_toggle {
            self.model.lang_menu_toggle(w, now);
        }
        if let Some((w, i)) = lang_pick {
            self.model.lang_pick(w, i, now);
        }
        if lang_close && lang_pick.is_none() && lang_toggle.is_none() {
            self.model.lang_menu_close("click", now);
        }
        if let Some(line) = grid_line {
            self.layout("grid", line);
        }
        if let Some((s, x)) = grid_move {
            self.model.grid_tabs_move(s, x);
        }
        if let Some((s, i)) = grid_hit {
            self.model.grid_select(s, i, now);
        }
        if let Some(s) = switch_hit {
            self.model.switch_to(s, now);
        }
        if let Some(f) = filter_hit {
            self.model.set_list_filter(f, now);
        }
        if let Some(s) = genre_toggle {
            self.model.feed_menu_toggle(s, now);
        }
        if let Some((s, i)) = genre_pick {
            self.model.feed_menu_pick(s, i, now);
        }
        if genre_close && genre_pick.is_none() && genre_toggle.is_none() {
            self.model.feed_menu_close("click", now);
        }
        if self.layout_log {
            // Tile size, and the top of the tiles of each row in view (for `hover=` and `tap=`).
            // Then the band values (REQ-STY-003), the row titles (x, y, height) and the progress
            // bars of the cards in view (REQ-STY-004).
            let peek = (win_w - edge - vis as f32 * (tile.x + gap)) / tile.x;
            let x0 = area.left() + edge;
            let line = format!(
                "[ui] layout home tile={:.1}x{:.1} ratio={:.3} cols={vis} peek={peek:.2} x0={x0:.0} step={:.1} rows={} band={} radius={:.0} gap={gap:.0} row_gap={:.0} title_gap={:.0} title_font={:.0} titles={}",
                tile.x,
                tile.y,
                tile.x / tile.y,
                tile.x + gap,
                row_tops.join(","),
                band.band,
                band.radius_card,
                crate::theme::home::ROW_GAP,
                crate::theme::home::ROW_TITLE_GAP,
                band.font_row,
                titles.join(",")
            );
            self.layout("home", line);
            self.layout("card-title", format!("[ui] layout card-title none={} logo={} text={}", card_titles[0], card_titles[1], card_titles[2]));
            let c = |c: Color32| rgba(c);
            if !expired_bars.is_empty() {
                self.layout("expired", format!("[ui] layout expired bars={} bg={} edge={}", expired_bars.join(";"), c(EXPIRED_BG), c(EXPIRED_EDGE)));
            }
            self.layout("progress", format!("[ui] layout progress track={} watched={} bars={}", c(crate::theme::home::TRACK), c(crate::theme::home::WATCHED), if bars.is_empty() { "-".to_string() } else { bars.join(",") }));
            let f = focus_ring.map_or("-".to_string(), |r| format!("{:.0},{:.0},{:.0},{:.0} ring={:.0}:{} radius={:.0}", r.left(), r.top(), r.width(), r.height(), crate::theme::home::FOCUS_W, c(crate::theme::home::FOCUS), band.radius_card));
            self.layout("focus-tile", format!("[ui] layout focus tile={f}"));
        }
        // The card a details page opens from and closes to (UX-DETAIL-ANIM): the open card and
        // its tile, else the tile, else the tile with the keyboard focus. Taken before
        // `hover_card`, which closes the card of a press. Not under a details page.
        // A genre page (a `Home` entry of the stack) has no card to open from: centre scale (REQ-UX-088 (4)).
        let hint = (self.model.page() != PageKind::Details && !self.model.links.is_genre_at(self.model.stack.len()))
            .then(|| match (self.card_rect, self.hover.as_ref().map(|h| h.tile)) {
                (Some(c), Some(t)) => Some(crate::browse_anim::Hint { from: c, to: t }),
                (None, Some(t)) => Some(crate::browse_anim::Hint { from: t, to: t }),
                _ => focus_ring.map(|r| crate::browse_anim::Hint { from: r, to: r }),
            })
            .flatten();
        self.model.anim.set_hint(hint);
        let mut card = self.hover_card(ui.ctx(), area, under, hover_ok, now);
        if self.card_eats(ui.ctx(), now) {
            // A click on the growing card: no tile, billboard or row arrow under it.
            (clicked, pressed, arrow) = (None, None, None);
        }
        if self.flick.no_click {
            // A drag ended, or the press stopped a fling: no click (REQ-UX-069).
            (clicked, pressed, arrow, card) = (None, None, None, None);
        }
        if let Some(b) = pressed {
            self.model.billboard_press(b, now);
        }
        if let Some((service, item, b)) = card {
            self.model.card_press(service, item, b, now);
        }
        if let Some((ri, right)) = arrow {
            self.model.row_page(ri, right, now);
            // One page moves in `PAGE` (UX-SMOOTH-SCROLL).
            if let (Some(a), Some(r)) = (self.scroll.rows.get_mut(ri), self.model.home.rows.get(ri)) {
                a.scroll_to(r.left as f32, crate::theme::scroll::PAGE, now);
            }
        }
        if retry {
            self.model.retry("click", now);
        }
        if let Some(s) = later {
            self.model.bar_later(s);
        }
        if let Some(s) = relogin {
            self.model.open_relogin(s, None, now);
        }
        if let Some((r, c)) = clicked {
            self.model.click_home(r, c, now);
        }
        if switch.is_some() {
            self.open_profiles(switch);
        }
        if remove.is_some() {
            self.open_set(remove, now);
        }
        // A genre page (UX-DETAIL-LINKS), the 節目 and 電影 pages (UX-NAV-GENRE): more rows when
        // the view reaches the last row.
        self.model.genre_check(now);
        self.model.feed_check(now);
        self.model.grid_check(now);
    }

    /// Returns whether the text field has the keyboard focus.
    fn draw_search(&mut self, ui: &mut egui::Ui, area: Rect, now: Instant) -> bool {
        let field = Rect::from_min_size(Pos2::new(area.left() + MARGIN, area.top() + 16.0), Vec2::new((area.width() - 2.0 * MARGIN).min(SEARCH_FIELD_MAX_W), SEARCH_FIELD_H));
        let mut text = self.model.search.text.clone();
        let resp = ui.put(field, egui::TextEdit::singleline(&mut text).hint_text("輸入片名（中文或英文）").font(FontId::proportional(FONT_SEARCH_FIELD)));
        if resp.changed() {
            self.model.search_edit(text, now);
        }
        // Under the details page (a disabled `ui`), the field keeps the focus it had.
        let on_field = self.model.search.focus.is_none() && self.model.search.filter_focus.is_none();
        match (on_field, ui.is_enabled(), resp.has_focus()) {
            (true, true, false) => resp.request_focus(),
            (false, true, true) => resp.surrender_focus(),
            _ => {}
        }
        let mut res = Rect::from_min_max(Pos2::new(area.left(), field.bottom() + 16.0), area.max);
        // The filter of the merged list (UX-MERGED-LIST): a strip under the text field.
        let mut filter_hit = None;
        if self.model.search.filter_shown() && !self.model.search.groups.is_empty() {
            let strip = Rect::from_min_size(res.min, Vec2::new(res.width(), crate::theme::switch::STRIP_H));
            let labels: Vec<&str> = crate::merge::ListFilter::ALL.iter().map(|f| f.label()).collect();
            let at = |f: crate::merge::ListFilter| crate::merge::ListFilter::ALL.iter().position(|x| *x == f);
            let (hit, rects) = crate::browse_switch::draw_pill(ui, strip, res.left() + MARGIN, &labels, at(self.model.list_filter), self.model.search.filter_focus.and_then(at), "list-filter");
            filter_hit = hit.map(|i| crate::merge::ListFilter::ALL[i]);
            if self.layout_log {
                let rs: Vec<String> = rects.iter().map(|r| format!("{:.0},{:.0},{:.0},{:.0}", r.left(), r.top(), r.width(), r.height())).collect();
                self.layout("filter", format!("[ui] layout filter page=search sel={} strip={:.0},{:.0},{:.0},{:.0} rects={}", at(self.model.list_filter).unwrap_or(0), strip.left(), strip.top(), strip.width(), strip.height(), rs.join(";")));
            }
            res = Rect::from_min_max(Pos2::new(res.left(), strip.bottom()), res.max);
        }
        if let Some(f) = filter_hit {
            self.model.set_list_filter(f, now);
        }
        let s = &mut self.model.search;
        s.cols = (((res.width() - 2.0 * MARGIN + GAP) / (TILE_W + GAP)) as usize).max(1);
        if s.groups.is_empty() {
            status(ui, res, "輸入文字後自動搜尋");
            return resp.has_focus();
        }
        // Scroll on until the focused row fits (lines have different heights).
        let y0 = res.top() + 8.0;
        if let Some((g, i)) = s.focus {
            let target = SLine::Row(g, i / s.cols);
            if let Some(ti) = search_all(s).iter().position(|l| *l == target) {
                s.top = s.top.min(ti);
                while s.top < ti && search_lines(s, y0).iter().find(|(l, _)| *l == target).is_some_and(|&(_, y)| y + SEARCH_ROW_H > res.bottom()) {
                    s.top += 1;
                }
            }
        }
        let (mut open, mut retry) = (None, false);
        let s = &self.model.search;
        let shown = s.shown();
        let merged = s.merged;
        let left = res.left() + MARGIN;
        for (line, y) in search_lines(s, y0) {
            if y > res.bottom() {
                break;
            }
            let p = ui.painter_at(res);
            match line {
                SLine::Title(g) => {
                    // Plain text in the normal text colour, like a home section (REQ-MSV-012, 062).
                    p.text(Pos2::new(left, y + SECTION_H / 2.0), Align2::LEFT_CENTER, shown[g].service.label(), FontId::proportional(FONT_SEARCH_GROUP_TITLE), Color32::WHITE);
                }
                SLine::Status(g) => {
                    let grp = &shown[g];
                    let cy = y + SEARCH_STATUS_H / 2.0 - 4.0;
                    match &grp.load {
                        Load::Loading => {
                            p.text(Pos2::new(left, cy), Align2::LEFT_CENTER, "搜尋中…", FontId::proportional(FONT_SEARCH_STATUS), DIM);
                        }
                        Load::Ready => {
                            p.text(Pos2::new(left, cy), Align2::LEFT_CENTER, "沒有結果", FontId::proportional(FONT_SEARCH_STATUS), DIM);
                        }
                        Load::Failed(m) => {
                            // REQ-MSV-011: name the failed service; F5 or the button retries.
                            let msg = format!("{} 搜尋失敗（{m}）。按 F5 重試。", grp.service.label());
                            let r = p.text(Pos2::new(left, cy), Align2::LEFT_CENTER, msg, FontId::proportional(FONT_SEARCH_STATUS), Color32::WHITE);
                            let b = Rect::from_min_size(Pos2::new(r.right() + 16.0, cy - 16.0), Vec2::new(80.0, 32.0));
                            if ui.put(b, egui::Button::new("重試")).clicked() {
                                retry = true;
                            }
                        }
                    }
                }
                SLine::Row(g, r) => {
                    let grp = &shown[g];
                    for (i, &(svc, item)) in grp.results.iter().enumerate().skip(r * s.cols).take(s.cols) {
                        let t = Rect::from_min_size(Pos2::new(left + (i % s.cols) as f32 * (TILE_W + GAP), y), Vec2::new(TILE_W, TILE_H));
                        let focused = s.focus == Some((g, i));
                        let (resp, _) = Self::tile(&mut self.art, ui, res, t, svc, item, progress(item), focused, None, egui::Id::unique(("result", g, i)));
                        // The source name on every card of the merged list (REQ-MSV-074).
                        if merged {
                            home::source_tag(&p, t, svc);
                        }
                        if resp.clicked() {
                            open = Some((g, i));
                        }
                        // The right-click menu of the result (REQ-UX-074); not a click.
                        let target = || CtxTarget::Card { service: svc, item: item.clone(), at: CardAt::Search(g, i) };
                        if ui.is_enabled()
                            && resp.secondary_clicked()
                            && let Some(p) = resp.interact_pointer_pos()
                        {
                            self.ctx_right = Some((target(), p));
                        }
                        if focused && ui.is_enabled() && res.intersects(t) {
                            self.ctx_focus = Some((target(), t.intersect(res)));
                        }
                    }
                }
            }
        }
        if retry {
            self.model.retry("click", now);
        }
        if let Some(f) = open {
            self.open_result(f, now);
        }
        resp.has_focus()
    }

    /// The person page (UX-DETAIL-LINKS, REQ-UX-087 (1), `docs/design/UX-DETAIL-LINKS.md` 3): the
    /// person's name, then the titles in a grid of tiles like the search results, in the order
    /// the service gives them. A click or `Enter` opens the title's details page over this page.
    fn draw_person(&mut self, ui: &mut egui::Ui, area: Rect, now: Instant) {
        use crate::theme::person::{FONT_HEAD, HEAD_GAP, HEAD_H, HEAD_TOP};
        let Some(p) = self.model.links.persons.last_mut() else { return };
        let left = area.left() + MARGIN;
        let head = Rect::from_min_size(Pos2::new(left, area.top() + HEAD_TOP), Vec2::new(area.width() - 2.0 * MARGIN, HEAD_H));
        let mut job = egui::text::LayoutJob::simple_singleline(p.name.clone(), FontId::proportional(FONT_HEAD), Color32::WHITE);
        job.wrap = egui::text::TextWrapping::truncate_at_width(head.width().max(40.0));
        let g = ui.fonts_mut(|f| f.layout_job(job));
        ui.painter_at(area).galley(Pos2::new(head.left(), head.center().y - g.size().y / 2.0), g, Color32::WHITE);
        let res = Rect::from_min_max(Pos2::new(area.left(), head.bottom() + HEAD_GAP), area.max);
        p.cols = (((res.width() - 2.0 * MARGIN + GAP) / (TILE_W + GAP)) as usize).max(1);
        p.view_lines = ((res.height() / SEARCH_ROW_H).floor() as usize).max(1);
        p.show_focus();
        if p.items.is_empty() {
            status(ui, res, "沒有內容");
            return;
        }
        let service = p.service;
        let mut open = None;
        for line in p.top..p.lines() {
            let y = res.top() + (line - p.top) as f32 * SEARCH_ROW_H;
            if y > res.bottom() {
                break;
            }
            for i in line * p.cols..((line + 1) * p.cols).min(p.items.len()) {
                let t = Rect::from_min_size(Pos2::new(left + (i % p.cols) as f32 * (TILE_W + GAP), y), Vec2::new(TILE_W, TILE_H));
                let focused = p.focus == i;
                let (resp, _) = Self::tile(&mut self.art, ui, res, t, service, &p.items[i], progress(&p.items[i]), focused, None, egui::Id::unique(("person-tile", i)));
                if resp.clicked() {
                    open = Some(i);
                }
            }
        }
        if self.layout_log {
            let line = format!("[ui] layout person items={} cols={} lines={} top={} tile={:.0}x{:.0} gap={:.0} head={:.0},{:.0},{:.0},{:.0}", p.items.len(), p.cols, p.lines(), p.top, TILE_W, TILE_H, GAP, head.left(), head.top(), head.width(), head.height());
            self.layout("person", line);
        }
        if let Some(i) = open {
            self.model.person_click(i, now);
        }
    }

    /// A click on search result `f`: focus it and open its details.
    fn open_result(&mut self, f: (usize, usize), now: Instant) {
        self.model.search.focus = Some(f);
        self.model.search.filter_focus = None;
        if let Some((service, t)) = self.model.search.result(f) {
            self.model.open_details(service, t, now);
        }
    }

    /// A right-click menu may open: the page of the browse window, nothing over it
    /// (REQ-UX-073: not under the profile menu, the service screens, the re-login screen, the
    /// 瀏覽 menu, the next-episode transition, the loading screen of a direct play, a start or
    /// the player).
    fn menu_ok(&self) -> bool {
        self.browsing()
            && !self.direct_wait()
            && self.flow.transit.is_none()
            && self.profiles.menu.is_none()
            && self.set.dialog.is_none()
            && self.settings_ui.is_none()
            && self.accounts_ui.is_none()
            && self.model.relogin.is_none()
            && self.model.nav.menu.is_none()
    }

    /// The items of the menu of `t` (REQ-UX-074, 075): each one an existing function.
    /// `mylist` only when the service can change my list, its text by the current state.
    fn context_items(&self, t: &CtxTarget) -> Vec<crate::context_menu::Item> {
        use crate::context_menu::Item;
        match t {
            CtxTarget::Card { service, item, .. } => {
                let mut v = vec![Item::new("play", "播放"), Item::new("details", "詳細資料")];
                // The REQ-UX-074 (c) texts: the remove text names the list (the button says
                // only 移除 next to the list icon).
                if let Some(b) = self.model.list_button(&key(*service, &item.id)) {
                    v.push(Item::new("mylist", if b.in_list { "從我的清單移除" } else { home::LIST_ADD }));
                }
                v
            }
            CtxTarget::Episode(_) => vec![Item::new("play", "播放這一集")],
        }
    }

    /// The right-click menu after the page was drawn: open it on a right click or on the menu
    /// key, draw it, run the item clicked (UX-CONTEXT-MENU-BROWSE).
    fn context_frame(&mut self, screen: Rect, now: Instant) {
        let ok = self.menu_ok();
        if let Some((t, p)) = self.ctx_right.take().filter(|_| ok) {
            let items = self.context_items(&t);
            let at = if matches!(t, CtxTarget::Episode(_)) { "episode" } else { "card" };
            self.ctxmenu.open(&self.ctx, at, items, p, screen, false, t);
        }
        if self.ctxmenu.take_key_open()
            && ok
            && let Some((t, r)) = self.ctx_focus.take()
        {
            let items = self.context_items(&t);
            let at = if matches!(t, CtxTarget::Episode(_)) { "episode" } else { "card" };
            self.ctxmenu.open(&self.ctx, at, items, r.min, screen, true, t);
        }
        if let Some((t, code)) = self.ctxmenu.draw(&self.ctx) {
            self.context_pick(t, code, now);
        }
        self.ctxmenu.end_frame(&self.ctx);
    }

    /// Run item `code` of the menu of `t`: the same function as its existing button or key.
    fn context_pick(&mut self, t: CtxTarget, code: &str, now: Instant) {
        match (t, code) {
            // The play and 我的清單 buttons of the open card (REQ-UX-004, 007).
            (CtxTarget::Card { service, item, .. }, "play") => self.model.card_press(service, item, home::CardHit::Play, now),
            (CtxTarget::Card { service, item, .. }, "mylist") => self.model.card_press(service, item, home::CardHit::MyList, now),
            // A click on the card (REQ-BRW-020); the same title when the row changed since.
            (CtxTarget::Card { service, item, at }, "details") => {
                let same = match at {
                    CardAt::Home(r, c) => self.model.home.rows.get(r).and_then(|x| x.row.items.get(c)).is_some_and(|x| x.id == item.id),
                    CardAt::Search(g, i) => self.model.search.result((g, i)).is_some_and(|(_, x)| x.id == item.id),
                };
                match at {
                    CardAt::Home(r, c) if same => self.model.click_home(r, c, now),
                    CardAt::Search(g, i) if same => self.open_result((g, i), now),
                    _ => self.model.open_details(service, item, now),
                }
            }
            // A click on the episode (REQ-BRW-022).
            (CtxTarget::Episode(i), "play") => self.model.request_play(Some(i), now),
            _ => {}
        }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if matches!(self.mode, Mode::Playing(_) | Mode::External(_)) && !self.popup() { ui::CLEAR } else { BG.to_normalized_gamma_f32() }
    }

    /// Also while the window is hidden (minimized or covered): then eframe runs no `ui`, but
    /// this still runs on a repaint request (the Ctrl-C / SIGTERM handler sends one), so the
    /// window still closes, after a play is finished (DEF-BROWSE-SIGTERM,
    /// DEF-PLAY-SIGTERM-HIDDEN).
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.check_interrupt(Instant::now());
        self.poll_external(Instant::now());
        // A finished download is put in place on the browse screen, not while a play runs.
        if self.upd.tick(!matches!(self.mode, Mode::Browse), &crate::update::Updater::replace_self) {
            self.ctx.request_repaint();
        }
    }

    /// The window closes (Ctrl-C, `Q`, or the window manager): no engine may be left running.
    fn on_exit(&mut self) {
        let now = Instant::now();
        if let Some(w) = &mut self.winstate {
            w.flush();
        }
        self.cancel_start("exit", now);
        // Before `end_play`, which drops any mode but `Playing`.
        self.end_external("exit", now);
        self.popup_close("exit", now);
        self.end_play("exit");
        self.popup_sync(now);
        self.join_pending();
    }

    /// `tap=` input (`run_script`): one group per frame, ahead of the frame's own input.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if self.profiles.pin_open() {
            profile::strip_text(&mut raw.events);
        }
        if let Some(group) = self.inject.pop_front() {
            raw.events.extend(group);
            ctx.request_repaint();
        }
        // The edges of the window go before everything (REQ-UX-102).
        edge_resize(&mut self.chrome, ctx, raw, !matches!(self.mode, Mode::External(_)), self.layout_log);
        // The right-click menu: presses outside it, the window focus, the wheel.
        self.ctxmenu.raw_input(&mut raw.events);
        // The player's right-click menu (UX-CONTEXT-MENU-PLAYER); no menu open: no change.
        if !self.popup()
            && let Mode::Playing(p) = &mut self.mode
        {
            p.player.raw_input(raw);
        }
        // `Tab` on the details page and an open card moves the app's focus (UX-MYLIST): egui
        // does not see it, so it puts no focus of its own on a widget. Not under the
        // right-click menu (it takes all keys).
        if self.browsing() && !self.direct_wait() && self.flow.transit.is_none() && !self.ctxmenu.is_open() && (self.model.page() == PageKind::Details || self.card_full()) {
            raw.events.retain(|e| match e {
                Event::Key { key: Key::Tab, pressed, modifiers, .. } if !modifiers.ctrl && !modifiers.alt && !modifiers.command => {
                    if *pressed {
                        self.tabs.push(modifiers.shift);
                    }
                    false
                }
                _ => true,
            });
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        crate::theme::log_window_inner(ui.ctx());
        let mut now = Instant::now();
        self.chrome_frame(frame);
        let on = self.window_screen();
        if let Some(w) = &mut self.winstate {
            // A new screen with a window state of its own: `restore` must not ask for another size.
            if let Some(s) = w.frame(&self.ctx, on, now) {
                self.restore = self.restore.take().and_then(|r| r.for_screen(&s));
            }
        }
        let waited = self.direct_wait();
        for d in self.loader.poll() {
            // A home or a page update that came: its events are read again (REQ-UX-089).
            let sync = match (&d.job, &d.reply) {
                (Job::Home(s) | Job::Relogin(s), Reply::Home(Ok(_))) | (Job::PageUpdate { service: s, .. }, Reply::PageUpdate(Ok(_))) => Some(*s),
                _ => None,
            };
            self.model.apply(d, now);
            if let Some(s) = sync {
                self.sync_events(s, now);
                self.sync_notify(s, now);
            }
        }
        self.page_timers(now);
        self.yt_poll(now);
        // The details of a direct play failed: their page shows the error (`billboard_play_check`).
        if waited && !self.direct_wait() {
            self.loading_hide("error", now);
        }
        self.run_script(now);
        self.chrome_keys(now);
        self.poll_start(frame.wgpu_render_state(), now);
        // X11 restore after fullscreen (B3-PLAY review N1). It goes on while a retry starts and
        // after it (G7-RETRY review N2): the player itself is not in fullscreen then.
        if let Some(r) = &mut self.restore
            && !r.poll(&self.ctx, now)
        {
            self.restore = None;
        }
        self.popup_frame(frame, now);
        // The engine finish of a play that ended took a while.
        now = Instant::now();
        if !self.popup()
            && let Mode::Playing(p) = &mut self.mode
        {
            match p.player.update(ui, frame) {
                ui::PlayerState::Running => {
                    edge_cursor(&self.chrome, &self.ctx);
                    #[cfg(windows)]
                    crate::platform::windows::snap::set(None);
                    self.flush();
                    if let Some((t, _)) = self.script.front() {
                        self.ctx.request_repaint_after((self.t0 + *t).saturating_duration_since(now));
                    }
                    return;
                }
                ui::PlayerState::Closed(via) => {
                    self.end_play(via);
                    // The engine finish took a while: the next start (UX-NEXT) logs after it.
                    now = Instant::now();
                }
                ui::PlayerState::Retry => self.retry_play(now),
                ui::PlayerState::Reopen => self.reopen_play(now),
                ui::PlayerState::NextStage => self.next_stage(now),
            }
        }
        self.check_interrupt(now);
        if matches!(self.mode, Mode::External(_)) {
            #[cfg(windows)]
            crate::platform::windows::snap::set(None);
            return self.external_frame(ui, now);
        }
        self.sync_profiles(now);
        if let Some(e) = self.model.next_failed.take()
            && self.flow.transit.is_some()
        {
            self.transit_fail(format!("下一季的集數沒有載入（{e}）"), now);
        }
        // The right-click menu takes the keys first (REQ-UX-073).
        let can = self.menu_ok();
        if !can {
            self.ctxmenu.close(crate::context_menu::Reason::Focus);
        }
        if let Some((t, code)) = self.ctxmenu.keys(&self.ctx, can) {
            self.context_pick(t, code, now);
        }
        self.ctx_right = None;
        self.ctx_focus = None;
        self.scrolled_input(now);

        self.art.frame += 1;
        self.art.loading = 0;
        self.art.shown = 0;
        self.card_frame = false;
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, BG);
        let bar = Rect::from_min_max(full.min, Pos2::new(full.right(), full.top() + TOP_BAR));
        let area = Rect::from_min_max(Pos2::new(full.left(), bar.bottom()), full.max);
        self.chrome_bar(ui, bar);
        let transit = self.flow.transit.is_some();
        // The loading screen of a start (REQ-UX-070): drawn below instead of the page.
        let starting = self.starting_screen();
        if transit {
            // Instead of the page: no details page, no episode list (REQ-UX-035).
            self.transit_frame(ui, full, now);
        } else if starting {
        } else if self.profiles.menu.is_some() {
            // The full-screen profile menu (REQ-UX-040) instead of the page.
            let art = &mut self.art;
            let mut avatar = |ctx: &egui::Context, service: ServiceId, p: &Profile| {
                let url = p.avatar.as_ref()?;
                // Picture key from the URL hash: no profile id in the poster cache names.
                let key = TitleKey::new(service, format!("avatar-{}", crate::catalog::profile_hash(url)));
                art.texture(ctx, &key, &Image { url: url.clone(), width: 320, height: 320 })
            };
            if let Some(c) = profile::draw(ui, full, &mut self.profiles, &mut avatar) {
                if c == profile::Click::Settings {
                    self.profiles.close();
                    self.open_settings();
                } else {
                    profile::click(&mut self.profiles, c);
                }
            }
            self.sync_profiles(now);
        } else if self.accounts_ui.is_some() {
            // The account hub (UX-ACCOUNT-HUB), full screen like the settings screen.
            self.accounts_poll();
            if let Some(h) = self.accounts_ui.as_mut()
                && let Some(hit) = acct::draw(ui, full, h)
            {
                let a = h.hit(hit);
                self.accounts_act(a, now);
            }
        } else if let Some(sc) = self.settings_ui {
            // The settings screen (UX-MERGED-MODE), full screen like the profile menu.
            let a = bset::draw(ui, full, &sc, self.model.view_mode);
            self.settings_act(a);
        } else if self.set.dialog.is_some() {
            // The remove and add screens (M6), full screen like the profile menu.
            if let Some(c) = svcset::draw(ui, full, &self.set) {
                let c = self.set.click(c);
                self.apply_change(c, now);
            }
        } else {
            let relogin = self.model.relogin.is_some();
            // The details page is a panel over the page it was opened from (REQ-UX-010): that
            // page is drawn first, as it is, and takes no input.
            let page = self.model.page();
            let under = match page {
                PageKind::Details => self.model.stack.iter().rev().nth(1).copied().unwrap_or(PageKind::Home),
                p => p,
            };
            // The card of the home page sets it again (`draw_home`): none for a search page.
            self.model.anim.set_hint(None);
            ui.scope(|ui| {
                // Under the re-login screen the page takes no clicks.
                if relogin {
                    ui.disable();
                }
                self.top_bar(ui, bar, now);
                ui.scope(|ui| {
                    if page == PageKind::Details {
                        ui.disable();
                    }
                    match under {
                        PageKind::Search => {
                            self.draw_search(ui, area, now);
                        }
                        PageKind::Person => self.draw_person(ui, area, now),
                        _ if self.model.nav.youtube_on => self.draw_youtube(ui, area, now),
                        _ => self.draw_home(ui, area, now),
                    }
                });
                if page == PageKind::Details {
                    // Page draws for the next-episode transition log (REQ-UX-035).
                    self.flow.draws.0 += 1;
                    if self.model.details.as_ref().is_some_and(|d| d.item.kind == Kind::Show && d.ep_load == Some(Load::Ready)) {
                        self.flow.draws.1 += 1;
                    }
                    let art = &mut self.art;
                    let mut tex = |ctx: &egui::Context, k: &TitleKey, img: &Image| art.texture(ctx, k, img);
                    // The page at its animated line (UX-SMOOTH-SCROLL, UX-DETAIL-EPROWS), in `EP_H` points.
                    let ep = self.model.details.as_ref().map_or(0.0, |d| d.ep_top as f32);
                    self.scroll.ep.follow(ep);
                    if self.layout_log
                        && let Some(f) = self.scroll.ep.frame(now)
                    {
                        eprintln!("{}", crate::browse_scroll::log_line("details", f, crate::theme::detail::EP_H));
                    }
                    let mut drag = details::EpDrag { clicks: !self.flick.no_click, ..Default::default() };
                    let shown = details::draw_details(ui, area, &mut self.model, &mut tex, self.scroll.ep.pos(now), &mut drag, now);
                    // A click that scrolls the page (更多, REQ-UX-080) animates as a key does.
                    if shown.smooth {
                        let ep = self.model.details.as_ref().map_or(0.0, |d| d.ep_top as f32);
                        self.scroll.ep.scroll_to(ep, crate::theme::scroll::STEP, now);
                        self.ctx.request_repaint();
                    }
                    self.flick.ep = drag.list;
                    if let Some((i, p)) = drag.right {
                        self.ctx_right = Some((CtxTarget::Episode(i), p));
                    }
                    if let Some((i, r)) = drag.focus {
                        self.ctx_focus = Some((CtxTarget::Episode(i), r));
                    }
                    if self.layout_log
                        && let Some(d) = self.model.details.as_ref().filter(|d| d.load == Load::Ready)
                    {
                        // UX-TRAILER-BTN: the section and its item (no trailer id, no name).
                        let item = drag.trailer.map_or("-".to_string(), |r| format!("{:.0},{:.0},{:.0},{:.0}", r.left(), r.top(), r.width(), r.height()));
                        let mut line = format!("[ui] layout trailer id={} section={} item={item} focus={}", d.key.id, if drag.trailer.is_some() { "yes" } else { "no" }, if d.trailer_focus { "trailer" } else { "other" });
                        // UX-TRAILER-LIST: 2 items or more add the count and the current item
                        // (one item: the line of UX-TRAILER-BTN).
                        if d.trailers.len() > 1 {
                            line.push_str(&format!(" items={} at={}", d.trailers.len(), d.trailer_at));
                        }
                        self.layout("trailer-details", line);
                    }
                    // UX-DETAIL-HERO (REQ-UX-084): the title on the picture, once per title.
                    if self.layout_log
                        && let (Some(kind), Some(d)) = (shown.title, self.model.details.as_ref())
                    {
                        let line = format!("[ui] detail title kind={kind} id={}", d.key.id);
                        self.layout("detail-title", line);
                    }
                    if self.layout_log
                        && let Some(line) = shown.layout
                    {
                        self.layout("details", line);
                    }
                    if self.layout_log
                        && let (Some(l), Some(d)) = (shown.list, self.model.details.as_ref())
                    {
                        // The 我的清單 button (UX-MYLIST): its state, the keyboard focus, its place.
                        let r = l.rect;
                        let line = format!("[ui] mylist details id={} button={} focus={} rect={:.0},{:.0},{:.0},{:.0}", d.key.id, l.button.name(), if l.focused { "mylist" } else { "play" }, r.left(), r.top(), r.width(), r.height());
                        self.layout("mylist-details", line);
                    }
                    if self.layout_log
                        && let Some(l) = shown.remind
                    {
                        // The 提醒我 bell (UX-REMIND): its state, the keyboard focus, its place. No id.
                        let r = l.rect;
                        let line = format!("[ui] remind details button={} focus={} rect={:.0},{:.0},{:.0},{:.0}", l.button.name(), if l.focused { "remind" } else { "other" }, r.left(), r.top(), r.width(), r.height());
                        self.layout("remind-details", line);
                    }
                }
            });
            self.sync_profiles(now);
        }
        if !transit && !starting {
            self.relogin_screen(ui, full, now);
        }
        self.context_frame(full, now);
        // The card stays open under the loading screen: a cancel goes back to it.
        if !self.card_frame && !starting {
            self.close_card("page", now);
        }
        self.chrome_buttons(bar, now);
        self.cursor();
        edge_cursor(&self.chrome, &self.ctx);
        // A link of the details page was pressed (UX-DETAIL-LINKS, REQ-UX-087).
        if let Some(l) = self.model.links.take_pressed().filter(|_| self.layout_log) {
            eprintln!("[ui] detail link kind={} id={}", l.kind.name(), l.id);
        }
        // A direct play (the billboard or card 播放): the loading screen from the press on.
        if self.direct_wait() {
            self.loading_show("play", now);
        }
        // Enter or a click on this page asked to play (or the next episode, in the transition).
        if let Some(req) = self.model.play.take()
            && self.browsing()
            && !interrupt::interrupted()
        {
            // One play at a time: another service plays in this window.
            if self.popup() {
                self.popup_close("play", now);
            }
            self.unattended = std::mem::take(&mut self.model.play_unattended);
            if let Some(t) = self.flow.transit.as_mut() {
                t.label = self.model.bar_title(&req).text();
                t.req = Some(req.clone());
            }
            self.start_play(req, now);
        }
        // A YouTube play that began in this pass: its window opens in the next one.
        if self.popup() && self.pop.window.is_none() {
            self.ctx.request_repaint();
        }
        // Also over the page drawn in the frame of the press.
        let starting = self.starting_screen();
        if starting {
            ui::paint_loading(ui, full, true);
        }
        if let Some((msg, at)) = &self.model.notice {
            if transit || starting {
                // Shown on the page after the transition.
            } else if now - *at < NOTICE_FOR {
                // Over everything, also the open card (a foreground area): a failed direct play
                // keeps the card open (DEF-PLAY-DIRECT-EDGES N3).
                let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("browse-notice")));
                let g = p.layout(msg.clone(), FontId::proportional(FONT_NOTICE), Color32::WHITE, area.width() * 0.8);
                let r = Rect::from_center_size(Pos2::new(area.center().x, area.bottom() - 48.0), g.size() + Vec2::new(32.0, 20.0));
                p.rect_filled(r, RADIUS_NOTICE, NOTICE_BG);
                p.galley(r.min + Vec2::new(16.0, 10.0), g, Color32::WHITE);
                if self.layout_log {
                    let line = format!("[ui] layout notice rect={:.0},{:.0},{:.0},{:.0} text={msg}", r.left(), r.top(), r.width(), r.height());
                    self.layout("notice", line);
                }
            } else {
                self.model.notice = None;
            }
        }
        // The update line (REQ-XPL-038): only on the browse screen, not in a transition.
        if self.browsing()
            && !transit
            && !starting
            && let Some(line) = self.upd.line()
        {
            let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("browse-update")));
            let g = p.layout(line, FontId::proportional(FONT_NOTICE), Color32::WHITE, area.width() * 0.8);
            let r = Rect::from_center_size(Pos2::new(area.center().x, area.bottom() - 108.0), g.size() + Vec2::new(32.0, 20.0));
            p.rect_filled(r, RADIUS_NOTICE, NOTICE_BG);
            p.galley(r.min + Vec2::new(16.0, 10.0), g, Color32::WHITE);
        }
        // Visible poster state changes (evidence for REQ-BRW-040).
        let (loading, shown) = (self.art.loading, self.art.shown);
        if loading > 0 && self.art.was_loading == 0 {
            self.model.log(now, format!("posters loading visible={shown} loading={loading}"));
        } else if loading == 0 && self.art.was_loading > 0 {
            self.model.log(now, format!("posters ready visible={shown}"));
        }
        self.art.was_loading = loading;
        self.art.end_frame();
        // The close of the details page ran to its end: the page goes.
        if self.model.anim.frame_end() {
            self.model.back_now(now);
            self.ctx.request_repaint();
        }
        // A scroll animation runs: the next frame now; none once it ended (idle CPU).
        if self.scroll.settle(now) {
            self.ctx.request_repaint();
        }
        // Debounce after the text field ran this frame.
        let debounce = self.model.tick(now);
        self.flush();

        // Repaint plan: only timers that are waiting for something.
        let mut wait: Option<Duration> = debounce;
        let mut at = |d: Duration| wait = Some(wait.map_or(d, |w| w.min(d)));
        if loading > 0 {
            at(POSTER_POLL);
        }
        if let Some((t, _)) = self.script.front() {
            at((self.t0 + *t).saturating_duration_since(now));
        }
        if let Some((_, t)) = &self.model.notice {
            at((*t + NOTICE_FOR).saturating_duration_since(now));
        }
        // A profile list or start switch that may time out (`browse_profile::START_TIMEOUT`).
        if let Some(d) = self.profiles.deadline(now) {
            at(d);
        }
        // `is_finished` turns true only after the thread's last `wake()`: check again soon (review N5).
        if matches!(self.mode, Mode::Waiting(_)) {
            at(Duration::from_millis(50));
        }
        if let Some(w) = wait {
            self.ctx.request_repaint_after(w);
        }
    }
}

/// A press on the open card that leaves it open: 我的清單, and the direct plays (播放, the picture).
fn keeps_card(b: home::CardHit) -> bool {
    matches!(b, home::CardHit::MyList | home::CardHit::Thumb | home::CardHit::Play | home::CardHit::Picture)
}

/// A key that closes the open 瀏覽 menu before it runs: all but the arrows, Enter and Esc.
fn closes_menu(k: Key) -> bool {
    !matches!(k, Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight | Key::Enter | Key::Escape)
}

/// Largest `wheel=` step count of one script action.
const WHEEL_MAX: i32 = 100;
/// Latest `NFVIEW_UI_SCRIPT` time (one day).
const SCRIPT_MAX_SECS: f64 = 86400.0;

/// Step count of `wheel=<n>`: an integer from -WHEEL_MAX to WHEEL_MAX.
fn wheel_arg(arg: &str) -> Option<i32> {
    arg.trim().parse::<i32>().ok().filter(|n| n.abs() <= WHEEL_MAX)
}

/// Position of `tap=<x>,<y>`: two finite numbers.
fn tap_arg(arg: &str) -> Option<Pos2> {
    let (x, y) = arg.split_once(',')?;
    let (x, y): (f32, f32) = (x.trim().parse().ok()?, y.trim().parse().ok()?);
    (x.is_finite() && y.is_finite()).then(|| Pos2::new(x, y))
}

/// `pan=<start|end|cancel|dx,dy>`: a touchpad wheel event, its phase and delta (points; a
/// `dx,dy` is a `Move`, negative `dy`: the page down, egui's sign as for `wheel=`).
fn pan_arg(arg: &str) -> Option<(egui::TouchPhase, Vec2)> {
    match arg.trim() {
        "start" => Some((egui::TouchPhase::Start, Vec2::ZERO)),
        "end" => Some((egui::TouchPhase::End, Vec2::ZERO)),
        "cancel" => Some((egui::TouchPhase::Cancel, Vec2::ZERO)),
        a => tap_arg(a).map(|p| (egui::TouchPhase::Move, p.to_vec2())),
    }
}

/// Numbers of a script argument `a,b,...`: `min` to `max` finite numbers.
fn nums(arg: &str, min: usize, max: usize) -> Option<Vec<f32>> {
    let v: Vec<f32> = arg.split(',').map(|x| x.trim().parse::<f32>().ok().filter(|x| x.is_finite())).collect::<Option<_>>()?;
    (min..=max).contains(&v.len()).then_some(v)
}

/// Longest `drag=` or `swipe=` (ms), and most `swipe=` moves.
const GESTURE_MAX_MS: f32 = 10_000.0;
const SWIPE_MAX: f32 = 100.0;

/// The items of a `drag=` or `swipe=` at `t` (UX-FLICK-SCROLL); None: another action (kept as
/// it is), Some(None): bad.
/// - `drag=<x>,<y>,<dx>,<dy>,<ms>[,<hold ms>]`: press at `x`,`y`, move by `dx`,`dy` in `ms`
///   (one move per 10 ms), stay `hold` ms, release.
/// - `swipe=<dx>,<dy>,<n>,<ms>[,noend]`: touchpad `start`, `n` moves of `dx`,`dy` every `ms`, then
///   `end` `ms` after the last move (none with `noend`).
#[allow(clippy::option_option)]
fn expand(t: Duration, a: &str) -> Option<Option<Vec<(Duration, String)>>> {
    let at = |ms: f32| t + Duration::from_micros((ms.max(0.0) * 1000.0).round() as u64);
    if let Some(arg) = a.strip_prefix("drag=") {
        let Some(v) = nums(arg, 5, 6).filter(|v| (0.0..=GESTURE_MAX_MS).contains(&v[4]) && v.get(5).is_none_or(|h| (0.0..=GESTURE_MAX_MS).contains(h))) else { return Some(None) };
        let (x, y, dx, dy, ms, hold) = (v[0], v[1], v[2], v[3], v[4], v.get(5).copied().unwrap_or(0.0));
        let n = ((ms / 10.0).round() as usize).max(1);
        let mut out = vec![(t, format!("press={x},{y}"))];
        for k in 1..=n {
            let f = k as f32 / n as f32;
            out.push((at(ms * f), format!("move={:.1},{:.1}", x + dx * f, y + dy * f)));
        }
        out.push((at(ms + hold), format!("release={:.1},{:.1}", x + dx, y + dy)));
        return Some(Some(out));
    }
    if let Some(arg) = a.strip_prefix("swipe=") {
        let (arg, end) = match arg.strip_suffix(",noend") {
            Some(a) => (a, false),
            None => (arg, true),
        };
        let Some(v) = nums(arg, 4, 4).filter(|v| (1.0..=SWIPE_MAX).contains(&v[2]) && v[2].fract() == 0.0 && (0.0..=GESTURE_MAX_MS).contains(&v[3])) else { return Some(None) };
        let (dx, dy, n, ms) = (v[0], v[1], v[2] as usize, v[3]);
        let mut out = vec![(t, "pan=start".to_string())];
        out.extend((1..=n).map(|k| (at(ms * k as f32), format!("pan={dx},{dy}"))));
        if end {
            out.push((at(ms * (n + 1) as f32), "pan=end".to_string()));
        }
        return Some(Some(out));
    }
    None
}

/// The input of `tap=` (primary button) and `rtap=` (secondary, lead decision 121) at `pos`,
/// one group per frame: move there (so the widgets under the mouse are known, and the hidden
/// control bar shows), press, release.
fn click_events(pos: Pos2, button: egui::PointerButton) -> [Vec<Event>; 3] {
    let press = |pressed| Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
    [vec![Event::PointerMoved(pos)], vec![press(true)], vec![press(false)]]
}

/// The key of `key=<name>`: an egui key name or variant, any case; before it, modifiers
/// `shift+`, `ctrl+`, `alt+` (`key=shift+f10`, UX-CONTEXT-MENU-BROWSE).
pub(crate) fn key_arg(arg: &str) -> Option<(Key, Modifiers)> {
    let find = |n: &str| Key::ALL.iter().copied().find(|k| k.name().eq_ignore_ascii_case(n) || format!("{k:?}").eq_ignore_ascii_case(n));
    if let Some(k) = find(arg) {
        return Some((k, Modifiers::NONE));
    }
    let (mods, name) = arg.rsplit_once('+')?;
    let mut m = Modifiers::NONE;
    for x in mods.split('+') {
        match x.trim().to_ascii_lowercase().as_str() {
            "shift" => m.shift = true,
            "ctrl" => {
                m.ctrl = true;
                m.command = true;
            }
            "alt" => m.alt = true,
            _ => return None,
        }
    }
    Some((find(name.trim())?, m))
}

/// `NFVIEW_UI_SCRIPT`: `<secs>:<action>` items separated by `;`, time since the window opened
/// (same format as `ui.rs`). Actions:
/// - `key=<name>`: press a key (egui name or variant, any case: `down`, `arrowright`, `enter`,
///   `escape`, `slash`, `q`, `f5`).
/// - `text=<text>`: text input, as an IME commit or typed characters would give (`;` not allowed).
/// - `click=<row>,<col>`: click a home tile.
/// - `wheel=<n>`: `n` wheel notches (negative: down), -100 to 100.
/// - `hwheel=<n>`: `n` horizontal wheel notches (negative: right, egui's sign), -100 to 100.
/// - `key=<mod>+<name>`: the key with modifiers `shift`, `ctrl`, `alt` (`key=shift+f10`).
/// - `tap=<x>,<y>`: move the mouse to `x`,`y` (points, as in the `[ui] layout` line), then
///   press and release the primary button there, one frame each (for the playback screen).
/// - `rtap=<x>,<y>`: the same with the secondary button (right-click menu, lead decision 121).
/// - `window-focus=<on|off>`: the window gets or loses the keyboard focus.
/// - `hover=<x>,<y>`: move the mouse to `x`,`y` only (the row arrows show, UX-HOME).
/// - `size=<w>,<h>`: resize the window to `w` x `h` points (200 or more each), for the 瀏覽
///   menu of a narrow top bar (UX-NAV-BAR2). Not narrower than `home::bar_min_width`.
/// - `press=<x>,<y>`, `move=<x>,<y>`, `release=<x>,<y>`: the primary button down at `x`,`y`
///   (after a move there), the mouse to `x`,`y`, the button up (UX-FLICK-SCROLL).
/// - `drag=<x>,<y>,<dx>,<dy>,<ms>[,<hold ms>]`: press, moves and release at given times (`expand`).
/// - `pan=<start|end|cancel|dx,dy>`: one touchpad wheel event with its phase, `Point` units.
/// - `swipe=<dx>,<dy>,<n>,<ms>[,noend]`: a touchpad sequence (`expand`).
/// - `fullscreen=<on|off>`: the window full screen or back.
/// - `window=<player|browse>`: the window that `key`, `text`, the pointer actions, `size`,
///   `fullscreen`, `minimize`, `close` and `shot` work on from now on. The player window of YouTube
///   when it opens or gets another video, as the keyboard focus; the browse window once it closed.
/// - `close`: the window system asks to close the window (as `Alt+F4` or the task bar).
/// - `retry`: the retry button.
/// - `start-fail`: the next playback start fails (its error message), without opening the title.
/// - `start-delay=<secs>`: the next playback start waits this long first (a slow start).
/// - `shot=<file.png>`: save the next frame as PNG (program-internal, not a desktop capture).
///   Refused while a Netflix title plays (`App::screenshot`).
fn parse_script(s: &str) -> VecDeque<(Duration, String)> {
    let mut v: Vec<(Duration, String)> = s
        .split(';')
        .filter(|x| !x.trim().is_empty())
        .flat_map(|x| {
            let item = x
                .trim_start()
                .split_once(':')
                .and_then(|(t, a)| Some((t.trim().parse::<f64>().ok().filter(|t| *t <= SCRIPT_MAX_SECS)?, a)))
                .and_then(|(t, a)| Some((Duration::try_from_secs_f64(t).ok()?, a.to_string())))
                .filter(|(_, a)| a.strip_prefix("wheel=").or_else(|| a.strip_prefix("hwheel=")).is_none_or(|n| wheel_arg(n).is_some()))
                .and_then(|(t, a)| match expand(t, &a) {
                    None => Some(vec![(t, a)]),
                    Some(items) => items,
                });
            if item.is_none() {
                eprintln!("[browse] NFVIEW_UI_SCRIPT: bad item {x}");
            }
            item.unwrap_or_default()
        })
        .collect();
    v.sort_by_key(|(t, _)| *t);
    v.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DEF-PAUSE-EXPIRE 6.1 (d): the reopen finishes the old engine first (its license released
    /// once), then starts the new one at the position of the expiry; one reopen per request.
    #[test]
    fn reopen_after_expiry() {
        let req = play_req("1", "1");
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
        let log = Arc::new(Mutex::new(Vec::new()));
        // The first engine had a license (it played until the expiry).
        let first = fake_start(2, &log).unwrap();
        let l = log.clone();
        let mut s = Starter::spawn(req.clone(), Instant::now(), retry_work(first, fake_finish, move |_| fake_start(3, &l)), fake_finish, wake).unwrap();
        let second = wait_start(&mut s).unwrap();
        drop(s);
        assert_eq!(*log.lock().unwrap(), ["start 2", "finish 2", "release 2", "start 3"]);
        fake_finish(second);
        // The start position: whole seconds of the expiry position.
        assert_eq!(reopen_start_s(Some(1328.97)), 1328);
        assert_eq!(reopen_start_s(Some(-0.2)), 0);
        assert_eq!(reopen_start_s(None), 0);
        // One round: the first player may reopen; the reopened one and a retry after it may not.
        let mut r = Reopened::default();
        assert_eq!(r.player_round(), None);
        r = Reopened { used: true, starting: true };
        assert_eq!(r.player_round(), Some(true), "the reopen start logs its result");
        assert_eq!(r.player_round(), Some(false), "a retry after the reopen: no second reopen");
    }

    /// DSN-AUDIO-PREF (e): the episode before played `ko`, the profile says `cmn-TW`: `source=next`.
    /// Without a carry (or no match) the source of `default_audio` stays.
    #[test]
    fn disney_audio_next_line() {
        use crate::player_next::{AudioKind, AudioPick, Carry, SubPick};
        let mut a: Vec<nfsource::AudioSource> = ["cmn-TW", "ko", "en"]
            .iter()
            .map(|l| nfsource::AudioSource { lang: l.to_string(), name: l.to_string(), track: nfsource::Track { url: format!("https://example.invalid/{l}"), sidx: None } })
            .collect();
        let carry = Carry { audio: Some(AudioPick { lang: "ko".into(), kind: AudioKind::Regular }), subs: SubPick::Off };
        let t = carry_audio(&mut a, carry);
        use crate::disney_play::audio_default_line;
        assert_eq!(audio_default_line("profile", Some(&t), &a), "[disney] audio default lang=ko source=next");
        let mut a2 = a.clone();
        let t = carry_audio(&mut a2, Carry { audio: Some(AudioPick { lang: "fr".into(), kind: AudioKind::Regular }), subs: SubPick::Off });
        assert_eq!(audio_default_line("profile", Some(&t), &a2), "[disney] audio default lang=ko source=profile");
        assert_eq!(audio_default_line("en", None, &a), "[disney] audio default lang=ko source=en");
    }

    /// REQ-PLAY-063: the carried audio language goes first (the engine starts with `audio[0]`);
    /// the other tracks keep their order. No match: the source order stays (default first).
    #[test]
    fn carry_audio_first() {
        use crate::player_next::{AudioKind, AudioPick, Carry, SubPick};
        let src = |langs: &[&str]| -> Vec<nfsource::AudioSource> {
            langs.iter().map(|l| nfsource::AudioSource { lang: l.to_string(), name: l.to_string(), track: nfsource::Track { url: format!("https://example.invalid/{l}"), sidx: None } }).collect()
        };
        let langs = |a: &[nfsource::AudioSource]| a.iter().map(|t| t.lang.clone()).collect::<Vec<_>>();
        let carry = |l: &str, subs: SubPick| Carry { audio: Some(AudioPick { lang: l.into(), kind: AudioKind::Regular }), subs };
        let mut a = src(&["en", "ja", "ko", "fr"]);
        let t = carry_audio(&mut a, carry("ko", SubPick::Off));
        assert_eq!((t.audio.as_str(), t.audio_match, t.subs), ("ko", true, SubPick::Off));
        assert_eq!(langs(&a), ["ko", "en", "ja", "fr"]);
        let mut a = src(&["en", "ja"]);
        let t = carry_audio(&mut a, carry("ko", SubPick::Off));
        assert_eq!((t.audio.as_str(), t.audio_match), ("en", false));
        assert_eq!(langs(&a), ["en", "ja"]);
        let mut a = src(&["en", "ja"]);
        let t = carry_audio(&mut a, Carry { audio: None, subs: SubPick::Off });
        assert_eq!((t.audio.as_str(), t.audio_match), ("en", false));
    }

    /// PLAY-NEXT-AUDIO: the `content` field of the fake show, for the show and its episodes.
    #[test]
    fn fake_content_field() {
        let f = FakeSource::load(&fixtures()).unwrap();
        assert_eq!(f.content("89002"), Some("angel"));
        assert_eq!(f.content("89000301"), Some("angel"));
        assert_eq!(f.content("89000304"), Some("angel"));
        assert_eq!(f.content("89001"), None);
        assert_eq!(f.content("89000101"), None);
        assert_eq!(f.content("nope"), None);
    }

    /// REQ-UX-101 (a), (b), (e), REQ-UX-100 (7): a drag and a double click on the free part of the
    /// top bar move and maximize the window; on an item of the bar they do not, nor in
    /// fullscreen, nor with a system title bar. The injected release ends the press.
    #[test]
    fn top_bar_moves_and_maximizes_the_window() {
        // The window commands of a press at `x` with `events` after it, one frame each.
        fn acts(decorated: bool, fullscreen: bool, x: f32, frames: Vec<Vec<Event>>) -> Vec<String> {
            let (mut app, _gate) = start_app();
            app.chrome.set_decorated(decorated);
            let ctx = app.ctx.clone();
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
            let bar = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, TOP_BAR));
            let mut got = Vec::new();
            let all = [vec![vec![], vec![Event::PointerMoved(Pos2::new(x, 40.0))]], frames].concat();
            for (i, events) in all.into_iter().enumerate() {
                let mut raw = egui::RawInput { screen_rect: Some(screen), time: Some(i as f64 * 0.02), events, ..Default::default() };
                raw.viewports.entry(raw.viewport_id).or_default().fullscreen = Some(fullscreen);
                raw.events.extend(app.inject.pop_front().unwrap_or_default());
                let mut out = ctx.run_ui(raw, |ui| {
                    app.chrome_bar(ui, bar);
                    app.top_bar(ui, bar, Instant::now());
                });
                out.textures_delta.clear();
                got.extend(out.viewport_output.values().flat_map(|v| &v.commands).map(|c| format!("{c:?}")).filter(|c| !c.starts_with("SetTheme")));
            }
            assert!(!ctx.input(|i| i.pointer.any_down()), "no button is held at the end");
            got
        }
        let button = |x: f32, pressed| Event::PointerButton { pos: Pos2::new(x, 40.0), button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        // No release after the move: the window system keeps it.
        let drag = |x: f32, by: f32| vec![vec![button(x, true)], vec![Event::PointerMoved(Pos2::new(x + by, 40.0))], vec![]];
        let double = |x: f32| [true, false, true, false].map(|p| vec![button(x, p)]).to_vec();
        let (free, home) = (700.0, home::bar_pad(1280.0) + 20.0);
        assert_eq!(acts(false, false, free, drag(free, 20.0)), ["StartDrag"]);
        assert_eq!(acts(false, false, free, double(free)), ["Maximized(true)"]);
        let small = [drag(free, 4.0), vec![vec![button(free + 4.0, false)]]].concat();
        assert!(acts(false, false, free, small).is_empty(), "4 points: no move");
        for (decorated, full, x) in [(false, false, home), (false, true, free), (true, false, free)] {
            let d = [drag(x, 20.0), vec![vec![button(x + 20.0, false)]]].concat();
            assert!(acts(decorated, full, x, d).is_empty(), "drag {decorated} {full} {x}");
            assert!(acts(decorated, full, x, double(x)).is_empty(), "double click {decorated} {full} {x}");
        }
    }

    /// Review F2 of #271: with the 瀏覽 menu open, only the arrows, Enter and Esc keep it.
    #[test]
    fn keys_that_close_menu() {
        for k in [Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight, Key::Enter, Key::Escape] {
            assert!(!closes_menu(k), "{k:?}");
        }
        for k in [Key::Slash, Key::P, Key::L, Key::A, Key::Delete, Key::F5, Key::Q] {
            assert!(closes_menu(k), "{k:?}");
        }
    }

    /// UX-NAV-DSN lead decision 6: an empty 我的清單 says the watchlist is empty; the other tabs
    /// keep the line of the home.
    #[test]
    fn empty_section_text() {
        assert_eq!(empty_text(Some(NavPage::My)), "片單中沒有內容");
        for tab in [None, Some(NavPage::Shows), Some(NavPage::Movies), Some(NavPage::New), Some(NavPage::Languages)] {
            assert_eq!(empty_text(tab), "沒有內容", "{tab:?}");
        }
    }

    fn fixtures() -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse")
    }

    /// `Job::kind` is different for every kind of job (the lanes and the generations use it):
    /// UX-REMIND and UX-NAV-GENRE each took the next value once.
    #[test]
    fn job_kinds_are_unique() {
        let (s, k) = (ServiceId::Netflix, NavPage::ALL[0]);
        let item = TitleRef { id: "1".into(), kind: Kind::Movie, title: String::new(), poster: None, runtime_s: None, bookmark_s: None, logo: None };
        let row = Row { rank: 0, id: RowId { generation: 0, list_id: String::new() }, context: String::new(), name: String::new(), length: 0, items: Vec::new() };
        let more = || crate::catalog::GenreMore { page_id: String::new(), after: String::new() };
        let key = || TitleKey::new(s, "1");
        let jobs = vec![
            Job::Home(s),
            Job::Row { service: s, index: 0, row: row.clone(), from: 0 },
            Job::Details(key()),
            Job::Seasons(key()),
            Job::Episodes { season: key(), from: 0 },
            Job::Search { service: s, term: String::new() },
            Job::Relogin(s),
            Job::PageRow { service: s, kind: k, index: 0, row, from: 0 },
            Job::Page { service: s, kind: k },
            Job::PageMore { service: s, kind: k, more: more() },
            Job::GridSet { service: s, kind: k, tab: 0, set: crate::disney_grid::GridSetRef { id: String::new(), params: Vec::new() }, after: None },
            Job::Current { service: s, ids: Vec::new() },
            Job::List { service: s, item: item.clone(), add: true },
            Job::Remind { service: s, item, add: true },
            Job::Similars(key()),
            Job::CardDetails(key()),
            Job::PageUpdate { service: s, event: PageEvent::ExitPlayer },
            Job::Person { service: s, id: 1, serial: 0 },
            Job::Genre { service: s, id: 1, serial: 0 },
            Job::GenreMore { service: s, more: more(), serial: 0 },
        ];
        let mut kinds: Vec<usize> = jobs.iter().map(Job::kind).collect();
        kinds.sort_unstable();
        kinds.dedup();
        assert_eq!(kinds.len(), jobs.len(), "{kinds:?}");
    }

    fn fake() -> FakeSource {
        let mut f = FakeSource::load(&fixtures()).unwrap();
        f.delay = Duration::ZERO;
        f.fail.clear();
        f
    }

    /// Run the queued jobs on `src` and apply the results, until none is left.
    fn settle(m: &mut Model, src: &dyn Source, now: Instant) {
        while !m.out.is_empty() {
            for (job, pgen) in std::mem::take(&mut m.out) {
                let reply = run_job(src, &job);
                m.apply(Done { job, pgen, reply }, now);
            }
        }
    }

    /// A window state without a window (no frame): only the start flow is used. Its own start
    /// flag (tests run in parallel). The opener waits for one message on `gate` (or for the
    /// sender to drop), then fails: no engine starts.
    fn start_app() -> (App, mpsc::Sender<()>) {
        let (app, tx, _entered) = gated_app();
        (app, tx)
    }

    /// `start_app`, and a message on `entered` each time a start thread is in the opener.
    /// A start cancelled before it is in the opener ends at once (`injected` checks the cancel
    /// first), so a test that needs a cancelled start that still runs waits on `entered`
    /// before the cancel (TD-FLAKY-START-FLAG).
    fn gated_app() -> (App, mpsc::Sender<()>, mpsc::Receiver<()>) {
        let (tx, rx) = mpsc::channel::<()>();
        let (in_tx, entered) = mpsc::channel::<()>();
        let rx = Mutex::new(rx);
        let opener: Opener = Arc::new(move |_| {
            let _ = in_tx.send(());
            let _ = rx.lock().unwrap().recv();
            Err(anyhow!("test opener"))
        });
        let src: Arc<dyn Source> = Arc::new(fake());
        let now = Instant::now();
        let art = Art { posters: None, poster_cfg: poster::Config::default(), tex: HashMap::new(), frame: 0, loading: 0, shown: 0, was_loading: 0 };
        let app = App {
            winstate: None,
            chrome: Default::default(),
            pop: Popup::default(),
            model: Model::new(&[ServiceId::Netflix], now),
            loader: Loader::new(netflix(src.clone()), Arc::new(|| {})),
            profiles: Profiles::new(&[], std::env::temp_dir().join("browse-start-app-services.json")),
            profile_worker: profile::Worker::new(netflix(src.clone()), Arc::new(|| {})),
            services: Services::from([(ServiceId::Netflix, Service { source: src, opener: Some(opener), trailer: None })]),
            mode: Mode::Browse,
            pending: Vec::new(),
            starting: Box::leak(Box::new(AtomicBool::new(false))),
            attempt: 1,
            reopen: Reopened::default(),
            unattended: 0,
            events: HashMap::new(),
            x11: false,
            closing: false,
            restore: None,
            art,
            ctx: egui::Context::default(),
            t0: now,
            script: VecDeque::new(),
            inject: VecDeque::new(),
            wheel: 0.0,
            hwheel: 0.0,
            hwheel_at: (PageKind::Home, 0),
            auth: Auths::new(),
            watch: None,
            login_watch: profile::LoginWatch::default(),
            set: ServiceSet::load(&[ServiceId::Netflix], std::env::temp_dir().join("browse-start-app-none/services.json")),
            upd: crate::update::Updater::inert(),
            settings_ui: None,
            accounts_ui: None,
            logout_rx: None,
            flow: Flow::default(),
            hover: None,
            card_rect: None,
            card_closing: None,
            card_frame: false,
            card_focus: None,
            tabs: Vec::new(),
            hand: false,
            layout_log: false,
            last_layout: HashMap::new(),
            loading: None,
            scroll: Default::default(),
            flick: Default::default(),
            ctxmenu: Default::default(),
            ctx_right: None,
            ctx_focus: None,
        };
        (app, tx, entered)
    }

    fn starting(app: &App) -> bool {
        app.starting.load(Ordering::SeqCst)
    }

    /// A player that gives the events of `0` in order; dropped: `1` is set.
    struct FakeExternal(VecDeque<external::Event>, Arc<AtomicBool>);

    impl external::Session for FakeExternal {
        fn poll(&mut self) -> Option<external::Event> {
            self.0.pop_front()
        }
        fn send(&mut self, _c: external::Command) {}
    }

    impl Drop for FakeExternal {
        fn drop(&mut self) {
            self.1.store(true, Ordering::SeqCst);
        }
    }

    /// Ctrl-C while the title starts runs `end_external` before `cancel_start`: it leaves every
    /// other mode as it is, so the start is still cancelled and joined (DEF-BROWSE-CTRLC).
    #[test]
    fn end_external_keeps_other_modes() {
        let (mut app, tx) = start_app();
        app.start_play(play_req("1", "1"), Instant::now());
        app.end_external("Ctrl-C", Instant::now());
        assert!(matches!(app.mode, Mode::Starting(_)), "the start is still there");
        drop(tx);
        app.cancel_start("Ctrl-C", Instant::now());
        app.join_pending();
        assert!(!starting(&app));
    }

    /// X1-WIN-PLAY-TEST: with an external player no opener runs. Its end goes back to the
    /// browse window; a failure stays on the error screen with the player kept until `Esc`.
    #[test]
    fn external_player_start_end_and_error() {
        for (events, failed) in [
            (vec![external::Event::Playing, external::Event::Ended("ended")], false),
            (vec![external::Event::Failed("m".into())], true),
        ] {
            let (mut app, _tx, entered) = gated_app();
            let closed = Arc::new(AtomicBool::new(false));
            let (c, ev) = (closed.clone(), events.clone());
            app.flow.external = Some(Arc::new(move |_, _| Box::new(FakeExternal(ev.clone().into(), c.clone())) as Box<dyn external::Session>));
            app.start_play(play_req("1", "1"), Instant::now());
            assert!(matches!(app.mode, Mode::External(_)));
            assert!(starting(&app), "Ctrl-C waits for the player to close");
            app.poll_external(Instant::now());
            assert!(entered.try_recv().is_err(), "the opener did not run");
            if failed {
                assert!(matches!(&app.mode, Mode::External(x) if x.failed.as_deref() == Some("m")));
                app.end_external("Esc", Instant::now());
            }
            assert!(matches!(app.mode, Mode::Browse));
            assert!(closed.load(Ordering::SeqCst));
            assert!(!starting(&app));
        }
    }

    /// Poll the start until it has ended (opened, failed or cancelled).
    fn poll_until_ended(app: &mut App) {
        let end = Instant::now() + Duration::from_secs(10);
        while matches!(app.mode, Mode::Starting(_) | Mode::Waiting(_)) {
            assert!(Instant::now() < end, "start did not end");
            app.poll_start(None, Instant::now());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn play_req(id: &str, title: &str) -> PlayReq {
        PlayReq { id: TitleKey::new(ServiceId::Netflix, id), title: TitleKey::new(ServiceId::Netflix, title), trailer: false }
    }

    /// A `Sources` with `src` as the only (Netflix) source.
    fn netflix(src: Arc<dyn Source>) -> Sources {
        Sources::from([(ServiceId::Netflix, src)])
    }

    // ---- DEF-BRW-HWHEEL: wheel events (REQ-BRW-011, REQ-UX-053) ----

    /// The app on the home page of the fake source, focus on the first title of the first row.
    fn wheel_app() -> App {
        let (mut app, _tx) = start_app();
        settle_all(&mut app.model, &netflix(Arc::new(fake())), Instant::now());
        assert!(app.model.home.rows.len() >= 2 && app.model.home.rows[0].row.items.len() >= 3);
        app
    }

    /// One pass with one wheel event (`delta` in `unit`; negative x: right, negative y: down).
    /// Returns the focused (row, column).
    fn wheel(app: &mut App, unit: egui::MouseWheelUnit, delta: Vec2, shift: bool) -> (usize, usize) {
        let modifiers = if shift { Modifiers::SHIFT } else { Modifiers::NONE };
        let ev = Event::MouseWheel { unit, delta, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers };
        pass(app, vec![ev]);
        let h = &app.model.home;
        (h.focus, h.rows[h.focus].col)
    }

    /// One frame of input with `events`. Returns the frame output.
    fn pass(app: &mut App, events: Vec<Event>) -> egui::FullOutput {
        app.ctx.begin_pass(egui::RawInput { events, ..Default::default() });
        app.input(Instant::now(), false);
        let mut out = app.ctx.end_pass();
        // The first pass uploads the font atlas. No renderer applies it here; epaint's debug
        // assert fails when an unapplied TexturesDelta is dropped.
        out.textures_delta.clear();
        out
    }

    // ---- DEF-RELOGIN-Q: keys of the re-login screen (REQ-MSV-041, lead decision 104) ----

    /// One frame with `key` pressed. Returns whether the frame asks the window to close.
    fn key_pass(app: &mut App, key: Key) -> bool {
        let ev = Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        let out = pass(app, vec![ev]);
        out.viewport_output.values().flat_map(|v| &v.commands).any(|c| matches!(c, egui::ViewportCommand::Close))
    }

    /// Review F1 of #900: the focus on a window button, then fullscreen: `Enter` presses no
    /// button nobody sees, on the home and on the YouTube pages. In the window it does.
    #[test]
    fn enter_in_fullscreen_presses_no_window_button() {
        use crate::app_window::WinButton;
        let commands = |out: egui::FullOutput| -> Vec<String> {
            let all = out.viewport_output.into_values().flat_map(|v| v.commands).map(|c| format!("{c:?}"));
            all.filter(|c| ["Close", "Minimized", "Maximized"].iter().any(|w| c.starts_with(w))).collect()
        };
        let enter = || vec![Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }];
        for (b, want) in [(WinButton::Minimize, "Minimized(true)"), (WinButton::Maximize, "Maximized(true)"), (WinButton::Close, "Close")] {
            let (mut app, _tx) = start_app();
            app.model.set_win_buttons(true);
            app.model.home.head.focus = Some(Focus::Nav(Nav::Window(b)));
            assert_eq!(commands(pass(&mut app, enter())), [want], "windowed");
            app.model.set_win_buttons(false);
            assert_eq!(app.model.home.head.focus, Some(Focus::Nav(Nav::Profile)), "{b:?}");
            assert!(commands(pass(&mut app, enter())).is_empty(), "{b:?} in fullscreen");
            // The press itself (both pages end here) does nothing either.
            let ctx = app.ctx.clone();
            let out = ctx.run_ui(egui::RawInput::default(), |_| app.nav(Nav::Window(b), "enter", Instant::now()));
            assert!(commands(out).is_empty(), "{b:?} pressed while not shown");
        }
    }

    /// The app with the re-login screen of `service` open.
    fn relogin_app(service: ServiceId) -> App {
        let (mut app, _tx) = start_app();
        app.model.open_relogin(service, None, Instant::now());
        assert!(app.model.relogin.is_some());
        app
    }

    /// UX-DETAIL-KEYNAV (REQ-UX-085 (4)): window keys on the season list of the details page.
    /// `Tab` to it, `Enter` opens it, `Esc` closes it only (the page stays), `Enter` `↓` `Enter`
    /// shows the second season with the focus still on the list.
    #[test]
    fn details_season_menu_keys() {
        let (mut app, _tx) = start_app();
        let f = fake();
        let now = Instant::now();
        settle(&mut app.model, &f, now);
        let item = f.search("鍵盤測試", 0).unwrap().items.into_iter().find(|t| t.id == "89851").unwrap();
        app.model.open_details(ServiceId::Netflix, item, now);
        settle(&mut app.model, &f, now);
        // No 我的清單 here: play, 更多, the season list.
        key_pass(&mut app, Key::Tab);
        key_pass(&mut app, Key::Tab);
        assert!(app.model.details.as_ref().unwrap().season_focus);
        key_pass(&mut app, Key::Enter);
        assert_eq!(app.model.details.as_ref().unwrap().season_menu, Some(0));
        key_pass(&mut app, Key::Escape);
        assert_eq!((app.model.page(), app.model.details.as_ref().unwrap().season_menu), (PageKind::Details, None), "Esc closes the list only");
        for k in [Key::Enter, Key::ArrowDown, Key::Enter] {
            key_pass(&mut app, k);
        }
        settle(&mut app.model, &f, now);
        let d = app.model.details.as_ref().unwrap();
        assert_eq!((d.season, d.season_focus, d.season_menu), (1, true, None));
        // Focus on play again (2 trailer items, 類似影片, play): Esc closes the page as before
        // (REQ-UX-083 (3)).
        for _ in 0..4 {
            key_pass(&mut app, Key::Tab);
        }
        assert!(app.model.details.as_ref().unwrap().row_focus() && !app.model.details.as_ref().unwrap().list_focus);
        key_pass(&mut app, Key::Escape);
        assert_eq!(app.model.page(), PageKind::Home);
    }

    /// Run `sync_profiles` until `done` holds (the profile worker answers on its threads).
    fn sync_until(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        while !done(app) {
            assert!(Instant::now() < end, "{what}: {:?}", app.model.logs);
            app.sync_profiles(Instant::now());
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// DEF-DSN-NOPLAYBACK 3: after a re-login the app runs the profile flow again, and the picked
    /// title waits for it; a login data file replaced by another program does the same, and the
    /// window's own write does not.
    #[test]
    fn relogin_and_replaced_login_run_the_profile_flow() {
        let nf = ServiceId::Netflix;
        let (mut app, _tx) = start_app();
        let dir = std::env::temp_dir().join(format!("omniplay-reprofile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        app.profiles = Profiles::new(&[nf], dir.join("services.json"));
        sync_until(&mut app, "first menu", |a| a.profiles.menu.is_some());
        app.profiles.key(profile::MenuKey::Enter);
        sync_until(&mut app, "chosen", |a| a.profiles.current(nf).is_some() && a.profiles.menu.is_none());
        let chosen = app.profiles.current(nf);
        let logged = |app: &App, l: &str| app.model.logs.iter().filter(|x| x.contains(l)).count();

        // M5: the re-login succeeded.
        app.model.reprofile.push(nf);
        app.sync_profiles(Instant::now());
        assert!(app.model.profile_wait.contains(&nf), "the picked title waits");
        assert_eq!(logged(&app, "relogin: recheck"), 1);
        sync_until(&mut app, "flow over", |a| a.model.profile_wait.is_empty());
        assert_eq!(app.profiles.current(nf), chosen, "switched back to the remembered profile");
        assert_eq!(logged(&app, "remembered #"), 1, "the remembered profile was used");

        // Another program replaced the login data file.
        let file = dir.join("login.json");
        std::fs::write(&file, "fake-login-data").unwrap();
        assert!(file.exists());
        app.login_watch = profile::LoginWatch::new([(nf, file.clone())]);
        app.sync_profiles(Instant::now());
        assert_eq!(logged(&app, "login file replaced"), 0);
        let t = browse_relogin::mtime(&file).unwrap() + Duration::from_secs(10);
        std::fs::OpenOptions::new().write(true).open(&file).unwrap().set_modified(t).unwrap();
        app.sync_profiles(Instant::now());
        assert_eq!(logged(&app, "login file replaced service=netflix"), 1);
        assert_eq!(logged(&app, "relogin: recheck"), 2);
        sync_until(&mut app, "flow over again", |a| a.model.profile_wait.is_empty());
        // The same file again: no second flow.
        app.sync_profiles(Instant::now());
        assert_eq!(logged(&app, "login file replaced"), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// `Q` on the re-login screen asks the window to close (Netflix and Disney+).
    #[test]
    fn relogin_q_quits() {
        for s in [ServiceId::Netflix, ServiceId::Disney] {
            let mut app = relogin_app(s);
            assert!(key_pass(&mut app, Key::Q), "{s:?}: Q closes the window");
        }
    }

    /// `Esc` on the re-login screen closes the screen only: back to the browse screen, the
    /// window stays. `Q` after that still ends the program.
    #[test]
    fn relogin_esc_closes_screen_not_program() {
        let mut app = relogin_app(ServiceId::Disney);
        assert!(!key_pass(&mut app, Key::Escape), "Esc does not close the window");
        assert_eq!(app.model.relogin, None);
        assert_eq!(app.model.page(), PageKind::Home);
        assert!(key_pass(&mut app, Key::Q));
    }

    /// Other keys do not close the window or the screen.
    #[test]
    fn relogin_other_keys_stay() {
        let mut app = relogin_app(ServiceId::Netflix);
        for k in [Key::A, Key::L, Key::P, Key::ArrowDown] {
            assert!(!key_pass(&mut app, k), "{k:?}");
            assert!(app.model.relogin.is_some(), "{k:?}: the screen stays");
        }
    }

    /// Right 0.9 lines, another row, right 0.3 lines: no move (the rest is not kept).
    #[test]
    fn horizontal_wheel_rest_reset_on_row_change() {
        let mut app = wheel_app();
        let p = egui::MouseWheelUnit::Point;
        for _ in 0..3 {
            assert_eq!(wheel(&mut app, p, Vec2::new(-15.0, 0.0), false), (0, 0));
        }
        app.model.move_focus(Dir::Down, Instant::now());
        assert_eq!(wheel(&mut app, p, Vec2::new(-15.0, 0.0), false), (1, 0));
    }

    /// Right 0.9 lines, details page opened and closed, right 0.3 lines: no move.
    #[test]
    fn horizontal_wheel_rest_reset_after_details() {
        let mut app = wheel_app();
        let p = egui::MouseWheelUnit::Point;
        for _ in 0..3 {
            assert_eq!(wheel(&mut app, p, Vec2::new(-15.0, 0.0), false), (0, 0));
        }
        app.model.enter(Instant::now());
        assert_eq!(app.model.page(), PageKind::Details);
        pass(&mut app, Vec::new());
        app.model.back(Instant::now());
        assert_eq!(app.model.page(), PageKind::Home);
        assert_eq!(wheel(&mut app, p, Vec2::new(-15.0, 0.0), false), (0, 0));
    }

    /// Smooth horizontal scrolling: 0.3 lines (15 points) per event, 4 events: 1 title right.
    #[test]
    fn smooth_horizontal_wheel_adds_up() {
        let mut app = wheel_app();
        let p = egui::MouseWheelUnit::Point;
        for _ in 0..3 {
            assert_eq!(wheel(&mut app, p, Vec2::new(-15.0, 0.0), false), (0, 0), "below 1 line: no move");
        }
        assert_eq!(wheel(&mut app, p, Vec2::new(-15.0, 0.0), false), (0, 1));
        // The rest (0.2) stays: 3 more events make 1.1 lines.
        for _ in 0..2 {
            wheel(&mut app, p, Vec2::new(-15.0, 0.0), false);
        }
        assert_eq!(wheel(&mut app, p, Vec2::new(-15.0, 0.0), false), (0, 2));
    }

    /// Shift + smooth vertical scrolling moves in the row like horizontal scrolling.
    #[test]
    fn shift_smooth_vertical_wheel_moves_in_row() {
        let mut app = wheel_app();
        let p = egui::MouseWheelUnit::Point;
        for _ in 0..3 {
            assert_eq!(wheel(&mut app, p, Vec2::new(0.0, -15.0), true), (0, 0));
        }
        assert_eq!(wheel(&mut app, p, Vec2::new(0.0, -15.0), true), (0, 1));
    }

    /// A change of direction starts again from 0: right 0.6, then left 0.6: no move.
    #[test]
    fn horizontal_wheel_direction_change_resets() {
        let mut app = wheel_app();
        let p = egui::MouseWheelUnit::Point;
        assert_eq!(wheel(&mut app, egui::MouseWheelUnit::Line, Vec2::new(-1.0, 0.0), false), (0, 1));
        assert_eq!(wheel(&mut app, p, Vec2::new(-30.0, 0.0), false), (0, 1));
        assert_eq!(wheel(&mut app, p, Vec2::new(30.0, 0.0), false), (0, 1));
        // Left 0.6 more makes 1.2 to the left: 1 title left. Without the reset, 0.6 right
        // and 1.2 left would give 0.6 left: no move.
        assert_eq!(wheel(&mut app, p, Vec2::new(30.0, 0.0), false), (0, 0));
    }

    /// `Line` units: 1 notch is 1 step in the row, as before (horizontal and Shift). The
    /// vertical wheel scrolls the page and leaves the focus (REQ-BRW-011).
    #[test]
    fn line_wheel_unchanged() {
        let mut app = wheel_app();
        assert_eq!(wheel(&mut app, egui::MouseWheelUnit::Line, Vec2::new(-1.0, 0.0), false), (0, 1));
        assert_eq!(wheel(&mut app, egui::MouseWheelUnit::Line, Vec2::new(-2.0, 0.0), false), (0, 3));
        assert_eq!(wheel(&mut app, egui::MouseWheelUnit::Line, Vec2::new(1.0, 0.0), false), (0, 2));
        assert_eq!(wheel(&mut app, egui::MouseWheelUnit::Line, Vec2::new(0.0, -1.0), true), (0, 3));
        assert_eq!(wheel(&mut app, egui::MouseWheelUnit::Line, Vec2::new(0.0, 1.0), true), (0, 2));
        assert_eq!(wheel(&mut app, egui::MouseWheelUnit::Line, Vec2::new(0.0, -1.0), false), (0, 2));
        assert_eq!(app.model.home.scroll, 120.0, "1 line: 1 notch, 120 points down");
        assert_eq!(wheel(&mut app, egui::MouseWheelUnit::Line, Vec2::new(0.0, 1.0), false), (0, 2));
        assert_eq!(app.model.home.scroll, 0.0);
    }

    // ---- UX-SMOOTH-SCROLL: input moves smoothly, other changes jump (REQ-UX-068) ----

    /// One frame of input as `ui` runs it (`scrolled_input`), at `now`.
    fn scroll_pass(app: &mut App, events: Vec<Event>, now: Instant) {
        app.ctx.begin_pass(egui::RawInput { events, ..Default::default() });
        app.scrolled_input(now);
        app.ctx.end_pass().textures_delta.clear();
    }

    /// The vertical wheel (REQ-UX-099): the target is 1 notch (120 points) down at once, the
    /// drawn position gets there within 400 ms, only down. 3 notches: at least 3 notches, with
    /// no jump back; one up while it moves stops it first, then goes back 1 notch from there. A change outside the input (a data reload) jumps.
    #[test]
    fn wheel_moves_smoothly() {
        use crate::browse_scroll::WHEEL_NOTCH as N;
        let mut app = wheel_app();
        let t0 = Instant::now();
        let notch = |dy: f32| Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: Vec2::new(0.0, dy), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::NONE };
        let down = notch(-1.0);
        scroll_pass(&mut app, vec![down.clone()], t0);
        assert_eq!(app.model.home.scroll, N);
        assert_eq!((app.scroll.page.pos(t0), app.scroll.page.target()), (0.0, N));
        assert!(app.scroll.page.flinging(), "a press or a key stops it");
        let mut last = 0.0;
        for ms in (0..=2000).step_by(10) {
            let p = app.scroll.page.pos(t0 + Duration::from_millis(ms));
            assert!(p >= last && p <= N);
            last = p;
        }
        assert!(app.scroll.page.pos(t0 + Duration::from_millis(100)) < N * 0.8, "it takes its time");
        assert_eq!(app.scroll.page.pos(t0 + Duration::from_millis(400)), N, "stopped within 400 ms");
        assert_eq!(app.scroll.page.pos(t0 + Duration::from_secs(2)), N);
        // 3 notches within 100 ms: 3 notches or more in all, no jump back.
        let t1 = t0 + Duration::from_secs(3);
        app.scroll.settle(t1);
        for k in 0..3 {
            let t = t1 + Duration::from_millis(30 * k);
            let before = app.scroll.page.pos(t);
            scroll_pass(&mut app, vec![down.clone()], t);
            assert_eq!(app.scroll.page.pos(t), before);
        }
        let to = app.scroll.page.target();
        assert!(to >= 4.0 * N && to == app.model.home.scroll, "{to}");
        // One up while it moves: on down to a stop, then up 1 notch from there.
        let t2 = t1 + Duration::from_millis(100);
        let mid = app.scroll.page.pos(t2);
        assert!(mid > N && mid < 4.0 * N, "{mid}");
        scroll_pass(&mut app, vec![notch(1.0)], t2);
        let to = app.scroll.page.target();
        assert_eq!(app.scroll.page.pos(t2), mid);
        let (mut far, mut last) = (mid, mid);
        for ms in 1..=3000 {
            let p = app.scroll.page.pos(t2 + Duration::from_millis(ms));
            assert!((p - last).abs() < 2.0, "{ms}: no jump {last} {p}");
            far = far.max(p);
            last = p;
        }
        assert!(far > mid && far < mid + 150.0, "{mid} {far}");
        assert!((to - (far - N)).abs() < 4.0, "{to} {far}");
        assert_eq!(last, to);
        // Not by the input (e.g. lines above came in): a jump.
        let t3 = t2 + Duration::from_secs(3);
        app.scroll.settle(t3);
        app.model.scroll_to(200.0);
        scroll_pass(&mut app, vec![], t3);
        assert!(!app.scroll.page.running());
        assert_eq!(app.scroll.page.pos(t3), app.model.home.scroll);
    }

    // ---- Y-BROWSE-PAGEKEYS (REQ-PLAY-079) ----

    fn plain(key: Key) -> Event {
        Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }
    }

    /// `Page Down` and `Page Up` move the target by the height of the view, the focus is a row
    /// fully in view in the same column; `End` and `Home` go to the last and the first row; at the
    /// two ends the keys move nothing. No row moves sideways, and no key asks for more cards.
    #[test]
    fn page_keys_on_the_home() {
        let mut app = flick_app();
        let mut t = Instant::now();
        app.model.home.rows[0].col = 1;
        app.model.take_logs();
        let v = app.model.home.view_h;
        app.model.scroll_to(f32::MAX);
        let end = app.model.home.scroll;
        app.model.scroll_to(0.0);
        assert!(end > v, "{end}");
        let last = app.model.home.rows.len() - 1;
        for (key, to, row) in [(Key::PageDown, v, None), (Key::PageUp, 0.0, Some(0)), (Key::End, end, Some(last)), (Key::End, end, Some(last)), (Key::PageDown, end, Some(last)), (Key::Home, 0.0, Some(0)), (Key::Home, 0.0, Some(0)), (Key::PageUp, 0.0, Some(0))] {
            let from = app.scroll.page.pos(t);
            scroll_pass(&mut app, vec![plain(key)], t);
            assert_eq!((app.model.home.scroll, app.scroll.page.target()), (to, to), "{key:?}");
            assert_eq!(app.scroll.page.pos(t), from, "{key:?}: no jump");
            assert_eq!(app.scroll.page.running(), from != to, "{key:?}");
            let h = &app.model.home;
            assert_eq!(h.rows[h.focus].col, 1.min(h.rows[h.focus].row.items.len() - 1), "{key:?}: the column");
            assert!(app.model.row_in_view(h.focus), "{key:?}: row {}", h.focus);
            assert!(row.is_none_or(|r| r == h.focus), "{key:?}: row {}", h.focus);
            t += Duration::from_secs(4);
            assert_eq!(app.scroll.page.pos(t), to, "{key:?}");
            app.scroll.settle(t);
        }
        assert!(app.model.home.rows.iter().all(|r| r.left == 0));
        assert!(!app.model.take_logs().iter().any(|l| l.contains("request")));
    }

    /// Quick presses add up: the second `Page Down` does not stop the first one; another key
    /// stops the page where it is.
    #[test]
    fn page_keys_add_up() {
        let mut app = flick_app();
        let t = Instant::now();
        app.model.home.view_h = 200.0;
        scroll_pass(&mut app, vec![plain(Key::PageDown)], t);
        scroll_pass(&mut app, vec![plain(Key::PageDown)], at(t, 50));
        assert_eq!(app.scroll.page.target(), 400.0);
        scroll_pass(&mut app, vec![plain(Key::PageUp)], at(t, 100));
        assert_eq!(app.scroll.page.target(), 200.0);
        scroll_pass(&mut app, vec![plain(Key::PageDown)], at(t, 120));
        let p = app.scroll.page.pos(at(t, 150));
        scroll_pass(&mut app, vec![plain(Key::F5)], at(t, 150));
        assert_eq!((app.scroll.page.target(), app.scroll.page.running()), (p, false));
    }

    /// The billboard and the top bar give the focus to the rows; at the top `Page Up` leaves it.
    /// A key with `Ctrl`, `Shift` or `Alt`, and the keys on the search page, do nothing.
    #[test]
    fn page_keys_from_the_bar_and_not_in_the_search() {
        let mut app = flick_app();
        let t = Instant::now();
        app.model.home.head.focus = Some(Focus::Nav(Nav::Home));
        scroll_pass(&mut app, vec![plain(Key::PageUp)], t);
        assert_eq!(app.model.home.head.focus, Some(Focus::Nav(Nav::Home)));
        for modifiers in [Modifiers::CTRL, Modifiers::SHIFT, Modifiers::ALT] {
            scroll_pass(&mut app, vec![Event::Key { key: Key::PageDown, physical_key: None, pressed: true, repeat: false, modifiers }], t);
            assert_eq!(app.model.home.scroll, 0.0, "{modifiers:?}");
        }
        scroll_pass(&mut app, vec![plain(Key::PageDown)], t);
        assert!(app.model.home.head.focus.is_none() && app.model.home.scroll > 0.0);
        let s = app.model.home.scroll;
        app.model.open_search(t);
        for (k, _) in PageKey::KEYS {
            app.ctx.begin_pass(egui::RawInput { events: vec![plain(k)], ..Default::default() });
            app.scrolled_input(t);
            assert!(app.ctx.input(|i| i.key_pressed(k)), "{k:?}: left for the text field");
            app.ctx.end_pass().textures_delta.clear();
        }
        assert_eq!(app.model.home.scroll, s);
    }

    /// Wheel inertia: a key or a press stops it where it is (REQ-UX-069 (12) (d)); the press
    /// clicks on its release (DEF-FLING-CLICK, REQ-UX-069 of a010c216 replaces (12) (d)'s "no
    /// details page"). A sideways wheel still moves the row one card, with no inertia.
    #[test]
    fn wheel_inertia_stops() {
        let mut app = flick_app();
        let t0 = Instant::now();
        let down = Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: Vec2::new(0.0, -1.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::NONE };
        for k in 0..5 {
            scroll_pass(&mut app, vec![down.clone()], at(t0, 33 * k));
        }
        let t = at(t0, 160);
        let p = app.scroll.page.pos(t);
        assert!(app.scroll.page.flinging() && p > 0.0 && p < 600.0, "{p}");
        let key = Event::Key { key: Key::ArrowRight, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        let far = app.model.home.scroll;
        assert!(far >= 600.0 && app.scroll.page.target() == far, "5 notches or more: the target {far}");
        assert_eq!(app.model.home.focus, 2, "the focus row 2");
        scroll_pass(&mut app, vec![key], t);
        // The key stops the wheel animation at `p` (the model's target goes from `far` to `p`). The
        // wheel left the focus row 2 half out of view at `p`, so the key (focus to column 1)
        // scrolls it into view: to 321.74, the bottom of the page. That is a plain smooth scroll
        // from `p` (no jump, no fling), not the wheel animation going on.
        assert!(!app.scroll.page.flinging());
        assert!(logged(&app, "fling stop src=wheel"), "{:?}", app.model.logs);
        assert_eq!(app.model.home.focus, 2);
        let to = app.model.home.scroll;
        assert!((to - 321.737).abs() < 0.01 && to > p, "scrolled to the focus row: {to} from {p}");
        assert_eq!((app.scroll.page.pos(t), app.scroll.page.target()), (p, to), "from p, no jump");
        assert_eq!(app.scroll.page.pos(at(t, 500)), to);
        // Again, a press on a card stops it; its release opens nothing.
        let t = at(t, 1000);
        scroll_pass(&mut app, vec![down.clone()], t);
        let p = app.scroll.page.pos(at(t, 100));
        scroll_pass(&mut app, vec![moved(600.0, 450.0), button(600.0, 450.0, true)], at(t, 100));
        assert!(!app.scroll.page.running());
        assert_eq!(app.model.home.scroll, p);
        scroll_pass(&mut app, vec![button(600.0, 450.0, false)], at(t, 150));
        assert!(!app.flick.no_click, "a wheel fling: the release clicks (DEF-FLING-CLICK)");
        // Sideways: one card, no inertia (REQ-UX-053).
        let right = Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: Vec2::new(-1.0, 0.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::NONE };
        let before = app.model.home.rows[app.model.home.focus].col;
        scroll_pass(&mut app, vec![right], at(t, 300));
        assert_eq!(app.model.home.rows[app.model.home.focus].col, before + 1);
        assert!(app.scroll.rows.iter().all(|a| !a.flinging()));
    }

    // ---- DEF-FLING-CLICK: a press on the wheel inertia clicks (REQ-UX-069, a010c216) ----

    /// One frame as `App::ui` draws the browse window on a 1280x720 screen: the input
    /// (`scrolled_input`), then the home page, or the details page as `App::ui` draws it, under
    /// an 80 px top bar. The clicks go through egui. Returns the drawn texts and their
    /// rectangles.
    fn ui_pass(app: &mut App, events: Vec<Event>, now: Instant) -> Vec<(String, Rect)> {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let area = Rect::from_min_max(Pos2::new(0.0, 80.0), screen.max);
        let ctx = app.ctx.clone();
        ctx.begin_pass(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() });
        app.scrolled_input(now);
        ctx.root_ui(|ui| {
            if app.model.page() == PageKind::Details {
                let ep = app.model.details.as_ref().map_or(0.0, |d| d.ep_top as f32);
                app.scroll.ep.follow(ep);
                let mut drag = details::EpDrag { clicks: !app.flick.no_click, ..Default::default() };
                details::draw_details(ui, area, &mut app.model, &mut |_, _, _| None, app.scroll.ep.pos(now), &mut drag, now);
                app.flick.ep = drag.list;
            } else {
                app.draw_home(ui, area, now);
            }
        });
        let mut out = ctx.end_pass();
        out.textures_delta.clear();
        fn walk(s: &egui::Shape, out: &mut Vec<(String, Rect)>) {
            match s {
                egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                _ => {}
            }
        }
        let mut texts = Vec::new();
        out.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
        texts
    }

    fn notch_down() -> Event {
        Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: Vec2::new(0.0, -1.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::NONE }
    }

    /// The home page drawn once; returns a point on the first card in view of the first row
    /// fully under the top bar, and that card's title id.
    fn home_card(app: &mut App, now: Instant) -> (Pos2, String) {
        ui_pass(app, vec![], now);
        let (ri, r) = *app.flick.rows.iter().find(|(_, r)| r.top() > 100.0 && r.bottom() < 700.0).expect("a row in view");
        let c = app.scroll.rows[ri].pos(now).floor() as usize;
        let edge = crate::theme::home::band_style(1280.0).left;
        (Pos2::new(edge + 40.0, r.center().y), app.model.home.rows[ri].row.items[c].id.clone())
    }

    fn logged(app: &App, what: &str) -> bool {
        app.model.logs.iter().any(|l| l.contains(what))
    }

    /// Issue #434 AC 1: on the home page, a press on a card within 500 ms of 1 notch down, no
    /// move, release: the inertia stops at the press (`fling stop src=wheel`) and that card's
    /// details page opens. A press that moves 10 px is a drag: no details page.
    #[test]
    fn fling_click_wheel_opens_card() {
        let mut app = wheel_app();
        let t0 = Instant::now();
        ui_pass(&mut app, vec![], t0);
        ui_pass(&mut app, vec![notch_down()], t0);
        let t = at(t0, 100);
        assert!(app.scroll.page.flinging());
        let (p, id) = home_card(&mut app, t);
        let at_press = app.scroll.page.pos(t);
        assert!(at_press > 0.0 && at_press < 120.0, "{at_press}");
        ui_pass(&mut app, vec![moved(p.x, p.y), button(p.x, p.y, true)], t);
        assert!(!app.scroll.page.flinging() && !app.scroll.page.running(), "it stops at the press");
        assert_eq!((app.scroll.page.pos(at(t, 300)), app.model.home.scroll), (at_press, at_press));
        assert!(logged(&app, "fling stop src=wheel"), "{:?}", app.model.logs);
        assert_eq!(app.model.page(), PageKind::Home, "not yet: on the release");
        ui_pass(&mut app, vec![button(p.x, p.y, false)], at(t, 60));
        assert_eq!(app.model.page(), PageKind::Details);
        assert_eq!(app.model.details.as_ref().unwrap().item.id, id);
        // A press on the wheel inertia that moves 10 px: a drag, no card.
        let mut app = wheel_app();
        ui_pass(&mut app, vec![], t0);
        ui_pass(&mut app, vec![notch_down()], t0);
        let (p, _) = home_card(&mut app, t);
        ui_pass(&mut app, vec![moved(p.x, p.y), button(p.x, p.y, true)], t);
        ui_pass(&mut app, vec![moved(p.x, p.y - 10.0)], at(t, 20));
        assert!(app.flick.dragging());
        ui_pass(&mut app, vec![button(p.x, p.y - 10.0, false)], at(t, 40));
        assert!(app.flick.no_click);
        assert_eq!(app.model.page(), PageKind::Home);
    }

    /// Issue #434 AC 1: the fling of a drag, of the touchpad, and of a drag with a wheel notch
    /// on it (lead decision 130 補充): a press with no move only stops it (`fling stop
    /// src=drag`), no details page (REQ-UX-069 (5), as before).
    #[test]
    fn fling_click_drag_only_stops() {
        for how in ["drag", "pad", "drag+wheel"] {
            let mut app = wheel_app();
            let t0 = Instant::now();
            ui_pass(&mut app, vec![], t0);
            let mut t = t0;
            if how == "pad" {
                ui_pass(&mut app, vec![moved(640.0, 650.0), pan(egui::TouchPhase::Start, 0.0, 0.0)], t);
                for k in 1..=10 {
                    t = at(t0, 10 * k);
                    ui_pass(&mut app, vec![pan(egui::TouchPhase::Move, 0.0, -30.0)], t);
                }
                t = at(t, 10);
                ui_pass(&mut app, vec![pan(egui::TouchPhase::End, 0.0, 0.0)], t);
            } else {
                ui_pass(&mut app, vec![moved(640.0, 650.0), button(640.0, 650.0, true)], t);
                for k in 1..=10 {
                    t = at(t0, 10 * k);
                    ui_pass(&mut app, vec![moved(640.0, 650.0 - 30.0 * k as f32)], t);
                }
                ui_pass(&mut app, vec![button(640.0, 350.0, false)], t);
            }
            assert!(app.scroll.page.flinging(), "{how}");
            if how == "drag+wheel" {
                t = at(t, 100);
                ui_pass(&mut app, vec![notch_down()], t);
                assert!(app.scroll.page.flinging(), "{how}: the notch goes on");
            }
            let t = at(t, 200);
            // A card under the pointer at the press (review N2 of PR #437): no details page all
            // the same.
            let (p, _) = home_card(&mut app, t);
            ui_pass(&mut app, vec![moved(p.x, p.y), button(p.x, p.y, true)], t);
            assert!(!app.scroll.page.flinging(), "{how}");
            assert!(logged(&app, "fling stop src=drag"), "{how}: {:?}", app.model.logs);
            ui_pass(&mut app, vec![button(p.x, p.y, false)], at(t, 60));
            assert!(app.flick.no_click, "{how}");
            assert_eq!(app.model.page(), PageKind::Home, "{how}: no details page");
        }
    }

    /// Issue #434 AC 1: on the details page, a press on a 類似影片 card while the wheel inertia
    /// moves the page opens that card; a press on the play button plays, as a click does.
    #[test]
    fn fling_click_wheel_details() {
        let f = fake();
        let open = || {
            let (mut app, _tx) = start_app();
            let (m, t) = ready_model(&f);
            app.model = m;
            let movie = f.search("選集", 0).unwrap().items.into_iter().find(|t| t.id == "89801").unwrap();
            app.model.open_details(ServiceId::Netflix, movie, t);
            settle(&mut app.model, &f, t);
            assert_eq!(app.model.page(), PageKind::Details);
            assert!(!app.model.details.as_ref().unwrap().similar.cards().is_empty());
            app
        };
        // The text in view, below `under` (a section heading: the fake's 類似影片 has titles of
        // the 選集 section too).
        let find = |texts: &[(String, Rect)], text: &str, under: Option<&str>| {
            let below = under.map_or(Some(f32::MIN), |h| texts.iter().find(|(s, _)| s == h).map(|(_, r)| r.bottom()))?;
            texts.iter().find(|(s, r)| s == text && r.top() > below.max(90.0) && r.bottom() < 710.0).map(|(_, r)| r.center())
        };
        // 類似影片: the page down notch by notch to show the section, then a notch more and a press.
        let mut app = open();
        let t0 = Instant::now();
        ui_pass(&mut app, vec![], t0);
        let (card, title) = {
            let d = app.model.details.as_ref().unwrap();
            let s = &d.similar.cards()[0].item;
            (s.id.clone(), s.title.clone())
        };
        let mut t = t0;
        let mut p = None;
        for k in 0..30 {
            t = at(t0, 2500 * k);
            let texts = ui_pass(&mut app, vec![], t);
            p = find(&texts, &title, Some("類似影片"));
            if p.is_some_and(|p| p.y < 600.0) {
                break;
            }
            ui_pass(&mut app, vec![notch_down()], t);
        }
        let p0 = p.expect("the 類似影片 card in view");
        ui_pass(&mut app, vec![notch_down()], t);
        let t = at(t, 100);
        assert!(app.scroll.ep.flinging(), "the wheel inertia moves the page");
        let texts = ui_pass(&mut app, vec![], t);
        let p = find(&texts, &title, Some("類似影片")).unwrap_or(p0);
        ui_pass(&mut app, vec![moved(p.x, p.y), button(p.x, p.y, true)], t);
        assert!(!app.scroll.ep.flinging());
        assert!(logged(&app, "fling stop src=wheel"), "{:?}", app.model.logs);
        ui_pass(&mut app, vec![button(p.x, p.y, false)], at(t, 60));
        assert!(logged(&app, &format!("similar open index=0 id={card}")), "{:?}", app.model.logs);
        assert_eq!(app.model.details.as_ref().unwrap().item.id, card);
        // The play button: the page down a notch, a press on it while it moves.
        let mut app = open();
        let t0 = Instant::now();
        let texts = ui_pass(&mut app, vec![], t0);
        let play = texts.iter().find(|(s, r)| s.contains("播放") && r.top() > 90.0).map(|(s, _)| s.clone()).expect("the play button");
        ui_pass(&mut app, vec![notch_down()], t0);
        let t = at(t0, 100);
        assert!(app.scroll.ep.flinging());
        let texts = ui_pass(&mut app, vec![], t);
        let p = find(&texts, &play, None).expect("the play button in view");
        ui_pass(&mut app, vec![moved(p.x, p.y), button(p.x, p.y, true)], t);
        assert!(!app.scroll.ep.flinging());
        assert!(app.model.play.is_none());
        ui_pass(&mut app, vec![button(p.x, p.y, false)], at(t, 60));
        assert!(app.model.play.is_some(), "the play button plays: {:?}", app.model.logs);
    }

    /// Review N3 of PR #437: on the details page of a show, a press on an episode line while the
    /// wheel inertia moves the page, no move, release. The press aligns the page to a whole line
    /// in `STEP`, so another line is under the pointer at the release; the episode pressed plays.
    #[test]
    fn fling_click_wheel_episode_after_align() {
        use crate::theme::detail::EP_H;
        let f = fake();
        let (mut app, _tx) = start_app();
        let (m, t) = ready_model(&f);
        app.model = m;
        let show = f.search("接力測試", 0).unwrap().items.remove(0);
        app.model.open_details(ServiceId::Netflix, show, t);
        settle(&mut app.model, &f, t);
        assert_eq!(app.model.page(), PageKind::Details);
        // A line's rectangle as drawn by the pass before the last (`read_response`): each check
        // draws 2 passes at the same time.
        let ep_rect = |app: &App, i: usize| app.ctx.read_response(egui::Id::unique(("episode", i))).map(|r| r.rect);
        let n = app.model.details.as_ref().unwrap().episodes.len();
        // One notch down, then a time with the page past half a line: the press aligns it on to
        // the next line, up by `shift` points. The lines may start below the window (the hero
        // picture of UX-DETAIL-HERO): notch by notch until a line with a line after it is fully
        // in view at that time.
        let mut t0 = Instant::now();
        let (mut t, mut shift, mut found) = (t0, 0.0, None);
        for _ in 0..20 {
            ui_pass(&mut app, vec![], t0);
            ui_pass(&mut app, vec![notch_down()], t0);
            assert!(app.scroll.ep.flinging(), "the page scrolls");
            shift = 0.0;
            for ms in (100..700).step_by(20) {
                t = at(t0, ms);
                let e = app.scroll.ep.pos(t);
                shift = (e.round() - e) * EP_H;
                if shift > 20.0 {
                    break;
                }
            }
            assert!(shift > 20.0, "{shift}");
            ui_pass(&mut app, vec![], t);
            ui_pass(&mut app, vec![], t);
            found = (0..n).find(|&i| i + 1 < n && ep_rect(&app, i).is_some_and(|r| r.top() > 100.0 && r.bottom() < 700.0));
            if found.is_some() {
                break;
            }
            // Not yet: let the notch end, then the next one.
            t0 = at(t0, 3000);
        }
        let k = found.expect("a line in view");
        let r = ep_rect(&app, k).unwrap();
        // Near its bottom: the line after it comes under the pointer when the page moves up.
        let p = Pos2::new(r.center().x, r.bottom() - shift / 2.0);
        ui_pass(&mut app, vec![moved(p.x, p.y), button(p.x, p.y, true)], t);
        assert!(!app.scroll.ep.flinging() && app.scroll.ep.running(), "it aligns in STEP");
        assert!(logged(&app, "fling stop src=wheel"), "{:?}", app.model.logs);
        let tr = t + crate::theme::scroll::STEP + Duration::from_millis(50);
        ui_pass(&mut app, vec![], tr);
        ui_pass(&mut app, vec![], tr);
        assert_eq!(app.scroll.ep.pos(tr), app.scroll.ep.target(), "aligned");
        assert!(!ep_rect(&app, k).unwrap().contains(p), "another line under the pointer now");
        assert!((0..n).any(|i| i != k && ep_rect(&app, i).is_some_and(|r| r.contains(p))));
        assert!(app.model.play.is_none());
        ui_pass(&mut app, vec![button(p.x, p.y, false)], tr);
        let want = app.model.details.as_ref().unwrap().episodes[k].id.clone();
        let req = app.model.play.as_ref().unwrap_or_else(|| panic!("no play: {:?}", app.model.logs));
        assert_eq!(req.id.id, want, "the episode pressed, not the one under the release");
    }

    /// Lead decision 157: a wheel notch during a drag fling of the page ends the fling: the
    /// target is the farther of 1 notch from where it is and the brake point (not from the
    /// fling's end), no jump, the speed goes on, it stops within 300 ms. The other way: no jump, the speed goes down.
    #[test]
    fn wheel_during_page_fling() {
        use crate::browse_scroll::WHEEL_NOTCH as N;
        for dy in [-1.0, 1.0] {
            let mut app = flick_app();
            let t0 = Instant::now();
            let t = drag_by(&mut app, 600.0, 650.0, 0.0, -30.0, 10, t0);
            scroll_pass(&mut app, vec![button(600.0, 350.0, false)], t);
            let tw = at(t, 300);
            let p1 = app.scroll.page.pos(tw);
            let v0 = (app.scroll.page.pos(at(tw, 1)) - p1) / 0.001;
            let notch = Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: Vec2::new(0.0, dy), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::NONE };
            scroll_pass(&mut app, vec![notch], tw);
            assert_eq!(app.scroll.page.pos(tw), p1, "{dy}: no jump");
            let v1 = (app.scroll.page.pos(at(tw, 17)) - app.scroll.page.pos(at(tw, 1))) / 0.016;
            eprintln!("notch {dy} at {p1:.1}: target {:.1}, speed {v0:.0} -> {v1:.0} px/s", app.scroll.page.target());
            if dy < 0.0 {
                // The farther of 1 notch and the brake point (the guide leads the position by 2v/w).
                let brake = p1 + 2.0 * v0 / 90.0 + v0 * v0 / (2.0 * crate::browse_scroll::WHEEL_ACC as f32);
                assert!((app.scroll.page.target() - brake.max(p1 + N)).abs() <= 2.0, "{} {brake}", app.scroll.page.target());
                assert!(v1 >= 0.8 * v0 && v1 <= v0 + 1.0, "{v0} {v1}");
                assert_eq!(app.scroll.page.pos(at(tw, 300)), app.scroll.page.target(), "stops within 300 ms");
            } else {
                assert!(v1 > 0.0 && v1 < v0, "{v0} {v1}");
            }
        }
    }

    /// The details page: the vertical wheel scrolls the episode list one line per notch, with
    /// inertia (REQ-UX-069 (12) (f)); the focused episode stays in view.
    #[test]
    fn wheel_details_episode_list() {
        let (mut app, _tx) = start_app();
        let f = fake();
        let (m, t) = ready_model(&f);
        app.model = m;
        let show = f.search("接力測試", 0).unwrap().items.remove(0);
        app.model.open_details(ServiceId::Netflix, show, t);
        settle(&mut app.model, &f, t);
        assert_eq!(app.model.page(), PageKind::Details);
        let d = app.model.details.as_mut().unwrap();
        assert!(d.episodes.len() >= 3, "{}", d.episodes.len());
        // 2 lines in view, nothing above them.
        d.fit = details::PageFit { head: 0.0, view: 2.0 * crate::theme::detail::EP_H, ..details::PageFit::default() };
        let t0 = Instant::now();
        scroll_pass(&mut app, vec![], t0);
        let down = Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: Vec2::new(0.0, -1.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::NONE };
        scroll_pass(&mut app, vec![down], t0);
        let d = app.model.details.as_ref().unwrap();
        assert_eq!((d.ep_top, d.ep_focus), (1, 1), "the focus stays in view");
        assert!(app.scroll.ep.flinging());
        assert!(app.scroll.ep.pos(at(t0, 100)) < 0.8);
        assert_eq!(app.scroll.ep.pos(at(t0, 2000)), 1.0);
    }

    /// A key that moves the row: the row's first column moves smoothly to its new place.
    #[test]
    fn row_moves_smoothly() {
        let mut app = wheel_app();
        app.model.home.vis_cols = 2;
        let t0 = Instant::now();
        let right = Event::Key { key: Key::ArrowRight, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        scroll_pass(&mut app, vec![right.clone()], t0);
        assert!(!app.scroll.rows[0].running(), "col 1 is in view: no scroll");
        scroll_pass(&mut app, vec![right], t0);
        assert_eq!(app.model.home.rows[0].left, 1);
        let a = app.scroll.rows[0];
        assert!(a.running());
        assert_eq!((a.pos(t0), a.target()), (0.0, 1.0));
        assert_eq!(a.pos(t0 + crate::theme::scroll::STEP), 1.0);
    }

    // ---- UX-FLICK-SCROLL: drag and fling (REQ-UX-069) ----

    /// `wheel_app` with the areas the drawing would set: the page under a 80 px top bar, row 1's
    /// cards at y 400 to 535, one card column 250 px.
    fn flick_app() -> App {
        let mut app = wheel_app();
        app.flick.area = Some(Rect::from_min_max(Pos2::new(0.0, 80.0), Pos2::new(1280.0, 720.0)));
        app.flick.rows = vec![(1, Rect::from_min_max(Pos2::new(0.0, 400.0), Pos2::new(1280.0, 535.0)))];
        app.flick.step = 250.0;
        app.model.home.view_h = 640.0;
        app
    }

    fn at(t0: Instant, ms: u64) -> Instant {
        t0 + Duration::from_millis(ms)
    }

    fn button(x: f32, y: f32, pressed: bool) -> Event {
        Event::PointerButton { pos: Pos2::new(x, y), button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
    }

    fn moved(x: f32, y: f32) -> Event {
        Event::PointerMoved(Pos2::new(x, y))
    }

    fn pan(phase: egui::TouchPhase, dx: f32, dy: f32) -> Event {
        Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: Vec2::new(dx, dy), phase, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::NONE }
    }

    /// Press at `x`,`y` at `t0`, `n` moves of `dx`,`dy` every 10 ms. Returns the time of the
    /// last move.
    fn drag_by(app: &mut App, x: f32, y: f32, dx: f32, dy: f32, n: u64, t0: Instant) -> Instant {
        scroll_pass(app, vec![moved(x, y), button(x, y, true)], t0);
        for k in 1..=n {
            scroll_pass(app, vec![moved(x + dx * k as f32, y + dy * k as f32)], at(t0, 10 * k));
        }
        at(t0, 10 * n)
    }

    /// REQ-UX-069 (1): up 300 px in 300 ms, 200 ms still, release: the page 300 px down, no
    /// fling, no click.
    #[test]
    fn flick_slow_drag_no_fling() {
        let mut app = flick_app();
        let t0 = Instant::now();
        let t = drag_by(&mut app, 600.0, 650.0, 0.0, -10.0, 30, t0);
        assert_eq!(app.model.home.scroll, 300.0);
        assert_eq!(app.scroll.page.pos(t), 300.0);
        assert!(!app.scroll.page.running(), "follows the hand, no animation");
        scroll_pass(&mut app, vec![button(600.0, 350.0, false)], at(t, 200));
        assert!(app.flick.no_click, "a drag is no click");
        assert!(app.flick.g.is_none());
        assert!(!app.scroll.page.flinging());
        assert_eq!(app.scroll.page.pos(at(t, 1000)), 300.0);
        scroll_pass(&mut app, vec![], at(t, 210));
        assert!(!app.flick.no_click, "the next frame takes clicks again");
    }

    /// REQ-UX-069 (2), (5): up 300 px in 100 ms and release: it goes on down, one way only,
    /// stops within 2 s, more than 300 px in all. A press while it slides stops it where it is,
    /// and its release is no click.
    #[test]
    fn flick_fast_drag_flings_and_press_stops() {
        let mut app = flick_app();
        let t0 = Instant::now();
        let t = drag_by(&mut app, 600.0, 650.0, 0.0, -30.0, 10, t0);
        scroll_pass(&mut app, vec![button(600.0, 350.0, false)], t);
        assert!(app.scroll.page.flinging());
        let target = app.scroll.page.target();
        assert!(target > 300.0 && app.model.home.scroll == target, "{target}");
        let mut last = 300.0;
        for ms in (0..=2000).step_by(10) {
            let p = app.scroll.page.pos(at(t, ms));
            assert!(p >= last && p <= target, "{ms}: {p}");
            last = p;
        }
        assert_eq!(app.scroll.page.pos(at(t, 2000)), target);
        // A press at 300 ms, no move: it stops there.
        let ts = at(t, 300);
        let p = app.scroll.page.pos(ts);
        assert!(p > 300.0 && p < target);
        scroll_pass(&mut app, vec![moved(600.0, 350.0), button(600.0, 350.0, true)], ts);
        assert!(!app.scroll.page.flinging() && !app.scroll.page.running());
        assert_eq!((app.scroll.page.pos(at(ts, 500)), app.model.home.scroll), (p, p));
        assert!(!app.flick.no_click, "not yet: on the release");
        scroll_pass(&mut app, vec![button(600.0, 350.0, false)], at(ts, 50));
        assert!(app.flick.no_click, "stopped a fling: no click");
    }

    /// PR #370 review nit (UX-CONTEXT-MENU-PLAYER): a press on the right-click menu and a drag
    /// from it go to the menu only: the page under it does not move, and its fling goes on.
    #[test]
    fn flick_ignored_under_context_menu() {
        let mut app = flick_app();
        let t0 = Instant::now();
        let t = drag_by(&mut app, 600.0, 650.0, 0.0, -30.0, 10, t0);
        scroll_pass(&mut app, vec![button(600.0, 350.0, false)], t);
        assert!(app.scroll.page.flinging());
        let target = app.scroll.page.target();
        app.ctx.begin_pass(egui::RawInput::default());
        let screen = Rect::from_min_max(Pos2::ZERO, Pos2::new(1280.0, 720.0));
        app.ctxmenu.open(&app.ctx, "episode", vec![crate::context_menu::Item::new("play", "播放這一集")], Pos2::new(600.0, 300.0), screen, false, CtxTarget::Episode(0));
        app.ctx.end_pass().textures_delta.clear();
        assert!(app.ctxmenu.is_open());
        let ts = at(t, 100);
        let t2 = drag_by(&mut app, 650.0, 320.0, 0.0, -30.0, 10, ts);
        scroll_pass(&mut app, vec![button(650.0, 20.0, false)], t2);
        assert!(app.flick.g.is_none() && !app.flick.no_click, "no gesture under the menu");
        assert!(app.scroll.page.flinging(), "the fling goes on");
        assert_eq!((app.scroll.page.target(), app.model.home.scroll), (target, target));
    }

    /// REQ-UX-069 (4): a press that moves 4 px is a click; 10 px is a drag (no click).
    #[test]
    fn flick_click_threshold() {
        let mut app = flick_app();
        let t0 = Instant::now();
        drag_by(&mut app, 600.0, 450.0, 0.0, -4.0, 1, t0);
        assert!(!app.flick.dragging());
        scroll_pass(&mut app, vec![button(600.0, 446.0, false)], at(t0, 50));
        assert!(!app.flick.no_click);
        assert_eq!(app.model.home.scroll, 0.0);
        let t1 = at(t0, 1000);
        drag_by(&mut app, 600.0, 450.0, 10.0, 0.0, 1, t1);
        assert!(app.flick.dragging());
        scroll_pass(&mut app, vec![button(610.0, 450.0, false)], at(t1, 50));
        assert!(app.flick.no_click);
    }

    /// REQ-UX-069 (3), (7): left 200 px on row 1 (with 20 px down): the row moves on, the page
    /// stays; the release aligns it to a whole card in `STEP`.
    #[test]
    fn flick_row_drag_aligns() {
        let mut app = flick_app();
        app.model.home.vis_cols = 2;
        let t0 = Instant::now();
        let t = drag_by(&mut app, 900.0, 450.0, -20.0, 2.0, 10, t0);
        assert_eq!(app.scroll.rows[1].pos(t), 0.8, "200 / 250 columns");
        assert_eq!(app.model.home.rows[1].left, 1, "the target: the nearest card");
        assert_eq!(app.model.home.scroll, 0.0, "the page stays");
        scroll_pass(&mut app, vec![button(700.0, 470.0, false)], at(t, 200));
        let a = app.scroll.rows[1];
        assert!(a.running() && !a.flinging(), "slow: it aligns");
        assert_eq!(a.pos(at(t, 200) + crate::theme::scroll::STEP), 1.0);
        assert_eq!(app.model.home.scroll, 0.0);
        // Fast: a fling, then aligned to a whole card, within 2 s.
        let t1 = at(t, 1000);
        let t2 = drag_by(&mut app, 900.0, 450.0, -30.0, 0.0, 10, t1);
        scroll_pass(&mut app, vec![button(600.0, 450.0, false)], t2);
        let a = app.scroll.rows[1];
        assert!(a.flinging());
        let left = app.model.home.rows[1].left as f32;
        assert!(left > 2.0, "{left}");
        assert_eq!((a.target(), a.pos(at(t2, 2000))), (left, left));
        let r = &app.model.home.rows[1];
        assert!(r.col >= r.left && r.col < r.left + 2, "the focus card in view: {} {}", r.col, r.left);
    }

    /// Lead decision 135 (UX-FLICK-SNAP): row 1 from column `c0`, dragged `dx` every 10 ms
    /// `n` times, released. Returns the release position, the release time and the row.
    fn row_fling(c0: usize, dx: f32, n: u64) -> (f32, Instant, crate::browse_scroll::ScrollAnim, usize) {
        let mut app = flick_app();
        app.model.home.vis_cols = 2;
        app.model.home.rows[1].left = c0;
        let t0 = Instant::now();
        scroll_pass(&mut app, vec![], t0);
        assert_eq!(app.scroll.rows[1].pos(t0), c0 as f32);
        let t = drag_by(&mut app, 900.0, 450.0, dx, 0.0, n, t0);
        let p = app.scroll.rows[1].pos(t);
        scroll_pass(&mut app, vec![button(900.0 + dx * n as f32, 450.0, false)], t);
        let len = app.model.home.rows[1].row.items.len();
        assert_eq!(app.scroll.rows[1].target(), app.model.home.rows[1].left as f32);
        (p, t, app.scroll.rows[1], len)
    }

    /// Lead decision 135 (UX-FLICK-SNAP): a row's fling at a small speed (250 px/s), just over
    /// the threshold (210), a middle one (700, 800) and over the limit (8000) goes straight to
    /// a whole card in one move: from the release position, one way only, never past the card,
    /// at the card within 2 s. A fast one stops at the row's end.
    #[test]
    fn flick_row_fling_stops_on_card() {
        for (dx, n) in [(-2.5, 12), (-2.1, 12), (-7.0, 12), (-8.0, 12), (-100.0, 12)] {
            let (p, t, a, len) = row_fling(0, dx, n);
            let to = a.target();
            assert!(a.flinging() && to.fract() == 0.0 && to > p, "{dx}: {p} -> {to}");
            assert_eq!(a.pos(t), p, "{dx}: no jump");
            let mut last = p;
            for ms in (0..=2000).step_by(5) {
                let x = a.pos(at(t, ms));
                assert!(x >= last && x <= to, "{dx} {ms}: {x} {last} {to}");
                last = x;
            }
            assert_eq!(a.pos(at(t, 1700)), to, "{dx}: stopped on the card");
            if dx == -100.0 {
                assert_eq!(to, (len - 2) as f32, "the row's end");
            }
        }
        // Leftwards from column 3: the same, the other way.
        let (p, t, a, _) = row_fling(3, 7.0, 12);
        let to = a.target();
        assert!(a.flinging() && to.fract() == 0.0 && to < p, "{p} -> {to}");
        let mut last = p;
        for ms in (0..=2000).step_by(5) {
            let x = a.pos(at(t, ms));
            assert!(x <= last && x >= to, "{ms}: {x}");
            last = x;
        }
        assert_eq!(a.pos(at(t, 1700)), to);
    }

    /// Lead decision 135, rule 4: a slow fling whose nearest card is behind the release (the
    /// card it was on) aligns back to it in `STEP`, one way, from the release position at once.
    #[test]
    fn flick_row_fling_back_to_card() {
        // 210 px/s for 50 ms: 10.5 px (0.042 columns) past column 3, natural end 3.462.
        let (p, t, a, _) = row_fling(3, -2.1, 5);
        assert!((p - 3.042).abs() < 1e-4, "{p}");
        assert_eq!(a.target(), 3.0);
        assert!(a.running() && !a.flinging());
        assert_eq!(a.pos(t), p);
        let mut last = p;
        for ms in 1..=300 {
            let x = a.pos(at(t, ms));
            assert!(x <= last && x >= 3.0, "{ms}: {x}");
            last = x;
        }
        assert!(a.pos(at(t, 10)) < p, "it moves at once");
        assert_eq!(a.pos(at(t, 200)), 3.0);
    }

    /// REQ-UX-069 (6): a fast fling near the bottom stops at the page end, never past it.
    #[test]
    fn flick_stops_at_page_end() {
        let mut app = flick_app();
        app.model.scroll_to(f32::MAX);
        let end = app.model.home.scroll;
        assert!(end > 300.0);
        app.model.scroll_to(end - 100.0);
        scroll_pass(&mut app, vec![], Instant::now());
        let t0 = Instant::now();
        let t = drag_by(&mut app, 600.0, 650.0, 0.0, -5.0, 10, t0);
        scroll_pass(&mut app, vec![button(600.0, 600.0, false)], t);
        assert_eq!(app.scroll.page.target(), end);
        for ms in 0..=2000 {
            assert!(app.scroll.page.pos(at(t, ms)) <= end);
        }
        assert_eq!(app.scroll.page.pos(at(t, 2000)), end);
    }

    /// REQ-UX-069 (8), lead decision 115: a touchpad sequence scrolls with the fingers, `End`
    /// flings; without `End` the fling starts 100 ms after the last move. Wheel events without
    /// `Start` are the wheel: no fling.
    #[test]
    fn flick_touchpad() {
        use egui::TouchPhase::{End, Move, Start};
        let mut app = flick_app();
        let t0 = Instant::now();
        scroll_pass(&mut app, vec![moved(600.0, 200.0), pan(Start, 0.0, 0.0)], t0);
        for k in 1..=10 {
            scroll_pass(&mut app, vec![pan(Move, 0.0, -30.0)], at(t0, 10 * k));
        }
        assert_eq!(app.model.home.scroll, 300.0);
        assert!(!app.scroll.page.running());
        scroll_pass(&mut app, vec![pan(End, 0.0, 0.0)], at(t0, 110));
        assert!(app.flick.g.is_none() && app.scroll.page.flinging());
        assert!(app.scroll.page.target() > 300.0);
        assert!(!app.flick.no_click, "the touchpad is no press");
        // Again without `End`: nothing before 100 ms, the fling at 100 ms.
        let t1 = at(t0, 3000);
        scroll_pass(&mut app, vec![pan(Start, 0.0, 0.0)], t1);
        assert!(!app.scroll.page.flinging(), "Start stops the fling");
        let base = app.model.home.scroll;
        for k in 1..=5 {
            scroll_pass(&mut app, vec![pan(Move, 0.0, 30.0)], at(t1, 10 * k));
        }
        assert_eq!(app.model.home.scroll, base - 150.0);
        scroll_pass(&mut app, vec![], at(t1, 50 + 99));
        assert!(app.flick.g.is_some());
        scroll_pass(&mut app, vec![], at(t1, 50 + 100));
        assert!(app.flick.g.is_none() && app.scroll.page.flinging());
        assert!(app.scroll.page.target() < base - 150.0);
        // A key stops it.
        let key = Event::Key { key: Key::ArrowDown, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        scroll_pass(&mut app, vec![key], at(t1, 300));
        assert!(!app.scroll.page.flinging());
        // `Move` without `Start` (a wheel): the wheel scroll (REQ-BRW-011), no gesture.
        let mut app = flick_app();
        scroll_pass(&mut app, vec![moved(600.0, 200.0), pan(Move, 0.0, -30.0)], t0);
        assert!(app.flick.g.is_none(), "no touchpad sequence");
        assert!(app.scroll.page.flinging(), "the wheel inertia (lead decision 130)");
        assert_eq!(app.model.home.scroll, 30.0);
        // Sideways on a row: the row moves with the fingers.
        let mut app = flick_app();
        scroll_pass(&mut app, vec![moved(600.0, 450.0), pan(Start, 0.0, 0.0)], t0);
        scroll_pass(&mut app, vec![pan(Move, -125.0, 0.0)], at(t0, 10));
        assert_eq!(app.scroll.rows[1].pos(at(t0, 10)), 0.5);
        assert_eq!(app.model.home.scroll, 0.0);
    }

    /// The script's drag and touchpad actions expand to timed items.
    #[test]
    fn script_drag_items() {
        let s = parse_script("1:drag=100,200,0,-300,100,50;3:swipe=0,-30,3,10;4:swipe=5,0,1,10,noend;5:drag=1,2;6:pan=start");
        let items: Vec<(u128, &str)> = s.iter().map(|(t, a)| (t.as_millis(), a.as_str())).collect();
        assert_eq!(items[0], (1000, "press=100,200"));
        assert_eq!(items[1], (1010, "move=100.0,170.0"));
        assert_eq!(items[10], (1100, "move=100.0,-100.0"));
        assert_eq!(items[11], (1150, "release=100.0,-100.0"));
        assert_eq!(&items[12..17], &[(3000, "pan=start"), (3010, "pan=0,-30"), (3020, "pan=0,-30"), (3030, "pan=0,-30"), (3040, "pan=end")]);
        assert_eq!(&items[17..19], &[(4000, "pan=start"), (4010, "pan=5,0")]);
        assert_eq!(items[19], (6000, "pan=start"), "the bad drag is dropped");
        assert_eq!(items.len(), 20);
        assert_eq!(pan_arg("0,-30"), Some((egui::TouchPhase::Move, Vec2::new(0.0, -30.0))));
        assert_eq!(pan_arg("end"), Some((egui::TouchPhase::End, Vec2::ZERO)));
        assert_eq!(pan_arg("x"), None);
    }

    /// The drag threshold is egui's click limit, as for the player (REQ-PLAY-044).
    #[test]
    fn flick_threshold_is_egui_click_limit() {
        assert_eq!(egui::Context::default().options(|o| o.input_options.max_click_dist), crate::theme::flick::DRAG_START);
    }

    #[test]
    fn start_flag_failed_start() {
        let (mut app, tx) = start_app();
        assert!(!starting(&app));
        app.start_play(play_req("7", "7"), Instant::now());
        assert!(matches!(app.mode, Mode::Starting(_)));
        assert!(starting(&app), "set while the start runs");
        assert!(app.starting_screen(), "the loading screen instead of the page (REQ-UX-070)");
        assert_eq!(app.loading, Some("play"));
        tx.send(()).unwrap();
        poll_until_ended(&mut app);
        assert!(app.model.notice.is_some(), "the error is shown");
        assert!(!starting(&app), "cleared after a failed start");
        assert!(!app.starting_screen() && app.loading.is_none(), "the error ends the loading screen");
    }

    #[test]
    fn start_flag_cancel_then_join() {
        // Esc or Ctrl-C (`check_interrupt`): cancel, then join the start thread.
        let (mut app, tx, entered) = gated_app();
        app.start_play(play_req("7", "7"), Instant::now());
        entered.recv_timeout(Duration::from_secs(10)).expect("the start thread is in the opener");
        assert_eq!(app.loading, Some("play"));
        app.cancel_start("Ctrl-C", Instant::now());
        assert!(matches!(app.mode, Mode::Browse));
        assert!(app.loading.is_none() && !app.starting_screen(), "the cancel ends the loading screen");
        assert!(starting(&app), "the cancelled start thread may still hold a license");
        drop(tx);
        app.join_pending();
        assert!(!starting(&app), "cleared once the cancelled start is joined");
    }

    #[test]
    fn start_flag_waiting_then_start() {
        // A new start while a cancelled one runs: the loading screen (Waiting), then the start.
        let (mut app, tx, entered) = gated_app();
        app.start_play(play_req("7", "7"), Instant::now());
        entered.recv_timeout(Duration::from_secs(10)).expect("the start thread is in the opener");
        app.cancel_start("Esc", Instant::now());
        app.start_play(play_req("7", "7"), Instant::now());
        assert!(matches!(app.mode, Mode::Waiting(_)));
        assert!(starting(&app));
        // Cancel of the waiting start: the old thread is still there.
        app.cancel_start("Esc", Instant::now());
        assert!(starting(&app));
        app.start_play(play_req("7", "7"), Instant::now());
        assert!(matches!(app.mode, Mode::Waiting(_)));
        tx.send(()).unwrap();
        tx.send(()).unwrap();
        poll_until_ended(&mut app);
        assert!(app.pending.is_empty());
        assert!(!starting(&app), "cleared after the waiting start ran and failed");
    }

    #[test]
    fn start_flag_pending_done() {
        let (mut app, tx, entered) = gated_app();
        app.start_play(play_req("7", "7"), Instant::now());
        entered.recv_timeout(Duration::from_secs(10)).expect("the start thread is in the opener");
        app.cancel_start("Esc", Instant::now());
        assert!(!app.pending_done());
        assert!(starting(&app));
        drop(tx);
        let end = Instant::now() + Duration::from_secs(10);
        while !app.pending_done() {
            assert!(Instant::now() < end, "start thread did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!starting(&app));
    }

    fn ready_model(src: &FakeSource) -> (Model, Instant) {
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t);
        m.home.vis_cols = 5;
        m.home.view_h = VIEW_H;
        settle(&mut m, src, t);
        assert_eq!(m.home.sections[0].load, Load::Ready);
        (m, t)
    }

    // ---- REQ-UX-089: page events

    fn row_ids(m: &Model, ri: usize) -> Vec<String> {
        m.home.rows[ri].row.items.iter().map(|t| t.id.clone()).collect()
    }

    /// `update_page` of the fake sends `UpdatePage` once and the answer decides: no `modifiedPage`
    /// leaves rows, focus and scroll as they were; the log line has the result and no row name.
    #[test]
    fn page_update_unchanged() {
        let src = fake();
        let (mut m, t) = ready_model(&src);
        m.home.focus = 2;
        m.home.rows[2].col = 3;
        let before: Vec<Vec<String>> = (0..m.home.rows.len()).map(|i| row_ids(&m, i)).collect();
        m.take_logs();
        m.page_event(ServiceId::Netflix, PageEvent::ExitPlayer);
        settle(&mut m, &src, t);
        let logs = m.take_logs();
        assert_eq!(logs.iter().filter(|l| l.contains("page update")).collect::<Vec<_>>(), ["[netflix] page update event=exit-player result=unchanged"]);
        assert_eq!((0..m.home.rows.len()).map(|i| row_ids(&m, i)).collect::<Vec<_>>(), before);
        assert_eq!((m.home.focus, m.home.rows[2].col), (2, 3));
    }

    /// A `modifiedPage` gives the "continue watching" row again: its order is the answer's, the
    /// other rows, the focus and the scroll stay, the card details cache goes. Focus on a card of
    /// the new row: it follows the card; not in it: the first card.
    #[test]
    fn page_update_modified() {
        let mut src = fake();
        let (m0, _) = ready_model(&src);
        let ids = row_ids(&m0, 0);
        let new: Vec<TitleRef> = ids.iter().take(6).rev().map(|id| src.titles.get(id).unwrap().item.clone()).collect();
        let want: Vec<String> = new.iter().map(|t| t.id.clone()).collect();
        src.page.modified = Some(("continueWatching".into(), new));
        let (mut m, t) = ready_model(&src);
        m.home.focus = 3;
        m.home.rows[3].col = 2;
        m.home.rows[0].col = 4;
        m.home.rows[0].left = 1;
        m.card_meta.insert(key(ServiceId::Netflix, "81034"), Meta::Failed);
        let others: Vec<Vec<String>> = (1..m.home.rows.len()).map(|i| row_ids(&m, i)).collect();
        m.take_logs();
        m.page_event(ServiceId::Netflix, PageEvent::ExitPlayer);
        settle(&mut m, &src, t);
        assert!(m.take_logs().contains(&"[netflix] page update event=exit-player result=modified".to_string()));
        assert_eq!(row_ids(&m, 0), want);
        assert_eq!((1..m.home.rows.len()).map(|i| row_ids(&m, i)).collect::<Vec<_>>(), others);
        assert_eq!((m.home.focus, m.home.rows[3].col), (3, 2), "focus stays");
        assert!(!m.card_meta.contains_key(&key(ServiceId::Netflix, "81034")), "details cache cleared");
        // Focus in the replaced row: on the same card, else the first.
        for (col, left) in [(4usize, 1usize), (0, 0)] {
            let (mut m, t) = ready_model(&src);
            (m.home.focus, m.home.rows[0].col, m.home.rows[0].left) = (0, col, left.min(col));
            let card = m.home.rows[0].row.items[col].id.clone();
            m.page_event(ServiceId::Netflix, PageEvent::ExitPlayer);
            settle(&mut m, &src, t);
            let at = want.iter().position(|w| *w == card);
            assert_eq!((m.home.focus, m.home.rows[0].col), (0, at.unwrap_or(0)), "card {card}");
        }
        // A card that is not in the new row: the first card.
        let (mut m, t) = ready_model(&src);
        (m.home.focus, m.home.rows[0].col) = (0, 10);
        m.page_event(ServiceId::Netflix, PageEvent::ExitPlayer);
        settle(&mut m, &src, t);
        assert_eq!((m.home.rows[0].col, m.home.rows[0].left), (0, 0));
    }

    /// A failed `UpdatePage` (`fail` op `update`): `result=error`, rows as they were, one line.
    #[test]
    fn page_update_error() {
        let mut src = fake();
        src.fail = vec![FakeFail { op: "update".into(), from: Duration::ZERO, to: Duration::from_secs(3600) }];
        let (mut m, t) = ready_model(&src);
        let before: Vec<Vec<String>> = (0..m.home.rows.len()).map(|i| row_ids(&m, i)).collect();
        m.take_logs();
        m.page_event(ServiceId::Netflix, PageEvent::ExitPlayer);
        settle(&mut m, &src, t);
        let logs = m.take_logs();
        assert_eq!(logs.iter().filter(|l| l.contains("page ")).collect::<Vec<_>>(), ["[netflix] page update event=exit-player result=error kind=network"]);
        assert_eq!((0..m.home.rows.len()).map(|i| row_ids(&m, i)).collect::<Vec<_>>(), before);
    }

    /// The timeout: one `page refresh` line, the rows are those of the data, a row with the same
    /// cards keeps its scroll, the card details cache goes.
    #[test]
    fn page_refresh_timeout() {
        let mut src = fake();
        let (m0, _) = ready_model(&src);
        let ids = row_ids(&m0, 0);
        src.page.modified = Some(("continueWatching".into(), ids.iter().take(3).map(|id| src.titles.get(id).unwrap().item.clone()).collect()));
        let (mut m, t) = ready_model(&src);
        // A changed row (by `UpdatePage`), then the timeout gives the data's rows again.
        m.page_event(ServiceId::Netflix, PageEvent::ExitPlayer);
        settle(&mut m, &src, t);
        assert_eq!(row_ids(&m, 0).len(), 3);
        (m.home.focus, m.home.rows[2].col, m.home.rows[2].left) = (2, 3, 2);
        m.card_meta.insert(key(ServiceId::Netflix, "81034"), Meta::Failed);
        m.take_logs();
        m.page_event(ServiceId::Netflix, PageEvent::Timeout);
        settle(&mut m, &src, t);
        let logs = m.take_logs();
        assert_eq!(logs.iter().filter(|l| l.contains("page ")).collect::<Vec<_>>(), ["[netflix] page refresh event=timeout"]);
        assert_eq!(row_ids(&m, 0), ids.iter().take(PER_ROW).cloned().collect::<Vec<_>>());
        assert_eq!((m.home.focus, m.home.rows[2].col, m.home.rows[2].left), (2, 3, 2), "same cards: column and scroll stay");
        assert!(!m.card_meta.contains_key(&key(ServiceId::Netflix, "81034")));
    }

    /// Back from a play: `UpdatePage` when the page has the exit-player event; the timeout
    /// that came during the play first (the page is read again); no event, no request.
    #[test]
    fn page_after_play_picks_the_event() {
        let (mut app, _tx) = start_app();
        let now = Instant::now();
        let jobs = |app: &mut App| std::mem::take(&mut app.model.out).into_iter().map(|(j, _)| j).collect::<Vec<_>>();
        let job = |event| Job::PageUpdate { service: ServiceId::Netflix, event };
        jobs(&mut app);
        app.page_after_play(ServiceId::Netflix, now);
        assert!(jobs(&mut app).is_empty(), "no events read yet");
        app.events.insert(ServiceId::Netflix, PageTimer { exit_player: false, timeout_at: None });
        app.page_after_play(ServiceId::Netflix, now);
        assert!(jobs(&mut app).is_empty(), "no exit-player event, no timeout");
        app.events.insert(ServiceId::Netflix, PageTimer { exit_player: true, timeout_at: Some(now + Duration::from_secs(60)) });
        app.page_after_play(ServiceId::Netflix, now);
        assert_eq!(jobs(&mut app), [job(PageEvent::ExitPlayer)]);
        app.events.insert(ServiceId::Netflix, PageTimer { exit_player: true, timeout_at: Some(now) });
        app.page_after_play(ServiceId::Netflix, now);
        assert_eq!(jobs(&mut app), [job(PageEvent::Timeout)], "the timeout came during the play: the page is read again, no UpdatePage");
        assert_eq!(app.events[&ServiceId::Netflix].timeout_at, None);
    }

    /// The timer reads the page again once, only while the browse view shows (not during a start).
    #[test]
    fn page_timer_fires_in_browse_only() {
        let (mut app, _tx) = start_app();
        let now = Instant::now();
        app.events.insert(ServiceId::Netflix, PageTimer { exit_player: true, timeout_at: Some(now) });
        app.start_play(play_req("7", "7"), now);
        assert!(!matches!(app.mode, Mode::Browse));
        app.page_timers(now);
        assert_eq!(app.events[&ServiceId::Netflix].timeout_at, Some(now), "not while a play starts");
        app.cancel_start("Esc", now);
        app.page_timers(now);
        assert_eq!(app.events[&ServiceId::Netflix].timeout_at, None);
    }

    fn play_of(id: &str) -> PlayReq {
        PlayReq { id: TitleKey::new(ServiceId::Netflix, id), title: TitleKey::new(ServiceId::Netflix, id), trailer: false }
    }

    /// REQ-UX-089 (7): a title in the "continue watching" row moves to the first place; a title in
    /// another row is inserted there; its cards in all rows get the stop position; watched: full
    /// bar; the focus stays on its card; no such row: none is added.
    #[test]
    fn local_progress_moves_inserts_and_fills() {
        let src = fake();
        let (mut m, _) = ready_model(&src);
        let cw = row_ids(&m, 0);
        // Moved: the 3rd card of the row.
        m.home.focus = 0;
        m.home.rows[0].col = 1;
        let kept = cw[1].clone();
        assert!(!m.local_progress(&play_of(&cw[2]), 0, false), "no position, no change");
        assert!(m.local_progress(&play_of(&cw[2]), 100, false));
        assert!(m.take_logs().contains(&"[netflix] home progress local pos=100 watched=0 row=moved".to_string()));
        let now = row_ids(&m, 0);
        assert_eq!((now[0].as_str(), now.len()), (cw[2].as_str(), cw.len()));
        assert_eq!(m.home.rows[0].row.items[now.iter().position(|i| *i == kept).unwrap()].id, kept);
        assert_eq!(m.home.rows[0].col, now.iter().position(|i| *i == kept).unwrap(), "the column stays on its card");
        let t = &m.home.rows[0].row.items[0];
        assert_eq!(t.bookmark_s, Some(100));
        // Inserted: a title of another row; its cards in the other rows get the progress too.
        let other = row_ids(&m, 1).into_iter().find(|i| !row_ids(&m, 0).contains(i)).unwrap();
        let len = m.home.rows[0].row.length;
        assert!(m.local_progress(&play_of(&other), 60, false));
        assert!(m.take_logs().contains(&"[netflix] home progress local pos=60 watched=0 row=inserted".to_string()));
        assert_eq!((row_ids(&m, 0)[0].clone(), m.home.rows[0].row.length), (other.clone(), len + 1));
        let marks: Vec<_> = m.home.rows.iter().flat_map(|r| &r.row.items).filter(|t| t.id == other).map(|t| t.bookmark_s).collect();
        assert!(marks.len() >= 2 && marks.iter().all(|b| *b == Some(60)), "{marks:?}");
        // Watched: the bar is full.
        let rt = m.home.rows[0].row.items[0].runtime_s.unwrap();
        assert!(m.local_progress(&play_of(&other), rt, true));
        assert!(m.take_logs().contains(&format!("[netflix] home progress local pos={rt} watched=1 row=moved")));
        assert_eq!(progress(&m.home.rows[0].row.items[0]), Some(1.0));
        // Not Netflix: nothing.
        let mut d = play_of(&other);
        d.title = TitleKey::new(ServiceId::Disney, &other);
        assert!(!m.local_progress(&d, 60, false));
        // No "continue watching" row: none is added, the cards get the progress.
        let ri = (0..m.home.rows.len()).find(|&i| m.home.rows[i].row.context == CONTINUE).unwrap();
        m.home.rows.remove(ri);
        let n = m.home.rows.len();
        assert!(m.local_progress(&play_of(&other), 30, false));
        assert!(m.take_logs().contains(&"[netflix] home progress local pos=30 watched=0 row=none".to_string()));
        assert_eq!(m.home.rows.len(), n);
    }

    /// A show: the card shows the episode that played (season, number, title), its bookmark.
    #[test]
    fn local_progress_show_episode() {
        let src = fake();
        let (mut m, t) = ready_model(&src);
        let show = m.home.rows[0].row.items[0].clone();
        m.open_details(ServiceId::Netflix, show.clone(), t);
        settle(&mut m, &src, t);
        let ep = m.details.as_ref().unwrap().episodes.iter().find(|e| e.number == 5).cloned().expect("episode 5");
        let req = PlayReq { id: TitleKey::new(ServiceId::Netflix, &ep.id), title: TitleKey::new(ServiceId::Netflix, &show.id), trailer: false };
        assert!(m.local_progress(&req, 70, false));
        assert!(m.take_logs().contains(&"[netflix] home progress local pos=70 watched=0 row=moved".to_string()));
        let Some(Cur::Ready(Some(c))) = m.cur.get(&key(ServiceId::Netflix, &show.id)) else { panic!("current episode") };
        assert_eq!((c.id.as_str(), c.season, c.number, c.bookmark_s), (ep.id.as_str(), Some(ep.season), Some(5), Some(70)));
        assert_eq!(m.home.rows[0].row.items[0].bookmark_s, Some(70));
    }

    /// The local progress goes when the service's rows come: `UpdatePage` with a `modifiedPage`.
    #[test]
    fn local_progress_replaced_by_service_rows() {
        let mut src = fake();
        let (m0, _) = ready_model(&src);
        let ids = row_ids(&m0, 0);
        src.page.modified = Some((CONTINUE.into(), ids.iter().take(4).map(|id| src.titles.get(id).unwrap().item.clone()).collect()));
        let (mut m, t) = ready_model(&src);
        let other = row_ids(&m, 1).into_iter().find(|i| !ids.contains(i)).unwrap();
        m.local_progress(&play_of(&other), 60, false);
        assert_eq!(row_ids(&m, 0)[0], other);
        m.page_event(ServiceId::Netflix, PageEvent::ExitPlayer);
        settle(&mut m, &src, t);
        assert_eq!(row_ids(&m, 0), ids.iter().take(4).cloned().collect::<Vec<_>>(), "the service's order, not the local one");
    }

    /// The events of the fake: from `config.json`; the timeout counts from the last home read.
    #[test]
    fn fake_page_events() {
        let mut src = fake();
        let e = src.page_events();
        assert!(e.exit_player);
        assert!(e.timeout_in.is_some_and(|d| d > Duration::from_secs(3000)));
        src.page.timeout_s = Some(0.0);
        assert_eq!(src.page_events().timeout_in, None, "a time that passed is no event");
        src.page = FakePage::default();
        assert_eq!(src.page_events(), crate::service::PageEvents::default());
    }

    /// The notifications of the fake (UX-NOTIFY): the default file, the 9 and the read ones, and a
    /// dir or a name without a file (no notifications, no bell).
    #[test]
    fn fake_notifications_load() {
        let dir = fixtures();
        let ids = |name: &str| FakeSource::fake_notifications(&dir, name).unwrap().map(|l| l.iter().map(|n| (n.is_read, n.title_id)).collect::<Vec<_>>());
        assert_eq!(ids(FAKE_NOTIFICATIONS), Some(vec![(false, Some(81000)), (false, Some(81001)), (false, None)]));
        assert_eq!(ids("notifications-9.json").map(|l| l.len()), Some(9));
        assert_eq!(ids("notifications-read.json").map(|l| l.iter().all(|n| n.0)), Some(true));
        assert_eq!(ids("none.json"), None);
        assert_eq!(ids("../titles.json"), None, "a file name only");
        let all = FakeSource::fake_notifications(&dir, FAKE_NOTIFICATIONS).unwrap().unwrap();
        assert!(all.iter().all(|n| n.image.as_ref().is_some_and(|i| std::path::Path::new(&i.url).exists())), "the pictures are files of the fixture");
        // The source gives them without a request, and the Disney+ fake has none.
        let src = FakeSource::load(&dir).unwrap();
        assert_eq!(Source::notifications(&src).map(|l| l.len()), Some(3));
        assert_eq!(Source::notifications(&FakeSource::load_disney(&dir).unwrap().unwrap()), None);
    }

    #[test]
    fn fake_source_loads() {
        let f = FakeSource::load(&fixtures()).unwrap();
        assert_eq!(f.delay, Duration::from_millis(500));
        let f = fake();
        let h = f.home(HOME_ROWS, PER_ROW).unwrap();
        assert!(h.rows.len() >= 5, "rows {}", h.rows.len());
        for r in &h.rows {
            assert_eq!(r.items.len(), PER_ROW.min(r.length), "row {}", r.name);
            // The ranked row of home-ux.json (UX-HOME) has 10 items, its card test row 5 (UX-CARD).
            assert!(r.length >= 20 || r.context == "topTen" || r.name == "卡片測試", "row {}", r.name);
        }
        let next = f.row_op(&h.rows[1], PER_ROW as u32, HOME_ROWS, PER_ROW).unwrap();
        let RowOutcome::Page(p) = next else { panic!("not a page") };
        assert_eq!(p.items.len(), PAGE as usize);
        let show = h.rows.iter().flat_map(|r| &r.items).find(|t| t.kind == Kind::Show).unwrap();
        let d = f.details(&show.id).unwrap();
        assert!(!d.synopsis.is_empty() && d.year.is_some() && d.maturity.is_some());
        let s = f.seasons(&show.id).unwrap();
        assert!(s.len() >= 2);
        let e = f.episodes(&s[1].id, 0).unwrap();
        assert_eq!(e.items.len() as u32, s[1].episode_count);
        assert!(e.items.iter().all(|e| e.season == s[1].number && e.runtime_s.is_some()));
        assert!(f.search("zzqqxx123", 0).unwrap().items.is_empty());
        assert!(!f.search("山城", 0).unwrap().items.is_empty());
        assert!(!f.search("river", 0).unwrap().items.is_empty());
        let cw = f.continue_watching().unwrap().unwrap();
        assert_eq!(cw.context, "continueWatching");
        let poster = h.rows[0].items[0].poster.as_ref().unwrap();
        assert!(Path::new(&poster.url).is_file(), "poster file {}", poster.url);
    }

    /// Netflix ids keep their poster cache id; other ids get a stable hash (N2).
    #[test]
    fn poster_ids() {
        let n = |id: &str| poster_id(&TitleKey::new(ServiceId::Netflix, id));
        let d = |id: &str| poster_id(&TitleKey::new(ServiceId::Disney, id));
        assert_eq!(n("81014"), 81014);
        assert_eq!(d("entity-a"), d("entity-a"));
        assert_ne!(d("entity-a"), d("entity-b"));
        assert_ne!(n("007"), 7);
    }

    #[test]
    fn fake_fail_window() {
        let mut f = fake();
        f.fail.push(FakeFail::parse("home:0:30").unwrap());
        assert_eq!(f.home(1, 1), Err(CatalogError::Network));
        assert!(f.details("81000").is_ok());
        f.fail = vec![FakeFail::parse("all:0:0.001").unwrap()];
        std::thread::sleep(Duration::from_millis(5));
        assert!(f.home(1, 1).is_ok());
        assert!(FakeFail::parse("home:x:1").is_err());
        assert!(FakeFail::parse("home:1").is_err());
    }

    /// The progress bar value is the fixture's bookmark / runtime (5 %, 10 %, ...).
    #[test]
    fn continue_watching_progress() {
        let f = fake();
        let h = f.home(HOME_ROWS, PER_ROW).unwrap();
        let cw = h.rows.iter().find(|r| r.context == "continueWatching").unwrap();
        let raw: Value = serde_json::from_str(&std::fs::read_to_string(fixtures().join("home.json")).unwrap()).unwrap();
        let prog = &raw["rows"][0]["progress"];
        for (i, t) in cw.items.iter().enumerate() {
            let p = prog[t.id.as_str()].as_array().unwrap();
            let want = p[0].as_f64().unwrap() / p[1].as_f64().unwrap();
            let got = progress(t).unwrap() as f64;
            assert!((got - want).abs() < 1e-4, "item {i}: {got} vs {want}");
            assert!((got * 100.0 - (5 + (i * 5) % 95) as f64).abs() < 0.1, "item {i}: {got}");
        }
        assert_eq!(progress(&TitleRef { bookmark_s: Some(10), runtime_s: None, ..cw.items[0].clone() }), None);
    }

    #[test]
    fn search_debounce() {
        let t0 = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t0);
        m.out.clear();
        m.open_search(t0);
        let mut text = String::new();
        for (i, c) in "abcdefghij".chars().enumerate() {
            let now = t0 + Duration::from_millis(50 * i as u64);
            text.push(c);
            m.search_edit(text.clone(), now);
            let wait = m.tick(now).unwrap();
            assert_eq!(wait, DEBOUNCE);
            // A frame between two keys sends nothing either.
            assert!(m.tick(now + Duration::from_millis(25)).is_some());
        }
        let last = t0 + Duration::from_millis(450);
        assert!(m.tick(last + Duration::from_millis(299)).is_some());
        assert!(m.out.is_empty());
        assert_eq!(m.tick(last + DEBOUNCE), None);
        assert_eq!(m.out.len(), 1);
        assert!(matches!(&m.out[0].0, Job::Search { term: s, .. } if s == "abcdefghij"));
        assert_eq!(m.logs.iter().filter(|l| l.contains("search send term_len=10")).count(), 1);
        assert!(!m.logs.iter().any(|l| l.contains("abcdefghij")), "term not logged");
        // Same term again: nothing new.
        m.search_edit("abcdefghij ".into(), last + Duration::from_secs(1));
        m.tick(last + Duration::from_secs(2));
        assert_eq!(m.out.len(), 1);
    }

    #[test]
    fn stale_results_dropped() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        // Open a title, then leave before its details come back.
        m.enter(t);
        assert_eq!(m.page(), PageKind::Details);
        let (job, pgen) = m.out.remove(0);
        assert!(matches!(job, Job::Details(_)));
        m.out.clear();
        m.back(t);
        assert_eq!(m.page(), PageKind::Home);
        // Open another title; the old reply must not fill it.
        m.move_focus(Dir::Right, t);
        m.enter(t);
        let reply = run_job(&f, &job);
        m.apply(Done { job, pgen, reply }, t);
        let d = m.details.as_ref().unwrap();
        assert_eq!(d.load, Load::Loading);
        assert!(d.data.is_none());
        assert!(m.logs.iter().any(|l| l.contains("drop stale Details")));
        settle(&mut m, &f, t);
        let d = m.details.as_ref().unwrap();
        assert_eq!(d.data.as_ref().unwrap().id, d.item.id);

        // A search reply for an older term is dropped.
        m.back(t);
        m.open_search(t);
        m.search_edit("山城".into(), t);
        m.tick(t + DEBOUNCE);
        let old = m.out.pop().unwrap();
        m.search_edit("river".into(), t + DEBOUNCE);
        m.tick(t + DEBOUNCE * 2);
        let reply = run_job(&f, &old.0);
        m.apply(Done { job: old.0, pgen: old.1, reply }, t);
        assert_eq!(m.search.groups[0].load, Load::Loading);
        settle(&mut m, &f, t);
        assert!(m.search.groups[0].results.iter().all(|r| r.title.to_lowercase().contains("river")));

        // Episodes of a season the user left are dropped.
        m.back(t);
        let show = m.home.rows.iter().flat_map(|r| &r.row.items).find(|t| t.kind == Kind::Show).unwrap().clone();
        m.open_details(ServiceId::Netflix, show, t);
        settle(&mut m, &f, t);
        let first = m.details.as_ref().unwrap().episodes.clone();
        m.select_season(1, t);
        let old = m.out.pop().unwrap();
        m.select_season(0, t);
        let reply = run_job(&f, &old.0);
        m.apply(Done { job: old.0, pgen: old.1, reply }, t);
        assert_eq!(m.details.as_ref().unwrap().ep_load, Some(Load::Loading));
        settle(&mut m, &f, t);
        assert_eq!(m.details.as_ref().unwrap().episodes, first);
    }

    // ---- DEF-BRW-VWHEEL: the vertical wheel scrolls the page (REQ-BRW-011, lead decision 105) ----

    /// Scroll down by 40 points (one wheel line) until `stop` holds; at most 200 steps.
    fn wheel_until(m: &mut Model, dy: f32, t: Instant, stop: impl Fn(&Model) -> bool) {
        for _ in 0..200 {
            if stop(m) {
                return;
            }
            m.wheel_scroll(dy, t);
        }
        panic!("wheel did not get there: scroll={}", m.home.scroll);
    }

    fn fully_out(m: &Model, ri: usize) -> bool {
        let (s, v) = (m.home.scroll, m.home.view_h);
        row_y(m, ri).is_some_and(|y| y + ROW_H <= s || y >= s + v)
    }

    /// Down: equal steps; the focus stays while its row is partly in view, then goes to the
    /// first fully visible row at the same place (3rd tile), with no scroll. `→` moves in that
    /// row and does not scroll back.
    #[test]
    fn wheel_down_moves_focus_off_screen_only() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        m.move_focus(Dir::Right, t);
        m.move_focus(Dir::Right, t);
        assert_eq!((m.home.focus, m.home.rows[0].col, m.home.scroll), (0, 2, 0.0));
        let mut last = 0.0;
        for i in 0..3 {
            m.wheel_scroll(40.0, t);
            assert_eq!(m.home.scroll - last, 40.0, "step {i}");
            last = m.home.scroll;
            assert_eq!(m.home.focus, 0, "row 0 still in view");
        }
        wheel_until(&mut m, 40.0, t, |m| m.home.focus != 0);
        assert!(fully_out(&m, 0));
        let ri = m.home.focus;
        let first_full = (0..m.home.rows.len()).find(|&r| m.row_in_view(r)).unwrap();
        assert_eq!((ri, m.home.rows[ri].col), (first_full, 2));
        assert!(m.logs.iter().any(|l| l.ends_with(&format!("focus row={ri} col=2 via=wheel"))), "{:?}", m.logs);
        assert!(m.logs.last().unwrap().contains(&format!("wheel dy=40 scroll={:.0} top=", m.home.scroll)));
        let s = m.home.scroll;
        m.move_focus(Dir::Right, t);
        assert_eq!((m.home.focus, m.home.rows[ri].col, m.home.scroll), (ri, 3, s), "no jump back");
        // Down to a row below the view: the page scrolls only as far as needed.
        while m.row_in_view(m.home.focus + 1) {
            m.move_focus(Dir::Down, t);
            assert_eq!(m.home.scroll, s);
        }
        m.move_focus(Dir::Down, t);
        let y = row_y(&m, m.home.focus).unwrap();
        assert_eq!(m.home.scroll, y + ROW_H - m.home.view_h);
        assert!(m.row_in_view(m.home.focus));
    }

    /// Up: the focused row goes out at the bottom; the focus goes to the last fully visible row.
    #[test]
    fn wheel_up_moves_focus_to_last_full_row() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        wheel_until(&mut m, 40.0, t, |m| m.home.focus >= 3);
        let start = m.home.focus;
        m.home.rows[start].col = 1;
        wheel_until(&mut m, -40.0, t, |m| m.home.focus != start);
        assert!(fully_out(&m, start));
        let ri = m.home.focus;
        let last_full = (0..m.home.rows.len()).rev().find(|&r| m.row_in_view(r)).unwrap();
        assert_eq!((ri, m.home.rows[ri].col), (last_full, 1));
        // `↑` from there: the row above is fully in view, no scroll.
        let s = m.home.scroll;
        if ri > 0 && m.row_in_view(ri - 1) {
            m.move_focus(Dir::Up, t);
            assert_eq!(m.home.scroll, s);
        }
    }

    /// A shorter row: the focus goes to its last tile.
    #[test]
    fn wheel_focus_to_shorter_row_last_tile() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        for r in m.home.rows.iter_mut().skip(1) {
            r.row.items.truncate(3);
        }
        m.home.rows[0].col = 5;
        wheel_until(&mut m, 40.0, t, |m| m.home.focus != 0);
        assert_eq!(m.home.rows[m.home.focus].col, 2);
    }

    /// The billboard with the focus: the focus goes to the rows once it is fully out of view.
    /// The top bar keeps the focus.
    #[test]
    fn wheel_billboard_and_bar_focus() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        assert!(m.home.head.shown().is_some());
        assert!(m.head_key(Dir::Up, t));
        assert!(matches!(m.home.head.focus, Some(Focus::Billboard(_))));
        m.wheel_scroll(home::BILLBOARD_H - 1.0, t);
        assert!(m.home.head.focus.is_some(), "billboard partly in view");
        m.wheel_scroll(1.0, t);
        assert_eq!(m.home.head.focus, None);
        assert!(m.row_in_view(m.home.focus));
        m.home.head.focus = Some(Focus::Nav(Nav::Home));
        m.wheel_scroll(10_000.0, t);
        assert_eq!(m.home.head.focus, Some(Focus::Nav(Nav::Home)));
    }

    /// A section that comes in above the view keeps the rows in view in place.
    #[test]
    fn wheel_view_stays_when_section_comes_above() {
        let t = Instant::now();
        let srcs = both();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        let jobs = std::mem::take(&mut m.out);
        let ds = jobs.iter().find(|(j, _)| j.service() == ServiceId::Disney).unwrap().clone();
        let nf = jobs.iter().find(|(j, _)| j.service() == ServiceId::Netflix).unwrap().clone();
        let reply = run_job(srcs[&ServiceId::Disney].as_ref(), &ds.0);
        m.apply(Done { job: ds.0, pgen: ds.1, reply }, t);
        m.wheel_scroll(300.0, t);
        let top = m.home.top;
        let (name, off) = (m.home.rows[top].row.name.clone(), m.home.scroll - row_y(&m, top).unwrap());
        let reply = run_job(srcs[&ServiceId::Netflix].as_ref(), &nf.0);
        m.apply(Done { job: nf.0, pgen: nf.1, reply }, t);
        let top = m.home.top;
        assert_eq!(m.home.rows[top].service, ServiceId::Disney);
        assert_eq!((m.home.rows[top].row.name.clone(), m.home.scroll - row_y(&m, top).unwrap()), (name, off));
    }

    #[test]
    fn focus_bounds() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        m.move_focus(Dir::Up, t);
        assert_eq!((m.home.focus, m.home.rows[0].col), (0, 0), "first row, up");
        m.move_focus(Dir::Left, t);
        assert_eq!(m.home.rows[0].col, 0, "first column, left");
        for _ in 0..30 {
            m.move_focus(Dir::Down, t);
        }
        assert_eq!(m.home.focus, m.home.rows.len() - 1, "last row, down");
        assert!(m.row_in_view(m.home.focus), "focused row visible");
        // Row 4 has 30 items: 20 first, then one more page of 10.
        let ri = 4;
        assert_eq!(m.home.rows[ri].row.length, 30);
        m.home.focus = ri;
        m.out.clear();
        for i in 0..19 {
            m.move_focus(Dir::Right, t);
            let r = &m.home.rows[ri];
            assert!(r.col >= r.left && r.col < r.left + m.home.vis_cols, "col visible at step {i}");
        }
        assert_eq!(m.home.rows[ri].col, 19);
        let jobs: Vec<_> = m.out.iter().filter(|(j, _)| matches!(j, Job::Row { .. })).collect();
        assert_eq!(jobs.len(), 1, "one page request when the row end is in view");
        assert!(matches!(&jobs[0].0, Job::Row { service: ServiceId::Netflix, index: 4, from: 20, .. }));
        // While it loads, right at the row end stays.
        m.move_focus(Dir::Right, t);
        assert_eq!(m.home.rows[ri].col, 19);
        settle(&mut m, &f, t);
        assert_eq!(m.home.rows[ri].row.items.len(), 30);
        assert_eq!(m.home.rows[ri].next, None);
        for _ in 0..20 {
            m.move_focus(Dir::Right, t);
        }
        assert_eq!(m.home.rows[ri].col, 29, "last item, right stays");
        assert!(m.out.is_empty(), "no request after the end");
        // Each row keeps its own column.
        m.move_focus(Dir::Up, t);
        assert_eq!(m.home.rows[ri - 1].col, 0);
        m.move_focus(Dir::Down, t);
        assert_eq!(m.home.rows[ri].col, 29);
        let focus_logs = m.logs.iter().filter(|l| l.contains(" focus row=")).count();
        assert!(focus_logs >= 70, "one focus line per move: {focus_logs}");
    }

    #[test]
    fn details_back_keeps_focus_and_seasons_switch() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        let ri = m.home.rows.iter().position(|r| r.row.context == "genre" && r.row.items.iter().any(|t| t.kind == Kind::Show)).unwrap();
        let ci = m.home.rows[ri].row.items.iter().position(|t| t.kind == Kind::Show).unwrap();
        m.click_home(ri, ci, t);
        assert_eq!(m.page(), PageKind::Details);
        settle(&mut m, &f, t);
        let d = m.details.as_ref().unwrap();
        assert!(d.seasons.len() >= 2);
        assert_eq!(d.episodes.len() as u32, d.seasons[0].episode_count);
        m.move_focus(Dir::Right, t);
        settle(&mut m, &f, t);
        let d = m.details.as_ref().unwrap();
        assert_eq!(d.season, 1);
        assert!(d.episodes.iter().all(|e| e.season == d.seasons[1].number));
        m.back(t);
        assert_eq!(m.page(), PageKind::Home);
        assert_eq!((m.home.focus, m.home.rows[ri].col), (ri, ci));
        assert!(m.logs.last().unwrap().ends_with(&format!("focus row={ri} col={ci}")));
    }

    #[test]
    fn error_then_retry() {
        let mut f = fake();
        f.fail.push(FakeFail { op: "home".into(), from: Duration::ZERO, to: Duration::from_secs(3600) });
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t);
        settle(&mut m, &f, t);
        assert!(matches!(m.home.sections[0].load, Load::Failed(_)));
        assert!(m.failed());
        assert!(m.logs.iter().any(|l| l.contains("error page=home retry")));
        f.fail.clear();
        m.enter(t);
        assert_eq!(m.home.sections[0].load, Load::Loading);
        settle(&mut m, &f, t);
        assert_eq!(m.home.sections[0].load, Load::Ready);
    }

    #[test]
    fn loader_one_per_kind() {
        struct Slow(std::sync::Mutex<Vec<String>>);
        impl Source for Slow {
            fn home(&self, _: usize, _: usize) -> Res<Home> {
                Err(CatalogError::Network)
            }
            fn row_op(&self, _: &Row, _: u32, _: usize, _: usize) -> Res<RowOutcome> {
                Err(CatalogError::Network)
            }
            fn details(&self, _: &str) -> Res<Details> {
                Err(CatalogError::Network)
            }
            fn seasons(&self, _: &str) -> Res<Vec<Season>> {
                Err(CatalogError::Network)
            }
            fn episodes(&self, _: &str, _: u32) -> Res<Page<Episode>> {
                Err(CatalogError::Network)
            }
            fn search(&self, term: &str, _: u32) -> Res<Page<TitleRef>> {
                self.0.lock().unwrap().push(term.to_string());
                std::thread::sleep(Duration::from_millis(100));
                Ok(Page { items: Vec::new(), next: None })
            }
            fn continue_watching(&self) -> Res<Option<Row>> {
                Ok(None)
            }
        }
        let src = Arc::new(Slow(Default::default()));
        let mut l = Loader::new(netflix(src.clone()), Arc::new(|| {}));
        for (i, t) in ["a", "b", "c"].iter().enumerate() {
            l.submit(Job::Search { service: ServiceId::Netflix, term: t.to_string() }, i as u64);
        }
        let mut got = Vec::new();
        let t0 = Instant::now();
        while got.len() < 2 && t0.elapsed() < Duration::from_secs(5) {
            got.extend(l.poll().into_iter().map(|d| d.pgen));
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(got, vec![0, 2]);
        assert_eq!(*src.0.lock().unwrap(), vec!["a".to_string(), "c".to_string()]);
        assert!(l.idle());
    }

    /// F1: row page requests of other rows wait in a FIFO queue; none is lost.
    #[test]
    fn row_requests_queue_per_row() {
        let mut f = fake();
        f.delay = Duration::from_millis(50);
        let src: Arc<FakeSource> = Arc::new(f);
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t);
        m.home.vis_cols = 5;
        settle(&mut m, src.as_ref(), t);
        let mut l = Loader::new(netflix(src.clone()), Arc::new(|| {}));
        // Rows A, B, C: each scrolled so its end is in view, one after the other.
        let rows = [1usize, 2, 3];
        let before: Vec<usize> = rows.iter().map(|&i| m.home.rows[i].row.items.len()).collect();
        for &i in &rows {
            m.home.rows[i].left = 15;
            m.maybe_more(i, t);
            for (job, g) in m.out.drain(..) {
                l.submit(job, g);
            }
        }
        assert!(rows.iter().all(|&i| m.home.rows[i].loading));
        assert_eq!(l.waiting(), 1, "C waits while A and B run (REQ-BRW-013)");
        // Same row again while waiting: replaces its own entry, no second entry.
        l.submit(Job::Row { service: ServiceId::Netflix, index: 3, row: m.home.rows[3].row.clone(), from: 20 }, m.generation((Slot::Home, Some(ServiceId::Netflix))));
        assert_eq!(l.waiting(), 1);
        let t0 = Instant::now();
        let mut done = 0;
        while (done < 3 || !l.idle()) && t0.elapsed() < Duration::from_secs(5) {
            for d in l.poll() {
                done += 1;
                m.apply(d, Instant::now());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(l.idle() && l.waiting() == 0);
        for (k, &i) in rows.iter().enumerate() {
            let r = &m.home.rows[i];
            assert!(!r.loading, "row {i} still loading");
            assert!(r.row.items.len() > before[k], "row {i} got its next page");
        }
        // A new home request empties the row queue: rows 4 and 5 run, 6 waits.
        for (i, r) in m.home.rows.iter().enumerate().take(7).skip(4) {
            l.submit(Job::Row { service: ServiceId::Netflix, index: i, row: r.row.clone(), from: 20 }, 0);
        }
        assert_eq!(l.waiting(), 1);
        l.submit(Job::Home(ServiceId::Netflix), 0);
        assert_eq!(l.waiting(), 0);
    }

    /// REQ-BRW-013 (1)～(3): the prefetch decision, 6 cards a screen, 45 loaded. (4) is the
    /// `Loader`'s (`prefetch_two_requests_at_once`).
    #[test]
    fn prefetch_decision() {
        // (1) First card 33 (left 32): 7 cards right of the view, request. First card 27: 13, none.
        assert_eq!((ahead(32, 6, 45), prefetch(32, 6, 45, true, false)), (7, true));
        assert_eq!((ahead(26, 6, 45), prefetch(26, 6, 45, true, false)), (13, false));
        // The edge: 12 cards (2 screens) right, none; 11, request.
        assert_eq!((ahead(27, 6, 45), prefetch(27, 6, 45, true, false)), (12, false));
        assert_eq!((ahead(28, 6, 45), prefetch(28, 6, 45, true, false)), (11, true));
        // (2) A request of the row on its way, or (3) failed: none. (3) No next page: none.
        assert!(!prefetch(32, 6, 45, true, true));
        assert!(!prefetch(32, 6, 45, false, false));
        // At the last loaded card: 0 right, request.
        assert_eq!((ahead(40, 6, 45), prefetch(40, 6, 45, true, false)), (0, true));
    }

    /// A model whose rows 1, 2, 3 have 45 loaded cards and a next page; 6 cards a screen.
    fn rows_45() -> (Model, Instant) {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        m.home.vis_cols = 6;
        for (i, r) in m.home.rows.iter_mut().enumerate().take(4).skip(1) {
            let all = f.row_op(&r.row, 20, HOME_ROWS, PER_ROW).ok();
            if let Some(RowOutcome::Page(p)) = all {
                r.row.items.extend(p.items);
            }
            r.row.items.truncate(45);
            r.row.length = r.row.length.max(90);
            r.next = Some(45);
            assert_eq!(r.row.items.len(), 45, "row {i}");
        }
        m.out.clear();
        m.logs.clear();
        (m, t)
    }

    fn row_jobs(m: &Model) -> Vec<usize> {
        m.out.iter().filter_map(|(j, _)| j.row_key().map(|k| k.2)).collect()
    }

    /// REQ-BRW-013 (1)～(3) on the model: the drag of a row asks once, at the row's target.
    #[test]
    fn prefetch_model_once_per_row() {
        let (mut m, t) = rows_45();
        m.drag_row(1, 26.0, t);
        assert!(row_jobs(&m).is_empty(), "13 right of the view: none");
        m.drag_row(1, 32.0, t);
        assert_eq!(row_jobs(&m), [1]);
        assert!(m.logs.iter().any(|l| l.ends_with("row=1 request from=45 ahead=7")), "{:?}", m.logs);
        // (2) On its way: no second one, also at the end.
        m.drag_row(1, 39.0, t);
        assert_eq!(row_jobs(&m), [1]);
        // (3) Failed: none until the right key at the row end.
        let r = &mut m.home.rows[2];
        (r.failed, r.left) = (true, 0);
        m.drag_row(2, 32.0, t);
        assert_eq!(row_jobs(&m), [1]);
        // No next page: none.
        m.home.rows[3].next = None;
        m.drag_row(3, 32.0, t);
        assert_eq!(row_jobs(&m), [1]);
    }

    /// REQ-BRW-013 (4): three rows ask at once; two run, the third starts when one came.
    #[test]
    fn prefetch_two_requests_at_once() {
        let (mut m, t) = rows_45();
        for i in 1..=3 {
            m.drag_row(i, 32.0, t);
        }
        assert_eq!(row_jobs(&m), [1, 2, 3]);
        let (started_tx, started) = mpsc::channel();
        let (release, release_rx) = mpsc::channel::<()>();
        let src = Arc::new(HeldRows { inner: fake(), started: Mutex::new(started_tx), release: Mutex::new(release_rx) });
        let mut l = Loader::new(netflix(src), Arc::new(|| {}));
        m.submit_jobs(&mut l, t);
        assert!(m.logs.iter().any(|l| l.ends_with("row=2 request from=45 ahead=7")), "{:?}", m.logs);
        assert!(m.logs.iter().any(|l| l.ends_with("row=3 request from=45 ahead=7 queued")), "{:?}", m.logs);
        // No page switch: the waiting job stays.
        m.submit_jobs(&mut l, t);
        assert!(!m.logs.iter().any(|l| l.contains("loader drop stale")), "{:?}", m.logs);
        let wait = Duration::from_secs(10);
        let mut first = [started.recv_timeout(wait).unwrap(), started.recv_timeout(wait).unwrap()];
        first.sort();
        assert_eq!(first, [m.home.rows[1].row.rank, m.home.rows[2].row.rank]);
        assert_eq!(l.waiting(), 1, "the third waits");
        assert!(started.recv_timeout(Duration::from_millis(200)).is_err(), "no third one runs");
        release.send(()).unwrap();
        let t0 = Instant::now();
        let mut done = Vec::new();
        while done.is_empty() && t0.elapsed() < wait {
            done = l.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(done.len(), 1);
        assert_eq!(started.recv_timeout(wait), Ok(m.home.rows[3].row.rank), "the third starts after one came");
        assert_eq!(l.waiting(), 0);
        drop(release);
        while !l.idle() && t0.elapsed() < wait {
            l.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(l.idle());
    }

    /// TD-LOADER-STALE: rows 1 and 2 run, row 3 waits (`HeldRows`); then `leave` runs.
    /// Returns the loader, the started rows, and the release of the running ones.
    fn stale_setup(leave: impl FnOnce(&mut Model, Instant)) -> (Model, Instant, Loader, Receiver<usize>, Sender<()>) {
        let (mut m, t) = rows_45();
        m.set_pages(ServiceId::Netflix, vec![NavPage::Shows]);
        for i in 1..=3 {
            m.drag_row(i, 32.0, t);
        }
        let (started_tx, started) = mpsc::channel();
        let (release, release_rx) = mpsc::channel::<()>();
        let src = Arc::new(HeldRows { inner: fake(), started: Mutex::new(started_tx), release: Mutex::new(release_rx) });
        let mut l = Loader::new(netflix(src), Arc::new(|| {}));
        m.submit_jobs(&mut l, t);
        let wait = Duration::from_secs(10);
        let mut first = [started.recv_timeout(wait).unwrap(), started.recv_timeout(wait).unwrap()];
        first.sort();
        assert_eq!(first, [m.home.rows[1].row.rank, m.home.rows[2].row.rank]);
        assert_eq!(l.waiting(), 1, "the third waits");
        leave(&mut m, t);
        m.submit_jobs(&mut l, t);
        (m, t, l, started, release)
    }

    /// TD-LOADER-STALE: after the switch, the waiting row job is gone (one log line) and does
    /// not start when the running ones came; no row request reaches the source after them.
    fn assert_dropped(m: &mut Model, l: &mut Loader, started: &Receiver<usize>, release: Sender<()>) {
        assert_eq!(m.logs.iter().filter(|l| l.ends_with("loader drop stale rows=1")).count(), 1, "{:?}", m.logs);
        assert!(l.rows.iter().all(|(j, _)| j.row_key().is_none()), "no waiting row job");
        drop(release);
        let t0 = Instant::now();
        while !l.idle() && t0.elapsed() < Duration::from_secs(10) {
            for d in l.poll() {
                m.apply(d, Instant::now());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(l.idle());
        assert!(started.recv_timeout(Duration::from_millis(200)).is_err(), "the third did not start");
    }

    #[test]
    fn stale_rows_dropped_at_page_switch() {
        let (mut m, t, mut l, started, release) = stale_setup(|m, t| m.open_page(NavPage::Shows, t));
        assert_dropped(&mut m, &mut l, &started, release);
        // The dropped row is back on the screen: not loading; right past the threshold it asks
        // again. The rows that ran got their pages (their tab was not shown: `with_tab`).
        m.show_home_tab(t);
        let r = &m.home.rows[3];
        assert!(!r.loading && r.asked.is_none(), "row 3 not stuck loading");
        assert!([1, 2].iter().all(|&i| m.home.rows[i].row.items.len() > 45 && !m.home.rows[i].loading));
        m.out.clear();
        m.drag_row(3, 33.0, t);
        assert_eq!(row_jobs(&m), [3]);
        m.submit_jobs(&mut l, t);
        assert_eq!(started.recv_timeout(Duration::from_secs(10)), Ok(m.home.rows[3].row.rank), "row 3 asks again");
    }

    #[test]
    fn stale_rows_dropped_at_profile_switch() {
        let (mut m, _, mut l, started, release) = stale_setup(|m, t| m.profile_changed(ServiceId::Netflix, t));
        assert_dropped(&mut m, &mut l, &started, release);
    }

    #[test]
    fn stale_rows_dropped_when_leaving() {
        let (mut m, t, mut l, started, release) = stale_setup(|m, _| m.away = true);
        assert_dropped(&mut m, &mut l, &started, release);
        // Back on the browse view: row 3 asks again past the threshold.
        m.away = false;
        assert!(!m.home.rows[3].loading);
        m.drag_row(3, 33.0, t);
        assert_eq!(row_jobs(&m), [3]);
    }

    /// TD-LOADER-STALE: ` queued` comes from the `Loader`: two rows of another tab run, so a
    /// request of the shown tab waits (no row of the shown tab is loading).
    #[test]
    fn queued_suffix_from_loader() {
        let (mut m, t) = rows_45();
        let src: Arc<FakeSource> = Arc::new(fake());
        let mut l = Loader::new(netflix(src), Arc::new(|| {}));
        let page_row = |i: usize| (ServiceId::Netflix, Some(NavPage::Shows), i);
        l.rows_run = vec![page_row(0), page_row(1)];
        m.drag_row(1, 32.0, t);
        assert!(m.home.rows.iter().filter(|r| r.loading).count() == 1);
        m.submit_jobs(&mut l, t);
        assert!(m.logs.iter().any(|l| l.ends_with("row=1 request from=45 ahead=7 queued")), "{:?}", m.logs);
        assert_eq!(l.waiting(), 1);
        // One of them came: the next request of the shown tab starts at once (no suffix).
        l.rows_run = vec![page_row(0)];
        l.rows.clear();
        m.home.rows[1].loading = false;
        m.logs.clear();
        m.drag_row(2, 32.0, t);
        m.submit_jobs(&mut l, t);
        assert!(m.logs.iter().any(|l| l.ends_with("row=2 request from=45 ahead=7")), "{:?}", m.logs);
    }

    /// REQ-BRW-013 (5): a fling asks at its target, while the row still shows the cards before
    /// the edge.
    #[test]
    fn prefetch_fling_target() {
        let (mut m, t) = rows_45();
        let mut a = crate::browse_scroll::ScrollAnim::at(20.0);
        let kept = m.drag_row(1, 34.4, t);
        let target = m.home.rows[1].left as f32;
        assert!(kept > target);
        a.fling(target, Duration::from_millis(900), t);
        let pos = a.pos(t + Duration::from_millis(30));
        assert!(ahead(pos as usize, 6, 45) >= 12, "the row is still before the edge: {pos}");
        assert_eq!(a.target(), 34.0);
        assert_eq!(row_jobs(&m), [1]);
    }

    /// REQ-BRW-013 (6): the next page comes: first card, focus and scroll target stay; `loaded`
    /// with its time; at the last loaded card before it, one `end wait`.
    #[test]
    fn prefetch_arrival_keeps_view() {
        let f = fake();
        let (mut m, t) = rows_45();
        m.home.focus = 1;
        for _ in 0..33 {
            m.move_focus(Dir::Right, t);
        }
        let r = &m.home.rows[1];
        assert_eq!((r.col, r.left, r.loading), (33, 28, true));
        // To the last loaded card: one `end wait`.
        for _ in 0..15 {
            m.move_focus(Dir::Right, t);
        }
        let r = &m.home.rows[1];
        assert_eq!((r.col, r.left), (44, 39));
        assert_eq!(m.logs.iter().filter(|l| l.ends_with("row=1 end wait")).count(), 1);
        let mut a = crate::browse_scroll::ScrollAnim::at(30.0);
        a.scroll_to(39.0, crate::theme::scroll::STEP, t);
        let jobs = std::mem::take(&mut m.out);
        assert_eq!(jobs.len(), 1, "{jobs:?}");
        let later = t + Duration::from_millis(250);
        for (job, pgen) in jobs {
            let reply = run_job(&f, &job);
            m.apply(Done { job, pgen, reply }, later);
        }
        let r = &m.home.rows[1];
        assert_eq!((r.row.items.len(), r.col, r.left, r.loading, m.home.focus), (90, 44, 39, false, 1));
        assert!(!a.follow(r.left as f32), "the animation target stays");
        assert!(m.logs.iter().any(|l| l.ends_with("row=1 loaded from=45 count=45 ms=250 total=90 next=- left=39 col=44")), "{:?}", m.logs);
        // The next move goes on to the right.
        m.move_focus(Dir::Right, later);
        assert_eq!(m.home.rows[1].col, 45);
    }

    /// REQ-BRW-013 (12): moving down the page only asks for nothing.
    #[test]
    fn prefetch_not_for_rows_passed() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        m.home.vis_cols = 9;
        m.out.clear();
        for _ in 0..30 {
            m.move_focus(Dir::Down, t);
        }
        for _ in 0..30 {
            m.move_focus(Dir::Up, t);
        }
        m.wheel_scroll(5000.0, t);
        m.wheel_scroll(-5000.0, t);
        assert!(row_jobs(&m).is_empty(), "{:?}", m.out);
        assert!(!m.logs.iter().any(|l| l.contains(" request ")));
    }

    /// `FakeSource` whose row requests report their row on `started`, then block until
    /// `release` drops. A started row job stays busy until the test releases it, so `idle()`
    /// does not depend on thread timing (DEF-FLAKY-ROW).
    struct HeldRows {
        inner: FakeSource,
        started: Mutex<Sender<usize>>,
        release: Mutex<Receiver<()>>,
    }

    impl Source for HeldRows {
        fn home(&self, rows: usize, per_row: usize) -> Res<Home> {
            self.inner.home(rows, per_row)
        }
        fn row_op(&self, old: &Row, from: u32, rows: usize, per_row: usize) -> Res<RowOutcome> {
            let _ = self.started.lock().unwrap().send(old.rank);
            let _ = self.release.lock().unwrap().recv();
            self.inner.row_op(old, from, rows, per_row)
        }
        fn details(&self, id: &str) -> Res<Details> {
            self.inner.details(id)
        }
        fn seasons(&self, show_id: &str) -> Res<Vec<Season>> {
            self.inner.seasons(show_id)
        }
        fn episodes(&self, season_id: &str, from: u32) -> Res<Page<Episode>> {
            self.inner.episodes(season_id, from)
        }
        fn search(&self, term: &str, from: u32) -> Res<Page<TitleRef>> {
            self.inner.search(term, from)
        }
        fn continue_watching(&self) -> Res<Option<Row>> {
            self.inner.continue_watching()
        }
    }

    /// B3 review N6: a `Refreshed` row reply empties the row queue (no second reset).
    #[test]
    fn refreshed_row_empties_queue() {
        let f = fake();
        let home = f.home(HOME_ROWS, PER_ROW).unwrap();
        let (started_tx, started) = mpsc::channel();
        let (release, release_rx) = mpsc::channel::<()>();
        let src = Arc::new(HeldRows { inner: f, started: Mutex::new(started_tx), release: Mutex::new(release_rx) });
        let mut l = Loader::new(netflix(src), Arc::new(|| {}));
        let row = |i: usize| Job::Row { service: ServiceId::Netflix, index: i, row: home.rows[i].clone(), from: 20 };
        let key = |i: usize| row(i).row_key().unwrap();
        // Rows 1 and 0 "run" (no thread): `ROW_JOBS` run, so rows 2 and 3 wait.
        l.rows_run = vec![key(1), key(0)];
        l.submit(row(2), 0);
        l.submit(row(3), 0);
        assert_eq!(l.waiting(), 2);
        let reply = Reply::Row(Ok(RowOutcome::Refreshed { home: home.clone(), index: 1, matched: true, page: Page { items: Vec::new(), next: None } }));
        l.tx.send(Done { job: row(1), pgen: 0, reply }).unwrap();
        let done = l.poll();
        assert_eq!(done.len(), 1);
        assert_eq!(l.waiting(), 0, "queued rows dropped");
        assert_eq!(l.rows_run, [key(0)], "no old row job started");
        // A plain page keeps the queue: the next row job starts.
        l.rows_run = vec![key(1), key(0)];
        l.submit(row(2), 0);
        let reply = Reply::Row(Ok(RowOutcome::Page(Page { items: Vec::new(), next: None })));
        l.tx.send(Done { job: row(1), pgen: 0, reply }).unwrap();
        l.poll();
        assert_eq!(l.waiting(), 0);
        l.rows_run.retain(|k| *k != key(0));
        // Row 2's job is held in `row_op`: its reply cannot arrive before `release` drops.
        assert!(!l.idle(), "row 2 started");
        assert_eq!(started.recv_timeout(Duration::from_secs(10)), Ok(2), "row 2 job running");
        // Released, row 2's reply frees the kind.
        drop(release);
        let t0 = Instant::now();
        let mut got = Vec::new();
        while got.is_empty() && t0.elapsed() < Duration::from_secs(10) {
            got = l.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(matches!(&got[..], [Done { job: Job::Row { service: ServiceId::Netflix, index: 2, .. }, .. }]), "row 2 reply");
        assert!(l.idle());
    }

    /// B3 review N7: a failed thread start frees the kind and sends an error reply.
    #[test]
    fn spawn_failure_frees_kind() {
        let src: Arc<FakeSource> = Arc::new(fake());
        let mut l = Loader::new(netflix(src), Arc::new(|| {}));
        l.fail_spawn = true;
        l.submit(Job::Details(TitleKey::netflix(81014)), 7);
        assert!(l.idle(), "busy reset");
        let done = l.poll();
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].pgen, 7);
        assert!(matches!(&done[0].reply, Reply::Details(Err(CatalogError::Api(m))) if m.contains("cannot start")));
        // The kind works again.
        l.submit(Job::Details(TitleKey::netflix(81014)), 8);
        let t0 = Instant::now();
        let mut got = Vec::new();
        while got.is_empty() && t0.elapsed() < Duration::from_secs(5) {
            got = l.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(matches!(&got[0].reply, Reply::Details(Ok(_))));
    }

    /// TD-MULTISRC: a job goes to the source of its service; no source gives an error reply.
    #[test]
    fn job_without_source_fails() {
        let mut l = Loader::new(Sources::new(), Arc::new(|| {}));
        l.submit(Job::Details(TitleKey::netflix(81014)), 3);
        let t0 = Instant::now();
        let mut got = Vec::new();
        while got.is_empty() && t0.elapsed() < Duration::from_secs(5) {
            got = l.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(matches!(&got[..], [Done { pgen: 3, reply: Reply::Details(Err(CatalogError::Api(m))), .. }] if m == "no source for service netflix"));
        assert!(l.idle());
    }

    /// Start position and catalog ids of a play request (B4-WIRE, REQ-BRW-023).
    #[test]
    fn play_title_start_position() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        // "Continue watching" col 3: a movie with a bookmark on the item (1140 s), none in the details.
        m.click_home(0, 3, t);
        settle(&mut m, &f, t);
        let d = m.details.as_ref().unwrap();
        let (id, item_bm) = (d.item.id.clone(), d.item.bookmark_s);
        assert_eq!((d.item.kind, item_bm), (Kind::Movie, Some(1140)));
        let req = play_req(&id, &id);
        let id: u64 = id.parse().unwrap();
        assert_eq!(m.play_title(&req), playreport::Title { video_id: id, start_s: 1140, ..Default::default() });
        // The details bookmark wins; at or after the credits: from 0.
        let data = m.details.as_mut().unwrap().data.as_mut().unwrap();
        data.bookmark_s = Some(60);
        data.credits_offset_s = Some(4000);
        data.track_id = Some(7);
        data.request_id = Some("r".into());
        assert_eq!(m.play_title(&req), playreport::Title { video_id: id, track_id: Some(7), request_id: Some("r".into()), start_s: 60, in_my_list: false });
        m.details.as_mut().unwrap().data.as_mut().unwrap().bookmark_s = Some(4000);
        assert_eq!(m.play_title(&req).start_s, 0);
        // An episode: its own bookmark only.
        // (The show's item bookmark, 120 s, is not used: which episode it is for is not known.)
        m.back(t);
        m.click_home(0, 0, t);
        settle(&mut m, &f, t);
        settle(&mut m, &f, t);
        let show = m.details.as_ref().unwrap();
        assert_eq!(show.item.kind, Kind::Show);
        let (sid, eid) = (show.item.id.clone(), show.episodes[0].id.clone());
        // Fixture: season 1 episode 1 has a bookmark of 60 s; episode 2 has none.
        assert_eq!(m.play_title(&play_req(&eid, &sid)).start_s, 60);
        let e2 = m.details.as_ref().unwrap().episodes[1].id.clone();
        assert_eq!(m.play_title(&play_req(&e2, &sid)).start_s, 0);
        m.details.as_mut().unwrap().episodes[0].bookmark_s = Some(30);
        assert_eq!(m.play_title(&play_req(&eid, &sid)).start_s, 30);
        // Episodes use the watched rule too (B4-FIX N5): runtime 3000, credits 2900: watched at 2850.
        let ep = &mut m.details.as_mut().unwrap().episodes[0];
        (ep.runtime_s, ep.credits_offset_s, ep.bookmark_s) = (Some(3000), Some(2900), Some(2849));
        assert_eq!(m.play_title(&play_req(&eid, &sid)).start_s, 2849);
        m.details.as_mut().unwrap().episodes[0].bookmark_s = Some(2850);
        assert_eq!(m.play_title(&play_req(&eid, &sid)).start_s, 0);
        // No credits: watched at 90 % of the runtime (2700).
        let ep = &mut m.details.as_mut().unwrap().episodes[0];
        (ep.credits_offset_s, ep.bookmark_s) = (None, Some(2700));
        assert_eq!(m.play_title(&play_req(&eid, &sid)).start_s, 0);
        m.details.as_mut().unwrap().episodes[0].bookmark_s = Some(2699);
        assert_eq!(m.play_title(&play_req(&eid, &sid)).start_s, 2699);
    }

    /// Control bar text (REQ-UX-020): the movie's title; the show's title with the episode's
    /// season, number and name.
    #[test]
    fn bar_title_from_details() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        assert_eq!(m.bar_title(&play_req("1", "1")), ui::BarTitle::default());
        m.click_home(0, 3, t);
        settle(&mut m, &f, t);
        let d = m.details.as_ref().unwrap();
        let (id, name) = (d.item.id.clone(), d.data.as_ref().map_or(d.item.title.clone(), |x| x.title.clone()));
        assert_eq!(m.bar_title(&play_req(&id, &id)), ui::BarTitle::movie(name));
        m.back(t);
        m.click_home(0, 0, t);
        settle(&mut m, &f, t);
        settle(&mut m, &f, t);
        let show = m.details.as_ref().unwrap();
        let e = show.episodes[1].clone();
        let name = show.data.as_ref().map_or(show.item.title.clone(), |x| x.title.clone());
        let b = m.bar_title(&play_req(&e.id, &show.item.id));
        assert_eq!(b, ui::BarTitle { title: Some(name), season: Some(e.season), episode: Some(e.number), episode_title: Some(e.title) });
        assert!(b.text().contains(&format!("第 {} 季第 {} 集", e.season, e.number)));
    }

    /// DEF-LEASE-SVC-GUARD on the details page: OMNIPLAY_PLAY_ONLY of another service (or of no
    /// known service) refuses the play: the `[play] refused` line, the notice, no play request.
    /// The leased service and no value play as before.
    #[test]
    fn play_only_guard() {
        let f = fake();
        for (only, plays) in [(None, true), (Some("netflix"), true), (Some("disney"), false), (Some("x"), false)] {
            let (mut m, t) = ready_model(&f);
            m.play_only = only.map(String::from);
            m.click_home(1, 0, t);
            settle(&mut m, &f, t);
            let movie = m.details.as_ref().unwrap().item.id.clone();
            m.logs.clear();
            m.enter(t);
            if plays {
                assert_eq!(m.play.take(), Some(play_req(&movie, &movie)), "{only:?}");
                assert!(m.logs.iter().any(|l| l.contains("play request")), "{:?}", m.logs);
                assert!(!m.logs.iter().any(|l| l.contains("refused")), "{:?}", m.logs);
                assert_eq!(m.notice, None);
                continue;
            }
            let o = only.unwrap();
            assert_eq!(m.play, None, "{only:?}");
            assert_eq!(m.logs, [format!("[play] refused service=netflix only={o}")]);
            assert_eq!(m.notice.as_ref().map(|n| n.0.as_str()), Some(format!("無法播放：這次執行只允許播放 {o}。").as_str()));
            assert_eq!(m.page(), PageKind::Details, "the page stays");
            // An episode of a show: refused too.
            m.back(t);
            m.click_home(0, 0, t);
            settle(&mut m, &f, t);
            m.logs.clear();
            m.request_play(Some(0), t);
            assert_eq!(m.play, None);
            assert_eq!(m.logs, [format!("[play] refused service=netflix only={o}")]);
        }
    }

    /// Enter on the details page asks to play: the movie, or the focused episode.
    #[test]
    fn play_request_targets() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        let (ri, ci) = (1, 0);
        m.click_home(ri, ci, t);
        settle(&mut m, &f, t);
        let movie = m.details.as_ref().unwrap().item.id.clone();
        assert_eq!(m.details.as_ref().unwrap().item.kind, Kind::Movie);
        m.enter(t);
        assert_eq!(m.play.take(), Some(play_req(&movie, &movie)));
        m.back(t);
        // A show: episode 2 of season 2.
        m.click_home(0, 0, t);
        let show = m.details.as_ref().unwrap().item.id.clone();
        m.enter(t);
        assert_eq!(m.play, None, "no episodes yet");
        settle(&mut m, &f, t);
        m.move_focus(Dir::Right, t);
        settle(&mut m, &f, t);
        m.move_focus(Dir::Down, t);
        m.move_focus(Dir::Down, t);
        let ep = m.details.as_ref().unwrap().episodes[2].id.clone();
        m.enter(t);
        assert_eq!(m.play.take(), Some(play_req(&ep, &show)));
        // Back from the playback: same page, season and episode; the details are read again.
        m.after_play(t);
        let d = m.details.as_ref().unwrap();
        assert_eq!((m.page(), d.season, d.ep_focus), (PageKind::Details, 1, 2));
        assert!(m.out.iter().any(|(j, _)| *j == Job::Details(TitleKey::new(ServiceId::Netflix, show.as_str()))));
        settle(&mut m, &f, t);
        assert!(m.logs.last().unwrap().contains("page=details ready"));
        // A click on an episode focuses and plays it.
        m.request_play(Some(4), t);
        assert_eq!(m.details.as_ref().unwrap().ep_focus, 4);
        assert_eq!(m.play.map(|p| p.id), Some(TitleKey::new(ServiceId::Netflix, m.details.as_ref().unwrap().episodes[4].id.as_str())));
    }

    /// DEF-PLAY-END-MOVIE: the ways out of the post-play screen go back to the page before the
    /// play (`Esc`, "返回瀏覽", `Enter`), `Q` ends the program; a movie played from its details
    /// page comes back to the same details page.
    #[test]
    fn post_play_back_to_details() {
        assert_eq!(after_close("Esc"), AfterClose::Back);
        assert_eq!(after_close("post-play-click"), AfterClose::Back);
        assert_eq!(after_close("post-play-Enter"), AfterClose::Back);
        assert_eq!(after_close("ended"), AfterClose::Back);
        assert_eq!(after_close(ui::QUIT), AfterClose::Quit);
        assert_eq!(after_close("exit"), AfterClose::Ends);
        assert_eq!(after_close("Ctrl-C"), AfterClose::Ends);
        let f = fake();
        let (mut m, t) = ready_model(&f);
        m.click_home(1, 0, t);
        settle(&mut m, &f, t);
        let movie = m.details.as_ref().unwrap().item.id.clone();
        assert_eq!(m.details.as_ref().unwrap().item.kind, Kind::Movie);
        let stack = m.stack.clone();
        m.enter(t);
        assert_eq!(m.play.take(), Some(play_req(&movie, &movie)));
        m.after_play(t);
        assert_eq!(m.page(), PageKind::Details);
        assert_eq!(m.stack, stack);
        assert_eq!(m.details.as_ref().unwrap().item.id, movie);
    }

    /// UX-SKIP: the intro of `titles-ux-skip.json` (movie and episode 1: 10-40 s, the others
    /// none) reaches the playing screen (`play_intro`).
    #[test]
    fn skip_intro_from_fixture() {
        let f = fake();
        let hits = f.search("片頭測試", 0).unwrap().items;
        let ids: Vec<&str> = hits.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids.len(), 3, "{ids:?}");
        let (mut m, t) = ready_model(&f);
        for (id, want) in [("89501", Some((10, 40))), ("89502", None)] {
            m.open_details(ServiceId::Netflix, hits.iter().find(|h| h.id == id).unwrap().clone(), t);
            settle(&mut m, &f, t);
            assert_eq!(m.play_intro(&play_req(id, id)), want, "movie {id}");
            m.back(t);
        }
        m.open_details(ServiceId::Netflix, hits.iter().find(|h| h.id == "89503").unwrap().clone(), t);
        settle(&mut m, &f, t);
        assert_eq!(m.play_intro(&play_req("89503101", "89503")), Some((10, 40)));
        assert_eq!(m.play_intro(&play_req("89503102", "89503")), None);
        // A pair that is not `[start, end]` with start < end: no intro.
        for bad in [r#"{"intro_s": [40, 10]}"#, r#"{"intro_s": [10]}"#, r#"{"intro_s": [1, 2, 3]}"#, r#"{"intro_s": "10-40"}"#, "{}"] {
            assert_eq!(jrange(&serde_json::from_str(bad).unwrap(), "intro_s"), None, "{bad}");
        }
    }

    /// UX-SKIP-RECAP-NF: the recap of `titles-ux-skip-recap.json` reaches the playing screen
    /// (`play_recap`): the movie and episodes 1 and 2 have one (5-35 s), episode 3 and the
    /// intro-only titles of `titles-ux-skip.json` have none; episode 1 also has an intro.
    #[test]
    fn skip_recap_from_fixture() {
        let f = fake();
        let hits = f.search("前情測試", 0).unwrap().items;
        let ids: Vec<&str> = hits.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids.len(), 2, "{ids:?}");
        let (mut m, t) = ready_model(&f);
        m.open_details(ServiceId::Netflix, hits.iter().find(|h| h.id == "89611").unwrap().clone(), t);
        settle(&mut m, &f, t);
        assert_eq!(m.play_recap(&play_req("89611", "89611")), Some((5, 35)));
        assert_eq!(m.play_intro(&play_req("89611", "89611")), None);
        m.back(t);
        m.open_details(ServiceId::Netflix, hits.iter().find(|h| h.id == "89612").unwrap().clone(), t);
        settle(&mut m, &f, t);
        let ep = |n: &str| play_req(n, "89612");
        assert_eq!((m.play_recap(&ep("89612101")), m.play_intro(&ep("89612101"))), (Some((5, 35)), Some((10, 40))));
        assert_eq!((m.play_recap(&ep("89612102")), m.play_intro(&ep("89612102"))), (Some((5, 35)), None));
        assert_eq!((m.play_recap(&ep("89612103")), m.play_intro(&ep("89612103"))), (None, None));
        for bad in [r#"{"recap_s": [35, 5]}"#, r#"{"recap_s": [5]}"#, r#"{"recap_s": "5-35"}"#, "{}"] {
            assert_eq!(jrange(&serde_json::from_str(bad).unwrap(), "recap_s"), None, "{bad}");
        }
    }

    /// Lead decision 166: `read_credits` reads the credits position of the episode with one
    /// `details` call and fills the shared slot of the episode list; no value or a failure leaves
    /// it empty (no countdown) and does not panic; a long episode without it keeps the 90 % rule.
    #[test]
    fn late_credits_read() {
        struct One(std::sync::atomic::AtomicUsize, Res<Option<u32>>);
        impl Source for One {
            fn home(&self, _: usize, _: usize) -> Res<Home> {
                Err(CatalogError::Network)
            }
            fn row_op(&self, _: &Row, _: u32, _: usize, _: usize) -> Res<RowOutcome> {
                Err(CatalogError::Network)
            }
            fn details(&self, id: &str) -> Res<Details> {
                self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let c = self.1.clone()?;
                Ok(Details { id: id.into(), kind: Kind::Show, title: String::new(), synopsis: String::new(), year: None, maturity: None, runtime_s: None, season_count: None, episode_count: None, bookmark_s: None, credits_offset_s: c, intro_s: None, recap_s: None, request_id: None, track_id: None, backdrop: None, current_episode: None, extra: Box::default() })
            }
            fn seasons(&self, _: &str) -> Res<Vec<Season>> {
                Err(CatalogError::Network)
            }
            fn episodes(&self, _: &str, _: u32) -> Res<Page<Episode>> {
                Err(CatalogError::Network)
            }
            fn search(&self, _: &str, _: u32) -> Res<Page<TitleRef>> {
                Err(CatalogError::Network)
            }
            fn continue_watching(&self) -> Res<Option<Row>> {
                Ok(None)
            }
        }
        let t0 = Instant::now();
        let slot = crate::player_next::LateCredits::default();
        let eps = crate::player_next::Episodes { season: String::new(), list: Vec::new(), current: 0, next_season: None, credits_s: None, late_credits: slot.clone(), unattended: 0 };
        let src = One(Default::default(), Ok(Some(2880)));
        read_credits(&src, "89990101", &eps.late_credits, t0);
        assert_eq!((src.0.load(std::sync::atomic::Ordering::SeqCst), slot.get()), (1, Some(2880)), "one read; the player's copy of the slot has it");
        for r in [Ok(None), Ok(Some(0)), Err(CatalogError::Network)] {
            let s = crate::player_next::LateCredits::default();
            read_credits(&One(Default::default(), r), "1", &s, t0);
            assert_eq!(s.get(), None, "no countdown, the play goes on");
        }
        // No credits position: the watched rule is 90 % of the runtime, no extra request.
        assert_eq!(playreport::start_position_s(Some(2700), None, Some(3000)), 0);
        assert_eq!(playreport::start_position_s(Some(2600), None, Some(3000)), 2600);
    }

    /// UX-NEXT: the test show of `titles-ux-next.json` (2 seasons of 4 episodes, credits at
    /// 20 s) is found by search; the episodes of the playing screen and the next-episode picks.
    #[test]
    fn next_episode_flow() {
        use crate::player_next::NextPick;
        let f = fake();
        let hits = f.search("接力測試", 0).unwrap().items;
        assert_eq!(hits.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["89001"]);
        let (mut m, t) = ready_model(&f);
        m.open_details(ServiceId::Netflix, hits[0].clone(), t);
        settle(&mut m, &f, t);
        let d = m.details.as_ref().unwrap();
        assert_eq!((d.seasons.len(), d.episodes.len()), (2, 4));
        // Episode 1: 4 episodes, the next season, credits at 20 s, the count passed on.
        let ep = |m: &Model, i: usize| m.details.as_ref().unwrap().episodes[i].id.clone();
        let e = m.play_episodes(&play_req(&ep(&m, 0), "89001"), 2).unwrap();
        assert_eq!((e.season.as_str(), e.list.len(), e.current, e.next_season.as_deref(), e.credits_s, e.unattended), ("第 1 季", 4, 0, Some("第 2 季"), Some(20), 2));
        assert_eq!(e.next(), Some(NextPick::Episode(1)));
        // A pick plays that episode of the page.
        m.play_next(NextPick::Episode(1), 1, t);
        assert_eq!(m.play.take(), Some(play_req(&ep(&m, 1), "89001")));
        assert_eq!(std::mem::take(&mut m.play_unattended), 1);
        assert_eq!(m.details.as_ref().unwrap().ep_focus, 1);
        // Last episode of season 1: the next season loads, then its episode 1 plays.
        assert_eq!(m.play_episodes(&play_req(&ep(&m, 3), "89001"), 0).unwrap().next(), Some(NextPick::NextSeason));
        m.play_next(NextPick::NextSeason, 2, t);
        assert_eq!(m.play, None, "waits for the episodes of season 2");
        settle(&mut m, &f, t);
        assert_eq!(m.details.as_ref().unwrap().season, 1);
        assert_eq!(m.play.take(), Some(play_req("89000201", "89001")));
        assert_eq!(std::mem::take(&mut m.play_unattended), 2);
        // Last episode of the last season: no next episode.
        let e = m.play_episodes(&play_req("89000204", "89001"), 0).unwrap();
        assert_eq!((e.current, e.next_season.clone(), e.next()), (3, None, None));
        // A movie: no episodes.
        let movie = m.home.rows[1].row.items[0].clone();
        assert_eq!(movie.kind, Kind::Movie);
        m.open_details(ServiceId::Netflix, movie.clone(), t);
        settle(&mut m, &f, t);
        assert_eq!(m.play_episodes(&play_req(&movie.id, &movie.id), 0), None);
    }

    /// A season picked by the user while the next season loads: no play starts by itself.
    #[test]
    fn next_season_cancelled_by_a_season_pick() {
        use crate::player_next::NextPick;
        let f = fake();
        let (mut m, t) = ready_model(&f);
        let show = f.search("接力測試", 0).unwrap().items.remove(0);
        m.open_details(ServiceId::Netflix, show, t);
        settle(&mut m, &f, t);
        m.play_next(NextPick::NextSeason, 2, t);
        m.select_season(0, t);
        settle(&mut m, &f, t);
        assert_eq!((m.play.clone(), m.play_first), (None, None));
    }

    /// REQ-UX-035: the transition screen names the next episode; a next season that does not
    /// load is an error for the transition (retry loads it again, then plays its episode 1).
    #[test]
    fn next_label_and_season_retry() {
        use crate::player_next::NextPick;
        let f = fake();
        let (mut m, t) = ready_model(&f);
        let show = f.search("接力測試", 0).unwrap().items.remove(0);
        m.open_details(ServiceId::Netflix, show, t);
        settle(&mut m, &f, t);
        assert_eq!(m.next_label(NextPick::Episode(1)), "接力測試影集　第 1 季第 2 集　第 2 集：接力 1-2");
        assert_eq!(m.next_label(NextPick::NextSeason), "接力測試影集　第 2 季第 1 集");
        m.play_next(NextPick::NextSeason, 1, t);
        let s = m.details.as_ref().unwrap().seasons[1].clone();
        let d = Done { job: Job::Episodes { season: key(ServiceId::Netflix, &s.id), from: 0 }, pgen: m.generation((Slot::Episodes, None)), reply: Reply::Episodes(Err(CatalogError::Network)) };
        m.out.clear();
        m.apply(d, t);
        assert!(m.next_failed.take().is_some(), "the transition shows the error");
        assert_eq!((m.play.clone(), m.play_first), (None, None));
        // Retry: the same season again, then its first episode with the count.
        let season = m.details.as_ref().unwrap().season;
        assert_eq!(season, 1);
        m.play_season_first(season, 1, t);
        settle(&mut m, &f, t);
        assert_eq!(m.play.take(), Some(play_req("89000201", "89001")));
        assert_eq!(m.play_unattended, 1);
    }

    /// REQ-UX-035: in the transition a failed start shows the error (not the page notice);
    /// back leaves it; nothing to play is an error too.
    #[test]
    fn transit_fail_and_back() {
        use crate::player_next::{NextPick, NextPlay};
        let (mut app, _tx) = start_app();
        let t = Instant::now();
        // No details page: no next episode to play.
        app.transit_start(NextPlay { pick: NextPick::Episode(1), unattended: 0, picked: false }, None, t);
        assert_eq!(app.flow.transit.as_ref().and_then(|x| x.failed.clone()).as_deref(), Some("找不到下一集。"));
        assert!(app.loading.is_none(), "the error screen instead of the loading screen");
        app.flow.transit.as_mut().unwrap().failed = None;
        app.loading_show("next", t);
        app.play_failed(play_req("89000102", "89001"), "boom", t);
        assert_eq!(app.flow.transit.as_ref().and_then(|x| x.failed.clone()).as_deref(), Some("boom"));
        assert!(app.loading.is_none());
        assert!(app.model.notice.is_none(), "no page notice in the transition");
        app.transit_back("Esc", t);
        assert!(app.flow.transit.is_none());
        // Out of the transition: the page notice as before.
        app.play_failed(play_req("89000102", "89001"), "boom", t);
        assert!(app.model.notice.is_some());
    }

    /// REQ-UX-036: the start of the next episode in the transition. The postplay data of the
    /// episode before names it: its seamless start, rounded up; not for a panel pick, nor for
    /// another episode, nor before the answer came; a bookmark wins. Out of the transition: none.
    #[test]
    fn next_start_in_the_transition() {
        use crate::catalog::PostPlay;
        use crate::player_next::{NextPick, NextPlay};
        let (mut app, _tx) = start_app();
        let f = fake();
        let (m, t) = ready_model(&f);
        app.model = m;
        let show = f.search("接力測試", 0).unwrap().items.remove(0);
        app.model.open_details(ServiceId::Netflix, show, t);
        settle(&mut app.model, &f, t);
        let (title, ep2) = { let d = app.model.details.as_ref().unwrap(); (d.key.id.clone(), d.episodes[1].id.clone()) };
        let req = play_req(&ep2, &title);
        let set = |app: &App, v: Option<Option<PostPlay>>| app.flow.postplay.lock().unwrap().value = v;
        let pp = |id: &str| Some(Some(PostPlay { next_id: id.into(), next_start_ms: 5922, end_ms: Some(3_653_900) }));
        let start_of = |app: &mut App, picked: bool, v: Option<Option<PostPlay>>| {
            set(app, v);
            app.transit_start(NextPlay { pick: NextPick::Episode(1), unattended: 0, picked }, None, t);
            let r = app.model.play.take().expect("next episode requested");
            assert_eq!(r, req);
            app.next_start(&r, t);
            app.flow.transit = None;
            let s = app.flow.next_start.clone().map(|(k, s)| (k.id, s));
            (s, app.start_work(&r).is_some())
        };
        // Countdown end, "下一集", `N`: the seamless start, 5922 ms is 6 s.
        assert_eq!(start_of(&mut app, false, pp(&ep2)), (Some((ep2.clone(), 6)), true));
        // A panel pick of the same episode: from 0.
        assert_eq!(start_of(&mut app, true, pp(&ep2)).0, Some((ep2.clone(), 0)));
        // Another next id, no data, not read yet: from 0.
        assert_eq!(start_of(&mut app, false, pp("1")).0, Some((ep2.clone(), 0)));
        assert_eq!(start_of(&mut app, false, Some(None)).0, Some((ep2.clone(), 0)));
        assert_eq!(start_of(&mut app, false, None).0, Some((ep2.clone(), 0)));
        // A valid bookmark wins (not watched: runtime 3000 s, no credits position).
        let e = &mut app.model.details.as_mut().unwrap().episodes[1];
        (e.bookmark_s, e.runtime_s, e.credits_offset_s) = (Some(300), Some(3000), None);
        assert_eq!(start_of(&mut app, false, pp(&ep2)).0, Some((ep2.clone(), 300)));
        app.model.details.as_mut().unwrap().episodes[1].bookmark_s = None;
        // A play out of the transition (a pick on the details page): no next start.
        set(&app, pp(&ep2));
        app.next_start(&req, t);
        assert_eq!(app.flow.next_start, None);
        assert_eq!(app.model.play_title(&req).start_s, 0);
        // The prefetch of a play drops the data of the play before; the fake has none.
        app.prefetch_postplay(&req);
        let until = Instant::now() + Duration::from_secs(5);
        while app.flow.postplay.lock().unwrap().value.is_none() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(app.flow.postplay.lock().unwrap().value, Some(None));
    }

    /// The `start-fail` and `start-delay` test actions of the transition cases.
    #[test]
    fn injected_start() {
        let ok = |_: &AtomicBool| -> StartResult<u8> { Ok(7) };
        let no = AtomicBool::new(false);
        assert_eq!(injected(false, None, ok)(&no), Ok(7));
        assert_eq!(injected(true, None, ok)(&no), Err("測試注入的啟動失敗。".to_string()));
        let t = Instant::now();
        assert_eq!(injected(false, Some(Duration::from_millis(120)), ok)(&no), Ok(7));
        assert!(t.elapsed() >= Duration::from_millis(120));
        // Cancelled during the wait: ends at once.
        let yes = AtomicBool::new(true);
        let t = Instant::now();
        assert_eq!(injected(false, Some(Duration::from_secs(30)), ok)(&yes), Err("cancelled".to_string()));
        assert!(t.elapsed() < Duration::from_secs(1));
    }

    /// The count of `play_next` goes only with the play it starts (review N2): a play the user
    /// starts on the page has 0, also after a `play_next` that did not start (the next season
    /// was cancelled or did not load).
    #[test]
    fn unattended_only_for_play_next() {
        use crate::player_next::NextPick;
        let f = fake();
        let (mut m, t) = ready_model(&f);
        let show = f.search("接力測試", 0).unwrap().items.remove(0);
        m.open_details(ServiceId::Netflix, show.clone(), t);
        settle(&mut m, &f, t);
        // A pick on the page after a next-episode play: 0.
        m.play_next(NextPick::Episode(1), 2, t);
        assert_eq!(m.play_unattended, 2);
        m.request_play(Some(2), t);
        assert_eq!((m.play.take().map(|p| p.id.id), m.play_unattended), (Some("89000103".to_string()), 0));
        // Next season cancelled by a season pick, then a pick on the page: 0.
        m.play_next(NextPick::NextSeason, 2, t);
        m.select_season(0, t);
        settle(&mut m, &f, t);
        m.request_play(Some(0), t);
        assert_eq!((m.play.is_some(), m.play_unattended), (true, 0));
        m.play = None;
        // Next season does not load: no play, no count kept.
        m.play_next(NextPick::NextSeason, 2, t);
        let s = m.details.as_ref().unwrap().seasons[1].clone();
        let d = Done { job: Job::Episodes { season: key(ServiceId::Netflix, &s.id), from: 0 }, pgen: m.generation((Slot::Episodes, None)), reply: Reply::Episodes(Err(CatalogError::Network)) };
        m.out.clear();
        m.apply(d, t);
        assert_eq!((m.play.clone(), m.play_first, m.play_unattended), (None, None, 0));
        // Another details page: its plays have 0.
        m.play_next(NextPick::NextSeason, 2, t);
        m.open_details(ServiceId::Netflix, show, t);
        settle(&mut m, &f, t);
        m.request_play(None, t);
        assert_eq!((m.play.is_some(), m.play_unattended, m.play_first), (true, 0, None));
    }

    /// Playback start states: done, cancelled before the result, cancelled after it.
    #[test]
    fn starter_cancel_states() {
        use std::sync::mpsc::sync_channel;
        let req = play_req("1", "1");
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
        let wait = |s: &mut Starter<u32>| {
            let t0 = Instant::now();
            loop {
                if let Some(r) = s.poll() {
                    return r;
                }
                assert!(t0.elapsed() < Duration::from_secs(5));
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        // Not cancelled: the result goes to poll, nothing to orphan.
        let (otx, orx) = mpsc::channel();
        let o = otx.clone();
        let mut s = Starter::spawn(req.clone(), Instant::now(), |_| Ok(5u32), move |t| o.send(t).unwrap(), wake.clone()).unwrap();
        assert_eq!(wait(&mut s), Ok(5));
        drop(s);
        // Error: the message for the user.
        let o = otx.clone();
        let mut s = Starter::spawn(req.clone(), Instant::now(), |_| Err("no".to_string()), move |t| o.send(t).unwrap(), wake.clone()).unwrap();
        assert_eq!(wait(&mut s), Err("no".into()));
        // Cancelled while the work runs: the work sees the flag; its result goes to orphan.
        let (go_tx, go_rx) = sync_channel::<()>(0);
        let (seen_tx, seen_rx) = mpsc::channel();
        let o = otx.clone();
        let s = Starter::spawn(
            req.clone(),
            Instant::now(),
            move |c| {
                go_rx.recv().unwrap();
                seen_tx.send(c.load(Ordering::SeqCst)).unwrap();
                Ok(7u32)
            },
            move |t| o.send(t).unwrap(),
            wake.clone(),
        )
        .unwrap();
        let (arrived, th) = s.cancel();
        assert_eq!(arrived, None);
        go_tx.send(()).unwrap();
        th.unwrap().join().unwrap();
        assert!(seen_rx.recv().unwrap(), "work saw the cancel");
        assert_eq!(orx.try_recv(), Ok(7), "started engine finished by orphan");
        // Cancelled after the result arrived: the caller gets it, orphan is not called.
        let o = otx.clone();
        let s = Starter::spawn(req.clone(), Instant::now(), |_| Ok(9u32), move |t| o.send(t).unwrap(), wake.clone()).unwrap();
        while s.lock().result.is_none() {
            std::thread::sleep(Duration::from_millis(2));
        }
        let (arrived, th) = s.cancel();
        th.unwrap().join().unwrap();
        assert_eq!(arrived, Some(9));
        assert!(orx.try_recv().is_err());
    }

    /// G7-RETRY: a fake engine of attempt `n`. Attempt 1 gets E123 (no license), the others a
    /// license. `finish` logs, and releases a held license once.
    struct FakeEngine {
        n: u32,
        licensed: bool,
        log: Arc<Mutex<Vec<String>>>,
    }

    fn fake_start(n: u32, log: &Arc<Mutex<Vec<String>>>) -> StartResult<FakeEngine> {
        log.lock().unwrap().push(format!("start {n}"));
        Ok(FakeEngine { n, licensed: n > 1, log: log.clone() })
    }

    fn fake_finish(e: FakeEngine) {
        let mut l = e.log.lock().unwrap();
        l.push(format!("finish {}", e.n));
        if e.licensed {
            l.push(format!("release {}", e.n));
        }
    }

    fn wait_start<T: Send + 'static>(s: &mut Starter<T>) -> StartResult<T> {
        let t0 = Instant::now();
        loop {
            if let Some(r) = s.poll() {
                return r;
            }
            assert!(t0.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// AC1: E123 on attempt 1, success on attempt 2. The old engine is finished before the new
    /// one starts; releases: 0 for the E123 attempt, 1 at the end of the good one.
    #[test]
    fn retry_finishes_old_engine_before_new_start() {
        let req = play_req("1", "1");
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
        let log = Arc::new(Mutex::new(Vec::new()));
        let first = fake_start(1, &log).unwrap();
        let l = log.clone();
        let mut s = Starter::spawn(req.clone(), Instant::now(), retry_work(first, fake_finish, move |_| fake_start(2, &l)), fake_finish, wake).unwrap();
        let second = wait_start(&mut s).unwrap();
        drop(s);
        assert_eq!(*log.lock().unwrap(), ["start 1", "finish 1", "start 2"]);
        fake_finish(second);
        assert_eq!(*log.lock().unwrap(), ["start 1", "finish 1", "start 2", "finish 2", "release 2"]);
    }

    /// AC1: a retry cancelled at any time leaves no engine and no license behind: every started
    /// engine is finished once, every held license released once.
    #[test]
    fn retry_cancel_leaks_nothing() {
        use std::sync::mpsc::sync_channel;
        let req = play_req("1", "1");
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
        let count = |log: &Arc<Mutex<Vec<String>>>, p: &str| log.lock().unwrap().iter().filter(|x| x.starts_with(p)).count();
        // Cancelled before the work ran: the old engine is still finished, nothing new starts.
        let log = Arc::new(Mutex::new(Vec::new()));
        let (go_tx, go_rx) = sync_channel::<()>(0);
        let first = fake_start(1, &log).unwrap();
        let l = log.clone();
        let s = Starter::spawn(
            req.clone(),
            Instant::now(),
            move |c| {
                go_rx.recv().unwrap();
                retry_work(first, fake_finish, move |_| fake_start(2, &l))(c)
            },
            fake_finish,
            wake.clone(),
        )
        .unwrap();
        let (arrived, th) = s.cancel();
        assert!(arrived.is_none());
        go_tx.send(()).unwrap();
        th.unwrap().join().unwrap();
        assert_eq!(*log.lock().unwrap(), ["start 1", "finish 1"]);
        // Cancelled while the new engine starts: it goes to orphan, which finishes it.
        let log = Arc::new(Mutex::new(Vec::new()));
        let (go_tx, go_rx) = sync_channel::<()>(0);
        let first = fake_start(1, &log).unwrap();
        let l = log.clone();
        let s = Starter::spawn(
            req.clone(),
            Instant::now(),
            retry_work(first, fake_finish, move |_| {
                go_rx.recv().unwrap();
                fake_start(2, &l)
            }),
            fake_finish,
            wake.clone(),
        )
        .unwrap();
        while count(&log, "finish 1") == 0 {
            std::thread::sleep(Duration::from_millis(2));
        }
        let (arrived, th) = s.cancel();
        assert!(arrived.is_none());
        go_tx.send(()).unwrap();
        th.unwrap().join().unwrap();
        assert_eq!(*log.lock().unwrap(), ["start 1", "finish 1", "start 2", "finish 2", "release 2"]);
        // Cancelled after the new engine arrived: the caller gets it and finishes it.
        let log = Arc::new(Mutex::new(Vec::new()));
        let first = fake_start(1, &log).unwrap();
        let l = log.clone();
        let s = Starter::spawn(req.clone(), Instant::now(), retry_work(first, fake_finish, move |_| fake_start(2, &l)), fake_finish, wake).unwrap();
        while s.lock().result.is_none() {
            std::thread::sleep(Duration::from_millis(2));
        }
        let (arrived, th) = s.cancel();
        th.unwrap().join().unwrap();
        fake_finish(arrived.expect("arrived before the cancel"));
        assert_eq!(count(&log, "start"), count(&log, "finish"));
        assert_eq!(count(&log, "release"), 1);
    }

    /// Review F1: the stopper is set before the Ctrl-C check, and a Ctrl-C seen there keeps the
    /// playback screen closed.
    #[test]
    fn ctrl_c_when_start_ends() {
        let order = std::cell::RefCell::new(Vec::new());
        let open = open_after_start(|| order.borrow_mut().push("stopper"), || {
            order.borrow_mut().push("check");
            true
        });
        assert!(!open, "Ctrl-C before the screen: no screen");
        assert_eq!(*order.borrow(), ["stopper", "check"]);
        assert!(open_after_start(|| {}, || false), "no Ctrl-C: the screen opens");
    }

    /// N2: bad fail times in config.json are an error, not a panic.
    #[test]
    fn fake_config_bad_times() {
        let dir = std::env::temp_dir().join(format!("nfb3-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["titles.json", "home.json", FAKE_TITLES_CARD, FAKE_TITLES_LONG] {
            std::fs::copy(fixtures().join(n), dir.join(n)).unwrap();
        }
        for bad in [r#"-1"#, r#"1e300"#, r#""x""#] {
            std::fs::write(dir.join("config.json"), format!(r#"{{"delay_ms": 0, "fail": [{{"op": "home", "from_s": {bad}, "to_s": 5}}]}}"#)).unwrap();
            assert!(FakeSource::load(&dir).is_err(), "from_s {bad}");
        }
        std::fs::write(dir.join("config.json"), r#"{"delay_ms": 0, "fail": [{"op": "home", "from_s": 0, "to_s": 2.5}]}"#).unwrap();
        let f = FakeSource::load(&dir).unwrap();
        assert_eq!(f.fail, vec![FakeFail { op: "home".into(), from: Duration::ZERO, to: Duration::from_millis(2500) }]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// DEF-PLAY-BACK: `tap=<x>,<y>` gives move, press, release at that point, one frame each.
    #[test]
    fn script_tap() {
        assert_eq!(tap_arg(" 40.5, 22"), Some(Pos2::new(40.5, 22.0)));
        for bad in ["", "1", "a,2", "1,2,3", "inf,2", "NaN,1"] {
            assert_eq!(tap_arg(bad), None, "{bad}");
        }
        let p = Pos2::new(10.0, 20.0);
        let [moved, press, release] = click_events(p, egui::PointerButton::Primary);
        assert!(matches!(moved[..], [Event::PointerMoved(q)] if q == p));
        assert!(matches!(press[..], [Event::PointerButton { pos, pressed: true, .. }] if pos == p));
        assert!(matches!(release[..], [Event::PointerButton { pos, pressed: false, .. }] if pos == p));
        // `rtap=` (lead decision 121): the same with the secondary button.
        let [_, press, release] = click_events(p, egui::PointerButton::Secondary);
        assert!(matches!(press[..], [Event::PointerButton { button: egui::PointerButton::Secondary, pressed: true, .. }]));
        assert!(matches!(release[..], [Event::PointerButton { button: egui::PointerButton::Secondary, pressed: false, .. }]));
    }

    /// `key=`: names as before, and modifiers before the name (`shift+f10`, UX-CONTEXT-MENU-BROWSE).
    #[test]
    fn script_key_modifiers() {
        assert_eq!(key_arg("down"), Some((Key::ArrowDown, Modifiers::NONE)));
        assert_eq!(key_arg("Menu"), Some((Key::Menu, Modifiers::NONE)));
        assert_eq!(key_arg("plus"), Some((Key::Plus, Modifiers::NONE)));
        let (k, m) = key_arg("shift+f10").unwrap();
        assert_eq!((k, m.shift, m.ctrl, m.alt), (Key::F10, true, false, false));
        let (k, m) = key_arg("ctrl+alt+q").unwrap();
        assert_eq!((k, m.shift, m.ctrl, m.alt), (Key::Q, false, true, true));
        for bad in ["", "nokey", "super+f10", "shift+", "shift+nokey"] {
            assert_eq!(key_arg(bad), None, "{bad}");
        }
    }

    #[test]
    fn script_items() {
        let s = parse_script("2:key=down; 1.5:text=山城;3:click=1,2;x:key=q;4:text=a:b");
        let v: Vec<_> = s.into_iter().collect();
        assert_eq!(v.len(), 4);
        assert_eq!(v[0], (Duration::from_millis(1500), "text=山城".to_string()));
        assert_eq!(v[3].1, "text=a:b");
        // N1: wheel steps limited to -100..100; bad click values stay (run_script reports them).
        let v: Vec<_> = parse_script("1:wheel=100;2:wheel=-100;3:wheel=101;4:wheel=-5000;5:wheel=x;6:click=a,b").into_iter().map(|(_, a)| a).collect();
        assert_eq!(v, vec!["wheel=100", "wheel=-100", "click=a,b"]);
    }

    /// DEF-RELEASE-LOG: the `play end` wording for each end of the license. Only a released
    /// license writes `license released` (`tools/nflease.py` and qa look for that text).
    #[test]
    fn play_end_license_wording() {
        let ends = [(LicenseEnd::Released, "license released"), (LicenseEnd::NoLicense, "no license"), (LicenseEnd::ReleaseFailed, "license release failed")];
        for (end, text) in ends {
            assert_eq!(end.text(), text);
            assert_eq!(end.text().contains("license released"), end == LicenseEnd::Released, "{end:?}");
        }
    }

    /// UX-TRAILER-BTN: the tracked license passes `clear_manifest` on (else a clear trailer
    /// takes the CDM path).
    #[test]
    fn tracked_license_clear_manifest() {
        let log = LicenseLog::default();
        let p = log.track(Box::new(crate::trailer::TrailerLicense { clear_manifest: true, inner: None }), Instant::now(), "1");
        assert!(p.clear_manifest());
        let p = log.track(Box::new(crate::trailer::TrailerLicense { clear_manifest: false, inner: None }), Instant::now(), "1");
        assert!(!p.clear_manifest());
    }

    /// Counts `release` calls; `release` returns `.1`.
    struct CountRelease(Arc<AtomicU64>, bool);
    impl nfsource::LicenseProvider for CountRelease {
        fn license(&mut self, _: &mut crate::cdm::Cdm, _: &[u8]) -> Result<()> {
            unreachable!()
        }
        fn release(&mut self) -> bool {
            self.0.fetch_add(1, Ordering::SeqCst);
            self.1
        }
    }

    /// DEF-RELEASE-LOG: no `license` call (cancelled, E123) is `no license`; a license whose
    /// `release` did not run is `license release failed`; `release` (passed on once) is
    /// `license released`; a failed release request is `license release failed`.
    #[test]
    fn license_log_states() {
        let log = LicenseLog::default();
        let calls = Arc::new(AtomicU64::new(0));
        let mut p = log.track(Box::new(CountRelease(calls.clone(), true)), Instant::now(), "1");
        assert_eq!(log.end(), LicenseEnd::NoLicense);
        log.0.store(LICENSE_GOT, Ordering::SeqCst);
        assert_eq!(log.end(), LicenseEnd::ReleaseFailed);
        assert!(p.release());
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(log.end(), LicenseEnd::Released);

        let log = LicenseLog::default();
        let mut p = log.track(Box::new(CountRelease(calls.clone(), false)), Instant::now(), "1");
        log.0.store(LICENSE_GOT, Ordering::SeqCst);
        assert!(!p.release());
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(log.end(), LicenseEnd::ReleaseFailed);
        let line = play_end_line("81034", "Q", log.end(), 0, 5);
        assert_eq!(line, "play end id=81034 via=Q license release failed report_ms=0 release_ms=5");
        assert!(!line.contains("license released"), "{line}");
    }

    // ---- M1: home sections ----

    fn disney_fake() -> FakeSource {
        FakeSource::load_disney(&fixtures()).unwrap().expect("fixture has the Disney+ fake")
    }

    fn both() -> Sources {
        Sources::from([(ServiceId::Netflix, Arc::new(fake()) as Arc<dyn Source>), (ServiceId::Disney, Arc::new(disney_fake()) as Arc<dyn Source>)])
    }

    /// `settle` with the source of each job's service.
    fn settle_all(m: &mut Model, srcs: &Sources, now: Instant) {
        while !m.out.is_empty() {
            for (job, pgen) in std::mem::take(&mut m.out) {
                let reply = run_job(srcs[&job.service()].as_ref(), &job);
                m.apply(Done { job, pgen, reply }, now);
            }
        }
    }

    /// UX-MERGED-MODE (REQ-MSV-070): the merged home has no section title; the split home is the
    /// page before. A switch changes only the layout: the focus row stays, and no job is sent.
    #[test]
    fn merged_home_has_no_section_titles() {
        let srcs = both();
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        settle_all(&mut m, &srcs, t);
        let titles = |m: &Model| home_layout(m).iter().filter(|(l, _)| matches!(l, Line::Title(_))).count();
        assert_eq!(m.view_mode, crate::browse_settings::ViewMode::Split);
        assert_eq!(titles(&m), 2);
        let rows: Vec<Line> = home_layout(&m).into_iter().map(|(l, _)| l).filter(|l| matches!(l, Line::Row(_))).collect();
        m.home.focus = 2;
        m.out.clear();
        m.set_view_mode(crate::browse_settings::ViewMode::Merged);
        assert!(m.merged_home());
        assert_eq!(titles(&m), 0);
        let merged_rows: Vec<Line> = home_layout(&m).into_iter().map(|(l, _)| l).filter(|l| matches!(l, Line::Row(_))).collect();
        assert_eq!(merged_rows.len() + 3, rows.len(), "3 kinds of rows are merged (UX-MERGED-HOME)");
        assert_eq!((m.home.focus, m.out.len()), (2, 0), "focus stays, no request");
        m.set_view_mode(crate::browse_settings::ViewMode::Split);
        assert_eq!((titles(&m), m.home.focus, m.out.len()), (2, 2, 0));
        // One service: the same in both modes.
        let mut one = Model::new(&[ServiceId::Netflix], t);
        settle_all(&mut one, &srcs, t);
        one.view_mode = crate::browse_settings::ViewMode::Merged;
        assert!(!one.merged_home());
        assert_eq!(titles(&one), 1);
    }

    // ---- UX-MERGED-HOME: merged rows (REQ-MSV-071, 072) ----

    /// A temporary play history file name (the file is not there until a test records).
    fn history_path(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("omniplay-mix-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d.join("play_history.json")
    }

    /// A merged home of both fakes with the history file `hist`.
    fn merged_model(hist: &std::path::Path) -> (Model, Sources, Instant) {
        let srcs = both();
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        m.home.mix.history = Some(hist.to_path_buf());
        m.set_view_mode(crate::browse_settings::ViewMode::Merged);
        settle_all(&mut m, &srcs, t);
        (m, srcs, t)
    }

    /// The card ids of the first row of `service` with `context`, as the service gave them.
    fn source_ids(m: &mut Model, service: ServiceId, context: &str) -> Vec<String> {
        m.unmix();
        let ids = m.home.rows.iter().find(|r| r.service == service && r.row.context == context).map(|r| r.row.items.iter().map(|t| t.id.clone()).collect()).unwrap_or_default();
        m.sync_mix();
        ids
    }

    fn merged_cards(m: &Model, name: &str) -> Vec<(ServiceId, String)> {
        let r = m.home.rows.iter().find(|r| r.row.name == name).unwrap_or_else(|| panic!("no row {name}"));
        r.row.items.iter().enumerate().map(|(i, t)| (r.service_at(i), t.id.clone())).collect()
    }

    /// REQ-MSV-071 (1), REQ-MSV-072 (1)～(3): the kinds of rows in the table are 1 row each, the
    /// other rows stay; "continue watching" is the first row; no play history: 1:1.
    #[test]
    fn merged_home_mixes_the_table_rows() {
        let (mut m, _, _) = merged_model(&history_path("table"));
        let names: Vec<String> = m.home.rows.iter().map(|r| r.row.name.clone()).collect();
        assert_eq!(names[0], "繼續觀看");
        assert_eq!(names.iter().filter(|n| *n == "熱門").count(), 1);
        assert!(!names.iter().any(|n| n == "熱門話題" || n == "精選推薦" || n == "新上架電影"), "{names:?}");
        assert!(names.iter().any(|n| n == "動作與冒險") && names.iter().any(|n| n == "影集"), "other rows stay: {names:?}");
        // The cards: 1:1, Netflix first, one side after the other runs out.
        let (n, d) = (source_ids(&mut m, ServiceId::Netflix, "continueWatching"), source_ids(&mut m, ServiceId::Disney, "continueWatching"));
        assert_eq!((d.len(), n.len() > 4), (4, true));
        let cards = merged_cards(&m, "繼續觀看");
        let want: Vec<(ServiceId, String)> = crate::merge::interleave(n.iter().map(|i| (ServiceId::Netflix, i.clone())).collect(), d.iter().map(|i| (ServiceId::Disney, i.clone())).collect());
        assert_eq!(cards, want);
        assert!(m.logs.iter().any(|l| *l == format!("[ui] merged row name=繼續觀看 netflix={} disney=4 local=0 cards={}", n.len(), n.len() + 4)), "{:?}", m.logs);
        let (n, d) = (source_ids(&mut m, ServiceId::Netflix, "trendingNow"), source_ids(&mut m, ServiceId::Disney, "featured"));
        let hot = merged_cards(&m, "熱門");
        assert_eq!((hot[0].0, hot[1].0, hot[0].1.clone(), hot[1].1.clone()), (ServiceId::Netflix, ServiceId::Disney, n[0].clone(), d[0].clone()));
        assert_eq!(hot.len(), n.len() + d.len());
        // The Disney+ section has rows of its own left: no title, no status line.
        let lines: Vec<Line> = home_layout(&m).into_iter().map(|(l, _)| l).collect();
        assert!(!lines.iter().any(|l| matches!(l, Line::Title(_) | Line::Status(_))), "{lines:?}");
    }

    /// REQ-MSV-071 (2), (3): the play history puts its titles first, newest play first; a title
    /// that is in no "continue watching" row adds no card.
    #[test]
    fn merged_continue_row_sorts_by_history() {
        let hist = history_path("sort");
        let (mut m, _, _) = merged_model(&hist);
        let (n, d) = (source_ids(&mut m, ServiceId::Netflix, "continueWatching"), source_ids(&mut m, ServiceId::Disney, "continueWatching"));
        let before = merged_cards(&m, "繼續觀看").len();
        crate::play_history::record(&hist, ServiceId::Netflix, &n[2], &n[2], 100).unwrap();
        crate::play_history::record(&hist, ServiceId::Disney, &d[1], &d[1], 200).unwrap();
        crate::play_history::record(&hist, ServiceId::Netflix, "not-in-any-row", "x", 300).unwrap();
        m.replay_sort();
        m.sync_mix();
        let cards = merged_cards(&m, "繼續觀看");
        assert_eq!(cards.len(), before, "a title in no row adds no card");
        assert_eq!(cards[0], (ServiceId::Disney, d[1].clone()));
        assert_eq!(cards[1], (ServiceId::Netflix, n[2].clone()));
        // The others follow 1:1.
        assert_eq!(cards[2], (ServiceId::Netflix, n[0].clone()));
        assert_eq!(cards[3], (ServiceId::Disney, d[0].clone()));
        assert!(m.logs.iter().any(|l| l.starts_with("[ui] merged row name=繼續觀看") && l.contains(" local=2 ")), "{:?}", m.logs);
    }

    /// The merged rows are a view: the split home is the rows the services gave, no request
    /// goes out and the focus stays on its row (REQ-MSV-072 (6)).
    #[test]
    fn merged_rows_go_back_to_the_split_home() {
        let srcs = both();
        let t = Instant::now();
        let mut split = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        settle_all(&mut split, &srcs, t);
        let ids = |m: &Model| m.home.rows.iter().map(|r| (r.service, r.row.name.clone(), r.row.items.iter().map(|t| t.id.clone()).collect::<Vec<_>>())).collect::<Vec<_>>();
        let (mut m, _, _) = merged_model(&history_path("back"));
        m.out.clear();
        m.set_view_mode(crate::browse_settings::ViewMode::Split);
        assert_eq!(ids(&m), ids(&split));
        assert!(m.out.is_empty());
        m.set_view_mode(crate::browse_settings::ViewMode::Merged);
        assert_eq!(m.home.rows[0].row.name, "繼續觀看");
        assert!(m.out.is_empty());
    }

    /// REQ-MSV-071 (4), REQ-MSV-072 (4): Disney+ is slow. The merged rows have the Netflix cards
    /// first; when Disney+ comes its cards go in, and the shown cards of "hot" stay in place. The
    /// focus stays on its card.
    #[test]
    fn merged_rows_fill_in_a_slow_service() {
        let srcs = both();
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        m.home.mix.history = Some(history_path("slow"));
        m.set_view_mode(crate::browse_settings::ViewMode::Merged);
        let jobs = std::mem::take(&mut m.out);
        let (disney, netflix): (Vec<_>, Vec<_>) = jobs.into_iter().partition(|(j, _)| j.service() == ServiceId::Disney);
        for (job, pgen) in netflix {
            let reply = run_job(srcs[&job.service()].as_ref(), &job);
            m.apply(Done { job, pgen, reply }, t);
        }
        let cw = merged_cards(&m, "繼續觀看");
        assert!(cw.iter().all(|c| c.0 == ServiceId::Netflix) && cw.len() > 4);
        let hot = merged_cards(&m, "熱門");
        assert!(hot.iter().all(|c| c.0 == ServiceId::Netflix));
        // The Netflix cards have shown for a while: they stay in place.
        for v in m.home.mix.since.values_mut() {
            *v -= Duration::from_secs(5);
        }
        m.home.focus = 0;
        m.home.rows[0].col = 2;
        let focused = m.home.rows[0].row.items[2].id.clone();
        for (job, pgen) in disney {
            let reply = run_job(srcs[&job.service()].as_ref(), &job);
            m.apply(Done { job, pgen, reply }, t);
        }
        settle_all(&mut m, &srcs, t);
        let r = &m.home.rows[m.home.focus];
        assert_eq!((r.row.name.as_str(), r.row.items[r.col].id.clone()), ("繼續觀看", focused), "the focus stays on its card");
        assert!(merged_cards(&m, "繼續觀看").iter().any(|c| c.0 == ServiceId::Disney));
        let hot2 = merged_cards(&m, "熱門");
        assert_eq!(hot2[..hot.len()], hot[..], "the shown cards stay in place");
        assert!(hot2.len() > hot.len() && hot2[hot.len()].0 == ServiceId::Disney);
    }

    /// MIX_GRACE (lead, #614): within the first second a service that comes later is interleaved
    /// as if both came together, and the focus stays on its card. A key on the row fixes the
    /// shown cards at once.
    #[test]
    fn merged_row_grace_keeps_focus_and_a_key_fixes_the_cards() {
        let srcs = both();
        let run = |key: bool| {
            let t = Instant::now();
            let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
            m.home.mix.history = Some(history_path("grace"));
            m.set_view_mode(crate::browse_settings::ViewMode::Merged);
            let jobs = std::mem::take(&mut m.out);
            let (disney, netflix): (Vec<_>, Vec<_>) = jobs.into_iter().partition(|(j, _)| j.service() == ServiceId::Disney);
            for (job, pgen) in disney {
                let reply = run_job(srcs[&job.service()].as_ref(), &job);
                m.apply(Done { job, pgen, reply }, t);
            }
            let hi = m.home.rows.iter().position(|r| r.row.name == "熱門").unwrap();
            let before = merged_cards(&m, "熱門");
            m.home.focus = hi;
            m.home.rows[hi].col = 2;
            let focused = m.home.rows[hi].row.items[2].id.clone();
            if key {
                m.move_focus(Dir::Right, t);
                m.home.rows[hi].col = 2;
            }
            for (job, pgen) in netflix {
                let reply = run_job(srcs[&job.service()].as_ref(), &job);
                m.apply(Done { job, pgen, reply }, t);
            }
            let hi = m.home.rows.iter().position(|r| r.row.name == "熱門").unwrap();
            let r = &m.home.rows[hi];
            (before, merged_cards(&m, "熱門"), r.row.items[r.col].id.clone() == focused)
        };
        // Within the grace: the cards are interleaved again, and the card with the focus is the same.
        let (before, after, same) = run(false);
        assert_eq!(after[0].0, ServiceId::Netflix);
        assert_ne!(after[..before.len()], before[..]);
        assert!(same, "the focus stays on its card");
        // A key on the row: the shown cards stay in place, Netflix follows.
        let (before, after, _) = run(true);
        assert_eq!(after[..before.len()], before[..]);
    }

    /// REQ-MSV-072 (5): the right end of a merged row asks each service for the next page of its
    /// own row. Nothing else is asked.
    #[test]
    fn merged_row_pages_each_service() {
        let (mut m, _, t) = merged_model(&history_path("page"));
        m.out.clear();
        let ri = m.home.rows.iter().position(|r| r.row.name == "熱門").unwrap();
        assert!(m.mixed_row(ri));
        let len = m.home.rows[ri].row.items.len();
        assert!(m.home.rows[ri].next.is_some(), "Netflix has more cards than the first page");
        m.home.rows[ri].left = len.saturating_sub(m.home.vis_cols.max(1));
        m.maybe_more(ri, t);
        let services: Vec<ServiceId> = m.out.iter().map(|(j, _)| j.service()).collect();
        assert!(!services.is_empty() && services.iter().all(|s| *s == ServiceId::Netflix), "{services:?}");
        assert!(m.home.rows[ri].loading, "the merged row waits for the page");
    }

    /// UX-HOME review nit 1: 設定檔 of the top bar opens the menu of the service `P` gives (the
    /// focused row's), not the one of the first row after `go_home`.
    #[test]
    fn nav_profile_target_before_home() {
        let srcs = both();
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        settle_all(&mut m, &srcs, t);
        m.home.focus = m.rows_of(ServiceId::Disney).start;
        assert_eq!(m.profile_target(|_| true), Some(ServiceId::Disney));
        assert_eq!(m.nav_profile(|_| true, t), Some(ServiceId::Disney));
        assert_eq!((m.home.focus, m.page()), (0, PageKind::Home));
        assert_eq!(m.profile_target(|_| true), Some(ServiceId::Netflix), "after go_home: the first row's");
        assert_eq!(m.profile_target(|s| s == ServiceId::Netflix), Some(ServiceId::Netflix));
    }

    /// UX-HOME review nit 2: 搜尋 of the top bar on the search page (also under a details page)
    /// keeps the text and the results.
    #[test]
    fn nav_search_keeps_text() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        m.nav_search(t);
        assert_eq!(m.page(), PageKind::Search);
        m.search_edit("海風".into(), t);
        m.tick(t + DEBOUNCE);
        settle(&mut m, &f, t);
        let n = m.search.groups[0].results.len();
        assert!(n > 0);
        m.nav_search(t);
        assert_eq!((m.page(), m.search.text.as_str(), m.search.groups[0].results.len()), (PageKind::Search, "海風", n));
        m.move_focus(Dir::Down, t);
        m.enter(t);
        assert_eq!(m.page(), PageKind::Details);
        m.nav_search(t);
        assert_eq!((m.stack.clone(), m.search.text.as_str()), (vec![PageKind::Home, PageKind::Search], "海風"));
        // From the home page: a new search page, as `/`.
        m.back(t);
        m.nav_search(t);
        assert_eq!((m.page(), m.search.text.as_str()), (PageKind::Search, ""));
    }

    /// UX-HOME review nit 3: the billboard of a `Refreshed` home replaces the one shown.
    #[test]
    fn refreshed_home_updates_billboard() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        assert_eq!(m.home.head.shown().map(|(_, b)| b.item.id.clone()), Some("81005".to_string()));
        let mut home = f.home(HOME_ROWS, PER_ROW).unwrap();
        let mut b = home.billboard.take().unwrap();
        b.item = m.home.rows[1].row.items[0].clone();
        home.billboard = Some(b.clone());
        let job = Job::Row { service: ServiceId::Netflix, index: 1, row: m.home.rows[1].row.clone(), from: PER_ROW as u32 };
        let pgen = m.generation((Slot::Home, Some(ServiceId::Netflix)));
        let reply = Reply::Row(Ok(RowOutcome::Refreshed { home, index: 1, matched: false, page: Page { items: Vec::new(), next: None } }));
        m.apply(Done { job, pgen, reply }, t);
        assert_eq!(m.home.head.shown().map(|(_, x)| x.item.id.clone()), Some(b.item.id.clone()));
        assert_ne!(b.item.id, "81005");
    }

    fn titles_of(m: &Model, service: ServiceId) -> Vec<String> {
        m.home.rows[m.rows_of(service)].iter().flat_map(|r| r.row.items.iter().map(|t| t.title.clone())).collect()
    }

    #[test]
    fn disney_fake_loads_string_ids_and_ranks() {
        let d = disney_fake();
        let h = d.home(HOME_ROWS, PER_ROW).unwrap();
        let got: Vec<(usize, &str)> = h.rows.iter().map(|r| (r.rank, r.name.as_str())).collect();
        assert_eq!(got, [(0, "繼續觀看"), (1, "精選推薦"), (2, "新上架電影"), (5, "影集")]);
        let first = &h.rows[1].items[0];
        assert_eq!((first.id.as_str(), first.title.as_str()), ("entity-00000000-0000-4000-8000-000000000001", "海風少年 1"));
        let show = h.rows[3].items[0].clone();
        assert_eq!(show.kind, Kind::Show);
        assert_eq!(d.details(&show.id).unwrap().season_count, Some(2));
        let seasons = d.seasons(&show.id).unwrap();
        assert_eq!(seasons.len(), 2);
        assert_eq!(d.episodes(&seasons[1].id, 0).unwrap().items.len(), 5);
        // No Disney+ fake in a directory without its home file: only Netflix.
        let dir = std::env::temp_dir().join(format!("nfview-nodisney-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(FakeSource::load_disney(&dir).unwrap().is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// REQ-MSV-001, 002, 003: one section per service, Netflix first, the same title in both.
    #[test]
    fn two_sections_in_order() {
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Disney, ServiceId::Netflix], t);
        let order: Vec<ServiceId> = m.home.sections.iter().map(|s| s.service).collect();
        assert_eq!(order, [ServiceId::Netflix, ServiceId::Disney]);
        let jobs: Vec<Job> = m.out.iter().map(|(j, _)| j.clone()).collect();
        assert_eq!(jobs, [Job::Home(ServiceId::Netflix), Job::Home(ServiceId::Disney)]);
        settle_all(&mut m, &both(), t);
        assert!(m.home.sections.iter().all(|s| s.load == Load::Ready));
        let (n, d) = (m.rows_of(ServiceId::Netflix), m.rows_of(ServiceId::Disney));
        assert_eq!((n.start, n.end, d.end), (0, fake().row_count(), m.home.rows.len()));
        assert_eq!(d.len(), 4);
        let ranks: Vec<usize> = m.home.rows[d.clone()].iter().map(|r| r.row.rank).collect();
        assert_eq!(ranks, [0, 1, 2, 5], "ordered by rank, gaps kept");
        // REQ-MSV-003: not merged, one in each section.
        assert!(titles_of(&m, ServiceId::Netflix).iter().any(|x| x == "海風少年 1"));
        assert!(titles_of(&m, ServiceId::Disney).iter().any(|x| x == "海風少年 1"));
        let lines: Vec<&String> = m.logs.iter().filter(|l| l.contains("section=")).collect();
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[0].contains("section=netflix ready title=Netflix"));
        assert!(lines[1].contains("section=disney ready title=Disney+ rows=4"));
        // The focus moves down from the last Netflix row into the Disney+ section.
        m.home.focus = n.end - 1;
        m.move_focus(Dir::Down, t);
        assert_eq!(m.home.focus, d.start);
        assert_eq!(m.home.rows[m.home.focus].service, ServiceId::Disney);
        m.enter(t);
        let det = m.details.as_ref().unwrap();
        assert_eq!(det.key.service, ServiceId::Disney);
        assert!(det.key.id.starts_with("entity-"));
    }

    /// REQ-MSV-002: the section that comes back first shows first; a later section of an
    /// earlier service goes above it, and the focus stays on the same row.
    #[test]
    fn late_section_goes_in_its_place() {
        let t = Instant::now();
        let srcs = both();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        let jobs = std::mem::take(&mut m.out);
        let (nf, dn) = (jobs[0].clone(), jobs[1].clone());
        let reply = run_job(srcs[&ServiceId::Disney].as_ref(), &dn.0);
        m.apply(Done { job: dn.0, pgen: dn.1, reply }, t);
        assert_eq!(m.home.sections[0].load, Load::Loading);
        assert_eq!(m.home.sections[1].load, Load::Ready);
        assert_eq!(m.home.rows.len(), 4);
        assert!(m.logs.iter().any(|l| l.contains("focus row=0 col=0")));
        // Layout: the loading Netflix section stays visible above.
        let lines: Vec<Line> = home_lines(&m, 0.0).into_iter().map(|(l, _)| l).collect();
        assert_eq!(&lines[..4], [Line::Title(0), Line::Status(0), Line::Title(1), Line::Row(0)]);
        m.move_focus(Dir::Down, t);
        m.move_focus(Dir::Right, t);
        let focused = m.home.rows[m.home.focus].row.items[m.home.rows[m.home.focus].col].id.clone();
        // Netflix arrives: its rows go first; the focus stays on the same Disney+ tile.
        let reply = run_job(srcs[&ServiceId::Netflix].as_ref(), &nf.0);
        m.logs.clear();
        m.apply(Done { job: nf.0, pgen: nf.1, reply }, t);
        let n = m.rows_of(ServiceId::Netflix).len();
        assert!(n > 0);
        assert_eq!(m.home.focus, n + 1);
        let r = &m.home.rows[m.home.focus];
        assert_eq!((r.service, r.row.items[r.col].id.clone()), (ServiceId::Disney, focused));
        assert!(m.logs.iter().any(|l| l.contains(&format!("focus row={} col=1", n + 1))), "{:?}", m.logs);
        // Not moved yet: the page starts at the first section when the later one comes in.
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        let jobs = std::mem::take(&mut m.out);
        for (job, pgen) in jobs.into_iter().rev() {
            let reply = run_job(srcs[&job.service()].as_ref(), &job);
            m.apply(Done { job, pgen, reply }, t);
        }
        assert_eq!((m.home.focus, m.home.top), (0, 0));
        assert_eq!(m.home.rows[0].service, ServiceId::Netflix);
    }

    /// One service fails: only its section shows the error; retry asks only that service again.
    #[test]
    fn failed_section_alone() {
        let mut f = fake();
        f.fail.push(FakeFail { op: "home".into(), from: Duration::ZERO, to: Duration::from_secs(3600) });
        let srcs = Sources::from([(ServiceId::Netflix, Arc::new(f) as Arc<dyn Source>), (ServiceId::Disney, Arc::new(disney_fake()) as Arc<dyn Source>)]);
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        settle_all(&mut m, &srcs, t);
        assert!(matches!(m.home.sections[0].load, Load::Failed(_)));
        assert_eq!(m.home.sections[1].load, Load::Ready);
        assert_eq!(m.rows_of(ServiceId::Disney), 0..4);
        assert!(!m.failed(), "Disney+ rows can be opened: Enter opens, not retries");
        assert!(m.logs.iter().any(|l| l.contains("section=netflix failed")));
        m.retry("script", t);
        let jobs: Vec<Job> = m.out.iter().map(|(j, _)| j.clone()).collect();
        assert_eq!(jobs, [Job::Home(ServiceId::Netflix)]);
        assert_eq!(m.home.sections[0].load, Load::Loading);
        // Both failed: Enter retries both.
        let mut g = fake();
        g.fail.push(FakeFail { op: "all".into(), from: Duration::ZERO, to: Duration::from_secs(3600) });
        let mut d = disney_fake();
        d.fail.push(FakeFail { op: "all".into(), from: Duration::ZERO, to: Duration::from_secs(3600) });
        let srcs = Sources::from([(ServiceId::Netflix, Arc::new(g) as Arc<dyn Source>), (ServiceId::Disney, Arc::new(d) as Arc<dyn Source>)]);
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        settle_all(&mut m, &srcs, t);
        assert!(m.failed());
        m.enter(t);
        assert_eq!(m.out.len(), 2);
    }

    /// The home generation is per service: sending the Disney+ home again does not drop the
    /// Netflix home reply.
    #[test]
    fn home_generation_per_service() {
        let t = Instant::now();
        let srcs = both();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        let jobs = std::mem::take(&mut m.out);
        m.send(Job::Home(ServiceId::Disney), true);
        let (job, pgen) = jobs[0].clone();
        let reply = run_job(srcs[&ServiceId::Netflix].as_ref(), &job);
        m.apply(Done { job, pgen, reply }, t);
        assert_eq!(m.home.sections[0].load, Load::Ready);
        // The old Disney+ reply is stale now.
        let (job, pgen) = jobs[1].clone();
        let reply = run_job(srcs[&ServiceId::Disney].as_ref(), &job);
        m.apply(Done { job, pgen, reply }, t);
        assert_eq!(m.home.sections[1].load, Load::Loading);
        assert!(m.logs.iter().any(|l| l.contains("drop stale Home")));
    }

    /// A row job names its row inside its service: rows of another service that come in while
    /// it runs do not move it.
    #[test]
    fn row_job_index_per_service() {
        let t = Instant::now();
        let srcs = both();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        m.home.vis_cols = 2;
        let jobs = std::mem::take(&mut m.out);
        let (dj, dg) = jobs[1].clone();
        let reply = run_job(srcs[&ServiceId::Disney].as_ref(), &dj);
        m.apply(Done { job: dj, pgen: dg, reply }, t);
        // Disney+ row 1 (after "繼續觀看") has 7 items; ask for more from 3 (a short first page).
        m.home.rows[1].row.items.truncate(3);
        m.home.rows[1].next = Some(3);
        m.home.rows[1].left = 1;
        m.maybe_more(1, t);
        let (rj, rg) = m.out.pop().unwrap();
        assert!(matches!(&rj, Job::Row { service: ServiceId::Disney, index: 1, from: 3, .. }), "{rj:?}");
        // Netflix arrives first.
        let (nj, ng) = jobs[0].clone();
        let reply = run_job(srcs[&ServiceId::Netflix].as_ref(), &nj);
        m.apply(Done { job: nj, pgen: ng, reply }, t);
        let reply = run_job(srcs[&ServiceId::Disney].as_ref(), &rj);
        m.apply(Done { job: rj, pgen: rg, reply }, t);
        let r = &m.home.rows[m.rows_of(ServiceId::Disney).start + 1];
        assert_eq!((r.service, r.row.items.len(), r.loading), (ServiceId::Disney, 7, false));
        let n0 = &m.home.rows[0];
        assert_eq!(n0.service, ServiceId::Netflix);
        assert!(!n0.loading);
    }

    /// A source whose home blocks until `release` drops.
    struct HeldHome {
        inner: FakeSource,
        release: Mutex<Receiver<()>>,
    }

    impl Source for HeldHome {
        fn home(&self, rows: usize, per_row: usize) -> Res<Home> {
            let _ = self.release.lock().unwrap().recv();
            self.inner.home(rows, per_row)
        }
        fn row_op(&self, old: &Row, from: u32, rows: usize, per_row: usize) -> Res<RowOutcome> {
            self.inner.row_op(old, from, rows, per_row)
        }
        fn details(&self, id: &str) -> Res<Details> {
            self.inner.details(id)
        }
        fn seasons(&self, show_id: &str) -> Res<Vec<Season>> {
            self.inner.seasons(show_id)
        }
        fn episodes(&self, season_id: &str, from: u32) -> Res<Page<Episode>> {
            self.inner.episodes(season_id, from)
        }
        fn search(&self, term: &str, from: u32) -> Res<Page<TitleRef>> {
            self.inner.search(term, from)
        }
        fn continue_watching(&self) -> Res<Option<Row>> {
            self.inner.continue_watching()
        }
    }

    /// REQ-MSV-002: the home of each service has its own worker lane. A Disney+ home that does
    /// not end does not hold up the Netflix home; a second Disney+ home waits for the first.
    #[test]
    fn loader_home_lane_per_service() {
        let (release, rx) = mpsc::channel::<()>();
        let held: Arc<dyn Source> = Arc::new(HeldHome { inner: disney_fake(), release: Mutex::new(rx) });
        let srcs = Sources::from([(ServiceId::Netflix, Arc::new(fake()) as Arc<dyn Source>), (ServiceId::Disney, held)]);
        let mut l = Loader::new(srcs, Arc::new(|| {}));
        l.submit(Job::Home(ServiceId::Disney), 1);
        l.submit(Job::Home(ServiceId::Netflix), 2);
        assert_eq!(l.waiting(), 0, "both run");
        l.submit(Job::Home(ServiceId::Disney), 3);
        assert_eq!(l.waiting(), 1, "the second Disney+ home waits");
        let t0 = Instant::now();
        let mut got = Vec::new();
        while got.is_empty() && t0.elapsed() < Duration::from_secs(10) {
            got = l.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(matches!(&got[..], [Done { job: Job::Home(ServiceId::Netflix), pgen: 2, reply: Reply::Home(Ok(_)) }]), "{got:?}");
        assert!(!l.idle(), "Disney+ home still runs");
        drop(release);
        let mut pg = Vec::new();
        while pg.len() < 2 && t0.elapsed() < Duration::from_secs(10) {
            pg.extend(l.poll().into_iter().map(|d| d.pgen));
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(pg, [1, 3]);
        assert!(l.idle());
        // Row jobs: the queue keeps one per row of each service; a home of one service removes
        // only that service's waiting rows.
        let h = fake().home(HOME_ROWS, PER_ROW).unwrap();
        let row = |s: ServiceId, i: usize| Job::Row { service: s, index: i, row: h.rows[i].clone(), from: 20 };
        l.rows_run = vec![row(ServiceId::Netflix, 0).row_key().unwrap(), row(ServiceId::Disney, 0).row_key().unwrap()];
        l.submit(row(ServiceId::Netflix, 1), 0);
        l.submit(row(ServiceId::Disney, 1), 0);
        l.submit(row(ServiceId::Disney, 1), 0);
        assert_eq!(l.waiting(), 2, "same index, other service: two entries; same row: one");
        l.busy.insert(Job::Home(ServiceId::Disney).lane());
        l.submit(Job::Home(ServiceId::Disney), 0);
        assert_eq!(l.rows.len(), 1);
        assert!(matches!(l.rows[0].0, Job::Row { service: ServiceId::Netflix, .. }));
    }

    /// TD-MULTISRC review N1: the poster cache key has the service.
    #[test]
    fn poster_key_has_service() {
        assert_eq!(poster_id(&TitleKey::netflix(80_100_172)), 80_100_172, "Netflix cache names unchanged");
        let d = poster_id(&TitleKey::new(ServiceId::Disney, "80100172"));
        assert_ne!(d, 80_100_172, "same id, other service");
        assert_ne!(d & POSTER_OTHER, 0);
        let e = TitleKey::new(ServiceId::Disney, "entity-00000000-0000-4000-8000-000000000001");
        assert_eq!(poster_id(&e), poster_id(&e.clone()));
        assert_ne!(poster_id(&e), poster_id(&TitleKey::new(ServiceId::Netflix, e.id.clone())));
        assert_ne!(poster_id(&TitleKey::new(ServiceId::Netflix, "abc")) & POSTER_OTHER, 0);
    }

    /// The layout of the home lines: a title over the first row of each section. Scrolled
    /// down, the lines in view move up by the page position; `top` is the first row in view.
    #[test]
    fn home_lines_titles_and_scroll() {
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        settle_all(&mut m, &both(), t);
        let n = m.rows_of(ServiceId::Netflix).len();
        let y0 = PAGE_PAD + if m.home.head.shown().is_some() { home::BILLBOARD_H } else { 0.0 };
        let all = home_layout(&m);
        assert_eq!(all[0], (Line::Title(0), y0));
        assert_eq!(all[1], (Line::Row(0), y0 + SECTION_H));
        assert_eq!(all[n + 1].0, Line::Title(1));
        assert_eq!(all[n + 2].0, Line::Row(n));
        m.home.view_h = 10_000.0;
        assert_eq!(home_lines(&m, 10.0)[0], (Line::Title(0), 10.0 + y0));
        // Row 2 at the top of the view: the lines start with it; 10 points less, with the
        // bottom of row 1.
        m.home.view_h = VIEW_H;
        let y2 = all[3].1;
        m.scroll_to(y2);
        assert_eq!((m.home.scroll, m.home.top), (y2, 2));
        assert_eq!(home_lines(&m, 0.0)[0], (Line::Row(2), 0.0));
        m.scroll_to(y2 - 10.0);
        assert_eq!(m.home.top, 1);
        // The row height follows the window width (REQ-STY-003): not a whole number of points.
        let l = home_lines(&m, 0.0);
        assert_eq!((l[0].0, l[1]), (Line::Row(1), (Line::Row(2), 10.0)));
        assert!((l[0].1 - (10.0 - ROW_H)).abs() < 1e-3, "{l:?}");
        // Past the end: the page stops with its last line in view.
        m.scroll_to(1e9);
        let (last, ly) = *all.last().unwrap();
        assert_eq!(m.home.scroll, ly + last.height(&m) + PAGE_PAD - VIEW_H);
        m.scroll_to(-5.0);
        assert_eq!((m.home.scroll, m.home.top), (0.0, 0));
        // One section only, as before M1 with a title line.
        let mut m = Model::new(&[ServiceId::Netflix], t);
        settle(&mut m, &fake(), t);
        assert_eq!(home_layout(&m).len(), 1 + m.home.rows.len());
    }

    /// A title of a service without an opener: one neutral line, no start, no play request.
    #[test]
    fn not_wired_service_shows_message() {
        let (mut app, _tx) = start_app();
        app.services.insert(ServiceId::Disney, Service { source: Arc::new(disney_fake()), opener: None, trailer: None });
        let id = TitleKey::new(ServiceId::Disney, "entity-00000000-0000-4000-8000-000000000002");
        app.start_play(PlayReq { id: id.clone(), title: id, trailer: false }, Instant::now());
        assert!(matches!(app.mode, Mode::Browse), "no start");
        assert!(!starting(&app));
        let (msg, _) = app.model.notice.clone().unwrap();
        assert_eq!(msg, NOT_WIRED);
        assert!(!msg.contains("Disney"), "no service name in the message");
    }

    // ---- Y-UI-WATCH-PLAY: the YouTube watch page plays ----

    /// An app whose YouTube page has the watch page of `vid-001` (chapters at 0, 130, 420, 1260 s).
    fn yt_app() -> App {
        use crate::browse_youtube::{FakeYt, Yt, YtCard, YtSource};
        use crate::browse_youtube_watch::Watch;
        let (mut app, _tx) = start_app();
        let src: Arc<dyn YtSource> = Arc::new(FakeYt::load(&std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse")).expect("fixture"));
        let card = YtCard { video_id: "vid-001".into(), title: "標題".into(), channel: "頻道".into(), length_secs: 600, thumbnail: "x.png".into(), views: None, published: None, summary: None, resume_secs: None, progress_pct: None };
        let mut y = Yt::new(src.clone(), Arc::new(|| {})).sync();
        let mut w = Watch::open(src, Arc::new(|| {}), false, card);
        w.poll();
        y.watch = Some(w);
        app.model.nav.yt = Some(y);
        app
    }

    fn yt_press(app: &mut App, it: crate::browse_youtube_watch::Item) {
        app.model.nav.yt.as_mut().and_then(|y| y.watch.as_mut()).expect("watch page").activate(it);
        app.yt_take_play(Instant::now());
    }

    // ---- DEF-YT-AD-FAIL-SKIP (REQ-YT-084, lead decision 240) ----

    /// A stream with 5 fragments. With `player`: it sends nothing while that player is there, not
    /// even its init segment, so the engine has no error of its own on any platform (Windows has
    /// no decoder for clear video). Without: each fragment is a transport error.
    struct NoSegments {
        player: Option<std::sync::Weak<()>>,
    }
    impl nfsource::SegmentProvider for NoSegments {
        fn service(&self) -> &'static str {
            "test"
        }
        fn load(&self) -> Result<(Vec<u8>, crate::seek_index::SegIndex)> {
            fn bx(t: &[u8; 4], body: &[u8]) -> Vec<u8> {
                [&((body.len() + 8) as u32).to_be_bytes()[..], t, body].concat()
            }
            // A clear H.264 track.
            let entry = [vec![0; 78], bx(b"avcC", &[1, 0x64, 0, 0x1f, 0xff, 0xe0, 0])].concat();
            let stsd = [vec![0; 8], bx(b"avc1", &entry)].concat();
            let mdia = [bx(b"mdhd", &[0; 24]), bx(b"minf", &bx(b"stbl", &bx(b"stsd", &stsd)))].concat();
            let moov = bx(b"moov", &[bx(b"mvhd", &[0; 100]), bx(b"trak", &bx(b"mdia", &mdia))].concat());
            let fragments = (0..5).map(|i| crate::seek_index::Fragment { start: i * 2, dur: 2, offset: 0, size: 1 }).collect();
            Ok((moov, crate::seek_index::SegIndex { timescale: 1, fragments }))
        }
        fn begin(&self, _: Option<i64>) {
            let Some(player) = &self.player else { return };
            while player.strong_count() > 0 {
                std::thread::sleep(Duration::from_millis(5));
            }
            // The engine is finished right after the player is dropped; an error after its stop
            // does not count.
            std::thread::sleep(Duration::from_millis(200));
        }
        fn position(&self, _: i64) {}
        fn segment(&self, _: usize) -> Result<Option<Arc<[u8]>>> {
            Err(anyhow!("test: no segment"))
        }
        fn close(&self) {}
    }

    struct NoHttp;
    impl crate::youtube_play::Http for NoHttp {
        fn request(&self, _: &str, _: &str, _: &[(String, String)], _: Option<&str>) -> std::result::Result<String, crate::youtube_play::Error> {
            Ok(String::new())
        }
    }

    fn no_segments_stage(ad: Option<(usize, usize)>, player: Option<std::sync::Weak<()>>) -> PlanStage {
        let track = || nfsource::Track { url: nfsource::register_provider(Arc::new(NoSegments { player: player.clone() })), sidx: None };
        let source = nfsource::Source {
            name: "test-ad".into(),
            video: track(),
            video_alternates: Vec::new(),
            audio: vec![nfsource::AudioSource { lang: "und".into(), name: "audio".into(), track: track() }],
            pssh: Vec::new(),
            license: Box::new(crate::trailer::TrailerLicense { clear_manifest: true, inner: None }),
        };
        let cfg = ui::Config {
            title: String::new(),
            bar_title: ui::BarTitle::default(),
            subs: Vec::new(),
            subs_later: None,
            sub_lang: String::new(),
            audio: Vec::new(),
            sub_bg_opacity: 0,
            test_content: false,
            exit_on_error: false,
            episodes: None,
            intro: None,
            recap: None,
        };
        PlanStage { source: Box::new(move || Ok(source)), ad, start_us: None, cfg, link: playreport::Link::observer(Arc::new(|_| {})), quality: None, at_break: None }
    }

    /// An ad with a skip time of 5 s; it played 5 s.
    fn ad_run() -> Arc<crate::youtube_ads::AdRun> {
        let run = ad_run_of(1, Arc::new(NoHttp));
        play_5_s(&run);
        run
    }

    /// Notes what the ads report: the last part of the URLs.
    #[derive(Default)]
    struct Pings(Mutex<Vec<String>>);
    impl crate::youtube_play::Http for Pings {
        fn request(&self, _: &str, url: &str, _: &[(String, String)], _: Option<&str>) -> std::result::Result<String, crate::youtube_play::Error> {
            self.0.lock().unwrap().push(url.rsplit('/').next().unwrap().to_string());
            Ok(String::new())
        }
    }

    /// The ad of `run` that is next plays 5 s.
    fn play_5_s(run: &crate::youtube_ads::AdRun) {
        for s in [0.0, 5.0] {
            run.observe(&playreport::Snapshot { position_s: Some(s), paused: false, ended: false, audio_track: 0, seeks: 0 });
        }
    }

    /// `n` ads like the one of `ad_run`, not started. Each has a URL for its start, end and close.
    fn ad_run_of(n: usize, http: Arc<dyn crate::youtube_play::Http + Send + Sync>) -> Arc<crate::youtube_ads::AdRun> {
        use crate::youtube_ads::{Ad, AdRun, PingSender, PingUrl, Pings};
        let client = crate::youtube_play::Client::new("UA", &[], &serde_json::json!({"client": {"clientName": "WEB", "clientVersion": "2.0"}})).unwrap();
        let ad = |i| {
            let list = |name: &str, ev: &str| (name.to_string(), vec![PingUrl { url: format!("https://www.youtube.com/{ev}-{i}"), offset_ms: None }]);
            let pings = Pings([list("startPings", "start"), list("completePings", "complete"), list("closePings", "close")].into());
            Ad { video_id: format!("ad{i}"), length_ms: Some(10_000), skip_ms: Some(5000), pings, stream: None }
        };
        Arc::new(AdRun::new((1..=n).map(ad).collect(), "N", PingSender::start(http, client, |_| {}), |_| {}))
    }

    fn ad_state(run: Option<Arc<crate::youtube_ads::AdRun>>, cur: Option<(usize, usize)>, rest: VecDeque<PlanStage>) -> AdState {
        AdState { run, cur, rest, failed: Arc::default(), alive: Arc::new(AtomicBool::new(true)), title: None, at_break: None, resume_s: None, kept: None, paused: false, _end: PlayEnd::new(|| {}) }
    }

    /// The first video of a playlist of 3 plays ad 1 of 1, past its skip time. `media`: what the
    /// player shows, over an engine that waits; None: the engine's own view, and its segments do
    /// not arrive.
    fn app_in_an_ad(media: Option<ui::tests::FakeMedia>) -> (App, Arc<crate::youtube_ads::AdRun>) {
        let run = ad_run();
        (app_in_the_ad(media, &run), run)
    }

    /// `app_in_an_ad` with the ad of `run`.
    fn app_in_the_ad(media: Option<ui::tests::FakeMedia>, run: &Arc<crate::youtube_ads::AdRun>) -> App {
        use crate::browse_youtube::{FakeYt, Sec, Yt, YtSource};
        let (mut app, _tx) = start_app();
        let src: Arc<dyn YtSource> = Arc::new(FakeYt::load(&fixtures()).expect("fixture"));
        let mut y = Yt::new(src, Arc::new(|| {})).sync();
        y.enter();
        y.poll();
        y.show(Sec::Playlist("PLfake4".into()));
        y.poll();
        y.activate(0);
        y.poll();
        y.watch.as_mut().unwrap().poll();
        assert!(y.can_autoplay());
        app.model.nav.yt = Some(y);

        let ads = ad_state(Some(run.clone()), Some((1, 1)), VecDeque::from([no_segments_stage(None, None)]));
        let stage = no_segments_stage(Some((1, 1)), media.as_ref().map(|m| Arc::downgrade(&m.alive)));
        play_stage(&mut app, stage, media, ads);
        app
    }

    /// `stage` plays in `app`, with `media` as in `app_in_an_ad`.
    fn play_stage(app: &mut App, stage: PlanStage, media: Option<ui::tests::FakeMedia>, mut ads: AdState) {
        let PlanStage { source, cfg, link, .. } = stage;
        let (engine, view) = Engine::start(engine::Options { limit_secs: f64::INFINITY, no_audio: true, inject_decode_err: Vec::new(), content: source().unwrap() }).unwrap();
        let view: Box<dyn crate::media::Media> = match media {
            Some(m) => Box::new(m),
            None => Box::new(view),
        };
        let mut player = ui::Player::over(view, cfg, app.ctx.clone());
        ads.set_player(&mut player);
        player.set_plays_on(true);
        let key = TitleKey::new(ServiceId::YouTube, "vid-090");
        let req = PlayReq { id: key.clone(), title: key, trailer: false };
        let report = PlayReport::new(link, playreport::Title::default());
        player.set_report(report.clone());
        app.mode = Mode::Playing(Box::new(Playing { player, engine, req, report, license: LicenseLog::default(), audio_langs: Vec::new(), ads: Some(ads) }));
    }

    fn playing(app: &mut App) -> &mut Playing {
        let Mode::Playing(p) = &mut app.mode else { panic!("not playing") };
        p
    }

    /// One pass of the player with `Enter` pressed (`enter`). Gives its state.
    fn player_pass(app: &mut App, enter: bool) -> ui::PlayerState {
        let ctx = app.ctx.clone();
        let p = playing(app);
        let key = |pressed| Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
        let events = if enter { vec![key(true), key(false)] } else { Vec::new() };
        let mut state = ui::PlayerState::Running;
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| state = p.player.update_over(ui));
        out.textures_delta.clear();
        state
    }

    /// Passes until the player closes, with `Enter` on each one after the error. Gives its `via`.
    fn enter_until_closed(app: &mut App) -> &'static str {
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            let failed = playing(app).player.ad_error().is_some();
            match player_pass(app, failed) {
                ui::PlayerState::Running => {}
                ui::PlayerState::Closed(via) => return via,
                s => panic!("{s:?}"),
            }
            assert!(Instant::now() < end, "the ad does not stop");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The play is over with the message, and the next video of the playlist does not start.
    fn assert_stopped_by_the_ad(app: &App, run: &crate::youtube_ads::AdRun, msg: &str) {
        assert!(matches!(app.mode, Mode::Browse), "nothing starts");
        assert_eq!(app.pop.failed.as_deref(), Some(msg), "in the player window");
        assert!(app.popup() && app.model.notice.is_none());
        let y = app.model.nav.yt.as_ref().unwrap();
        assert_eq!(y.watch.as_ref().unwrap().card.video_id, "vid-090", "the page of the same video");
        assert_eq!(run.phase(), crate::youtube_ads::Phase::Content, "the ad has sent its error pings");
    }

    /// The tests below: without an error of the media, the engine has none either (so what they see
    /// is the error of the media), and `Enter` skips.
    #[test]
    fn an_ad_without_an_error_is_skipped_or_left_with_no_message() {
        let (mut app, run) = app_in_an_ad(Some(Default::default()));
        for _ in 0..20 {
            assert_eq!(player_pass(&mut app, false), ui::PlayerState::Running);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(player_pass(&mut app, true), ui::PlayerState::NextStage);
        assert_eq!(run.phase(), crate::youtube_ads::Phase::Content);
        app.end_play("Esc");
        assert_eq!(app.model.notice.as_ref().map(|(m, _)| m.as_str()), None);
    }

    /// A pre-roll ad left before its first picture reports nothing: the user did not see it. Left while it
    /// plays: its `closePings`, once.
    #[test]
    fn only_a_preroll_ad_that_started_reports_that_the_user_left() {
        for (started, want) in [(false, &[][..]), (true, &["start-1", "close-1"][..])] {
            let pings: Arc<Pings> = Arc::default();
            let run = ad_run_of(1, pings.clone());
            let mut app = app_in_the_ad(Some(Default::default()), &run);
            if started {
                play_5_s(&run);
            }
            app.end_play("Q");
            assert!(matches!(app.mode, Mode::Browse));
            assert_eq!(run.phase(), crate::youtube_ads::Phase::Content);
            run.finish();
            assert_eq!(*pings.0.lock().unwrap(), want);
        }
    }

    /// The segments of an ad do not arrive: the watch thread stops the engine, the player closes. The
    /// error shows, and the playlist does not go on; also when the end is told as `ended`.
    #[test]
    fn an_ad_without_segments_shows_the_error_and_ends_the_playlist() {
        for told in [None, Some("ended")] {
            let media = ui::tests::FakeMedia::default();
            let fails = media.fails.clone();
            let (mut app, run) = app_in_an_ad(Some(media));
            fails.lock().unwrap().net = Some("net".into());
            let a = playing(&mut app).ads.as_ref().unwrap();
            let (net, stop) = (fails.clone(), fails.clone());
            watch_ad_with(move || net.lock().unwrap().net.clone(), move || stop.lock().unwrap().stopped = true, a.failed.clone(), a.alive.clone());
            let via = enter_until_closed(&mut app);
            assert_eq!(via, "error");
            app.end_play(told.unwrap_or(via));
            assert_stopped_by_the_ad(&app, &run, crate::youtube_ads::AD_FAILED_MSG);
        }
    }

    /// The same with the errors of the real engine. Not on Windows: the engine has no decoder for
    /// clear video there and stops on that first.
    #[cfg(not(windows))]
    #[test]
    fn the_engine_of_an_ad_without_segments_ends_the_playlist() {
        let (mut app, run) = app_in_an_ad(None);
        let p = playing(&mut app);
        let a = p.ads.as_ref().unwrap();
        watch_ad(p.engine.stopper(), a.failed.clone(), a.alive.clone());
        assert_eq!(enter_until_closed(&mut app), "error");
        app.end_play("ended");
        assert_stopped_by_the_ad(&app, &run, crate::youtube_ads::AD_FAILED_MSG);
    }

    /// `Enter` after the error does not skip, and `next_stage` starts nothing: missing segments that
    /// the watch thread has not seen, a decode error, and an ad that cannot be played.
    #[test]
    fn no_stage_starts_after_an_ad_error_the_watch_has_not_seen() {
        use crate::{youtube_ads::AD_FAILED_MSG, youtube_play::ADS_MSG};
        for (net, error, msg) in [(true, "net", AD_FAILED_MSG), (false, "decode", AD_FAILED_MSG), (false, ADS_MSG, ADS_MSG)] {
            let media = ui::tests::FakeMedia::default();
            let fails = media.fails.clone();
            let (mut app, run) = app_in_an_ad(Some(media));
            let e = Some(error.to_string());
            *fails.lock().unwrap() = if net { ui::tests::Fails { net: e, ..Default::default() } } else { ui::tests::Fails { fatal: e, ..Default::default() } };
            for _ in 0..4 {
                assert_eq!(player_pass(&mut app, true), ui::PlayerState::Running, "{error}");
            }
            assert_eq!(run.phase(), crate::youtube_ads::Phase::Ad, "{error}");
            let p = playing(&mut app);
            assert!(!p.ads.as_ref().unwrap().failed.load(Ordering::SeqCst) && p.engine.stopper().net_error().is_none(), "only the player knows");
            app.next_stage(Instant::now());
            assert_stopped_by_the_ad(&app, &run, msg);
        }
    }

    /// An error seen only when the engine of the ad was finished: the next stage does not start.
    #[test]
    fn no_stage_starts_after_an_error_seen_at_the_finish() {
        let ads = ad_state(Some(ad_run()), Some((1, 1)), VecDeque::new());
        let msg = crate::youtube_ads::AD_FAILED_MSG;
        let work = stage_work(no_segments_stage(None, None), ads, Arc::new(OnceLock::from(msg)), Instant::now(), "test".into());
        assert_eq!(work(&AtomicBool::new(false)).err().as_deref(), Some(msg));
    }

    /// Y-ADS-MIDROLL-BROWSE. Not on Windows: the engine has no decoder for clear video there, so an
    /// ad stage stops on that.
    #[cfg(not(windows))]
    mod midroll {
        use super::*;
        use crate::youtube_ads::Phase;

        /// The break of the video, at 40 s.
        const AT: f64 = 40.0;

        /// A play with a break of 2 ads.
        struct Play {
            app: App,
            run: Arc<crate::youtube_ads::AdRun>,
            /// All of them once the play is over.
            pings: Arc<Pings>,
            /// The media of the stages that come: the 2 ads, then the video.
            media: VecDeque<ui::tests::FakeMedia>,
            /// The source of the video after the break was asked for.
            again: Arc<AtomicBool>,
            /// The number of ends of the play.
            ends: Arc<std::sync::atomic::AtomicU32>,
        }

        /// The video at 0 s; it is at its break on the 3rd pass. `pre`: a pre-roll ad plays, the video is next.
        fn play(pre: bool) -> Play {
            let (mut app, _) = app_in_an_ad(Some(Default::default()));
            app.end_play("Esc");
            app.model.nav.yt.as_mut().unwrap().set_position(7.0);
            let pings: Arc<Pings> = Arc::default();
            let run = ad_run_of(2, pings.clone());
            let media: VecDeque<ui::tests::FakeMedia> = (0..3).map(|_| Default::default()).collect();
            let stage = |ad, i: usize| no_segments_stage(ad, Some(Arc::downgrade(&media[i].alive)));
            let again: Arc<AtomicBool> = Arc::default();
            let mut last = stage(None, 2);
            let (source, a) = (last.source, again.clone());
            last.source = Box::new(move || {
                a.store(true, Ordering::SeqCst);
                source()
            });
            last.start_us = Some((AT * 1e6) as i64);
            last.at_break = Some(AtBreak::default());
            let b = Break { run: run.clone(), stages: VecDeque::from([stage(Some((1, 2)), 0), stage(Some((2, 2)), 1), last]), resume_s: AT };

            let first = ui::tests::FakeMedia::default();
            let at_break = AtBreak::default();
            let mut video = no_segments_stage(None, Some(Arc::downgrade(&first.alive)));
            let (at, b, n) = (at_break.clone(), Mutex::new(Some(b)), AtomicU8::new(0));
            video.link = playreport::Link::observer(Arc::new(move |_| {
                if n.fetch_add(1, Ordering::SeqCst) == 2 {
                    at.set(b.lock().unwrap().take().unwrap());
                }
            }));
            let mut ads = ad_state(None, None, VecDeque::new());
            let ends: Arc<std::sync::atomic::AtomicU32> = Arc::default();
            let (e, r) = (ends.clone(), run.clone());
            ads._end = PlayEnd::new(move || {
                r.finish();
                e.fetch_add(1, Ordering::SeqCst);
            });
            let mut media = media;
            if pre {
                video.at_break = Some(at_break);
                (ads.run, ads.cur, ads.rest) = (Some(ad_run()), Some((1, 1)), VecDeque::from([video]));
                let m = ui::tests::FakeMedia::default();
                media.push_front(first);
                play_stage(&mut app, no_segments_stage(Some((1, 1)), Some(Arc::downgrade(&m.alive))), Some(m), ads);
            } else {
                ads.at_break = Some(at_break);
                play_stage(&mut app, video, Some(first), ads);
            }
            Play { app, run, pings, media, again, ends }
        }

        impl Play {
            fn cur(&mut self) -> Option<(usize, usize)> {
                playing(&mut self.app).ads.as_ref().unwrap().cur
            }

            fn position(&self) -> f64 {
                self.app.model.nav.yt.as_ref().unwrap().watch.as_ref().unwrap().pos
            }

            /// The stage that plays is over: the next one starts. Its player shows the next media.
            fn next(&mut self) {
                self.app.next_stage(Instant::now());
                assert!(self.app.model.notice.is_none());
                self.started();
            }

            fn started(&mut self) {
                let Mode::Starting(s) = &mut self.app.mode else { panic!("nothing starts") };
                let end = Instant::now() + Duration::from_secs(30);
                let st = loop {
                    if let Some(r) = s.poll() {
                        break r.unwrap_or_else(|e| panic!("{e}"));
                    }
                    assert!(Instant::now() < end, "the stage does not start");
                    std::thread::sleep(Duration::from_millis(5));
                };
                let req = s.req.clone();
                drop(st.view);
                let mut ads = st.ads.unwrap();
                let mut player = ui::Player::over(Box::new(self.media.pop_front().unwrap()), st.cfg, self.app.ctx.clone());
                ads.set_player(&mut player);
                player.set_report(st.report.clone());
                self.app.mode = Mode::Playing(Box::new(Playing { player, engine: st.engine, req, report: st.report, license: st.license, audio_langs: st.audio_langs, ads: Some(ads) }));
            }

            /// Passes of the video until it is at its break.
            fn play_to_break(&mut self) {
                assert_eq!(self.cur(), None);
                let states: Vec<_> = (0..3).map(|_| player_pass(&mut self.app, false)).collect();
                assert_eq!(states, [ui::PlayerState::Running, ui::PlayerState::Running, ui::PlayerState::NextStage]);
            }
        }

        /// The order with and without a pre-roll ad: the video to its break, ad 1, ad 2, the video.
        /// The break is no error and no end: no notice, no page, no position. The choices of the user stay.
        #[test]
        fn the_video_goes_on_after_the_ads_of_its_break() {
            for pre in [false, true] {
                let mut p = play(pre);
                if pre {
                    assert_eq!(p.cur(), Some((1, 1)));
                    p.next();
                }
                let player = &mut playing(&mut p.app).player;
                player.quality_pick = Some(136);
                player.view.set_speed(1.5);
                p.play_to_break();
                for n in 1..=2 {
                    p.next();
                    assert_eq!((p.cur(), p.run.phase()), (Some((n, 2)), Phase::Ad));
                    assert_eq!(playing(&mut p.app).player.view.speed(), 1.0, "an ad plays at 1x");
                    assert!(!p.again.load(Ordering::SeqCst), "the ads play first");
                }
                p.next();
                assert_eq!(p.cur(), None);
                assert!(p.again.load(Ordering::SeqCst));
                let player = &playing(&mut p.app).player;
                assert_eq!((player.quality_pick, player.view.speed()), (Some(136), 1.5));
                assert_eq!((p.position(), p.ends.load(Ordering::SeqCst)), (7.0, 0), "the play is not over");
                // Left before the video is back at its place: that place.
                p.app.end_play("Q");
                assert_eq!((p.position(), p.ends.load(Ordering::SeqCst)), (AT, 1));
            }
        }

        /// A video of 120 s that notes where its jobs start and gives no fragment.
        #[derive(Default)]
        struct Far {
            begins: Mutex<Vec<Option<i64>>>,
            closed: AtomicBool,
        }
        impl nfsource::SegmentProvider for Far {
            fn service(&self) -> &'static str {
                "test"
            }
            fn load(&self) -> Result<(Vec<u8>, crate::seek_index::SegIndex)> {
                let (init, _) = NoSegments { player: None }.load()?;
                let fragments = (0..60).map(|i| crate::seek_index::Fragment { start: i * 2, dur: 2, offset: 0, size: 1 }).collect();
                Ok((init, crate::seek_index::SegIndex { timescale: 1, fragments }))
            }
            fn begin(&self, target_us: Option<i64>) {
                self.begins.lock().unwrap().push(target_us);
            }
            fn position(&self, _: i64) {}
            fn segment(&self, _: usize) -> Result<Option<Arc<[u8]>>> {
                let job = self.begins.lock().unwrap().len();
                while !self.closed.load(Ordering::SeqCst) && self.begins.lock().unwrap().len() == job {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Ok(None)
            }
            fn close(&self) {
                self.closed.store(true, Ordering::SeqCst);
            }
        }

        fn far() -> (Arc<Far>, nfsource::Track) {
            let f: Arc<Far> = Arc::default();
            (f.clone(), nfsource::Track { url: nfsource::register_provider(f), sidx: None })
        }

        /// The watch page of the video has the timestamp 01:00. Gives its item.
        fn one_minute(app: &mut App) -> crate::browse_youtube_watch::Item {
            let w = app.model.nav.yt.as_mut().unwrap().watch.as_mut().unwrap();
            w.card.length_secs = 100;
            w.meta.description = crate::youtube_catalog::text_parts("甲 01:00");
            crate::browse_youtube_watch::Item::Time(1)
        }

        fn press(app: &mut App, it: crate::browse_youtube_watch::Item) {
            let w = app.model.nav.yt.as_mut().unwrap().watch.as_mut().unwrap();
            w.activate(it);
            assert!(w.wants_play(), "pressed");
            app.yt_poll(Instant::now());
        }

        /// REQ-YT-068 (e), REQ-YT-083 (8): a timestamp over the break, with the real gate. `ad_break`
        /// is asked for once, the ads play, then the video goes on at the timestamp, not at the break.
        #[test]
        fn a_timestamp_over_the_break_plays_its_ads_and_goes_on_there() {
            use crate::youtube_ads::{AdBreak, BreakVerdict, MidrollGate};
            let (mut app, _) = app_in_an_ad(Some(Default::default()));
            app.end_play("Esc");
            let asked: Arc<Mutex<Vec<i64>>> = Arc::default();
            let a = asked.clone();
            let at_ms = (AT * 1e3) as i64;
            let gate = Arc::new(MidrollGate::new(&[AdBreak { index: 1, pos_ms: at_ms, token: "T".into() }], Box::new(move |b, _| {
                a.lock().unwrap().push(b.pos_ms);
                BreakVerdict::Ads(Vec::new())
            })));
            gate.set_receiver(Box::new(|_, _| true));
            // The track of the video, with a clock in place of its engine.
            let url = gate.wrap(&far().1).unwrap().url;
            let track = nfsource::provider_of(&url).unwrap();
            let clock = Arc::new(std::sync::atomic::AtomicI64::new(nfsource::CLOCK_UNSET));
            track.load().unwrap();
            track.set_clock(clock.clone());
            track.begin(None);

            let run = ad_run_of(2, Arc::new(NoHttp));
            let media: VecDeque<ui::tests::FakeMedia> = (0..3).map(|_| Default::default()).collect();
            let alive: Vec<_> = media.iter().map(|m| Arc::downgrade(&m.alive)).collect();
            let again: Arc<AtomicBool> = Arc::default();
            let (resumed, resumed_track) = far();
            let (first, at_break) = (ui::tests::FakeMedia::default(), AtBreak::default());
            let mut video = no_segments_stage(None, Some(Arc::downgrade(&first.alive)));
            let (at, g, r, ag, seeks) = (at_break.clone(), gate.clone(), run.clone(), again.clone(), AtomicU8::new(0));
            video.link = playreport::Link::observer(Arc::new(move |s| {
                let Some(us) = s.position_s.filter(|_| !at.is_over()).map(|p| (p * 1e6) as i64) else { return };
                if seeks.swap(s.seeks as u8, Ordering::SeqCst) != s.seeks as u8 {
                    track.begin(Some(us));
                }
                clock.store(us, Ordering::SeqCst);
                let Some((pos_ms, resume_us)) = g.reached(s.paused) else { return };
                // As `youtube_open` does it.
                let mut last = no_segments_stage(None, None);
                last.start_us = Some(resume_us);
                last.at_break = Some(AtBreak::default());
                let (g, ag, t, source) = (g.clone(), ag.clone(), resumed_track.clone(), last.source);
                last.source = Box::new(move || {
                    ag.store(true, Ordering::SeqCst);
                    g.played(pos_ms);
                    source().map(|s| nfsource::Source { video: t.clone(), audio: vec![nfsource::AudioSource { track: far().1, lang: "und".into(), name: "audio".into() }], ..s })
                });
                let ad = |n: usize| no_segments_stage(Some((n, 2)), Some(alive[n - 1].clone()));
                at.set(Break { run: r.clone(), stages: VecDeque::from([ad(1), ad(2), last]), resume_s: resume_us as f64 / 1e6 });
            }));
            let mut ads = ad_state(None, None, VecDeque::new());
            ads.at_break = Some(at_break);
            play_stage(&mut app, video, Some(first), ads);
            let mut p = Play { app, run, pings: Arc::default(), media, again, ends: Arc::default() };

            for _ in 0..3 {
                assert_eq!(player_pass(&mut p.app, false), ui::PlayerState::Running);
            }
            assert!(asked.lock().unwrap().is_empty(), "far from the break");
            let it = one_minute(&mut p.app);
            press(&mut p.app, it);
            assert!(p.app.flow.yt_start.is_none(), "no new play");
            assert_eq!(playing(&mut p.app).player.view.position(), Some(60.0));
            // The position after the seek goes to the gate, which asks.
            assert_eq!(player_pass(&mut p.app, false), ui::PlayerState::Running);
            let end = Instant::now() + Duration::from_secs(30);
            while asked.lock().unwrap().is_empty() {
                assert!(Instant::now() < end, "the break is not asked for");
                std::thread::sleep(Duration::from_millis(5));
            }
            std::thread::sleep(Duration::from_millis(20));
            while player_pass(&mut p.app, false) == ui::PlayerState::Running {
                assert!(Instant::now() < end, "the video does not stop for the ads");
                std::thread::sleep(Duration::from_millis(5));
            }
            for n in 1..=2 {
                p.next();
                assert_eq!((p.cur(), p.run.phase()), (Some((n, 2)), Phase::Ad));
                assert!(!p.again.load(Ordering::SeqCst), "the ads play first");
            }
            p.next();
            assert_eq!(p.cur(), None);
            assert!(p.again.load(Ordering::SeqCst));
            // Where the engine of the video starts to load.
            let from = loop {
                if let Some(us) = resumed.begins.lock().unwrap().iter().flatten().last() {
                    break *us;
                }
                assert!(Instant::now() < end, "the video does not go on");
                std::thread::sleep(Duration::from_millis(5));
            };
            assert!((60_000_000..61_000_000).contains(&from), "{from}");
            assert_eq!(*asked.lock().unwrap(), [at_ms]);
            p.app.end_play("Q");
            assert!((60.0..61.0).contains(&p.position()), "{}", p.position());
            nfsource::close_provider(&url);
        }

        /// REQ-YT-070, REQ-YT-081: a timestamp does nothing while the first ad of the break loads, the
        /// second one, or the video after them.
        #[test]
        fn a_timestamp_does_nothing_while_the_break_loads() {
            let mut p = play(false);
            let it = one_minute(&mut p.app);
            p.app.yt_poll(Instant::now());
            p.play_to_break();
            assert!(p.app.flow.yt_ad.is_none(), "the video played until now");
            for next in [Some((1, 2)), Some((2, 2)), None] {
                p.app.next_stage(Instant::now());
                assert!(matches!(p.app.mode, Mode::Starting(_)));
                // A press that came before the page knew of the ads.
                p.app.model.nav.yt.as_mut().unwrap().watch.as_mut().unwrap().set_ad(false);
                press(&mut p.app, it);
                assert!(matches!(p.app.mode, Mode::Starting(_)));
                assert_eq!(p.app.flow.yt_ad, Some(TitleKey::new(ServiceId::YouTube, "vid-090")));
                assert!(p.app.flow.yt_start.is_none() && p.app.flow.yt_resume == Some(AT), "the same start goes on");
                assert!(!p.app.model.nav.yt.as_ref().unwrap().watch.as_ref().unwrap().wants_play());
                assert_eq!((p.position(), p.ends.load(Ordering::SeqCst)), (7.0, 0));
                p.started();
                assert_eq!(p.cur(), next);
                p.app.yt_poll(Instant::now());
            }
            assert!(p.app.flow.yt_ad.is_none(), "the ads are over");
            p.app.end_play("Q");
        }

        /// REQ-YT-081: after a skip in ad 1 the video is next.
        #[test]
        fn a_skip_in_the_break_goes_to_the_video() {
            let mut p = play(false);
            p.play_to_break();
            p.next();
            play_5_s(&p.run);
            assert!(p.run.skip());
            p.media.pop_front();
            p.next();
            assert_eq!(p.cur(), None);
            assert!(p.again.load(Ordering::SeqCst));
            p.app.end_play("Q");
        }

        /// A skip while the ad is paused starts the video paused, a skip while it plays does not: an ad
        /// before the video and one of a break.
        #[test]
        fn a_skip_keeps_the_pause() {
            for (pre, paused) in [(true, true), (true, false), (false, true), (false, false)] {
                let mut p = play(pre);
                if !pre {
                    p.play_to_break();
                    p.next();
                    play_5_s(&p.run);
                    p.media.pop_front();
                }
                playing(&mut p.app).player.view.pause(paused);
                assert_eq!(player_pass(&mut p.app, true), ui::PlayerState::NextStage);
                p.next();
                assert_eq!(p.cur(), None);
                assert_eq!(playing(&mut p.app).player.view.is_paused(), paused, "pre={pre}");
                p.app.end_play("Q");
            }
        }

        /// Decision 242: a break at 30 s whose answer is a stop comes when the engine has all fragments.
        /// The video stops there with `MIDROLL_MSG`: no ad, no video after it, no next video of the
        /// playlist. As `youtube_open` does it: `Midrolls::due` gives no ads, `resume` the error.
        #[test]
        fn an_added_break_that_stops_ends_the_play_at_its_position() {
            use crate::youtube_ads::MIDROLL_MSG;
            let (gate, clock, url) = crate::youtube_ads::tests::late_stop();
            let mut app = app_in_an_ad(Some(Default::default())).0;
            app.end_play("Esc");
            let media = ui::tests::FakeMedia::default();
            let at_break = AtBreak::default();
            let mut video = no_segments_stage(None, Some(Arc::downgrade(&media.alive)));
            let (at, seen) = (at_break.clone(), Arc::new(Mutex::new(0.0)));
            let last = seen.clone();
            video.link = playreport::Link::observer(Arc::new(move |s| {
                let Some(pos) = s.position_s.filter(|_| !at.is_over()) else { return };
                *last.lock().unwrap() = pos;
                clock.store((pos * 1e6) as i64, Ordering::SeqCst);
                if let Some((pos_ms, resume_us)) = gate.reached(s.paused) {
                    assert!(gate.stops_at(pos_ms));
                    let mut stage = no_segments_stage(None, None);
                    stage.source = Box::new(|| Err(crate::youtube_play::Error::Midroll.to_string()));
                    at.set(Break { run: ad_run_of(0, Arc::new(NoHttp)), stages: VecDeque::from([stage]), resume_s: resume_us as f64 / 1e6 });
                }
            }));
            let mut ads = ad_state(None, None, VecDeque::new());
            ads.at_break = Some(at_break);
            play_stage(&mut app, video, Some(media), ads);
            playing(&mut app).player.view.seek(28.0);
            let mut passes = 0;
            while player_pass(&mut app, false) == ui::PlayerState::Running {
                passes += 1;
                assert!(passes < 100, "the video plays past the break");
            }
            // A pass of `FakeMedia` is 0.1 s.
            let pos = *seen.lock().unwrap();
            assert!((30.0..30.11).contains(&pos), "{pos}");
            let player = &playing(&mut app).player;
            assert!(player.view.is_paused() && player.stage_done);
            app.next_stage(Instant::now());
            poll_until_ended(&mut app);
            assert!(matches!(app.mode, Mode::Browse), "nothing plays");
            assert_eq!(app.pop.failed, Some(format!("無法播放：{MIDROLL_MSG}")), "in the player window");
            assert_eq!(app.model.nav.yt.as_ref().unwrap().watch.as_ref().unwrap().card.video_id, "vid-090", "the page of the same video");
            nfsource::close_provider(&url);
        }

        /// Left in an ad of the break, or while one loads: back on the page with no message, and the
        /// video goes on later at its break. Only an ad that has started sends `closePings`.
        #[test]
        fn left_in_the_break_keeps_the_place_of_the_break() {
            // The ads that play before, is the next one loading, and the reports.
            for (played, loading, want) in [
                (0, true, &[][..]),
                (1, true, &["start-1", "complete-1"][..]),
                (1, false, &["start-1", "close-1"][..]),
                (2, false, &["start-1", "complete-1", "start-2", "close-2"][..]),
            ] {
                let mut p = play(false);
                p.play_to_break();
                for _ in 0..played {
                    p.next();
                    play_5_s(&p.run);
                }
                if loading {
                    p.app.next_stage(Instant::now());
                    p.app.cancel_start("Esc", Instant::now());
                    p.media.clear();
                    p.app.join_pending();
                } else {
                    p.app.end_play("Q");
                }
                assert!(matches!(p.app.mode, Mode::Browse) && p.app.model.notice.is_none());
                assert_eq!((p.position(), p.ends.load(Ordering::SeqCst)), (AT, 1), "{want:?}");
                assert!(!p.again.load(Ordering::SeqCst));
                assert_eq!(*p.pings.0.lock().unwrap(), want);
            }
        }

        /// REQ-YT-084: an ad of the break fails: the play stops with the message, the video does not go on.
        #[test]
        fn a_failed_ad_of_the_break_ends_the_play() {
            use crate::{youtube_ads::AD_FAILED_MSG, youtube_play::ADS_MSG};
            for (error, msg) in [("decode", AD_FAILED_MSG), (ADS_MSG, ADS_MSG)] {
                let mut p = play(false);
                let fails = p.media[0].fails.clone();
                p.play_to_break();
                p.next();
                fails.lock().unwrap().fatal = Some(error.into());
                p.app.next_stage(Instant::now());
                assert_stopped_by_the_ad(&p.app, &p.run, msg);
                assert!(!p.again.load(Ordering::SeqCst));
                assert_eq!(p.ends.load(Ordering::SeqCst), 1);
            }
        }
    }

    /// The play button calls the opener of YouTube once, with the video id; no `NOT_WIRED`.
    #[test]
    fn youtube_play_button_calls_the_opener_once() {
        let mut app = yt_app();
        let seen: Arc<Mutex<Vec<TitleKey>>> = Arc::default();
        let s = seen.clone();
        app.flow.yt_opener = Some(Arc::new(move |k: &TitleKey| {
            s.lock().unwrap().push(k.clone());
            Err(anyhow!("test opener"))
        }));
        yt_press(&mut app, crate::browse_youtube_watch::Item::Player);
        assert!(matches!(app.mode, Mode::Starting(_)), "started");
        poll_until_ended(&mut app);
        assert_eq!(*seen.lock().unwrap(), vec![TitleKey::new(ServiceId::YouTube, "vid-001")]);
        assert_eq!(app.pop.failed.as_deref(), Some("無法播放：test opener"));
        assert!(app.model.notice.is_none());
    }

    /// REQ-PLAY-078: `/` opens the YouTube search from the top bar too, as on the home.
    #[test]
    fn youtube_slash_from_the_top_bar() {
        let mut app = yt_app();
        app.model.nav.yt.as_mut().unwrap().leave();
        app.model.home.head.focus = Some(Focus::Nav(Nav::YouTube));
        app.ctx.input_mut(|i| i.events.push(Event::Key { key: Key::Slash, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }));
        app.yt_input(Instant::now());
        assert!(app.model.nav.yt.as_ref().unwrap().editing);
        assert!(app.model.home.head.focus.is_none());
    }

    /// REQ-PLAY-079: a page key takes the focus from the top bar; while the search field is in
    /// use the keys stay for the field.
    #[test]
    fn youtube_page_keys_bar_and_field() {
        let mut app = yt_app();
        let push = |app: &mut App, k: Key| app.ctx.input_mut(|i| i.events.push(plain(k)));
        app.model.home.head.focus = Some(Focus::Nav(Nav::YouTube));
        app.ctx.input_mut(|i| i.events.push(Event::Key { key: Key::PageDown, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::SHIFT }));
        app.yt_input(Instant::now());
        assert!(app.model.home.head.focus.is_some(), "Shift: nothing");
        push(&mut app, Key::PageDown);
        app.yt_input(Instant::now());
        assert!(app.model.home.head.focus.is_none());
        app.model.nav.yt.as_mut().unwrap().open_search();
        for (k, _) in PageKey::KEYS {
            push(&mut app, k);
            app.yt_input(Instant::now());
            assert!(app.ctx.input(|i| i.key_pressed(k)), "{k:?}: left for the text field");
        }
    }

    #[test]
    fn video_step_ways() {
        assert_eq!((video_step(NEXT_VIDEO), video_step(PREV_VIDEO)), (Some(true), Some(false)));
        for v in ["ended", "Q", "next"] {
            assert_eq!(video_step(v), None);
        }
    }

    /// REQ-YT-140: the browse window has its own screen while YouTube plays in the player window.
    /// Netflix has the player one.
    #[test]
    fn youtube_play_keeps_the_browse_window_screen() {
        use crate::window_state::Which;
        let mut app = yt_app();
        let key = TitleKey::new(ServiceId::YouTube, "vid-001");
        app.mode = Mode::Waiting(PlayReq { id: key.clone(), title: key, trailer: false });
        assert!(app.popup() && app.browsing() && !app.starting_screen());
        assert_eq!(app.window_screen(), Which::Browse);
        app.mode = Mode::Waiting(play_req("1", "1"));
        assert!(!app.popup() && !app.browsing() && app.starting_screen());
        assert_eq!(app.window_screen(), Which::Player);
    }

    /// Y-POPUP-PLAY: the browse window and the player window as eframe runs them, with an immediate
    /// viewport renderer of the test.
    mod popup {
        use super::*;
        use crate::app_window::{WinButton, button_rect};
        use crate::browse_youtube_watch::Item;
        use egui::{ViewportCommand as C, ViewportEvent, ViewportId, ViewportInfo};
        use std::cell::RefCell;
        use std::rc::Rc;

        const BROWSE: Vec2 = Vec2::new(1280.0, 800.0);
        const SCREEN: Vec2 = Vec2::new(1920.0, 1080.0);

        /// A window of the test.
        #[derive(Clone, Default)]
        struct Sim {
            size: Vec2,
            fullscreen: bool,
            maximized: bool,
            events: Vec<Event>,
            asked: Vec<ViewportEvent>,
            /// Passes of its ui.
            passes: u32,
            builder: Option<egui::ViewportBuilder>,
            focused: u32,
            closed: bool,
        }

        impl Sim {
            fn raw(&mut self, id: ViewportId, time: f64) -> egui::RawInput {
                let size = if self.fullscreen { SCREEN } else { self.size };
                let info = ViewportInfo { fullscreen: Some(self.fullscreen), maximized: Some(self.maximized), events: std::mem::take(&mut self.asked), ..Default::default() };
                self.passes += 1;
                egui::RawInput { viewport_id: id, viewports: [(id, info)].into_iter().collect(), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(time), events: std::mem::take(&mut self.events), ..Default::default() }
            }

            fn take(&mut self, commands: &[C]) {
                for c in commands {
                    match c {
                        C::Fullscreen(on) => self.fullscreen = *on,
                        C::Maximized(on) => self.maximized = *on,
                        C::InnerSize(s) => self.size = *s,
                        C::Focus => self.focused += 1,
                        C::Close => self.closed = true,
                        _ => {}
                    }
                }
            }
        }

        struct Two {
            app: App,
            browse: Sim,
            /// None: not open.
            player: Rc<RefCell<Option<Sim>>>,
            /// The windows opened, or tried while `broken`.
            opened: Rc<RefCell<u32>>,
            clock: Rc<RefCell<f64>>,
            /// The opener waits while it is set, then fails.
            hold: Arc<AtomicBool>,
            /// The window system makes no player window: its ui does not run.
            broken: Rc<std::cell::Cell<bool>>,
        }

        impl Two {
            /// The YouTube home.
            fn new() -> Two {
                let mut app = yt_app();
                app.model.nav.youtube_on = true;
                app.chrome.set_decorated(false);
                let hold = Arc::new(AtomicBool::new(true));
                let h = hold.clone();
                app.flow.yt_opener = Some(Arc::new(move |_: &TitleKey| {
                    while h.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    Err(anyhow!("test opener"))
                }));
                let y = app.model.nav.yt.as_mut().unwrap();
                y.watch = None;
                y.enter();
                y.poll();
                let mut t = Two::of(app);
                t.hold = hold;
                t
            }

            fn of(app: App) -> Two {
                POPUP_LOG.with_borrow_mut(Vec::clear);
                let player: Rc<RefCell<Option<Sim>>> = Default::default();
                let opened: Rc<RefCell<u32>> = Default::default();
                let clock: Rc<RefCell<f64>> = Default::default();
                let broken: Rc<std::cell::Cell<bool>> = Default::default();
                let (p, o, c, b) = (player.clone(), opened.clone(), clock.clone(), broken.clone());
                app.ctx.set_embed_viewports(false);
                egui::Context::set_immediate_viewport_renderer(move |ctx, mut v| {
                    if b.get() {
                        *o.borrow_mut() += 1;
                        return;
                    }
                    let raw = {
                        let mut p = p.borrow_mut();
                        let w = p.get_or_insert_with(|| {
                            *o.borrow_mut() += 1;
                            Sim { size: v.builder.inner_size.unwrap(), fullscreen: v.builder.fullscreen.unwrap(), maximized: v.builder.maximized.unwrap_or(false), ..Default::default() }
                        });
                        assert!(w.builder.as_ref().is_none_or(|b| *b == v.builder), "a change goes to the window");
                        w.builder = Some(v.builder.clone());
                        w.raw(v.ids.this, *c.borrow())
                    };
                    let mut out = ctx.run_ui(raw, |ui| (v.viewport_ui_cb)(ui));
                    out.textures_delta.clear();
                });
                let mut t = Two { app, browse: Sim { size: BROWSE, ..Default::default() }, player, opened, clock, hold: Arc::default(), broken };
                t.frame();
                t
            }

            fn frame(&mut self) {
                *self.clock.borrow_mut() += 0.05;
                let mut raw = self.browse.raw(ViewportId::ROOT, *self.clock.borrow());
                let ctx = self.app.ctx.clone();
                eframe::App::raw_input_hook(&mut self.app, &ctx, &mut raw);
                let mut frame = eframe::Frame::_new_kittest();
                let mut out = ctx.run_ui(raw, |ui| eframe::App::ui(&mut self.app, ui, &mut frame));
                out.textures_delta.clear();
                self.browse.take(&out.viewport_output[&ViewportId::ROOT].commands);
                let mut p = self.player.borrow_mut();
                match out.viewport_output.get(&player_id()) {
                    Some(_) if self.broken.get() => {}
                    Some(v) => p.as_mut().unwrap().take(&v.commands),
                    None => *p = None,
                }
            }

            fn frames(&mut self, n: usize) {
                (0..n).for_each(|_| self.frame());
            }

            fn open(&self) -> bool {
                assert_eq!(self.app.pop.window.is_some(), self.player.borrow().is_some());
                self.player.borrow().is_some()
            }

            fn player(&self) -> std::cell::RefMut<'_, Sim> {
                std::cell::RefMut::map(self.player.borrow_mut(), |p| p.as_mut().expect("the player window is open"))
            }

            fn key(&mut self, k: Key) {
                self.player().events = vec![plain(k)];
                self.frames(2);
            }

            fn browse_key(&mut self, k: Key) {
                self.browse.events = vec![plain(k)];
                self.frames(2);
            }

            fn click(&mut self, pos: Pos2) {
                for g in click_events(pos, egui::PointerButton::Primary) {
                    self.player().events = g;
                    self.frame();
                }
                self.frame();
            }

            /// The start of the play that was asked for has opened `media`.
            fn started(&mut self, media: ui::tests::FakeMedia) {
                let (Mode::Starting(Starter { req, .. }) | Mode::Waiting(req)) = &self.app.mode else { panic!("nothing starts") };
                let req = req.clone();
                self.hold.store(false, Ordering::SeqCst);
                self.app.cancel_pending_start();
                self.hold.store(true, Ordering::SeqCst);
                let stage = no_segments_stage(None, Some(Arc::downgrade(&media.alive)));
                play_stage(&mut self.app, stage, Some(media), ad_state(None, None, VecDeque::new()));
                let p = playing(&mut self.app);
                p.req = req;
                p.player.set_windowed();
                self.frame();
            }

            /// Card `i` of the page shown plays: its watch page, then the play button.
            fn play(&mut self, i: usize) -> std::sync::Weak<()> {
                let y = self.app.model.nav.yt.as_mut().unwrap();
                y.activate(i);
                y.poll();
                self.play_shown()
            }

            fn play_shown(&mut self) -> std::sync::Weak<()> {
                self.app.model.nav.yt.as_mut().unwrap().watch.as_mut().unwrap().play_now();
                self.frame();
                self.frame();
                let media = ui::tests::FakeMedia::default();
                let alive = Arc::downgrade(&media.alive);
                self.started(media);
                alive
            }

            fn id(&mut self) -> String {
                playing(&mut self.app).req.id.id.clone()
            }

            fn pos(&mut self) -> f64 {
                playing(&mut self.app).player.view.position().unwrap()
            }

            fn plays(&self) -> bool {
                matches!(self.app.mode, Mode::Playing(_))
            }

            fn yt(&mut self) -> &mut crate::browse_youtube::Yt {
                self.app.model.nav.yt.as_mut().unwrap()
            }

            fn log(&self) -> Vec<String> {
                POPUP_LOG.with_borrow(Clone::clone)
            }
        }

        impl Drop for Two {
            fn drop(&mut self) {
                self.hold.store(false, Ordering::SeqCst);
            }
        }

        /// REQ-YT-140 (1) to (4): the player window opens with the loading screen, in the default size
        /// and not in fullscreen. The browse window stays in fullscreen, on its page, at its place.
        #[test]
        fn a_play_opens_a_second_window() {
            let mut t = Two::new();
            assert!(!t.open());
            t.browse.fullscreen = true;
            t.browse_key(Key::ArrowDown);
            t.yt().activate(0);
            t.yt().poll();
            let before = (t.yt().cur.clone(), t.yt().zone, t.yt().watch.as_ref().unwrap().card.video_id.clone(), t.yt().watch.as_ref().unwrap().focus);
            t.yt().watch.as_mut().unwrap().play_now();
            t.app.start_test_play();
            t.frame();
            assert!(t.open() && t.app.popup() && !t.plays(), "the loading screen");
            t.started(Default::default());
            t.frames(3);
            assert!(t.open() && t.plays());
            assert_eq!(*t.opened.borrow(), 1);
            assert!(t.browse.fullscreen && !t.player().fullscreen && !t.player().maximized);
            assert_eq!(t.player().size, egui::Vec2::from(crate::theme::window_size()));
            let after = (t.yt().cur.clone(), t.yt().zone, t.yt().watch.as_ref().unwrap().card.video_id.clone(), t.yt().watch.as_ref().unwrap().focus);
            assert_eq!(after, before);
            assert_eq!(t.log(), ["open service=youtube"]);
        }

        /// REQ-YT-140 (5): Netflix plays in the browse window.
        #[test]
        fn netflix_opens_no_window() {
            let (mut app, tx) = start_app();
            app.start_play(play_req("1", "1"), Instant::now());
            let mut t = Two::of(app);
            assert!(!t.open());
            drop(tx);
            t.app.cancel_pending_start();
            play_stage(&mut t.app, no_segments_stage(None, None), Some(Default::default()), ad_state(None, None, VecDeque::new()));
            playing(&mut t.app).req = play_req("1", "1");
            t.frames(3);
            assert!(!t.open() && t.plays() && t.pos() > 0.2);
            assert!(t.log().is_empty());
            t.app.end_play("Esc");
        }

        /// REQ-YT-141 (2), (3), (5): the size and the maximized state for the next time, and
        /// fullscreen is not remembered.
        #[test]
        fn the_window_opens_as_it_was() {
            use crate::window_state::{Screen, Source, Startup, State, Tracker, WindowState};
            let dir = std::env::temp_dir().join(format!("omniplay-popup-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let mut t = Two::new();
            let start = Startup { state: WindowState { browse: Screen { w: BROWSE.x as u32, h: BROWSE.y as u32, ..Default::default() }, player: None }, source: Source::Default, off: false };
            t.app.winstate = Some(Tracker::new(&start, dir.join("settings.json")));
            t.play(0);
            let entry = |t: &Two| t.app.winstate.as_ref().unwrap().state().player.map(|e| (e.state, e.w, e.h));
            t.key(Key::F);
            t.key(Key::Q);
            assert_eq!(entry(&t), None);
            t.play_shown();
            t.player().size = Vec2::new(900.0, 600.0);
            t.frames(2);
            t.key(Key::Q);
            assert_eq!(entry(&t), Some((State::Normal, 900, 600)));
            t.play_shown();
            assert_eq!(t.player().size, Vec2::new(900.0, 600.0));
            t.player().maximized = true;
            t.frames(2);
            t.key(Key::Q);
            t.play_shown();
            assert!(t.player().maximized && !t.player().fullscreen);
            t.key(Key::Q);
            assert_eq!((t.browse.size, t.browse.maximized), (BROWSE, false));
            let _ = std::fs::remove_dir_all(&dir);
        }

        /// REQ-YT-141 (4), 142 (1), (2): `F`, then `Esc`: only fullscreen ends. `Esc` in the window
        /// does nothing.
        #[test]
        fn esc_leaves_fullscreen_only() {
            let mut t = Two::new();
            t.play(0);
            let size = t.player().size;
            t.key(Key::F);
            assert!(t.player().fullscreen && !t.browse.fullscreen);
            t.key(Key::F);
            assert!(!t.player().fullscreen);
            t.key(Key::F);
            t.key(Key::Escape);
            assert!(!t.player().fullscreen && t.player().size == size);
            for _ in 0..3 {
                let pos = t.pos();
                t.key(Key::Escape);
                assert!(t.open() && t.pos() > pos);
            }
        }

        /// REQ-YT-142 (4): each way closes the player window only, in the window and in fullscreen.
        #[test]
        fn close_ways() {
            for full in [false, true] {
                for via in ["x", "wm", "wm-key", "q", "backspace"] {
                    if full && via == "x" {
                        continue; // no buttons in fullscreen
                    }
                    let mut t = Two::new();
                    let alive = t.play(0);
                    if full {
                        t.key(Key::F);
                    }
                    match via {
                        "x" => {
                            let w = t.player().size.x;
                            let bar = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, TOP_BAR));
                            let at = button_rect(bar, home::bar_pad(w), WinButton::Close).center();
                            t.click(at);
                        }
                        "wm" => t.player().asked.push(ViewportEvent::Close),
                        "wm-key" => t.player().events.push(Event::Key { key: Key::F4, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::ALT }),
                        "q" => t.key(Key::Q),
                        _ => t.key(Key::Backspace),
                    }
                    t.frames(2);
                    assert!(!t.open() && alive.upgrade().is_none(), "{via} {full}");
                    assert!(!t.browse.closed && !t.browse.fullscreen && t.browse.focused == 1);
                    assert!(matches!(t.app.mode, Mode::Browse) && t.app.yt_front());
                    assert_eq!(t.log(), ["open service=youtube".to_string(), format!("close via={}", via.trim_end_matches("-key"))]);
                }
            }
        }

        /// REQ-YT-142 (f), (6): the error screen of a start and the loading screen close with `Esc`,
        /// `Q` and `Backspace`, the error screen with its button too. `Q` on the end screen.
        #[test]
        fn error_loading_and_end_screens_close_the_window_only() {
            for (k, via) in [(Some(Key::Escape), "esc"), (Some(Key::Q), "q"), (Some(Key::Backspace), "backspace"), (None, "back")] {
                for screen in ["error", "loading", "end"] {
                    if k.is_none() && screen == "loading" {
                        continue;
                    }
                    let mut t = Two::new();
                    t.yt().activate(0);
                    t.yt().poll();
                    t.yt().watch.as_mut().unwrap().play_now();
                    t.app.start_test_play();
                    t.frame();
                    match screen {
                        "error" => {
                            t.hold.store(false, Ordering::SeqCst);
                            poll_until_ended(&mut t.app);
                            t.frame();
                            assert_eq!(t.app.pop.failed.as_deref(), Some("無法播放：test opener"));
                        }
                        "end" => {
                            t.started(Default::default());
                            playing(&mut t.app).player.view.seek(99.0);
                            t.frames(20);
                        }
                        _ => {}
                    }
                    assert!(t.open(), "{screen}");
                    match k {
                        Some(k) => t.key(k),
                        None => t.click(Pos2::new(60.0, 40.0)),
                    }
                    assert!(!t.open() && !t.browse.closed && t.app.model.notice.is_none(), "{screen} {via}");
                    assert_eq!(t.log().last().unwrap(), &format!("close via={via}"), "{screen}");
                    t.hold.store(false, Ordering::SeqCst);
                    t.app.join_pending();
                }
            }
        }

        /// REQ-YT-067: the player gets the chapters when they come, also after the start, keeps them
        /// when the page is left, and gets those of the next video.
        #[test]
        fn the_player_gets_the_chapters() {
            let mut t = Two::new();
            t.play(0);
            let data = t.yt().watch.as_mut().unwrap().data.take();
            t.frame();
            assert!(playing(&mut t.app).player.chapters.is_empty());
            let mut data = data.unwrap();
            data.chapters = [0, 40].map(|s| crate::youtube_catalog::Chapter { title: format!("{s}"), start_secs: s, thumbnail: None }).to_vec();
            let want = data.chapters.clone();
            t.yt().watch.as_mut().unwrap().data = Some(data);
            t.frame();
            assert_eq!(playing(&mut t.app).player.chapters, want);
            t.yt().leave();
            t.frame();
            assert_eq!(playing(&mut t.app).player.chapters, want);
            t.yt().activate(1);
            t.yt().poll();
            t.yt().watch.as_mut().unwrap().data.as_mut().unwrap().chapters = want[..1].to_vec();
            t.play_shown();
            t.frame();
            assert_eq!(playing(&mut t.app).player.chapters, want[..1]);
        }

        /// REQ-YT-143: another video in the same window, in fullscreen too. The old play is over first.
        #[test]
        fn another_video_replaces_the_one_that_plays() {
            for full in [false, true] {
                let mut t = Two::new();
                let a = t.play(0);
                let first = t.id();
                if full {
                    t.key(Key::F);
                }
                t.yt().leave();
                t.frame();
                assert!(t.plays());
                t.yt().activate(1);
                t.yt().poll();
                t.yt().watch.as_mut().unwrap().play_now();
                t.app.start_test_play();
                assert!(a.upgrade().is_none() && !t.plays(), "the old one is over");
                t.frame();
                assert!(t.open());
                t.started(Default::default());
                t.frames(2);
                assert_ne!(t.id(), first);
                let w = t.player().clone();
                assert_eq!((*t.opened.borrow(), w.fullscreen, w.focused), (1, full, 1));
                assert_eq!(t.log(), ["open service=youtube", "replace service=youtube"]);
            }
        }

        /// The next video does not start while the player window is in fullscreen (the next one of a
        /// playlist, or one picked in the browse window): the error shows in the same window, still
        /// in fullscreen. The browse window stays as it is.
        #[test]
        fn a_next_video_that_does_not_start_shows_the_error_in_fullscreen() {
            for picked in [false, true] {
                let mut t = Two::new();
                t.browse.fullscreen = true;
                t.yt().show(crate::browse_youtube::Sec::Playlist("PLfake4".into()));
                t.yt().poll();
                t.play(0);
                t.key(Key::F);
                if picked {
                    t.yt().leave();
                    t.frame();
                    t.yt().activate(1);
                    t.yt().poll();
                    t.yt().watch.as_mut().unwrap().play_now();
                } else {
                    playing(&mut t.app).player.view.seek(99.0);
                }
                for _ in 0..20 {
                    if !t.plays() {
                        break;
                    }
                    t.frame();
                }
                assert!(!t.plays() && t.app.popup() && t.app.pop.failed.is_none(), "the next one starts");
                t.hold.store(false, Ordering::SeqCst);
                poll_until_ended(&mut t.app);
                t.frames(2);
                assert_eq!(t.app.pop.failed.as_deref(), Some("無法播放：test opener"), "picked={picked}");
                assert!(t.app.model.notice.is_none());
                assert!(t.open() && t.player().fullscreen && *t.opened.borrow() == 1);
                assert!(t.browse.fullscreen && t.browse.size == BROWSE && !t.browse.closed);
                assert_eq!(t.yt().cur, crate::browse_youtube::Sec::Playlist("PLfake4".into()));
                assert_eq!(t.yt().watch.as_ref().unwrap().card.video_id, "vid-091");
                t.key(Key::Q);
                assert!(!t.open() && t.browse.fullscreen);
            }
        }

        /// REQ-YT-144: a card of the home page opens for the mouse during a play.
        #[test]
        fn a_home_card_opens_during_a_play() {
            let mut t = Two::new();
            t.play(0);
            settle(&mut t.app.model, &fake(), Instant::now());
            t.app.model.nav.youtube_on = false;
            t.frames(2);
            for y in (200..780).step_by(20) {
                t.browse.events = vec![Event::PointerMoved(Pos2::new(300.0, y as f32))];
                t.frames(2);
                if t.app.hover.is_some() {
                    break;
                }
            }
            assert!(t.app.hover.is_some(), "no card under the mouse");
            std::thread::sleep(home::CARD_WAIT + Duration::from_millis(50));
            t.frames(2);
            assert!(t.app.hover.as_ref().is_some_and(|h| h.open.is_some()));
            assert!(t.open() && t.plays());
        }

        /// REQ-YT-144 (1), (2): the browse window works during the play, and its keys are its own.
        #[test]
        fn the_browse_window_works_during_a_play() {
            let mut t = Two::new();
            t.play(0);
            let pos = t.pos();
            t.browse_key(Key::Escape);
            assert!(t.yt().watch.is_none(), "the watch page is closed");
            let at = Pos2::new(700.0, 500.0);
            for _ in 0..3 {
                t.browse.events = vec![Event::PointerMoved(at), Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: Vec2::new(0.0, -1.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::NONE }];
                t.frame();
            }
            t.browse_key(Key::Space);
            assert!(!playing(&mut t.app).player.view.is_paused());
            t.browse_key(Key::F);
            assert!(t.browse.fullscreen && !t.player().fullscreen);
            t.browse_key(Key::Slash);
            assert!(t.yt().editing);
            assert!(t.open() && t.pos() > pos + 0.5);
            // And the keys of the player window are not for the browse window.
            t.yt().editing = false;
            t.key(Key::Slash);
            t.key(Key::Space);
            assert!(!t.yt().editing && playing(&mut t.app).player.view.is_paused());
        }

        /// REQ-YT-144 (3): `Q` in the browse window ends the program: the play is over first.
        #[test]
        fn quit_in_the_browse_window_ends_the_play() {
            let mut t = Two::new();
            let alive = t.play(0);
            t.browse_key(Key::Escape);
            t.browse_key(Key::Q);
            assert!(t.browse.closed);
            eframe::App::on_exit(&mut t.app);
            assert!(alive.upgrade().is_none() && matches!(t.app.mode, Mode::Browse) && !starting(&t.app));
            assert_eq!(t.log().last().unwrap(), "close via=quit");
        }

        /// REQ-YT-145 (1), (2): a playlist goes on in the same window, in fullscreen too, also when the
        /// browse window shows another video.
        #[test]
        fn a_playlist_goes_on_in_the_same_window() {
            for away in [false, true] {
                let mut t = Two::new();
                t.yt().show(crate::browse_youtube::Sec::Playlist("PLfake4".into()));
                t.yt().poll();
                t.play(0);
                assert_eq!(t.id(), "vid-090");
                t.key(Key::F);
                if away {
                    t.yt().leave();
                    t.yt().show(crate::browse_youtube::Sec::Home);
                    t.yt().poll();
                    t.yt().activate(0);
                    t.frame();
                }
                let shown = t.yt().watch.as_ref().unwrap().card.video_id.clone();
                playing(&mut t.app).player.view.seek(99.0);
                for _ in 0..20 {
                    if !t.plays() {
                        break;
                    }
                    t.frame();
                }
                t.started(Default::default());
                t.frame();
                assert_eq!((t.id().as_str(), t.player().fullscreen, *t.opened.borrow()), ("vid-091", true, 1));
                assert_eq!(t.yt().watch.as_ref().unwrap().card.video_id, if away { shown.as_str() } else { "vid-091" });
                assert_eq!(t.log(), ["open service=youtube"]);
            }
        }

        /// A `FakeMedia` with a length of its own (that one is 100 s long).
        struct Long(ui::tests::FakeMedia, f64, f64);

        impl crate::media::Media for Long {
            fn tick(&mut self) -> engine::Tick {
                if !self.0.is_paused() {
                    self.2 += 0.1;
                }
                self.0.tick()
            }
            fn picture(&self) -> Option<(u32, u32)> {
                self.0.picture()
            }
            fn display_size(&self) -> Option<(u32, u32)> {
                self.0.display_size()
            }
            fn set_waker(&self, f: Box<dyn Fn() + Send + Sync>) {
                self.0.set_waker(f)
            }
            fn error(&self) -> Option<String> {
                self.0.error()
            }
            fn net_error(&self) -> Option<String> {
                self.0.net_error()
            }
            fn ended(&self) -> bool {
                self.2 >= self.1
            }
            fn pause(&mut self, on: bool) {
                self.0.pause(on)
            }
            fn is_paused(&self) -> bool {
                self.0.is_paused()
            }
            fn expired(&self) -> Option<(&'static str, f64)> {
                None
            }
            fn fail_expired(&self) {}
            fn set_volume(&self, _: f32) {}
            fn set_speed(&mut self, _: f64) {}
            fn speed(&self) -> f64 {
                1.0
            }
            fn has_audio(&self) -> bool {
                true
            }
            fn position(&self) -> Option<f64> {
                Some(self.2)
            }
            fn buffered_end(&self) -> Option<f64> {
                None
            }
            fn duration(&self) -> Option<f64> {
                Some(self.1)
            }
            fn audio_tracks(&self) -> Vec<String> {
                self.0.audio_tracks()
            }
            fn audio_track(&self) -> usize {
                0
            }
            fn seek(&mut self, t: f64) {
                self.2 = t.clamp(0.0, self.1);
            }
            fn set_audio_track(&mut self, _: usize) {}
            fn take_event(&mut self) -> Option<engine::EventReport> {
                None
            }
        }

        /// The timestamp of `secs` in the description of the watch page.
        fn time_item(t: &mut Two, secs: u64) -> Item {
            let parts = &t.yt().watch.as_ref().unwrap().meta.description;
            Item::Time(parts.iter().position(|p| matches!(p, crate::youtube_catalog::TextPart::Time { secs: s, .. } if *s == secs)).expect("a timestamp"))
        }

        /// REQ-YT-068 (e): a timestamp of the video that plays moves the player there: the same play
        /// in the same window. Past the end: nothing.
        #[test]
        fn a_timestamp_seeks_in_the_video_that_plays() {
            let mut t = Two::new();
            t.play(0);
            let media = ui::tests::FakeMedia::default();
            let alive = Arc::downgrade(&media.alive);
            playing(&mut t.app).player.view = Box::new(Long(media, 600.0, 5.0));
            t.yt().watch.as_mut().unwrap().meta.description = crate::youtube_catalog::text_parts("甲 02:24 乙 11:00 丙");
            let (at, late) = (time_item(&mut t, 144), time_item(&mut t, 660));
            t.yt().watch.as_mut().unwrap().activate(at);
            t.frame();
            assert!((144.0..145.0).contains(&t.pos()), "{}", t.pos());
            assert!(alive.upgrade().is_some() && t.plays(), "the same play");
            assert_eq!((*t.opened.borrow(), t.log()), (1, vec!["open service=youtube".to_string()]));
            // The page does not know the length: the player does.
            t.yt().watch.as_mut().unwrap().card.length_secs = 0;
            t.yt().watch.as_mut().unwrap().activate(late);
            t.frame();
            assert!((144.0..146.0).contains(&t.pos()) && t.plays(), "{}", t.pos());
            assert_eq!(t.yt().watch.as_ref().unwrap().pos, 144.0, "the page too");
            // The play button starts it again, as before.
            t.yt().watch.as_mut().unwrap().play_now();
            t.app.start_test_play();
            assert!(alive.upgrade().is_none() && !t.plays());
        }

        /// A timestamp of another video replaces the play, from that second (REQ-YT-143).
        #[test]
        fn a_timestamp_of_another_video_starts_that_video() {
            let mut t = Two::new();
            let a = t.play(0);
            t.yt().leave();
            t.yt().activate(1);
            t.yt().poll();
            t.yt().watch.as_mut().unwrap().meta.description = crate::youtube_catalog::text_parts("甲 00:39");
            let (at, id) = (time_item(&mut t, 39), t.yt().watch.as_ref().unwrap().card.video_id.clone());
            t.yt().watch.as_mut().unwrap().activate(at);
            t.app.start_test_play();
            assert!(a.upgrade().is_none());
            let Mode::Starting(s) = &t.app.mode else { panic!("nothing starts") };
            assert_eq!(s.req.id.id, id);
            assert_eq!(t.log().last().unwrap(), "replace service=youtube");
        }

        /// REQ-YT-070, REQ-YT-081: a timestamp does nothing in an ad, nor while the stage after it
        /// starts. The page is told when the ads are over.
        #[test]
        fn a_timestamp_does_nothing_in_an_ad() {
            let (app, _run) = app_in_an_ad(Some(Default::default()));
            let mut t = Two::of(app);
            t.yt().watch.as_mut().unwrap().meta.description = crate::youtube_catalog::text_parts("甲 00:39");
            let at = time_item(&mut t, 39);
            // Also a press that came before the page knew of the ad.
            for told in [false, true] {
                t.yt().watch.as_mut().unwrap().set_ad(told);
                t.yt().watch.as_mut().unwrap().activate(at);
                t.frame();
                assert!(t.plays() && t.pos() < 5.0, "{told}");
                assert!(!t.yt().watch.as_ref().unwrap().wants_play());
            }
            t.app.next_stage(Instant::now());
            assert!(matches!(t.app.mode, Mode::Starting(_)));
            t.yt().watch.as_mut().unwrap().set_ad(false);
            t.yt().watch.as_mut().unwrap().activate(at);
            t.app.yt_take_play(Instant::now());
            assert!(matches!(t.app.mode, Mode::Starting(_)) && t.log() == ["open service=youtube"], "the start goes on");
            assert!(t.app.flow.yt_ad.is_some());
            t.app.cancel_pending_start();
            play_stage(&mut t.app, no_segments_stage(None, None), Some(Default::default()), ad_state(None, None, VecDeque::new()));
            t.frame();
            assert!(t.app.flow.yt_ad.is_none());
            t.yt().watch.as_mut().unwrap().activate(at);
            t.frame();
            assert!((39.0..40.0).contains(&t.pos()), "{}", t.pos());
        }

        /// The play button in an ad starts the video again: its loading is no part of the old ads.
        #[test]
        fn a_new_play_from_an_ad_is_not_in_the_ad() {
            let (app, _run) = app_in_an_ad(Some(Default::default()));
            let mut t = Two::of(app);
            let hold = t.hold.clone();
            hold.store(true, Ordering::SeqCst);
            t.app.flow.yt_opener = Some(Arc::new(move |_: &TitleKey| {
                while hold.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(2));
                }
                Err(anyhow!("test opener"))
            }));
            assert!(t.app.flow.yt_ad.is_some());
            t.yt().watch.as_mut().unwrap().play_now();
            t.frame();
            assert!(matches!(t.app.mode, Mode::Starting(_)));
            t.frame();
            assert!(t.app.flow.yt_ad.is_none());
        }

        /// REQ-YT-068 (4): a #tag opens the search page with its text; the play goes on.
        #[test]
        fn a_tag_searches_for_its_text() {
            let mut t = Two::new();
            t.play(0);
            let w = t.yt().watch.as_mut().unwrap();
            w.meta.tags = vec![crate::youtube_catalog::Tag { text: "#Bun".into(), query: "#Bun".into() }];
            w.activate(Item::Tag(0));
            t.frames(2);
            assert_eq!(t.yt().query, "#Bun");
            assert!(t.yt().cur == crate::browse_youtube::Sec::Search && t.yt().watch.is_none() && !t.yt().editing);
            assert!(!t.yt().cards_of(&crate::browse_youtube::Sec::Search).is_empty(), "the results");
            assert!(t.open() && t.plays());
        }

        /// REQ-YT-145 (3): the ad plays in the player window, then the video in the same one.
        #[test]
        fn an_ad_plays_in_the_player_window() {
            let (app, run) = app_in_an_ad(Some(Default::default()));
            let mut t = Two::of(app);
            t.frames(2);
            assert!(t.open() && t.plays());
            assert!(run.skip());
            t.app.next_stage(Instant::now());
            t.frame();
            assert!(t.open() && !t.plays(), "the video loads");
            t.app.cancel_start("Esc", Instant::now());
            t.app.join_pending();
            assert_eq!((*t.opened.borrow(), t.log().len()), (1, 1));
        }

        /// REQ-YT-142 (7): the window system makes no player window. The play is over, with one try
        /// and the error in the browse window: while the video loads, plays, and in an ad (its end
        /// pings go out), also one with an error of its own.
        #[test]
        fn no_player_window_ends_the_play_once() {
            for case in ["loading", "playing", "ad", "ad error"] {
                let pings: Arc<Pings> = Arc::default();
                let run = ad_run_of(1, pings.clone());
                let media = ui::tests::FakeMedia::default();
                let alive = Arc::downgrade(&media.alive);
                let mut t = if case == "loading" { Two::new() } else { Two::of(yt_app()) };
                t.broken.set(true);
                match case {
                    "loading" => {
                        drop(media);
                        t.yt().activate(0);
                        t.yt().poll();
                        t.yt().watch.as_mut().unwrap().play_now();
                        t.app.start_test_play();
                        assert!(matches!(t.app.mode, Mode::Starting(_)));
                    }
                    "playing" => play_stage(&mut t.app, no_segments_stage(None, Some(alive.clone())), Some(media), ad_state(None, None, VecDeque::new())),
                    _ => {
                        let ads = ad_state(Some(run.clone()), Some((1, 1)), VecDeque::from([no_segments_stage(None, None)]));
                        ads.failed.store(case == "ad error", Ordering::SeqCst);
                        play_stage(&mut t.app, no_segments_stage(Some((1, 1)), Some(alive.clone())), Some(media), ads);
                        play_5_s(&run);
                    }
                }
                t.frames(5);
                assert!(matches!(t.app.mode, Mode::Browse) && !t.app.popup() && t.app.browsing(), "{case}");
                assert!(alive.upgrade().is_none(), "{case}: the engine is finished");
                assert!(POPUP_INPUT.with_borrow(Option::is_none), "{case}");
                assert_eq!(t.app.model.notice.as_ref().map(|n| n.0.as_str()), Some("無法開啟播放視窗"), "{case}");
                assert_eq!(t.log(), ["open service=youtube", "open failed", "close via=error"], "{case}");
                assert_eq!(*t.opened.borrow(), 1, "{case}: no second try");
                assert!(!t.browse.closed && !t.open(), "{case}");
                t.hold.store(false, Ordering::SeqCst);
                t.app.join_pending();
                if case == "ad" {
                    let end = Instant::now() + Duration::from_secs(10);
                    while pings.0.lock().unwrap().len() < 2 {
                        assert!(Instant::now() < end, "no end ping");
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    assert_eq!(*pings.0.lock().unwrap(), ["start-1", "close-1"]);
                }
            }
        }

        /// A play of Netflix from the browse window: YouTube is over first (one play at a time).
        #[test]
        fn netflix_from_the_browse_window_ends_the_youtube_play() {
            let mut t = Two::new();
            let alive = t.play(0);
            t.app.model.play = Some(play_req("1", "1"));
            t.frames(2);
            assert!(!t.open() && alive.upgrade().is_none());
            assert_eq!(t.log(), ["open service=youtube", "close via=back"]);
            t.app.cancel_start("Esc", Instant::now());
            t.app.join_pending();
        }

        /// REQ-UX-102 in the player window: a press on its edge resizes it and is no click on the video.
        #[test]
        fn an_edge_press_is_taken_before_the_player() {
            let mut t = Two::new();
            t.play(0);
            t.click(Pos2::new(2.0, 300.0));
            std::thread::sleep(Duration::from_millis(500));
            t.frames(2);
            assert!(!playing(&mut t.app).player.view.is_paused());
            t.click(Pos2::new(300.0, 300.0));
            std::thread::sleep(Duration::from_millis(500));
            t.frames(2);
            assert!(playing(&mut t.app).player.view.is_paused());
        }
    }

    impl App {
        /// The play that the watch page asked for starts (`yt_poll` does it on each frame).
        fn start_test_play(&mut self) {
            self.yt_take_play(Instant::now());
        }

        /// End the start that runs without a change of the page: the test puts its player there.
        fn cancel_pending_start(&mut self) {
            if let Mode::Starting(s) = std::mem::replace(&mut self.mode, Mode::Browse) {
                self.pending.extend(s.cancel().1);
            }
            self.join_pending();
            self.loading = None;
        }
    }

    /// A chapter starts the play at its start second; without an opener the window says
    /// `NOT_WIRED` and keeps the second.
    #[test]
    fn youtube_chapter_sets_the_start_second_and_no_opener_is_not_wired() {
        let mut app = yt_app();
        yt_press(&mut app, crate::browse_youtube_watch::Item::Chapter(1));
        assert!(matches!(app.mode, Mode::Browse), "no start");
        assert_eq!(app.flow.yt_start, Some((TitleKey::new(ServiceId::YouTube, "vid-001"), 130)));
        assert_eq!(app.model.notice.clone().unwrap().0, NOT_WIRED);
    }

    /// The play ended: the watch page gets the last position and marks its chapter; a failed or
    /// position-less end and a play of another service change nothing.
    #[test]
    fn youtube_end_of_play_sets_the_position_and_the_chapter() {
        let mut app = yt_app();
        let cur = |app: &App| app.model.nav.yt.as_ref().and_then(|y| y.watch.as_ref()).and_then(|w| w.current_chapter());
        let req = PlayReq { id: TitleKey::new(ServiceId::YouTube, "vid-001"), title: TitleKey::new(ServiceId::YouTube, "vid-001"), trailer: false };
        let at = |p: Option<f64>| playreport::Snapshot { position_s: p, ..Default::default() };
        assert_eq!(cur(&app), Some(0));
        app.yt_set_position(&req, Some(&at(Some(200.0))));
        assert_eq!(cur(&app), Some(1));
        app.yt_set_position(&req, Some(&at(None)));
        app.yt_set_position(&req, None);
        assert_eq!(cur(&app), Some(1));
        app.yt_set_position(&play_req("1", "1"), Some(&at(Some(1300.0))));
        assert_eq!(cur(&app), Some(1));
        app.yt_set_position(&req, Some(&at(Some(1300.0))));
        assert_eq!(cur(&app), Some(3));
    }

    /// M3 (REQ-MSV-020): a Disney+ title starts with the Disney+ opener, not the Netflix one;
    /// its error shows on the details page.
    #[test]
    fn title_plays_with_the_opener_of_its_service() {
        let (mut app, _tx) = start_app();
        let seen: Arc<Mutex<Vec<TitleKey>>> = Arc::default();
        let s = seen.clone();
        let opener: Opener = Arc::new(move |k: &TitleKey| {
            s.lock().unwrap().push(k.clone());
            Err(anyhow!("登入已失效，已停止播放。"))
        });
        app.services.insert(ServiceId::Disney, Service { source: Arc::new(disney_fake()), opener: Some(opener), trailer: None });
        let id = TitleKey::new(ServiceId::Disney, "entity-00000000-0000-4000-8000-000000000002");
        app.start_play(PlayReq { id: id.clone(), title: id.clone(), trailer: false }, Instant::now());
        assert!(matches!(app.mode, Mode::Starting(_)), "started");
        poll_until_ended(&mut app);
        assert_eq!(*seen.lock().unwrap(), vec![id]);
        let (msg, _) = app.model.notice.clone().unwrap();
        assert_eq!(msg, "無法播放：登入已失效，已停止播放。");
        assert!(!starting(&app));
    }

    // ---- M2: search in every service ----

    /// The search page of a window with both services, `term` typed and its debounce over.
    fn searched(term: &str) -> (Model, Instant) {
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        settle_all(&mut m, &both(), t);
        m.open_search(t);
        m.search.cols = 5;
        m.search_edit(term.into(), t);
        m.tick(t + DEBOUNCE);
        (m, t + DEBOUNCE)
    }

    fn group_titles(m: &Model, g: usize) -> Vec<String> {
        m.search.groups[g].results.iter().map(|t| t.title.clone()).collect()
    }

    /// REQ-MSV-010, 012: one job per service, results grouped in the home section order, the
    /// same title kept once in each group; logs with service, count and time, never the term.
    #[test]
    fn search_groups_by_service() {
        let (mut m, t) = searched("海風少年 1");
        let jobs: Vec<Job> = m.out.iter().map(|(j, _)| j.clone()).collect();
        let term = "海風少年 1".to_string();
        assert_eq!(jobs, [Job::Search { service: ServiceId::Netflix, term: term.clone() }, Job::Search { service: ServiceId::Disney, term }]);
        assert_ne!(jobs[0].lane(), jobs[1].lane(), "one lane per service");
        assert!(m.search.groups.iter().all(|g| g.load == Load::Loading));
        settle_all(&mut m, &both(), t);
        let order: Vec<ServiceId> = m.search.groups.iter().map(|g| g.service).collect();
        assert_eq!(order, [ServiceId::Netflix, ServiceId::Disney]);
        for g in 0..2 {
            assert_eq!(m.search.groups[g].load, Load::Ready);
            assert_eq!(group_titles(&m, g).iter().filter(|x| *x == "海風少年 1").count(), 1, "group {g}");
        }
        assert_eq!(m.search.result((1, 0)).map(|(s, t)| (s, t.title)), Some((ServiceId::Disney, "海風少年 1".into())));
        for svc in ["netflix", "disney"] {
            assert!(m.logs.iter().any(|l| l.contains(&format!("page=search ready service={svc} ms=")) && l.contains("count=")), "{svc}");
        }
        assert!(m.logs.iter().any(|l| l.contains("search send term_len=6 services=netflix,disney")));
        assert!(!m.logs.iter().any(|l| l.contains("海風少年")), "term not logged");
    }

    /// REQ-MSV-010: the result of one service shows while the other is still searching.
    #[test]
    fn search_group_shows_alone() {
        let (mut m, t) = searched("Harbor");
        let srcs = both();
        let (job, pgen) = m.out.remove(1);
        assert_eq!(job.service(), ServiceId::Disney);
        let reply = run_job(srcs[&ServiceId::Disney].as_ref(), &job);
        m.apply(Done { job, pgen, reply }, t);
        assert_eq!(m.search.groups[0].load, Load::Loading);
        assert_eq!(m.search.groups[1].load, Load::Ready);
        assert_eq!(group_titles(&m, 1), ["Harbor Lights"]);
        let lines: Vec<SLine> = search_lines(&m.search, 0.0).into_iter().map(|(l, _)| l).collect();
        assert_eq!(lines, [SLine::Title(0), SLine::Status(0), SLine::Title(1), SLine::Row(1, 0)]);
    }

    /// A reply for an older term is dropped per service, even when the other service already
    /// answered the new term.
    #[test]
    fn search_stale_term_dropped_per_service() {
        let (mut m, t) = searched("Harbor");
        let old = std::mem::take(&mut m.out);
        m.search_edit("山城".into(), t);
        m.tick(t + DEBOUNCE);
        let srcs = both();
        settle_all(&mut m, &srcs, t);
        let now: Vec<Vec<String>> = (0..2).map(|g| group_titles(&m, g)).collect();
        for (job, pgen) in old {
            let reply = run_job(srcs[&job.service()].as_ref(), &job);
            m.apply(Done { job, pgen, reply }, t);
        }
        assert_eq!((0..2).map(|g| group_titles(&m, g)).collect::<Vec<_>>(), now);
        assert!(group_titles(&m, 1).iter().all(|x| x.contains("山城")));
        assert_eq!(m.logs.iter().filter(|l| l.contains("drop stale Search")).count(), 2);
        // A reply of the right generation but another term (cannot happen through `send`) is dropped too.
        let pgen = m.generation((Slot::Search, Some(ServiceId::Disney)));
        m.apply(Done { job: Job::Search { service: ServiceId::Disney, term: "x".into() }, pgen, reply: Reply::Search(Err(CatalogError::Network)) }, t);
        assert_eq!(m.search.groups[1].load, Load::Ready);
        // Leaving the page drops every reply in flight.
        m.search_edit("Harbor".into(), t);
        m.tick(t + DEBOUNCE * 2);
        let late = std::mem::take(&mut m.out);
        m.back(t);
        m.open_search(t);
        for (job, pgen) in late {
            let reply = run_job(srcs[&job.service()].as_ref(), &job);
            m.apply(Done { job, pgen, reply }, t);
        }
        assert!(m.search.groups.is_empty());
    }

    fn fail_search(mut f: FakeSource) -> Arc<dyn Source> {
        f.fail.push(FakeFail::parse("search:0:3600").unwrap());
        Arc::new(f)
    }

    /// REQ-MSV-011: one service fails, the other shows its results; Enter opens a result, `F5`
    /// (`any_failed`, `retry`) asks only the failed service again, and the group then fills.
    #[test]
    fn search_one_service_fails_then_retry() {
        for failing in [ServiceId::Disney, ServiceId::Netflix] {
            let ok = if failing == ServiceId::Disney { ServiceId::Netflix } else { ServiceId::Disney };
            let mut srcs = both();
            srcs.insert(failing, fail_search(if failing == ServiceId::Disney { disney_fake() } else { fake() }));
            let (mut m, t) = searched("海風少年 1");
            settle_all(&mut m, &srcs, t);
            let (gf, go) = if failing == ServiceId::Netflix { (0, 1) } else { (1, 0) };
            assert!(matches!(m.search.groups[gf].load, Load::Failed(_)), "{failing:?}");
            assert_eq!(m.search.groups[go].load, Load::Ready);
            assert!(!group_titles(&m, go).is_empty());
            assert!(m.logs.iter().any(|l| l.starts_with("[browse]") && l.contains(&format!("error page=search service={} ms=", failing.name()))));
            assert!(m.any_failed());
            assert!(!m.failed(), "results to open: Enter opens, F5 retries");
            m.enter(t);
            assert_eq!(m.search.focus, Some((go, 0)));
            // Retry: only the failed service, the other group keeps its results.
            m.retry("F5", t);
            let jobs: Vec<ServiceId> = m.out.iter().map(|(j, _)| j.service()).collect();
            assert_eq!(jobs, [failing]);
            assert_eq!(m.search.groups[gf].load, Load::Loading);
            assert_eq!(m.search.focus, Some((go, 0)), "focus stays");
            // Still failing: failed again. Then the failure ends: the retry fills the group.
            settle_all(&mut m, &srcs, t);
            assert!(matches!(m.search.groups[gf].load, Load::Failed(_)));
            srcs = both();
            m.retry("F5", t);
            settle_all(&mut m, &srcs, t);
            assert_eq!(m.search.groups[gf].load, Load::Ready);
            assert_eq!(group_titles(&m, gf).iter().filter(|x| *x == "海風少年 1").count(), 1);
            assert!(!m.any_failed());
            assert!(m.logs.iter().any(|l| l.contains("retry page=search via=F5")));
            assert_eq!(m.search.result((go, 0)).map(|(s, _)| s), Some(ok));
        }
        // Both fail: nothing to open, Enter retries both.
        let srcs = Sources::from([(ServiceId::Netflix, fail_search(fake())), (ServiceId::Disney, fail_search(disney_fake()))]);
        let (mut m, t) = searched("海風少年 1");
        settle_all(&mut m, &srcs, t);
        assert!(m.failed());
        m.enter(t);
        assert_eq!(m.out.len(), 2);
    }

    /// Arrow keys go across the groups; up from the first row goes back to the text field.
    #[test]
    fn search_focus_across_groups() {
        let (mut m, t) = searched("海風少年 1");
        settle_all(&mut m, &both(), t);
        assert_eq!((group_titles(&m, 0).len(), group_titles(&m, 1).len()), (2, 1));
        // Two columns: the Netflix group is one row of 2, the Disney+ group one row of 1.
        m.search.cols = 2;
        m.move_focus(Dir::Down, t);
        assert_eq!(m.search.focus, Some((0, 0)));
        m.move_focus(Dir::Right, t);
        assert_eq!(m.search.focus, Some((0, 1)));
        m.move_focus(Dir::Right, t);
        assert_eq!(m.search.focus, Some((0, 1)), "end of the row");
        m.move_focus(Dir::Down, t);
        assert_eq!(m.search.focus, Some((1, 0)), "column 1 clamps to the one Disney+ result");
        m.move_focus(Dir::Down, t);
        assert_eq!(m.search.focus, Some((1, 0)), "nothing below");
        m.move_focus(Dir::Up, t);
        assert_eq!(m.search.focus, Some((0, 0)), "same column in the last row above");
        m.move_focus(Dir::Up, t);
        assert_eq!(m.search.focus, None, "the text field");
        assert!(m.logs.iter().any(|l| l.contains("focus page=search service=disney row=0 col=0")));
        assert!(m.logs.iter().any(|l| l.ends_with("focus page=search field")));
        // One column: down goes row by row, then on to the next group.
        m.search.cols = 1;
        let mut seen = Vec::new();
        for _ in 0..4 {
            m.move_focus(Dir::Down, t);
            seen.push(m.search.focus.unwrap());
        }
        assert_eq!(seen, [(0, 0), (0, 1), (1, 0), (1, 0)]);
        m.move_focus(Dir::Up, t);
        assert_eq!(m.search.focus, Some((0, 1)), "last row of the group above");
        // Enter opens the focused result with its service.
        m.move_focus(Dir::Down, t);
        m.enter(t);
        assert_eq!(m.page(), PageKind::Details);
        assert_eq!(m.details.as_ref().unwrap().key.service, ServiceId::Disney);
        // Enter in the text field focuses the first result.
        m.back(t);
        m.open_search(t);
        m.search_edit("Harbor".into(), t);
        m.tick(t + DEBOUNCE);
        settle_all(&mut m, &both(), t);
        m.enter(t);
        assert_eq!(m.search.focus, Some((0, 0)));
    }

    /// Scrolling up to a group shows its title line too.
    #[test]
    fn search_scroll_keeps_group_title() {
        let (mut m, t) = searched("海風少年 1");
        settle_all(&mut m, &both(), t);
        m.search.cols = 1;
        let all = search_all(&m.search);
        assert_eq!(all, [SLine::Title(0), SLine::Row(0, 0), SLine::Row(0, 1), SLine::Title(1), SLine::Row(1, 0)]);
        for _ in 0..3 {
            m.move_focus(Dir::Down, t);
        }
        assert_eq!(m.search.focus, Some((1, 0)));
        // The renderer scrolled down to the Disney+ row.
        m.search.top = 4;
        m.move_focus(Dir::Up, t);
        assert_eq!(search_lines(&m.search, 0.0)[0].0, SLine::Row(0, 1), "the row above, no title between");
        m.move_focus(Dir::Up, t);
        assert_eq!(search_lines(&m.search, 0.0)[0].0, SLine::Title(0), "first row: its group title shows too");
        let ys: Vec<f32> = search_lines(&m.search, 10.0).iter().map(|(_, y)| *y).collect();
        assert_eq!(ys[..3], [10.0, 10.0 + SECTION_H, 10.0 + SECTION_H + SEARCH_ROW_H]);
    }

    /// N2 (REQ-UX-050): a failed home section can be retried by key while the other section
    /// has rows (`any_failed` is the F5 condition; Enter still opens a title).
    #[test]
    fn home_failed_section_retry_by_key() {
        let mut f = fake();
        f.fail.push(FakeFail::parse("home:0:3600").unwrap());
        let srcs = Sources::from([(ServiceId::Netflix, Arc::new(f) as Arc<dyn Source>), (ServiceId::Disney, Arc::new(disney_fake()) as Arc<dyn Source>)]);
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        settle_all(&mut m, &srcs, t);
        assert!(!m.failed() && m.any_failed());
        m.retry("F5", t);
        settle_all(&mut m, &both(), t);
        assert!(m.home.sections.iter().all(|s| s.load == Load::Ready));
        assert!(!m.any_failed());
    }

    // ---- DEF-DSN-SHOWKIND: the kind of the details wins over the kind of the card ----

    /// The Disney+ fake show whose card says movie (`disney-titles-showkind.json`).
    const SHOWKIND: &str = "entity-00000000-0000-4000-8000-000000009001";
    /// Its season 1 episode 1.
    const SHOWKIND_S1E1: &str = "entity-00000000-0000-4000-8000-000000009101";

    /// A Disney+ model on the details page of `t` (the jobs of the open still queued).
    fn disney_details(t: TitleRef, now: Instant) -> Model {
        let mut m = Model::new(&[ServiceId::Disney], now);
        settle(&mut m, &disney_fake(), now);
        m.open_details(ServiceId::Disney, t, now);
        m
    }

    fn showkind_card(d: &FakeSource) -> TitleRef {
        let hits = d.search("潮汐對照組", 0).unwrap().items;
        assert_eq!(ids_of(&hits), [SHOWKIND]);
        hits[0].clone()
    }

    fn ids_of(items: &[TitleRef]) -> Vec<&str> {
        items.iter().map(|t| t.id.as_str()).collect()
    }

    /// The jobs in flight, without the current episode read of a show's details page (REQ-UX-067,
    /// tested in `browse_details`).
    fn jobs(m: &Model) -> Vec<Job> {
        // Not the card cache, nor the 類似影片 of the page (UX-DETAIL-SIMILAR, after the details).
        m.out.iter().map(|(j, _)| j.clone()).filter(|j| !matches!(j, Job::Current { .. } | Job::Similars(_))).collect()
    }

    /// The details reply of the fake for `id`, with its kind set to `kind`.
    fn details_as(src: &FakeSource, id: &str, kind: Kind) -> Reply {
        let mut x = src.details(id).unwrap();
        x.kind = kind;
        Reply::Details(Ok(x))
    }

    /// Apply the queued job of `m` that matches `pick`, with `reply`.
    fn reply_to(m: &mut Model, pick: impl Fn(&Job) -> bool, reply: Reply, now: Instant) {
        let i = m.out.iter().position(|(j, _)| pick(j)).expect("job queued");
        let (job, pgen) = m.out.remove(i);
        m.apply(Done { job, pgen, reply }, now);
    }

    /// T1: card movie, details show (2 seasons): seasons and episodes load, play picks S1E1.
    #[test]
    fn showkind_card_movie_details_show() {
        let now = Instant::now();
        let d = disney_fake();
        let card = showkind_card(&d);
        assert_eq!(card.kind, Kind::Movie);
        let mut m = disney_details(card, now);
        let key = TitleKey::new(ServiceId::Disney, SHOWKIND);
        assert_eq!(jobs(&m), [Job::Details(key.clone())], "a movie card asks only the details");
        reply_to(&mut m, |j| matches!(j, Job::Details(_)), run_job(&d, &Job::Details(key.clone())), now);
        assert_eq!(m.details.as_ref().unwrap().item.kind, Kind::Show);
        assert_eq!(m.details.as_ref().unwrap().seasons_load, Some(Load::Loading));
        assert_eq!(jobs(&m), [Job::Seasons(key.clone())]);
        settle(&mut m, &d, now);
        let dd = m.details.as_ref().unwrap();
        assert_eq!((dd.seasons.len(), dd.seasons_load.clone(), dd.ep_load.clone(), dd.episodes.len()), (2, Some(Load::Ready), Some(Load::Ready), 3));
        m.request_play(None, now);
        let play = m.play.take().expect("plays");
        assert_eq!((play.id.id.as_str(), play.title.id.as_str()), (SHOWKIND_S1E1, SHOWKIND));
        let want = format!("page=details kind=show (card=movie) id={SHOWKIND}");
        assert_eq!(m.logs.iter().filter(|l| l.contains(&want)).count(), 1, "{:?}", m.logs);
        assert!(m.logs.iter().any(|l| l.contains("seasons count=2")), "{:?}", m.logs);
    }

    /// T2: card show, details movie: no seasons and episodes (also when they came first), play
    /// picks the title id.
    #[test]
    fn showkind_card_show_details_movie() {
        let now = Instant::now();
        let d = disney_fake();
        let show = d.order.iter().map(|id| &d.titles[id]).find(|t| t.item.kind == Kind::Show && t.item.id != SHOWKIND).unwrap().item.clone();
        let id = show.id.clone();
        let mut m = disney_details(show, now);
        let key = TitleKey::new(ServiceId::Disney, id.clone());
        assert_eq!(jobs(&m), [Job::Details(key.clone()), Job::Seasons(key.clone())]);
        // The seasons and the first episodes come first.
        reply_to(&mut m, |j| matches!(j, Job::Seasons(_)), run_job(&d, &Job::Seasons(key.clone())), now);
        let ep = m.out.iter().find(|(j, _)| matches!(j, Job::Episodes { .. })).map(|(j, _)| j.clone()).unwrap();
        reply_to(&mut m, |j| matches!(j, Job::Episodes { .. }), run_job(&d, &ep), now);
        assert_eq!(m.details.as_ref().unwrap().ep_load, Some(Load::Ready));
        reply_to(&mut m, |j| matches!(j, Job::Details(_)), details_as(&d, &id, Kind::Movie), now);
        let dd = m.details.as_ref().unwrap();
        assert_eq!(dd.item.kind, Kind::Movie);
        assert!(dd.seasons.is_empty() && dd.episodes.is_empty());
        assert_eq!((dd.seasons_load.clone(), dd.ep_load.clone()), (None, None));
        assert!(jobs(&m).is_empty(), "{:?}", m.out);
        m.request_play(None, now);
        let play = m.play.take().expect("plays");
        assert_eq!((play.id.id.as_str(), play.title.id.as_str()), (id.as_str(), id.as_str()));
        assert!(m.logs.iter().any(|l| l.contains(&format!("page=details kind=movie (card=show) id={id}"))), "{:?}", m.logs);
    }

    /// T2: card show, details movie before the seasons: the late seasons stay out.
    #[test]
    fn showkind_late_seasons_dropped() {
        let now = Instant::now();
        let d = disney_fake();
        let show = d.order.iter().map(|id| &d.titles[id]).find(|t| t.item.kind == Kind::Show && t.item.id != SHOWKIND).unwrap().item.clone();
        let id = show.id.clone();
        let mut m = disney_details(show, now);
        let key = TitleKey::new(ServiceId::Disney, id.clone());
        reply_to(&mut m, |j| matches!(j, Job::Details(_)), details_as(&d, &id, Kind::Movie), now);
        reply_to(&mut m, |j| matches!(j, Job::Seasons(_)), run_job(&d, &Job::Seasons(key)), now);
        let dd = m.details.as_ref().unwrap();
        assert!(dd.seasons.is_empty() && dd.seasons_load.is_none() && dd.ep_load.is_none());
        assert!(jobs(&m).is_empty(), "no episodes asked: {:?}", m.out);
    }

    /// T3: card movie, details unknown: the kind stays, no seasons asked.
    #[test]
    fn showkind_details_unknown_keeps_card() {
        let now = Instant::now();
        let d = disney_fake();
        let mut m = disney_details(showkind_card(&d), now);
        reply_to(&mut m, |j| matches!(j, Job::Details(_)), details_as(&d, SHOWKIND, Kind::Unknown), now);
        assert_eq!(m.details.as_ref().unwrap().item.kind, Kind::Movie);
        assert_eq!(m.details.as_ref().unwrap().seasons_load, None);
        assert!(jobs(&m).is_empty(), "{:?}", m.out);
        assert!(!m.logs.iter().any(|l| l.contains("(card=")), "{:?}", m.logs);
    }

    /// T4: card movie, details show, but the user went back and opened another title first:
    /// the old reply changes nothing and asks no seasons.
    #[test]
    fn showkind_stale_details_reply() {
        let now = Instant::now();
        let d = disney_fake();
        let mut m = disney_details(showkind_card(&d), now);
        let (old, pgen) = m.out.remove(0);
        m.back(now);
        let other = d.order.iter().map(|id| &d.titles[id]).find(|t| t.item.kind == Kind::Movie && t.item.id != SHOWKIND).unwrap().item.clone();
        let other_id = other.id.clone();
        m.open_details(ServiceId::Disney, other, now);
        let before = jobs(&m);
        let reply = run_job(&d, &old);
        m.apply(Done { job: old, pgen, reply }, now);
        let dd = m.details.as_ref().unwrap();
        assert_eq!((dd.key.id.as_str(), dd.item.kind, dd.load.clone()), (other_id.as_str(), Kind::Movie, Load::Loading));
        assert_eq!(jobs(&m), before, "no seasons asked");
        assert!(!m.logs.iter().any(|l| l.contains("(card=")), "{:?}", m.logs);
    }

    /// T5: after a re-login (`relogin_done` sets `play_when_ready`), a show whose card says
    /// movie plays once its episodes are ready, and plays the episode id.
    #[test]
    fn showkind_relogin_play_waits_for_episodes() {
        let now = Instant::now();
        let d = disney_fake();
        let mut m = disney_details(showkind_card(&d), now);
        m.play_when_ready = m.details.as_ref().map(|d| d.key.clone());
        let key = TitleKey::new(ServiceId::Disney, SHOWKIND);
        reply_to(&mut m, |j| matches!(j, Job::Details(_)), run_job(&d, &Job::Details(key)), now);
        assert!(m.play.is_none(), "not before the episodes");
        assert!(m.play_when_ready.is_some());
        settle(&mut m, &d, now);
        let play = m.play.take().expect("plays");
        assert_eq!(play.id.id, SHOWKIND_S1E1);
        assert_eq!(m.play_when_ready, None);
    }

    /// T6: Netflix (card and details kinds from the same field): the jobs are as before, no
    /// kind line.
    #[test]
    fn showkind_netflix_unchanged() {
        let now = Instant::now();
        let src = fake();
        for kind in [Kind::Movie, Kind::Show] {
            let t = src.order.iter().map(|id| &src.titles[id]).find(|t| t.item.kind == kind).unwrap().item.clone();
            let key = TitleKey::new(ServiceId::Netflix, t.id.clone());
            let mut m = Model::new(&[ServiceId::Netflix], now);
            settle(&mut m, &src, now);
            m.open_details(ServiceId::Netflix, t, now);
            let want = if kind == Kind::Show { vec![Job::Details(key.clone()), Job::Seasons(key.clone())] } else { vec![Job::Details(key.clone())] };
            assert_eq!(jobs(&m), want);
            reply_to(&mut m, |j| matches!(j, Job::Details(_)), run_job(&src, &Job::Details(key)), now);
            assert_eq!(m.details.as_ref().unwrap().item.kind, kind);
            assert_eq!(jobs(&m), want[1..], "no more jobs after the details");
            assert!(!m.logs.iter().any(|l| l.contains("(card=")), "{:?}", m.logs);
        }
    }

    /// N5: the Disney+ fake has failure windows too: `disney.<op>` in `--fake-fail` and in
    /// `config.json`; an op without a service stays the Netflix fake's.
    #[test]
    fn disney_fake_fail_windows() {
        let all: Vec<FakeFail> = ["home:0:1", "disney.search:0:60", "netflix.row:2:3"].iter().map(|s| FakeFail::parse(s).unwrap()).collect();
        let ops = |s| FakeFail::of(&all, s).into_iter().map(|f| f.op).collect::<Vec<_>>();
        assert_eq!(ops(ServiceId::Netflix), ["home", "row"]);
        assert_eq!(ops(ServiceId::Disney), ["search"]);
        assert!(FakeFail::parse("hulu.search:0:1").is_err());
        let mut d = disney_fake();
        d.fail = FakeFail::of(&all, ServiceId::Disney);
        assert_eq!(d.search("Harbor", 0), Err(CatalogError::Network));
        assert!(d.home(1, 1).is_ok());
        // config.json
        let dir = std::env::temp_dir().join(format!("nfm2-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["titles.json", "home.json", FAKE_TITLES_CARD, FAKE_TITLES_LONG, "disney-titles.json", FAKE_DISNEY_HOME] {
            std::fs::copy(fixtures().join(n), dir.join(n)).unwrap();
        }
        std::fs::write(dir.join("config.json"), r#"{"delay_ms": 7, "fail": [{"op": "disney.search", "from_s": 0, "to_s": 60}, {"op": "home", "from_s": 0, "to_s": 1}]}"#).unwrap();
        let n = FakeSource::load(&dir).unwrap();
        let d = FakeSource::load_disney(&dir).unwrap().unwrap();
        assert_eq!(n.fail, vec![FakeFail { op: "home".into(), from: Duration::ZERO, to: Duration::from_secs(1) }]);
        assert_eq!(d.fail, vec![FakeFail { op: "search".into(), from: Duration::ZERO, to: Duration::from_secs(60) }]);
        assert_eq!((n.delay, d.delay), (Duration::from_millis(7), Duration::ZERO), "delay_ms is the Netflix fake's");
        std::fs::write(dir.join("config.json"), r#"{"fail": [{"op": "hulu.home", "from_s": 0, "to_s": 1}]}"#).unwrap();
        assert!(FakeSource::load(&dir).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `inject` passes every request on outside an injection window (this test process never
    /// calls `netinject::init`; the window itself is tested in `netinject`).
    #[test]
    fn inject_passes_through() {
        let src = inject(ServiceId::Disney, Arc::new(disney_fake()));
        assert_eq!(src.search("Harbor", 0).unwrap().items.len(), 1);
        assert!(src.home(HOME_ROWS, PER_ROW).is_ok());
    }

    // ---- M5: login expired, catalog cache, re-login ----

    /// A source that is "not logged in" while `on`, else the Disney+ fake.
    struct Expiring {
        on: AtomicBool,
        inner: FakeSource,
    }

    impl Expiring {
        fn gate(&self) -> Res<()> {
            if self.on.load(Ordering::SeqCst) { Err(CatalogError::NotLoggedIn("disney")) } else { Ok(()) }
        }
    }

    impl Source for Expiring {
        fn home(&self, rows: usize, per_row: usize) -> Res<Home> {
            self.gate()?;
            self.inner.home(rows, per_row)
        }
        fn row_op(&self, old: &Row, from: u32, rows: usize, per_row: usize) -> Res<RowOutcome> {
            self.gate()?;
            self.inner.row_op(old, from, rows, per_row)
        }
        fn details(&self, id: &str) -> Res<Details> {
            self.gate()?;
            self.inner.details(id)
        }
        fn seasons(&self, show_id: &str) -> Res<Vec<Season>> {
            self.gate()?;
            self.inner.seasons(show_id)
        }
        fn episodes(&self, season_id: &str, from: u32) -> Res<Page<Episode>> {
            self.gate()?;
            self.inner.episodes(season_id, from)
        }
        fn search(&self, term: &str, from: u32) -> Res<Page<TitleRef>> {
            self.gate()?;
            self.inner.search(term, from)
        }
        fn continue_watching(&self) -> Res<Option<Row>> {
            self.gate()?;
            self.inner.continue_watching()
        }
    }

    fn m5_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("omniplay-m5-browse-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// Netflix fake and an expiring Disney+ fake, with login hooks for Disney+: the reload ends
    /// the expiry when `lift` is set; the cache is in `dir`.
    fn m5_setup(dir: &std::path::Path, lift: Arc<AtomicBool>) -> (Sources, Arc<Expiring>, Auths) {
        let d = Arc::new(Expiring { on: AtomicBool::new(true), inner: disney_fake() });
        let srcs = Sources::from([(ServiceId::Netflix, Arc::new(fake()) as Arc<dyn Source>), (ServiceId::Disney, d.clone() as Arc<dyn Source>)]);
        let (d2, cache) = (d.clone(), dir.to_path_buf());
        let auth = Auth {
            file: dir.join("login.json"),
            reload: Arc::new(move || {
                if lift.load(Ordering::SeqCst) {
                    d2.on.store(false, Ordering::SeqCst);
                }
            }),
            cache_dir: Arc::new(move || Some(cache.clone())),
        };
        (srcs, d, Auths::from([(ServiceId::Disney, auth)]))
    }

    fn settle_auth(m: &mut Model, srcs: &Sources, auth: &Auths, now: Instant) {
        while !m.out.is_empty() {
            for (job, pgen) in std::mem::take(&mut m.out) {
                let reply = run_auth_job(srcs[&job.service()].as_ref(), &job, auth.get(&job.service()));
                m.apply(Done { job, pgen, reply }, now);
            }
        }
    }

    // ---- DEF-RELOGIN-DETAIL: "not logged in" on the details page, seasons and search ----

    /// A fake whose home works and whose `details`, `seasons`, `search` say "not logged in" the
    /// first `n` times (the injection point of REQ-MSV-040 for one reply).
    struct OnceExpiring {
        inner: FakeSource,
        service: &'static str,
        left: Mutex<HashMap<&'static str, u32>>,
    }

    impl OnceExpiring {
        fn new(inner: FakeSource, service: &'static str, ops: &[(&'static str, u32)]) -> OnceExpiring {
            OnceExpiring { inner, service, left: Mutex::new(ops.iter().copied().collect()) }
        }
        fn gate(&self, op: &'static str) -> Res<()> {
            let mut l = self.left.lock().unwrap();
            match l.get_mut(op) {
                Some(n) if *n > 0 => {
                    *n -= 1;
                    Err(CatalogError::NotLoggedIn(self.service))
                }
                _ => Ok(()),
            }
        }
    }

    impl Source for OnceExpiring {
        fn home(&self, rows: usize, per_row: usize) -> Res<Home> {
            self.inner.home(rows, per_row)
        }
        fn row_op(&self, old: &Row, from: u32, rows: usize, per_row: usize) -> Res<RowOutcome> {
            self.inner.row_op(old, from, rows, per_row)
        }
        fn details(&self, id: &str) -> Res<Details> {
            self.gate("details")?;
            self.inner.details(id)
        }
        fn seasons(&self, show_id: &str) -> Res<Vec<Season>> {
            self.gate("seasons")?;
            self.inner.seasons(show_id)
        }
        fn episodes(&self, season_id: &str, from: u32) -> Res<Page<Episode>> {
            self.gate("episodes")?;
            self.inner.episodes(season_id, from)
        }
        fn search(&self, term: &str, from: u32) -> Res<Page<TitleRef>> {
            self.gate("search")?;
            self.inner.search(term, from)
        }
        fn continue_watching(&self) -> Res<Option<Row>> {
            self.inner.continue_watching()
        }
    }

    /// Both services; `ops` expire once for `service`. Login hooks that do nothing: the
    /// injection is spent by the first reply.
    fn relogin_once(service: ServiceId, ops: &[(&'static str, u32)]) -> (Sources, Auths) {
        let mk = |s: ServiceId| -> Arc<dyn Source> {
            let (inner, name) = if s == ServiceId::Netflix { (fake(), "netflix") } else { (disney_fake(), "disney") };
            Arc::new(OnceExpiring::new(inner, name, if s == service { ops } else { &[] }))
        };
        let srcs = Sources::from([(ServiceId::Netflix, mk(ServiceId::Netflix)), (ServiceId::Disney, mk(ServiceId::Disney))]);
        let dir = m5_dir("once");
        let auth = |_: ServiceId| Auth { file: dir.join("login.json"), reload: Arc::new(|| {}), cache_dir: Arc::new(|| None) };
        (srcs, Auths::from([(ServiceId::Netflix, auth(ServiceId::Netflix)), (ServiceId::Disney, auth(ServiceId::Disney))]))
    }

    fn ready_both(srcs: &Sources, auth: &Auths) -> (Model, Instant) {
        let now = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], now);
        settle_auth(&mut m, srcs, auth, now);
        (m, now)
    }

    /// The first show of `service` in the home, and its card place.
    fn show_of(m: &Model, service: ServiceId) -> (usize, usize, TitleRef) {
        for gi in m.rows_of(service) {
            for (ci, t) in m.home.rows[gi].row.items.iter().enumerate() {
                if t.kind == Kind::Show {
                    return (gi, ci, t.clone());
                }
            }
        }
        panic!("no show in the home of {service:?}");
    }

    /// AC 1, 3: the details page, and the seasons alone, say "not logged in": the re-login
    /// screen opens at once (no raw error), and a good check reads the page again.
    #[test]
    fn relogin_on_details_and_seasons() {
        for service in [ServiceId::Netflix, ServiceId::Disney] {
            for ops in [vec![("details", 1), ("seasons", 1)], vec![("seasons", 1)], vec![("details", 1)]] {
                let (srcs, auth) = relogin_once(service, &ops);
                let (mut m, now) = ready_both(&srcs, &auth);
                let (row, col, t) = show_of(&m, service);
                m.click_home(row, col, now);
                settle_auth(&mut m, &srcs, &auth, now);
                let tag = format!("{service:?} {ops:?}");
                let r = m.relogin.clone().unwrap_or_else(|| panic!("{tag}: no screen: {:?}", m.logs));
                assert_eq!((r.service, r.from, r.checking), (service, ReloginFrom::Details, false), "{tag}");
                assert_eq!(m.page(), PageKind::Details, "{tag}");
                let d = m.details.as_ref().unwrap();
                assert!(!matches!(d.load, Load::Failed(_)) && !matches!(d.seasons_load, Some(Load::Failed(_))), "{tag}: no raw error");
                assert!(m.logs.iter().any(|l| l.contains(&format!("login expired service={}", service.name()))), "{tag}");
                // A good check: back on the same details page, read again.
                m.relogin_check("button", now);
                settle_auth(&mut m, &srcs, &auth, now);
                assert_eq!(m.relogin, None, "{tag}");
                assert_eq!(m.page(), PageKind::Details, "{tag}");
                let d = m.details.as_ref().unwrap();
                assert_eq!(d.key, key(service, &t.id), "{tag}");
                assert_eq!(d.load, Load::Ready, "{tag}");
                assert_eq!(d.seasons_load, Some(Load::Ready), "{tag}");
                assert_eq!(d.ep_load, Some(Load::Ready), "{tag}");
                assert!(m.logs.iter().any(|l| l.contains("relogin reload details")), "{tag}");
                assert!(m.logs.iter().any(|l| l.contains("relogin ok")), "{tag}");
            }
        }
    }

    /// AC 4: cancel closes the screen and the details page; the home is back, the focus on the
    /// card that was opened.
    #[test]
    fn relogin_on_details_cancel_goes_back() {
        for service in [ServiceId::Netflix, ServiceId::Disney] {
            let (srcs, auth) = relogin_once(service, &[("details", 1), ("seasons", 1)]);
            let (mut m, now) = ready_both(&srcs, &auth);
            let (row, col, _) = show_of(&m, service);
            m.click_home(row, col, now);
            settle_auth(&mut m, &srcs, &auth, now);
            assert!(m.relogin.is_some());
            m.relogin_cancel(now);
            assert_eq!(m.relogin, None);
            assert_eq!(m.page(), PageKind::Home);
            assert!(m.details.is_none());
            assert_eq!((m.home.focus, m.home.rows[row].col), (row, col));
            assert!(m.logs.iter().any(|l| l.contains("relogin cancel")));
        }
    }

    /// AC 5: another error keeps the old "載入失敗" and retry; no screen.
    #[test]
    fn details_other_error_keeps_retry() {
        let (srcs, auth) = relogin_once(ServiceId::Netflix, &[]);
        let (mut m, now) = ready_both(&srcs, &auth);
        let (row, col, _) = show_of(&m, ServiceId::Netflix);
        m.click_home(row, col, now);
        let (job, pgen) = m.out.iter().find(|(j, _)| matches!(j, Job::Details(_))).cloned().unwrap();
        m.apply(Done { job, pgen, reply: Reply::Details(Err(CatalogError::Network)) }, now);
        assert_eq!(m.relogin, None);
        assert!(matches!(m.details.as_ref().unwrap().load, Load::Failed(_)));
    }

    /// AC 1, 3: a search that says "not logged in" opens the screen; a good check searches that
    /// service again and the other group is not touched.
    #[test]
    fn relogin_on_search() {
        for service in [ServiceId::Netflix, ServiceId::Disney] {
            let (srcs, auth) = relogin_once(service, &[("search", 1)]);
            let (mut m, now) = ready_both(&srcs, &auth);
            m.open_search(now);
            m.search.cols = 5;
            m.search_edit("Harbor".into(), now);
            m.tick(now + DEBOUNCE);
            settle_auth(&mut m, &srcs, &auth, now);
            let r = m.relogin.clone().expect("screen");
            assert_eq!((r.service, r.from), (service, ReloginFrom::Search));
            m.relogin_check("mtime", now);
            settle_auth(&mut m, &srcs, &auth, now);
            assert_eq!(m.relogin, None);
            assert!(m.search.groups.iter().all(|g| g.load == Load::Ready), "{:?}", m.logs);
            // Cancel leaves the group failed.
            let (srcs, auth) = relogin_once(service, &[("search", 1)]);
            let (mut m, now) = ready_both(&srcs, &auth);
            m.open_search(now);
            m.search.cols = 5;
            m.search_edit("Harbor".into(), now);
            m.tick(now + DEBOUNCE);
            settle_auth(&mut m, &srcs, &auth, now);
            m.relogin_cancel(now);
            assert_eq!(m.page(), PageKind::Search);
            assert!(m.search.groups.iter().any(|g| g.service == service && matches!(g.load, Load::Failed(_))));
            // The group text is the fixed string, the raw error is only in the log.
            let raw = CatalogError::NotLoggedIn(service.name()).to_string();
            let g = m.search.groups.iter().find(|g| g.service == service).unwrap();
            assert_eq!(g.load, Load::Failed(RELOGIN_SEARCH_CANCELLED.into()));
            assert!(!RELOGIN_SEARCH_CANCELLED.contains(&raw));
            assert!(m.logs.iter().any(|l| l.contains(&raw)), "{:?}", m.logs);
        }
    }

    /// Both services say "not logged in" to the search: the screen is for the first; the other
    /// group fails (not loading for ever). Cancel: no group loads. A good check: the first is
    /// ready, the other is sent again by F5.
    #[test]
    fn relogin_on_search_both_services() {
        let mk = || {
            let (s0, a0) = relogin_once(ServiceId::Netflix, &[("search", 1)]);
            let (s1, _) = relogin_once(ServiceId::Disney, &[("search", 1)]);
            let srcs = Sources::from([(ServiceId::Netflix, s0[&ServiceId::Netflix].clone()), (ServiceId::Disney, s1[&ServiceId::Disney].clone())]);
            let (mut m, now) = ready_both(&srcs, &a0);
            m.open_search(now);
            m.search.cols = 5;
            m.search_edit("Harbor".into(), now);
            m.tick(now + DEBOUNCE);
            settle_auth(&mut m, &srcs, &a0, now);
            (m, srcs, a0, now)
        };
        let (mut m, _, _, now) = mk();
        assert_eq!(m.relogin.as_ref().map(|r| r.service), Some(ServiceId::Netflix));
        // The group of the screen waits under it; the other one failed.
        assert_eq!(m.search.groups[0].load, Load::Loading);
        assert!(matches!(m.search.groups[1].load, Load::Failed(_)));
        m.relogin_cancel(now);
        assert!(m.search.groups.iter().all(|g| matches!(g.load, Load::Failed(_))));
        let (mut m, srcs, auth, now) = mk();
        m.relogin_check("button", now);
        settle_auth(&mut m, &srcs, &auth, now);
        assert_eq!(m.relogin, None);
        assert_eq!(m.search.groups[0].load, Load::Ready);
        assert!(matches!(m.search.groups[1].load, Load::Failed(_)));
        m.retry("f5", now);
        settle_auth(&mut m, &srcs, &auth, now);
        assert!(m.search.groups.iter().all(|g| g.load == Load::Ready));
    }

    /// A good re-login clears the failed card details of the service: the card reads again.
    #[test]
    fn relogin_ok_clears_failed_card_meta() {
        let (srcs, auth) = relogin_once(ServiceId::Netflix, &[("details", 1)]);
        let (mut m, now) = ready_both(&srcs, &auth);
        let (row, col, t) = show_of(&m, ServiceId::Netflix);
        let k = key(ServiceId::Netflix, &t.id);
        m.want_card_details(ServiceId::Netflix, &t.id, now);
        settle_auth(&mut m, &srcs, &auth, now);
        assert!(matches!(m.card_meta.get(&k), Some(Meta::Failed)));
        m.open_relogin(ServiceId::Netflix, None, now);
        m.relogin_check("button", now);
        settle_auth(&mut m, &srcs, &auth, now);
        assert_eq!(m.relogin, None);
        assert!(!m.card_meta.contains_key(&k));
        m.want_card_details(ServiceId::Netflix, &t.id, now);
        settle_auth(&mut m, &srcs, &auth, now);
        assert!(matches!(m.card_meta.get(&k), Some(Meta::Ready(_))));
        let _ = (row, col);
    }

    /// DEF-CARD-RELOGIN AC 1: the details read of an open card says "not logged in": the screen
    /// opens at once, from the card, and the log says so. The card has no meta.
    #[test]
    fn card_details_not_logged_in_opens_screen() {
        let (srcs, auth) = relogin_once(ServiceId::Netflix, &[("details", 2)]);
        let (mut m, now) = ready_both(&srcs, &auth);
        let (_, _, t) = show_of(&m, ServiceId::Netflix);
        let k = key(ServiceId::Netflix, &t.id);
        m.want_card_details(ServiceId::Netflix, &t.id, now);
        settle_auth(&mut m, &srcs, &auth, now);
        let r = m.relogin.as_ref().expect("the screen");
        assert_eq!((r.service, r.from), (ServiceId::Netflix, ReloginFrom::Card));
        assert!(matches!(m.card_meta.get(&k), Some(Meta::Failed)));
        assert!(m.logs.iter().any(|l| l.contains("card details login expired")));
        assert!(m.logs.iter().any(|l| l.contains(&format!("relogin open service=netflix id={} from=Card", t.id))));
        assert!(m.expired(ServiceId::Netflix).is_some());
        assert!(!m.take_card_close());
    }

    /// DEF-CARD-RELOGIN-LATE AC 1, 2: the reply comes after the card closed or moved to another
    /// card: no screen, no card close; the service is expired, so a click opens the screen.
    #[test]
    fn card_details_late_reply_opens_no_screen() {
        for other in [false, true] {
            let (srcs, auth) = relogin_once(ServiceId::Netflix, &[("details", 2)]);
            let (mut m, now) = ready_both(&srcs, &auth);
            let (_, _, t) = show_of(&m, ServiceId::Netflix);
            m.want_card_details(ServiceId::Netflix, &t.id, now);
            m.card_open = other.then(|| key(ServiceId::Netflix, "other"));
            settle_auth(&mut m, &srcs, &auth, now);
            assert_eq!(m.relogin, None, "other={other}");
            assert!(!m.take_card_close());
            assert!(m.expired(ServiceId::Netflix).is_some());
            assert!(m.logs.iter().any(|l| l.contains("login expired late")));
            // The next click on a title of the service opens the screen.
            let h = m.home.focus;
            m.click_home(h, 0, now);
            let r = m.relogin.as_ref().expect("screen");
            assert_eq!(r.from, ReloginFrom::Home);
        }
    }

    /// DEF-CARD-RELOGIN AC 2: a good check closes the screen and the card (it expands again and
    /// reads its details); no play starts and the page stays the home.
    #[test]
    fn card_relogin_ok_reexpands() {
        let (srcs, auth) = relogin_once(ServiceId::Netflix, &[("details", 1)]);
        let (mut m, now) = ready_both(&srcs, &auth);
        let (_, _, t) = show_of(&m, ServiceId::Netflix);
        let k = key(ServiceId::Netflix, &t.id);
        m.want_card_details(ServiceId::Netflix, &t.id, now);
        settle_auth(&mut m, &srcs, &auth, now);
        assert!(m.relogin.is_some());
        m.relogin_check("button", now);
        settle_auth(&mut m, &srcs, &auth, now);
        assert_eq!(m.relogin, None);
        assert!(m.take_card_close(), "the card closes and opens again");
        assert!(!m.card_meta.contains_key(&k), "the failed read is cleared");
        assert!(m.play.is_none() && m.page() == PageKind::Home);
        m.want_card_details(ServiceId::Netflix, &t.id, now);
        settle_auth(&mut m, &srcs, &auth, now);
        assert!(matches!(m.card_meta.get(&k), Some(Meta::Ready(_))));
    }

    /// DEF-CARD-RELOGIN AC 2: cancel closes the screen and the card, on the home, with no raw
    /// error text in the state.
    #[test]
    fn card_relogin_cancel_closes_card() {
        let (srcs, auth) = relogin_once(ServiceId::Netflix, &[("details", 2)]);
        let (mut m, now) = ready_both(&srcs, &auth);
        let (_, _, t) = show_of(&m, ServiceId::Netflix);
        m.want_card_details(ServiceId::Netflix, &t.id, now);
        settle_auth(&mut m, &srcs, &auth, now);
        assert!(m.relogin.is_some());
        m.relogin_cancel(now);
        assert_eq!(m.relogin, None);
        assert!(m.take_card_close());
        assert_eq!(m.page(), PageKind::Home);
        assert!(m.logs.iter().any(|l| l.contains("relogin cancel service=netflix")));
    }

    /// REQ-MSV-040: a cache not older than 7 days: the section lists the cached titles and is
    /// expired with the cache fetch time. Netflix is not changed. Older than 7 days, or no
    /// cache: no rows, only the prompt.
    #[test]
    fn expired_section_from_cache() {
        let dir = m5_dir("cache");
        let (srcs, _d, auth) = m5_setup(&dir, Arc::new(AtomicBool::new(false)));
        let home = disney_fake().home(HOME_ROWS, PER_ROW).unwrap();
        let now_s = catalog_cache::unix_now();
        catalog_cache::write_at(&dir, &home, now_s - 3600).unwrap();
        let now = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], now);
        settle_auth(&mut m, &srcs, &auth, now);
        let nf = titles_of(&m, ServiceId::Netflix);
        assert!(!nf.is_empty());
        assert_eq!(m.expired(ServiceId::Netflix), None);
        assert_eq!(m.expired(ServiceId::Disney), Some(Expired { fetched: Some(now_s - 3600) }));
        let want: Vec<String> = home.rows.iter().flat_map(|r| r.items.iter().map(|t| t.title.clone())).collect();
        assert_eq!(titles_of(&m, ServiceId::Disney), want);
        assert!(m.logs.iter().any(|l| l.contains("section=disney expired service=disney") && l.contains(&format!("fetched={}", now_s - 3600))), "{:?}", m.logs);
        // 8 days old: prompt only.
        catalog_cache::write_at(&dir, &home, now_s - 8 * 24 * 3600).unwrap();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], now);
        settle_auth(&mut m, &srcs, &auth, now);
        assert_eq!(m.expired(ServiceId::Disney), Some(Expired { fetched: None }));
        assert!(titles_of(&m, ServiceId::Disney).is_empty());
        assert_eq!(titles_of(&m, ServiceId::Netflix), nf);
        // No cache: the same.
        std::fs::remove_file(dir.join(catalog_cache::FILE)).unwrap();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], now);
        settle_auth(&mut m, &srcs, &auth, now);
        assert_eq!(m.expired(ServiceId::Disney), Some(Expired { fetched: None }));
        // Without login hooks a not-logged-in home stays an error (as before M5).
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], now);
        settle_all(&mut m, &srcs, now);
        assert_eq!(m.expired(ServiceId::Disney), None);
        assert!(matches!(m.home.sections[1].load, Load::Failed(_)));
    }

    /// REQ-MSV-041～043: a cached title opens the re-login screen (no details request). Cancel
    /// goes back. A check while still expired keeps the screen; after the reload ends the
    /// expiry, the section shows the new home, the screen closes, and the title opens and plays.
    #[test]
    fn relogin_flow() {
        let dir = m5_dir("flow");
        let lift = Arc::new(AtomicBool::new(false));
        let (srcs, d, auth) = m5_setup(&dir, lift.clone());
        catalog_cache::write_at(&dir, &disney_fake().home(HOME_ROWS, PER_ROW).unwrap(), catalog_cache::unix_now()).unwrap();
        let now = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], now);
        settle_auth(&mut m, &srcs, &auth, now);
        let first = m.rows_of(ServiceId::Disney).start;
        let picked = m.home.rows[first].row.items[0].clone();
        assert_eq!(picked.kind, Kind::Unknown);
        m.click_home(first, 0, now);
        assert_eq!(m.page(), PageKind::Home);
        assert!(m.out.is_empty(), "{:?}", m.out);
        let r = m.relogin.clone().unwrap();
        assert_eq!((r.service, r.title.as_ref().map(|t| t.id.clone()), r.checking), (ServiceId::Disney, Some(picked.id.clone()), false));
        // Cancel.
        m.relogin_cancel(now);
        assert_eq!(m.relogin, None);
        assert_eq!(m.page(), PageKind::Home);
        // Enter on the title: the screen again; Enter there checks.
        m.home.focus = first;
        m.enter(now);
        assert!(m.relogin.is_some());
        m.enter(now);
        assert!(m.relogin.as_ref().unwrap().checking);
        assert_eq!(m.out.iter().map(|(j, _)| j.clone()).collect::<Vec<_>>(), [Job::Relogin(ServiceId::Disney)]);
        // A second check while one runs: nothing more.
        m.relogin_check("button", now);
        assert_eq!(m.out.len(), 1);
        settle_auth(&mut m, &srcs, &auth, now);
        let r = m.relogin.clone().unwrap();
        assert_eq!((r.checking, r.status.as_str()), (false, RELOGIN_STILL));
        assert!(m.expired(ServiceId::Disney).is_some());
        // The login data was updated: the reload ends the expiry.
        lift.store(true, Ordering::SeqCst);
        m.relogin_check("mtime", now);
        // DEF-DSN-NOPLAYBACK: the app runs the profile flow again (it set `profile_wait`).
        m.profile_wait(ServiceId::Disney);
        settle_auth(&mut m, &srcs, &auth, now);
        assert!(!d.on.load(Ordering::SeqCst));
        assert_eq!(m.take_reprofile(), [ServiceId::Disney], "a successful re-login asks for the profile flow");
        assert!(m.take_reprofile().is_empty());
        assert!(m.play.is_none() && m.play_when_ready.is_some(), "the picked title waits for the profile flow");
        m.profile_settled(ServiceId::Disney);
        m.play_if_waiting(now);
        assert_eq!(m.relogin, None);
        assert_eq!(m.expired(ServiceId::Disney), None);
        assert!(m.home.rows[m.rows_of(ServiceId::Disney)].iter().all(|r| r.row.context != catalog_cache::CONTEXT));
        assert_eq!(m.page(), PageKind::Details);
        let key = TitleKey::new(ServiceId::Disney, picked.id.clone());
        assert_eq!(m.details.as_ref().unwrap().key, key);
        // The kind comes from the new home (the cache has none).
        assert_ne!(m.details.as_ref().unwrap().item.kind, Kind::Unknown);
        let play = m.play.take().expect("the picked title plays");
        assert_eq!(play.title, key);
        assert_eq!(m.play_when_ready, None);
        for l in ["relogin open service=disney", "relogin check service=disney via=enter", "relogin failed service=disney still_expired=true", "relogin check service=disney via=mtime", "relogin ok service=disney"] {
            assert!(m.logs.iter().any(|x| x.contains(l)), "{l}: {:?}", m.logs);
        }
    }

    /// No cache: Enter on a home without rows, or `L`, opens the screen of the expired service;
    /// a check that succeeds without a picked title only updates the section.
    #[test]
    fn relogin_without_title() {
        let dir = m5_dir("notitle");
        let lift = Arc::new(AtomicBool::new(true));
        let (srcs, _d, auth) = m5_setup(&dir, lift);
        let now = Instant::now();
        let mut m = Model::new(&[ServiceId::Disney], now);
        settle_auth(&mut m, &srcs, &auth, now);
        assert!(m.home.rows.is_empty());
        m.enter(now);
        assert_eq!(m.relogin.as_ref().map(|r| (r.service, r.title.is_none())), Some((ServiceId::Disney, true)));
        m.relogin_cancel(now);
        m.relogin_key(now);
        assert!(m.relogin.is_some());
        m.relogin_check("button", now);
        settle_auth(&mut m, &srcs, &auth, now);
        assert_eq!(m.relogin, None);
        assert_eq!(m.page(), PageKind::Home);
        assert!(m.play.is_none());
        assert!(!m.home.rows.is_empty());
        // `L` with no expired section: nothing.
        m.relogin_key(now);
        assert_eq!(m.relogin, None);
    }

    /// A fake catalog with a cache base overwrites the cache of its profile after each home (a
    /// fake without profiles: `FAKE_PROFILE`).
    #[test]
    fn fake_home_writes_cache() {
        let base = m5_dir("fakewrite");
        let mut f = disney_fake();
        f.cache_base = Some(base.clone());
        let h = f.home(HOME_ROWS, PER_ROW).unwrap();
        let dir = crate::catalog::cache_dir(&base, ServiceId::Disney, FAKE_PROFILE);
        let c = catalog_cache::read(&dir.join(catalog_cache::FILE)).unwrap();
        assert_eq!(c.home.rows.iter().map(|r| r.items.len()).sum::<usize>(), h.rows.iter().map(|r| r.items.len()).sum::<usize>());
        assert!(catalog_cache::fresh(c.fetched, catalog_cache::unix_now()));
        std::fs::remove_dir_all(&base).unwrap();
    }

    fn cached_titles(dir: &Path) -> HashSet<String> {
        let c = catalog_cache::read(&dir.join(catalog_cache::FILE)).unwrap();
        c.home.rows.iter().flat_map(|r| r.items.iter().map(|t| t.title.clone())).collect()
    }

    /// Cache per profile after a P2 switch (#205): each home goes to the cache of the current
    /// profile; the cache of the profile before is not touched. The expired view reads only the
    /// profile remembered in `services.json`, also when another profile wrote later.
    #[test]
    fn fake_cache_follows_profile_switch() {
        let base = m5_dir("fakeswitch");
        let mut f = FakeSource::load(&fixtures()).unwrap();
        f.cache_base = Some(base.clone());
        let list = f.profiles().unwrap();
        let (a, b) = (list[0].id.clone(), list.iter().skip(1).find(|p| !p.pin).unwrap().id.clone());
        let nf = ServiceId::Netflix;
        let (dir_a, dir_b) = (crate::catalog::cache_dir(&base, nf, &a), crate::catalog::cache_dir(&base, nf, &b));
        assert_eq!(f.current_profile(), a);
        let ta = home_titles(&f.home(HOME_ROWS, PER_ROW).unwrap());
        assert_eq!(cached_titles(&dir_a), ta);
        assert!(!dir_b.exists());
        let before = std::fs::read(dir_a.join(catalog_cache::FILE)).unwrap();
        f.switch_profile(&b, None).unwrap();
        assert_eq!(f.current_profile(), b);
        let tb = home_titles(&f.home(HOME_ROWS, PER_ROW).unwrap());
        assert!(ta.is_disjoint(&tb));
        assert_eq!(cached_titles(&dir_b), tb, "the new profile's cache");
        assert_eq!(std::fs::read(dir_a.join(catalog_cache::FILE)).unwrap(), before, "the profile before is untouched");
        // A failed switch (wrong PIN) keeps the profile: the next home goes to the same cache.
        let locked = list.iter().find(|p| p.pin).unwrap();
        assert_eq!(f.switch_profile(&locked.id, None), Err(ProfileError::WrongPin));
        f.home(HOME_ROWS, PER_ROW).unwrap();
        assert!(!crate::catalog::cache_dir(&base, nf, &locked.id).exists());
        // Expired view: profile A is remembered (its cache is older than B's): A's titles.
        let services = base.join("services.json");
        let mut cfg = crate::svcconfig::ServicesConfig::default();
        cfg.set_profile(nf, &a);
        cfg.save(&services).unwrap();
        let dir = catalog_cache::remembered_dir(&base, nf, &services);
        assert_eq!(dir.as_deref(), Some(dir_a.as_path()));
        let c = catalog_cache::load(nf, dir, catalog_cache::unix_now()).unwrap();
        assert_eq!(c.home.rows.iter().flat_map(|r| r.items.iter().map(|t| t.title.clone())).collect::<HashSet<_>>(), ta);
        std::fs::remove_dir_all(&base).unwrap();
    }

    // ---- P2: profiles ----

    /// The fixture's fake profiles: (id, PIN).
    fn fixture_profiles() -> Vec<(String, Option<String>)> {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(fixtures().join(FAKE_PROFILES)).unwrap()).unwrap();
        v["profiles"].as_array().unwrap().iter().map(|p| (p["id"].as_str().unwrap().to_string(), p["pin"].as_str().map(str::to_string))).collect()
    }

    fn home_titles(h: &Home) -> HashSet<String> {
        h.rows.iter().flat_map(|r| r.items.iter().map(|t| t.title.clone())).collect()
    }

    /// The first title of `from` in alphabetical order that is not a part of another title of
    /// `others` (search matches a part of a title, case-insensitive). A fixed pick keeps the
    /// test the same on each run (`HashSet` order changes).
    fn unique_title(from: &HashSet<String>, others: &HashSet<String>) -> String {
        let mut sorted: Vec<&String> = from.iter().collect();
        sorted.sort();
        sorted
            .into_iter()
            .find(|t| {
                let low = t.to_lowercase();
                !others.iter().any(|o| o != *t && o.to_lowercase().contains(&low))
            })
            .unwrap_or_else(|| panic!("each title is a part of another title: the fixture must change"))
            .clone()
    }

    /// The Netflix fake switches its home with the profile; rows of the home before answer
    /// StaleRow; a PIN profile needs the fixture PIN; search of a later profile finds only the
    /// titles of its home. The Disney+ fake has no profiles.
    #[test]
    fn fake_profiles_switch_home() {
        let src = fake();
        let list = src.profiles().unwrap();
        let ids = fixture_profiles();
        assert_eq!(list.iter().map(|p| p.id.clone()).collect::<Vec<_>>(), ids.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>());
        assert!(list.len() >= 2 && list.iter().any(|p| p.pin) && list.iter().any(|p| p.kids));
        assert_eq!(disney_fake().profiles(), Err(ProfileError::Unsupported));
        let h0 = src.home(HOME_ROWS, PER_ROW).unwrap();
        // Before any switch: the home of main (home.json).
        assert_eq!(h0.rows.len(), FakeSource::load(&fixtures()).unwrap().row_count());
        let t0 = home_titles(&h0);
        let free = list.iter().skip(1).find(|p| !p.pin).unwrap();
        src.switch_profile(&free.id, None).unwrap();
        assert!(matches!(src.row_op(&h0.rows[0], PER_ROW as u32, HOME_ROWS, PER_ROW), Err(CatalogError::StaleRow)));
        let h1 = src.home(HOME_ROWS, PER_ROW).unwrap();
        let t1 = home_titles(&h1);
        assert!(!t1.is_empty() && t0.is_disjoint(&t1), "no title of the profile before");
        assert!(src.row_op(&h1.rows[0], 0, HOME_ROWS, PER_ROW).is_ok());
        let any0 = unique_title(&t0, &t0.union(&t1).cloned().collect());
        assert!(src.search(&any0, 0).unwrap().items.is_empty(), "search of a later profile: its own titles only");
        let any1 = unique_title(&t1, &t1);
        assert_eq!(src.search(&any1, 0).unwrap().items.len(), 1);
        let (pi, pin) = ids.iter().enumerate().find_map(|(i, (_, p))| p.clone().map(|p| (i, p))).unwrap();
        assert_eq!(src.switch_profile(&ids[pi].0, None), Err(ProfileError::WrongPin));
        let wrong: String = pin.chars().map(|c| if c == '1' { '2' } else { '1' }).collect();
        assert_eq!(src.switch_profile(&ids[pi].0, Some(Secret::new(wrong))), Err(ProfileError::WrongPin));
        assert_eq!(home_titles(&src.home(HOME_ROWS, PER_ROW).unwrap()), t1, "a wrong PIN switches nothing");
        src.switch_profile(&ids[pi].0, Some(Secret::new(pin))).unwrap();
        assert!(home_titles(&src.home(HOME_ROWS, PER_ROW).unwrap()).is_disjoint(&t1));
        assert!(src.switch_profile("NO-SUCH-PROFILE", None).is_err());
        // The injection wrapper (M2) passes the profile calls on.
        let wrapped = inject(ServiceId::Netflix, Arc::new(fake()));
        assert_eq!(wrapped.profiles(), fake().profiles());
        assert_eq!(wrapped.switch_profile(&ids[pi].0, None), Err(ProfileError::WrongPin));
        assert!(wrapped.switch_profile(&free.id, None).is_ok());
        assert_eq!(home_titles(&wrapped.home(HOME_ROWS, PER_ROW).unwrap()), t1, "the switch reached the inner source");
    }

    /// Held sections load only at `load_service` (P2: after the profile is set).
    #[test]
    fn held_sections_wait() {
        let now = Instant::now();
        let mut m = Model::held(&[ServiceId::Netflix, ServiceId::Disney], &[ServiceId::Netflix], now);
        assert_eq!(m.out.iter().map(|(j, _)| j.clone()).collect::<Vec<_>>(), vec![Job::Home(ServiceId::Disney)]);
        let srcs = both();
        settle_all(&mut m, &srcs, now);
        assert!(m.rows_of(ServiceId::Netflix).is_empty());
        assert_eq!(m.home.sections[0].load, Load::Loading);
        m.load_service(ServiceId::Netflix, now);
        settle_all(&mut m, &srcs, now);
        assert!(!m.rows_of(ServiceId::Netflix).is_empty());
        // `new` holds nothing (main behaviour).
        let m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], now);
        assert_eq!(m.out.len(), 2);
    }

    /// REQ-PRF-013, REQ-PRF-032 (browse cache key): a switch changes the home and search keys
    /// of that service only; a reply for the profile before is dropped; the section and the
    /// search group get the new profile's data; the other service keeps its section.
    #[test]
    fn profile_change_drops_old_profile_data() {
        let now = Instant::now();
        let srcs = both();
        let (nf, dn) = (ServiceId::Netflix, ServiceId::Disney);
        let mut m = Model::new(&[nf, dn], now);
        settle_all(&mut m, &srcs, now);
        let (nf0, dn0) = (titles_of(&m, nf), titles_of(&m, dn));
        // A search in both services, still shown on the search page.
        m.open_search(now);
        m.search_edit("片".into(), now);
        m.tick(now + DEBOUNCE);
        settle_all(&mut m, &srcs, now);
        let groups0: Vec<usize> = m.search.groups.iter().map(|g| g.results.len()).collect();
        let keys = |m: &Model| [m.generation((Slot::Home, Some(nf))), m.generation((Slot::Search, Some(nf))), m.generation((Slot::Home, Some(dn))), m.generation((Slot::Search, Some(dn)))];
        let k0 = keys(&m);
        // Replies of the old profile, sent before the switch.
        let old_home = Done { job: Job::Home(nf), pgen: k0[0], reply: run_job(srcs[&nf].as_ref(), &Job::Home(nf)) };
        let term = m.search.sent.clone().unwrap();
        let old_search = Done { job: Job::Search { service: nf, term: term.clone() }, pgen: k0[1], reply: run_job(srcs[&nf].as_ref(), &Job::Search { service: nf, term }) };
        let list = srcs[&nf].profiles().unwrap();
        let free = list.iter().skip(1).find(|p| !p.pin).unwrap();
        srcs[&nf].switch_profile(&free.id, None).unwrap();
        m.profile_changed(nf, now);
        let k1 = keys(&m);
        assert_ne!(k1[0], k0[0], "home key of the switched service changes");
        assert_ne!(k1[1], k0[1], "search key of the switched service changes");
        assert_eq!((k1[2], k1[3]), (k0[2], k0[3]), "the other service keeps its keys");
        assert!(m.rows_of(nf).is_empty(), "rows of the profile before are gone at once");
        assert_eq!(titles_of(&m, dn), dn0);
        m.apply(old_home, now);
        m.apply(old_search, now);
        assert!(m.rows_of(nf).is_empty(), "old home reply dropped");
        assert_eq!(m.search.groups[0].load, Load::Loading, "old search reply dropped");
        settle_all(&mut m, &srcs, now);
        let nf1 = titles_of(&m, nf);
        assert!(!nf1.is_empty());
        assert!(nf1.iter().all(|t| !nf0.contains(t)), "no title of the profile before");
        assert_eq!(titles_of(&m, dn), dn0);
        assert_eq!(m.search.groups[1].results.len(), groups0[1], "the other group is unchanged");
        assert!(m.search.groups[0].results.iter().all(|t| !nf0.contains(&t.title)));
    }

    /// M6, REQ-MSV-050: removing a service drops its section and rows; home, row and search
    /// replies that come later are dropped; the other section and the focus on it stay.
    #[test]
    fn remove_service_drops_late_replies() {
        let t = Instant::now();
        let srcs = both();
        let (nf, ds) = (ServiceId::Netflix, ServiceId::Disney);
        let mut m = Model::new(&[nf, ds], t);
        m.home.vis_cols = 5;
        m.home.view_h = VIEW_H;
        let jobs = std::mem::take(&mut m.out);
        // Netflix home in flight; Disney+ ready.
        let (nf_job, ds_job) = (jobs[0].clone(), jobs[1].clone());
        let reply = run_job(srcs[&ds].as_ref(), &ds_job.0);
        m.apply(Done { job: ds_job.0, pgen: ds_job.1, reply }, t);
        let ds_rows = m.home.rows.len();
        m.move_focus(Dir::Down, t);
        let focused = m.home.rows[m.home.focus].row.name.clone();
        m.remove_service(nf, t);
        assert_eq!(m.home.sections.iter().map(|s| s.service).collect::<Vec<_>>(), [ds]);
        let reply = run_job(srcs[&nf].as_ref(), &nf_job.0);
        m.apply(Done { job: nf_job.0, pgen: nf_job.1, reply }, t);
        assert_eq!(m.home.rows.len(), ds_rows, "late Netflix home dropped");
        assert!(m.home.rows.iter().all(|r| r.service == ds));
        assert!(m.logs.iter().any(|l| l.contains("drop stale Home")));
        assert_eq!(m.home.rows[m.home.focus].row.name, focused);
        m.remove_service(ds, t);
        assert!(m.home.sections.is_empty() && m.home.rows.is_empty());
        // A Netflix row page in flight, then Netflix removed: dropped too.
        let mut m2 = Model::new(&[nf, ds], t);
        m2.home.vis_cols = 5;
        settle_all(&mut m2, &srcs, t);
        let i = (0..m2.home.rows.len()).find(|&i| m2.home.rows[i].service == nf && m2.home.rows[i].next.is_some()).expect("a Netflix row with more");
        m2.home.rows[i].left = m2.home.rows[i].row.items.len();
        m2.maybe_more(i, t);
        let (row_job, row_pgen) = m2.out.pop().expect("row job");
        assert!(matches!(row_job, Job::Row { .. }));
        m2.remove_service(nf, t);
        let n = m2.home.rows.len();
        assert!(m2.home.rows.iter().all(|r| r.service == ds));
        let reply = run_job(srcs[&nf].as_ref(), &row_job);
        m2.apply(Done { job: row_job, pgen: row_pgen, reply }, t);
        assert_eq!(m2.home.rows.len(), n);
        assert!(m2.logs.iter().any(|l| l.contains("drop stale Home")), "the row reply has the home generation");
        // Search with no service: no request, no error.
        m.open_search(t);
        m.search_edit("river".into(), t);
        m.tick(t + DEBOUNCE);
        assert!(m.out.is_empty());
        assert!(!m.any_failed());
        m.back(t);
        assert!(!m.failed());
        assert!(m.logs.iter().any(|l| l.contains("section=disney removed")));
    }

    /// M6: a search reply of a removed service is dropped; adding it back puts its section in
    /// its place, loading until `load_service`.
    #[test]
    fn remove_service_search_and_add_back() {
        let t = Instant::now();
        let srcs = both();
        let (nf, ds) = (ServiceId::Netflix, ServiceId::Disney);
        let mut m = Model::new(&[nf, ds], t);
        settle_all(&mut m, &srcs, t);
        m.open_search(t);
        m.search_edit("海風".into(), t);
        m.tick(t + DEBOUNCE);
        let jobs = std::mem::take(&mut m.out);
        assert_eq!(jobs.len(), 2);
        m.remove_service(ds, t);
        assert_eq!(m.search.groups.iter().map(|g| g.service).collect::<Vec<_>>(), [nf]);
        for (job, pgen) in jobs {
            let reply = run_job(srcs[&job.service()].as_ref(), &job);
            m.apply(Done { job, pgen, reply }, t);
        }
        assert_eq!(m.search.groups.len(), 1);
        assert_eq!(m.search.groups[0].load, Load::Ready);
        assert!(m.logs.iter().any(|l| l.contains("drop stale Search")));
        m.back(t);
        // Add back: the section is back after Netflix, loading; no request until load_service.
        m.add_service(ds, t);
        m.add_service(ds, t);
        assert_eq!(m.home.sections.iter().map(|s| s.service).collect::<Vec<_>>(), [nf, ds]);
        assert_eq!(m.home.sections[1].load, Load::Loading);
        assert!(m.out.is_empty());
        m.load_service(ds, t);
        settle_all(&mut m, &srcs, t);
        assert_eq!(m.home.sections[1].load, Load::Ready);
        assert_eq!(m.rows_of(ds).len(), 4);
        // A search now goes to both again.
        m.open_search(t);
        m.search_edit("海風".into(), t);
        m.tick(t + DEBOUNCE);
        assert_eq!(m.out.len(), 2);
    }

    /// M6: the waiting jobs of a removed service go; the other service's stay.
    #[test]
    fn loader_drops_waiting_jobs_of_removed_service() {
        let (gate_tx, gate_rx) = mpsc::channel::<()>();
        struct Slow(Mutex<mpsc::Receiver<()>>);
        impl Source for Slow {
            fn home(&self, _: usize, _: usize) -> Res<Home> {
                let _ = self.0.lock().unwrap().recv();
                Err(CatalogError::Network)
            }
            fn row_op(&self, _: &Row, _: u32, _: usize, _: usize) -> Res<RowOutcome> {
                Err(CatalogError::Network)
            }
            fn details(&self, _: &str) -> Res<Details> {
                Err(CatalogError::Network)
            }
            fn seasons(&self, _: &str) -> Res<Vec<Season>> {
                Err(CatalogError::Network)
            }
            fn episodes(&self, _: &str, _: u32) -> Res<Page<Episode>> {
                Err(CatalogError::Network)
            }
            fn search(&self, _: &str, _: u32) -> Res<Page<TitleRef>> {
                Err(CatalogError::Network)
            }
            fn continue_watching(&self) -> Res<Option<Row>> {
                Ok(None)
            }
        }
        let slow: Arc<dyn Source> = Arc::new(Slow(Mutex::new(gate_rx)));
        let mut srcs = Sources::new();
        srcs.insert(ServiceId::Netflix, slow.clone());
        srcs.insert(ServiceId::Disney, slow);
        let mut l = Loader::new(srcs, Arc::new(|| {}));
        l.submit(Job::Home(ServiceId::Netflix), 1);
        l.submit(Job::Home(ServiceId::Disney), 1);
        l.submit(Job::Home(ServiceId::Netflix), 2);
        l.submit(Job::Home(ServiceId::Disney), 2);
        assert_eq!(l.waiting(), 2);
        l.drop_service(ServiceId::Disney);
        assert_eq!(l.waiting(), 1);
        drop(gate_tx);
        let end = Instant::now() + Duration::from_secs(10);
        let mut got = Vec::new();
        while got.len() < 3 {
            assert!(Instant::now() < end, "replies did not come");
            got.extend(l.poll().into_iter().map(|d| (d.job, d.pgen)));
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(50));
        got.extend(l.poll().into_iter().map(|d| (d.job, d.pgen)));
        got.sort_by_key(|(j, p)| (j.service(), *p));
        assert_eq!(got, [(Job::Home(ServiceId::Netflix), 1), (Job::Home(ServiceId::Netflix), 2), (Job::Home(ServiceId::Disney), 1)]);
        assert!(l.idle());
    }

    // ---- M6 with M5: add back an expired service, remove with the re-login screen open ----

    /// REQ-MSV-052: a service added back whose login is valid shows its section, no re-login
    /// screen; added back while expired, the re-login screen of M5 opens.
    #[test]
    fn add_back_expired_opens_relogin() {
        let dir = m5_dir("m6-add");
        let (srcs, d, auth) = m5_setup(&dir, Arc::new(AtomicBool::new(false)));
        let t = Instant::now();
        let (nf, ds) = (ServiceId::Netflix, ServiceId::Disney);
        // Valid login: no screen.
        d.on.store(false, Ordering::SeqCst);
        let mut m = Model::new(&[nf, ds], t);
        settle_auth(&mut m, &srcs, &auth, t);
        m.remove_service(ds, t);
        m.add_service(ds, t);
        m.load_service(ds, t);
        settle_auth(&mut m, &srcs, &auth, t);
        assert_eq!(m.expired(ds), None);
        assert!(m.relogin.is_none());
        assert_eq!(m.rows_of(ds).len(), 4);
        // Expired: removed, added back, the re-login screen.
        d.on.store(true, Ordering::SeqCst);
        m.remove_service(ds, t);
        m.add_service(ds, t);
        m.load_service(ds, t);
        settle_auth(&mut m, &srcs, &auth, t);
        assert!(m.expired(ds).is_some());
        assert_eq!(m.relogin.as_ref().map(|r| r.service), Some(ds));
        assert!(m.logs.iter().any(|l| l.contains("relogin open service=disney id=-")));
        // Only the first home after the add: a later expired home opens nothing by itself.
        m.relogin_cancel(t);
        m.load_service(ds, t);
        settle_auth(&mut m, &srcs, &auth, t);
        assert!(m.relogin.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Removing a service with its re-login screen open closes the screen; a late re-login
    /// reply is dropped.
    #[test]
    fn remove_closes_relogin() {
        let dir = m5_dir("m6-remove");
        let lift = Arc::new(AtomicBool::new(true));
        let (srcs, _d, auth) = m5_setup(&dir, lift);
        let t = Instant::now();
        let (nf, ds) = (ServiceId::Netflix, ServiceId::Disney);
        let mut m = Model::new(&[nf, ds], t);
        settle_auth(&mut m, &srcs, &auth, t);
        m.relogin_key(t);
        assert_eq!(m.relogin.as_ref().map(|r| r.service), Some(ds));
        m.relogin_check("enter", t);
        let (job, pgen) = m.out.pop().expect("relogin job");
        assert_eq!(job, Job::Relogin(ds));
        m.remove_service(ds, t);
        assert!(m.relogin.is_none());
        assert!(m.logs.iter().any(|l| l.contains("relogin closed service=disney: removed")));
        let reply = run_auth_job(srcs[&ds].as_ref(), &job, auth.get(&ds));
        m.apply(Done { job, pgen, reply }, t);
        assert!(m.home.sections.iter().all(|s| s.service == nf));
        assert!(m.home.rows.iter().all(|r| r.service == nf));
        assert!(m.relogin.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The app: removing the service of the open re-login screen stops its login file check
    /// (the watch thread ends).
    #[test]
    fn remove_stops_relogin_watch() {
        let (mut app, _tx) = start_app();
        let t = Instant::now();
        let dir = m5_dir("m6-watch");
        std::fs::create_dir_all(&dir).unwrap();
        let nf = ServiceId::Netflix;
        app.model.open_relogin(nf, None, t);
        app.watch = Some(Watch::start(nf, dir.join("login.json"), Duration::from_millis(20), Arc::new(|| {})));
        let t0 = Instant::now();
        app.apply_change(Some(Change::Removed(nf)), t);
        assert!(t0.elapsed() < Duration::from_millis(500), "the watch thread ended at once");
        assert!(app.watch.is_none());
        assert!(app.model.relogin.is_none());
        assert!(app.model.home.sections.is_empty());
        assert!(app.model.logs.iter().any(|l| l.contains("relogin watch stopped service=netflix")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---- UX-CARD: current episodes of show cards ----

    fn card_logs(m: &Model, s: &str) -> usize {
        m.logs.iter().filter(|l| l.contains(s)).count()
    }

    /// Load the second page of the "continue watching" row (its 2 last items are shows without
    /// home progress, `titles-ux-card.json`). Returns the row index.
    fn cw_page2(m: &mut Model, src: &dyn Source, t: Instant) -> usize {
        let cw = m.home.rows.iter().position(|r| r.row.context == CONTINUE).unwrap();
        m.home.rows[cw].left = 15;
        m.maybe_more(cw, t);
        settle(m, src, t);
        assert_eq!(m.home.rows[cw].row.items.len(), 26);
        cw
    }

    /// REQ-UX-006, lead decision 112 supplement: the first page of "continue watching" has
    /// progress in the home data (no request); its second page has 2 shows without: one request
    /// for the page, with both ids. The show with a current episode gets its progress, the other
    /// none. Opening the card of that show sends nothing more (shared cache).
    #[test]
    fn card_current_cw_one_request_per_page() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        assert_eq!(card_logs(&m, "card current request"), 0, "first page: home data only");
        let cw = cw_page2(&mut m, &f, t);
        assert_eq!(card_logs(&m, "card current request service=netflix why=row ids=2"), 1, "{:?}", m.logs);
        assert_eq!(card_logs(&m, "card current ready service=netflix ids=2 found=1"), 1);
        let items = m.home.rows[cw].row.items.clone();
        let (a, b) = (&items[24], &items[25]);
        assert_eq!((a.id.as_str(), b.id.as_str()), ("89302", "89305"));
        // 19 of 59 minutes (S2E4 of the fixture).
        let (p, ep) = m.card_progress(ServiceId::Netflix, a, true, false);
        assert_eq!(p.map(|p| (p.1, p.2)), Some((1140, 3540)));
        assert!(ep.is_none(), "a tile shows no episode line");
        let (p, ep) = m.card_progress(ServiceId::Netflix, a, true, true);
        assert_eq!(p.map(|p| (p.1, p.2)), Some((1140, 3540)));
        assert_eq!(ep.map(home::episode_text).as_deref(), Some("第 2 季第 4 集：卡片測試 2-4"));
        assert_eq!(m.card_progress(ServiceId::Netflix, b, true, true), (None, None));
        m.want_current(ServiceId::Netflix, vec!["89302".into()], "card", t);
        assert!(m.out.is_empty(), "cached: no request");
        assert_eq!(card_logs(&m, "card current request"), 1);
        // No title in the log lines.
        assert!(m.logs.iter().filter(|l| l.contains("card current")).all(|l| !l.contains("卡片測試")));
    }

    /// REQ-UX-004: a card of a show not in "continue watching" asks once; the second open uses
    /// the cache. Its tile in the other row has no bar, its open card has the episode and
    /// progress. A movie uses the home data. A new home drops the cache.
    #[test]
    fn card_current_open_once_and_home_clears() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        let row = m.home.rows.iter().position(|r| r.row.name == "卡片測試").unwrap();
        let items = m.home.rows[row].row.items.clone();
        let (movie, show, none) = (&items[0], &items[1], &items[2]);
        assert_eq!((movie.id.as_str(), show.id.as_str(), none.id.as_str()), ("89301", "89303", "89304"));
        assert_eq!(m.card_progress(ServiceId::Netflix, movie, false, false).0.map(|p| (p.1, p.2)), Some((1800, 5400)));
        assert_eq!(m.card_progress(ServiceId::Netflix, none, false, true), (None, None));
        for _ in 0..2 {
            m.want_current(ServiceId::Netflix, vec![show.id.clone()], "card", t);
            settle(&mut m, &f, t);
        }
        assert_eq!(card_logs(&m, "card current request service=netflix why=card ids=1"), 1);
        assert_eq!(m.card_progress(ServiceId::Netflix, show, false, false), (None, None), "no bar on a show tile of another row");
        let (p, ep) = m.card_progress(ServiceId::Netflix, show, false, true);
        assert_eq!(p.map(|p| (p.1, p.2)), Some((1620, 3840)));
        assert_eq!(ep.map(home::episode_text).as_deref(), Some("第 1 季第 3 集：卡片測試 1-3"));
        m.send(Job::Home(ServiceId::Netflix), true);
        settle(&mut m, &f, t);
        assert!(m.cur.is_empty(), "the home came again: no cache");
        m.want_current(ServiceId::Netflix, vec![show.id.clone()], "card", t);
        assert_eq!(m.out.len(), 1);
    }

    /// REQ-UX-004, 006: a failed request: no progress, no episode, one log line without the
    /// title; not asked again. A reply of an older home is dropped.
    #[test]
    fn card_current_failure_and_stale() {
        let mut f = fake();
        let (mut m, t) = ready_model(&f);
        f.fail = vec![FakeFail { op: "current".into(), from: Duration::ZERO, to: Duration::from_secs(3600) }];
        m.want_current(ServiceId::Netflix, vec!["89303".into()], "card", t);
        settle(&mut m, &f, t);
        assert_eq!(m.cur.get(&TitleKey::netflix(89303)), Some(&Cur::Failed));
        let fail: Vec<&String> = m.logs.iter().filter(|l| l.contains("card current failed")).collect();
        assert_eq!(fail.len(), 1);
        assert!(!fail[0].contains("卡片測試"), "{}", fail[0]);
        let show = TitleRef { id: "89303".into(), kind: Kind::Show, title: String::new(), poster: None, runtime_s: None, bookmark_s: None, logo: None };
        assert_eq!(m.card_progress(ServiceId::Netflix, &show, false, true), (None, None));
        m.want_current(ServiceId::Netflix, vec!["89303".into()], "card", t);
        assert!(m.out.is_empty());
        // Stale: asked, then the home comes again before the reply.
        f.fail.clear();
        m.want_current(ServiceId::Netflix, vec!["89302".into()], "card", t);
        let (job, pgen) = m.out.pop().unwrap();
        m.send(Job::Home(ServiceId::Netflix), true);
        settle(&mut m, &f, t);
        let reply = run_job(&f, &job);
        m.apply(Done { job, pgen, reply }, t);
        assert_eq!(m.cur.get(&TitleKey::netflix(89302)), None, "stale reply dropped");
    }

    // ---- DEF-HOVERCARD-META: rating, seasons or length, genres of the open card ----

    /// The first card line of `id` of the "卡片測試" row (`card_line_text`).
    fn card_line_of(m: &Model, id: &str) -> String {
        let row = m.home.rows.iter().position(|r| r.row.name == "卡片測試").unwrap();
        let item = m.home.rows[row].row.items.iter().find(|t| t.id == id).unwrap().clone();
        home::card_line_text(&m.card_facts(ServiceId::Netflix, &item))
    }

    /// The second card line (the genres) of `id`.
    fn card_genres_of(m: &Model, id: &str) -> String {
        let row = m.home.rows.iter().position(|r| r.row.name == "卡片測試").unwrap();
        let item = m.home.rows[row].row.items.iter().find(|t| t.id == id).unwrap().clone();
        m.card_facts(ServiceId::Netflix, &item).genres
    }

    /// Lead decision 154 (A): one `details` per title when its card opens, the second open uses
    /// the cache; shows and movies. Full data, no rating, 4 genres (3 shown). Before the reply
    /// (being read) the card keeps its text. A new home drops the cache.
    #[test]
    fn card_details_once_and_home_clears() {
        // `details` always fails: the Netflix card reads the `DetailModal`, not the details
        // (UX-HOVERCARD-NF acceptance 1).
        let mut f = fake();
        f.fail = vec![FakeFail { op: "details".into(), from: Duration::ZERO, to: Duration::from_secs(3600) }];
        let (mut m, t) = ready_model(&f);
        m.want_card_details(ServiceId::Netflix, "89302", t);
        assert_eq!(m.card_meta.get(&TitleKey::netflix(89302)), Some(&Meta::Pending));
        assert_eq!(card_line_of(&m, "89302"), "節目", "being read: the text of before");
        assert!(matches!(&m.out[..], [(Job::CardDetails(k), _)] if k.id == "89302"));
        settle(&mut m, &f, t);
        m.want_card_details(ServiceId::Netflix, "89302", t);
        assert!(m.out.is_empty(), "cached: no request");
        assert_eq!(card_logs(&m, "card details request service=netflix id=89302"), 1, "{:?}", m.logs);
        assert_eq!(card_logs(&m, "card details ready service=netflix id=89302 maturity=yes seasons=yes hd=no genres=2"), 1, "{:?}", m.logs);
        assert_eq!(card_line_of(&m, "89302"), "節目　[普遍級]　2 季");
        assert_eq!(card_genres_of(&m, "89302"), "測試冒險・測試劇情");
        for id in ["89303", "89304", "89305", "89301"] {
            m.want_card_details(ServiceId::Netflix, id, t);
        }
        settle(&mut m, &f, t);
        assert_eq!(card_line_of(&m, "89303"), "節目　[普遍級]　1 季");
        assert_eq!(card_genres_of(&m, "89303"), "測試動作・測試懸疑・測試科幻", "3 genres at most");
        assert_eq!(card_line_of(&m, "89304"), "電影　[普遍級]　1 小時 40 分鐘");
        assert_eq!(card_genres_of(&m, "89304"), "測試喜劇");
        assert_eq!(card_line_of(&m, "89305"), "節目　1 季", "no rating: left out, no blank");
        assert_eq!(card_line_of(&m, "89301"), "電影　[普遍級]　1 小時 30 分鐘");
        assert_eq!(card_genres_of(&m, "89301"), "", "no genres: no second line");
        assert_eq!(card_logs(&m, "card details request"), 5);
        // No title in the log lines.
        assert!(m.logs.iter().filter(|l| l.contains("card details")).all(|l| !l.contains("卡片測試")));
        // The details page is not touched.
        assert!(m.details.is_none() && m.page() == PageKind::Home);
        m.send(Job::Home(ServiceId::Netflix), true);
        settle(&mut m, &f, t);
        assert!(m.card_meta.is_empty(), "the home came again: no cache");
        m.want_card_details(ServiceId::Netflix, "89302", t);
        assert_eq!(m.out.len(), 1);
    }

    /// A failed read: the card keeps its text, one log line without the title, not asked again.
    /// A reply of an older home is dropped.
    #[test]
    fn card_details_failure_and_stale() {
        let mut f = fake();
        let (mut m, t) = ready_model(&f);
        f.fail = vec![FakeFail { op: "similars".into(), from: Duration::ZERO, to: Duration::from_secs(3600) }];
        m.want_card_details(ServiceId::Netflix, "89302", t);
        m.want_card_details(ServiceId::Netflix, "89304", t);
        settle(&mut m, &f, t);
        assert_eq!(m.card_meta.get(&TitleKey::netflix(89302)), Some(&Meta::Failed));
        assert_eq!(card_line_of(&m, "89302"), "節目");
        assert_eq!(card_line_of(&m, "89304"), "電影　1 小時 40 分鐘");
        let fail: Vec<&String> = m.logs.iter().filter(|l| l.contains("card details failed service=netflix id=89302")).collect();
        assert_eq!(fail.len(), 1);
        assert!(!fail[0].contains("卡片測試"), "{}", fail[0]);
        m.want_card_details(ServiceId::Netflix, "89302", t);
        assert!(m.out.is_empty(), "not asked again");
        // Stale: asked, then the home comes again before the reply.
        f.fail.clear();
        m.want_card_details(ServiceId::Netflix, "89303", t);
        let (job, pgen) = m.out.pop().unwrap();
        m.send(Job::Home(ServiceId::Netflix), true);
        settle(&mut m, &f, t);
        let reply = run_job(&f, &job);
        m.apply(Done { job, pgen, reply }, t);
        assert_eq!(m.card_meta.get(&TitleKey::netflix(89303)), None, "stale reply dropped");
    }

    /// One frame of the home card only (`App::hover_card`) with the mouse on `under`.
    fn card_pass(app: &mut App, under: Option<home::Hover>, now: Instant) {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let area = Rect::from_min_max(Pos2::new(0.0, 80.0), screen.max);
        let ctx = app.ctx.clone();
        ctx.begin_pass(egui::RawInput { screen_rect: Some(screen), ..Default::default() });
        app.hover_card(&ctx, area, under, true, now);
        let mut out = ctx.end_pass();
        out.textures_delta.clear();
    }

    /// REQ-UX-004 (4): the mouse passes over 5 cards (300 ms on each, under `CARD_WAIT`): no
    /// details read. A card that opens reads them once; it opens again after it closed: no
    /// second read. The open card shows them once they came.
    #[test]
    fn card_details_not_for_mouse_passing() {
        let (mut app, _tx) = start_app();
        settle(&mut app.model, &fake(), Instant::now());
        let row = app.model.home.rows.iter().position(|r| r.row.name == "卡片測試").unwrap();
        let items = app.model.home.rows[row].row.items.clone();
        assert!(items.len() >= 5);
        let hover = |col: usize, since: Instant| home::Hover {
            row,
            col,
            service: ServiceId::Netflix,
            item: items[col].clone(),
            cw: false,
            tile: Rect::from_min_size(Pos2::new(60.0 + 242.0 * col as f32, 300.0), Vec2::new(234.0, 132.0)),
            since,
            open: None,
            full: false,
        };
        let reads = |app: &App| app.model.out.iter().filter(|(j, _)| matches!(j, Job::CardDetails(_))).count();
        let t0 = Instant::now();
        for col in 0..5 {
            let t = at(t0, 300 * col as u64);
            for ms in [0, 100, 200, 290] {
                card_pass(&mut app, Some(hover(col, t)), at(t, ms));
            }
        }
        card_pass(&mut app, None, at(t0, 1500));
        assert_eq!(reads(&app), 0, "{:?}", app.model.logs);
        assert_eq!(card_logs(&app.model, "card open start"), 0);
        // The card of the show 89303 opens, twice.
        let show = items.iter().position(|t| t.id == "89303").unwrap();
        for k in 0..2 {
            let t = at(t0, 3000 + 2000 * k);
            for ms in [0, 200, 420, 700] {
                card_pass(&mut app, Some(hover(show, t)), at(t, ms));
            }
            card_pass(&mut app, None, at(t, 800));
            card_pass(&mut app, None, at(t, 1500));
        }
        assert_eq!(card_logs(&app.model, "card open start"), 2, "{:?}", app.model.logs);
        assert_eq!(reads(&app), 1, "{:?}", app.model.out);
        assert_eq!(card_logs(&app.model, "card details request service=netflix id=89303"), 1);
        settle(&mut app.model, &fake(), Instant::now());
        assert_eq!(card_line_of(&app.model, "89303"), "節目　[普遍級]　1 季");
        assert_eq!(card_genres_of(&app.model, "89303"), "測試動作・測試懸疑・測試科幻");
    }

    /// UX-HOVERCARD-NF (acceptance 3): a title with progress shows no rating and genres, and a
    /// show whose current episode is being read shows the text of before; without progress the
    /// card has the data.
    #[test]
    fn card_text_progress_has_no_meta() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        let row = m.home.rows.iter().position(|r| r.row.name == "卡片測試").unwrap();
        let show = m.home.rows[row].row.items.iter().find(|t| t.id == "89303").unwrap().clone();
        m.want_card_details(ServiceId::Netflix, "89303", t);
        m.want_current(ServiceId::Netflix, vec!["89303".into()], "card", t);
        assert_eq!(m.card_text(ServiceId::Netflix, &show, false), home::card_line(ServiceId::Netflix, Kind::Show, None, None), "current episode being read");
        settle(&mut m, &f, t);
        let prog = m.card_progress(ServiceId::Netflix, &show, false, true).0.is_some();
        assert!(prog, "the show has progress");
        assert_eq!(m.card_text(ServiceId::Netflix, &show, prog), home::card_line(ServiceId::Netflix, Kind::Show, None, None), "progress: no rating, no genres");
        let line = m.card_text(ServiceId::Netflix, &show, false);
        assert_eq!((line.rating.as_deref(), line.genres.as_str()), (Some("普遍級"), "測試動作・測試懸疑・測試科幻"));
    }

    /// `Job::Current` runs at once, outside the lanes: none waits for or replaces another.
    #[test]
    fn loader_current_not_queued() {
        let src: Arc<dyn Source> = Arc::new(fake());
        let mut l = Loader::new(netflix(src), Arc::new(|| {}));
        for (i, id) in ["89302", "89303", "89305"].iter().enumerate() {
            l.submit(Job::Current { service: ServiceId::Netflix, ids: vec![id.to_string()] }, i as u64);
        }
        assert_eq!(l.waiting(), 0);
        let mut got = Vec::new();
        let t0 = Instant::now();
        while got.len() < 3 && t0.elapsed() < Duration::from_secs(5) {
            got.extend(l.poll().into_iter().map(|d| (d.pgen, matches!(d.reply, Reply::Current(Ok(_))))));
            std::thread::sleep(Duration::from_millis(5));
        }
        got.sort();
        assert_eq!(got, [(0, true), (1, true), (2, true)]);
        assert!(l.idle());
    }

    /// Lead decision 112 point 3: the `NFVIEW_INJECT_NET_ERR` wrapper passes `current` on.
    #[test]
    fn injected_passes_current_on() {
        let w = inject(ServiceId::Netflix, Arc::new(fake()));
        let got = w.current(&["89303".into(), "81000".into()]).unwrap();
        assert_eq!(got.iter().map(|(id, c)| (id.as_str(), c.id.as_str(), c.number)).collect::<Vec<_>>(), [("89303", "89303103", Some(3))]);
    }

    /// DEF-PLAY-OPENS-DETAIL (lead decision 133): 播放 of a card plays a show without its
    /// details page, the episode the card shows (REQ-UX-011). The play ends on the home page as
    /// it was: focus, scroll, no details.
    #[test]
    fn direct_play_card_show() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        let row = m.home.rows.iter().position(|r| r.row.name == "卡片測試").unwrap();
        let show = m.home.rows[row].row.items[1].clone();
        m.want_current(ServiceId::Netflix, vec![show.id.clone()], "card", t);
        settle(&mut m, &f, t);
        let cur = m.card_progress(ServiceId::Netflix, &show, false, true).1.map(|e| e.id.clone()).expect("the card's episode");
        for _ in 0..6 {
            m.move_focus(Dir::Down, t);
        }
        m.move_focus(Dir::Right, t);
        let state = |m: &Model| (m.home.focus, m.home.top, m.home.rows[m.home.focus].col, m.home.rows[m.home.focus].left, m.home.head.focus);
        let before = state(&m);
        assert!(before.1 > 0, "scrolled");
        m.card_press(ServiceId::Netflix, show.clone(), home::CardHit::Play, t);
        assert!(m.direct_wait() && m.play.is_none(), "waits for the details");
        assert_eq!(m.page(), PageKind::Home);
        settle(&mut m, &f, t);
        assert_eq!((m.page(), m.stack.len()), (PageKind::Home, 1), "no details page");
        let p = m.play.take().expect("play request");
        assert_eq!((p.title.id.as_str(), p.id.id.as_str()), (show.id.as_str(), cur.as_str()));
        assert!(m.logs.iter().any(|l| l.contains(&format!("play request id={cur} title={} direct=true", show.id))), "{:?}", m.logs);
        assert!(!m.logs.iter().any(|l| l.contains("page=details open")));
        // The app started it (`play` taken): no wait now.
        assert!(!m.direct_wait());
        m.after_play(t);
        assert_eq!((m.page(), m.details.is_none(), state(&m)), (PageKind::Home, true, before));
        assert!(m.logs.iter().any(|l| l.contains(&format!("page=home back from play id={}", show.id))));
        assert!(!m.logs.iter().any(|l| l.contains("page=details back from play")));
        assert!(m.out.is_empty(), "no details read again");
    }

    /// DEF-PLAY-OPENS-DETAIL: the picture of the open card plays as 播放 (UX-CLICK-PLAY); a next
    /// episode keeps the details of a direct play (`after_play_next`).
    #[test]
    fn direct_play_picture_and_next() {
        let f = fake();
        let (mut m, t) = ready_model(&f);
        let row = m.home.rows.iter().position(|r| r.row.name == "卡片測試").unwrap();
        let show = m.home.rows[row].row.items[1].clone();
        m.card_press(ServiceId::Netflix, show.clone(), home::CardHit::Picture, t);
        settle(&mut m, &f, t);
        assert_eq!(m.page(), PageKind::Home);
        assert!(m.play.take().is_some());
        assert!(m.logs.iter().any(|l| l.contains(&format!("card picture id={}", show.id))));
        m.after_play_next(t);
        assert!(m.details.as_ref().is_some_and(|d| d.direct), "kept for the next episode");
        assert_eq!(m.page(), PageKind::Home);
        settle(&mut m, &f, t);
        // The transition ends (`transit_back`, or the play of the next one ends).
        m.after_play(t);
        assert_eq!((m.page(), m.details.is_none()), (PageKind::Home, true));
    }

    /// DEF-PLAY-OPENS-DETAIL: `Esc` while the details load: no play, nothing left. A failed
    /// load: the details page with its error (retry there).
    #[test]
    fn direct_play_cancel_and_failed() {
        let mut f = fake();
        let (mut m, t) = ready_model(&f);
        let movie = m.home.rows.iter().flat_map(|r| &r.row.items).find(|i| i.kind == Kind::Movie).unwrap().clone();
        m.card_press(ServiceId::Netflix, movie.clone(), home::CardHit::Play, t);
        assert!(m.direct_wait());
        m.direct_cancel(t);
        settle(&mut m, &f, t);
        assert_eq!((m.page(), m.details.is_none(), m.play.is_none(), m.direct_wait()), (PageKind::Home, true, true, false));
        assert!(m.logs.iter().any(|l| l.ends_with(&format!("play direct cancel id={}", movie.id))));
        f.fail.push(FakeFail::parse("details:0:3600").unwrap());
        m.card_press(ServiceId::Netflix, movie.clone(), home::CardHit::Play, t);
        settle(&mut m, &f, t);
        assert_eq!(m.page(), PageKind::Details, "the error on the details page");
        let d = m.details.as_ref().unwrap();
        assert!(matches!(d.load, Load::Failed(_)) && !d.direct);
        assert!(m.failed() && m.play.is_none() && !m.direct_wait());
        assert!(m.logs.iter().any(|l| l.contains(&format!("card play dropped id={}", movie.id))));
        // Its retry works there; the play from the page then ends back on it.
        f.fail.clear();
        m.retry("click", t);
        settle(&mut m, &f, t);
        assert_eq!(m.details.as_ref().unwrap().load, Load::Ready);
        m.after_play(t);
        assert_eq!(m.page(), PageKind::Details);
    }

    /// DEF-PLAY-OPENS-DETAIL: the loading screen shows from the press of a direct play (before
    /// the start); `Esc` cancels it and the home page comes back.
    #[test]
    fn direct_play_loading_screen_and_esc() {
        let mut app = wheel_app();
        let item = app.model.home.rows[0].row.items[0].clone();
        app.model.card_press(ServiceId::Netflix, item.clone(), home::CardHit::Play, Instant::now());
        assert!(app.starting_screen(), "the loading screen while the details load");
        let esc = Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        scroll_pass(&mut app, vec![esc], Instant::now());
        assert!(!app.starting_screen() && app.model.details.is_none() && app.model.page() == PageKind::Home);
        assert!(app.model.logs.iter().any(|l| l.contains(&format!("play direct cancel id={}", item.id))));
    }


    /// UX-CARD-ART (REQ-UX-063, 064): the card title logo of the fake. Disney+: the version
    /// without a badge when there are 2, the badged one as it is when it is the only one, none
    /// when there is no file (text). Netflix: none, whatever the file has.
    #[test]
    fn card_logo_versions() {
        let d = disney_fake();
        let logo = |id: &str| d.titles.get(id).and_then(|t| t.item.logo.clone());
        // As `load_disney`: the canonical fixture dir (Windows adds `\\?\`), then the file's path.
        let base = fixtures().canonicalize().unwrap();
        let id = |n: u32| format!("entity-00000000-0000-4000-8000-{n:012}");
        assert_eq!(logo(&id(1)).unwrap().url, base.join("logos/l0.png").to_string_lossy());
        assert_eq!(logo(&id(2)).unwrap().url, base.join("logos/l1.png").to_string_lossy(), "no badge wins");
        let only = logo(&id(3)).unwrap();
        assert_eq!(only.url, base.join("logos/l2.png").to_string_lossy());
        // As downloaded: the picture file is used as it is; the drawing keeps its ratio (home tests).
        assert!(std::fs::metadata(&only.url).unwrap().len() > 0);
        assert_ne!(std::fs::read(base.join("logos/l2.png")).unwrap(), std::fs::read(base.join("logos/l0.png")).unwrap());
        assert!(logo(&id(4)).is_none());
        // Netflix: 81000 has a `title_logo` in its file; the card has none (no version program).
        let n = fake();
        assert!(n.titles.get("81000").is_some_and(|t| t.item.logo.is_none()));
    }

    // ---- UX-RELOGIN-VISIBLE: the "登入已失效" bar ----

    fn deliver(m: &mut Model, job: Job, reply: Reply, now: Instant) {
        let pgen = m.generation(Model::gen_key(&job));
        m.apply(Done { job, pgen, reply }, now);
    }

    fn expired_lines(m: &Model, s: ServiceId) -> usize {
        m.logs.iter().filter(|l| l.contains(&format!("login expired service={} part=", s.name()))).count()
    }

    fn svc_ids(m: &Model, s: ServiceId) -> Vec<Vec<String>> {
        m.home.rows[m.rows_of(s)].iter().map(|r| r.row.items.iter().map(|t| t.id.clone()).collect()).collect()
    }

    /// REQ-MSV-040 (2), AC 2: a request of a kind that opened nothing before (card details, card
    /// current episode, row, my list) says "not logged in": the section goes to the expired state
    /// (no cache time), no screen, no request, the titles stay, one log line for the service.
    #[test]
    fn any_request_not_logged_in_marks_the_section() {
        let ds = ServiceId::Disney;
        let nli = || CatalogError::NotLoggedIn("disney");
        for part in ["card", "current", "row", "list"] {
            let (srcs, auth) = relogin_once(ds, &[]);
            let (mut m, now) = ready_both(&srcs, &auth);
            assert_eq!((m.expired(ds), m.expired(ServiceId::Netflix)), (None, None), "{part}");
            let before = svc_ids(&m, ds);
            let item = m.home.rows[m.rows_of(ds).start].row.items[0].clone();
            m.logs.clear();
            let ok = |m: &mut Model, tag: &str, screen: bool| {
                assert_eq!(m.expired(ds), Some(Expired { fetched: None }), "{tag}");
                assert_eq!(m.expired(ServiceId::Netflix), None, "{tag}");
                // Only the details read of an open card opens the screen (DEF-CARD-RELOGIN).
                assert!(m.relogin.is_some() == screen && m.out.is_empty(), "{tag}: screen only for the card, no request: {:?}", m.out);
                assert_eq!(svc_ids(m, ds), before, "{tag}: the titles stay");
                assert_eq!(expired_lines(m, ds), 1, "{tag}: {:?}", m.logs);
            };
            match part {
                "card" => {
                    // The card of this title is the open card (a late reply opens no screen).
                    m.card_open = Some(key(ds, &item.id));
                    deliver(&mut m, Job::CardDetails(key(ds, &item.id)), Reply::Card(Err(nli())), now);
                }
                "current" => deliver(&mut m, Job::Current { service: ds, ids: vec![item.id.clone()] }, Reply::Current(Err(nli())), now),
                "row" => {
                    let row = m.home.rows[m.rows_of(ds).start].row.clone();
                    deliver(&mut m, Job::Row { service: ds, index: 0, row, from: 0 }, Reply::Row(Err(nli())), now);
                    assert!(m.home.rows[m.rows_of(ds).start..m.rows_of(ds).end].iter().all(|r| !r.failed), "the row is not marked failed");
                }
                _ => deliver(&mut m, Job::List { service: ds, item: item.clone(), add: true }, Reply::List(Err(nli())), now),
            }
            ok(&mut m, part, part == "card");
            // A later request that says it again: no new line (REQ-MSV-040 (6)).
            m.card_open = Some(key(ds, "other"));
            deliver(&mut m, Job::CardDetails(key(ds, "other")), Reply::Card(Err(nli())), now);
            ok(&mut m, part, true);
        }
    }

    /// A "not logged in" of the other kinds (network, other errors) does not change the state.
    #[test]
    fn other_errors_do_not_expire() {
        let ds = ServiceId::Disney;
        let (srcs, auth) = relogin_once(ds, &[]);
        let (mut m, now) = ready_both(&srcs, &auth);
        let item = m.home.rows[m.rows_of(ds).start].row.items[0].clone();
        deliver(&mut m, Job::CardDetails(key(ds, &item.id)), Reply::Card(Err(CatalogError::Network)), now);
        assert_eq!((m.expired(ds), m.lost.len()), (None, 0));
    }

    /// The layout: an expired section has the bar under its title, with and without rows, with
    /// no status line; a section that is not expired has none.
    #[test]
    fn expired_bar_in_the_layout() {
        let ds = ServiceId::Disney;
        let (srcs, auth) = relogin_once(ds, &[]);
        let (mut m, now) = ready_both(&srcs, &auth);
        let lines = |m: &Model| home_layout(m).into_iter().collect::<Vec<_>>();
        assert!(!lines(&m).iter().any(|(l, _)| matches!(l, Line::Expired(_))));
        let before = lines(&m);
        let item = m.home.rows[m.rows_of(ds).start].row.items[0].clone();
        deliver(&mut m, Job::CardDetails(key(ds, &item.id)), Reply::Card(Err(CatalogError::NotLoggedIn("disney"))), now);
        let after = lines(&m);
        let si = m.home.sections.iter().position(|s| s.service == ds).unwrap();
        let at = after.iter().position(|(l, _)| *l == Line::Expired(si)).expect("the bar");
        assert_eq!(after[at - 1].0, Line::Title(si));
        assert!(matches!(after[at + 1].0, Line::Row(_)));
        assert_eq!(after[at + 1].1 - after[at].1, EXPIRED_BAR_H);
        assert_eq!(after.len(), before.len() + 1);
        // REQ-MSV-085: 「稍後」 takes the bar away, for this run; the other lines stay.
        m.bar_later(ds);
        assert_eq!(lines(&m).len(), before.len());
        assert!(!lines(&m).iter().any(|(l, _)| matches!(l, Line::Expired(_))));
        m.bar_later(ds);
        assert_eq!(m.bar_later, [ds]);
        m.bar_later.clear();
        // No rows (start, no cache): the bar, and no status line.
        let dir = m5_dir("barnorows");
        let (srcs, _d, auth) = m5_setup(&dir, Arc::new(AtomicBool::new(false)));
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], now);
        settle_auth(&mut m, &srcs, &auth, now);
        let si = m.home.sections.iter().position(|s| s.service == ds).unwrap();
        let l: Vec<Line> = lines(&m).into_iter().map(|(l, _)| l).collect();
        let at = l.iter().position(|x| *x == Line::Expired(si)).expect("the bar");
        assert_eq!(l[at - 1], Line::Title(si));
        assert!(!l.contains(&Line::Status(si)));
    }

    /// REQ-MSV-040 (b), AC 3: Up from the first row of the expired section puts the focus on its
    /// button; Enter opens the re-login screen of the service, without a title. Down goes back
    /// to the row. Up on the first row of a section that is not expired does not stop there.
    #[test]
    fn keyboard_reaches_the_bar_button() {
        let ds = ServiceId::Disney;
        let (srcs, auth) = relogin_once(ds, &[]);
        let (mut m, now) = ready_both(&srcs, &auth);
        let first = m.rows_of(ds).start;
        m.home.focus = first;
        assert!(!m.head_key(Dir::Up, now) || m.home.head.bar.is_none(), "not expired: no stop on a bar");
        m.home.head.focus = None;
        m.home.focus = first;
        let item = m.home.rows[first].row.items[0].clone();
        deliver(&mut m, Job::CardDetails(key(ds, &item.id)), Reply::Card(Err(CatalogError::NotLoggedIn("disney"))), now);
        m.relogin_cancel(now);
        assert!(m.head_key(Dir::Up, now));
        assert_eq!((m.home.head.bar, m.home.focus), (Some(ds), first));
        // Down: back on the row.
        assert!(m.head_key(Dir::Down, now));
        assert_eq!((m.home.head.bar, m.home.focus), (None, first));
        assert!(m.head_key(Dir::Up, now));
        m.enter(now);
        assert_eq!(m.relogin.as_ref().map(|r| (r.service, r.title.is_none(), r.from)), Some((ds, true, ReloginFrom::Home)));
        assert_eq!(m.home.head.bar, None);
        assert!(m.logs.iter().any(|l| l.contains("relogin open service=disney id=- from=Home")));
    }

    /// qa (a) of UX-RELOGIN-VISIBLE: Disney+ expired with no cache and Netflix with many rows. The
    /// Disney+ bar is the last line of the page, after the Netflix rows, in the layout once they
    /// are loaded. `Down` from the last Netflix row moves to its button and scrolls to it; `Enter`
    /// opens the re-login screen; `Up` goes back to the row. The cards show no focus while the
    /// button has it (`head.bar`).
    #[test]
    fn bar_after_many_rows_is_reached_with_the_keys() {
        let ds = ServiceId::Disney;
        let dir = m5_dir("barlast");
        let (srcs, _d, auth) = m5_setup(&dir, Arc::new(AtomicBool::new(false)));
        let now = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix, ds], now);
        settle_auth(&mut m, &srcs, &auth, now);
        m.home.view_h = 600.0;
        let nf = m.rows_of(ServiceId::Netflix);
        assert!(nf.len() >= 5, "many Netflix rows: {}", nf.len());
        assert!(m.rows_of(ds).is_empty() && m.expired(ds) == Some(Expired { fetched: None }));
        let si = m.home.sections.iter().position(|s| s.service == ds).unwrap();
        let lay = home_layout(&m);
        let (last_row_y, bar_y) = (lay.iter().rev().find(|(l, _)| matches!(l, Line::Row(_))).unwrap().1, lay.iter().find(|(l, _)| *l == Line::Expired(si)).expect("the bar in the layout").1);
        assert!(bar_y > last_row_y);
        // Down to the last Netflix row, one more Down: the button.
        m.home.focus = 0;
        for _ in 0..nf.len() {
            assert!(m.home.head.bar.is_none());
            if !m.head_key(Dir::Down, now) {
                m.move_focus(Dir::Down, now);
            }
        }
        assert_eq!((m.home.head.bar, m.home.focus), (Some(ds), nf.end - 1));
        // The bar is in view.
        let (s, v) = (m.home.scroll, m.home.view_h);
        assert!(bar_y >= s && bar_y + EXPIRED_BAR_H <= s + v + 1.0, "bar {bar_y} in view {s}..{}", s + v);
        // Down does nothing more; Up goes back to the row; Down again; Enter opens the screen.
        assert!(m.head_key(Dir::Down, now));
        assert_eq!(m.home.head.bar, Some(ds));
        assert!(m.head_key(Dir::Up, now));
        assert_eq!((m.home.head.bar, m.home.focus), (None, nf.end - 1));
        assert!(m.head_key(Dir::Down, now));
        m.enter(now);
        assert_eq!(m.relogin.as_ref().map(|r| (r.service, r.title.is_none())), Some((ds, true)));
    }

    /// REQ-MSV-043 (i): from the bar, the re-login with a good login: the bar goes, no play starts.
    #[test]
    fn relogin_from_the_bar_clears_it() {
        let ds = ServiceId::Disney;
        let dir = m5_dir("barflow");
        let lift = Arc::new(AtomicBool::new(true));
        let (srcs, d, auth) = m5_setup(&dir, lift);
        // The login is good at the start, expires later.
        d.on.store(false, Ordering::SeqCst);
        let now = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix, ds], now);
        settle_auth(&mut m, &srcs, &auth, now);
        assert_eq!(m.expired(ds), None);
        let item = m.home.rows[m.rows_of(ds).start].row.items[0].clone();
        deliver(&mut m, Job::CardDetails(key(ds, &item.id)), Reply::Card(Err(CatalogError::NotLoggedIn("disney"))), now);
        assert!(m.expired(ds).is_some());
        d.on.store(true, Ordering::SeqCst);
        m.open_relogin(ds, None, now);
        m.relogin_check("button", now);
        settle_auth(&mut m, &srcs, &auth, now);
        assert_eq!(m.expired(ds), None);
        assert!(m.relogin.is_none() && m.play.is_none() && m.lost.is_empty());
        assert_eq!(m.page(), PageKind::Home);
        assert!(m.logs.iter().any(|l| l.contains("relogin ok service=disney")));
        // A request that says "not logged in" later: the line again.
        m.logs.clear();
        deliver(&mut m, Job::CardDetails(key(ds, "again")), Reply::Card(Err(CatalogError::NotLoggedIn("disney"))), now);
        assert_eq!(expired_lines(&m, ds), 1);
    }

    /// REQ-MSV-040 (5), (j): no timer, no request for the state: the expired state comes from a
    /// reply only.
    #[test]
    fn expired_state_asks_for_nothing() {
        let ds = ServiceId::Disney;
        let (srcs, auth) = relogin_once(ds, &[]);
        let (mut m, now) = ready_both(&srcs, &auth);
        let item = m.home.rows[m.rows_of(ds).start].row.items[0].clone();
        deliver(&mut m, Job::CardDetails(key(ds, &item.id)), Reply::Card(Err(CatalogError::NotLoggedIn("disney"))), now);
        m.out.clear();
        m.apply(Done { job: Job::CardDetails(key(ds, "x")), pgen: 0, reply: Reply::Card(Err(CatalogError::Network)) }, now + Duration::from_secs(3600));
        assert!(m.out.is_empty());
    }

    // ---- UX-MERGED-LIST: the merged 我的清單 page and search results (REQ-MSV-073, 074) ----

    use crate::merge::ListFilter;

    fn json_ids(file: &str) -> Vec<String> {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse").join(file)).unwrap()).unwrap();
        v["rows"][0]["items"].as_array().unwrap().iter().map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_string)).collect()
    }

    fn my_cards(m: &Model) -> Vec<(ServiceId, String)> {
        let r = m.home.rows.iter().find(|r| r.row.name == "我的清單").expect("merged row");
        r.row.items.iter().enumerate().map(|(i, t)| (r.service_at(i), t.id.clone())).collect()
    }

    /// The merged 我的清單 page: both services asked at once, no switch, the cards 1:1.
    fn my_page() -> (Model, Sources, Instant) {
        let srcs = both();
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        for (s, src) in &srcs {
            m.set_pages(*s, src.pages());
        }
        m.home.mix.history = Some(history_path("list"));
        m.set_view_mode(crate::browse_settings::ViewMode::Merged);
        settle_all(&mut m, &srcs, t);
        m.out.clear();
        m.open_page(NavPage::My, t);
        assert!(m.home.switch.is_none(), "no service switch in merged mode");
        assert_eq!(m.out.len(), 2, "both services asked");
        settle_all(&mut m, &srcs, t);
        m.sync_mix();
        (m, srcs, t)
    }

    /// REQ-MSV-073 (1)～(3): 1:1 list, the filter shows one service in its order, no request,
    /// the filter stays on another page, one log line each time.
    #[test]
    fn merged_my_list_interleaves_and_filters() {
        let (mut m, _, t) = my_page();
        // The cards the services gave (the first page of each; the files have all of them).
        m.unmix();
        let ids = |m: &Model, s: ServiceId| m.home.rows.iter().find(|r| r.service == s).map(|r| r.row.items.iter().map(|t| t.id.clone()).collect::<Vec<_>>()).unwrap();
        let (n, d) = (ids(&m, ServiceId::Netflix), ids(&m, ServiceId::Disney));
        m.sync_mix();
        assert!(json_ids("page-my.json").starts_with(&n) && json_ids("disney-page-my.json") == d);
        let want = crate::merge::interleave(n.iter().map(|i| (ServiceId::Netflix, i.clone())).collect(), d.iter().map(|i| (ServiceId::Disney, i.clone())).collect());
        assert_eq!(my_cards(&m), want);
        assert!(m.filter_shown());
        let line = format!("[ui] merged list page=my filter=all items={}", n.len() + d.len());
        assert!(m.logs.contains(&line), "{:?}", m.logs);
        m.out.clear();
        m.set_list_filter(ListFilter::Disney, t);
        assert_eq!(my_cards(&m), d.iter().map(|i| (ServiceId::Disney, i.clone())).collect::<Vec<_>>());
        assert!(m.logs.contains(&format!("[ui] merged list page=my filter=disney items={}", d.len())), "{:?}", m.logs);
        assert!(m.out.is_empty(), "no request");
        // Another page and back: the filter stays.
        m.open_page(NavPage::Shows, t);
        m.open_page(NavPage::My, t);
        m.sync_mix();
        assert_eq!((m.list_filter, my_cards(&m).len()), (ListFilter::Disney, d.len()));
        m.set_list_filter(ListFilter::Netflix, t);
        assert_eq!(my_cards(&m), n.iter().map(|i| (ServiceId::Netflix, i.clone())).collect::<Vec<_>>());
        m.set_list_filter(ListFilter::All, t);
        assert_eq!(my_cards(&m), want);
    }

    /// REQ-MSV-073 (5): the filter by the keys: up to the filter, right, Enter.
    #[test]
    fn merged_my_list_filter_by_keys() {
        let (mut m, _, t) = my_page();
        assert!(m.head_key(Dir::Up, t));
        assert_eq!(m.home.head.focus, Some(Focus::Filter(ListFilter::All)));
        assert!(m.head_key(Dir::Right, t));
        assert_eq!(m.home.head.focus, Some(Focus::Filter(ListFilter::Netflix)));
        m.set_list_filter(ListFilter::Netflix, t);
        assert_eq!(m.list_filter, ListFilter::Netflix);
        assert!(m.head_key(Dir::Down, t));
        assert_eq!(m.home.head.focus, None);
    }

    /// REQ-MSV-073 (6), (7): one service: no filter. Split mode: the service switch.
    #[test]
    fn my_list_one_service_and_split() {
        let srcs = both();
        let t = Instant::now();
        let mut one = Model::new(&[ServiceId::Netflix], t);
        one.set_pages(ServiceId::Netflix, srcs[&ServiceId::Netflix].pages());
        one.set_view_mode(crate::browse_settings::ViewMode::Merged);
        settle_all(&mut one, &srcs, t);
        one.open_page(NavPage::My, t);
        settle_all(&mut one, &srcs, t);
        assert!(!one.filter_shown());
        let (mut m, _, t) = my_page();
        m.set_view_mode(crate::browse_settings::ViewMode::Split);
        m.open_page(NavPage::My, t);
        assert!(m.home.switch.is_some() && !m.filter_shown());
    }

    fn search_cards(m: &Model) -> Vec<(ServiceId, String)> {
        m.search.shown().iter().flat_map(|g| g.results.iter().map(|(s, t)| (*s, t.id.clone()))).collect()
    }

    /// The merged search page with the results of both services for `term`.
    fn merged_search(term: &str) -> (Model, Instant) {
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix, ServiceId::Disney], t);
        m.set_view_mode(crate::browse_settings::ViewMode::Merged);
        settle_all(&mut m, &both(), t);
        m.open_search(t);
        m.search.cols = 5;
        m.search_edit(term.into(), t);
        m.tick(t + DEBOUNCE);
        let now = t + DEBOUNCE;
        settle_all(&mut m, &both(), now);
        m.search_sync();
        (m, now)
    }

    /// REQ-MSV-074 (1)～(3): one list, 1:1; the filter keeps the service order and stays for
    /// the next term; no request on a filter change.
    #[test]
    fn merged_search_interleaves_and_filters() {
        let (mut m, t) = merged_search("海");
        let (n, d) = (group_titles(&m, 0), group_titles(&m, 1));
        assert!(n.len() >= 4 && d.len() >= 4, "{} {}", n.len(), d.len());
        let shown = m.search.shown();
        assert_eq!(shown.len(), 1, "one list, no group title");
        assert!(shown[0].title.is_none());
        let titles: Vec<String> = shown[0].results.iter().map(|(_, t)| t.title.clone()).collect();
        assert_eq!((titles[0].clone(), titles[1].clone()), (n[0].clone(), d[0].clone()));
        assert_eq!(titles.len(), n.len() + d.len());
        drop(shown);
        assert!(m.logs.iter().any(|l| *l == format!("[ui] merged list page=search filter=all items={}", n.len() + d.len())), "{:?}", m.logs);
        m.out.clear();
        m.set_list_filter(ListFilter::Netflix, t);
        assert!(m.out.is_empty());
        let only: Vec<String> = m.search.shown()[0].results.iter().map(|(_, t)| t.title.clone()).collect();
        assert_eq!(only, n);
        // Another term: the filter stays.
        m.search_edit("海風".into(), t);
        m.tick(t + DEBOUNCE * 2);
        settle_all(&mut m, &both(), t + DEBOUNCE * 2);
        m.search_sync();
        assert_eq!(m.list_filter, ListFilter::Netflix);
        assert!(search_cards(&m).iter().all(|c| c.0 == ServiceId::Netflix));
    }

    /// REQ-MSV-074 (4): a service that fails: the list has the other service's cards, the
    /// failed one has its note. A slow service fills in after the shown cards.
    #[test]
    fn merged_search_failed_and_slow_service() {
        let (mut m, t) = searched("海");
        m.set_view_mode(crate::browse_settings::ViewMode::Merged);
        let srcs = both();
        // Netflix answers first (more than 1 s before Disney+): its cards stay in place.
        let (job, pgen) = m.out.remove(0);
        let reply = run_job(srcs[&ServiceId::Netflix].as_ref(), &job);
        m.apply(Done { job, pgen, reply }, t);
        let first = search_cards(&m);
        assert!(!first.is_empty() && first.iter().all(|c| c.0 == ServiceId::Netflix));
        m.search.since = Some(Instant::now().checked_sub(Duration::from_secs(2)).unwrap());
        m.search_sync();
        let (job, pgen) = m.out.remove(0);
        let reply = run_job(srcs[&ServiceId::Disney].as_ref(), &job);
        m.apply(Done { job, pgen, reply }, t);
        let all = search_cards(&m);
        assert_eq!(&all[..first.len()], &first[..], "the shown cards keep their place");
        assert!(all.len() > first.len());
        // A failed Disney+ search: a note, and the Netflix cards.
        let (mut m, t) = searched("海");
        m.set_view_mode(crate::browse_settings::ViewMode::Merged);
        let (job, pgen) = m.out.remove(0);
        let reply = run_job(srcs[&ServiceId::Netflix].as_ref(), &job);
        m.apply(Done { job, pgen, reply }, t);
        let (job, pgen) = m.out.remove(0);
        m.apply(Done { job, pgen, reply: Reply::Search(Err(CatalogError::Network)) }, t);
        let shown = m.search.shown();
        assert_eq!(shown.len(), 2);
        assert!(matches!(shown[0].load, Load::Failed(_)) && shown[0].service == ServiceId::Disney && shown[0].results.is_empty());
        assert!(shown[1].results.iter().all(|(s, _)| *s == ServiceId::Netflix) && !shown[1].results.is_empty());
    }

    /// Keys of the search page: Down from the field to the filter, right, Enter, Down to the
    /// results; Up from the first row to the filter.
    #[test]
    fn merged_search_filter_keys() {
        let (mut m, t) = merged_search("海");
        m.search_move(Dir::Down, t);
        assert_eq!(m.search.filter_focus, Some(ListFilter::All));
        m.search_move(Dir::Right, t);
        m.enter(t);
        assert_eq!(m.list_filter, ListFilter::Netflix);
        m.search_move(Dir::Down, t);
        assert_eq!((m.search.filter_focus, m.search.focus), (None, Some((0, 0))));
        m.search_move(Dir::Up, t);
        assert_eq!((m.search.filter_focus, m.search.focus), (Some(ListFilter::Netflix), None));
        m.search_move(Dir::Up, t);
        assert_eq!((m.search.filter_focus, m.search.focus), (None, None), "the field");
        // Split mode: no filter, the groups as before.
        m.set_view_mode(crate::browse_settings::ViewMode::Split);
        m.search_sync();
        assert!(!m.search.filter_shown() && m.search.shown().len() == 2);
    }
}
