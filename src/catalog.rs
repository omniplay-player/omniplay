//! Netflix catalog: home rows, details, seasons and episodes, search (B1). Design: docs/catalog/api.md (branch B0).
//!
//! All calls are blocking (`ureq`, like `msl`). A GUI calls them on a worker thread.
//! Responses stay in memory only (REQ-BRW-071). Errors and log lines never contain cookies,
//! `authURL`, response bodies or image URL query strings (REQ-BRW-070).

use crate::catalog_gql::{self, GqlError};
use crate::catalog_pinot::{self as pinot, PinotError, PinotPage, SectionKind, Sections};
use crate::msl::{self, Cookies, Site, SiteError};
use crate::netflix_lang;
use crate::netflix_latest;
use crate::netinject::{self, Scope};
use crate::service::{self, PageEvent, PageEvents, PageUpdate, Profile, ProfileError, Secret, ServiceId};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Items per page (`from` .. `from + 44`), as in the reference implementation.
pub const PAGE: u32 = 45;
/// Search result limit: the web UI `pageSize` of `SearchPageQueryResults`.
const SEARCH_MAX: u32 = 48;
/// LoCo rows read for the home structure (`componentSummary` only).
const LOCO_ROWS: usize = 50;
/// Extra LoCo ranks whose items come with the first home request (billboard and empty rows are dropped).
const HOME_SLACK: usize = 2;
/// `FetchMoreSections` requests of one Pinot home at most (lead, PR #351): the service may keep
/// saying `hasNextPage` with empty sections.
const FETCH_MORE_MAX: usize = 3;
/// `context` of the home row of 我的清單 (UX-NAV-MY).
const QUEUE: &str = "queue";
/// The top bar pages of the Netflix catalog (UX-NAV-MY, UX-NAV-NEW, UX-NAV-LANG, `Source::pages`).
pub const PAGES: [service::NavPage; 5] = [service::NavPage::Shows, service::NavPage::Movies, service::NavPage::New, service::NavPage::My, service::NavPage::Languages];

/// The genre of the 節目 page (`/browse/genre/83`) and of the 電影 page (UX-NAV-GENRE, lead
/// decision 163 point 4). The movie genre is **[不確定]**: not recorded by qa, 34399 until a
/// check of its address. The pages are genre pages (`Catalog::feed`).
pub(crate) const GENRE_SHOWS: u64 = 83;
pub(crate) const GENRE_MOVIES: u64 = 34399;

/// The genre a top bar page is (`Source::feed`). None: the page is not a genre page.
fn feed_genre(kind: service::NavPage) -> Option<u64> {
    match kind {
        service::NavPage::Shows => Some(GENRE_SHOWS),
        service::NavPage::Movies => Some(GENRE_MOVIES),
        _ => None,
    }
}
const TTL_HOME: Duration = Duration::from_secs(10 * 60);
const TTL_DETAILS: Duration = Duration::from_secs(60 * 60);
const TTL_SEARCH: Duration = Duration::from_secs(15 * 60);
/// Waits between the attempts after a connection error (3 retries).
const RETRY_DELAYS: [Duration; 3] = [Duration::from_secs(1), Duration::from_secs(2), Duration::from_secs(4)];
const ITEM_FIELDS: [&str; 4] = ["title", "summary", "runtime", "bookmarkPosition"];
/// Episode list fields: `ITEM_FIELDS`, `creditsOffset` (B0 api.md 2.3.2, B4-FIX N5) and
/// `synopsis` (UX-DETAILS, REQ-UX-013).
const EPISODE_FIELDS: [&str; 6] = ["title", "summary", "runtime", "bookmarkPosition", "creditsOffset", "synopsis"];
const POSTER: (&str, u32, u32) = ("_665x375", 665, 375);
const BACKDROP: (&str, u32, u32) = ("_1920x1080", 1920, 1080);
/// Profile switch (docs/catalog/api.md 2.8.2). On www.netflix.com, not the `memberapi` prefix.
const PROFILE_SWITCH_URL: &str = "https://www.netflix.com/nq/website/memberapi/release/profiles/switch";
/// Profile PIN check (docs/catalog/api.md 2.8.4).
const PROFILE_LOCK_URL: &str = "https://www.netflix.com/api/shakti/mre/profileLock";
const QUERY: &str = "drmSystem=widevine&falcor_server=0.1.0&withSize=false&materialize=false\
&routeAPIRequestsThroughFTL=false&isVolatileBillboardsEnabled=true&isTop10Supported=true\
&original_path=%2Fshakti%2Fmre%2FpathEvaluator";
/// Query of a Falcor call (`method=call`, docs/catalog/api.md 1.4): the values of the web
/// client's `postplay` call (docs/qa/DEF-NEXT-START-POS.md 8.1). Only for calls; get keeps `QUERY`.
const CALL_QUERY: &str = "webp=true&drmSystem=widevine&isVolatileBillboardsEnabled=true&isTop10Supported=true\
&hasVideoMerchInBob=true&hasVideoMerchInJaw=true&falcor_server=0.1.0&withSize=true&materialize=true\
&original_path=%2Fshakti%2Fmre%2FpathEvaluator&method=call";
/// The 3 `param` values of the `postplay` call, in this order (docs/qa/DEF-NEXT-START-POS.md 9).
const POSTPLAY_PARAMS: [&str; 3] = ["\"webp\"", "false", "false"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Movie,
    Show,
    Season,
    Episode,
    Supplemental,
    Unknown,
}

impl Kind {
    fn parse(s: Option<&str>) -> Kind {
        match s {
            Some("movie") => Kind::Movie,
            Some("show") => Kind::Show,
            Some("season") => Kind::Season,
            Some("episode") => Kind::Episode,
            Some("supplemental") => Kind::Supplemental,
            _ => Kind::Unknown,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Movie => "movie",
            Kind::Show => "show",
            Kind::Season => "season",
            Kind::Episode => "episode",
            Kind::Supplemental => "supplemental",
            Kind::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub url: String,
    pub width: u32,
    pub height: u32,
}

impl Image {
    /// The URL without its query string, for output and logs.
    pub fn display_url(&self) -> &str {
        self.url.split(['?', '#']).next().unwrap_or("")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TitleRef {
    /// The service's own id (`service::TitleKey::id`). Netflix: `u64::to_string`.
    pub id: String,
    pub kind: Kind,
    pub title: String,
    /// boxarts _665x375
    pub poster: Option<Image>,
    pub runtime_s: Option<u32>,
    /// None: no bookmark (-1).
    pub bookmark_s: Option<u32>,
    /// The title's own title logo for its card (UX-CARD-ART, REQ-UX-063). The version without a
    /// service badge when the service gives both (`pick_unbadged`, REQ-UX-064). None: the card
    /// shows the title as text. Netflix never fills it: its card picture has the title on it.
    pub logo: Option<Image>,
}

/// Picks the version of a picture without a service badge, else the first one as it is
/// (UX-CARD-ART, REQ-UX-064, lead decision 94): `versions` are `(picture, has_badge)`. The
/// picture is never cropped, covered or changed. Netflix has no such program: its badge is in
/// the picture itself (lead decision 176 point 4).
pub fn pick_unbadged(versions: &[(Image, bool)]) -> Option<&Image> {
    versions.iter().find(|(_, badged)| !badged).or_else(|| versions.first()).map(|(i, _)| i)
}

/// Names one row of one home: the list id is valid only with the home `generation` it came from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RowId {
    pub generation: u64,
    pub list_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Position in the LoCo, from 0 (billboard and empty rows keep their rank but are not listed).
    pub rank: usize,
    pub id: RowId,
    /// continueWatching, queue, topTen, ...
    pub context: String,
    /// displayName
    pub name: String,
    pub length: usize,
    /// First page (`per_row` items).
    pub items: Vec<TitleRef>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Home {
    /// Plus 1 each time the home is fetched again.
    pub generation: u64,
    pub rows: Vec<Row>,
    /// The billboard (UX-HOME, REQ-UX-001). None: the service gave none. Boxed: `Home` is in
    /// `RowOutcome::Refreshed`.
    pub billboard: Option<Box<Billboard>>,
}

/// The billboard of a home (UX-HOME, REQ-UX-001): the first item of the first `billboard` row
/// (docs/ux-flow/research.md section 4, way A). Its synopsis and backdrop come with the home
/// request.
#[derive(Debug, Clone, PartialEq)]
pub struct Billboard {
    pub item: TitleRef,
    pub synopsis: String,
    /// boxarts _1920x1080
    pub backdrop: Option<Image>,
    /// Falcor `availability.isPlayable` (DEF-BILLBOARD-UNAVAILABLE). `Some(false)`: not out yet,
    /// the billboard has 更多資訊 only. None: not given.
    pub playable: Option<bool>,
    /// Falcor `inRemindMeList` (UX-REMIND-BILLBOARD, REQ-UX-082): the first state of the bell.
    /// None: not given, taken as not set.
    pub in_remind_list: Option<bool>,
}

/// Falcor `availability` of a video (`availability`).
#[derive(Debug, Clone, PartialEq)]
pub struct Availability {
    /// `isPlayable`.
    pub playable: bool,
    /// `unplayableCause`, such as `NOT_AVAILABLE_FOR_ED`. None: null or not a string.
    pub cause: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Details {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub synopsis: String,
    pub year: Option<u16>,
    pub maturity: Option<String>,
    pub runtime_s: Option<u32>,
    pub season_count: Option<u32>,
    pub episode_count: Option<u32>,
    pub bookmark_s: Option<u32>,
    pub credits_offset_s: Option<u32>,
    /// Intro (start, end), seconds (UX-SKIP, REQ-UX-030): the "跳過片頭" button. None: not
    /// known. Netflix gives none yet (the source is not observed, `docs/ux-flow/research.md`).
    pub intro_s: Option<(u32, u32)>,
    /// Recap (start, end), seconds (UX-SKIP-RECAP-NF, REQ-UX-037): the "略過前情提要" button.
    /// None: not known. Only the fake data and Netflix's manifest give it; Disney+ gives none.
    pub recap_s: Option<(u32, u32)>,
    /// For progress reports (B4).
    pub request_id: Option<String>,
    /// trackId_jaw (movie) or trackId_jawEpisode (episode).
    pub track_id: Option<u64>,
    /// boxarts _1920x1080
    pub backdrop: Option<Image>,
    /// A show: the episode the service plays next (UX-DETAILS, REQ-UX-011). None: not known.
    pub current_episode: Option<EpisodeRef>,
    /// Kind text, quality mark and rating reason of the details page (UX-DETAIL-FILL).
    pub extra: Box<DetailsExtra>,
}

/// The texts of the info lines of the details page (UX-DETAIL-FILL, REQ-UX-078). Each is None
/// when the service gives none: the page then shows nothing in its place. Netflix fills
/// `kind_text`, `quality` and `maturity_reason` with `title_facts` (UX-DETAIL-FILL-NF, lead
/// decision 136); the key names are **[不確定]** until qa checks the `details extra keys` log.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DetailsExtra {
    /// Kind or episode-count text after the year, e.g. "迷你影集".
    pub kind_text: Option<String>,
    /// Quality mark, e.g. "高畫質" (REQ-STY-005).
    pub quality: Option<String>,
    /// Reason of the rating, e.g. "成癮物質".
    pub maturity_reason: Option<String>,
    /// Right column of the details page (REQ-UX-012): cast, genres, and the traits ("節目性質" of
    /// a show, "電影性質" of a movie). Empty: the line is not drawn. Netflix: empty here; the page
    /// reads those of its `DetailModal` (DEF-DETAIL-RIGHTCOL-NF).
    pub cast: Vec<String>,
    pub genres: Vec<String>,
    pub traits: Vec<String>,
    /// The ids of the names above and the directors and writers (UX-DETAIL-LINKS, REQ-UX-087).
    /// Netflix: empty here; the page reads those of its `DetailModal`. The fake fills it.
    pub links: DetailLinks,
    /// The title's own title logo for the picture area of the details page (UX-DETAIL-HERO,
    /// REQ-UX-084): its URL, width and height. None: the page shows the title as text. No
    /// service gives one yet (the source is lead decision 144's second part); the fake reads
    /// `logo`.
    pub logo: Option<Image>,
    /// Falcor `availability.isPlayable` of the title (UX-REMIND, lead decision 175). `Some(false)`:
    /// not out yet, the page has the 提醒我 bell. None: not given, the title is taken as out.
    pub playable: Option<bool>,
    /// Falcor `inRemindMeList` (UX-REMIND, lead decision 175 item 4). None: not given, taken as
    /// not set.
    pub in_remind_list: Option<bool>,
    /// The credits as the service groups them (UX-DETAIL-DSN, REQ-UX-092: Disney+
    /// `visuals.credits[]`), in its order. Empty: the page uses `cast`. Netflix: empty.
    pub credit_groups: Vec<CreditGroup>,
}

/// One group of credits: the heading as the service gives it (it has its colon) and the names.
/// The names have no id, so they are not links.
#[derive(Debug, Clone, PartialEq)]
pub struct CreditGroup {
    pub heading: String,
    pub names: Vec<String>,
}

/// The "《系列名》選集" section of a movie (UX-DETAIL-COLLECTION, REQ-UX-081): the heading as the
/// service gives it (Netflix: `titleGroupMemberships[].title`, which already ends with "選集")
/// and its cards, in the service's order. The cards are those of the "類似影片" section
/// (`Similar`).
#[derive(Debug, Clone, PartialEq)]
pub struct Collection {
    pub name: String,
    pub cards: Vec<Similar>,
}

/// An episode named by a show (`Details::current_episode`).
#[derive(Debug, Clone, PartialEq)]
pub struct EpisodeRef {
    pub id: String,
    /// Season number, when the service gives it.
    pub season: Option<u32>,
}

/// The current episode of a show, for its card (UX-CARD, lead decision 112, REQ-UX-004, 006):
/// Falcor `["videos",<show id>,"current",ITEM_FIELDS]`.
#[derive(Debug, Clone, PartialEq)]
pub struct CurrentEp {
    pub id: String,
    /// Season and episode number, when the summary gives them (`season`, `episode`, as in the
    /// episode list).
    pub season: Option<u32>,
    pub number: Option<u32>,
    pub title: String,
    pub runtime_s: Option<u32>,
    /// None: no bookmark (-1).
    pub bookmark_s: Option<u32>,
}

/// One card of the "類似影片" section of the details page (UX-DETAIL-SIMILAR, REQ-UX-012): the
/// title (id, kind, name, 16:9 picture, length), its info texts and its synopsis.
#[derive(Debug, Clone, PartialEq)]
pub struct Similar {
    /// `poster`: the picture of the answer, None when it has none (the browse page then uses the
    /// card picture of the same title it already has). `runtime_s`: the length of a movie.
    pub item: TitleRef,
    pub facts: TitleFacts,
    pub synopsis: Option<String>,
}

/// The GraphQL `DetailModal` of a title (DEF-TRAILER-NOID lead decision 138, DEF-SIMILAR-IDS
/// lead decision 140): `data.unifiedEntities[0]`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DetailModal {
    /// `promoVideo.id`, a positive whole number. None: no trailer.
    pub trailer_id: Option<String>,
    /// `similars[].videoId` as strings, in answer order: the `ids` of `VideoDetailsModalSimilars`.
    pub similar_ids: Vec<String>,
    /// `supplementalVideosList.edges[].node.videoId` (first page only) in answer order, without
    /// the trailer id and repeats (UX-TRAILER-LIST, lead decision 141 addendum): the `videoIds`
    /// of `DetailModalTrailers`.
    pub supplemental_ids: Vec<String>,
    /// The items of the "預告及更多資訊" section (UX-TRAILER-LIST, lead decision 141 addendum):
    /// the `promoVideo` item (id only), then the playable `videos` of `DetailModalTrailers`
    /// (`Catalog::detail_more`). Empty: no `DetailModalTrailers` or it failed; the section has
    /// the `promoVideo` item only (or none). Never logged.
    pub trailers: Vec<Trailer>,
    /// `unifiedEntities[0]` as given, kept for later readers. Never logged.
    pub entity: Value,
    /// The series of a movie (UX-DETAIL-COLLECTION-NF, lead decision 139): the first
    /// `titleGroupMemberships[]` when its `kind` is `TITLE` and it has siblings, and the entity is
    /// a `Movie`. None: no `PreviewModalVideoTitleGroup` request.
    pub title_group: Option<TitleGroup>,
    /// The answer of `PreviewModalVideoTitleGroup` for `title_group` (`Catalog::detail_more`).
    /// None: not sent. Kept with the modal, so a new read of the details (after a play) neither
    /// clears it nor sends it again (review B1 of PR #421).
    pub collection: Option<Result<Collection, CatalogError>>,
    /// The right column of the details page (REQ-UX-012, DEF-DETAIL-RIGHTCOL-NF), in answer
    /// order: `cast.edges[].node.name` (first page only), `genreTags.edges[].node.name`, and the
    /// `displayName` of the `moodTags[]` with `isMood` true (lead decision 174). Non-empty strings only; a
    /// missing key or another type: empty. Never logged.
    pub cast: Vec<String>,
    pub genres: Vec<String>,
    pub traits: Vec<String>,
    /// The same names with their ids, and the directors and writers (UX-DETAIL-LINKS, REQ-UX-087).
    /// `links.cast` is `cast` and `links.genres` is `genres`, entry for entry; `links.traits` has
    /// the `moodTags[]` with `isMood` true, as `traits`. Never logged.
    pub links: DetailLinks,
    /// `thumbRating` of the entity (UX-RATING-NF), e.g. `THUMBS_UP`, `THUMBS_UNRATED`. None: the
    /// key is missing or not a string; the page takes it as not rated. Never logged.
    pub thumb_rating: Option<String>,
}

/// A name of the details page that may link to a page of its service (UX-DETAIL-LINKS,
/// REQ-UX-087): a person (`personId`), a genre (`genreId`) or a trait (`moodTags[].id`). `id`
/// None: no id, the name is text. Never logged.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Linked {
    pub name: String,
    pub id: Option<u64>,
}

/// The names of the details page with their ids (REQ-UX-087), each list in answer order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DetailLinks {
    pub cast: Vec<Linked>,
    pub directors: Vec<Linked>,
    pub writers: Vec<Linked>,
    pub genres: Vec<Linked>,
    pub traits: Vec<Linked>,
}

impl DetailLinks {
    /// No name in any list.
    pub fn is_empty(&self) -> bool {
        self.cast.is_empty() && self.directors.is_empty() && self.writers.is_empty() && self.genres.is_empty() && self.traits.is_empty()
    }
}

/// A person page (UX-DETAIL-LINKS, REQ-UX-087 (1), `Source::person`): the name for the heading
/// (never logged) and the titles in the service's order. A grid of cards; nothing loads more.
#[derive(Debug, Clone, PartialEq)]
pub struct PersonPage {
    pub name: String,
    pub items: Vec<TitleRef>,
}

/// Where the next sections of a genre page come from (`FetchMoreSections`, REQ-UX-060 (1)):
/// `pageId` and `sectionsAfterCursor`. Opaque to the browse model. Never logged.
#[derive(Debug, Clone, PartialEq)]
pub struct GenreMore {
    pub page_id: String,
    pub after: String,
}

/// The rows of a genre page (UX-DETAIL-LINKS, REQ-UX-087 (2), `Source::genre` and
/// `Source::genre_more`) and where the next ones are. `more` None: the last sections.
#[derive(Debug, Clone, PartialEq)]
pub struct GenrePage {
    pub home: Home,
    pub more: Option<GenreMore>,
}

/// A genre of the 類型 menu of the 節目 and 電影 pages (UX-NAV-GENRE, `GetGenreSubgenres`): the
/// `genreId` for `Source::genre` and the name for the menu item. The name is never logged.
#[derive(Debug, Clone, PartialEq)]
pub struct Subgenre {
    pub id: u64,
    pub name: String,
}

/// A top bar page that is a genre page (UX-NAV-GENRE, `Source::feed`): the rows and the billboard
/// of the first sections, where the next ones are, and the genres of the 類型 menu.
#[derive(Debug, Clone, PartialEq)]
pub struct FeedPage {
    pub page: GenrePage,
    pub genres: Vec<Subgenre>,
    /// The page is the 按照語言瀏覽 grid page (UX-NAV-LANG): the 2 menus and the first cards.
    /// `page.home` has no rows then.
    pub lang: Option<crate::netflix_lang::LangFeed>,
}

/// A series membership of a `DetailModal` (`titleGroupMemberships[0]`): its `title` (the heading
/// of the 選集 section) and `siblings[].videoId` as strings, in answer order (the title itself
/// is one of them): the `ids` of `PreviewModalVideoTitleGroup`. The series id is not kept.
#[derive(Debug, Clone, PartialEq)]
pub struct TitleGroup {
    pub name: String,
    pub ids: Vec<String>,
}

/// One item of the "預告及更多資訊" section (UX-TRAILER-LIST, `docs/design/UX-TRAILER-LIST.md`
/// section 4). Only `id` is sure: an item made from `promoVideo` has nothing else. The id and
/// the title are never logged.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Trailer {
    /// The video id of the trailer, a positive whole number.
    pub id: String,
    pub title: Option<String>,
    pub runtime_s: Option<u32>,
    pub image: Option<Image>,
}

impl Trailer {
    /// An item with an id only (the `promoVideo` of `DetailModal`, UX-TRAILER-BTN).
    pub fn id_only(id: String) -> Trailer {
        Trailer { id, ..Trailer::default() }
    }
}

/// What a details page gets after its details (`Source::detail_more`): the trailer id and the
/// "類似影片" (UX-DETAIL-SIMILAR). Netflix: `DetailModal`, then `VideoDetailsModalSimilars` with
/// its similar ids.
#[derive(Debug, Clone, PartialEq)]
pub struct DetailMore {
    /// The `DetailModal` as read (Netflix). None: the service has none.
    pub modal: Option<DetailModal>,
    /// `DetailModal::trailer_id`, or the fake's trailer.
    pub trailer_id: Option<String>,
    /// The cards. `Err`: the similars request failed (the trailer stays).
    pub similars: Result<Vec<Similar>, CatalogError>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Season {
    pub id: String,
    pub number: u32,
    pub short_name: String,
    pub episode_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Episode {
    /// manifest viewableId (Netflix)
    pub id: String,
    pub season: u32,
    pub number: u32,
    pub title: String,
    pub runtime_s: Option<u32>,
    pub bookmark_s: Option<u32>,
    /// End credits start, seconds (`creditsOffset`), as in `Details`.
    pub credits_offset_s: Option<u32>,
    /// Intro (start, end), seconds, as in `Details`.
    pub intro_s: Option<(u32, u32)>,
    /// Recap (start, end), seconds, as in `Details`.
    pub recap_s: Option<(u32, u32)>,
    /// interestingMoment _665x375
    pub still: Option<Image>,
    /// Synopsis of the episode (UX-DETAILS, REQ-UX-013). None: the service gave none.
    pub synopsis: Option<String>,
    /// Listed, but not playable yet (REQ-UX-071): the service says not available or not playable.
    /// False when the service gives no availability.
    pub unreleased: bool,
    /// The text of the service for the release (`availabilityDateMessaging`), only for an
    /// unreleased episode. None: none given.
    pub avail_text: Option<String>,
}

impl Episode {
    /// What the line of an unreleased episode shows in the place of the length (REQ-UX-071):
    /// the service's text, else "即將上線". None: the episode can be played.
    pub fn unreleased_label(&self) -> Option<String> {
        self.unreleased.then(|| self.avail_text.clone().unwrap_or_else(|| UNRELEASED_TEXT.to_string()))
    }
}

/// The text of an unreleased episode that has no text from the service (REQ-UX-071).
pub const UNRELEASED_TEXT: &str = "即將上線";

/// The 3 values of Falcor `videos.<id>.postplay` that omniplay keeps (DEF-NEXT-START-POS,
/// REQ-UX-036, `docs/catalog/api.md` 2.9). The other fields of the answer are not kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostPlay {
    /// The episode the service plays next: `items[0].actions[0].videoId`, else `items[0].videoId`.
    pub next_id: String,
    /// Where the next episode starts (`items[0].actions[0].seamlessStartMillis`), ms.
    pub next_start_ms: u64,
    /// The seamless end of the episode that plays (`currentEpisodeSeamlessData.seamlessEndMillis`),
    /// ms. Kept for a later task (countdown position, triage 6.2); not used yet.
    pub end_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Page<T> {
    pub items: Vec<T>,
    /// `from` of the next page.
    pub next: Option<u32>,
}

/// Messages carry only request names, ids and HTTP status codes.
#[derive(Debug, Clone, PartialEq)]
pub enum CatalogError {
    /// Connection failed after 3 retries.
    Network,
    /// Login rejected (Netflix: no reactContext, or not a current member). The value is the
    /// `omniplay login` argument of the service, for example `netflix`.
    NotLoggedIn(&'static str),
    /// The row's list id is no longer valid: fetch the home again (docs/catalog/api.md 6.2).
    StaleRow,
    Api(String),
    Parse(String),
    /// `UpdatePage` failed. The value is the kind for the log: `network`, `http:<code>`,
    /// `parse:<field>`, `graphql:<code>` or `videos`. No value of the answer.
    PageUpdate(String),
}

impl std::fmt::Display for CatalogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CatalogError::Network => f.write_str("catalog: network error (3 retries failed)"),
            CatalogError::NotLoggedIn(s) => write!(f, "catalog: not logged in (run `omniplay login {s}`)"),
            CatalogError::StaleRow => f.write_str("catalog: row expired, reload the home page"),
            CatalogError::Api(m) => write!(f, "catalog: API error: {m}"),
            CatalogError::Parse(m) => write!(f, "catalog: unexpected response: {m}"),
            CatalogError::PageUpdate(k) => write!(f, "catalog: page update failed: {k}"),
        }
    }
}

impl std::error::Error for CatalogError {}

/// Result of `Catalog::row_op` (one user action on a row).
#[derive(Debug, Clone, PartialEq)]
pub enum RowOutcome {
    /// The row id was still valid.
    Page(Page<TitleRef>),
    /// The row was stale and the home was fetched again. `index` is the row in `home.rows`
    /// that replaces the old one. `matched` false: no row with the same context and name,
    /// so this is the first row from 0 (rule 5).
    Refreshed { home: Home, index: usize, matched: bool, page: Page<TitleRef> },
}

type Res<T> = Result<T, CatalogError>;
type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;
type Log = Arc<dyn Fn(&str) + Send + Sync>;

/// One HTTP exchange. `Err` is a connection error (retried); the string is safe to log.
trait Http: Send + Sync {
    /// POST a form; returns the status code and, for 200, the body.
    fn post(&self, url: &str, headers: &[(&str, String)], body: &str) -> Result<(u16, String), String>;
    /// GET; returns the status code and, for 200, the body.
    fn get(&self, url: &str, headers: &[(&str, String)]) -> Result<(u16, String), String>;
    /// GET; returns the status code, the body (for 200) and the `Set-Cookie` header values.
    fn get_set_cookies(&self, url: &str, headers: &[(&str, String)]) -> Result<(u16, String, Vec<String>), String> {
        self.get(url, headers).map(|(c, b)| (c, b, Vec::new()))
    }
    /// Read `/browse` again.
    fn fetch_site(&self, cookies: &Cookies) -> Result<Site, SiteError>;
    /// GET the `/browse` HTML (the Pinot home, TD-NF-HOME-PINOT); same result as `get`.
    fn browse(&self, cookies: &Cookies) -> Result<(u16, String), String>;
    /// GET the `/latest` HTML (the 最新熱門 page, UX-NAV-NEW); same result as `get`.
    fn latest(&self, _cookies: &Cookies) -> Result<(u16, String), String> {
        Err("latest page is not supported".into())
    }
    /// GET the `/browse/original-audio` HTML (the 按照語言瀏覽 page, UX-NAV-LANG); same result as `get`.
    fn languages(&self, _cookies: &Cookies) -> Result<(u16, String), String> {
        Err("languages page is not supported".into())
    }
}

struct UreqHttp {
    agent: ureq::Agent,
    browse_url: String,
    /// The cookies of the catalog: a reply can replace the session cookies.
    cookies: Cookies,
}

/// The `Cookie` header value of a request.
fn sent_cookie<'a>(headers: &'a [(&str, String)]) -> &'a str {
    headers.iter().find(|(k, _)| *k == "Cookie").map_or("", |(_, v)| v)
}

fn transport_msg(e: &(dyn std::error::Error + 'static)) -> String {
    if msl::is_timeout(e) { "catalog request timed out".into() } else { "catalog request failed".into() }
}

impl Http for UreqHttp {
    fn post(&self, url: &str, headers: &[(&str, String)], body: &str) -> Result<(u16, String), String> {
        let mut req = self.agent.post(url);
        for (k, v) in headers {
            req = req.set(k, v);
        }
        let resp = req.send_string(body);
        msl::take_set_cookies("shakti", url, &self.cookies, sent_cookie(headers), &resp);
        match resp {
            Ok(r) => {
                let code = r.status();
                r.into_string().map(|b| (code, b)).map_err(|e| transport_msg(&e))
            }
            Err(ureq::Error::Status(code, _)) => Ok((code, String::new())),
            Err(e) => Err(transport_msg(&e)),
        }
    }

    fn get(&self, url: &str, headers: &[(&str, String)]) -> Result<(u16, String), String> {
        let mut req = self.agent.get(url);
        for (k, v) in headers {
            req = req.set(k, v);
        }
        let resp = req.call();
        msl::take_set_cookies(if url == self.browse_url { "site" } else { "shakti" }, url, &self.cookies, sent_cookie(headers), &resp);
        match resp {
            Ok(r) => {
                let code = r.status();
                r.into_string().map(|b| (code, b)).map_err(|e| transport_msg(&e))
            }
            Err(ureq::Error::Status(code, _)) => Ok((code, String::new())),
            Err(e) => Err(transport_msg(&e)),
        }
    }

    fn get_set_cookies(&self, url: &str, headers: &[(&str, String)]) -> Result<(u16, String, Vec<String>), String> {
        let mut req = self.agent.get(url);
        for (k, v) in headers {
            req = req.set(k, v);
        }
        match req.call() {
            Ok(r) => {
                let code = r.status();
                let set: Vec<String> = r.all("set-cookie").into_iter().map(str::to_string).collect();
                r.into_string().map(|b| (code, b, set)).map_err(|e| transport_msg(&e))
            }
            Err(ureq::Error::Status(code, _)) => Ok((code, String::new(), Vec::new())),
            Err(e) => Err(transport_msg(&e)),
        }
    }

    fn fetch_site(&self, cookies: &Cookies) -> Result<Site, SiteError> {
        Site::fetch_from(&self.agent, &self.browse_url, cookies)
    }

    fn browse(&self, cookies: &Cookies) -> Result<(u16, String), String> {
        self.get(&self.browse_url, &[("User-Agent", msl::UA.to_string()), ("Cookie", cookies.header())])
    }

    fn latest(&self, cookies: &Cookies) -> Result<(u16, String), String> {
        // `/latest` is a sibling of `/browse`.
        let url = match self.browse_url.rsplit_once('/') {
            Some((base, _)) => format!("{base}/latest"),
            None => return Err("latest page address".into()),
        };
        self.get(&url, &[("User-Agent", msl::UA.to_string()), ("Cookie", cookies.header())])
    }

    fn languages(&self, cookies: &Cookies) -> Result<(u16, String), String> {
        // `/browse/original-audio`: under `/browse`.
        let url = format!("{}/original-audio", self.browse_url.trim_end_matches('/'));
        self.get(&url, &[("User-Agent", msl::UA.to_string()), ("Cookie", cookies.header())])
    }
}

/// Fault injection for the `catalog` scope (lead decision 31): inside the
/// `NFVIEW_INJECT_NET_ERR` window, `Err("injected network error (catalog)")`, which takes
/// the same retry path as a real network error.
pub(crate) fn inject_check() -> Result<(), String> {
    netinject::check(Scope::Catalog).map_err(|e| e.to_string())
}

struct Cached<T> {
    at: Instant,
    value: T,
}

struct HomeRow {
    row: Row,
    /// Items requested for the first page (0: not fetched).
    fetched: usize,
}

struct HomeCache {
    at: Instant,
    generation: u64,
    rows: Vec<HomeRow>,
    billboard: Option<Box<Billboard>>,
}

/// A fetched home: rows, billboard, and the Pinot rows when it came from Pinot (None: `loco`).
struct HomeFetch {
    rows: Vec<HomeRow>,
    billboard: Option<Box<Billboard>>,
    pinot: Option<PinotHome>,
}

/// The Pinot sections of the home of `generation` (TD-NF-HOME-PINOT). Row pages and fills read
/// the video ids here and ask `FetchMoreSections` again with the cursor of the section before.
#[derive(Clone)]
struct PinotHome {
    generation: u64,
    page_id: String,
    /// The page version and its events (REQ-UX-089).
    meta: pinot::PageMeta,
    rows: HashMap<String, PinotRow>,
    /// The notifications of the page that gave the home (UX-NOTIFY).
    notifications: Option<Vec<pinot::Notification>>,
}

#[derive(Clone)]
struct PinotRow {
    /// `sectionsAfterCursor` that gives this section first: the cursor of the section before
    /// (None: the first section, or the section before had none).
    after: Option<String>,
    /// False: no cursor for this section (`after` is None), so it cannot be asked again. The
    /// first section is not asked again: the web UI never sends a `null` cursor (lead decision 122).
    pageable: bool,
    ids: Vec<u64>,
    /// The entities have a next page.
    more: bool,
    /// Ids dropped after playback (continueWatching): ask the section again.
    stale: bool,
}

/// Why the Pinot home was not used: a Pinot error (fall back to `loco`) or a catalog error
/// (returned as is: not logged in, Falcor `videos` failed, ...).
enum PinotFail {
    Pinot(PinotError),
    Catalog(CatalogError),
}

impl From<CatalogError> for PinotFail {
    fn from(e: CatalogError) -> Self {
        PinotFail::Catalog(e)
    }
}

/// A Pinot error of a row request, as a `CatalogError`.
fn pinot_err(what: &str, e: PinotError) -> CatalogError {
    match e {
        PinotError::Network => CatalogError::Network,
        e => CatalogError::Api(format!("{what}: pinot {e}")),
    }
}

#[derive(Default)]
struct State {
    generation: u64,
    home: Option<HomeCache>,
    home_busy: bool,
    rows: HashMap<(String, u32), Cached<Page<TitleRef>>>,
    details: HashMap<u64, Cached<Details>>,
    /// `DetailModal` as read, for the open card and the details page (UX-HOVERCARD-NF): one
    /// request per title in `TTL_DETAILS`. Trailers and collection are not in it.
    modals: HashMap<u64, Cached<DetailModal>>,
    seasons: HashMap<u64, Cached<Vec<Season>>>,
    episodes: HashMap<(u64, u32), Cached<Page<Episode>>>,
    search: HashMap<(String, u32), Cached<Page<TitleRef>>>,
    /// Goes up by 1 on each profile switch. A fetch started under an older profile stores nothing.
    profile_epoch: u64,
    /// The `Site` may be of another profile than the session (M5, #205 review): set when a
    /// switch request went through, cleared only when a new `Site` was read. While set, no home
    /// goes to the disk catalog cache.
    site_stale: bool,
    /// Profile ids of the last `profiles` call, in list order (log lines use "profile #n").
    profile_ids: Vec<String>,
    /// The kids profiles (`isKids`) of the last `profiles` call (`similars_body`).
    kids_ids: Vec<String>,
    /// The Pinot rows of the home (None: the home came from `loco`).
    pinot: Option<PinotHome>,
}

/// Held during a home fetch (lock not held). If the fetch panics, clears `home_busy` and wakes
/// the waiters. The normal path clears the flag itself, in the same lock that stores the result,
/// so a waiter never sees "not busy" before the result is there.
struct BusyGuard<'a>(&'a Catalog);

impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.lock().home_busy = false;
            self.0.home_done.notify_all();
        }
    }
}

pub struct Catalog {
    cookies: Cookies,
    /// The Netflix login data file: a profile switch writes the new session cookies back to it.
    /// None: not written (the unit tests, so they never touch the user's file).
    login_file: Option<PathBuf>,
    site: Arc<RwLock<Site>>,
    http: Box<dyn Http>,
    clock: Clock,
    log: Log,
    retry: Vec<Duration>,
    state: Mutex<State>,
    home_done: Condvar,
    /// Base directory of the catalog cache (M5, `cache_base`). None: no cache is written (the
    /// parts of the unit tests, so they never write the user's cache).
    cache_base: Option<PathBuf>,
}

impl Catalog {
    /// `site` is shared with `Msl`: a refresh after HTTP 404/401 updates both.
    pub fn new(cookies: Cookies, site: Arc<RwLock<Site>>) -> Self {
        let http = UreqHttp { agent: msl::http_agent(msl::HTTP_READ_TIMEOUT), browse_url: msl::BROWSE_URL.into(), cookies: cookies.clone() };
        let mut c = Self::with_parts(cookies, site, Box::new(http), Arc::new(Instant::now), Arc::new(|m| eprintln!("{m}")), RETRY_DELAYS.to_vec());
        c.cache_base = Some(cache_base());
        c.login_file = Some(msl::config_dir().join("cookies.json"));
        c
    }

    fn with_parts(cookies: Cookies, site: Arc<RwLock<Site>>, http: Box<dyn Http>, clock: Clock, log: Log, retry: Vec<Duration>) -> Self {
        Catalog { cookies, login_file: None, site, http, clock, log, retry, state: Mutex::new(State::default()), home_done: Condvar::new(), cache_base: None }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn now(&self) -> Instant {
        (self.clock)()
    }

    fn fresh(&self, at: Instant, ttl: Duration) -> bool {
        self.now().saturating_duration_since(at) < ttl
    }

    /// Store a fetched value, unless the profile changed since the fetch started (`epoch`).
    fn store(&self, epoch: u64, f: impl FnOnce(&mut State, Instant)) {
        let at = self.now();
        let mut st = self.lock();
        if st.profile_epoch == epoch {
            f(&mut st, at);
        }
    }

    /// Home rows (billboard and empty rows removed), first `per_row` items of the first `rows` rows.
    /// Concurrent calls share one fetch, so `generation` goes up by 1 per fetch.
    pub fn home(&self, rows: usize, per_row: usize) -> Res<Home> {
        let per_row = per_row.clamp(1, PAGE as usize);
        let rows = rows.clamp(1, LOCO_ROWS);
        let mut st = self.lock();
        loop {
            if st.home_busy {
                st = self.home_done.wait(st).unwrap_or_else(|e| e.into_inner());
                continue;
            }
            let valid = st.home.as_ref().is_some_and(|h| self.fresh(h.at, TTL_HOME));
            if !valid {
                st.home = None;
                st.home_busy = true;
                let epoch = st.profile_epoch;
                drop(st);
                let busy = BusyGuard(self);
                let r = self.fetch_home(rows, per_row);
                drop(busy);
                st = self.lock();
                st.home_busy = false;
                self.home_done.notify_all();
                if st.profile_epoch != epoch {
                    continue; // The profile changed during the fetch: fetch again for the new one.
                }
                let HomeFetch { rows: mut fetched, billboard, pinot } = r?;
                st.generation += 1;
                let generation = st.generation;
                for r in &mut fetched {
                    r.row.id.generation = generation;
                }
                st.pinot = pinot.map(|p| PinotHome { generation, ..p });
                st.home = Some(HomeCache { at: self.now(), generation, rows: fetched, billboard });
                continue;
            }
            let h = st.home.as_ref().unwrap();
            let missing: Vec<String> = h.rows.iter().take(rows).filter(|r| r.fetched < per_row).map(|r| r.row.id.list_id.clone()).collect();
            if missing.is_empty() {
                let rows = h.rows.iter().take(rows).map(|r| {
                    let mut row = r.row.clone();
                    row.items.truncate(per_row);
                    row
                });
                return Ok(Home { generation: h.generation, rows: rows.collect(), billboard: h.billboard.clone() });
            }
            // Some rows lack items (more per_row, more rows, or cleared after play): fill them.
            let generation = h.generation;
            st.home_busy = true;
            drop(st);
            let busy = BusyGuard(self);
            let r = self.fetch_row_items(&missing, per_row);
            drop(busy);
            st = self.lock();
            st.home_busy = false;
            self.home_done.notify_all();
            let filled = r?;
            if let Some(h) = st.home.as_mut().filter(|h| h.generation == generation) {
                for hr in h.rows.iter_mut().filter(|r| missing.contains(&r.row.id.list_id)) {
                    // A list missing from the answer keeps no items; do not ask again for this home.
                    hr.row.items = filled.get(&hr.row.id.list_id).cloned().unwrap_or_default();
                    hr.fetched = per_row;
                }
            }
        }
    }

    /// The home from the Pinot page (docs/catalog/api.md 2.1); on a Pinot error, one log line
    /// and the home from `loco` (lead decision, issue #350).
    fn fetch_home(&self, rows: usize, per_row: usize) -> Res<HomeFetch> {
        match self.fetch_home_pinot(rows, per_row) {
            Ok(f) => Ok(f),
            Err(PinotFail::Catalog(e)) => Err(e),
            Err(PinotFail::Pinot(e)) => {
                (self.log)(&format!("[catalog] pinot failed: {e}; using loco"));
                let (rows, billboard) = self.fetch_home_loco(rows, per_row)?;
                Ok(HomeFetch { rows, billboard, pinot: None })
            }
        }
    }

    /// The Pinot page: the one of the shared `Site` when it is fresh (read at the start, so no
    /// second `/browse` read) and the `Site` is of the session's profile; else `/browse` again.
    /// A Pinot error of the start page does not stop that read (DEF-NF-PINOT-NOCACHE): it is
    /// logged (kind only) and `/browse` is read once more. When that page has no readable cache,
    /// one more line gives its structure only (`pinot::CacheDiag`, DEF-NF-PINOT-GATE).
    fn pinot_page(&self) -> Result<PinotPage, PinotFail> {
        let taken = {
            let st = self.lock();
            if st.site_stale { None } else { self.site.write().unwrap_or_else(|e| e.into_inner()).pinot.take() }
        };
        match taken {
            Some(Ok(p)) if self.fresh(p.at, TTL_HOME) => return Ok(self.pinot_source(p)),
            Some(Err(e)) => (self.log)(&format!("[catalog] pinot start page: {e}; reading /browse again")),
            _ => {}
        }
        let (code, html) = self.with_retry("home page", || self.http.browse(&self.cookies))?;
        if code != 200 {
            return Err(PinotFail::Pinot(PinotError::Http(code)));
        }
        pinot::from_html(&html, self.now()).map(|p| self.pinot_source(p)).map_err(|e| {
            if e.cache_miss() {
                (self.log)(&format!("[catalog] pinot cache: {}", pinot::cache_diag(&html)));
            }
            PinotFail::Pinot(e)
        })
    }

    /// Log where the cache of `p` was read when it is not the parsed reactContext alone
    /// (`pinot::CacheSource::note`, lead decision 120).
    fn pinot_source(&self, p: PinotPage) -> PinotPage {
        if let Some(note) = p.source.note() {
            (self.log)(&format!("[catalog] pinot cache: {note}"));
        }
        p
    }

    /// POST `FetchMoreSections`: `count` sections after the cursor `after`, up to `carousel`
    /// entities each. An answer with `errors` logs their structure (`pinot::errors_diag`, lead
    /// decision 122) and gives `PinotError::Errors`.
    fn fetch_more(&self, page_id: &str, after: &str, count: usize, carousel: usize) -> Result<Sections, PinotError> {
        let body = pinot::fetch_more_body(page_id, after, count, carousel);
        let headers = pinot::headers(&msl::read_site(&self.site), &self.cookies);
        let (code, text) = self.post_retry("home sections", catalog_gql::URL, &headers, &body).map_err(|_| PinotError::Network)?;
        if code != 200 {
            return Err(PinotError::Http(code));
        }
        pinot::parse_fetch_more(&text).inspect_err(|e| {
            if *e == PinotError::Errors {
                (self.log)(&format!("[catalog] pinot errors: {}", pinot::errors_diag(&text)));
            }
        })
    }

    /// Section `list_id` again (one `FetchMoreSections`, `sectionCount` 1, the cursor of the
    /// section before). Ok(None): another section came, or none (the row is gone).
    fn fetch_section(&self, page_id: &str, list_id: &str, row: &PinotRow, carousel: usize) -> Result<Option<pinot::RowSection>, PinotError> {
        let after = row.after.as_deref().ok_or(PinotError::Field("cursor"))?;
        let got = self.fetch_more(page_id, after, 1, carousel)?;
        Ok(got.sections.into_iter().next().and_then(|s| match s.kind {
            SectionKind::Row(r) if r.id == list_id => Some(r),
            _ => None,
        }))
    }

    /// Home from Pinot (docs/catalog/api.md 2.1): the sections of the page, then
    /// `FetchMoreSections` until `rows` rows with videos (one request for all that are missing),
    /// then the titles, posters and bookmarks of the first `per_row` videos of the first `rows`
    /// rows and the billboard in one Falcor `videos` request. Rank is the section order.
    fn fetch_home_pinot(&self, rows: usize, per_row: usize) -> Result<HomeFetch, PinotFail> {
        let page = self.pinot_page()?;
        let page_id = page.page_id;
        let meta = page.meta;
        let notifications = page.notifications;
        let Sections { mut sections, mut end_cursor, mut has_next } = page.first;
        let listed = |s: &[pinot::Section]| s.iter().filter(|s| matches!(&s.kind, SectionKind::Row(r) if !r.ids.is_empty())).count();
        // Why the loop stopped before `rows` rows (an error only when no row came at all).
        let mut stopped = None;
        let mut calls = 0;
        while listed(&sections) < rows && has_next {
            if calls == FETCH_MORE_MAX {
                stopped = Some(PinotError::FetchMoreLimit);
                break;
            }
            let Some(after) = end_cursor.clone() else { return Err(PinotFail::Pinot(PinotError::Field("endCursor"))) };
            calls += 1;
            // The cursor of the cache (`pageInfo.endCursor`, else the cursor of its last section)
            // or of the answer before; the counts of the web UI (lead decision 122).
            let more = self.fetch_more(&page_id, &after, pinot::SECTION_COUNT, pinot::CAROUSEL_PAGE_SIZE).map_err(PinotFail::Pinot)?;
            if more.sections.is_empty() {
                break;
            }
            sections.extend(more.sections);
            if more.end_cursor.as_deref() == Some(after.as_str()) {
                stopped = Some(PinotError::CursorStuck);
                break;
            }
            (end_cursor, has_next) = (more.end_cursor, more.has_next);
        }
        let mut out = Vec::new();
        let mut prows = HashMap::new();
        let mut billboard_id = None;
        let mut billboard_seen = false;
        let mut prev: Option<String> = None;
        for (rank, s) in sections.into_iter().enumerate() {
            let (after, pageable) = (prev.clone(), prev.is_some());
            prev = s.cursor;
            match s.kind {
                SectionKind::Billboard(p) => {
                    if !billboard_seen {
                        billboard_id = p.and_then(|p| self.promoted_id(&p));
                    }
                    billboard_seen = true;
                }
                SectionKind::Row(r) if !r.ids.is_empty() && !prows.contains_key(&r.id) => {
                    let length = r.total.unwrap_or(if r.more { r.ids.len() + PAGE as usize } else { r.ids.len() });
                    out.push(HomeRow {
                        row: Row { rank, id: RowId { generation: 0, list_id: r.id.clone() }, context: r.context, name: r.name, length, items: Vec::new() },
                        fetched: 0,
                    });
                    prows.insert(r.id, PinotRow { after, pageable, ids: r.ids, more: r.more, stale: false });
                }
                _ => {}
            }
        }
        if out.is_empty() {
            return Err(PinotFail::Pinot(stopped.unwrap_or(PinotError::Field("sections"))));
        }
        let mut ids: Vec<u64> = Vec::new();
        for hr in out.iter().take(rows) {
            for id in prows[&hr.row.id.list_id].ids.iter().take(per_row) {
                if !ids.contains(id) {
                    ids.push(*id);
                }
            }
        }
        let g = self.videos_graph("home", &ids, billboard_id)?;
        for hr in out.iter_mut().take(rows) {
            hr.row.items = self.titles_in("home", &g, &prows[&hr.row.id.list_id].ids[..prows[&hr.row.id.list_id].ids.len().min(per_row)]);
            hr.fetched = per_row;
        }
        let billboard = billboard_id.and_then(|id| self.billboard_of(&g, &json!({"$type": "ref", "value": ["videos", id.to_string()]})));
        Ok(HomeFetch { rows: out, billboard, pinot: Some(PinotHome { generation: 0, page_id, meta, rows: prows, notifications }) })
    }

    /// The video id to show for a Pinot billboard entity: a movie or show as is, the show of a
    /// season (or episode, supplemental) when Pinot links it, else none (triage 7.2). The log
    /// lines have no id and no title.
    fn promoted_id(&self, p: &pinot::Promoted) -> Option<u64> {
        match p {
            pinot::Promoted::Video(id) => Some(*id),
            pinot::Promoted::ShowOf(id) => {
                (self.log)("[catalog] billboard: season mapped to show");
                Some(*id)
            }
            pinot::Promoted::Skipped { kind, keys } => {
                (self.log)(&format!("[catalog] billboard: skipped kind={kind} keys={}", keys.join(",")));
                None
            }
        }
    }

    /// The billboard of Falcor `entry` in `g`: the title, synopsis, backdrop and
    /// `availability`. A season, episode or supplemental is never a billboard (its id is not
    /// playable as a title). A title that is not playable is logged with its cause.
    fn billboard_of(&self, g: &Value, entry: &Value) -> Option<Box<Billboard>> {
        let item = parse_title(g, entry)?;
        if matches!(item.kind, Kind::Season | Kind::Episode | Kind::Supplemental) {
            (self.log)(&format!("[catalog] billboard: skipped kind={:?} (falcor)", item.kind));
            return None;
        }
        let v = resolve(g, entry)?;
        let a = availability(v);
        if let Some(a) = a.as_ref().filter(|a| !a.playable) {
            (self.log)(&format!("[catalog] billboard: not playable cause={}", cause_name(a.cause.as_deref())));
        }
        Some(Box::new(Billboard { item, synopsis: str_field(g, v, "synopsis"), backdrop: image(g, v, "boxarts", BACKDROP), playable: a.map(|a| a.playable), in_remind_list: field(g, v, "inRemindMeList").and_then(flag_value) }))
    }

    /// Falcor `videos` of `ids` (title fields, poster) and of `billboard` (also synopsis,
    /// backdrop and `availability`), in one request. No ids and no billboard: no request.
    fn videos_graph(&self, what: &str, ids: &[u64], billboard: Option<u64>) -> Res<Value> {
        let mut keys: Vec<String> = ids.iter().map(u64::to_string).collect();
        if let Some(b) = billboard.map(|b| b.to_string()).filter(|b| !keys.contains(b)) {
            keys.push(b);
        }
        if keys.is_empty() {
            return Ok(Value::Null);
        }
        let mut paths = vec![json!(["videos", keys, ITEM_FIELDS]), json!(["videos", keys, "boxarts", POSTER.0, "jpg"])];
        if let Some(b) = billboard {
            paths.push(json!(["videos", [b.to_string()], "synopsis"]));
            paths.push(json!(["videos", [b.to_string()], "boxarts", BACKDROP.0, "jpg"]));
            paths.push(json!(["videos", [b.to_string()], "availability"]));
            paths.push(json!(["videos", [b.to_string()], "inRemindMeList"]));
        }
        self.path_request(what, &paths)
    }

    /// Titles of `ids` in graph `g`, in the order of `ids`. Ids without a `videos` entry are
    /// dropped and logged with the graph key names only.
    fn titles_in(&self, what: &str, g: &Value, ids: &[u64]) -> Vec<TitleRef> {
        let items: Vec<TitleRef> =
            ids.iter().filter_map(|id| parse_title(g, &json!({"$type": "ref", "value": ["videos", id.to_string()]}))).collect();
        if items.len() < ids.len() {
            let top: Vec<&str> = g.as_object().map(|o| o.keys().map(String::as_str).collect()).unwrap_or_default();
            (self.log)(&format!(
                "[catalog] {what}: {} of {} ids without videos entry (graph keys: {})",
                ids.len() - items.len(),
                ids.len(),
                top.join(",")
            ));
        }
        items
    }

    /// Home rows from `loco`, and the billboard: the first item of the first `billboard` row. The rank of
    /// that row is not known before the answer, so item 0 of every rank of the request also
    /// asks for `synopsis` and the backdrop (UX-HOME, docs/ux-flow/research.md section 4).
    fn fetch_home_loco(&self, rows: usize, per_row: usize) -> Res<(Vec<HomeRow>, Option<Box<Billboard>>)> {
        let ranks = json!({"from": 0, "to": rows + HOME_SLACK - 1});
        let items = json!({"from": 0, "to": per_row - 1});
        let mut paths = vec![
            json!(["loco", "componentSummary"]),
            json!(["loco", {"from": 0, "to": LOCO_ROWS}, "componentSummary"]),
        ];
        paths.extend(item_paths(json!(["loco", ranks, items]), POSTER.0));
        paths.push(json!(["loco", ranks, 0, "reference", "synopsis"]));
        paths.push(json!(["loco", ranks, 0, "reference", "boxarts", BACKDROP.0, "jpg"]));
        paths.push(json!(["loco", ranks, 0, "reference", "availability"]));
        let g = self.path_request("home", &paths)?;
        let root = resolve(&g, g.get("loco").unwrap_or(&Value::Null)).ok_or_else(|| CatalogError::Parse("home: no loco".into()))?;
        let mut out = Vec::new();
        let mut billboard = None;
        let mut billboard_seen = false;
        for (rank, entry) in list_entries(&g, root) {
            let Some(list_id) = ref_path(entry).and_then(|p| (p.len() == 2 && p[0] == "lists").then(|| p[1].clone())) else {
                continue;
            };
            let Some(list) = resolve(&g, entry) else { continue };
            let Some(sum) = list.get("componentSummary").and_then(|v| resolve(&g, v)) else { continue };
            let context = sum.get("context").and_then(Value::as_str).unwrap_or_default().to_string();
            let length = sum.get("length").and_then(Value::as_u64).unwrap_or(0) as usize;
            let has_items = rank < rows + HOME_SLACK;
            if context == "billboard" {
                // Only the first billboard row counts; its row is not listed.
                if !billboard_seen && has_items {
                    billboard = list_entries(&g, list).into_iter().next().and_then(|(_, e)| self.billboard_of(&g, e));
                }
                billboard_seen = true;
                continue;
            }
            if length == 0 {
                continue;
            }
            let items = if has_items { parse_titles(&g, list).0 } else { Vec::new() };
            out.push(HomeRow {
                row: Row {
                    rank,
                    id: RowId { generation: 0, list_id },
                    context,
                    name: sum.get("displayName").and_then(Value::as_str).unwrap_or_default().to_string(),
                    length,
                    items,
                },
                fetched: if has_items { per_row } else { 0 },
            });
        }
        Ok((out, billboard))
    }

    /// First `per_row` items of each list, in one request. Lists missing from the answer are left out.
    fn fetch_row_items(&self, list_ids: &[String], per_row: usize) -> Res<HashMap<String, Vec<TitleRef>>> {
        let pinot = {
            let st = self.lock();
            let generation = st.home.as_ref().map(|h| h.generation);
            st.pinot.clone().filter(|p| Some(p.generation) == generation)
        };
        if let Some(p) = pinot {
            return self.pinot_row_items(p, list_ids, per_row);
        }
        let items = json!({"from": 0, "to": per_row - 1});
        let paths: Vec<Value> = list_ids.iter().flat_map(|id| item_paths(json!(["lists", id, items]), POSTER.0)).collect();
        let g = self.path_request("home rows", &paths)?;
        let mut out = HashMap::new();
        for id in list_ids {
            if let Some(list) = g.get("lists").and_then(|l| l.get(id)).and_then(|v| resolve(&g, v)) {
                out.insert(id.clone(), parse_titles(&g, list).0);
            }
        }
        Ok(out)
    }

    /// `fetch_row_items` of a Pinot home: the stored video ids; a row cleared after playback is
    /// asked again with its section cursor first. One Falcor `videos` request for all rows.
    fn pinot_row_items(&self, p: PinotHome, list_ids: &[String], per_row: usize) -> Res<HashMap<String, Vec<TitleRef>>> {
        let mut want: Vec<(String, Vec<u64>)> = Vec::new();
        for id in list_ids {
            let Some(mut r) = p.rows.get(id).cloned() else { continue };
            if r.stale {
                if !r.pageable {
                    continue;
                }
                let Some(sec) = self.fetch_section(&p.page_id, id, &r, pinot::CAROUSEL_PAGE_SIZE).map_err(|e| pinot_err("home rows", e))? else {
                    continue;
                };
                (r.ids, r.more, r.stale) = (sec.ids, sec.more, false);
                self.update_pinot_row(p.generation, id, &r);
            }
            want.push((id.clone(), r.ids.into_iter().take(per_row).collect()));
        }
        let mut ids: Vec<u64> = Vec::new();
        for id in want.iter().flat_map(|(_, v)| v) {
            if !ids.contains(id) {
                ids.push(*id);
            }
        }
        let g = self.videos_graph("home rows", &ids, None)?;
        Ok(want.into_iter().map(|(l, v)| (l, self.titles_in("home rows", &g, &v))).collect())
    }

    /// Store the refreshed row `list_id` of the Pinot home of `generation`.
    fn update_pinot_row(&self, generation: u64, list_id: &str, row: &PinotRow) {
        let mut st = self.lock();
        if let Some(p) = st.pinot.as_mut().filter(|p| p.generation == generation) {
            p.rows.insert(list_id.to_string(), row.clone());
        }
    }

    /// The home and row caches dropped because row `id` is gone (rule 2 of docs/catalog/api.md
    /// 6.2). Only a row of the current home may drop it: a newer home has its own list ids.
    fn drop_gone_row(st: &mut State, id: &RowId) {
        if id.generation == st.generation {
            st.home = None;
            st.rows.retain(|(l, _), _| *l != id.list_id);
        }
    }

    /// One page of a row of a Pinot home: the stored video ids; past them, the section again with
    /// the cursor of the section before (`FetchMoreSections`, `carouselPageSize` up to the end of
    /// the page). Another section in its place: `StaleRow` (docs/catalog/api.md 6.2).
    fn pinot_row(&self, id: &RowId, from: u32, page_id: &str, row: Option<PinotRow>) -> Res<Page<TitleRef>> {
        let Some(mut r) = row else { return Err(CatalogError::StaleRow) };
        let end = from as usize + PAGE as usize;
        if r.pageable && (r.stale || (r.more && r.ids.len() < end)) {
            match self.fetch_section(page_id, &id.list_id, &r, end).map_err(|e| pinot_err("row", e))? {
                Some(sec) => {
                    (r.ids, r.more, r.stale) = (sec.ids, sec.more, false);
                    self.update_pinot_row(id.generation, &id.list_id, &r);
                }
                None => {
                    Self::drop_gone_row(&mut self.lock(), id);
                    return Err(CatalogError::StaleRow);
                }
            }
        }
        let slice = &r.ids[(from as usize).min(r.ids.len())..end.min(r.ids.len())];
        let items = if slice.is_empty() { Vec::new() } else { self.titles_in("row", &self.videos_graph("row", slice, None)?, slice) };
        // An empty page ends the row, even when the service still says `more` (it may cap
        // `carouselPageSize`): no next page that would come back empty again.
        let next = (!slice.is_empty() && (end < r.ids.len() || (r.more && r.pageable))).then(|| from.checked_add(PAGE)).flatten();
        let page = Page { items, next };
        let mut st = self.lock();
        if id.generation == st.generation {
            st.rows.insert((id.list_id.clone(), from), Cached { at: self.now(), value: page.clone() });
        }
        Ok(page)
    }

    /// One page of a row. Rules 1 and 2 of docs/catalog/api.md 6.2: `StaleRow` without a request
    /// when `id` comes from an older home; `StaleRow` and the home cache dropped when the list is gone.
    pub fn row(&self, id: &RowId, from: u32) -> Res<Page<TitleRef>> {
        let pinot = {
            let st = self.lock();
            if id.generation != st.generation {
                return Err(CatalogError::StaleRow);
            }
            if let Some(c) = st.rows.get(&(id.list_id.clone(), from)).filter(|c| self.fresh(c.at, TTL_HOME)) {
                return Ok(c.value.clone());
            }
            st.pinot.as_ref().filter(|p| p.generation == id.generation).map(|p| (p.page_id.clone(), p.rows.get(&id.list_id).cloned()))
        };
        if let Some((page_id, r)) = pinot {
            return self.pinot_row(id, from, &page_id, r);
        }
        let Some(to) = from.checked_add(PAGE - 1) else { return Ok(Page { items: Vec::new(), next: None }) };
        let range = json!({"from": from, "to": to});
        let mut paths = item_paths(json!(["lists", id.list_id, range]), POSTER.0);
        paths.push(json!(["lists", id.list_id, "componentSummary"]));
        let g = self.path_request("row", &paths)?;
        let list = g.get("lists").and_then(|l| l.get(&id.list_id)).and_then(|v| resolve(&g, v));
        let mut st = self.lock();
        let Some(list) = list else {
            Self::drop_gone_row(&mut st, id);
            return Err(CatalogError::StaleRow);
        };
        let (items, count) = parse_titles(&g, list);
        let page = Page { items, next: if count >= PAGE as usize { from.checked_add(PAGE) } else { None } };
        if id.generation == st.generation {
            st.rows.insert((id.list_id.clone(), from), Cached { at: self.now(), value: page.clone() });
        }
        Ok(page)
    }

    /// One user action on a row (rules 4 to 6 of docs/catalog/api.md 6.2): on `StaleRow`, fetch the
    /// home once, find the row with the same context and name (closest rank), and read the same `from`.
    /// No match: the first row from 0. A second `StaleRow` is returned as is (show the retry message).
    pub fn row_op(&self, old: &Row, from: u32, rows: usize, per_row: usize) -> Res<RowOutcome> {
        match self.row(&old.id, from) {
            Err(CatalogError::StaleRow) => {}
            r => return r.map(RowOutcome::Page),
        }
        let home = self.home(rows, per_row)?;
        let (index, matched, from) = match match_row(&home, old) {
            Some(i) => (i, true, from),
            None if !home.rows.is_empty() => (0, false, 0),
            None => return Err(CatalogError::StaleRow),
        };
        let page = self.row(&home.rows[index].id, from)?;
        Ok(RowOutcome::Refreshed { home, index, matched, page })
    }

    pub fn details(&self, id: u64) -> Res<Details> {
        let epoch = {
            let st = self.lock();
            if let Some(c) = st.details.get(&id).filter(|c| self.fresh(c.at, TTL_DETAILS)) {
                return Ok(c.value.clone());
            }
            st.profile_epoch
        };
        let fields = [
            "title", "summary", "synopsis", "releaseYear", "maturity", "runtime", "seasonCount", "episodeCount",
            "bookmarkPosition", "creditsOffset", "requestId", "trackIds", "numSeasonsLabel", "delivery", "inRemindMeList",
        ];
        // `current`: the show's current episode (UX-DETAILS). **[不確定]** The web client asks for
        // `["videos",<id>,"current",...]` (docs/qa/R-UXDATA-obs.md line 109); its `summary` is
        // not checked with a real account yet.
        let paths = [
            json!(["videos", [id], fields]),
            json!(["videos", [id], "boxarts", BACKDROP.0, "jpg"]),
            json!(["videos", [id], "current", "summary"]),
            // UX-REMIND (lead decision 175 item 3): `isPlayable` false is a title not out yet.
            json!(["videos", [id], "availability"]),
        ];
        let g = self.path_request("details", &paths)?;
        let v = g
            .get("videos")
            .and_then(|vs| vs.get(id.to_string()))
            .and_then(|v| resolve(&g, v))
            .ok_or_else(|| CatalogError::Api(format!("no data for video {id}")))?;
        let summary = field(&g, v, "summary");
        let kind = Kind::parse(summary.and_then(|s| s.get("type")).and_then(Value::as_str));
        let tracks = field(&g, v, "trackIds");
        let track_key = if kind == Kind::Episode { "trackId_jawEpisode" } else { "trackId_jaw" };
        let facts = title_facts_in(&g, v);
        (self.log)(&extra_keys_diag(&g, v));
        let d = Details {
            id: id.to_string(),
            kind,
            title: str_field(&g, v, "title"),
            synopsis: str_field(&g, v, "synopsis"),
            year: facts.year,
            maturity: facts.maturity,
            runtime_s: secs(field(&g, v, "runtime")),
            season_count: secs(field(&g, v, "seasonCount")),
            episode_count: secs(field(&g, v, "episodeCount")),
            bookmark_s: secs(field(&g, v, "bookmarkPosition")),
            credits_offset_s: secs(field(&g, v, "creditsOffset")),
            // UX-SKIP: the intro source is not observed yet (lead decision, issue #325).
            intro_s: None,
            recap_s: None,
            request_id: field(&g, v, "requestId").and_then(|r| r.as_str().map(str::to_string).or_else(|| r.as_u64().map(|n| n.to_string()))),
            track_id: num(tracks.and_then(|t| t.get(track_key))),
            backdrop: image(&g, v, "boxarts", BACKDROP),
            current_episode: (kind == Kind::Show).then(|| current_episode(&g, v)).flatten(),
            // REQ-UX-078 (UX-DETAIL-FILL-NF). The right column comes from `DetailModal`.
            extra: Box::new(DetailsExtra {
                kind_text: facts.kind_text,
                quality: facts.quality,
                maturity_reason: facts.maturity_reason,
                playable: availability(v).map(|a| a.playable),
                in_remind_list: field(&g, v, "inRemindMeList").and_then(flag_value),
                ..Default::default()
            }),
        };
        self.store(epoch, |st, at| {
            st.details.insert(id, Cached { at, value: d.clone() });
        });
        Ok(d)
    }

    /// The seasons of show `show_id` (REQ-UX-071, lead decision 163 item 1): one GraphQL
    /// `PreviewModalEpisodeSelector`. `seasonCount` is the season count of the cached details
    /// (`SEASON_COUNT_FALLBACK` without them). Cached by show.
    pub fn seasons(&self, show_id: u64) -> Res<Vec<Season>> {
        let (epoch, count) = {
            let st = self.lock();
            if let Some(c) = st.seasons.get(&show_id).filter(|c| self.fresh(c.at, TTL_DETAILS)) {
                return Ok(c.value.clone());
            }
            (st.profile_epoch, st.details.get(&show_id).and_then(|c| c.value.season_count).filter(|&n| n > 0).unwrap_or(SEASON_COUNT_FALLBACK))
        };
        let text = self.persisted("seasons", SEASONS_OPERATION, &seasons_body(show_id, count))?;
        let out = parse_seasons(&text)?;
        self.store(epoch, |st, at| {
            st.seasons.insert(show_id, Cached { at, value: out.clone() });
        });
        Ok(out)
    }

    /// The episodes of season `season_id` (REQ-UX-071, lead decision 163 item 1): from 0, one
    /// GraphQL `PreviewModalEpisodeSelectorSeasonEpisodes` (30 episodes, one page). When its
    /// `hasNextPage` is true the season is read with the Falcor paths (`episodes_falcor`), from 0
    /// and on, and one line `[catalog] episodes season=<id> fallback=falcor` is logged. Cached by
    /// season and start (a season switch sends one request).
    pub fn episodes(&self, season_id: u64, from: u32) -> Res<Page<Episode>> {
        let epoch = {
            let st = self.lock();
            if let Some(c) = st.episodes.get(&(season_id, from)).filter(|c| self.fresh(c.at, TTL_DETAILS)) {
                return Ok(c.value.clone());
            }
            st.profile_epoch
        };
        let page = if from == 0 {
            let text = self.persisted("episodes", EPISODES_OPERATION, &episodes_body(season_id))?;
            let (items, has_next) = parse_season_episodes(&text)?;
            if has_next {
                (self.log)(&format!("[catalog] episodes season={season_id} fallback=falcor"));
                self.episodes_falcor(season_id, 0)?
            } else {
                Page { items, next: None }
            }
        } else {
            self.episodes_falcor(season_id, from)?
        };
        self.store(epoch, |st, at| {
            st.episodes.insert((season_id, from), Cached { at, value: page.clone() });
        });
        Ok(page)
    }

    /// One page of the episodes of a season with the Falcor paths (the way of a season with more
    /// than 30 episodes, REQ-UX-071). The episodes have no availability: all can be played.
    fn episodes_falcor(&self, season_id: u64, from: u32) -> Res<Page<Episode>> {
        let Some(to) = from.checked_add(PAGE - 1) else { return Ok(Page { items: Vec::new(), next: None }) };
        let range = json!({"from": from, "to": to});
        let paths = [
            json!(["seasons", season_id, "episodes", range, EPISODE_FIELDS]),
            json!(["seasons", season_id, "episodes", range, "interestingMoment", POSTER.0, "jpg"]),
        ];
        let g = self.path_request("episodes", &paths)?;
        let list = get_path(&g, &["seasons", &season_id.to_string(), "episodes"]);
        let entries = list.map(|l| list_entries(&g, l)).unwrap_or_default();
        let count = entries.len();
        let mut items = Vec::new();
        for (_, entry) in entries {
            let Some(v) = resolve(&g, entry) else { continue };
            let sum = field(&g, v, "summary");
            let Some(id) = num(sum.and_then(|s| s.get("id"))).or_else(|| ref_id(entry)) else { continue };
            items.push(Episode {
                id: id.to_string(),
                season: secs(sum.and_then(|s| s.get("season"))).unwrap_or(0),
                number: secs(sum.and_then(|s| s.get("episode"))).unwrap_or(0),
                title: str_field(&g, v, "title"),
                runtime_s: secs(field(&g, v, "runtime")),
                bookmark_s: secs(field(&g, v, "bookmarkPosition")),
                credits_offset_s: secs(field(&g, v, "creditsOffset")),
                intro_s: None,
                recap_s: None,
                still: image(&g, v, "interestingMoment", POSTER),
                synopsis: Some(str_field(&g, v, "synopsis")).filter(|s| !s.is_empty()),
                unreleased: false,
                avail_text: None,
            });
        }
        Ok(Page { items, next: if count >= PAGE as usize { from.checked_add(PAGE) } else { None } })
    }

    /// The current episode of each show of `ids` (UX-CARD, lead decision 112): one request,
    /// `["videos",[<ids>],"current",ITEM_FIELDS]`. The `current` node is read as
    /// `details` reads it (`current_episode`). A show without one is not in the result. Not
    /// cached here: the browse model keeps the result until the home loads again.
    pub fn current(&self, ids: &[u64]) -> Res<Vec<(u64, CurrentEp)>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let g = self.path_request("current", &[json!(["videos", ids, "current", ITEM_FIELDS])])?;
        Ok(ids.iter().filter_map(|&id| Some((id, parse_current(&g, id)?))).collect())
    }

    /// The postplay data of `id` (the episode that plays): Falcor call `["videos",<id>,"postplay"]`
    /// (the service does not answer a get of this path, docs/triage/DEF-NEXT-START-POS.md 8.1).
    /// None when there is none, its format is not known, or the request fails; one log line
    /// `postplay: none (<reason>)` then. The reason has no response body.
    pub fn postplay(&self, id: u64) -> Option<PostPlay> {
        let r = self
            .call_request("postplay", &json!(["videos", id, "postplay"]), &POSTPLAY_PARAMS)
            .map_err(|e| format!("request failed: {e}"))
            .and_then(|g| parse_postplay(&g, id).map_err(str::to_string));
        match r {
            Ok(p) => {
                (self.log)(&format!("[catalog] postplay id={id}: next={} seamless_ms={}", p.next_id, p.next_start_ms));
                Some(p)
            }
            Err(why) => {
                (self.log)(&format!("[catalog] postplay: none ({why})"));
                None
            }
        }
    }

    /// Up to 47 results in one page (`next` is None); an empty page means no result.
    /// Ids come from the GraphQL search (docs/catalog/api.md 2.5), titles and posters from the
    /// Falcor `videos` paths, in GraphQL order. A GraphQL failure is an error, never an empty page.
    pub fn search(&self, term: &str, from: u32) -> Res<Page<TitleRef>> {
        let term = term.trim();
        if term.is_empty() || from != 0 {
            return Ok(Page { items: Vec::new(), next: None });
        }
        let key = (term.to_string(), from);
        let epoch = {
            let st = self.lock();
            if let Some(c) = st.search.get(&key).filter(|c| self.fresh(c.at, TTL_SEARCH)) {
                return Ok(c.value.clone());
            }
            st.profile_epoch
        };
        let found = self.search_ids(term)?;
        if let Some(line) = found.skipped_log() {
            (self.log)(&line);
        }
        let mut ids = found.ids;
        ids.truncate(SEARCH_MAX as usize);
        let mut items = if ids.is_empty() { Vec::new() } else { self.search_titles(&ids)? };
        if let Some(line) = catalog_gql::keep_titles(&mut items, &found.check) {
            (self.log)(&line);
        }
        let page = Page { items, next: None };
        self.store(epoch, |st, at| {
            st.search.insert(key, Cached { at, value: page.clone() });
        });
        Ok(page)
    }

    /// GraphQL `SearchPageQueryResults`: video ids in answer order. HTTP 404 or 401 re-reads
    /// `/browse` and tries once more, as `path_request`.
    fn search_ids(&self, term: &str) -> Res<catalog_gql::SearchIds> {
        let body = catalog_gql::search_body(term);
        let mut refreshed = false;
        loop {
            let headers = catalog_gql::headers(&msl::read_site(&self.site), &self.cookies, term);
            let (code, text) = self.post_retry("search", catalog_gql::URL, &headers, &body)?;
            match code {
                200 => {
                    return catalog_gql::parse_search(&text).map_err(|e| match e {
                        GqlError::Parse(m) => CatalogError::Parse(format!("search: GraphQL {m}")),
                        GqlError::Errors(m) => CatalogError::Api(format!("search: GraphQL error: {m}")),
                    })
                }
                401 | 404 if !refreshed => {
                    (self.log)(&format!("[catalog] search: GraphQL HTTP {code}, reading /browse again"));
                    self.refresh_site()?;
                    refreshed = true;
                }
                c => return Err(CatalogError::Api(format!("search: GraphQL HTTP {c}"))),
            }
        }
    }

    /// Titles and posters of `ids` (Falcor `videos`), in the order of `ids`. Ids without a
    /// `videos` entry are dropped and logged with the graph key names only.
    fn search_titles(&self, ids: &[u64]) -> Res<Vec<TitleRef>> {
        let g = self.videos_graph("search", ids, None)?;
        Ok(self.titles_in("search", &g, ids))
    }

    /// One web UI GraphQL persisted query (`op`, JSON `body`) with the headers of `gql_headers`.
    /// HTTP 404 or 401 re-reads `/browse` and tries once more, as `search_ids`. Returns the
    /// answer text of HTTP 200. `what`: the request name in logs and errors.
    fn persisted(&self, what: &str, op: &str, body: &str) -> Res<String> {
        let mut refreshed = false;
        loop {
            let headers = gql_headers(&msl::read_site(&self.site), &self.cookies, op);
            let (code, text) = self.post_retry(what, catalog_gql::URL, &headers, body)?;
            match code {
                200 => return Ok(text),
                401 | 404 if !refreshed => {
                    (self.log)(&format!("[catalog] {what}: GraphQL HTTP {code}, reading /browse again"));
                    self.refresh_site()?;
                    refreshed = true;
                }
                c => return Err(CatalogError::Api(format!("{what}: GraphQL HTTP {c}"))),
            }
        }
    }

    /// The GraphQL `DetailModal` of title `id` (DEF-TRAILER-NOID lead decision 138): the request
    /// the web UI sends first when it opens a details page. Cached for `TTL_DETAILS` by title
    /// (UX-HOVERCARD-NF: the open card and the details page share one request). Logs one line of
    /// key names (`parse_detail_modal`) when it sends.
    pub fn detail_modal(&self, id: u64) -> Res<DetailModal> {
        let epoch = {
            let st = self.lock();
            if let Some(c) = st.modals.get(&id).filter(|c| self.fresh(c.at, TTL_DETAILS)) {
                return Ok(c.value.clone());
            }
            st.profile_epoch
        };
        let text = self.persisted("detailmodal", DETAIL_MODAL_OPERATION, &detail_modal_body(id))?;
        let (m, diag) = parse_detail_modal(&text)?;
        (self.log)(&diag);
        (self.log)(&supplementals_diag(&m.entity));
        (self.log)(&right_diag(&m));
        (self.log)(&links_diag(&m));
        self.store(epoch, |st, at| {
            st.modals.insert(id, Cached { at, value: m.clone() });
        });
        Ok(m)
    }

    /// Add title `id` to my list (`add`) or remove it (UX-MYLIST-NF): one GraphQL `AddToPlaylist`
    /// or `RemoveFromPlaylist`. `trackId` is the `track_id` of the cached details of `id`, else
    /// `null` (no extra request). Returns `add`.
    pub fn set_in_list(&self, id: u64, add: bool) -> Res<bool> {
        let track_id = self.lock().details.get(&id).and_then(|c| c.value.track_id);
        let op = if add { ADD_LIST_OPERATION } else { REMOVE_LIST_OPERATION };
        let text = self.persisted("list", op, &list_body(id, track_id, add))?;
        check_list_answer(&text)?;
        (self.log)(&format!("[catalog] list op={op} track_id={}", if track_id.is_some() { "yes" } else { "no" }));
        Ok(add)
    }

    /// Set the reminder of title `id` (`add`) or take it off (UX-REMIND, REQ-UX-082): one GraphQL
    /// `AddReminder` or `RemoveReminder`, with the same `variables` as the list requests (lead
    /// decision 175 item 1). Returns the `isInRemindMeList` and `isInPlaylist` of the answer. The cached
    /// details of `id` take the new state. The log line has no id and no title.
    pub fn set_reminder(&self, id: u64, add: bool) -> Res<service::Reminder> {
        let track_id = self.lock().details.get(&id).and_then(|c| c.value.track_id);
        let op = if add { ADD_REMINDER_OPERATION } else { REMOVE_REMINDER_OPERATION };
        let text = self.persisted("remind", op, &reminder_body(id, track_id, add))?;
        let ans = parse_reminder_answer(&text, add)?;
        (self.log)(&format!("[catalog] reminder op={op} track_id={}", if track_id.is_some() { "yes" } else { "no" }));
        if let Some(c) = self.lock().details.get_mut(&id) {
            c.value.extra.in_remind_list = Some(ans.on);
        }
        Ok(ans)
    }

    /// Set the thumb rating of title `id` to 讚 (`up`) or to none (UX-RATING-NF): one GraphQL
    /// `SetEntityThumbRating`. `trackId` is the `track_id` of the cached details of `id` as a
    /// number, else `null` (no extra request). Returns whether the title is rated 讚 after the
    /// call, as the answer says (`check_thumb_answer`). The cached `DetailModal` follows.
    pub fn set_thumb(&self, id: u64, up: bool) -> Res<bool> {
        let track_id = self.lock().details.get(&id).and_then(|c| c.value.track_id);
        let text = self.persisted("thumb", THUMB_OPERATION, &thumb_body(id, track_id, up))?;
        let now_up = check_thumb_answer(&text, up)?;
        if let Some(c) = self.lock().modals.get_mut(&id) {
            c.value.thumb_rating = Some(if now_up { THUMB_UP } else { THUMB_UNRATED }.to_string());
        }
        (self.log)(&format!("[catalog] thumb rating={} track_id={}", if now_up { "UP" } else { "UNRATED" }, if track_id.is_some() { "yes" } else { "no" }));
        Ok(now_up)
    }

    /// The trailer items of `ids` (UX-TRAILER-LIST, lead decision 141 addendum): one GraphQL
    /// `DetailModalTrailers` with `videoIds` (the `supplemental_ids` of the `DetailModal`). Not
    /// cached. Logs one line of key names and counts (`parse_trailers`).
    pub fn detail_modal_trailers(&self, ids: &[String]) -> Res<Vec<Trailer>> {
        let text = self.persisted("trailers", TRAILERS_OPERATION, &trailers_body(ids))?;
        let (items, diag) = parse_trailers(&text)?;
        (self.log)(&diag);
        Ok(items)
    }

    /// The "類似影片" of a details page (UX-DETAIL-SIMILAR, REQ-UX-012, lead decision 74 way A,
    /// DEF-SIMILAR-IDS lead decision 140): one GraphQL `VideoDetailsModalSimilars` with `ids`, the
    /// `similars[].videoId` of the title's `DetailModal` in its order. Not cached. Logs one line of
    /// key names (`parse_similars`).
    pub fn similars(&self, ids: &[String]) -> Res<Vec<Similar>> {
        let kids = {
            let guid = msl::read_site(&self.site).profile_guid.clone();
            self.lock().kids_ids.contains(&guid)
        };
        let text = self.persisted("similars", SIMILARS_OPERATION, &similars_body(ids, kids))?;
        let (items, diag) = parse_similars(&text)?;
        (self.log)(&diag);
        Ok(items)
    }

    /// The "《系列名》選集" cards of a movie (UX-DETAIL-COLLECTION-NF, REQ-UX-081, lead decision
    /// 139): one GraphQL `PreviewModalVideoTitleGroup` with `ids`, the siblings of the title's
    /// `DetailModal` series in its order. Not cached. Logs one line of key names
    /// (`parse_title_group`).
    pub fn title_group(&self, ids: &[String]) -> Res<Vec<Similar>> {
        let text = self.persisted("titlegroup", TITLE_GROUP_OPERATION, &title_group_body(ids))?;
        let (items, diag) = parse_title_group(&text)?;
        (self.log)(&diag);
        Ok(items)
    }

    /// What a details page of title `id` gets after its details (`Source::detail_more`):
    /// `DetailModal`, then, when it has similar ids, `VideoDetailsModalSimilars` with them, then,
    /// when it is a movie of a series, `PreviewModalVideoTitleGroup` (`DetailModal::collection`).
    /// A failed `DetailModal` is the error (no trailer, no other request). No similar ids: no
    /// similars request, one log line, no cards. No series: no title group request.
    pub fn detail_more(&self, id: u64) -> Res<DetailMore> {
        let mut modal = self.detail_modal(id)?;
        let similars = if modal.similar_ids.is_empty() {
            (self.log)("[catalog] similars not sent: the DetailModal has no similars");
            Ok(Vec::new())
        } else {
            self.similars(&modal.similar_ids)
        };
        // UX-TRAILER-LIST (lead decision 141 addendum): with supplemental ids, one
        // `DetailModalTrailers`; the list is the `promoVideo` item, then its videos. A failure:
        // the `promoVideo` item only, one log line.
        if !modal.supplemental_ids.is_empty() {
            match self.detail_modal_trailers(&modal.supplemental_ids) {
                Ok(videos) => {
                    let promo = modal.trailer_id.clone().map(Trailer::id_only);
                    modal.trailers = promo.into_iter().chain(videos.into_iter().filter(|v| Some(&v.id) != modal.trailer_id.as_ref())).collect();
                }
                Err(e) => (self.log)(&format!("[catalog] trailers failed ({e}): the promoVideo item only")),
            }
        }
        modal.collection = modal.title_group.as_ref().map(|g| self.title_group(&g.ids).map(|cards| Collection { name: g.name.clone(), cards }));
        Ok(DetailMore { trailer_id: modal.trailer_id.clone(), modal: Some(modal), similars })
    }

    /// The person page of person `id` (UX-DETAIL-LINKS, REQ-UX-087 (1)): the 2 Falcor `person`
    /// paths of the web UI (docs/qa/NF-OBS-LINKS.md L2), then the titles and posters of the
    /// videos it lists in one Falcor `videos` request, as every other page. The name and the
    /// ids are never logged. Not cached.
    pub fn person(&self, id: u64) -> Res<PersonPage> {
        let paths = [
            json!(["person", id, ["id", "listId", "name", "requestId", "trackIds"]]),
            json!(["person", id, {"from": 0, "to": 48}, ["availability", "episodeCount", "inRemindMeList", "itemSummary", "queue", "summary"]]),
        ];
        let g = self.path_request("person", &paths)?;
        let node = get_path(&g, &["person", &id.to_string()]).and_then(|n| resolve(&g, n)).ok_or_else(|| CatalogError::Parse("person: no person in the answer".into()))?;
        let name = str_field(&g, node, "name");
        let mut ids: Vec<u64> = Vec::new();
        for id in list_entries(&g, node).into_iter().filter_map(|(_, e)| ref_id(e)) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        (self.log)(&format!("[catalog] person titles={} name={}", ids.len(), if name.is_empty() { "no" } else { "yes" }));
        // Titles and posters come from the `itemSummary` of the answer itself (lead decision 74:
        // only the requests of the web UI). Only the ids the answer has no title or poster for
        // go in one Falcor `videos` request.
        let mut found: Vec<Option<TitleRef>> = ids.iter().map(|id| item_summary_title(&g, *id)).collect();
        let missing: Vec<u64> = ids.iter().zip(&found).filter(|(_, f)| f.is_none()).map(|(id, _)| *id).collect();
        (self.log)(&format!("[catalog] person itemSummary titles={} missing={}", ids.len() - missing.len(), missing.len()));
        if !missing.is_empty() {
            let more = self.videos_graph("person", &missing, None)?;
            for (id, slot) in ids.iter().zip(found.iter_mut()) {
                if slot.is_none() {
                    *slot = parse_title(&more, &json!({"$type": "ref", "value": ["videos", id.to_string()]}));
                }
            }
        }
        Ok(PersonPage { name, items: found.into_iter().flatten().collect() })
    }

    /// The genre page of genre `genre_id` (UX-DETAIL-LINKS, REQ-UX-087 (2)): the `categoryId`
    /// (`genre-<id>`), one `GetBrowsePage` (8 sections, as the web UI), then the titles and
    /// posters of the first `per_row` videos of its rows in one Falcor `videos` request. `more`
    /// is where `FetchMoreSections` goes on. Not cached. Logs counts only.
    pub fn genre(&self, genre_id: u64, _rows: usize, per_row: usize) -> Res<GenrePage> {
        let category = pinot::genre_category_id(genre_id);
        self.genre_of(&category, per_row, false)
    }

    /// The first sections of the genre page of `category`, with the billboard when `billboard`.
    fn genre_of(&self, category: &str, per_row: usize, billboard: bool) -> Res<GenrePage> {
        let body = pinot::browse_page_body(category, pinot::SECTION_COUNT, pinot::CAROUSEL_PAGE_SIZE);
        let text = self.persisted("genre page", pinot::BROWSE_PAGE_OPERATION, &body)?;
        let (page_id, sections) = pinot::parse_browse_page(&text).map_err(|e| {
            if e == PinotError::Errors {
                (self.log)(&format!("[catalog] pinot errors: {}", pinot::errors_diag(&text)));
                (self.log)(&format!("[catalog] pinot error detail: {}", pinot::errors_detail(&text)));
            }
            CatalogError::Parse(format!("genre page: {e}"))
        })?;
        self.genre_rows("genre page", page_id, sections, per_row, billboard)
    }

    /// The page of genre `genre_id` as a top bar page (UX-NAV-GENRE, REQ-UX-060 (1)): the genre
    /// page with its billboard (the one `GetBrowsePage` gives, its title from the same Falcor
    /// request), and the genres of the 類型 menu (`GetGenreSubgenres`). A menu that fails is
    /// empty, one log line; the page is shown without it.
    pub fn feed(&self, genre_id: u64, per_row: usize) -> Res<FeedPage> {
        let category = pinot::genre_category_id(genre_id);
        let page = self.genre_of(&category, per_row, true)?;
        let genres = match self.persisted("genre subgenres", pinot::SUBGENRES_OPERATION, &pinot::subgenres_body(&category)).and_then(|text| {
            pinot::parse_subgenres(&text).map(|(g, skipped)| {
                if skipped > 0 && g.is_empty() {
                    (self.log)(&format!("[netflix] genre subgenres skipped={skipped}"));
                }
                g
            }).map_err(|e| {
                if e == PinotError::Errors {
                    (self.log)(&format!("[catalog] pinot errors: {}", pinot::errors_diag(&text)));
                }
                CatalogError::Parse(format!("genre subgenres: {e}"))
            })
        }) {
            Ok(g) => g,
            Err(e) => {
                (self.log)(&format!("[catalog] genre subgenres failed ({e})"));
                Vec::new()
            }
        };
        (self.log)(&format!("[catalog] genre subgenres n={}", genres.len()));
        Ok(FeedPage { page, genres: genres.into_iter().map(|(id, name)| Subgenre { id, name }).collect(), lang: None })
    }

    /// The 最新熱門 page (UX-NAV-NEW, REQ-UX-060 (2), lead decision 176 point 1): GET `/latest`,
    /// the rows 0 to 3 from the `falcorCache` of the page (no other request), and in `more` the
    /// loco of the next rows. No billboard and no 類型 menu. Not cached. Logs counts only.
    pub fn latest(&self, per_row: usize) -> Res<FeedPage> {
        let (code, html) = self.with_retry("latest page", || self.http.latest(&self.cookies))?;
        if code != 200 {
            return Err(CatalogError::Api(format!("latest page: HTTP {code}")));
        }
        let page = netflix_latest::parse_page(&html, per_row.clamp(1, PAGE as usize)).map_err(|e| CatalogError::Parse(format!("latest page: {e}")))?;
        let more = page.loco.map(|l| GenreMore { page_id: format!("{}{l}", netflix_latest::MORE_PREFIX), after: netflix_latest::CACHED_ROWS.to_string() });
        (self.log)(&format!("[catalog] latest page rows={} more={}", page.rows.len(), if more.is_some() { "yes" } else { "no" }));
        Ok(FeedPage { page: GenrePage { home: Home { generation: 0, rows: page.rows, billboard: None }, more }, genres: Vec::new(), lang: None })
    }

    /// The rows 4 to 50 of the 最新熱門 page: one Falcor `pathEvaluator` request with the 3 paths
    /// of the web page (`netflix_latest::more_paths`). `loco` is the part of `more.page_id` after
    /// `netflix_latest::MORE_PREFIX`. The last rows: `more` is None.
    fn latest_more(&self, loco: &str, per_row: usize) -> Res<GenrePage> {
        let g = self.path_request("latest rows", &netflix_latest::more_paths(loco))?;
        let rows = netflix_latest::parse_more(&g, loco, per_row.clamp(1, PAGE as usize));
        (self.log)(&format!("[catalog] latest rows={}", rows.len()));
        Ok(GenrePage { home: Home { generation: 0, rows, billboard: None }, more: None })
    }

    /// The 按照語言瀏覽 page (UX-NAV-LANG, REQ-UX-060 (3), lead decisions 176 and 180): GET
    /// `/browse/original-audio`, the 2 menus and the first cards from the `falcorCache` of the
    /// page (no other request). Not cached. Logs counts only.
    pub fn languages(&self) -> Res<FeedPage> {
        let (code, html) = self.with_retry("languages page", || self.http.languages(&self.cookies))?;
        if code != 200 {
            return Err(CatalogError::Api(format!("languages page: HTTP {code}")));
        }
        let page = netflix_lang::parse_page(&html).map_err(|e| CatalogError::Parse(format!("languages page: {e}")))?;
        (self.log)(&format!("[catalog] languages page items={} kinds={} options={}", page.items.len(), page.kinds.len(), page.kinds.iter().map(|k| k.languages.len()).sum::<usize>()));
        Ok(netflix_lang::first(page))
    }

    /// The cards of genre `genre` from card `from` on: one Falcor `pathEvaluator` request with the
    /// `path` values of the web page (`netflix_lang::paths`). `from` 0: the first cards of a
    /// picked option.
    fn languages_more(&self, genre: u64, from: usize) -> Res<GenrePage> {
        let g = self.path_request("languages items", &netflix_lang::paths(genre, from))?;
        let cards = netflix_lang::su_items(&g, genre);
        (self.log)(&format!("[catalog] languages items={} from={from}", cards.len()));
        Ok(netflix_lang::reply(genre, from, cards))
    }

    /// The next rows of a genre page: one `FetchMoreSections` (`sectionCount` 8) after `more`.
    pub fn genre_more(&self, more: &GenreMore, _rows: usize, per_row: usize) -> Res<GenrePage> {
        let sections = self.fetch_more(&more.page_id, &more.after, pinot::SECTION_COUNT, pinot::CAROUSEL_PAGE_SIZE).map_err(|e| CatalogError::Parse(format!("genre sections: {e}")))?;
        self.genre_rows("genre sections", more.page_id.clone(), sections, per_row, false)
    }

    /// The rows of `sections` that have videos, with the titles of their first `per_row` videos
    /// (one Falcor `videos` request), and the cursor of the next sections. The rows never page
    /// (`length` is the titles given): a genre row shows what the answer had.
    fn genre_rows(&self, what: &str, page_id: String, sections: Sections, per_row: usize, billboard: bool) -> Res<GenrePage> {
        let per_row = per_row.clamp(1, PAGE as usize);
        let mut listed = Vec::new();
        let (mut billboard_id, mut billboard_seen) = (None, false);
        for (rank, s) in sections.sections.into_iter().enumerate() {
            match s.kind {
                SectionKind::Row(r) if !r.ids.is_empty() && !listed.iter().any(|(_, x): &(usize, pinot::RowSection)| x.id == r.id) => listed.push((rank, r)),
                // The first billboard section of the page, as the home.
                SectionKind::Billboard(p) if billboard && !billboard_seen => {
                    billboard_seen = true;
                    billboard_id = p.and_then(|p| self.promoted_id(&p));
                }
                _ => {}
            }
        }
        // Cards the entities carry are used as they are; the other ids go in one `videos` request.
        let card = |r: &pinot::RowSection, id: u64| {
            r.cards.iter().find(|(i, _)| *i == id).map(|(_, c)| TitleRef {
                id: id.to_string(),
                kind: Kind::parse(Some(&c.kind.to_ascii_lowercase())),
                title: c.title.clone(),
                poster: Some(Image { url: c.poster.0.clone(), width: c.poster.1, height: c.poster.2 }),
                runtime_s: None,
                bookmark_s: None,
                logo: None,
            })
        };
        let mut missing: Vec<u64> = Vec::new();
        for (_, r) in &listed {
            for id in r.ids.iter().take(per_row) {
                if card(r, *id).is_none() && !missing.contains(id) {
                    missing.push(*id);
                }
            }
        }
        (self.log)(&format!("[catalog] {what} cards from answer, missing={}", missing.len()));
        let g = if missing.is_empty() && billboard_id.is_none() { Value::Null } else { self.videos_graph(what, &missing, billboard_id)? };
        let billboard = billboard_id.and_then(|id| self.billboard_of(&g, &json!({"$type": "ref", "value": ["videos", id.to_string()]})));
        let mut rows = Vec::new();
        for (rank, r) in listed {
            let mut items = Vec::new();
            for id in r.ids.iter().take(per_row) {
                if let Some(t) = card(&r, *id).or_else(|| parse_title(&g, &json!({"$type": "ref", "value": ["videos", id.to_string()]}))) {
                    items.push(t);
                }
            }
            if !items.is_empty() {
                rows.push(Row { rank, id: RowId { generation: 0, list_id: r.id }, context: r.context, name: r.name, length: items.len(), items });
            }
        }
        let more = sections.end_cursor.filter(|_| sections.has_next).map(|after| GenreMore { page_id, after });
        (self.log)(&format!("[catalog] {what} rows={} more={}", rows.len(), if more.is_some() { "yes" } else { "no" }));
        Ok(GenrePage { home: Home { generation: 0, rows, billboard }, more })
    }

    /// The `continueWatching` row of the current home (fetched if needed), with its first page.
    /// None: this profile has no such row.
    pub fn continue_watching(&self) -> Res<Option<Row>> {
        let (row, fetched) = {
            let st = self.lock();
            let cached = st.home.as_ref().filter(|h| self.fresh(h.at, TTL_HOME));
            match cached {
                Some(h) => (h.rows.iter().find(|r| r.row.context == "continueWatching").map(|r| r.row.clone()), true),
                None => (None, false),
            }
        };
        let row = match (row, fetched) {
            (Some(r), _) => Some(r),
            (None, true) => None,
            (None, false) => {
                self.home(1, 1)?;
                let st = self.lock();
                st.home.as_ref().and_then(|h| h.rows.iter().find(|r| r.row.context == "continueWatching")).map(|r| r.row.clone())
            }
        };
        let Some(mut row) = row else { return Ok(None) };
        row.items = self.row(&row.id, 0)?.items;
        Ok(Some(row))
    }

    /// The 我的清單 page (UX-NAV-MY, REQ-UX-060): one row, the `queue` row of the home, with its
    /// items in the order of the home. It is the same data as the home: with a fresh home in the
    /// cache no request is sent; without one the home is fetched (`home(rows, per_row)`). A queue
    /// row past the rows with items gets its items as `home` fills rows (one "home rows" request).
    /// No `queue` row (an empty list is not in the home): a page without rows.
    pub fn my_list(&self, rows: usize, per_row: usize) -> Res<Home> {
        let index = match self.queue_index() {
            Some(i) => i,
            None => {
                self.home(rows, per_row)?;
                self.queue_index().flatten()
            }
        };
        let Some(index) = index else { return Ok(Home { generation: self.lock().generation, rows: Vec::new(), billboard: None }) };
        let home = self.home(index + 1, per_row)?;
        Ok(Home { generation: home.generation, rows: home.rows.into_iter().filter(|r| r.context == QUEUE).take(1).collect(), billboard: None })
    }

    /// The index of the `queue` row in the cached home. None: no fresh home in the cache.
    fn queue_index(&self) -> Option<Option<usize>> {
        let st = self.lock();
        let h = st.home.as_ref().filter(|h| self.fresh(h.at, TTL_HOME))?;
        Some(h.rows.iter().position(|r| r.row.context == QUEUE))
    }

    /// After playback: drop the cached details and episode pages of `id`, and the continueWatching
    /// items (the next `home` or `continue_watching` reads them again, without a new generation).
    pub fn invalidate_after_play(&self, id: u64) {
        let mut st = self.lock();
        st.details.remove(&id);
        let key = id.to_string();
        st.episodes.retain(|_, c| !c.value.items.iter().any(|e| e.id == key));
        let mut cw = Vec::new();
        if let Some(h) = st.home.as_mut() {
            for hr in h.rows.iter_mut().filter(|r| r.row.context == "continueWatching") {
                hr.row.items.clear();
                hr.fetched = 0;
                cw.push(hr.row.id.list_id.clone());
            }
        }
        if let Some(p) = st.pinot.as_mut() {
            for r in p.rows.iter_mut().filter(|(l, _)| cw.contains(l)).map(|(_, r)| r) {
                r.stale = true;
            }
        }
        st.rows.retain(|(l, _), _| !cw.contains(l));
    }

    /// The events of the Pinot home now (REQ-UX-089). Sends no request. None of them when the home
    /// came from `loco`.
    pub fn page_events(&self) -> PageEvents {
        let st = self.lock();
        let Some(p) = st.pinot.as_ref().filter(|p| st.home.as_ref().is_some_and(|h| h.generation == p.generation)) else { return PageEvents::default() };
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        PageEvents { exit_player: p.meta.can_update(), timeout_in: p.meta.timeout_in(now_ms) }
    }

    /// The notifications of the Pinot home page now (UX-NOTIFY, REQ-UX-061). Sends no request: the
    /// page that gave the home has them. None: the page has none, or no Pinot home.
    pub fn notifications(&self) -> Option<Vec<pinot::Notification>> {
        self.lock().pinot.as_ref()?.notifications.clone()
    }

    /// Run page event `event` (REQ-UX-089). The log lines are the caller's.
    pub fn update_page(&self, event: PageEvent, rows: usize, per_row: usize) -> Res<PageUpdate> {
        match event {
            PageEvent::Timeout => self.reload_page(rows, per_row),
            PageEvent::ExitPlayer => self.update_page_exit(rows, per_row),
        }
    }

    /// Read the home again, from `/browse` (not from a cache): the timeout event, and an
    /// `UpdatePage` answer that says the page is not found. The old home stays until the new one
    /// is read: a failed read puts it back (no `StaleRow`). On success the cached details of the
    /// cards go too.
    fn reload_page(&self, rows: usize, per_row: usize) -> Res<PageUpdate> {
        let (old_home, old_pinot, epoch) = {
            let mut st = self.lock();
            (st.home.take(), st.pinot.take(), st.profile_epoch)
        };
        self.site.write().unwrap_or_else(|e| e.into_inner()).pinot = None;
        match service::Source::home(self, rows, per_row) {
            Ok(h) => {
                let mut st = self.lock();
                st.rows.clear();
                st.details.clear();
                st.modals.clear();
                Ok(PageUpdate::Reloaded(h))
            }
            Err(e) => {
                let mut st = self.lock();
                if st.profile_epoch == epoch && st.home.is_none() {
                    st.home = old_home;
                    st.pinot = old_pinot;
                }
                Err(e)
            }
        }
    }

    /// `UpdatePage` after a playback. One request, no retry and no log line of its own: the caller
    /// logs the result. A `modifiedPage` replaces the rows with the same section id.
    fn update_page_exit(&self, rows: usize, per_row: usize) -> Res<PageUpdate> {
        let (epoch, generation, page_id, version, action) = {
            let st = self.lock();
            let Some(p) = st.pinot.as_ref().filter(|p| st.home.as_ref().is_some_and(|h| h.generation == p.generation)) else { return Ok(PageUpdate::Unchanged) };
            let (Some(v), Some(a)) = (p.meta.version.clone(), p.meta.exit_action.clone()) else { return Ok(PageUpdate::Unchanged) };
            (st.profile_epoch, p.generation, p.page_id.clone(), v, a)
        };
        let body = pinot::update_page_body(&page_id, &version, &action);
        let headers = pinot::headers(&msl::read_site(&self.site), &self.cookies);
        let (code, text) = inject_check().and_then(|()| self.http.post(catalog_gql::URL, &headers, &body)).map_err(|_| CatalogError::PageUpdate("network".into()))?;
        if code != 200 {
            return Err(CatalogError::PageUpdate(format!("http:{code}")));
        }
        if let Some(k) = pinot::first_error_kind(&text) {
            return Err(CatalogError::PageUpdate(format!("graphql:{k}")));
        }
        let kind = |e: PinotError| CatalogError::PageUpdate(match e {
            PinotError::Field(n) => format!("parse:{n}"),
            _ => "parse:other".into(),
        });
        match pinot::parse_update_page(&text).map_err(kind)? {
            pinot::UpdateAnswer::Unchanged => Ok(PageUpdate::Unchanged),
            pinot::UpdateAnswer::NotFound => self.reload_page(rows, per_row),
            pinot::UpdateAnswer::Modified { version, sections } => self.apply_modified(epoch, generation, version, sections, per_row),
        }
    }

    /// Replace the rows of the home that `sections` (of a `modifiedPage`) give again, by section id.
    /// Returns the replaced rows. Nothing replaced, or the home changed meanwhile: `Unchanged`.
    fn apply_modified(&self, epoch: u64, generation: u64, version: Option<String>, sections: Sections, per_row: usize) -> Res<PageUpdate> {
        let same = |st: &State| st.profile_epoch == epoch && st.pinot.as_ref().is_some_and(|p| p.generation == generation) && st.home.as_ref().is_some_and(|h| h.generation == generation);
        let new: Vec<pinot::RowSection> = {
            let st = self.lock();
            if !same(&st) {
                return Ok(PageUpdate::Unchanged);
            }
            let known = &st.pinot.as_ref().expect("same").rows;
            sections.sections.into_iter().filter_map(|s| match s.kind {
                SectionKind::Row(r) if !r.ids.is_empty() && known.contains_key(&r.id) => Some(r),
                _ => None,
            }).collect()
        };
        let mut ids: Vec<u64> = Vec::new();
        for r in &new {
            for id in r.ids.iter().take(per_row) {
                if !ids.contains(id) {
                    ids.push(*id);
                }
            }
        }
        let g = if new.is_empty() { Value::Null } else { self.videos_graph("home", &ids, None).map_err(|_| CatalogError::PageUpdate("videos".into()))? };
        let mut st = self.lock();
        if !same(&st) {
            return Ok(PageUpdate::Unchanged);
        }
        if let Some(p) = st.pinot.as_mut()
            && version.is_some()
        {
            p.meta.version = version;
        }
        if new.is_empty() {
            return Ok(PageUpdate::Unchanged);
        }
        let mut changed = Vec::new();
        for r in new {
            let items = self.titles_in("home", &g, &r.ids[..r.ids.len().min(per_row)]);
            let length = r.total.unwrap_or(if r.more { r.ids.len() + PAGE as usize } else { r.ids.len() });
            if let Some(hr) = st.home.as_mut().and_then(|h| h.rows.iter_mut().find(|x| x.row.id.list_id == r.id)) {
                hr.row.name = r.name.clone();
                hr.row.context = r.context.clone();
                hr.row.length = length;
                hr.row.items = items;
                hr.fetched = per_row;
                changed.push(hr.row.clone());
            }
            if let Some(pr) = st.pinot.as_mut().and_then(|p| p.rows.get_mut(&r.id)) {
                pr.ids = r.ids;
                pr.more = r.more;
                pr.stale = false;
            }
        }
        let ids: Vec<String> = changed.iter().map(|r| r.id.list_id.clone()).collect();
        st.rows.retain(|(l, _), _| !ids.contains(l));
        st.details.clear();
        st.modals.clear();
        if changed.is_empty() {
            return Ok(PageUpdate::Unchanged);
        }
        Ok(PageUpdate::Modified(Home { generation, rows: changed, billboard: None }))
    }

    /// POST the paths to shakti (Falcor get); returns the `jsonGraph`.
    fn path_request(&self, what: &str, paths: &[Value]) -> Res<Value> {
        let body: Vec<String> = paths.iter().map(|p| format!("path={}", form_encode(&p.to_string()))).collect();
        self.falcor_request(what, QUERY, &body)
    }

    /// POST a Falcor call to shakti: `callPath=<path>`, one `param=` per value of `params` (JSON
    /// text, sent in order). Returns the `jsonGraph`.
    fn call_request(&self, what: &str, call_path: &Value, params: &[&str]) -> Res<Value> {
        let mut body = vec![format!("callPath={}", form_encode(&call_path.to_string()))];
        body.extend(params.iter().map(|p| format!("param={}", form_encode(p))));
        self.falcor_request(what, CALL_QUERY, &body)
    }

    /// POST `body` (form fields, `authURL` is added last) to `pathEvaluator?<query>`; returns the
    /// `jsonGraph`. Connection errors are retried 3 times; HTTP 404 or 401 re-reads `/browse` and
    /// tries once more.
    fn falcor_request(&self, what: &str, query: &str, fields: &[String]) -> Res<Value> {
        let mut refreshed = false;
        loop {
            let (url, headers, body) = {
                let s = msl::read_site(&self.site);
                if s.auth_url.is_empty() || s.api_url.is_empty() {
                    return Err(CatalogError::Parse(format!(
                        "reactContext without authURL or memberapi ({})",
                        s.catalog_diag
                    )));
                }
                let mut body = fields.to_vec();
                body.push(format!("authURL={}", form_encode(&s.auth_url)));
                let headers = vec![
                    ("User-Agent", msl::UA.to_string()),
                    ("Cookie", self.cookies.header()),
                    ("Accept", "*/*".to_string()),
                    ("Content-Type", "application/x-www-form-urlencoded".to_string()),
                    ("x-netflix.nq.stack", "prod".to_string()),
                    ("x-netflix.request.client.user.guid", s.profile_guid.clone()),
                ];
                (format!("{}/pathEvaluator?{query}", s.api_url), headers, body.join("&"))
            };
            let (code, text) = self.post_retry(what, &url, &headers, &body)?;
            match code {
                200 => return parse_graph(what, &text),
                401 | 404 if !refreshed => {
                    (self.log)(&format!("[catalog] {what}: HTTP {code}, reading /browse again"));
                    self.refresh_site()?;
                    refreshed = true;
                }
                c => return Err(CatalogError::Api(format!("{what}: HTTP {c}"))),
            }
        }
    }

    fn post_retry(&self, what: &str, url: &str, headers: &[(&str, String)], body: &str) -> Res<(u16, String)> {
        self.with_retry(what, || self.http.post(url, headers, body))
    }

    /// Run `send` with the fault injection check; connection errors are retried 3 times.
    fn with_retry<T>(&self, what: &str, send: impl Fn() -> Result<T, String>) -> Res<T> {
        let attempts = self.retry.len() + 1;
        for i in 0..attempts {
            let r = inject_check().and_then(|()| send());
            match r {
                Ok(r) => return Ok(r),
                Err(e) if i + 1 < attempts => {
                    let d = self.retry[i];
                    (self.log)(&format!("[catalog] {what}: {e}, retry {}/{} in {} ms", i + 1, self.retry.len(), d.as_millis()));
                    std::thread::sleep(d);
                }
                Err(e) => (self.log)(&format!("[catalog] {what}: {e}, giving up after {} retries", self.retry.len())),
            }
        }
        Err(CatalogError::Network)
    }

    /// Read `/browse` again (HTTP 401/404 of a catalog request), outside the lock. The new
    /// `Site` replaces the shared one only when no switch came since the request was sent
    /// (`profile_epoch`, #205 review 3): an older answer must not overwrite the `Site` of a
    /// switch. Then the `Site` follows the session's profile, so `site_stale` is cleared, in the
    /// same state lock (lock order state, then site, as `Source::home`). A dropped answer
    /// changes nothing and gives `Ok`: the caller sends its request again once, with the `Site`
    /// of the switch.
    fn refresh_site(&self) -> Res<()> {
        let epoch = self.lock().profile_epoch;
        let site = self.read_site_page()?;
        let mut st = self.lock();
        if st.profile_epoch != epoch {
            drop(st);
            (self.log)("[catalog] service=netflix site dropped: profile changed");
            return Ok(());
        }
        *self.site.write().unwrap_or_else(|e| e.into_inner()) = site;
        st.site_stale = false;
        Ok(())
    }

    /// `/browse` of the session as a `Site` (outside the locks; nothing is replaced).
    fn read_site_page(&self) -> Res<Site> {
        self.http.fetch_site(&self.cookies).map_err(|e| match e {
            SiteError::Network(_) => CatalogError::Network,
            SiteError::NotLoggedIn(_) => CatalogError::NotLoggedIn(service::ServiceId::Netflix.name()),
            SiteError::Other(_) => CatalogError::Api("site refresh failed".into()),
        })
    }
}

/// `videos.<id>.postplay` of a `jsonGraph` (see `PostPlay`). The atom value is a list whose
/// first entry is the data (docs/qa/DEF-NEXT-START-POS.md: `postplay.value[0]`); a bare object
/// is read the same way. Err: the reason, for the log.
fn parse_postplay(g: &Value, id: u64) -> Result<PostPlay, &'static str> {
    let node = get_path(g, &["videos", &id.to_string(), "postplay"]).ok_or("no postplay")?;
    let pp = match node {
        Value::Array(a) => a.first().ok_or("empty postplay")?,
        v => v,
    };
    let item = pp.get("items").and_then(|i| i.get(0)).ok_or("no items[0]")?;
    let action = item.get("actions").and_then(|a| a.get(0)).ok_or("no items[0].actions[0]")?;
    let next_id = num(action.get("videoId")).or_else(|| num(item.get("videoId"))).ok_or("no next videoId")?;
    let ms = |v: Option<&Value>| v.and_then(|v| v.as_u64().or_else(|| v.as_f64().filter(|f| *f >= 0.0).map(|f| f as u64)));
    let next_start_ms = ms(action.get("seamlessStartMillis")).ok_or("no seamlessStartMillis")?;
    let end_ms = ms(pp.get("currentEpisodeSeamlessData").and_then(|c| c.get("seamlessEndMillis")));
    Ok(PostPlay { next_id: next_id.to_string(), next_start_ms, end_ms })
}

/// Rule 4 of docs/catalog/api.md 6.2: the row of `home` with the same context and name as `old`,
/// the one with the closest rank when there are several.
pub fn match_row(home: &Home, old: &Row) -> Option<usize> {
    home.rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.context == old.context && r.name == old.name)
        .min_by_key(|(_, r)| r.rank.abs_diff(old.rank))
        .map(|(i, _)| i)
}

fn parse_graph(what: &str, text: &str) -> Res<Value> {
    let mut v: Value = serde_json::from_str(text).map_err(|_| CatalogError::Parse(format!("{what}: response is not JSON")))?;
    if v.get("status").and_then(Value::as_str) == Some("error") {
        return Err(CatalogError::Api(format!("{what}: shakti returned an error")));
    }
    match v.get_mut("jsonGraph") {
        Some(g) => Ok(g.take()),
        None => Err(CatalogError::Parse(format!("{what}: no jsonGraph"))),
    }
}

/// The title fields path and the image path for the items under `prefix` (which ends with the item range).
fn item_paths(prefix: Value, size: &str) -> Vec<Value> {
    let with = |tail: Value| {
        let mut p = prefix.as_array().cloned().unwrap_or_default();
        p.push(json!("reference"));
        p.extend(tail.as_array().cloned().unwrap_or_default());
        Value::Array(p)
    };
    vec![with(json!([ITEM_FIELDS])), with(json!(["boxarts", size, "jpg"]))]
}

/// Form-encode one value (RFC 3986 unreserved characters stay as is). Handles `&`, `+`, `%`
/// and non-ASCII search terms (docs/catalog/api.md 1.4, Q7).
fn form_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Strip a `{"reference": ...}` wrapper.
fn unwrap_ref(v: &Value) -> &Value {
    match v.get("reference") {
        Some(r) if v.get("$type").is_none() => r,
        _ => v,
    }
}

/// The path of a ref (after `unwrap_ref`), as strings.
pub(crate) fn ref_path(v: &Value) -> Option<Vec<String>> {
    let v = unwrap_ref(v);
    if v.get("$type").and_then(Value::as_str) != Some("ref") {
        return None;
    }
    let p = v.get("value")?.as_array()?;
    p.iter().map(key_str).collect()
}

pub(crate) fn ref_id(v: &Value) -> Option<u64> {
    ref_path(v)?.last()?.parse().ok()
}

fn key_str(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Follow `path` from the graph root, resolving refs on the way.
pub(crate) fn get_path<'a, S: AsRef<str>>(graph: &'a Value, path: &[S]) -> Option<&'a Value> {
    let mut cur = graph;
    for k in path {
        cur = resolve(graph, cur)?.get(k.as_ref())?;
    }
    resolve(graph, cur)
}

/// Ref hops allowed for one `resolve` call, nested hops included (ends ref loops).
const REF_BUDGET: u32 = 16;

/// Unwrap ref (followed from the root, also chained), atom (its value) and sentinel (None).
pub(crate) fn resolve<'a>(graph: &'a Value, v: &'a Value) -> Option<&'a Value> {
    let mut budget = REF_BUDGET;
    resolve_in(graph, v, &mut budget)
}

/// `resolve` with a shared hop budget: refs met inside a ref path spend the same budget.
fn resolve_in<'a>(graph: &'a Value, v: &'a Value, budget: &mut u32) -> Option<&'a Value> {
    let mut cur = unwrap_ref(v);
    loop {
        match cur.get("$type").and_then(Value::as_str) {
            Some("ref") => {
                *budget = budget.checked_sub(1)?;
                let p = ref_path(cur)?;
                let mut node = graph;
                for k in &p {
                    node = unwrap_ref(node);
                    if node.get("$type").and_then(Value::as_str) == Some("ref") {
                        node = resolve_in(graph, node, budget)?;
                    }
                    node = node.get(k)?;
                }
                cur = unwrap_ref(node);
            }
            Some("atom") => return cur.get("value").filter(|v| !v.is_null()),
            Some(_) => return None,
            None => return (!cur.is_null()).then_some(cur),
        }
    }
}

/// Numeric keys of a list node in order, with their raw values, up to the first empty one.
/// Entries that point to `characters` (kids profiles) are skipped.
pub(crate) fn list_entries<'a>(graph: &'a Value, list: &'a Value) -> Vec<(usize, &'a Value)> {
    let Some(obj) = list.as_object() else { return Vec::new() };
    let mut keys: Vec<(usize, &Value)> = obj.iter().filter_map(|(k, v)| Some((k.parse().ok()?, v))).collect();
    keys.sort_by_key(|(k, _)| *k);
    let mut out = Vec::new();
    for (k, v) in keys {
        if resolve(graph, v).is_none() {
            break;
        }
        if ref_path(v).is_some_and(|p| p.first().map(String::as_str) == Some("characters")) {
            continue;
        }
        out.push((k, v));
    }
    out
}

/// The resolved values of a list (see `list_entries`). Only the tests use it.
#[cfg(test)]
fn list_refs<'a>(graph: &'a Value, list: &'a Value) -> Vec<&'a Value> {
    list_entries(graph, list).into_iter().filter_map(|(_, v)| resolve(graph, v)).collect()
}

pub(crate) fn field<'a>(g: &'a Value, v: &'a Value, k: &str) -> Option<&'a Value> {
    v.get(k).and_then(|x| resolve(g, x))
}

pub(crate) fn str_field(g: &Value, v: &Value, k: &str) -> String {
    field(g, v, k).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn num(v: Option<&Value>) -> Option<u64> {
    let v = v?;
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

/// The trailer id of a `DetailModal` `promoVideo` value (UX-TRAILER-BTN, DEF-TRAILER-NOID lead
/// decision 138): its `id`, a positive whole JSON number (NF-OBS-DM138 item 4). Anything else
/// (a string id included) is no trailer.
fn promo_video_id(v: Option<&Value>) -> Option<String> {
    v?.get("id")?.as_u64().filter(|&n| n > 0).map(|n| n.to_string())
}

/// A non-negative count or time in seconds (-1 and missing: None).
fn secs(v: Option<&Value>) -> Option<u32> {
    let v = v?;
    let n = v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).or_else(|| v.as_str().and_then(|s| s.parse().ok()))?;
    u32::try_from(n).ok()
}

fn image(g: &Value, v: &Value, kind: &str, (size, width, height): (&str, u32, u32)) -> Option<Image> {
    let node = field(g, v, kind)?;
    let img = node.get(size).and_then(|s| resolve(g, s))?.get("jpg").and_then(|j| resolve(g, j))?;
    let url = img.get("url").and_then(Value::as_str)?;
    Some(Image { url: url.to_string(), width, height })
}

/// The card of video `id` from the `itemSummary` of a Falcor answer (the person page): title
/// `title`, kind `type`, poster `boxArt.url` **[不確定]** (kodi `itemSummary.value`, not observed
/// on the web UI answer). None when the title or the poster is missing: the caller asks `videos`.
pub(crate) fn item_summary_title(g: &Value, id: u64) -> Option<TitleRef> {
    let v = get_path(g, &["videos", &id.to_string()]).and_then(|n| resolve(g, n))?;
    let sum = field(g, v, "itemSummary")?;
    let title = sum.get("title").and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty())?;
    let art = sum.get("boxArt").or_else(|| sum.get("boxart")).and_then(|b| resolve(g, b))?;
    let url = art.get("url").and_then(Value::as_str).filter(|u| !u.is_empty())?;
    let dim = |k: &str, d: u32| art.get(k).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).unwrap_or(d);
    Some(TitleRef {
        id: id.to_string(),
        kind: Kind::parse(sum.get("type").and_then(Value::as_str)),
        title: title.to_string(),
        poster: Some(Image { url: url.to_string(), width: dim("width", POSTER.1), height: dim("height", POSTER.2) }),
        runtime_s: secs(field(g, v, "runtime")),
        bookmark_s: None,
        logo: None,
    })
}

pub(crate) fn parse_title(g: &Value, entry: &Value) -> Option<TitleRef> {
    let v = resolve(g, entry)?;
    let sum = field(g, v, "summary");
    let id = num(sum.and_then(|s| s.get("id"))).or_else(|| ref_id(entry))?;
    Some(TitleRef {
        id: id.to_string(),
        kind: Kind::parse(sum.and_then(|s| s.get("type")).and_then(Value::as_str)),
        title: str_field(g, v, "title"),
        poster: image(g, v, "boxarts", POSTER),
        runtime_s: secs(field(g, v, "runtime")),
        bookmark_s: secs(field(g, v, "bookmarkPosition")),
        logo: None,
    })
}

/// The info texts of one title (REQ-UX-078, lead decision 136): from a Falcor video node
/// (details) or a GraphQL entity (`VideoDetailsModalSimilars`, `PreviewModalVideoTitleGroup`).
/// Each is None when the node has no such field.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TitleFacts {
    /// Falcor `releaseYear`, GraphQL `latestYear`.
    pub year: Option<u16>,
    /// Falcor `maturity.rating.value`, GraphQL `contentAdvisory.certificationValue`.
    pub maturity: Option<String>,
    /// `reasons[].text` joined with "、" in order, else Falcor `rating.specificRatingReason`.
    pub maturity_reason: Option<String>,
    /// "高畫質" when Falcor `delivery` has `hasHD`/`hasUltraHD` or `quality` HD/UHD, or GraphQL
    /// `playbackBadges[]` has an HD value.
    pub quality: Option<String>,
    /// `numSeasonsLabel` as given, e.g. "迷你影集".
    pub kind_text: Option<String>,
    /// Length in seconds, above 0: GraphQL `displayRuntimeSec` (DEF-SIMILAR-IDS, the key of the
    /// web UI), else Falcor `runtime`.
    pub runtime_s: Option<u32>,
}

/// `TitleFacts` of one node whose fields hold plain values or Falcor atoms.
pub fn title_facts(v: &Value) -> TitleFacts {
    title_facts_in(v, v)
}

/// `TitleFacts` of node `v` in Falcor graph `g` (refs are followed from `g`). Missing or
/// unexpected keys give None; nothing is logged.
fn title_facts_in(g: &Value, v: &Value) -> TitleFacts {
    let nonempty = |x: Option<&Value>| x.and_then(Value::as_str).filter(|s| !s.trim().is_empty()).map(str::to_string);
    let rating = field(g, v, "maturity").and_then(|m| m.get("rating")).and_then(|r| resolve(g, r));
    let advisory = field(g, v, "contentAdvisory");
    let maturity = nonempty(rating.and_then(|r| r.get("value").or(Some(r))))
        .or_else(|| nonempty(advisory.and_then(|a| a.get("certificationValue"))));
    let reasons = [rating, advisory].into_iter().flatten().find_map(|r| {
        let texts: Vec<&str> = r
            .get("reasons")?
            .as_array()?
            .iter()
            .filter_map(|x| x.as_str().or_else(|| x.get("text").and_then(Value::as_str)))
            .filter(|s| !s.trim().is_empty())
            .collect();
        (!texts.is_empty()).then(|| texts.join("、"))
    });
    let maturity_reason = reasons.or_else(|| nonempty(rating.and_then(|r| r.get("specificRatingReason"))));
    let is_true = |d: &Value, k: &str| d.get(k).and_then(Value::as_bool) == Some(true);
    let hd_word = |s: &str| ["HD", "UHD", "ULTRAHD", "ULTRA_HD", "4K"].iter().any(|w| s.eq_ignore_ascii_case(w));
    let hd = field(g, v, "delivery").is_some_and(|d| {
        is_true(d, "hasHD") || is_true(d, "hasUltraHD") || d.get("quality").and_then(Value::as_str).is_some_and(hd_word)
    }) || field(g, v, "playbackBadges").and_then(Value::as_array).is_some_and(|b| b.iter().filter_map(Value::as_str).any(hd_word));
    TitleFacts {
        year: num(field(g, v, "releaseYear").or_else(|| field(g, v, "latestYear"))).and_then(|n| u16::try_from(n).ok()),
        maturity,
        maturity_reason,
        quality: hd.then(|| "高畫質".to_string()),
        kind_text: nonempty(field(g, v, "numSeasonsLabel")),
        runtime_s: secs(field(g, v, "displayRuntimeSec")).or_else(|| secs(field(g, v, "runtime"))).filter(|&s| s > 0),
    }
}

/// GraphQL operation of the "類似影片" of a details page (UX-DETAIL-SIMILAR,
/// docs/qa/NF-OBS-1220.md item 49).
pub(crate) const SIMILARS_OPERATION: &str = "VideoDetailsModalSimilars";
/// Persisted query of `VideoDetailsModalSimilars`: a constant of the web UI seen 2026-12-20
/// (NF-OBS-1220 item 49). A new web UI build can drop it; the section is then not shown.
pub(crate) const SIMILARS_ID: &str = "a10fe1f8-67dd-433d-b9c5-71bcc06df2a1";
pub(crate) const SIMILARS_VERSION: u32 = 102;

/// JSON body of a `VideoDetailsModalSimilars` request for `ids` (strings, as the web UI sends the
/// `DetailModal` similar ids, DEF-SIMILAR-IDS). The 6 `variables` keys are those of the web UI
/// (NF-OBS-1220 item 49). Values: `enableEntityCapabilityStates` false as the web UI (lead
/// decision 140); `isKids` the current profile's `isKids`; `artworkContext` empty;
/// `opaqueImageFormat` JPG, not the web UI's WEBP: the poster decoder has no WEBP (lead, option
/// B).
pub(crate) fn similars_body(ids: &[String], kids: bool) -> String {
    json!({
        "operationName": SIMILARS_OPERATION,
        "variables": {
            "enableEntityCapabilityStates": false,
            "provideCanonicalEntityView": true,
            "artworkContext": {},
            "ids": ids,
            "isKids": kids,
            "opaqueImageFormat": "JPG"
        },
        "extensions": {"persistedQuery": {"id": SIMILARS_ID, "version": SIMILARS_VERSION}}
    })
    .to_string()
}

/// GraphQL operation of the "《系列名》選集" cards of a movie (UX-DETAIL-COLLECTION-NF, lead
/// decision 139, docs/qa/NF-OBS-TG139.md).
pub(crate) const TITLE_GROUP_OPERATION: &str = "PreviewModalVideoTitleGroup";
/// Persisted query of `PreviewModalVideoTitleGroup`: a constant of the web UI seen 2026-12-21
/// (NF-OBS-TG139 item 2). A new web UI build can drop it; the section is then not shown.
pub(crate) const TITLE_GROUP_ID: &str = "0c143185-1a50-4ce6-a3b7-f4e24c3c8cd4";
pub(crate) const TITLE_GROUP_VERSION: u32 = 102;

/// JSON body of a `PreviewModalVideoTitleGroup` request for `ids` (the `DetailModal` siblings as
/// strings, in order): the 5 `variables` of the web UI with its values (NF-OBS-TG139 item 3).
/// The series id is not sent.
pub(crate) fn title_group_body(ids: &[String]) -> String {
    json!({
        "operationName": TITLE_GROUP_OPERATION,
        "variables": {
            "enableEntityCapabilityStates": false,
            "provideCanonicalEntityView": true,
            "artworkContext": {},
            "loceEnabled": true,
            "ids": ids
        },
        "extensions": {"persistedQuery": {"id": TITLE_GROUP_ID, "version": TITLE_GROUP_VERSION}}
    })
    .to_string()
}

/// GraphQL operation of the season list of a show (REQ-UX-071, lead decision 163 item 1,
/// docs/qa/NF-OBS-LINKS.md E1).
pub(crate) const SEASONS_OPERATION: &str = "PreviewModalEpisodeSelector";
/// Persisted query of `PreviewModalEpisodeSelector`: a constant of the web UI seen 2026-12-23
/// (NF-OBS-LINKS E1). A new web UI build can drop it; the season list then fails to load.
pub(crate) const SEASONS_ID: &str = "dbc3b274-d4f9-4811-aaf1-d082d3b936f2";
/// GraphQL operation of the episodes of one season (NF-OBS-LINKS E1).
pub(crate) const EPISODES_OPERATION: &str = "PreviewModalEpisodeSelectorSeasonEpisodes";
/// Persisted query of `PreviewModalEpisodeSelectorSeasonEpisodes` (NF-OBS-LINKS E1).
pub(crate) const EPISODES_ID: &str = "e2e58ffc-c4f1-47be-b7ab-2a9ae631d235";
pub(crate) const EPISODES_VERSION: u32 = 102;
/// `count` of the episode request: the web UI's page size (NF-OBS-LINKS E1).
const EPISODES_COUNT: u32 = 30;
/// `seasonCount` when the details of the show are not cached (so their season count is not
/// known): more than any show has, the request lists the seasons that exist.
const SEASON_COUNT_FALLBACK: u32 = 50;

/// JSON body of a `PreviewModalEpisodeSelector` request: the 2 `variables` keys of the web UI
/// (NF-OBS-LINKS E1), both numbers.
pub(crate) fn seasons_body(show_id: u64, season_count: u32) -> String {
    json!({
        "operationName": SEASONS_OPERATION,
        "variables": {"showId": show_id, "seasonCount": season_count},
        "extensions": {"persistedQuery": {"id": SEASONS_ID, "version": EPISODES_VERSION}}
    })
    .to_string()
}

/// JSON body of a `PreviewModalEpisodeSelectorSeasonEpisodes` request: the 7 `variables` keys of
/// the web UI (NF-OBS-LINKS E1). `opaqueImageFormat` is JPG, not the web UI's WEBP: the picture
/// decoder has no WEBP (as `similars_body`).
pub(crate) fn episodes_body(season_id: u64) -> String {
    json!({
        "operationName": EPISODES_OPERATION,
        "variables": {
            "seasonId": season_id,
            "count": EPISODES_COUNT,
            "enableEntityCapabilityStates": false,
            "provideCanonicalEntityView": true,
            "includeEntitlementLock": true,
            "opaqueImageFormat": "JPG",
            "artworkContext": {}
        },
        "extensions": {"persistedQuery": {"id": EPISODES_ID, "version": EPISODES_VERSION}}
    })
    .to_string()
}

/// The `data.videos[0]` node of a GraphQL answer; errors are an `Api` error, a missing node a
/// `Parse` error. `what`: the request name for the messages (no body text in them).
fn gql_video(what: &str, text: &str) -> Res<Value> {
    let v: Value = serde_json::from_str(text).map_err(|_| CatalogError::Parse(format!("{what}: GraphQL answer is not JSON")))?;
    if v.get("errors").and_then(Value::as_array).is_some_and(|e| !e.is_empty()) {
        return Err(CatalogError::Api(format!("{what}: GraphQL error")));
    }
    v.pointer("/data/videos/0").filter(|n| n.is_object()).cloned().ok_or_else(|| CatalogError::Parse(format!("{what}: no data.videos[0]")))
}

/// The seasons of a `PreviewModalEpisodeSelector` answer: `data.videos[0].seasons.edges[].node`
/// with `videoId`, `title` (the name, "第 N 季") and `episodes.totalCount`. The number is the
/// first number of the name, else the position (as the Falcor `shortName` was read).
pub(crate) fn parse_seasons(text: &str) -> Res<Vec<Season>> {
    let video = gql_video("seasons", text)?;
    let edges = video.pointer("/seasons/edges").and_then(Value::as_array).ok_or_else(|| CatalogError::Parse("seasons: no seasons.edges".into()))?;
    let mut out = Vec::new();
    for (i, edge) in edges.iter().enumerate() {
        let Some(node) = edge.get("node") else { continue };
        let Some(id) = num(node.get("videoId")) else { continue };
        let short_name = node.get("title").and_then(Value::as_str).unwrap_or_default().to_string();
        let digits: String = short_name.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
        out.push(Season {
            id: id.to_string(),
            number: digits.parse().unwrap_or(i as u32 + 1),
            short_name,
            episode_count: secs(node.pointer("/episodes/totalCount")).unwrap_or(0),
        });
    }
    Ok(out)
}

/// The text of `availabilityDateMessaging` (REQ-UX-071): the type is not sure (text in item 12e of
/// NF-OBS-12E16, an object in NF-OBS-LINKS E). Text: itself; an object: its `text`, `message`,
/// `messaging`, `value` or `label` string, else the first string of a key without a `__` start. Empty: None.
fn availability_text(v: Option<&Value>) -> Option<String> {
    let v = v?;
    let text = match v {
        Value::String(s) => Some(s.as_str()),
        Value::Object(o) => ["text", "message", "messaging", "value", "label"]
            .iter()
            .find_map(|k| o.get(*k).and_then(Value::as_str))
            // The first string of a key that is not a GraphQL meta key (`__typename`).
            .or_else(|| o.iter().filter(|(k, _)| !k.starts_with("__")).find_map(|(_, v)| v.as_str())),
        _ => None,
    };
    text.map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

/// The episodes of a `PreviewModalEpisodeSelectorSeasonEpisodes` answer
/// (`data.videos[0].episodes.edges[].node`, NF-OBS-LINKS E2) and its `pageInfo.hasNextPage`.
/// An episode is playable when `isAvailable` and `isPlayable` are both true; a missing value
/// counts as true (the service gave no state). No `creditsOffset` and no intro in this answer.
pub(crate) fn parse_season_episodes(text: &str) -> Res<(Vec<Episode>, bool)> {
    let video = gql_video("episodes", text)?;
    let edges = video.pointer("/episodes/edges").and_then(Value::as_array).ok_or_else(|| CatalogError::Parse("episodes: no episodes.edges".into()))?;
    let season = secs(video.get("number")).unwrap_or(0);
    let has_next = video.pointer("/episodes/pageInfo/hasNextPage").and_then(Value::as_bool).unwrap_or(false);
    let text_of = |x: Option<&Value>| x.and_then(|x| x.as_str().or_else(|| x.get("text").and_then(Value::as_str))).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let mut items = Vec::new();
    for edge in edges {
        let Some(node) = edge.get("node") else { continue };
        let Some(id) = num(node.get("videoId")) else { continue };
        let flag = |k: &str| node.get(k).and_then(Value::as_bool).unwrap_or(true);
        let unreleased = !(flag("isAvailable") && flag("isPlayable"));
        let still = node.get("artwork").and_then(|a| {
            let url = a.get("url").and_then(Value::as_str).filter(|u| u.starts_with("https://"))?;
            let dim = |k: &str, d: u32| a.get(k).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).unwrap_or(d);
            Some(Image { url: url.to_string(), width: dim("width", POSTER.1), height: dim("height", POSTER.2) })
        });
        items.push(Episode {
            id: id.to_string(),
            season,
            number: secs(node.get("number")).unwrap_or(0),
            title: text_of(node.get("title")).unwrap_or_default(),
            runtime_s: secs(node.get("runtimeSec")).filter(|&n| n > 0),
            bookmark_s: secs(node.pointer("/bookmark/position")),
            credits_offset_s: None,
            intro_s: None,
            recap_s: None,
            still,
            synopsis: text_of(node.get("contextualSynopsis")),
            unreleased,
            avail_text: if unreleased { availability_text(node.get("availabilityDateMessaging")) } else { None },
        });
    }
    Ok((items, has_next))
}

/// GraphQL operation that adds a title to my list (UX-MYLIST-NF, docs/qa/NF-OBS-12E16.md item 16).
pub(crate) const ADD_LIST_OPERATION: &str = "AddToPlaylist";
/// Persisted query of `AddToPlaylist`: a constant of the web UI (NF-OBS-12E16 item 16). A new web
/// UI build can drop it; the button then shows the error.
pub(crate) const ADD_LIST_ID: &str = "f3ab760d-ce38-413a-b580-f97a5d22f242";
/// GraphQL operation that removes a title from my list.
pub(crate) const REMOVE_LIST_OPERATION: &str = "RemoveFromPlaylist";
/// Persisted query of `RemoveFromPlaylist` (NF-OBS-12E16 item 16).
pub(crate) const REMOVE_LIST_ID: &str = "c853d043-209a-48da-9f75-c33b61c1dc88";
pub(crate) const LIST_VERSION: u32 = 102;

/// JSON body of an `AddToPlaylist` (`add`) or `RemoveFromPlaylist` request for title `id`: the 3
/// `variables` keys of the web UI (NF-OBS-12E16 item 16). `entityId` is `"Video:<id>"`.
/// `enableEntityCapabilityStates` false as the other requests (lead decision 140) **[不確定]**:
/// the value of this request is not observed. `trackId`: `Details.track_id` as a string (lead
/// decision 157 item 3) **[不確定]**: qa did not fix its source; `None` is sent as `null`.
pub(crate) fn list_body(id: u64, track_id: Option<u64>, add: bool) -> String {
    let (op, qid) = if add { (ADD_LIST_OPERATION, ADD_LIST_ID) } else { (REMOVE_LIST_OPERATION, REMOVE_LIST_ID) };
    json!({
        "operationName": op,
        "variables": {
            "enableEntityCapabilityStates": false,
            "entityId": format!("Video:{id}"),
            "trackId": track_id.map(|t| t.to_string())
        },
        "extensions": {"persistedQuery": {"id": qid, "version": LIST_VERSION}}
    })
    .to_string()
}

/// A list write answer is a success when it is JSON and has no non-empty `errors` (HTTP 200 is
/// checked by `Catalog::persisted`). The error text has no answer content.
pub(crate) fn check_list_answer(text: &str) -> Res<()> {
    let v: Value = serde_json::from_str(text).map_err(|_| CatalogError::Parse("list: GraphQL answer is not JSON".into()))?;
    if v.get("errors").and_then(Value::as_array).is_some_and(|e| !e.is_empty()) {
        return Err(CatalogError::Api("list: GraphQL error".into()));
    }
    Ok(())
}

/// GraphQL operation that sets the reminder of a title not out yet (UX-REMIND, REQ-UX-082,
/// docs/qa/NF-OBS-1219.md item 38).
pub(crate) const ADD_REMINDER_OPERATION: &str = "AddReminder";
/// Persisted query of `AddReminder`: a constant of the web UI (docs/qa/NF-OBS-BATCH1.md). A new
/// web UI build can drop it; the bell then shows the error.
pub(crate) const ADD_REMINDER_ID: &str = "f207ca26-730b-46d5-955c-cbbe1b8c98cf";
/// GraphQL operation that takes the reminder off.
pub(crate) const REMOVE_REMINDER_OPERATION: &str = "RemoveReminder";
/// Persisted query of `RemoveReminder` (docs/qa/NF-OBS-BATCH1.md): as `ADD_REMINDER_ID`.
pub(crate) const REMOVE_REMINDER_ID: &str = "9068e090-bcd4-40ef-97cb-4503f8573a72";

/// JSON body of an `AddReminder` (`add`) or `RemoveReminder` request for title `id`: the keys and
/// the `variables` values of `list_body` (lead decision 175 item 1, observed). Nothing else is
/// sent; the web UI's `UpdatePage` after each press is not sent (decision 164).
pub(crate) fn reminder_body(id: u64, track_id: Option<u64>, add: bool) -> String {
    let (op, qid) = if add { (ADD_REMINDER_OPERATION, ADD_REMINDER_ID) } else { (REMOVE_REMINDER_OPERATION, REMOVE_REMINDER_ID) };
    json!({
        "operationName": op,
        "variables": {
            "enableEntityCapabilityStates": false,
            "entityId": format!("Video:{id}"),
            "trackId": track_id.map(|t| t.to_string())
        },
        "extensions": {"persistedQuery": {"id": qid, "version": LIST_VERSION}}
    })
    .to_string()
}

/// A boolean, or an atom `{"value": <bool>}` of a Falcor graph.
fn flag_value(v: &Value) -> Option<bool> {
    v.as_bool().or_else(|| v.get("value").and_then(Value::as_bool))
}

/// The state after a reminder write: `isInRemindMeList` and `isInPlaylist` of
/// `data.addUnifiedEntityToRemindMe` (`add`) or `data.removeUnifiedEntityFromRemindMe`. A missing
/// `isInRemindMeList` is the asked state; a missing `isInPlaylist` is None. A GraphQL error is an
/// error; its text has no answer content.
pub(crate) fn parse_reminder_answer(text: &str, add: bool) -> Res<service::Reminder> {
    check_list_answer(text).map_err(|e| match e {
        CatalogError::Parse(_) => CatalogError::Parse("reminder: GraphQL answer is not JSON".into()),
        _ => CatalogError::Api("reminder: GraphQL error".into()),
    })?;
    let v: Value = serde_json::from_str(text).map_err(|_| CatalogError::Parse("reminder: GraphQL answer is not JSON".into()))?;
    let node = v.get("data").and_then(|d| d.get(if add { "addUnifiedEntityToRemindMe" } else { "removeUnifiedEntityFromRemindMe" }));
    let flag = |k: &str| node.and_then(|n| n.get(k)).and_then(Value::as_bool);
    Ok(service::Reminder { on: flag("isInRemindMeList").unwrap_or(add), in_list: flag("isInPlaylist") })
}

/// GraphQL operation that sets the thumb rating of a title (UX-RATING-NF, docs/qa/NF-OBS-BATCH1.md
/// item 71).
pub(crate) const THUMB_OPERATION: &str = "SetEntityThumbRating";
/// Persisted query of `SetEntityThumbRating`: a constant of the web UI. A new web UI build can
/// drop it; the button then shows the error.
pub(crate) const THUMB_ID: &str = "41504e1e-dbdf-4ef9-9883-ddcca93eed94";
pub(crate) const THUMB_VERSION: u32 = 102;
/// The `rating` values this client sends. 不喜歡 and 超讚 are not observed, so not sent.
pub(crate) const THUMB_UP: &str = "THUMBS_UP";
pub(crate) const THUMB_UNRATED: &str = "THUMBS_UNRATED";

/// JSON body of a `SetEntityThumbRating` request for title `id`: the 4 `variables` keys of the web
/// UI. `entityId` is `"Video:<id>"`; `rating` is `THUMBS_UP` (`up`) or `THUMBS_UNRATED`; `trackId`
/// is a JSON number (not a string as in `list_body`, as observed), `null` when unknown.
pub(crate) fn thumb_body(id: u64, track_id: Option<u64>, up: bool) -> String {
    json!({
        "operationName": THUMB_OPERATION,
        "variables": {
            "enableEntityCapabilityStates": false,
            "entityId": format!("Video:{id}"),
            "rating": if up { THUMB_UP } else { THUMB_UNRATED },
            "trackId": track_id
        },
        "extensions": {"persistedQuery": {"id": THUMB_ID, "version": THUMB_VERSION}}
    })
    .to_string()
}

/// A thumb write answer is a success when it is JSON and has no non-empty `errors`. Returns
/// whether the title is rated 讚 after it: `data.setEntityThumbRating.entity.thumbRating`, or
/// `up` (what was asked) when the answer has no such string. The error text has no answer content.
pub(crate) fn check_thumb_answer(text: &str, up: bool) -> Res<bool> {
    let v: Value = serde_json::from_str(text).map_err(|_| CatalogError::Parse("thumb: GraphQL answer is not JSON".into()))?;
    if v.get("errors").and_then(Value::as_array).is_some_and(|e| !e.is_empty()) {
        return Err(CatalogError::Api("thumb: GraphQL error".into()));
    }
    Ok(v.pointer("/data/setEntityThumbRating/entity/thumbRating").and_then(Value::as_str).map_or(up, |r| r == THUMB_UP))
}

/// GraphQL operation of the details data with the trailer id and the similar ids (lead decision
/// 138, docs/qa/NF-OBS-DM138.md item 1).
pub(crate) const DETAIL_MODAL_OPERATION: &str = "DetailModal";
/// Persisted query of `DetailModal`: a constant of the web UI seen 2026-12-21 (NF-OBS-DM138 item
/// 1). A new web UI build can drop it; the page then has no trailer and no similars.
pub(crate) const DETAIL_MODAL_ID: &str = "42535bbd-83bd-4498-8534-02516dce0ca2";
pub(crate) const DETAIL_MODAL_VERSION: u32 = 102;

/// JSON body of a `DetailModal` request for title `id`: the 17 `variables` of the web UI with its
/// values (NF-OBS-DM138 item 2), `unifiedEntityId` `"Video:<id>"`.
pub(crate) fn detail_modal_body(id: u64) -> String {
    json!({
        "operationName": DETAIL_MODAL_OPERATION,
        "variables": {
            "enableEntityCapabilityStates": false,
            "provideCanonicalEntityView": true,
            "loceEnabled": true,
            "includeUnlockButton": false,
            "minimizeUnlockButtonEvidence": false,
            "opaqueImageFormat": "WEBP",
            "transparentImageFormat": "WEBP",
            "videoMerchEnabled": true,
            "fetchPromoVideoOverride": false,
            "hasPromoVideoOverride": false,
            "promoVideoId": 0,
            "videoMerchContext": "BROWSE",
            "isLiveEpisodic": false,
            "includeCroppedLogo": false,
            "artworkContext": {},
            "textEvidenceUiContext": "ODP",
            "unifiedEntityId": format!("Video:{id}")
        },
        "extensions": {"persistedQuery": {"id": DETAIL_MODAL_ID, "version": DETAIL_MODAL_VERSION}}
    })
    .to_string()
}

/// The `DetailModal` of an answer (`data.unifiedEntities[0]`), and the diagnostic line
/// `[catalog] detailmodal keys=<sorted keys of the entity> promo=<yes|no>` (key names only, never
/// a value or a title; `-`: no key). `promo=yes`: a trailer id was read. A GraphQL error or no
/// entity is an error.
pub(crate) fn parse_detail_modal(text: &str) -> Res<(DetailModal, String)> {
    let v: Value = serde_json::from_str(text).map_err(|_| CatalogError::Parse("detailmodal: GraphQL answer is not JSON".into()))?;
    if v.get("errors").and_then(Value::as_array).is_some_and(|e| !e.is_empty()) {
        return Err(CatalogError::Api("detailmodal: GraphQL error".into()));
    }
    let e = v.pointer("/data/unifiedEntities/0").filter(|e| e.is_object()).ok_or_else(|| CatalogError::Parse("detailmodal: no data.unifiedEntities".into()))?;
    let mut keys: Vec<&str> = e.as_object().map(|o| o.keys().map(String::as_str).collect()).unwrap_or_default();
    keys.sort_unstable();
    let trailer_id = promo_video_id(e.get("promoVideo"));
    let similar_ids = e
        .get("similars")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|x| x.get("videoId").and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| n.to_string()))))
        .collect();
    let diag = format!("[catalog] detailmodal keys={} promo={}", if keys.is_empty() { "-".to_string() } else { keys.join(",") }, if trailer_id.is_some() { "yes" } else { "no" });
    let mut supplemental_ids: Vec<String> = Vec::new();
    for v in supplemental_nodes(e).filter_map(|n| n.get("videoId")?.as_u64().filter(|&n| n > 0)).map(|n| n.to_string()) {
        if Some(&v) != trailer_id.as_ref() && !supplemental_ids.contains(&v) {
            supplemental_ids.push(v);
        }
    }
    let title_group = title_group_of(e);
    // `edges[].node` with a name: `(name, id)`; `id` is the number of `id_key` (None: missing).
    let linked = |p: &str, id_key: &str| -> Vec<Linked> {
        e.pointer(p)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|x| {
                let n = x.get("node")?;
                let name = n.get("name")?.as_str().filter(|s| !s.is_empty())?.to_string();
                Some(Linked { name, id: link_id(n.get(id_key)) })
            })
            .collect()
    };
    let links = DetailLinks {
        cast: linked("/cast/edges", "personId"),
        directors: linked("/directors/edges", "personId"),
        writers: linked("/writers/edges", "personId"),
        genres: linked("/genreTags/edges", "genreId"),
        traits: moods(e)
            .filter(|x| x.get("isMood").and_then(Value::as_bool) == Some(true))
            .filter_map(|x| Some(Linked { name: x.get("displayName")?.as_str().filter(|s| !s.is_empty())?.to_string(), id: link_id(x.get("id")) }))
            .collect(),
    };
    let names = |l: &[Linked]| l.iter().map(|x| x.name.clone()).collect::<Vec<String>>();
    let (cast, genres, traits) = (names(&links.cast), names(&links.genres), names(&links.traits));
    Ok((DetailModal { trailer_id, similar_ids, supplemental_ids, trailers: Vec::new(), entity: e.clone(), title_group, collection: None, cast, genres, traits, links, thumb_rating: e.get("thumbRating").and_then(Value::as_str).map(str::to_string) }, diag))
}

/// The `moodTags[]` of a `DetailModal` entity, in answer order.
fn moods(e: &Value) -> impl Iterator<Item = &Value> {
    e.get("moodTags").and_then(Value::as_array).into_iter().flatten()
}

/// The id of a person, genre or trait: a positive whole JSON number (NF-OBS-LINKS L1: `personId`,
/// `genreId`, `id` are numbers). A string of digits is read too. Anything else: None.
fn link_id(v: Option<&Value>) -> Option<u64> {
    let v = v?;
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).filter(|&n| n > 0)
}

/// `[catalog] detailmodal right cast=<n> genres=<n> moods=<moodTags items> displayable=<traits>`
/// (DEF-DETAIL-RIGHTCOL-NF): counts only, never a name.
fn right_diag(m: &DetailModal) -> String {
    format!("[catalog] detailmodal right cast={} genres={} moods={} displayable={}", m.cast.len(), m.genres.len(), moods(&m.entity).count(), m.traits.len())
}

/// `[catalog] detailmodal links directors=<n> writers=<n> ids=<names with an id>/<names>`
/// (UX-DETAIL-LINKS): counts only, never a name or an id.
fn links_diag(m: &DetailModal) -> String {
    let l = &m.links;
    let all = [&l.cast, &l.directors, &l.writers, &l.genres, &l.traits];
    let ids = all.iter().flat_map(|v| v.iter()).filter(|x| x.id.is_some()).count();
    let names: usize = all.iter().map(|v| v.len()).sum();
    format!("[catalog] detailmodal links directors={} writers={} ids={ids}/{names}", l.directors.len(), l.writers.len())
}

/// The `node`s of `supplementalVideosList.edges` of a `DetailModal` entity (NF-OBS-TL141 items 1,
/// 2), in answer order.
fn supplemental_nodes(e: &Value) -> impl Iterator<Item = &Value> {
    e.pointer("/supplementalVideosList/edges").and_then(Value::as_array).into_iter().flatten().filter_map(|x| x.get("node"))
}

/// `[catalog] trailers n=<edges with a node> keys=<sorted key names of the nodes> next=<yes|no>`
/// (UX-TRAILER-LIST): key names and counts only (`-`: no key).
fn supplementals_diag(e: &Value) -> String {
    let mut keys: Vec<&str> = supplemental_nodes(e).filter_map(Value::as_object).flat_map(|o| o.keys().map(String::as_str)).collect();
    keys.sort_unstable();
    keys.dedup();
    let next = e.pointer("/supplementalVideosList/pageInfo/hasNextPage").and_then(Value::as_bool) == Some(true);
    format!("[catalog] trailers n={} keys={} next={}", supplemental_nodes(e).count(), if keys.is_empty() { "-".to_string() } else { keys.join(",") }, if next { "yes" } else { "no" })
}

/// GraphQL operation of the trailer items of a details page (UX-TRAILER-LIST, lead decision 141
/// addendum, `docs/qa/NF-OBS-TL141.md` items 5 to 7).
pub(crate) const TRAILERS_OPERATION: &str = "DetailModalTrailers";
/// Persisted query of `DetailModalTrailers`: a constant of the web UI seen 2026-12-21
/// (NF-OBS-TL141 item 5). A new web UI build can drop it; the section then has the `promoVideo`
/// item only.
pub(crate) const TRAILERS_ID: &str = "b7d883ac-ee4f-4b49-b8f1-d1b72bb01f6b";
pub(crate) const TRAILERS_VERSION: u32 = 102;

/// JSON body of a `DetailModalTrailers` request: the 5 `variables` of the web UI (NF-OBS-TL141
/// item 5), `videoIds` as JSON numbers in order. `opaqueImageFormat` is `"JPG"`, not the web UI's
/// `"WEBP"`: the poster decoder has JPEG and PNG only (lead decision 140 addendum).
pub(crate) fn trailers_body(ids: &[String]) -> String {
    let video_ids: Vec<u64> = ids.iter().filter_map(|i| i.parse().ok()).collect();
    json!({
        "operationName": TRAILERS_OPERATION,
        "variables": {
            "enableEntityCapabilityStates": false,
            "provideCanonicalEntityView": true,
            "artworkContext": {},
            "videoIds": video_ids,
            "opaqueImageFormat": "JPG"
        },
        "extensions": {"persistedQuery": {"id": TRAILERS_ID, "version": TRAILERS_VERSION}}
    })
    .to_string()
}

/// The trailer items of a `DetailModalTrailers` answer (NF-OBS-TL141 item 6): `data.videos[]` in
/// order, without the ones whose `isPlayable` is false or whose `videoId` is not a positive whole
/// number. Title `title`, picture `boxartMerchStill` (`url`, `width`, `height`), length
/// `displayRuntimeSec`. The log line `[catalog] trailers videos n=<videos> playable=<items>
/// keys=<sorted keys of the first video>` (no value, no title). A GraphQL error or no
/// `data.videos` is an error.
pub(crate) fn parse_trailers(text: &str) -> Res<(Vec<Trailer>, String)> {
    let v: Value = serde_json::from_str(text).map_err(|_| CatalogError::Parse("trailers: GraphQL answer is not JSON".into()))?;
    if v.get("errors").and_then(Value::as_array).is_some_and(|e| !e.is_empty()) {
        return Err(CatalogError::Api("trailers: GraphQL error".into()));
    }
    let videos = v.pointer("/data/videos").and_then(Value::as_array).ok_or_else(|| CatalogError::Parse("trailers: no data.videos".into()))?;
    let items: Vec<Trailer> = videos
        .iter()
        .filter(|x| x.get("isPlayable").and_then(Value::as_bool) != Some(false))
        .filter_map(|x| {
            let id = x.get("videoId")?.as_u64().filter(|&n| n > 0)?.to_string();
            let image = x.get("boxartMerchStill").and_then(|b| {
                let url = b.get("url")?.as_str().filter(|u| !u.is_empty())?;
                let dim = |k: &str| b.get(k).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
                Some(Image { url: url.to_string(), width: dim("width"), height: dim("height") })
            });
            let title = x.get("title").and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
            Some(Trailer { id, title, runtime_s: secs(x.get("displayRuntimeSec")).filter(|&s| s > 0), image })
        })
        .collect();
    let mut keys: Vec<&str> = videos.first().and_then(Value::as_object).map(|o| o.keys().map(String::as_str).collect()).unwrap_or_default();
    keys.sort_unstable();
    let diag = format!("[catalog] trailers videos n={} playable={} keys={}", videos.len(), items.len(), if keys.is_empty() { "-".to_string() } else { keys.join(",") });
    Ok((items, diag))
}

/// The series of a `DetailModal` entity (lead decision 139, NF-OBS-TG139 item 1): only a `Movie`
/// whose first `titleGroupMemberships[]` has `kind` `TITLE`, a title and at least one sibling
/// `videoId`. A show, or a movie in no series (an empty list), has none.
fn title_group_of(e: &Value) -> Option<TitleGroup> {
    if e.get("__typename").and_then(Value::as_str) != Some("Movie") {
        return None;
    }
    let m = e.get("titleGroupMemberships")?.as_array()?.first()?;
    if m.get("kind").and_then(Value::as_str) != Some("TITLE") {
        return None;
    }
    let name = m.get("title").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())?.to_string();
    let ids: Vec<String> = m
        .get("siblings")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|x| x.get("videoId").and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| n.to_string()))))
        .collect();
    (!ids.is_empty()).then_some(TitleGroup { name, ids })
}

/// Headers of a web UI GraphQL request with operation `op` (`VideoDetailsModalSimilars`,
/// `DetailModal`, `PreviewModalVideoTitleGroup`): the headers of the search request with this operation name and the home as the
/// originating URL (as `catalog_pinot::headers`). The operations send the same header names
/// (NF-OBS-DM138 item 5, NF-OBS-TG139). No new identity value (lead decision 56).
fn gql_headers(site: &Site, cookies: &Cookies, op: &str) -> Vec<(&'static str, String)> {
    let mut h = catalog_gql::headers(site, cookies, "");
    for (k, v) in h.iter_mut() {
        match *k {
            "x-netflix.context.operation-name" => *v = op.to_string(),
            "x-netflix.request.originating.url" => *v = msl::BROWSE_URL.to_string(),
            _ => {}
        }
    }
    h
}

/// The cards of a `VideoDetailsModalSimilars` answer (`data.entities[]`, in answer order), and
/// the diagnostic line `[catalog] similars n=<cards> keys=<sorted keys of the first entity>`
/// (key names only, never a value or a title; `-`: no entity). An entity without a `videoId`, or
/// of another kind than `Show` and `Movie`, is skipped. Missing fields are None.
pub(crate) fn parse_similars(text: &str) -> Res<(Vec<Similar>, String)> {
    parse_entities("similars", text)
}

/// The cards of a `PreviewModalVideoTitleGroup` answer (`data.entities[]`, in answer order), and
/// the diagnostic line `[catalog] titlegroup n=<cards> keys=<sorted keys of the first entity>`:
/// as `parse_similars` (the same entity keys, NF-OBS-TG139 item 5).
pub(crate) fn parse_title_group(text: &str) -> Res<(Vec<Similar>, String)> {
    parse_entities("titlegroup", text)
}

/// The cards of a GraphQL answer with `data.entities[]` (`parse_similars`, `parse_title_group`);
/// `what`: the request name in the diagnostic line and in errors.
fn parse_entities(what: &str, text: &str) -> Res<(Vec<Similar>, String)> {
    let v: Value = serde_json::from_str(text).map_err(|_| CatalogError::Parse(format!("{what}: GraphQL answer is not JSON")))?;
    if v.get("errors").and_then(Value::as_array).is_some_and(|e| !e.is_empty()) {
        return Err(CatalogError::Api(format!("{what}: GraphQL error")));
    }
    let list = v.pointer("/data/entities").and_then(Value::as_array).ok_or_else(|| CatalogError::Parse(format!("{what}: no data.entities")))?;
    let keys = list.first().and_then(Value::as_object).map(|o| {
        let mut k: Vec<&str> = o.keys().map(String::as_str).collect();
        k.sort_unstable();
        k.join(",")
    });
    let items: Vec<Similar> = list.iter().filter_map(similar_entity).collect();
    let diag = format!("[catalog] {what} n={} keys={}", items.len(), keys.filter(|k| !k.is_empty()).unwrap_or_else(|| "-".into()));
    Ok((items, diag))
}

/// One card of a GraphQL entity (`parse_similars`). Field names other than those of
/// `title_facts` are **[不確定]** (docs/design/UX-DETAIL-SIMILAR.md section 7).
fn similar_entity(e: &Value) -> Option<Similar> {
    let kind = match e.get("__typename").and_then(Value::as_str) {
        Some("Show") => Kind::Show,
        Some("Movie") => Kind::Movie,
        _ => return None,
    };
    let id = num(e.get("videoId"))?;
    let text = |x: Option<&Value>| x.and_then(|x| x.as_str().or_else(|| x.get("text").and_then(Value::as_str))).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let synopsis = text(e.get("contextualSynopsis")).or_else(|| text(e.get("synopsis")));
    let facts = title_facts(e);
    Some(Similar {
        item: TitleRef {
            id: id.to_string(),
            kind,
            title: text(e.get("title")).unwrap_or_default(),
            poster: entity_image(e),
            runtime_s: facts.runtime_s,
            bookmark_s: None,
            logo: None,
        },
        facts,
        synopsis,
    })
}

/// The first picture of entity `e`: in key order, a top-level key with `art` or `image` in its
/// name (case ignored) whose object has a `url` string (or whose `url` is one level below).
/// Its `width` and `height` when given, else the 16:9 card size.
fn entity_image(e: &Value) -> Option<Image> {
    let o = e.as_object()?;
    let mut keys: Vec<&String> = o.keys().filter(|k| ["art", "image"].iter().any(|w| k.to_ascii_lowercase().contains(w))).collect();
    keys.sort();
    keys.into_iter().find_map(|k| {
        let v = &o[k];
        let node = if v.get("url").is_some() { v } else { v.as_object()?.values().find(|x| x.get("url").and_then(Value::as_str).is_some())? };
        let url = node.get("url").and_then(Value::as_str).filter(|u| u.starts_with("https://"))?;
        let dim = |k: &str, d: u32| node.get(k).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).unwrap_or(d);
        Some(Image { url: url.to_string(), width: dim("width", POSTER.1), height: dim("height", POSTER.2) })
    })
}

/// The diagnostic line of the details request (lead decision 136 item 3): key names only, sorted,
/// never a value. `maturity` also lists the keys under `rating` as `rating.<key>`; `-` is no key.
fn extra_keys_diag(g: &Value, v: &Value) -> String {
    let keys = |x: Option<&Value>| -> Vec<String> { x.and_then(Value::as_object).map(|o| o.keys().cloned().collect()).unwrap_or_default() };
    let maturity = field(g, v, "maturity");
    let mut m = keys(maturity);
    m.extend(keys(maturity.and_then(|x| x.get("rating")).and_then(|r| resolve(g, r))).into_iter().map(|k| format!("rating.{k}")));
    m.sort();
    let mut d = keys(field(g, v, "delivery"));
    d.sort();
    let list = |l: Vec<String>| if l.is_empty() { "-".to_string() } else { l.join(",") };
    let label = if field(g, v, "numSeasonsLabel").is_some() { "yes" } else { "no" };
    format!("[catalog] details extra keys maturity={} delivery={} label={label}", list(m), list(d))
}

/// The `current` episode of show node `v`: the id of its summary (else of the ref), and the
/// summary's season number.
fn current_episode(g: &Value, v: &Value) -> Option<EpisodeRef> {
    let raw = v.get("current")?;
    let node = resolve(g, raw)?;
    let sum = field(g, node, "summary");
    let id = num(sum.and_then(|s| s.get("id"))).or_else(|| ref_id(raw))?;
    Some(EpisodeRef { id: id.to_string(), season: secs(sum.and_then(|s| s.get("season"))).filter(|&n| n > 0) })
}

/// The current episode of show `id` in graph `g` (`Catalog::current`): the node `current` refers
/// to, as `current_episode` finds it, with its title, runtime and bookmark. Missing fields are
/// None; no node is None.
fn parse_current(g: &Value, id: u64) -> Option<CurrentEp> {
    let v = g.get("videos").and_then(|vs| vs.get(id.to_string())).and_then(|v| resolve(g, v))?;
    let raw = v.get("current")?;
    let node = resolve(g, raw)?;
    let sum = field(g, node, "summary");
    let ep = num(sum.and_then(|s| s.get("id"))).or_else(|| ref_id(raw))?;
    let pos = |k: &str| secs(sum.and_then(|s| s.get(k))).filter(|&n| n > 0);
    Some(CurrentEp {
        id: ep.to_string(),
        season: pos("season"),
        number: pos("episode"),
        title: str_field(g, node, "title"),
        runtime_s: secs(field(g, node, "runtime")),
        bookmark_s: secs(field(g, node, "bookmarkPosition")),
    })
}

/// Falcor `availability` of video node `v` (DEF-BILLBOARD-UNAVAILABLE): an `atom` whose
/// `isPlayable` is a boolean. No key, a `sentinel`, an `error` or another type: None.
pub(crate) fn availability(v: &Value) -> Option<Availability> {
    let atom = v.get("availability")?;
    if atom.get("$type").and_then(Value::as_str) != Some("atom") {
        return None;
    }
    let value = atom.get("value")?;
    Some(Availability {
        playable: value.get("isPlayable")?.as_bool()?,
        cause: value.get("unplayableCause").and_then(Value::as_str).map(str::to_string),
    })
}

/// `unplayableCause` for the log: an upper case enum name (`A-Z`, `0-9`, `_`), else `?`; `none`
/// when there is none. Never other text of the answer.
fn cause_name(c: Option<&str>) -> &str {
    match c {
        None => "none",
        Some(c) if !c.is_empty() && c.len() <= 64 && c.chars().all(|x| x.is_ascii_uppercase() || x.is_ascii_digit() || x == '_') => c,
        Some(_) => "?",
    }
}

/// Titles of a list node, and the number of list entries (for paging).
fn parse_titles(g: &Value, list: &Value) -> (Vec<TitleRef>, usize) {
    let entries = list_entries(g, list);
    let n = entries.len();
    (entries.into_iter().filter_map(|(_, e)| parse_title(g, e)).collect(), n)
}

// ---------------------------------------------------------------------------------------------
// Profiles (P1): list, PIN check, switch (docs/catalog/api.md 2.8). Profile ids and the PIN
// never go into log lines or error messages; logs say "profile #n" (REQ-PRF-017).

impl Catalog {
    /// The account's profiles in display order (api.md 2.8.1). Two pathEvaluator requests: the
    /// list length, then the summaries and avatars of profiles 0 to length - 1.
    pub fn profiles(&self) -> Res<Vec<Profile>> {
        let g = self.path_request("profiles", &[json!(["profilesList", "summary"]), json!(["profilesList", "current", "summary"])])?;
        let n = get_path(&g, &["profilesList", "summary"])
            .and_then(|s| num(s.get("length")))
            .ok_or_else(|| CatalogError::Parse("profiles: no list length".into()))? as usize;
        if n == 0 {
            return Err(CatalogError::Parse("profiles: empty list".into()));
        }
        let range = json!({"from": 0, "to": n - 1});
        let paths = [
            json!(["profilesList", range, "summary"]),
            json!(["profilesList", range, "avatar", "images", "byWidth", 320]),
        ];
        let g = self.path_request("profiles", &paths)?;
        let list = g.get("profilesList").and_then(|l| resolve(&g, l)).ok_or_else(|| CatalogError::Parse("profiles: no list".into()))?;
        let mut out = Vec::new();
        for i in 0..n {
            let Some(p) = list.get(i.to_string()).and_then(|e| resolve(&g, e)) else { continue };
            let Some(sum) = field(&g, p, "summary") else { continue };
            let Some(id) = sum.get("guid").and_then(Value::as_str).filter(|s| !s.is_empty()) else { continue };
            let flag = |k: &str| sum.get(k).and_then(Value::as_bool).unwrap_or(false);
            out.push(Profile {
                id: id.to_string(),
                name: decode_html(sum.get("profileName").and_then(Value::as_str).unwrap_or_default()),
                kids: flag("isKids"),
                pin: flag("isPinLocked"),
                avatar: walk(&g, p, &["avatar", "images", "byWidth", "320"]).and_then(Value::as_str).map(str::to_string),
            });
        }
        if out.is_empty() {
            return Err(CatalogError::Parse("profiles: no profile in the list".into()));
        }
        {
            let mut st = self.lock();
            st.profile_ids = out.iter().map(|p| p.id.clone()).collect();
            st.kids_ids = out.iter().filter(|p| p.kids).map(|p| p.id.clone()).collect();
        }
        Ok(out)
    }

    /// Make `id` the profile of the web session (api.md 2.8.2, 2.8.4). With `pin`, the PIN check
    /// comes first; the PIN goes only into that request and is zeroed after it. Then the switch
    /// request, then `/browse` again (new `authURL` and `userGuid`, shared with `Msl`), then all
    /// cached catalog data of the old profile is dropped. Manifest, license and playback events
    /// use the `NETFLIXID` cookies, so they follow the session's profile (api.md 2.8.3).
    /// The caller must not switch during a playback (api.md 2.8.2).
    pub fn switch_profile(&self, id: &str, pin: Option<Secret>) -> Result<(), ProfileError> {
        if id.is_empty() {
            return Err(CatalogError::Api("profile switch: empty profile id".into()).into());
        }
        let n = self.profile_no(id);
        if msl::read_site(&self.site).profile_guid == id {
            // No request. The cache is still dropped: the `Site` can show this profile after an
            // earlier switch that failed after its request (a later /browse re-read on HTTP
            // 401/404), and cached data may then be from the profile before it.
            self.clear_profile_data(None);
            (self.log)(&format!("[catalog] profile {n}: already current, no request"));
            return Ok(());
        }
        if let Some(pin) = pin {
            self.verify_pin(id, pin)?;
        }
        self.switch_request(id)?;
        // The session is on the new profile from here on, whatever the next steps give. Until
        // the new `Site` is read, it is of the old profile: no disk cache (`site_stale`). A
        // failed read keeps it set until a later read works.
        let epoch = self.clear_profile_data(Some(true));
        let site = self.read_site_page()?;
        {
            let mut st = self.lock();
            // Another switch since the clear above: its `Site` stays (never seen in one UI).
            if st.profile_epoch != epoch {
                drop(st);
                (self.log)("[catalog] service=netflix site dropped: profile changed");
                return Err(CatalogError::Api("profile switch: another switch came first".into()).into());
            }
            // The new `Site` and the second clear in one state lock: a fetch started between
            // the first clear and here has the new epoch but sent the old `authURL` and guid;
            // what it stored is dropped, and `site_stale` ends with the new `Site`.
            *self.site.write().unwrap_or_else(|e| e.into_inner()) = site;
            Self::clear_state(&mut st, Some(false));
        }
        if msl::read_site(&self.site).profile_guid != id {
            return Err(CatalogError::Api("profile switch: the session kept another profile".into()).into());
        }
        (self.log)(&format!("[catalog] profile {n}: switched"));
        Ok(())
    }

    /// Drop all cached catalog data. Fetches started before this store nothing (`profile_epoch`);
    /// rows of the old home answer StaleRow (`generation`, rule 1). `stale`: the new
    /// `site_stale`, in the same lock (None: unchanged).
    /// Returns the new `profile_epoch`.
    fn clear_profile_data(&self, stale: Option<bool>) -> u64 {
        let mut st = self.lock();
        Self::clear_state(&mut st, stale);
        st.profile_epoch
    }

    fn clear_state(st: &mut State, stale: Option<bool>) {
        if let Some(v) = stale {
            st.site_stale = v;
        }
        st.profile_epoch += 1;
        st.generation += 1;
        st.home = None;
        st.pinot = None;
        st.rows.clear();
        st.details.clear();
        st.modals.clear();
        st.seasons.clear();
        st.episodes.clear();
        st.search.clear();
    }

    /// The directory of this service's catalog cache for the current profile (see `cache_dir`).
    pub fn cache_dir(&self) -> PathBuf {
        cache_dir(&cache_base(), ServiceId::Netflix, &msl::read_site(&self.site).profile_guid)
    }

    /// "#n" (1-based place in the last profile list), or "#?" when not in it.
    fn profile_no(&self, id: &str) -> String {
        match self.lock().profile_ids.iter().position(|p| p == id) {
            Some(i) => format!("#{}", i + 1),
            None => "#?".into(),
        }
    }

    fn profile_headers(&self, s: &Site, accept: &str) -> Vec<(&'static str, String)> {
        vec![
            ("User-Agent", msl::UA.to_string()),
            ("Cookie", self.cookies.header()),
            ("Accept", accept.to_string()),
            ("x-netflix.nq.stack", "prod".to_string()),
            ("x-netflix.request.client.user.guid", s.profile_guid.clone()),
        ]
    }

    /// POST the PIN check (api.md 2.8.4). The body is built in a `Secret` with enough capacity,
    /// so no copy of the PIN is left in freed memory by a reallocation.
    fn verify_pin(&self, id: &str, pin: Secret) -> Result<(), ProfileError> {
        let (headers, body) = {
            let s = msl::read_site(&self.site);
            if s.auth_url.is_empty() {
                return Err(CatalogError::Parse(format!("reactContext without authURL ({})", s.catalog_diag)).into());
            }
            let mut body = Secret::with_capacity(6 * (pin.len() + id.len() + s.auth_url.len()) + 64);
            body.push_str("{\"pin\":");
            push_json_str(&mut body, pin.expose());
            body.push_str(",\"action\":\"verify\",\"guid\":");
            push_json_str(&mut body, id);
            body.push_str(",\"authURL\":");
            push_json_str(&mut body, &s.auth_url);
            body.push('}');
            let mut headers = self.profile_headers(&s, "application/json, text/javascript, */*");
            headers.push(("Content-Type", "application/json".to_string()));
            (headers, body)
        };
        drop(pin);
        let r = self.post_retry("profile PIN", PROFILE_LOCK_URL, &headers, body.expose());
        drop(body);
        let (code, text) = r?;
        match code {
            200 => {}
            401 => return Err(ProfileError::WrongPin),
            c => return Err(CatalogError::Api(format!("profile PIN: HTTP {c}")).into()),
        }
        let v: Value = serde_json::from_str(&text).map_err(|_| CatalogError::Parse("profile PIN: response is not JSON".into()))?;
        if v.get("status").and_then(Value::as_str) == Some("error") {
            return Err(CatalogError::Api("profile PIN: the service returned an error".into()).into());
        }
        if v.get("success") == Some(&Value::Bool(true)) { Ok(()) } else { Err(ProfileError::WrongPin) }
    }

    /// GET the switch (api.md 2.8.2). The guid header is the profile before the switch.
    fn switch_request(&self, id: &str) -> Result<(), ProfileError> {
        let (url, headers) = {
            let s = msl::read_site(&self.site);
            if s.auth_url.is_empty() {
                return Err(CatalogError::Parse(format!("reactContext without authURL ({})", s.catalog_diag)).into());
            }
            let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
            let url = format!(
                "{PROFILE_SWITCH_URL}?switchProfileGuid={}&_={ms}&authURL={}",
                form_encode(id),
                form_encode(&s.auth_url)
            );
            (url, self.profile_headers(&s, "*/*"))
        };
        let (code, text, set_cookies) = self.with_retry("profile switch", || self.http.get_set_cookies(&url, &headers))?;
        match code {
            200 => {}
            c => return Err(CatalogError::Api(format!("profile switch: HTTP {c}")).into()),
        }
        let v: Value = serde_json::from_str(&text).map_err(|_| CatalogError::Parse("profile switch: response is not JSON".into()))?;
        // Success: the web answer `{"isKids":..}` (2026-12-23), or the older `status: success`.
        let ok = v.get("status").and_then(Value::as_str) == Some("success") || v.as_object().is_some_and(|o| o.contains_key("isKids"));
        if !ok {
            return Err(CatalogError::Api("profile switch: the service refused the profile".into()).into());
        }
        self.take_session_cookies(&set_cookies);
        Ok(())
    }

    /// The switch answer carries the session of the new profile in `Set-Cookie`: replace the
    /// `NetflixId` and `SecureNetflixId` in memory (all clones), then write them to the login
    /// data file. A failed write is logged; the new values stay in use. Names only in the log.
    fn take_session_cookies(&self, set_cookies: &[String]) {
        let (nid, snid) = msl::session_set_cookies(set_cookies);
        if nid.is_none() && snid.is_none() {
            return;
        }
        let saved = self.cookies.replace_session(self.login_file.as_deref(), nid, snid);
        (self.log)("[catalog] cookies NetflixId SecureNetflixId updated");
        if let Err(reason) = saved {
            (self.log)(&format!("[catalog] cookie save failed reason={reason}"));
        }
    }
}

/// Base directory of the catalog cache: `<cache home>/omniplay/catalog` (`crate::platform`:
/// Linux `$XDG_CACHE_HOME`, else `~/.cache`; Windows `%LOCALAPPDATA%`).
pub fn cache_base() -> PathBuf {
    crate::platform::cache_home().join("omniplay").join("catalog")
}

/// Catalog cache directory of one profile (REQ-PRF-032): `<base>/<service>/<hash>`. The hash is
/// the first 16 hex characters of SHA-256 of the profile id, so the path has no plain id.
pub fn cache_dir(base: &Path, svc: ServiceId, profile_id: &str) -> PathBuf {
    base.join(svc.name()).join(profile_hash(profile_id))
}

/// First 16 hex characters of SHA-256 of `id`.
pub fn profile_hash(id: &str) -> String {
    Sha256::digest(id.as_bytes()).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// Append `s` as a JSON string literal (quotes and escapes), without a temporary copy.
fn push_json_str(out: &mut Secret, s: &str) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                out.push_str("\\u00");
                out.push(HEX[(c as usize) >> 4] as char);
                out.push(HEX[(c as usize) & 15] as char);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Follow `keys` from `v`, resolving refs and atoms on the way.
fn walk<'a>(g: &'a Value, v: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    let mut cur = v;
    for k in keys {
        cur = resolve(g, cur)?.get(*k)?;
    }
    resolve(g, cur)
}

/// Decode the HTML entities of a profile name (api.md 2.8.1): the named ones Netflix uses and
/// numeric ones. An unknown entity stays as is.
fn decode_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').filter(|&e| e <= 10);
        let decoded = end.and_then(|e| {
            let name = &rest[1..e];
            let c = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some('\u{a0}'),
                _ => {
                    let n = if let Some(h) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
                        u32::from_str_radix(h, 16).ok()
                    } else {
                        name.strip_prefix('#').and_then(|d| d.parse().ok())
                    };
                    n.and_then(char::from_u32)
                }
            };
            c.map(|c| (c, e))
        });
        match decoded {
            Some((c, e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

// ---------------------------------------------------------------------------------------------
// Source (TD-MULTISRC): the browse pages give ids as strings; the catalog keeps its u64 ids.

fn source_id(id: &str) -> Res<u64> {
    service::netflix_id(id).ok_or_else(|| CatalogError::Api(format!("not a video id: {id}")))
}

impl service::Source for Catalog {
    /// The home, then the catalog cache of the profile is overwritten (M5, REQ-MSV-044). The
    /// profile (`profile_epoch`, `profile_guid`) is taken before the fetch; the cache is written
    /// only when no switch came during the fetch, to the directory of that profile, and only
    /// when `site_stale` is clear at the start and at the write (#205 review).
    /// The state lock is held during the write, so a switch (`clear_profile_data`) waits for it.
    fn home(&self, rows: usize, per_row: usize) -> Res<Home> {
        let (epoch, guid, stale) = {
            let st = self.lock();
            (st.profile_epoch, msl::read_site(&self.site).profile_guid.clone(), st.site_stale)
        };
        let h = Catalog::home(self, rows, per_row)?;
        let st = self.lock();
        // A switch during the fetch, or a `Site` that may be of the profile before a switch
        // (at the start or now): not written.
        if st.profile_epoch != epoch || stale || st.site_stale {
            drop(st);
            crate::catalog_cache::skip_profile_changed(ServiceId::Netflix);
            return Ok(h);
        }
        if let Some(base) = &self.cache_base {
            let dir = (!guid.is_empty()).then(|| cache_dir(base, ServiceId::Netflix, &guid));
            crate::catalog_cache::store(dir, ServiceId::Netflix, &h);
        }
        drop(st);
        Ok(h)
    }
    fn row_op(&self, old: &Row, from: u32, rows: usize, per_row: usize) -> Res<RowOutcome> {
        Catalog::row_op(self, old, from, rows, per_row)
    }
    fn details(&self, id: &str) -> Res<Details> {
        Catalog::details(self, source_id(id)?)
    }
    fn seasons(&self, show_id: &str) -> Res<Vec<Season>> {
        Catalog::seasons(self, source_id(show_id)?)
    }
    fn episodes(&self, season_id: &str, from: u32) -> Res<Page<Episode>> {
        Catalog::episodes(self, source_id(season_id)?, from)
    }
    fn search(&self, term: &str, from: u32) -> Res<Page<TitleRef>> {
        Catalog::search(self, term, from)
    }
    fn continue_watching(&self) -> Res<Option<Row>> {
        Catalog::continue_watching(self)
    }
    fn after_play(&self, id: &str) {
        if let Some(id) = service::netflix_id(id) {
            self.invalidate_after_play(id);
        }
    }
    fn page_events(&self) -> PageEvents {
        Catalog::page_events(self)
    }
    fn notifications(&self) -> Option<Vec<crate::catalog_pinot::Notification>> {
        Catalog::notifications(self)
    }
    fn update_page(&self, event: PageEvent, rows: usize, per_row: usize) -> Res<PageUpdate> {
        Catalog::update_page(self, event, rows, per_row)
    }
    fn profiles(&self) -> Result<Vec<Profile>, ProfileError> {
        Ok(Catalog::profiles(self)?)
    }
    fn switch_profile(&self, id: &str, pin: Option<Secret>) -> Result<(), ProfileError> {
        Catalog::switch_profile(self, id, pin)
    }
    fn postplay(&self, id: &str) -> Option<PostPlay> {
        Catalog::postplay(self, service::netflix_id(id)?)
    }
    fn current(&self, ids: &[String]) -> Res<Vec<(String, CurrentEp)>> {
        let nums: Vec<u64> = ids.iter().filter_map(|id| service::netflix_id(id)).collect();
        Ok(Catalog::current(self, &nums)?.into_iter().map(|(id, c)| (id.to_string(), c)).collect())
    }
    fn detail_more(&self, id: &str) -> Res<DetailMore> {
        Catalog::detail_more(self, source_id(id)?)
    }
    /// The open card reads the `DetailModal` only (UX-HOVERCARD-NF); the details page reuses it.
    fn card_modal(&self, id: &str) -> Res<Option<DetailModal>> {
        Catalog::detail_modal(self, source_id(id)?).map(Some)
    }
    fn list_supported(&self) -> bool {
        true
    }
    fn set_in_list(&self, id: &str, add: bool) -> Res<bool> {
        Catalog::set_in_list(self, source_id(id)?, add)
    }
    fn remind_supported(&self) -> bool {
        true
    }
    fn set_reminder(&self, id: &str, add: bool) -> Res<service::Reminder> {
        Catalog::set_reminder(self, source_id(id)?, add)
    }
    fn thumb_supported(&self) -> bool {
        true
    }
    fn set_thumb(&self, id: &str, up: bool) -> Res<bool> {
        Catalog::set_thumb(self, source_id(id)?, up)
    }
    fn person(&self, id: u64) -> Result<PersonPage, service::PageError> {
        Ok(Catalog::person(self, id)?)
    }
    fn genre(&self, id: u64, rows: usize, per_row: usize) -> Result<GenrePage, service::PageError> {
        Ok(Catalog::genre(self, id, rows, per_row)?)
    }
    fn genre_more(&self, more: &GenreMore, rows: usize, per_row: usize) -> Result<GenrePage, service::PageError> {
        if let Some((genre, from)) = netflix_lang::parse_cursor(more) {
            return Ok(Catalog::languages_more(self, genre, from)?);
        }
        match more.page_id.strip_prefix(netflix_latest::MORE_PREFIX) {
            Some(loco) => Ok(Catalog::latest_more(self, loco, per_row)?),
            None => Ok(Catalog::genre_more(self, more, rows, per_row)?),
        }
    }
    /// 節目, 電影 (UX-NAV-GENRE), 最新熱門 (UX-NAV-NEW) and 我的清單 (UX-NAV-MY). No request.
    fn pages(&self) -> Vec<service::NavPage> {
        PAGES.to_vec()
    }
    /// 節目 and 電影 are genre pages (UX-NAV-GENRE): `Catalog::feed`. 最新熱門 is the page of
    /// `/latest` (UX-NAV-NEW): `Catalog::latest`.
    fn feed(&self, kind: service::NavPage, _rows: usize, per_row: usize) -> Result<FeedPage, service::PageError> {
        if kind == service::NavPage::New {
            return Ok(Catalog::latest(self, per_row)?);
        }
        if kind == service::NavPage::Languages {
            return Ok(Catalog::languages(self)?);
        }
        match feed_genre(kind) {
            Some(id) => Ok(Catalog::feed(self, id, per_row)?),
            None => Err(service::PageError::Unsupported),
        }
    }
    fn page(&self, kind: service::NavPage, rows: usize, per_row: usize) -> Result<Home, service::PageError> {
        match kind {
            service::NavPage::My => Ok(Catalog::my_list(self, rows, per_row)?),
            _ => Err(service::PageError::Unsupported),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::mpsc::{channel, Receiver, Sender};

    const AUTH: &str = "AUTHURL-SECRET-0123";
    const COOKIE_VAL: &str = "COOKIE-SECRET-4567";

    fn cookies() -> Cookies {
        Cookies::new(COOKIE_VAL.into(), COOKIE_VAL.into(), None)
    }

    fn site(api: &str, build: &str) -> Site {
        Site {
            esn: "NFCDCH-02-TESTESN".into(),
            build_identifier: build.into(),
            locale: "zh-TW".into(),
            ui_version: String::new(),
            browser_version: String::new(),
            os_name: String::new(),
            os_version: String::new(),
            client_version: String::new(),
            auth_url: AUTH.into(),
            api_url: api.into(),
            profile_guid: "GUID1".into(),
            ads_plan: false,
            catalog_diag: String::new(),
            pinot: None,
        }
    }

    type Handler = dyn Fn(&[Value]) -> Result<(u16, String), String> + Send + Sync;
    /// GraphQL handler: the parsed JSON body and the headers.
    type GqlHandler = dyn Fn(&Value, &[(&str, String)]) -> Result<(u16, String), String> + Send + Sync;

    /// Fake HTTP layer: decodes the posted paths (or GraphQL body), counts requests and `/browse` reads.
    struct Fake {
        handler: Box<Handler>,
        gql: Box<GqlHandler>,
        posts: Arc<AtomicUsize>,
        sites: Arc<AtomicUsize>,
        bodies: Arc<Mutex<Vec<String>>>,
        /// The `/browse` HTML of `Http::browse` (None: a page without a GraphQL cache), and the reads.
        page: Arc<Mutex<Option<String>>>,
        browses: Arc<AtomicUsize>,
    }

    fn form_decode(s: &str) -> String {
        let b = s.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'%' {
                out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
                i += 3;
            } else {
                out.push(b[i]);
                i += 1;
            }
        }
        String::from_utf8(out).unwrap()
    }

    impl Http for Fake {
        fn post(&self, url: &str, headers: &[(&str, String)], body: &str) -> Result<(u16, String), String> {
            self.posts.fetch_add(1, Ordering::SeqCst);
            self.bodies.lock().unwrap().push(body.to_string());
            if url == catalog_gql::URL {
                return (self.gql)(&serde_json::from_str(body).expect("GraphQL body is JSON"), headers);
            }
            assert!(headers.iter().any(|(k, v)| *k == "x-netflix.request.client.user.guid" && v == "GUID1"));
            // A Falcor call (`callPath=`) goes to `CALL_QUERY`, every get to `QUERY`.
            let query = if body.starts_with("callPath=") { CALL_QUERY } else { QUERY };
            assert!(url.ends_with(&format!("/pathEvaluator?{query}")), "{url}");
            let paths: Vec<Value> = body
                .split('&')
                .filter_map(|kv| kv.strip_prefix("path=").or_else(|| kv.strip_prefix("callPath=")))
                .map(|p| serde_json::from_str(&form_decode(p)).unwrap())
                .collect();
            assert!(body.ends_with(&format!("authURL={}", form_encode(AUTH))));
            (self.handler)(&paths)
        }
        fn get(&self, url: &str, _: &[(&str, String)]) -> Result<(u16, String), String> {
            panic!("unexpected GET {url}")
        }
        fn fetch_site(&self, _: &Cookies) -> Result<Site, SiteError> {
            self.sites.fetch_add(1, Ordering::SeqCst);
            Ok(site("https://example.invalid/api2", "v2"))
        }
        fn browse(&self, _: &Cookies) -> Result<(u16, String), String> {
            self.browses.fetch_add(1, Ordering::SeqCst);
            Ok((200, self.page.lock().unwrap().clone().unwrap_or_default()))
        }
        /// The test page is the `/latest` page too; the read is counted in `browses`.
        fn latest(&self, c: &Cookies) -> Result<(u16, String), String> {
            self.browse(c)
        }
        /// The same for `/browse/original-audio` (UX-NAV-LANG).
        fn languages(&self, c: &Cookies) -> Result<(u16, String), String> {
            self.browse(c)
        }
    }

    struct T {
        cat: Catalog,
        posts: Arc<AtomicUsize>,
        sites: Arc<AtomicUsize>,
        bodies: Arc<Mutex<Vec<String>>>,
        now: Arc<Mutex<Instant>>,
        logs: Arc<Mutex<Vec<String>>>,
        shared: Arc<RwLock<Site>>,
        page: Arc<Mutex<Option<String>>>,
        browses: Arc<AtomicUsize>,
    }

    impl T {
        fn posts(&self) -> usize {
            self.posts.load(Ordering::SeqCst)
        }
        fn advance(&self, d: Duration) {
            *self.now.lock().unwrap() += d;
        }
    }

    fn fake(h: impl Fn(&[Value]) -> Result<(u16, String), String> + Send + Sync + 'static) -> T {
        fake_gql(|_, _| panic!("unexpected GraphQL request"), h)
    }

    fn fake_gql(
        gql: impl Fn(&Value, &[(&str, String)]) -> Result<(u16, String), String> + Send + Sync + 'static,
        h: impl Fn(&[Value]) -> Result<(u16, String), String> + Send + Sync + 'static,
    ) -> T {
        let posts = Arc::new(AtomicUsize::new(0));
        let sites = Arc::new(AtomicUsize::new(0));
        let bodies = Arc::new(Mutex::new(Vec::new()));
        let now = Arc::new(Mutex::new(Instant::now()));
        let logs = Arc::new(Mutex::new(Vec::new()));
        let shared = msl::shared(site("https://example.invalid/api", "v1"));
        let page = Arc::new(Mutex::new(None));
        let browses = Arc::new(AtomicUsize::new(0));
        let http = Fake {
            handler: Box::new(h),
            gql: Box::new(gql),
            posts: posts.clone(),
            sites: sites.clone(),
            bodies: bodies.clone(),
            page: page.clone(),
            browses: browses.clone(),
        };
        let n = now.clone();
        let l = logs.clone();
        let cat = Catalog::with_parts(
            cookies(),
            shared.clone(),
            Box::new(http),
            Arc::new(move || *n.lock().unwrap()),
            Arc::new(move |m| l.lock().unwrap().push(m.to_string())),
            vec![Duration::from_millis(1); 3],
        );
        T { cat, posts, sites, bodies, now, logs, shared, page, browses }
    }

    fn ok(g: Value) -> Result<(u16, String), String> {
        Ok((200, json!({ "jsonGraph": g }).to_string()))
    }

    fn atom(v: Value) -> Value {
        json!({"$type": "atom", "value": v})
    }

    fn rf(p: Value) -> Value {
        json!({"$type": "ref", "value": p})
    }

    fn video(id: u64, kind: &str) -> Value {
        json!({
            "title": atom(json!(format!("Title {id}"))),
            "summary": atom(json!({"id": id, "type": kind})),
            "runtime": atom(json!(6000)),
            "bookmarkPosition": atom(json!(if id.is_multiple_of(2) { 1200 } else { -1 })),
            "boxarts": {"_665x375": {"jpg": atom(json!({"url": format!("https://example.invalid/b/{id}.jpg?sig=QSECRET")}))}}
        })
    }

    /// One list node with items `from..from+n` (ids base+i) plus their videos in `videos`.
    fn list_node(base: u64, from: usize, n: usize, videos: &mut serde_json::Map<String, Value>) -> serde_json::Map<String, Value> {
        let mut l = serde_json::Map::new();
        for i in from..from + n {
            let id = base + i as u64;
            l.insert(i.to_string(), json!({"reference": rf(json!(["videos", id.to_string()]))}));
            videos.insert(id.to_string(), video(id, "movie"));
        }
        l
    }

    struct L(&'static str, &'static str, &'static str, usize);

    /// A home graph; `lists` in LoCo order. Items: 2 per list, ids 1000*(rank+1)+i.
    fn home_graph(lists: &[L]) -> Value {
        let mut root = serde_json::Map::new();
        root.insert("componentSummary".into(), atom(json!({"length": lists.len()})));
        let mut ls = serde_json::Map::new();
        let mut videos = serde_json::Map::new();
        for (rank, L(id, ctx, name, len)) in lists.iter().enumerate() {
            root.insert(rank.to_string(), rf(json!(["lists", id])));
            let mut node = list_node(1000 * (rank as u64 + 1), 0, (*len).min(2), &mut videos);
            node.insert("componentSummary".into(), atom(json!({"context": ctx, "displayName": name, "length": len})));
            ls.insert(id.to_string(), Value::Object(node));
        }
        root.insert(lists.len().to_string(), json!({"$type": "sentinel"}));
        json!({"loco": rf(json!(["locos", "L-ROOT"])), "locos": {"L-ROOT": root}, "lists": ls, "videos": videos})
    }

    fn is_home(p: &[Value]) -> bool {
        p.first() == Some(&json!(["loco", "componentSummary"]))
    }

    fn first_list(p: &[Value]) -> Option<String> {
        (p.first()?.get(0)? == "lists").then(|| p[0][1].as_str().unwrap().to_string())
    }

    /// A row page answer for `list`: `n` items from `from`.
    fn row_graph(list: &str, from: usize, n: usize) -> Value {
        let mut videos = serde_json::Map::new();
        let node = list_node(5000, from, n, &mut videos);
        json!({"lists": {list: node}, "videos": videos})
    }

    const HOME1: &[L] = &[
        L("L-BB", "billboard", "Billboard", 1),
        L("L-CW", "continueWatching", "Continue", 3),
        L("L-EMPTY", "queue", "My List", 0),
        L("L-POP", "popularTitles", "Popular", 30),
        L("L-NEW", "newRelease", "New", 12),
    ];

    #[test]
    fn resolve_ref_atom_sentinel() {
        let g = json!({
            "a": rf(json!(["b", 1])),
            "b": {"1": rf(json!(["c"]))},
            "c": atom(json!("value")),
            "s": {"$type": "sentinel"},
            "e": {"$type": "atom"},
            "w": {"reference": rf(json!(["c"]))},
            "mid": rf(json!(["b"])),
        });
        assert_eq!(resolve(&g, &g["a"]), Some(&json!("value")), "chained ref");
        assert_eq!(resolve(&g, &g["c"]), Some(&json!("value")), "atom");
        assert_eq!(resolve(&g, &g["s"]), None, "sentinel");
        assert_eq!(resolve(&g, &g["e"]), None, "atom without value");
        assert_eq!(resolve(&g, &g["w"]), Some(&json!("value")), "reference wrapper");
        assert_eq!(resolve(&g, &rf(json!(["nothing", "here"]))), None, "dangling ref");
        assert_eq!(resolve(&g, &rf(json!(["mid", "1"]))), Some(&json!("value")), "ref through a ref");
        assert_eq!(get_path(&g, &["mid", "1"]), Some(&json!("value")));
        let looped = json!({"x": rf(json!(["x"]))});
        assert_eq!(resolve(&looped, &looped["x"]), None, "ref loop ends");
    }

    #[test]
    fn resolve_ref_loops_through_paths_end() {
        let g = json!({"x": rf(json!(["x", "y"]))});
        assert_eq!(resolve(&g, &g["x"]), None, "self loop inside the path");
        let g = json!({"a": rf(json!(["b", "y"])), "b": rf(json!(["a", "y"]))});
        assert_eq!(resolve(&g, &g["a"]), None, "a -> b -> a inside the paths");
        assert_eq!(get_path(&g, &["a", "y"]), None);
        // A deep but finite chain within the budget still resolves.
        let g = json!({"r0": rf(json!(["r1"])), "r1": rf(json!(["r2", "k"])), "r2": {"k": atom(json!(7))}});
        assert_eq!(resolve(&g, &g["r0"]), Some(&json!(7)));
    }

    #[test]
    fn list_refs_numeric_order_until_empty() {
        let g = json!({"v": {"a": atom(json!("A")), "b": atom(json!("B")), "c": atom(json!("C"))}});
        let list = json!({
            "10": rf(json!(["v", "a"])),
            "2": rf(json!(["v", "c"])),
            "0": rf(json!(["v", "a"])),
            "1": {"reference": rf(json!(["v", "b"]))},
            "3": {"$type": "sentinel"},
            "4": rf(json!(["v", "b"])),
            "componentSummary": atom(json!({"length": 5})),
        });
        let got: Vec<&Value> = list_refs(&g, &list);
        assert_eq!(got, vec![&json!("A"), &json!("B"), &json!("C")]);
        // "10" sorts after "2", and the empty atom ends the list.
        let list2 = json!({"10": rf(json!(["v", "a"])), "2": rf(json!(["v", "c"])), "3": {"$type": "atom"}, "11": rf(json!(["v", "b"]))});
        assert_eq!(list_refs(&g, &list2), vec![&json!("C")]);
        // Kids profile character refs are skipped, not an end.
        let g3 = json!({"v": {"a": atom(json!("A"))}, "characters": {"9": atom(json!("K"))}});
        let list3 = json!({"0": rf(json!(["characters", "9"])), "1": rf(json!(["v", "a"]))});
        assert_eq!(list_refs(&g3, &list3), vec![&json!("A")]);
    }

    #[test]
    fn home_rows_ranks_ids_items() {
        let t = fake(|p| {
            assert!(is_home(p));
            assert_eq!(p[1], json!(["loco", {"from": 0, "to": 50}, "componentSummary"]));
            assert_eq!(p[2], json!(["loco", {"from": 0, "to": 11}, {"from": 0, "to": 1}, "reference", ITEM_FIELDS]));
            assert_eq!(p[3], json!(["loco", {"from": 0, "to": 11}, {"from": 0, "to": 1}, "reference", "boxarts", "_665x375", "jpg"]));
            assert!(!p.iter().any(|p| p.to_string().contains("artWorkByType")));
            ok(home_graph(HOME1))
        });
        let h = t.cat.home(10, 2).unwrap();
        assert_eq!(h.generation, 1);
        let summary: Vec<_> = h.rows.iter().map(|r| (r.rank, r.id.list_id.as_str(), r.context.as_str(), r.name.as_str(), r.length)).collect();
        assert_eq!(
            summary,
            vec![
                (1, "L-CW", "continueWatching", "Continue", 3),
                (3, "L-POP", "popularTitles", "Popular", 30),
                (4, "L-NEW", "newRelease", "New", 12),
            ]
        );
        assert!(h.rows.iter().all(|r| r.id.generation == 1));
        let cw = &h.rows[0];
        assert_eq!(cw.items.len(), 2);
        assert_eq!(
            cw.items[0],
            TitleRef {
                id: "2000".into(),
                kind: Kind::Movie,
                title: "Title 2000".into(),
                poster: Some(Image { url: "https://example.invalid/b/2000.jpg?sig=QSECRET".into(), width: 665, height: 375 }),
                runtime_s: Some(6000),
                bookmark_s: Some(1200),
                logo: None,
            }
        );
        assert_eq!(cw.items[1].bookmark_s, None, "bookmark -1");
        assert_eq!(cw.items[0].poster.as_ref().unwrap().display_url(), "https://example.invalid/b/2000.jpg");
        // Cached: same answer, no request, same generation.
        assert_eq!(t.cat.home(2, 2).unwrap().rows.len(), 2);
        assert_eq!(t.posts(), 1);
    }

    #[test]
    fn home_fills_rows_beyond_first_request() {
        // 3 billboards push the 2nd normal row past the ranks of the first request (rows + 2).
        let t = fake(|p| {
            if is_home(p) {
                let mut g = home_graph(&[
                    L("L-B1", "billboard", "B", 1),
                    L("L-B2", "billboard", "B", 1),
                    L("L-B3", "billboard", "B", 1),
                    L("L-A", "trendingNow", "A", 5),
                    L("L-C", "topTen", "C", 5),
                ]);
                // Rank 4 is beyond `to: 3`: the server sends only its summary.
                g["lists"]["L-C"] = json!({"componentSummary": atom(json!({"context": "topTen", "displayName": "C", "length": 5}))});
                ok(g)
            } else {
                assert_eq!(first_list(p).as_deref(), Some("L-C"));
                assert_eq!(p[0][2], json!({"from": 0, "to": 1}));
                ok(row_graph("L-C", 0, 2))
            }
        });
        let h = t.cat.home(2, 2).unwrap();
        assert_eq!(h.rows.iter().map(|r| r.id.list_id.as_str()).collect::<Vec<_>>(), ["L-A", "L-C"]);
        assert_eq!(h.rows[1].items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["5000", "5001"]);
        assert_eq!(t.posts(), 2, "home + one fill request");
        assert_eq!(h.generation, 1, "a fill does not start a new generation");
    }

    /// UX-HOME (REQ-UX-001): the billboard is item 0 of the first billboard row, with synopsis
    /// and backdrop from the same home request; billboard rows are never listed.
    #[test]
    fn home_billboard_rows() {
        fn with_art(mut g: Value, ids: &[u64]) -> Value {
            for id in ids {
                let v = &mut g["videos"][id.to_string()];
                v["synopsis"] = atom(json!(format!("Synopsis {id}")));
                v["boxarts"]["_1920x1080"] = json!({"jpg": atom(json!({"url": format!("https://example.invalid/w/{id}.jpg?sig=QSECRET")}))});
            }
            g
        }
        let cases: [(&[L], &[u64], Option<u64>); 3] = [
            // No billboard row.
            (&[L("L-CW", "continueWatching", "Continue", 3), L("L-POP", "popularTitles", "Popular", 30)], &[], None),
            // One, at rank 1.
            (&[L("L-CW", "continueWatching", "Continue", 3), L("L-BB", "billboard", "B", 1), L("L-POP", "popularTitles", "Popular", 30)], &[2000], Some(2000)),
            // Three: the first one wins.
            (
                &[L("L-B1", "billboard", "B", 2), L("L-B2", "billboard", "B", 1), L("L-CW", "continueWatching", "Continue", 3), L("L-B3", "billboard", "B", 1), L("L-POP", "popularTitles", "Popular", 30)],
                &[1000, 2000, 4000],
                Some(1000),
            ),
        ];
        for (lists, art, want) in cases {
            let g = with_art(home_graph(lists), art);
            let t = fake(move |p| {
                assert!(is_home(p));
                assert_eq!(p.len(), 7, "one request: 4 paths as before, synopsis, backdrop, availability");
                assert_eq!(p[4], json!(["loco", {"from": 0, "to": 11}, 0, "reference", "synopsis"]));
                assert_eq!(p[5], json!(["loco", {"from": 0, "to": 11}, 0, "reference", "boxarts", "_1920x1080", "jpg"]));
                assert_eq!(p[6], json!(["loco", {"from": 0, "to": 11}, 0, "reference", "availability"]));
                ok(g.clone())
            });
            let h = t.cat.home(10, 2).unwrap();
            assert_eq!(t.posts(), 1, "no request beyond the home request");
            assert_eq!(h.rows.iter().map(|r| r.id.list_id.as_str()).collect::<Vec<_>>(), ["L-CW", "L-POP"], "billboard rows are not listed");
            assert!(h.rows.iter().all(|r| r.context != "billboard"));
            let Some(id) = want else {
                assert_eq!(h.billboard, None);
                continue;
            };
            let b = h.billboard.clone().expect("billboard");
            assert_eq!((b.item.id.clone(), b.item.title.clone(), b.item.kind), (id.to_string(), format!("Title {id}"), Kind::Movie));
            assert_eq!(b.synopsis, format!("Synopsis {id}"));
            let bd = b.backdrop.expect("backdrop");
            assert_eq!((bd.display_url(), bd.width, bd.height), (format!("https://example.invalid/w/{id}.jpg").as_str(), 1920, 1080));
            // Cached with the rows.
            assert_eq!(t.cat.home(2, 2).unwrap().billboard, h.billboard);
            assert_eq!(t.posts(), 1);
        }
    }

    /// A billboard row beyond the ranks of the home request has no items: no billboard, no error.
    #[test]
    fn home_billboard_beyond_request() {
        let t = fake(|p| {
            assert!(is_home(p));
            let mut g = home_graph(&[
                L("L-A", "trendingNow", "A", 5),
                L("L-C", "popularTitles", "C", 5),
                L("L-D", "newRelease", "D", 5),
                L("L-E", "genre", "E", 5),
                L("L-BB", "billboard", "B", 1),
            ]);
            g["lists"]["L-BB"] = json!({"componentSummary": atom(json!({"context": "billboard", "displayName": "B", "length": 1}))});
            ok(g)
        });
        let h = t.cat.home(2, 2).unwrap();
        assert_eq!(h.billboard, None);
        assert!(h.rows.iter().all(|r| r.context != "billboard"));
    }

    #[test]
    fn row_paging_next() {
        let t = fake(|p| {
            if is_home(p) {
                return ok(home_graph(HOME1));
            }
            let from = p[0][2]["from"].as_u64().unwrap() as usize;
            assert_eq!(p[0][2]["to"].as_u64().unwrap() as usize, from + 44);
            assert_eq!(p.last().unwrap(), &json!(["lists", "L-POP", "componentSummary"]));
            ok(row_graph("L-POP", from, if from == 0 { 45 } else { 7 }))
        });
        let h = t.cat.home(5, 2).unwrap();
        let pop = &h.rows[1];
        let p0 = t.cat.row(&pop.id, 0).unwrap();
        assert_eq!((p0.items.len(), p0.next), (45, Some(45)));
        assert_eq!(p0.items[44].id, "5044");
        let p1 = t.cat.row(&pop.id, 45).unwrap();
        assert_eq!((p1.items.len(), p1.next), (7, None));
        assert_eq!(p1.items[0].id, "5045");
        t.cat.row(&pop.id, 0).unwrap();
        assert_eq!(t.posts(), 3, "second read of page 0 comes from the cache");
    }

    // ---- Pinot home (TD-NF-HOME-PINOT, issue #350). Fixtures: tests/fixtures/pinot (fake data;
    // the structure is a guess, to be checked by qa observation O6).

    /// Falcor answer for `videos` paths: every key of the first path, with synopsis and backdrop.
    /// A `loco` request gets `home_graph(HOME1)` and is counted in `locos`.
    fn pinot_falcor(locos: Arc<AtomicUsize>) -> impl Fn(&[Value]) -> Result<(u16, String), String> + Send + Sync + 'static {
        move |p| {
            if is_home(p) {
                locos.fetch_add(1, Ordering::SeqCst);
                return ok(home_graph(HOME1));
            }
            if let Some(list) = first_list(p) {
                return ok(row_graph(&list, 0, 3));
            }
            assert_eq!(p[0][0], "videos", "{p:?}");
            let mut videos = serde_json::Map::new();
            for k in p[0][1].as_array().unwrap() {
                let id: u64 = k.as_str().unwrap().parse().unwrap();
                let mut v = video(id, "movie");
                v["synopsis"] = atom(json!(format!("Synopsis {id}")));
                v["boxarts"]["_1920x1080"] = json!({"jpg": atom(json!({"url": format!("https://example.invalid/w/{id}.jpg")}))});
                videos.insert(k.as_str().unwrap().into(), v);
            }
            ok(json!({ "videos": videos }))
        }
    }

    /// A `FetchMoreSections` answer with one carousel `id` of `n` videos from `base`.
    fn one_section(id: &str, base: u64, n: u64, more: bool) -> Result<(u16, String), String> {
        let es: Vec<Value> = (0..n).map(|i| json!({"node": {"__typename": "PinotStandardBoxshotEntityTreatment", "unifiedEntity": {"__typename": "Movie", "videoId": base + i}}})).collect();
        let node = json!({"__typename": "PinotCarouselSection", "id": id, "displayString": id, "entities": {"edges": es, "pageInfo": {"hasNextPage": more}}});
        Ok((200, json!({"data": {"page": {"sections": {"edges": [{"cursor": "C-X", "node": node}], "pageInfo": {"hasNextPage": false}}}}}).to_string()))
    }

    fn vars(b: &Value) -> (Option<String>, u64, u64) {
        let v = &b["variables"];
        (v["sectionsAfterCursor"].as_str().map(str::to_string), v["sectionCount"].as_u64().unwrap(), v["carouselPageSize"].as_u64().unwrap())
    }

    /// The Pinot fake: `/browse` is the fixture, `FetchMoreSections` from C-03 is the fixture
    /// answer, other `FetchMoreSections` go to `more`.
    fn pinot_fake(more: impl Fn(&Value) -> Result<(u16, String), String> + Send + Sync + 'static) -> (T, Arc<AtomicUsize>, Arc<Mutex<Vec<Value>>>) {
        let locos = Arc::new(AtomicUsize::new(0));
        let sent = Arc::new(Mutex::new(Vec::new()));
        let s = sent.clone();
        let t = fake_gql(
            move |b, h| {
                assert_eq!(b["operationName"], "FetchMoreSections");
                assert!(h.iter().any(|(k, v)| *k == "x-netflix.context.operation-name" && v == "FetchMoreSections"));
                s.lock().unwrap().push(b.clone());
                if b["variables"]["sectionsAfterCursor"] == "C-03" {
                    return Ok((200, crate::catalog_pinot::tests::fixture_more().to_string()));
                }
                more(b)
            },
            pinot_falcor(locos.clone()),
        );
        *t.page.lock().unwrap() = Some(crate::catalog_pinot::tests::fixture_html().to_string());
        (t, locos, sent)
    }

    fn logged(t: &T, s: &str) -> usize {
        t.logs.lock().unwrap().iter().filter(|l| l.contains(s)).count()
    }

    /// Acceptance 1 and 2: rows, order, ids and billboard from the embedded cache and one
    /// `FetchMoreSections`; one Falcor request for titles; no `loco`.
    #[test]
    fn pinot_home_rows_order_billboard() {
        let (t, locos, sent) = pinot_fake(|b| panic!("unexpected FetchMoreSections {b}"));
        let h = t.cat.home(5, 2).unwrap();
        let got: Vec<_> = h.rows.iter().map(|r| (r.rank, r.id.list_id.as_str(), r.context.as_str(), r.name.as_str(), r.length)).collect();
        assert_eq!(
            got,
            vec![
                (1, "SEC-CW", "continueWatching", "繼續觀看（假）", 2),
                (2, "SEC-TOP", "topTen", "排名（假）", 3),
                (3, "SEC-A", "", "一般排 A（假）", 30),
                (4, "SEC-LIST", "queue", "我的清單（假）", 1),
                (5, "SEC-B", "", "一般排 B（假）", 2),
            ]
        );
        let ids = |i: usize| h.rows[i].items.iter().map(|t| t.id.as_str()).collect::<Vec<_>>();
        assert_eq!(ids(0), ["90000011", "90000012"]);
        assert_eq!(ids(1), ["90000021", "90000022"], "per_row 2");
        assert_eq!(ids(2), ["90000031", "90000032"], "game skipped, id from the ref key");
        assert_eq!(ids(4), ["90000051", "90000052"]);
        assert_eq!(h.rows[0].items[1].bookmark_s, Some(1200), "bookmark from Falcor videos");
        let b = h.billboard.clone().expect("billboard");
        assert_eq!((b.item.id.as_str(), b.synopsis.as_str()), ("90000001", "Synopsis 90000001"));
        assert_eq!(b.backdrop.unwrap().display_url(), "https://example.invalid/w/90000001.jpg");
        assert_eq!(vars(&sent.lock().unwrap()[0]), (Some("C-03".into()), 8, 13), "one request for the missing rows");
        assert_eq!((t.browses.load(Ordering::SeqCst), t.posts(), locos.load(Ordering::SeqCst)), (1, 2, 0), "/browse, FetchMoreSections, videos");
        assert_eq!(logged(&t, "pinot failed"), 0);
        // My list page: the queue row.
        assert_eq!(t.cat.my_list(5, 2).unwrap().rows[0].id.list_id, "SEC-LIST");
        assert_eq!(t.posts(), 2, "cached");
    }

    // ---- DEF-BILLBOARD-UNAVAILABLE: a season billboard, a title that is not out yet.

    /// A `/browse` page whose billboard promotes `promoted`, with `cache` entries for its links,
    /// and 1 row of movie 100.
    fn bb_page(promoted: Value, cache: Value) -> String {
        let es = json!({"edges": [{"node": {"unifiedEntity": {"__typename": "Movie", "videoId": 100}}}], "pageInfo": {"hasNextPage": false}});
        let edges = json!([
            {"cursor": "B-0", "node": {"__typename": "PinotSingleItemSection", "id": "BB", "entity": {"promotedEntity": promoted}}},
            {"cursor": "R-0", "node": {"__typename": "PinotCarouselSection", "id": "ROW-0", "displayString": "r", "entities": es}}
        ]);
        let page = json!({"__typename": "PinotDefaultBrowsePage", "id": "P", "sections": {"edges": edges, "pageInfo": {"hasNextPage": false}}});
        let mut data = cache.as_object().cloned().unwrap_or_default();
        data.insert("ROOT_QUERY".into(), json!({"pinotBrowsePage({})": page}));
        format!("<script>netflix.reactContext = {};</script>", json!({"models": {"graphql": {"data": data}}}))
    }

    /// The home of `bb_page`, its Falcor paths and its logs. Falcor: 81 is a show, 83 a season,
    /// 82 is not playable (`NOT_AVAILABLE_FOR_ED`), the others are playable movies.
    fn bb_home(promoted: Value, cache: Value) -> (Home, Vec<Value>, Vec<String>) {
        let paths = Arc::new(Mutex::new(Vec::new()));
        let ps = paths.clone();
        let t = fake_gql(
            |b, _| panic!("unexpected FetchMoreSections {b}"),
            move |p| {
                ps.lock().unwrap().extend(p.iter().cloned());
                let mut videos = serde_json::Map::new();
                for k in p[0][1].as_array().unwrap() {
                    let id: u64 = k.as_str().unwrap().parse().unwrap();
                    let mut v = video(id, match id { 81 => "show", 83 => "season", _ => "movie" });
                    v["synopsis"] = atom(json!(format!("Synopsis {id}")));
                    v["availability"] = atom(json!({"isPlayable": id != 82, "unplayableCause": if id == 82 { json!("NOT_AVAILABLE_FOR_ED") } else { Value::Null }}));
                    match id {
                        82 => v["inRemindMeList"] = atom(json!(true)),
                        84 => v["inRemindMeList"] = atom(json!(false)),
                        _ => {}
                    }
                    videos.insert(k.as_str().unwrap().into(), v);
                }
                ok(json!({ "videos": videos }))
            },
        );
        *t.page.lock().unwrap() = Some(bb_page(promoted, cache));
        let h = t.cat.home(1, 1).unwrap();
        let logs = t.logs.lock().unwrap().clone();
        let paths = paths.lock().unwrap().clone();
        (h, paths, logs)
    }

    /// The ids of the Falcor `videos` paths.
    fn bb_ids(paths: &[Value]) -> Vec<String> {
        let mut ids: Vec<String> = paths.iter().flat_map(|p| p[1].as_array().unwrap().iter().map(|k| k.as_str().unwrap().to_string())).collect();
        ids.sort();
        ids.dedup();
        ids
    }

    /// A season with a link to its show (`__ref`, or an inline object, any key name): the
    /// billboard is the show, and the season id is never asked for or shown (triage 7.2).
    #[test]
    fn billboard_season_mapped_to_show() {
        let season_ref = json!({"__ref": "Season:{\"videoId\":50}"});
        let cache = json!({"Season:{\"videoId\":50}": {"__typename": "Season", "videoId": 50, "seasonSeq": 2, "parentShow({\"x\":1})": {"__ref": "Show:{\"videoId\":81}"}}, "Show:{\"videoId\":81}": {"__typename": "Show", "videoId": 81}});
        let inline = json!({"__typename": "Season", "videoId": 50, "show": {"__typename": "Show", "videoId": 81, "title": "x"}});
        for (how, promoted, cache) in [("__ref", season_ref, cache), ("inline", inline, json!({}))] {
            let (h, paths, logs) = bb_home(promoted, cache);
            let b = h.billboard.expect(how);
            assert_eq!((b.item.id.as_str(), b.item.kind, b.playable), ("81", Kind::Show, Some(true)), "{how}");
            assert_eq!(bb_ids(&paths), ["100", "81"], "{how}: the season id is not asked for");
            assert!(paths.contains(&json!(["videos", ["81"], "availability"])), "{how} {paths:?}");
            assert_eq!(logs, ["[catalog] billboard: season mapped to show"], "{how}: no id, no title");
        }
    }

    /// A season, episode or supplemental without a link to exactly 1 show: no billboard; the log
    /// has the kind and the sorted key names, no id and no title.
    #[test]
    fn billboard_season_skipped() {
        let cases = [
            (json!({"__typename": "Season", "videoId": 50, "seasonSeq": 2, "title": "Secret"}), "skipped kind=Season keys=__typename,seasonSeq,title,videoId"),
            (json!({"__typename": "Episode", "videoId": 51, "a": {"__typename": "Show", "videoId": 81}, "b": {"__typename": "Show", "videoId": 84}}), "skipped kind=Episode keys=__typename,a,b,videoId"),
            (json!({"__typename": "Supplemental", "videoId": 52, "of({\"id\":81})": {"__typename": "Movie", "videoId": 81}}), "skipped kind=Supplemental keys=__typename,of,videoId"),
        ];
        for (promoted, line) in cases {
            let (h, paths, logs) = bb_home(promoted, json!({}));
            assert_eq!(h.billboard, None, "{line}");
            assert_eq!(h.rows.len(), 1, "the rows as before");
            assert_eq!(bb_ids(&paths), ["100"], "{line}");
            assert_eq!(logs, [format!("[catalog] billboard: {line}")]);
        }
        // Falcor says season for a Pinot movie: not shown either.
        let (h, _, logs) = bb_home(json!({"__typename": "Movie", "videoId": 83}), json!({}));
        assert_eq!(h.billboard, None);
        assert_eq!(logs, ["[catalog] billboard: skipped kind=Season (falcor)"]);
    }

    /// A title that is not out yet: `playable == Some(false)`, the cause in the log only as its
    /// enum name. No extra request.
    #[test]
    fn billboard_not_playable() {
        let (h, paths, logs) = bb_home(json!({"__typename": "Movie", "videoId": 82}), json!({}));
        let b = h.billboard.expect("billboard");
        assert_eq!((b.item.id.as_str(), b.playable), ("82", Some(false)));
        assert!(paths.contains(&json!(["videos", ["82"], "availability"])));
        assert_eq!(logs, ["[catalog] billboard: not playable cause=NOT_AVAILABLE_FOR_ED"]);
        let (h, _, logs) = bb_home(json!({"__typename": "Show", "videoId": 81}), json!({}));
        assert_eq!(h.billboard.unwrap().playable, Some(true));
        assert!(logs.is_empty(), "{logs:?}");
    }

    /// UX-REMIND-BILLBOARD (REQ-UX-082): the billboard path list has `inRemindMeList` of the
    /// billboard title, in the same `videos` request; `billboard_of` reads true, false, none.
    #[test]
    fn billboard_in_remind_list() {
        let (h, paths, _) = bb_home(json!({"__typename": "Movie", "videoId": 82}), json!({}));
        assert_eq!(h.billboard.unwrap().in_remind_list, Some(true));
        assert!(paths.contains(&json!(["videos", ["82"], "inRemindMeList"])), "{paths:?}");
        assert_eq!(paths.iter().filter(|p| p[2] == json!("inRemindMeList")).count(), 1, "one path, one title");
        let (h, _, _) = bb_home(json!({"__typename": "Movie", "videoId": 84}), json!({}));
        assert_eq!(h.billboard.unwrap().in_remind_list, Some(false));
        let (h, _, _) = bb_home(json!({"__typename": "Movie", "videoId": 85}), json!({}));
        assert_eq!(h.billboard.unwrap().in_remind_list, None, "no field");
        // Same request count as before: one `videos` request for rows and billboard.
        let calls = Arc::new(Mutex::new(0usize));
        let c = calls.clone();
        let t = fake_gql(
            |b, _| panic!("unexpected FetchMoreSections {b}"),
            move |p| {
                *c.lock().unwrap() += 1;
                let mut videos = serde_json::Map::new();
                for k in p[0][1].as_array().unwrap() {
                    let id: u64 = k.as_str().unwrap().parse().unwrap();
                    let mut v = video(id, "movie");
                    v["synopsis"] = atom(json!("s"));
                    videos.insert(k.as_str().unwrap().into(), v);
                }
                ok(json!({ "videos": videos }))
            },
        );
        *t.page.lock().unwrap() = Some(bb_page(json!({"__typename": "Movie", "videoId": 85}), json!({})));
        assert!(t.cat.home(1, 1).unwrap().billboard.is_some());
        assert_eq!(*calls.lock().unwrap(), 1);
    }

    /// `availability`: an atom with a boolean `isPlayable` only.
    #[test]
    fn availability_parse() {
        let a = |v: Value| availability(&json!({ "availability": v }));
        assert_eq!(
            a(json!({"$type": "atom", "value": {"isPlayable": false, "unplayableCause": "NOT_AVAILABLE_FOR_ED"}})),
            Some(Availability { playable: false, cause: Some("NOT_AVAILABLE_FOR_ED".into()) })
        );
        assert_eq!(a(json!({"$type": "atom", "value": {"isPlayable": true, "unplayableCause": null}})), Some(Availability { playable: true, cause: None }));
        assert_eq!(availability(&json!({})), None, "no key");
        assert_eq!(a(json!({"$type": "sentinel"})), None);
        assert_eq!(a(json!({"$type": "error", "value": {"message": "x"}})), None);
        assert_eq!(a(json!({"$type": "atom", "value": {"isPlayable": "false"}})), None, "not a boolean");
        assert_eq!(a(json!({"$type": "atom"})), None);
        assert_eq!(a(json!({"isPlayable": false})), None, "not an atom");
        assert_eq!((cause_name(None), cause_name(Some("NOT_AVAILABLE_FOR_ED")), cause_name(Some("Secret text"))), ("none", "NOT_AVAILABLE_FOR_ED", "?"));
    }

    /// Request counts of a home (PR text): rows within the embedded sections need no
    /// `FetchMoreSections`; the page of the shared `Site` needs no `/browse` read.
    #[test]
    fn pinot_home_request_counts() {
        let (t, _, sent) = pinot_fake(|b| panic!("unexpected FetchMoreSections {b}"));
        let ctx = msl::react_context(crate::catalog_pinot::tests::fixture_html()).unwrap().unwrap();
        t.shared.write().unwrap().pinot = Some(crate::catalog_pinot::from_context(&ctx, *t.now.lock().unwrap()));
        assert_eq!(t.cat.home(3, 2).unwrap().rows.len(), 3);
        assert_eq!((t.browses.load(Ordering::SeqCst), t.posts()), (0, 1), "first home: videos only");
        assert!(t.shared.read().unwrap().pinot.is_none(), "taken");
        t.advance(TTL_HOME + Duration::from_secs(1));
        t.cat.home(3, 2).unwrap();
        assert_eq!((t.browses.load(Ordering::SeqCst), t.posts()), (1, 2), "after the TTL: /browse again, videos");
        assert!(sent.lock().unwrap().is_empty());
    }

    /// An old page in the shared `Site` is not used.
    #[test]
    fn pinot_home_old_site_page() {
        let (t, _, _) = pinot_fake(|b| panic!("unexpected FetchMoreSections {b}"));
        let ctx = msl::react_context(crate::catalog_pinot::tests::fixture_html()).unwrap().unwrap();
        t.shared.write().unwrap().pinot = Some(crate::catalog_pinot::from_context(&ctx, *t.now.lock().unwrap()));
        t.advance(TTL_HOME + Duration::from_secs(1));
        t.cat.home(3, 2).unwrap();
        assert_eq!(t.browses.load(Ordering::SeqCst), 1);
    }

    /// DEF-NF-PINOT-NOCACHE: a Pinot error of the start `Site` does not stop the first home. It
    /// reads `/browse` once more (one log line with the kind): that page gives the Pinot home, or,
    /// when it fails too, `loco`. One `/browse` read per home at most; the error is not kept.
    #[test]
    fn pinot_start_error_reads_browse_again() {
        use crate::catalog_pinot::tests::{fixture_gate, fixture_html};
        let start = "[catalog] pinot start page: profile gate; reading /browse again";
        // Second read gives the home of a selected profile: Pinot.
        let (t, locos, _) = pinot_fake(|b| panic!("unexpected FetchMoreSections {b}"));
        t.shared.write().unwrap().pinot = Some(crate::catalog_pinot::from_html(fixture_gate(), *t.now.lock().unwrap()));
        assert_eq!(t.cat.home(3, 2).unwrap().rows[0].id.list_id, "SEC-CW");
        assert_eq!((t.browses.load(Ordering::SeqCst), t.posts(), locos.load(Ordering::SeqCst)), (1, 1, 0), "one /browse, videos, no loco");
        assert_eq!(*t.logs.lock().unwrap(), vec![start.to_string()]);
        assert!(t.shared.read().unwrap().pinot.is_none(), "taken");
        // Second read is the gate again: loco, with both kinds in the log.
        let (t, locos, _) = pinot_fake(|b| panic!("unexpected FetchMoreSections {b}"));
        t.shared.write().unwrap().pinot = Some(crate::catalog_pinot::from_html(fixture_gate(), *t.now.lock().unwrap()));
        *t.page.lock().unwrap() = Some(fixture_gate().to_string());
        assert_eq!(t.cat.home(3, 2).unwrap().rows[0].id.list_id, "L-CW");
        assert_eq!((t.browses.load(Ordering::SeqCst), locos.load(Ordering::SeqCst)), (1, 1), "one /browse, one loco");
        let gate_diag = "[catalog] pinot cache: ROOT_QUERY none, pinotBrowsePage none, script -";
        assert_eq!(
            *t.logs.lock().unwrap(),
            vec![start.to_string(), gate_diag.to_string(), "[catalog] pinot failed: profile gate; using loco".to_string()]
        );
        // The next home (after the TTL) reads `/browse` once again, without the start error.
        *t.page.lock().unwrap() = Some(fixture_html().to_string());
        t.advance(TTL_HOME + Duration::from_secs(1));
        assert_eq!(t.cat.home(3, 2).unwrap().rows[0].id.list_id, "SEC-CW");
        assert_eq!((t.browses.load(Ordering::SeqCst), locos.load(Ordering::SeqCst)), (2, 1));
        assert_eq!(t.logs.lock().unwrap().len(), 3, "no new log line");
        // Other kinds: each read logs its own kind.
        let (t, _, _) = pinot_fake(|b| panic!("unexpected FetchMoreSections {b}"));
        t.shared.write().unwrap().pinot = Some(Err(crate::catalog_pinot::PinotError::NoGraphql));
        *t.page.lock().unwrap() = Some(r#"<script>netflix.reactContext = {"models":{"graphql":{}}};</script>"#.into());
        t.cat.home(3, 2).unwrap();
        assert_eq!(
            *t.logs.lock().unwrap(),
            vec![
                "[catalog] pinot start page: no graphql; reading /browse again".to_string(),
                "[catalog] pinot cache: ROOT_QUERY none, pinotBrowsePage none, script -".to_string(),
                "[catalog] pinot failed: graphql data not object; using loco".to_string()
            ]
        );
        // DEF-NF-PINOT-GATE (issue #362, step 2, acceptance 1): the cache in the
        // `models.graphql = JSON.parse(...)` assignment gives the Pinot home, with one line on
        // where the cache was read, from the start page and from a second `/browse` read.
        let split = crate::catalog_pinot::tests::fixture_split();
        let read = "[catalog] pinot cache: read from models.graphql assignment".to_string();
        let (t, locos, _) = pinot_fake(|b| panic!("unexpected FetchMoreSections {b}"));
        t.shared.write().unwrap().pinot = Some(crate::catalog_pinot::from_html(split, *t.now.lock().unwrap()));
        assert_eq!(t.cat.home(3, 2).unwrap().rows[0].id.list_id, "SEC-CW");
        assert_eq!((t.browses.load(Ordering::SeqCst), locos.load(Ordering::SeqCst)), (0, 0));
        assert_eq!(*t.logs.lock().unwrap(), vec![read.clone()]);
        let (t, locos, _) = pinot_fake(|b| panic!("unexpected FetchMoreSections {b}"));
        t.shared.write().unwrap().pinot = Some(crate::catalog_pinot::from_html(fixture_gate(), *t.now.lock().unwrap()));
        *t.page.lock().unwrap() = Some(split.to_string());
        assert_eq!(t.cat.home(3, 2).unwrap().rows[0].id.list_id, "SEC-CW");
        assert_eq!((t.browses.load(Ordering::SeqCst), locos.load(Ordering::SeqCst)), (1, 0));
        assert_eq!(*t.logs.lock().unwrap(), vec![start.to_string(), read]);
        // Another form of that assignment (acceptance 2): `cache outside reactContext` and the
        // structure line, in the order of the reads, then `loco`.
        let (t, locos, _) = pinot_fake(|b| panic!("unexpected FetchMoreSections {b}"));
        let other = split.replace("JSON.parse(\"", "JSON.parse(x+\"");
        t.shared.write().unwrap().pinot = Some(crate::catalog_pinot::from_html(&other, *t.now.lock().unwrap()));
        *t.page.lock().unwrap() = Some(other);
        assert_eq!(t.cat.home(3, 2).unwrap().rows[0].id.list_id, "L-CW");
        assert_eq!((t.browses.load(Ordering::SeqCst), locos.load(Ordering::SeqCst)), (1, 1));
        assert_eq!(
            *t.logs.lock().unwrap(),
            vec![
                "[catalog] pinot start page: cache outside reactContext; reading /browse again".to_string(),
                "[catalog] pinot cache: ROOT_QUERY outside, pinotBrowsePage outside, script netflix.reactContext.models.graphql".to_string(),
                "[catalog] pinot failed: cache outside reactContext; using loco".to_string()
            ]
        );
    }

    /// Acceptance 2: no cache, a field mismatch, a `FetchMoreSections` error: `loco` once, one log line.
    #[test]
    fn pinot_failures_use_loco() {
        let no_root = r#"<script>netflix.reactContext = {"models":{"graphql":{"data":{"ROOT_QUERY":{}}}}};</script>"#;
        let mismatch = crate::catalog_pinot::tests::fixture_html().replace("\"entities(", "\"items(");
        let cases: Vec<(Option<String>, (u16, &str), &str)> = vec![
            (None, (200, ""), "[catalog] pinot failed: no reactContext; using loco"),
            (Some("<html>login</html>".into()), (200, ""), "[catalog] pinot failed: no reactContext; using loco"),
            (Some(r#"<script>netflix.reactContext = {"models":{}};</script>"#.into()), (200, ""), "[catalog] pinot failed: no graphql; using loco"),
            (Some(r#"<script>netflix.reactContext = {"models":{"graphql":{}}};</script>"#.into()), (200, ""), "[catalog] pinot failed: graphql data not object; using loco"),
            (Some(crate::catalog_pinot::tests::fixture_gate().into()), (200, ""), "[catalog] pinot failed: profile gate; using loco"),
            (Some(no_root.into()), (200, ""), "[catalog] pinot failed: field pinotBrowsePage; using loco"),
            (Some(mismatch), (200, ""), "[catalog] pinot failed: field entities; using loco"),
            (Some(crate::catalog_pinot::tests::fixture_html().into()), (500, ""), "[catalog] pinot failed: http 500; using loco"),
            (Some(crate::catalog_pinot::tests::fixture_html().into()), (200, r#"{"errors":[{"message":"BODY-SECRET"}]}"#), "[catalog] pinot failed: graphql error; using loco"),
            (Some(crate::catalog_pinot::tests::fixture_html().into()), (200, r#"{"data":{}}"#), "[catalog] pinot failed: field data.page; using loco"),
        ];
        for (page, answer, line) in cases {
            let locos = Arc::new(AtomicUsize::new(0));
            let answer = (answer.0, answer.1.to_string());
            let t = fake_gql(move |_, _| Ok(answer.clone()), pinot_falcor(locos.clone()));
            *t.page.lock().unwrap() = page;
            let h = t.cat.home(5, 2).unwrap();
            assert_eq!(h.rows[0].id.list_id, "L-CW", "{line}");
            assert_eq!(locos.load(Ordering::SeqCst), 1, "{line}");
            // A page without a readable cache logs its structure first (DEF-NF-PINOT-GATE); an
            // answer with `errors` logs theirs first (lead decision 122), without the message.
            let logs = t.logs.lock().unwrap().clone();
            assert_eq!(logs.last().map(String::as_str), Some(line));
            assert!(logs[..logs.len() - 1].iter().all(|l| l.starts_with("[catalog] pinot cache: ") || l == "[catalog] pinot errors: n=1 kinds=- paths=-"), "{logs:?}");
            assert!(logs.len() <= 2, "{logs:?}");
            // Rows of a loco home page with Falcor `lists`.
            assert_eq!(t.cat.row(&h.rows[0].id, 0).unwrap().items.len(), 3, "{line}");
        }
    }

    /// Acceptance 3: a row page past the known ids asks the section again with the cursor of the
    /// section before; ids already known need no Pinot request; another section: `StaleRow`.
    #[test]
    fn pinot_row_paging_cursor() {
        let (t, _, sent) = pinot_fake(|b| {
            let (after, count, carousel) = vars(b);
            assert_eq!((after.as_deref(), count), (Some("C-02"), 1), "cursor of SEC-TOP, one section");
            assert_eq!(carousel, 45);
            one_section("SEC-A", 70000, 50, false)
        });
        let h = t.cat.home(5, 2).unwrap();
        let a = h.rows.iter().find(|r| r.id.list_id == "SEC-A").unwrap().clone();
        let p0 = t.cat.row(&a.id, 0).unwrap();
        assert_eq!((p0.items.len(), p0.next, p0.items[0].id.as_str()), (45, Some(45), "70000"));
        let n = sent.lock().unwrap().len();
        let p1 = t.cat.row(&a.id, 45).unwrap();
        assert_eq!((p1.items.len(), p1.next, p1.items[0].id.as_str()), (5, None, "70045"));
        assert_eq!(sent.lock().unwrap().len(), n, "ids known: no Pinot request");
        // A row without more entities: no Pinot request.
        let cw = h.rows[0].clone();
        let p = t.cat.row(&cw.id, 0).unwrap();
        assert_eq!((p.items.len(), p.next), (2, None));
        assert_eq!(sent.lock().unwrap().len(), n);

        // The section is gone: StaleRow, the home cache dropped, the next home is a new generation.
        let (t, _, _) = pinot_fake(|_| one_section("SEC-OTHER", 1, 3, false));
        let h = t.cat.home(5, 2).unwrap();
        let a = h.rows.iter().find(|r| r.id.list_id == "SEC-A").unwrap().clone();
        assert_eq!(t.cat.row(&a.id, 0), Err(CatalogError::StaleRow));
        assert_eq!(t.cat.home(5, 2).unwrap().generation, h.generation + 1);
        // A row of an older home: StaleRow without a request.
        let posts = t.posts();
        assert_eq!(t.cat.row(&a.id, 0), Err(CatalogError::StaleRow));
        assert_eq!(t.posts(), posts);
        // A FetchMoreSections error of a row page is an API error with the kind only.
        let (t, _, _) = pinot_fake(|_| Ok((500, String::new())));
        let h = t.cat.home(5, 2).unwrap();
        let a = h.rows.iter().find(|r| r.id.list_id == "SEC-A").unwrap().clone();
        assert_eq!(t.cat.row(&a.id, 0), Err(CatalogError::Api("row: pinot http 500".into())));
    }

    /// After playback the continueWatching row is asked again with its cursor (fresh order).
    #[test]
    fn pinot_continue_watching_after_play() {
        let (t, _, sent) = pinot_fake(|b| {
            assert_eq!(vars(b), (Some("C-00".into()), 1, 13));
            let mut a: Value = serde_json::from_str(&one_section("SEC-CW", 60000, 3, false).unwrap().1).unwrap();
            a["data"]["page"]["sections"]["edges"][0]["node"]["entities"]["edges"][0]["node"]["__typename"] = json!("PinotContinueWatchingEntityTreatment");
            Ok((200, a.to_string()))
        });
        t.cat.home(5, 2).unwrap();
        let n = sent.lock().unwrap().len();
        t.cat.invalidate_after_play(90000011);
        let h = t.cat.home(5, 2).unwrap();
        assert_eq!(sent.lock().unwrap().len(), n + 1);
        assert_eq!(h.rows[0].items.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["60000", "60001"]);
        assert_eq!(t.cat.continue_watching().unwrap().unwrap().items.len(), 3);
    }

    // ---- REQ-UX-089: page events

    /// The fixture page with an exit-player event on SEC-CW, a timeout event 1 hour from now and
    /// the page version `v7`.
    fn events_page() -> String {
        let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64 + 3_600_000;
        let ls = json!([
            {"__typename": "PinotExitPlayerEventListener", "actions": [{"__typename": "PinotPageUpdateAction", "actionId": "ACT-1"}]},
            {"__typename": "PinotTimeoutEventListener", "timestamp": at, "actions": [{"__typename": "PinotPageRefreshAction"}]}
        ]);
        let html = crate::catalog_pinot::tests::fixture_html();
        let html = html.replacen("\"version\": 1, \"eventListeners\": []", &format!("\"version\": 1, \"eventListeners\": {ls}"), 1);
        html.replacen("\"id\": \"PAGE-FAKE-1\", \"sections(", "\"id\": \"PAGE-FAKE-1\", \"version\": \"v7\", \"sections(", 1)
    }

    /// `UpdatePage` answers by call: `answers[i]` for the i-th one; the bodies sent.
    fn update_fake(answers: Vec<Result<(u16, String), String>>) -> (T, Arc<Mutex<Vec<Value>>>) {
        let bodies = Arc::new(Mutex::new(Vec::<Value>::new()));
        let (b2, answers) = (bodies.clone(), Mutex::new(answers.into_iter()));
        let t = fake_gql(
            move |b, _| match b["operationName"].as_str() {
                Some("UpdatePage") => {
                    b2.lock().unwrap().push(b.clone());
                    answers.lock().unwrap().next().expect("an answer")
                }
                _ => Ok((200, crate::catalog_pinot::tests::fixture_more().to_string())),
            },
            pinot_falcor(Arc::new(AtomicUsize::new(0))),
        );
        *t.page.lock().unwrap() = Some(events_page());
        (t, bodies)
    }

    fn update_answer(typename: &str, sections: Option<(&str, &[u64])>) -> Result<(u16, String), String> {
        let mut node = json!({"__typename": typename});
        if let Some((id, ids)) = sections {
            let es: Vec<Value> = ids.iter().map(|i| json!({"node": {"__typename": "PinotContinueWatchingEntityTreatment", "unifiedEntity": {"__typename": "Movie", "videoId": i}}})).collect();
            let sec = json!({"__typename": "PinotCarouselSection", "id": id, "displayString": id, "entities": {"edges": es, "pageInfo": {"hasNextPage": false}}});
            node["modifiedPage"] = json!({"version": "v8", "sections": {"edges": [{"cursor": "C-01", "node": sec}], "pageInfo": {"hasNextPage": false}}});
        }
        Ok((200, json!({"data": {"updatePinotPage": node}}).to_string()))
    }

    #[test]
    fn page_events_of_the_home() {
        let (t, _) = update_fake(vec![]);
        assert_eq!(t.cat.page_events(), PageEvents::default(), "no home yet");
        t.cat.home(5, 2).unwrap();
        let e = t.cat.page_events();
        assert!(e.exit_player);
        let d = e.timeout_in.expect("a timeout").as_secs();
        assert!((3590..=3600).contains(&d), "{d}");
        // The page without events: none.
        let t = pinot_fake(|b| panic!("unexpected {b}")).0;
        t.cat.home(5, 2).unwrap();
        assert_eq!(t.cat.page_events(), PageEvents::default());
    }

    /// The request of `UpdatePage` has the page id, the version and the action id of the home
    /// data; no `modifiedPage` leaves the home as it was; no log line comes from the catalog.
    #[test]
    fn update_page_unchanged() {
        let (t, bodies) = update_fake(vec![update_answer("PinotUnchangedPageResponse", None)]);
        let before = t.cat.home(5, 2).unwrap();
        let r = t.cat.update_page(PageEvent::ExitPlayer, 5, 2).unwrap();
        assert!(matches!(r, PageUpdate::Unchanged), "{r:?}");
        let b = bodies.lock().unwrap()[0].clone();
        assert_eq!(b["operationName"], "UpdatePage");
        assert_eq!(b["variables"]["input"], json!({"pageId": "PAGE-FAKE-1", "pageVersion": "v7", "actionData": [{"actionId": "ACT-1"}]}));
        assert_eq!(t.cat.home(5, 2).unwrap(), before);
        assert_eq!(logged(&t, "page"), 0);
    }

    /// A `modifiedPage` replaces the row with the same section id, in the cache too; the other
    /// rows stay; the version of the next request is the new one; the cached details go.
    #[test]
    fn update_page_modified_replaces_rows() {
        let (t, bodies) = update_fake(vec![update_answer("PinotModifiedPageResponse", Some(("SEC-CW", &[90000012, 90000011]))), update_answer("PinotUnchangedPageResponse", None)]);
        let before = t.cat.home(5, 2).unwrap();
        let PageUpdate::Modified(h) = t.cat.update_page(PageEvent::ExitPlayer, 5, 2).unwrap() else { panic!("modified") };
        assert_eq!((h.generation, h.rows.len()), (before.generation, 1));
        assert_eq!((h.rows[0].id.list_id.as_str(), h.rows[0].rank), ("SEC-CW", before.rows[0].rank));
        assert_eq!(h.rows[0].items.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["90000012", "90000011"]);
        let now = t.cat.home(5, 2).unwrap();
        assert_eq!(now.rows[0].items.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["90000012", "90000011"]);
        assert_eq!(now.rows[1..], before.rows[1..], "the other rows stay");
        assert_eq!(now.generation, before.generation);
        t.cat.update_page(PageEvent::ExitPlayer, 5, 2).unwrap();
        assert_eq!(bodies.lock().unwrap()[1]["variables"]["input"]["pageVersion"], "v8");
        // A section the home does not have changes nothing.
        let (t, _) = update_fake(vec![update_answer("PinotModifiedPageResponse", Some(("SEC-NEW", &[1])))]);
        t.cat.home(5, 2).unwrap();
        assert!(matches!(t.cat.update_page(PageEvent::ExitPlayer, 5, 2).unwrap(), PageUpdate::Unchanged));
    }

    /// Each failure is one error with its kind, sent once, with no log line; the home stays.
    /// The kind has no value of the answer (`BODY-SECRET` is in the message and the path).
    #[test]
    fn update_page_error_kinds() {
        let gql = |e: &str| json!({"errors": [{"message": "BODY-SECRET", "path": ["BODY-SECRET"], "extensions": e_ext(e)}]}).to_string();
        fn e_ext(e: &str) -> Value {
            if e.is_empty() { json!({}) } else { json!({"errorType": e, "classification": "Other"}) }
        }
        type Case = (Result<(u16, String), String>, &'static str);
        let cases: Vec<Case> = vec![
            (Err("down".to_string()), "network"),
            (Ok((500, "BODY-SECRET".to_string())), "http:500"),
            (Ok((200, "BODY-SECRET".to_string())), "parse:json"),
            (Ok((200, json!({"data": {"other": 1}}).to_string())), "parse:data.updatePinotPage"),
            (Ok((200, gql("BAD_REQUEST"))), "graphql:BAD_REQUEST"),
            (Ok((200, gql(""))), "graphql:-"),
        ];
        for (answer, kind) in cases {
            let (t, bodies) = update_fake(vec![answer]);
            let before = t.cat.home(5, 2).unwrap();
            let e = t.cat.update_page(PageEvent::ExitPlayer, 5, 2).unwrap_err();
            assert_eq!(e, CatalogError::PageUpdate(kind.into()));
            assert!(!e.to_string().contains("BODY-SECRET"));
            assert_eq!(bodies.lock().unwrap().len(), 1, "no retry");
            assert_eq!(t.cat.home(5, 2).unwrap(), before);
            assert_eq!(logged(&t, "page"), 0);
            assert_eq!(logged(&t, "BODY-SECRET"), 0);
        }
    }

    /// A `modifiedPage` whose videos cannot be read: kind `videos`.
    #[test]
    fn update_page_error_videos() {
        let down = Arc::new(AtomicBool::new(false));
        let d2 = down.clone();
        let falcor = pinot_falcor(Arc::new(AtomicUsize::new(0)));
        let answers = Mutex::new(vec![update_answer("PinotModifiedPageResponse", Some(("SEC-CW", &[90000012])))].into_iter());
        let t = fake_gql(
            move |b, _| match b["operationName"].as_str() {
                Some("UpdatePage") => answers.lock().unwrap().next().expect("an answer"),
                _ => Ok((200, crate::catalog_pinot::tests::fixture_more().to_string())),
            },
            move |p| if d2.load(Ordering::SeqCst) { Err("down".into()) } else { falcor(p) },
        );
        *t.page.lock().unwrap() = Some(events_page());
        let before = t.cat.home(5, 2).unwrap();
        down.store(true, Ordering::SeqCst);
        let e = t.cat.update_page(PageEvent::ExitPlayer, 5, 2).unwrap_err();
        assert_eq!(e, CatalogError::PageUpdate("videos".into()));
        down.store(false, Ordering::SeqCst);
        assert_eq!(t.cat.home(5, 2).unwrap(), before);
    }

    /// A failed read of the page keeps the old home: its rows and its row requests still work.
    #[test]
    fn update_page_reload_failure_keeps_home() {
        let down = Arc::new(AtomicBool::new(false));
        let (d1, d2) = (down.clone(), down.clone());
        let falcor = pinot_falcor(Arc::new(AtomicUsize::new(0)));
        let t = fake_gql(
            move |b, _| if d1.load(Ordering::SeqCst) { Err("down".into()) } else { let _ = b; Ok((200, crate::catalog_pinot::tests::fixture_more().to_string())) },
            move |p| if d2.load(Ordering::SeqCst) { Err("down".into()) } else { falcor(p) },
        );
        *t.page.lock().unwrap() = Some(events_page());
        let before = t.cat.home(5, 2).unwrap();
        down.store(true, Ordering::SeqCst);
        *t.page.lock().unwrap() = Some("<html>no data</html>".to_string());
        assert!(t.cat.update_page(PageEvent::Timeout, 5, 2).is_err());
        down.store(false, Ordering::SeqCst);
        assert_eq!(t.cat.home(5, 2).unwrap(), before, "the home is the old one, same generation");
        assert!(t.cat.page_events().exit_player);
        assert!(t.cat.row_op(&before.rows[2], 2, 5, 2).is_ok(), "the old rows are not stale");
    }

    /// The timeout, and an answer that says the page is not found: `/browse` is read again, a
    /// new generation.
    #[test]
    fn update_page_reload() {
        let (t, _) = update_fake(vec![update_answer("PinotPageNotFoundResponse", None)]);
        let before = t.cat.home(5, 2).unwrap();
        assert_eq!(t.browses.load(Ordering::SeqCst), 1);
        let PageUpdate::Reloaded(h) = t.cat.update_page(PageEvent::Timeout, 5, 2).unwrap() else { panic!("reloaded") };
        assert_eq!((t.browses.load(Ordering::SeqCst), h.generation), (2, before.generation + 1));
        assert_eq!(h.rows.len(), before.rows.len());
        let PageUpdate::Reloaded(h2) = t.cat.update_page(PageEvent::ExitPlayer, 5, 2).unwrap() else { panic!("reloaded") };
        assert_eq!((t.browses.load(Ordering::SeqCst), h2.generation), (3, h.generation + 1));
    }

    /// A `/browse` page whose embedded sections are a billboard and `rows` carousels of 1 video,
    /// with `hasNextPage` and `endCursor` E-0.
    fn small_page(rows: u64) -> String {
        let mut edges = vec![json!({"cursor": "B-0", "node": {"__typename": "PinotSingleItemSection", "id": "BB", "entity": {"promotedEntity": {"__typename": "Show", "videoId": 1}}}})];
        for i in 0..rows {
            let es = json!({"edges": [{"node": {"unifiedEntity": {"__typename": "Movie", "videoId": 100 + i}}}], "pageInfo": {"hasNextPage": false}});
            edges.push(json!({"cursor": format!("R-{i}"), "node": {"__typename": "PinotCarouselSection", "id": format!("ROW-{i}"), "displayString": "r", "entities": es}}));
        }
        let page = json!({"__typename": "PinotDefaultBrowsePage", "id": "P", "sections": {"edges": edges, "pageInfo": {"hasNextPage": true, "endCursor": "E-0"}}});
        let ctx = json!({"models": {"graphql": {"data": {"ROOT_QUERY": {"pinotBrowsePage({})": page}}}}});
        format!("<script>netflix.reactContext = {ctx};</script>")
    }

    /// A `FetchMoreSections` answer: one carousel without videos, `hasNextPage`, `endCursor` `end`.
    fn empty_more(end: &str) -> Result<(u16, String), String> {
        let node = json!({"__typename": "PinotCarouselSection", "id": format!("EMPTY-{end}"), "entities": {"edges": []}});
        Ok((200, json!({"data": {"page": {"sections": {"edges": [{"cursor": end, "node": node}], "pageInfo": {"hasNextPage": true, "endCursor": end}}}}}).to_string()))
    }

    /// The service always says `hasNextPage` (new cursors, rows without videos): at most
    /// `FETCH_MORE_MAX` requests. No row at all: `loco`, reason `fetch-more limit`; some rows:
    /// those rows.
    #[test]
    fn pinot_fetch_more_limit() {
        for embedded in [0, 2] {
            let calls = Arc::new(AtomicUsize::new(0));
            let c = calls.clone();
            let locos = Arc::new(AtomicUsize::new(0));
            let t = fake_gql(
                move |b, _| {
                    let n = c.fetch_add(1, Ordering::SeqCst) + 1;
                    assert_eq!(vars(b).0, Some(format!("E-{}", n - 1)), "the cursor of the answer before");
                    empty_more(&format!("E-{n}"))
                },
                pinot_falcor(locos.clone()),
            );
            *t.page.lock().unwrap() = Some(small_page(embedded));
            let h = t.cat.home(20, 2).unwrap();
            assert_eq!(calls.load(Ordering::SeqCst), FETCH_MORE_MAX, "embedded {embedded}");
            if embedded == 0 {
                assert_eq!(locos.load(Ordering::SeqCst), 1);
                assert_eq!(*t.logs.lock().unwrap(), vec!["[catalog] pinot failed: fetch-more limit; using loco".to_string()]);
                assert_eq!(h.rows[0].id.list_id, "L-CW");
            } else {
                assert_eq!(locos.load(Ordering::SeqCst), 0);
                assert_eq!(h.rows.iter().map(|r| r.id.list_id.as_str()).collect::<Vec<_>>(), ["ROW-0", "ROW-1"]);
                assert!(t.logs.lock().unwrap().is_empty());
            }
        }
    }

    /// `FetchMoreSections` gives the same `endCursor` again: one request, then stop. No row:
    /// `loco`, reason `cursor stuck`; some rows: those rows.
    #[test]
    fn pinot_fetch_more_cursor_stuck() {
        for embedded in [0, 1] {
            let calls = Arc::new(AtomicUsize::new(0));
            let c = calls.clone();
            let locos = Arc::new(AtomicUsize::new(0));
            let t = fake_gql(
                move |b, _| {
                    c.fetch_add(1, Ordering::SeqCst);
                    assert_eq!(vars(b).0.as_deref(), Some("E-0"));
                    empty_more("E-0")
                },
                pinot_falcor(locos.clone()),
            );
            *t.page.lock().unwrap() = Some(small_page(embedded));
            let h = t.cat.home(20, 2).unwrap();
            assert_eq!(calls.load(Ordering::SeqCst), 1, "embedded {embedded}");
            if embedded == 0 {
                assert_eq!(locos.load(Ordering::SeqCst), 1);
                assert_eq!(*t.logs.lock().unwrap(), vec!["[catalog] pinot failed: cursor stuck; using loco".to_string()]);
            } else {
                assert_eq!(locos.load(Ordering::SeqCst), 0);
                assert_eq!(h.rows.iter().map(|r| r.id.list_id.as_str()).collect::<Vec<_>>(), ["ROW-0"]);
            }
        }
    }

    /// The first `FetchMoreSections` of a home sends a cursor of the cache, never `null`
    /// (acceptance 1, lead decision 122): `pageInfo.endCursor`, else the cursor of the last
    /// section. The counts are the web UI ones (`sectionCount` 8, `carouselPageSize` 13).
    #[test]
    fn pinot_first_fetch_more_cursor() {
        for (end_cursor, embedded, want) in [(true, 1, "E-0"), (false, 0, "B-0"), (false, 2, "R-1")] {
            let sent = Arc::new(Mutex::new(Vec::new()));
            let s = sent.clone();
            let t = fake_gql(
                move |b, _| {
                    s.lock().unwrap().push(vars(b));
                    one_section("MORE", 500, 1, false)
                },
                pinot_falcor(Arc::new(AtomicUsize::new(0))),
            );
            let mut page = small_page(embedded);
            if !end_cursor {
                page = page.replace(r#""endCursor":"E-0","#, "").replace(r#","endCursor":"E-0""#, "");
                assert!(!page.contains("E-0"));
            }
            *t.page.lock().unwrap() = Some(page);
            t.cat.home(20, 30).unwrap();
            let sent = sent.lock().unwrap();
            assert_eq!(sent[0], (Some(want.to_string()), 8, 13), "endCursor {end_cursor}, embedded {embedded}");
        }
    }

    /// The first section is a row with more videos: its cursor would be `null`, so it is not
    /// asked again; its page ends with the known ids (lead decision 122).
    #[test]
    fn pinot_first_section_not_asked_again() {
        let t = fake_gql(|b, _| panic!("unexpected FetchMoreSections {b}"), pinot_falcor(Arc::new(AtomicUsize::new(0))));
        let es = json!({"edges": [{"node": {"unifiedEntity": {"__typename": "Movie", "videoId": 100}}}], "pageInfo": {"hasNextPage": true}});
        let edges = json!([{"cursor": "R-0", "node": {"__typename": "PinotCarouselSection", "id": "ROW-0", "displayString": "r", "entities": es}}]);
        let page = json!({"__typename": "PinotDefaultBrowsePage", "id": "P", "sections": {"edges": edges, "pageInfo": {"hasNextPage": false}}});
        let ctx = json!({"models": {"graphql": {"data": {"ROOT_QUERY": {"pinotBrowsePage({})": page}}}}});
        *t.page.lock().unwrap() = Some(format!("<script>netflix.reactContext = {ctx};</script>"));
        let h = t.cat.home(1, 2).unwrap();
        let p = t.cat.row(&h.rows[0].id, 0).unwrap();
        assert_eq!((p.items.len(), p.next), (1, None));
    }

    /// A `FetchMoreSections` answer with `errors`: one line with their structure, then the
    /// `loco` fallback. No `message` text or value in the log (acceptance 2).
    #[test]
    fn pinot_errors_logged() {
        let t = fake_gql(
            |_, _| {
                let e = json!({"message": "Variable '$imageParamsForAppIcon' has an invalid value: SECRET-VALUE-1", "path": ["page"], "extensions": {"classification": "ValidationError"}});
                Ok((200, json!({"errors": [e], "data": null}).to_string()))
            },
            pinot_falcor(Arc::new(AtomicUsize::new(0))),
        );
        *t.page.lock().unwrap() = Some(small_page(0));
        t.cat.home(20, 2).unwrap();
        assert_eq!(
            *t.logs.lock().unwrap(),
            vec![
                "[catalog] pinot errors: n=1 kinds=ValidationError paths=page vars=imageParamsForAppIcon".to_string(),
                "[catalog] pinot failed: graphql error; using loco".to_string(),
            ]
        );
    }

    /// The section asked again has fewer videos than `from` but still says `more`: an empty page
    /// with `next` None, and no Falcor request for it.
    #[test]
    fn pinot_row_empty_slice_ends() {
        let (t, _, sent) = pinot_fake(|b| {
            assert_eq!(vars(b), (Some("C-02".into()), 1, 90));
            one_section("SEC-A", 70000, 10, true)
        });
        let h = t.cat.home(5, 2).unwrap();
        let a = h.rows.iter().find(|r| r.id.list_id == "SEC-A").unwrap().clone();
        let posts = t.posts();
        assert_eq!(t.cat.row(&a.id, 45).unwrap(), Page { items: Vec::new(), next: None });
        assert_eq!(sent.lock().unwrap().len(), 2, "the home's FetchMoreSections and this one");
        assert_eq!(t.posts(), posts + 1, "FetchMoreSections only");
    }

    #[test]
    fn details_movie_and_episode() {
        let t = fake(|p| {
            let id = p[0][1][0].as_u64().unwrap();
            assert!(!p[0][2].as_array().unwrap().contains(&json!("promoVideo")), "no promoVideo in Falcor: DetailModal gives the trailer id (lead decision 138)");
            assert_eq!(p[1], json!(["videos", [id], "boxarts", "_1920x1080", "jpg"]));
            let kind = if id == 11111111 { "movie" } else { "episode" };
            ok(json!({"videos": {id.to_string(): {
                "title": atom(json!("範例電影")),
                "summary": atom(json!({"id": id, "type": kind})),
                "synopsis": atom(json!("簡介")),
                "releaseYear": atom(json!(2021)),
                "maturity": atom(json!({"rating": {"value": "16+"}})),
                "runtime": atom(json!(5400)),
                "bookmarkPosition": atom(json!(-1)),
                "creditsOffset": atom(json!(5200)),
                "requestId": atom(json!("req-1")),
                "trackIds": atom(json!({"trackId_jaw": 14170286, "trackId_jawEpisode": 14170289})),
                // DEF-TRAILER-NOID: a stray Falcor promoVideo is ignored (the trailer id comes from DetailModal).
                "promoVideo": atom(json!({"id": 81000001, "computeId": "c-1"})),
                "boxarts": {"_1920x1080": {"jpg": atom(json!({"url": "https://example.invalid/big.jpg?x=1"}))}}
            }}}))
        });
        let d = t.cat.details(11111111).unwrap();
        assert_eq!(
            d,
            Details {
                id: "11111111".into(),
                kind: Kind::Movie,
                title: "範例電影".into(),
                synopsis: "簡介".into(),
                year: Some(2021),
                maturity: Some("16+".into()),
                runtime_s: Some(5400),
                season_count: None,
                episode_count: None,
                bookmark_s: None,
                credits_offset_s: Some(5200),
                intro_s: None,
                recap_s: None,
                request_id: Some("req-1".into()),
                track_id: Some(14170286),
                backdrop: Some(Image { url: "https://example.invalid/big.jpg?x=1".into(), width: 1920, height: 1080 }),
                current_episode: None,
                extra: Box::default(),
            }
        );
        let e = t.cat.details(22222301).unwrap();
        assert_eq!(e.track_id, Some(14170289), "episode track id");
        // Unknown id: no data.
        let t2 = fake(|_| ok(json!({"videos": {}})));
        assert_eq!(t2.cat.details(1), Err(CatalogError::Api("no data for video 1".into())));
    }

    /// UX-DETAIL-FILL-NF (lead decision 136, AC 1, 2): the details request asks for
    /// `numSeasonsLabel` and `delivery` in the same paths (1 request, 3 paths); the reasons,
    /// quality, kind text and year land in `Details`; the log line has key names only.
    #[test]
    fn details_extra_netflix() {
        let t = fake(|p| {
            assert_eq!(p.len(), 4, "same 4 paths (availability, UX-REMIND)");
            let fields: Vec<&str> = p[0][2].as_array().unwrap().iter().filter_map(Value::as_str).collect();
            assert!(fields.contains(&"numSeasonsLabel") && fields.contains(&"delivery"), "{fields:?}");
            assert_eq!(p[2], json!(["videos", [81205851], "current", "summary"]));
            ok(json!({"videos": {"81205851": {
                "title": atom(json!("範例影集")),
                "summary": atom(json!({"id": 81205851, "type": "show"})),
                "releaseYear": atom(json!(2023)),
                "maturity": atom(json!({"rating": {"value": "16+", "specificRatingReason": "VALUE-SPECIFIC",
                    "reasons": [{"id": 1, "text": "成癮物質"}, {"id": 2, "text": "暴力"}]}})),
                "delivery": atom(json!({"hasHD": true, "hasUltraHD": false, "quality": "HD"})),
                "numSeasonsLabel": atom(json!("迷你影集")),
            }}}))
        });
        let d = t.cat.details(81205851).unwrap();
        assert_eq!((d.year, d.maturity.as_deref()), (Some(2023), Some("16+")));
        assert_eq!(
            *d.extra,
            DetailsExtra {
                kind_text: Some("迷你影集".into()),
                quality: Some("高畫質".into()),
                maturity_reason: Some("成癮物質、暴力".into()),
                ..Default::default()
            }
        );
        assert_eq!(t.posts(), 1, "one request, no new kind");
        let logs = t.logs.lock().unwrap().clone();
        let line = "[catalog] details extra keys maturity=rating,rating.reasons,rating.specificRatingReason,rating.value delivery=hasHD,hasUltraHD,quality label=yes";
        assert!(logs.iter().any(|l| l == line), "{logs:?}");
        let text = logs.join("\n");
        for v in ["16+", "成癮物質", "暴力", "VALUE-SPECIFIC", "迷你影集", "true", "2023"] {
            assert!(!text.contains(v), "value {v} in log: {text}");
        }
    }

    /// Lead decision 136 item 2: `specificRatingReason` when there are no reasons; a missing
    /// `maturity`, `delivery` or `numSeasonsLabel` gives None (no panic, no error line).
    #[test]
    fn details_extra_fallback_and_missing() {
        let node = json!({
            "maturity": atom(json!({"rating": {"value": "13+", "specificRatingReason": "輕微暴力", "reasons": []}})),
            "delivery": atom(json!({"hasHD": false, "quality": "SD"})),
        });
        let f = title_facts(&node);
        assert_eq!((f.maturity_reason.as_deref(), f.quality, f.kind_text), (Some("輕微暴力"), None, None));
        assert_eq!(title_facts(&json!({"delivery": atom(json!({"hasUltraHD": true}))})).quality.as_deref(), Some("高畫質"));
        assert_eq!(title_facts(&json!({"delivery": atom(json!({"quality": "UHD"}))})).quality.as_deref(), Some("高畫質"));
        // Unexpected shapes: no panic, None.
        for odd in [json!({}), json!({"maturity": atom(json!("x")), "delivery": atom(json!(3)), "numSeasonsLabel": atom(json!(2))}),
            json!({"maturity": atom(json!({"rating": {"reasons": [1, null, {"text": ""}]}}))}), json!(null), json!([1])]
        {
            let f = title_facts(&odd);
            assert_eq!((f.maturity_reason, f.quality, f.kind_text, f.year), (None, None, None, None), "{odd}");
        }
        let t = fake(|_| ok(json!({"videos": {"5": {"title": atom(json!("t")), "summary": atom(json!({"id": 5, "type": "movie"}))}}})));
        let d = t.cat.details(5).unwrap();
        assert_eq!((*d.extra, d.maturity, d.year), (DetailsExtra::default(), None, None));
        assert_eq!(t.logs.lock().unwrap().clone(), ["[catalog] details extra keys maturity=- delivery=- label=no"]);
    }

    /// Lead decision 136 item 4: a GraphQL entity (`contentAdvisory`, `playbackBadges`,
    /// `latestYear`, `numSeasonsLabel`, `docs/qa/NF-OBS-1219.md` items 36, 37) gives the same facts.
    #[test]
    fn title_facts_graphql_entity() {
        let entity = json!({
            "__typename": "Show",
            "latestYear": 2023,
            "contentAdvisory": {"__typename": "ContentAdvisory", "certificationValue": "16+",
                "reasons": [{"__typename": "R", "iconId": 1, "level": 2, "text": "成癮物質"}, {"text": "暴力"}],
                "i18nReasonsText": "x", "maturityDescription": "y"},
            "playbackBadges": ["AUDIO_DESCRIPTION", "HD", "FIVE_POINT_ONE"],
            "numSeasonsLabel": "迷你影集",
        });
        let want = TitleFacts {
            year: Some(2023),
            maturity: Some("16+".into()),
            maturity_reason: Some("成癮物質、暴力".into()),
            quality: Some("高畫質".into()),
            kind_text: Some("迷你影集".into()),
            runtime_s: None,
        };
        assert_eq!(title_facts(&entity), want);
        let falcor = json!({
            "releaseYear": atom(json!(2023)),
            "maturity": atom(json!({"rating": {"value": "16+", "reasons": [{"text": "成癮物質"}, {"text": "暴力"}]}})),
            "delivery": atom(json!({"hasHD": true})),
            "numSeasonsLabel": atom(json!("迷你影集")),
        });
        assert_eq!(title_facts(&falcor), want, "Falcor node, same values");
        let sd = json!({"playbackBadges": ["AUDIO_DESCRIPTION"], "contentAdvisory": {"certificationValue": "7+", "reasons": []}});
        assert_eq!(title_facts(&sd), TitleFacts { maturity: Some("7+".into()), ..Default::default() });
        // DEF-SIMILAR-IDS: the length of a GraphQL movie is `displayRuntimeSec`, not `runtimeSec`.
        assert_eq!(title_facts(&json!({"displayRuntimeSec": 7620, "runtimeSec": 1})).runtime_s, Some(7620));
        assert_eq!(title_facts(&json!({"runtimeSec": 7620})).runtime_s, None);
        assert_eq!(title_facts(&json!({"displayRuntimeSec": 0})).runtime_s, None);
        assert_eq!(title_facts(&json!({"runtime": atom(json!(5400))})).runtime_s, Some(5400), "Falcor runtime");
    }

    /// DEF-NEXT-START-POS (REQ-UX-036): one request `["videos",<id>,"postplay"]`; only the next
    /// id, its seamless start and the seamless end of this episode are kept.
    #[test]
    fn postplay_parse() {
        const FIXTURE: &str = include_str!("../tests/fixtures/postplay/episode.json");
        let t = fake(|p| {
            assert_eq!(p, [json!(["videos", 81697779, "postplay"])]);
            Ok((200, FIXTURE.to_string()))
        });
        assert_eq!(t.cat.postplay(81697779), Some(PostPlay { next_id: "81697780".into(), next_start_ms: 5922, end_ms: Some(3_653_900) }));
        assert_eq!(t.posts(), 1);
        assert_eq!(service::Source::postplay(&t.cat, "81697779").map(|p| p.next_start_ms), Some(5922));
        assert!(t.logs.lock().unwrap().iter().any(|l| l == "[catalog] postplay id=81697779: next=81697780 seamless_ms=5922"));
    }

    /// DEF-NEXT-START-POS Redo (triage 8.4, AC 1): `postplay` is one Falcor call. The URL has
    /// `method=call`, `withSize=true`, `materialize=true` (the fake checks it ends with
    /// `CALL_QUERY`); the body is `callPath`, the 3 constant `param`s in order, then `authURL`,
    /// JSON without spaces. The log has no body, `authURL` or `param` value.
    #[test]
    fn postplay_call_request() {
        for q in ["method=call", "withSize=true", "materialize=true", "webp=true", "hasVideoMerchInBob=true", "hasVideoMerchInJaw=true"] {
            assert!(CALL_QUERY.split('&').any(|kv| kv == q), "{q}");
        }
        assert!(!QUERY.contains("method=") && QUERY.contains("withSize=false&materialize=false"), "get query unchanged");
        let t = fake(|_| ok(json!({"videos": {}})));
        assert_eq!(t.cat.postplay(81697782), None);
        let want = format!(
            "callPath={}&param={}&param={}&param={}&authURL={}",
            form_encode(r#"["videos",81697782,"postplay"]"#),
            form_encode(r#""webp""#),
            form_encode("false"),
            form_encode("false"),
            form_encode(AUTH)
        );
        assert_eq!(t.bodies.lock().unwrap().clone(), [want]);
        assert_eq!(
            form_decode(&t.bodies.lock().unwrap()[0]),
            format!(r#"callPath=["videos",81697782,"postplay"]&param="webp"&param=false&param=false&authURL={AUTH}"#)
        );
        // A get request after it still uses `path=` and `QUERY` (checked by the fake).
        assert!(t.cat.details(1).is_err());
        assert!(t.bodies.lock().unwrap()[1].starts_with("path="));
        let text = t.logs.lock().unwrap().join("\n");
        assert!(!text.contains(AUTH) && !text.contains("webp") && !text.contains("callPath"), "{text}");
    }

    /// Triage 8.4 AC 1: HTTP 401/404 of the call re-reads `/browse` once and sends the call once
    /// more, the same handling as a get; a connection error is retried 3 times.
    #[test]
    fn postplay_call_refresh_and_retry() {
        const FIXTURE: &str = include_str!("../tests/fixtures/postplay/episode.json");
        for code in [401, 404] {
            let n = Arc::new(AtomicUsize::new(0));
            let t = fake(move |p| {
                assert_eq!(p, [json!(["videos", 81697779, "postplay"])]);
                match n.fetch_add(1, Ordering::SeqCst) {
                    0 => Ok((code, String::new())),
                    _ => Ok((200, FIXTURE.to_string())),
                }
            });
            assert_eq!(t.cat.postplay(81697779).map(|p| p.next_start_ms), Some(5922));
            assert_eq!((t.posts(), t.sites.load(Ordering::SeqCst)), (2, 1));
            assert_eq!(msl::read_site(&t.shared).build_identifier, "v2", "shared Site replaced");
            assert!(t.logs.lock().unwrap().contains(&format!("[catalog] postplay: HTTP {code}, reading /browse again")));
            assert!(t.bodies.lock().unwrap().iter().all(|b| b.starts_with("callPath=")));
        }
        // 401 twice: one refresh, then None.
        let t = fake(|_| Ok((401, String::new())));
        assert_eq!(t.cat.postplay(5), None);
        assert_eq!((t.posts(), t.sites.load(Ordering::SeqCst)), (2, 1));
        assert!(t.logs.lock().unwrap().contains(&"[catalog] postplay: none (request failed: catalog: API error: postplay: HTTP 401)".to_string()));
        // Connection errors: 1 attempt + 3 retries.
        let t = fake(|_| Err("refused".into()));
        assert_eq!(t.cat.postplay(5), None);
        assert_eq!(t.posts(), 4);
    }

    /// REQ-UX-036: a bare object (no list) reads the same; `items[0].videoId` when the action has
    /// none; a missing seamless end is None.
    #[test]
    fn postplay_shapes() {
        let g = |pp: Value| json!({"videos": {"5": {"postplay": atom(pp)}}});
        let one = json!({"items": [{"videoId": "6", "actions": [{"seamlessStartMillis": 5922}]}]});
        assert_eq!(parse_postplay(&g(one.clone()), 5), Ok(PostPlay { next_id: "6".into(), next_start_ms: 5922, end_ms: None }));
        assert_eq!(parse_postplay(&g(json!([one])), 5).map(|p| p.next_id), Ok("6".into()));
        let both = json!([{"items": [{"videoId": 6, "actions": [{"videoId": 7, "seamlessStartMillis": 0.0}]}]}]);
        assert_eq!(parse_postplay(&g(both), 5), Ok(PostPlay { next_id: "7".into(), next_start_ms: 0, end_ms: None }));
    }

    /// REQ-UX-036 (2): a missing field, another format or a failed request is None with one log
    /// line `postplay: none (<reason>)`, never a panic.
    #[test]
    fn postplay_missing_fields() {
        let g = |pp: Value| json!({"videos": {"5": {"postplay": atom(pp)}}});
        let act = json!({"videoId": 6, "seamlessStartMillis": 5922});
        for (graph, why) in [
            (json!({"videos": {}}), "no postplay"),
            (json!({"videos": {"5": {"postplay": {"$type": "sentinel"}}}}), "no postplay"),
            (g(json!([])), "empty postplay"),
            (g(json!([{}])), "no items[0]"),
            (g(json!({"items": []})), "no items[0]"),
            (g(json!({"items": [{"videoId": 6}]})), "no items[0].actions[0]"),
            (g(json!({"items": [{"actions": [{"seamlessStartMillis": 5922}]}]})), "no next videoId"),
            (g(json!({"items": [{"actions": [{"videoId": 6}]}]})), "no seamlessStartMillis"),
            (g(json!({"items": [{"actions": [{"videoId": 6, "seamlessStartMillis": -1}]}]})), "no seamlessStartMillis"),
            (g(json!({"items": [{"actions": [{"videoId": 6, "seamlessStartMillis": "x"}]}]})), "no seamlessStartMillis"),
            (g(json!({"items": "x", "currentEpisodeSeamlessData": 1})), "no items[0]"),
            (g(json!(7)), "no items[0]"),
        ] {
            assert_eq!(parse_postplay(&graph, 5), Err(why), "{graph}");
        }
        assert!(parse_postplay(&g(json!({"items": [{"actions": [act]}], "currentEpisodeSeamlessData": "x"})), 5).is_ok());
        let t = fake(|_| ok(json!({"videos": {}})));
        assert_eq!(t.cat.postplay(5), None);
        let t2 = fake(|_| Err("refused".into()));
        assert_eq!(t2.cat.postplay(5), None);
        let t3 = fake(|_| Ok((500, String::new())));
        assert_eq!(t3.cat.postplay(5), None);
        let logs: Vec<String> = [&t, &t2, &t3].iter().flat_map(|t| t.logs.lock().unwrap().clone()).filter(|l| l.contains("postplay: none")).collect();
        assert_eq!(
            logs,
            [
                "[catalog] postplay: none (no postplay)",
                "[catalog] postplay: none (request failed: catalog: network error (3 retries failed))",
                "[catalog] postplay: none (request failed: catalog: API error: postplay: HTTP 500)",
            ]
        );
    }

    /// UX-DETAILS (REQ-UX-011): the details request also asks for the show's `current` episode
    /// (one request, 3 paths). A movie, or a show without it: None.
    #[test]
    fn details_current_episode() {
        let t = fake(|p| {
            assert_eq!(p.len(), 4, "details, backdrop, current, availability (UX-REMIND)");
            let id = p[0][1][0].as_u64().unwrap();
            assert_eq!(p[2], json!(["videos", [id], "current", "summary"]));
            let mut v = json!({"title": atom(json!("影集")), "summary": atom(json!({"id": id, "type": if id == 1 { "movie" } else { "show" }}))});
            let mut g = json!({});
            if id == 33333300 {
                v["current"] = rf(json!(["videos", "33333402"]));
                g["33333402"] = json!({"summary": atom(json!({"id": 33333402, "type": "episode", "season": 2, "episode": 2}))});
            } else if id == 33333310 {
                // Ref only, no summary: the id of the ref, no season.
                v["current"] = rf(json!(["videos", "33333411"]));
                g["33333411"] = json!({"title": atom(json!("x"))});
            } else if id == 1 {
                v["current"] = rf(json!(["videos", "1"]));
            }
            g[id.to_string()] = v;
            ok(json!({"videos": g}))
        });
        assert_eq!(t.cat.details(33333300).unwrap().current_episode, Some(EpisodeRef { id: "33333402".into(), season: Some(2) }));
        assert_eq!(t.cat.details(33333310).unwrap().current_episode, Some(EpisodeRef { id: "33333411".into(), season: None }));
        assert_eq!(t.cat.details(33333320).unwrap().current_episode, None, "no current");
        assert_eq!(t.cat.details(1).unwrap().current_episode, None, "a movie");
    }

    /// UX-CARD (lead decision 112): one request for all the shows, `current` read as `details`
    /// reads it, with the episode's title, season, number, runtime and bookmark.
    #[test]
    fn current_batch() {
        let t = fake(|p| {
            assert_eq!(p, [json!(["videos", [33333300, 33333310, 33333320], "current", ITEM_FIELDS])]);
            ok(json!({"videos": {
                "33333300": {"current": rf(json!(["videos", "33333402"]))},
                "33333402": {
                    "title": atom(json!("集名")),
                    "summary": atom(json!({"id": 33333402, "type": "episode", "season": 2, "episode": 4})),
                    "runtime": atom(json!(3540)),
                    "bookmarkPosition": atom(json!(1140)),
                },
                // Ref only: the id of the ref, the rest empty.
                "33333310": {"current": rf(json!(["videos", "33333411"]))},
                "33333411": {"bookmarkPosition": atom(json!(-1))},
                // No current.
                "33333320": {"title": atom(json!("x"))},
            }}))
        });
        let got = t.cat.current(&[33333300, 33333310, 33333320]).unwrap();
        assert_eq!(
            got,
            [
                (33333300, CurrentEp { id: "33333402".into(), season: Some(2), number: Some(4), title: "集名".into(), runtime_s: Some(3540), bookmark_s: Some(1140) }),
                (33333310, CurrentEp { id: "33333411".into(), season: None, number: None, title: String::new(), runtime_s: None, bookmark_s: None }),
            ]
        );
        assert_eq!(t.posts(), 1);
        // The `Source` call: string ids; a non-Netflix id is left out.
        let s = service::Source::current(&t.cat, &["33333300".into(), "x".into(), "33333310".into(), "33333320".into()]).unwrap();
        assert_eq!(s.iter().map(|(id, c)| (id.as_str(), c.id.as_str())).collect::<Vec<_>>(), [("33333300", "33333402"), ("33333310", "33333411")]);
    }

    /// UX-CARD: no id, no request; missing or odd fields never panic; a failed request is an
    /// error (the card shows no progress).
    #[test]
    fn current_missing_fields() {
        let t = fake(|_| panic!("no request for no id"));
        assert_eq!(t.cat.current(&[]), Ok(Vec::new()));
        for g in [
            json!({}),
            json!({"videos": {}}),
            json!({"videos": {"5": 7}}),
            json!({"videos": {"5": {"current": "x"}}}),
            json!({"videos": {"5": {"current": rf(json!(["videos", "6"]))}}}),
            json!({"videos": {"5": {"current": {"$type": "atom"}}}}),
        ] {
            assert_eq!(parse_current(&g, 5).map(|c| c.id), None, "{g}");
        }
        let odd = json!({"videos": {"5": {"current": rf(json!(["videos", "6"]))}, "6": {"summary": atom(json!({"id": "6", "season": "x", "episode": -1})), "runtime": atom(json!("z")), "title": atom(json!(3))}}});
        assert_eq!(parse_current(&odd, 5), Some(CurrentEp { id: "6".into(), season: None, number: None, title: String::new(), runtime_s: None, bookmark_s: None }));
        let t2 = fake(|_| Ok((500, String::new())));
        assert!(t2.cat.current(&[5]).is_err());
    }

    /// The answer of `PreviewModalEpisodeSelector` for the tests (NF-OBS-LINKS E2).
    fn seasons_answer() -> String {
        json!({"data": {"videos": [{"seasons": {"edges": [
            {"node": {"videoId": 22222221, "title": "第 1 季", "episodes": {"totalCount": 8}}},
            {"node": {"videoId": 22222222, "title": "特別篇", "episodes": {"totalCount": 10}}},
            {"node": {"title": "no id"}}
        ], "pageInfo": {"hasNextPage": false}}}]}})
        .to_string()
    }

    /// The answer of `PreviewModalEpisodeSelectorSeasonEpisodes`: episode 1 can be played with a
    /// bookmark, 2 is not out (text), 3 is not out (object text), 4 is not out (no text).
    fn episodes_answer(has_next: bool) -> String {
        let ep = |id: u64, n: u32, avail: bool, msg: Value| {
            json!({"node": {"__typename": "Episode", "videoId": id, "number": n, "title": format!("Ep {n}"), "runtimeSec": 3000, "displayRuntimeSec": if avail { 3000 } else { 0 },
                "artwork": {"url": "https://example.invalid/s.jpg", "width": 640, "height": 360},
                "contextualSynopsis": {"text": format!("簡介 {n}")},
                "bookmark": if n == 1 { json!({"position": 600}) } else { Value::Null },
                "isAvailable": avail, "isPlayable": avail, "availabilityDateMessaging": msg}})
        };
        json!({"data": {"videos": [{"number": 1, "episodes": {"edges": [
            ep(22222301, 1, true, Value::Null),
            ep(22222302, 2, false, json!("於12月31日上線")),
            ep(22222303, 3, false, json!({"text": "於1月7日上線", "other": 1})),
            ep(22222304, 4, false, Value::Null),
        ], "pageInfo": {"hasNextPage": has_next, "endCursor": "x"}}}]}})
        .to_string()
    }

    /// REQ-UX-071, lead decision 163 item 1: the season list and the episode list are 2 GraphQL
    /// requests with the persisted queries and `variables` keys of the web UI (NF-OBS-LINKS E1),
    /// no Falcor request, one request per season (cache), and the availability of each episode.
    #[test]
    fn seasons_and_episodes_graphql() {
        let t = fake_gql(
            |b, h| {
                let mut bk: Vec<&str> = b.as_object().unwrap().keys().map(String::as_str).collect();
                bk.sort_unstable();
                assert_eq!(bk, ["extensions", "operationName", "variables"]);
                let mut keys: Vec<&str> = b["variables"].as_object().unwrap().keys().map(String::as_str).collect();
                keys.sort_unstable();
                assert!(h.iter().any(|(k, v)| *k == "x-netflix.context.operation-name" && v == b["operationName"].as_str().unwrap()));
                match b["operationName"].as_str().unwrap() {
                    "PreviewModalEpisodeSelector" => {
                        assert_eq!(b["extensions"]["persistedQuery"], json!({"id": "dbc3b274-d4f9-4811-aaf1-d082d3b936f2", "version": 102}));
                        assert_eq!(keys, ["seasonCount", "showId"]);
                        assert_eq!(b["variables"]["showId"], json!(22222220));
                        assert!(b["variables"]["seasonCount"].is_u64());
                        Ok((200, seasons_answer()))
                    }
                    "PreviewModalEpisodeSelectorSeasonEpisodes" => {
                        assert_eq!(b["extensions"]["persistedQuery"], json!({"id": "e2e58ffc-c4f1-47be-b7ab-2a9ae631d235", "version": 102}));
                        assert_eq!(keys, ["artworkContext", "count", "enableEntityCapabilityStates", "includeEntitlementLock", "opaqueImageFormat", "provideCanonicalEntityView", "seasonId"]);
                        assert_eq!(b["variables"]["seasonId"], json!(22222221));
                        assert_eq!((&b["variables"]["count"], &b["variables"]["artworkContext"]), (&json!(30), &json!({})));
                        assert_eq!((&b["variables"]["enableEntityCapabilityStates"], &b["variables"]["provideCanonicalEntityView"], &b["variables"]["includeEntitlementLock"]), (&json!(false), &json!(true), &json!(true)));
                        Ok((200, episodes_answer(false)))
                    }
                    op => panic!("unexpected operation {op}"),
                }
            },
            |p| panic!("no Falcor request: {p:?}"),
        );
        let s = t.cat.seasons(22222220).unwrap();
        assert_eq!(
            s,
            vec![
                Season { id: "22222221".into(), number: 1, short_name: "第 1 季".into(), episode_count: 8 },
                Season { id: "22222222".into(), number: 2, short_name: "特別篇".into(), episode_count: 10 },
            ]
        );
        let e = t.cat.episodes(22222221, 0).unwrap();
        assert_eq!(e.next, None);
        assert_eq!(
            e.items[0],
            Episode {
                id: "22222301".into(),
                season: 1,
                number: 1,
                title: "Ep 1".into(),
                runtime_s: Some(3000),
                bookmark_s: Some(600),
                credits_offset_s: None,
                intro_s: None,
                recap_s: None,
                still: Some(Image { url: "https://example.invalid/s.jpg".into(), width: 640, height: 360 }),
                synopsis: Some("簡介 1".into()),
                unreleased: false,
                avail_text: None,
            }
        );
        let got: Vec<(bool, Option<String>, Option<String>)> = e.items.iter().map(|x| (x.unreleased, x.avail_text.clone(), x.unreleased_label())).collect();
        assert_eq!(
            got,
            [
                (false, None, None),
                (true, Some("於12月31日上線".into()), Some("於12月31日上線".into())),
                (true, Some("於1月7日上線".into()), Some("於1月7日上線".into())),
                (true, None, Some("即將上線".into())),
            ]
        );
        assert_eq!(t.posts(), 2, "one request for the seasons, one for the season");
        // The cache: the same season and show again send nothing.
        t.cat.seasons(22222220).unwrap();
        t.cat.episodes(22222221, 0).unwrap();
        assert_eq!(t.posts(), 2);
        assert!(!t.logs.lock().unwrap().iter().any(|l| l.contains("fallback")));
    }

    /// REQ-UX-071: `seasonCount` is the season count of the cached details of the show.
    #[test]
    fn seasons_body_keys() {
        let b: Value = serde_json::from_str(&seasons_body(81000001, 8)).unwrap();
        assert_eq!(b["variables"], json!({"showId": 81000001u64, "seasonCount": 8}));
        let b: Value = serde_json::from_str(&episodes_body(81000002)).unwrap();
        assert_eq!(b["variables"]["seasonId"], json!(81000002u64));
    }

    /// REQ-UX-071 (8): `hasNextPage` true: the season is read with the Falcor paths (from 0, and
    /// the next pages), one log line `fallback=falcor`, the list shows as before.
    #[test]
    fn episodes_fall_back_to_falcor() {
        let t = fake_gql(
            |b, _| {
                assert_eq!(b["operationName"], "PreviewModalEpisodeSelectorSeasonEpisodes");
                Ok((200, episodes_answer(true)))
            },
            |p| {
                assert_eq!(p[0], json!(["seasons", 22222221, "episodes", {"from": 0, "to": 44}, EPISODE_FIELDS]));
                assert_eq!(p[1], json!(["seasons", 22222221, "episodes", {"from": 0, "to": 44}, "interestingMoment", "_665x375", "jpg"]));
                ok(json!({
                    "seasons": {"22222221": {"episodes": {"0": rf(json!(["videos", "22222301"])), "1": rf(json!(["videos", "22222302"]))}}},
                    "videos": {
                        "22222301": {"title": atom(json!("Pilot")), "summary": atom(json!({"id": 22222301, "type": "episode", "season": 1, "episode": 1})),
                                     "runtime": atom(json!(3000)), "bookmarkPosition": atom(json!(600)), "creditsOffset": atom(json!(2880)), "synopsis": atom(json!("第 1 集簡介")),
                                     "interestingMoment": {"_665x375": {"jpg": atom(json!({"url": "https://example.invalid/s.jpg"}))}}},
                        "22222302": {"title": atom(json!("Two")), "summary": atom(json!({"id": 22222302, "type": "episode", "season": 1, "episode": 2})),
                                     "runtime": atom(json!(3100)), "bookmarkPosition": atom(json!(-1))}}
                }))
            },
        );
        let e = t.cat.episodes(22222221, 0).unwrap();
        assert_eq!(e.next, None);
        assert_eq!(
            e.items[0],
            Episode {
                id: "22222301".into(),
                season: 1,
                number: 1,
                title: "Pilot".into(),
                runtime_s: Some(3000),
                bookmark_s: Some(600),
                credits_offset_s: Some(2880),
                intro_s: None,
                recap_s: None,
                still: Some(Image { url: "https://example.invalid/s.jpg".into(), width: 665, height: 375 }),
                synopsis: Some("第 1 集簡介".into()),
                unreleased: false,
                avail_text: None,
            }
        );
        assert_eq!(e.items[1].synopsis, None, "no synopsis: None");
        assert_eq!((e.items[1].number, e.items[1].bookmark_s, e.items[1].credits_offset_s, e.items[1].still.clone()), (2, None, None, None));
        assert_eq!(t.logs.lock().unwrap().iter().filter(|l| l.contains("episodes season=22222221 fallback=falcor")).count(), 1);
        assert_eq!(t.posts(), 2);
        t.cat.episodes(22222221, 0).unwrap();
        assert_eq!(t.posts(), 2, "cached");
    }

    /// Lead decision 166: `availabilityDateMessaging` as an object with `__typename` first: the text
    /// of `text`, not the type name; without a known key, the first string of a key not starting
    /// with `__`.
    #[test]
    fn availability_text_skips_meta_keys() {
        let o = |s: &str| availability_text(Some(&serde_json::from_str::<Value>(s).unwrap()));
        assert_eq!(o(r#"{"__typename":"DateMessaging","text":"於1月7日上線"}"#).as_deref(), Some("於1月7日上線"));
        assert_eq!(o(r#"{"__typename":"DateMessaging","other":"於2月1日上線"}"#).as_deref(), Some("於2月1日上線"));
        assert_eq!(o(r#"{"__typename":"DateMessaging"}"#), None);
        assert_eq!(o(r#""於3月3日上線""#).as_deref(), Some("於3月3日上線"));
    }

    /// Lead decision 166: the credits position of an episode is read with the Falcor `details` of its
    /// id, once: the second read is from the cache (no request).
    #[test]
    fn episode_credits_read_once() {
        let t = fake(|p| {
            let id = p[0][1][0].as_u64().unwrap();
            ok(json!({"videos": {id.to_string(): {"title": atom(json!("x")), "summary": atom(json!({"id": id, "type": "episode"})), "creditsOffset": atom(json!(2880)), "runtime": atom(json!(3000))}}}))
        });
        assert_eq!(t.cat.details(22222301).unwrap().credits_offset_s, Some(2880));
        let posts = t.posts();
        assert_eq!(t.cat.details(22222301).unwrap().credits_offset_s, Some(2880));
        assert_eq!(t.posts(), posts, "cached by id");
    }

    /// REQ-UX-071: an answer with an error, no node, or no state: errors for the first two; no
    /// `isAvailable` and `isPlayable` is a playable episode.
    #[test]
    fn episodes_parse_edges() {
        assert!(parse_season_episodes("not json").is_err());
        assert!(parse_season_episodes(r#"{"errors":[{"message":"x"}],"data":null}"#).is_err());
        assert!(parse_season_episodes(r#"{"data":{"videos":[]}}"#).is_err());
        assert!(parse_seasons(r#"{"data":{"videos":[{}]}}"#).is_err());
        let (items, next) = parse_season_episodes(r#"{"data":{"videos":[{"episodes":{"edges":[{"node":{"videoId":5,"number":1,"title":"t"}},{"node":{"videoId":6,"isAvailable":true,"isPlayable":false}}]}}]}}"#).unwrap();
        assert!(!next);
        assert_eq!(items.iter().map(|e| e.unreleased).collect::<Vec<_>>(), [false, true]);
    }

    /// UX-DETAIL-SIMILAR (issue #414 AC 1): the `VideoDetailsModalSimilars` request (operation,
    /// persisted query, the 6 variables keys, `ids`, `isKids`), headers of the web UI GraphQL
    /// requests, one request per call (no cache, no Falcor request), and the cards in answer order.
    #[test]
    fn similars_request_and_cards() {
        let t = fake_gql(
            |b, h| {
                assert_eq!(b["operationName"], "VideoDetailsModalSimilars");
                assert_eq!(b["extensions"]["persistedQuery"], json!({"id": "a10fe1f8-67dd-433d-b9c5-71bcc06df2a1", "version": 102}));
                let mut keys: Vec<&str> = b["variables"].as_object().unwrap().keys().map(String::as_str).collect();
                keys.sort_unstable();
                assert_eq!(keys, ["artworkContext", "enableEntityCapabilityStates", "ids", "isKids", "opaqueImageFormat", "provideCanonicalEntityView"]);
                assert_eq!(b["variables"]["ids"], json!(["7001", "7002"]), "the DetailModal similar ids, strings, in order");
                // DEF-SIMILAR-IDS: the web UI value; the format stays JPG (lead, option B).
                assert_eq!((&b["variables"]["enableEntityCapabilityStates"], &b["variables"]["opaqueImageFormat"]), (&json!(false), &json!("JPG")));
                let mut bk: Vec<&str> = b.as_object().unwrap().keys().map(String::as_str).collect();
                bk.sort_unstable();
                assert_eq!(bk, ["extensions", "operationName", "variables"]);
                assert!(h.iter().any(|(k, v)| *k == "x-netflix.context.operation-name" && v == "VideoDetailsModalSimilars"));
                assert!(h.iter().any(|(k, v)| *k == "x-netflix.request.originating.url" && v == msl::BROWSE_URL));
                assert!(h.iter().any(|(k, v)| *k == "Cookie" && v.contains(COOKIE_VAL)));
                let kids = b["variables"]["isKids"].as_bool().unwrap();
                Ok((200, similars_answer(kids).to_string()))
            },
            |p| panic!("no Falcor request: {p:?}"),
        );
        let ids = ["7001".to_string(), "7002".to_string()];
        let got = t.cat.similars(&ids).unwrap();
        assert_eq!(t.posts(), 1);
        let got_ids: Vec<(&str, Kind)> = got.iter().map(|s| (s.item.id.as_str(), s.item.kind)).collect();
        assert_eq!(got_ids, [("7001", Kind::Show), ("7002", Kind::Movie), ("7003", Kind::Movie)], "answer order, other kinds skipped");
        let show = &got[0];
        assert_eq!(show.item.title, "Show 7001");
        assert_eq!(show.facts, TitleFacts { year: Some(2024), maturity: Some("16+".into()), maturity_reason: Some("暴力、語言".into()), quality: Some("高畫質".into()), kind_text: Some("迷你影集".into()), runtime_s: None });
        assert_eq!(show.synopsis.as_deref(), Some("Synopsis 7001"));
        assert_eq!(show.item.poster.as_ref().map(|i| (i.url.as_str(), i.width, i.height)), Some(("https://example.invalid/a/7001.jpg", 665, 375)));
        let movie = &got[1];
        assert_eq!((movie.item.runtime_s, movie.facts.quality.clone(), movie.facts.kind_text.clone()), (Some(7620), None, None));
        assert_eq!(movie.synopsis.as_deref(), Some("Plain 7002"));
        // Missing keys: None, no error.
        let bare = &got[2];
        assert_eq!((bare.item.title.as_str(), bare.item.poster.clone(), bare.item.runtime_s, bare.synopsis.clone()), ("", None, None, None));
        assert_eq!(bare.facts, TitleFacts::default());
        // The diagnostic line: key names and count only.
        let lines: Vec<String> = t.logs.lock().unwrap().iter().filter(|l| l.contains("similars")).cloned().collect();
        assert_eq!(lines, ["[catalog] similars n=3 keys=__typename,boxartHighRes,contentAdvisory,contextualSynopsis,latestYear,numSeasonsLabel,playbackBadges,title,videoId"]);
        // No cache: one request per details page.
        t.cat.similars(&ids).unwrap();
        assert_eq!(t.posts(), 2);
        // A kids profile (from the last profile list): `isKids` true.
        t.cat.lock().kids_ids = vec!["GUID1".into()];
        assert_eq!(t.cat.similars(&ids).unwrap().len(), 1, "the kids answer");
        assert_eq!(t.posts(), 3);
    }

    /// An answer of 3 cards and a game (kids: 1 card).
    fn similars_answer(kids: bool) -> Value {
        let show = json!({
            "__typename": "Show", "videoId": 7001, "title": "Show 7001", "latestYear": 2024, "numSeasonsLabel": "迷你影集",
            "contentAdvisory": {"certificationValue": "16+", "reasons": [{"text": "暴力"}, {"text": "語言"}]},
            "playbackBadges": ["HD", "AUDIO_5_1"], "contextualSynopsis": {"text": "Synopsis 7001"},
            "boxartHighRes": {"url": "https://example.invalid/a/7001.jpg"}
        });
        if kids {
            return json!({"data": {"entities": [show]}});
        }
        json!({"data": {"entities": [
            show,
            {"__typename": "Game", "videoId": 9000, "title": "Game"},
            {"__typename": "Movie", "videoId": "7002", "displayRuntimeSec": 7620, "runtimeSec": 1, "synopsis": "Plain 7002", "playbackBadges": []},
            {"__typename": "Movie", "videoId": 7003},
            {"__typename": "Movie", "title": "no id"}
        ]}})
    }

    /// UX-DETAIL-SIMILAR: errors and empty answers. A GraphQL error, HTTP 500 and a body that is
    /// not JSON are errors (the section is not shown); no entity is an empty list; the log has
    /// no value of the answer.
    #[test]
    fn similars_errors_and_empty() {
        assert_eq!(parse_similars(r#"{"data":{"entities":[]}}"#).unwrap(), (Vec::new(), "[catalog] similars n=0 keys=-".to_string()));
        assert!(matches!(parse_similars(r#"{"errors":[{"message":"Secret Title"}]}"#), Err(CatalogError::Api(m)) if !m.contains("Secret")));
        assert!(matches!(parse_similars("<html>"), Err(CatalogError::Parse(_))));
        assert!(matches!(parse_similars(r#"{"data":{}}"#), Err(CatalogError::Parse(_))));
        let (_, diag) = parse_similars(&similars_answer(false).to_string()).unwrap();
        for v in ["Show 7001", "Synopsis 7001", "16+", "迷你影集", "7001", "example.invalid"] {
            assert!(!diag.contains(v), "{diag}");
        }
        let t = fake_gql(|_, _| Ok((500, String::new())), |p| panic!("no Falcor request: {p:?}"));
        assert_eq!(t.cat.similars(&["1".to_string()]), Err(CatalogError::Api("similars: GraphQL HTTP 500".into())));
    }

    /// UX-DETAIL-SIMILAR: HTTP 404 re-reads `/browse` and sends the request once more.
    #[test]
    fn similars_404_refreshes_site_once() {
        let n = Arc::new(AtomicUsize::new(0));
        let c = n.clone();
        let t = fake_gql(move |_, _| if c.fetch_add(1, Ordering::SeqCst) == 0 { Ok((404, String::new())) } else { Ok((200, similars_answer(true).to_string())) }, |p| panic!("{p:?}"));
        assert_eq!(t.cat.similars(&["1".to_string()]).unwrap().len(), 1);
        assert_eq!((t.posts(), t.sites.load(Ordering::SeqCst)), (2, 1));
    }

    /// A `DetailModal` answer: `promoVideo` (as given; None: no key) and `n` similars
    /// (`videoId` strings "1001".."1000+n").
    fn detail_modal_answer(promo: Option<Value>, n: usize) -> Value {
        let mut e = json!({
            "__typename": "Movie", "videoId": 83162991, "title": "Secret Title",
            "similars": (1..=n).map(|i| json!({"__typename": "Movie", "videoId": (1000 + i).to_string()})).collect::<Vec<_>>(),
            "titleGroupMemberships": []
        });
        if let Some(p) = promo {
            e["promoVideo"] = p;
        }
        json!({"data": {"unifiedEntities": [e]}})
    }

    /// DEF-TRAILER-NOID (lead decision 138): the `DetailModal` request (operation, persisted query,
    /// the 17 variables of NF-OBS-DM138 item 2 with their values, the headers of the web UI
    /// GraphQL requests with its operation name) and the trailer id read from the answer.
    #[test]
    fn detail_modal_request() {
        let t = fake_gql(
            |b, h| {
                assert_eq!(b["operationName"], "DetailModal");
                assert_eq!(b["extensions"]["persistedQuery"], json!({"id": "42535bbd-83bd-4498-8534-02516dce0ca2", "version": 102}));
                assert_eq!(
                    b["variables"],
                    json!({
                        "enableEntityCapabilityStates": false, "provideCanonicalEntityView": true, "loceEnabled": true,
                        "includeUnlockButton": false, "minimizeUnlockButtonEvidence": false, "opaqueImageFormat": "WEBP",
                        "transparentImageFormat": "WEBP", "videoMerchEnabled": true, "fetchPromoVideoOverride": false,
                        "hasPromoVideoOverride": false, "promoVideoId": 0, "videoMerchContext": "BROWSE", "isLiveEpisodic": false,
                        "includeCroppedLogo": false, "artworkContext": {}, "textEvidenceUiContext": "ODP", "unifiedEntityId": "Video:83162991"
                    })
                );
                assert_eq!(b["variables"].as_object().unwrap().len(), 17);
                assert!(h.iter().any(|(k, v)| *k == "x-netflix.context.operation-name" && v == "DetailModal"));
                assert!(h.iter().any(|(k, v)| *k == "x-netflix.request.originating.url" && v == msl::BROWSE_URL));
                Ok((200, detail_modal_answer(Some(json!({"__typename": "PromoVideo", "computeId": "c", "id": 81000001, "offset": 0, "video": {"videoId": 81000001}})), 0).to_string()))
            },
            |p| panic!("no Falcor request: {p:?}"),
        );
        let m = t.cat.detail_modal(83_162_991).unwrap();
        assert_eq!((m.trailer_id.as_deref(), m.similar_ids.len(), t.posts()), (Some("81000001"), 0, 1));
        assert!(m.entity.get("titleGroupMemberships").is_some(), "the entity is kept (lead decision 139)");
        let lines: Vec<String> = t.logs.lock().unwrap().iter().filter(|l| l.contains("detailmodal")).cloned().collect();
        assert_eq!(lines, ["[catalog] detailmodal keys=__typename,promoVideo,similars,title,titleGroupMemberships,videoId promo=yes", "[catalog] detailmodal right cast=0 genres=0 moods=0 displayable=0", "[catalog] detailmodal links directors=0 writers=0 ids=0/0"]);
    }

    /// UX-DETAIL-LINKS (REQ-UX-087): the ids of the names of a `DetailModal`: `personId` of the
    /// cast, directors and writers, `genreId` of the genres, `id` of the displayable traits. A
    /// name without a usable id stays in its list with no id (text, not a link). The log line has
    /// counts only.
    #[test]
    fn detail_modal_links() {
        let mut v = detail_modal_answer(None, 0);
        let e = &mut v["data"]["unifiedEntities"][0];
        e["cast"] = json!({"edges": [
            {"node": {"personId": 11, "name": "Secret Actor A"}}, {"node": {"personId": "12", "name": "Secret Actor B"}},
            {"node": {"personId": 0, "name": "Secret Actor C"}}, {"node": {"name": "Secret Actor D"}}, {"node": {"personId": 15, "name": ""}}
        ]});
        e["directors"] = json!({"edges": [{"node": {"personId": 21, "name": "Secret Director"}}]});
        e["writers"] = json!({"edges": [{"node": {"personId": 31, "name": "Secret Writer A"}}, {"node": {"personId": 32, "name": "Secret Writer B"}}]});
        e["genreTags"] = json!({"edges": [{"node": {"genreId": 41, "name": "Secret Genre"}}]});
        e["moodTags"] = json!([{"id": 51, "displayName": "Secret Mood A", "isMood": true}, {"id": 52, "displayName": "Secret Mood B", "isMood": false, "isDisplayable": true}, {"id": 53, "displayName": "Secret Mood C", "isMood": true}]);
        let (m, _) = parse_detail_modal(&v.to_string()).unwrap();
        let ids = |l: &[Linked]| l.iter().map(|x| (x.name.clone(), x.id)).collect::<Vec<_>>();
        assert_eq!(ids(&m.links.cast), [("Secret Actor A".into(), Some(11)), ("Secret Actor B".into(), Some(12)), ("Secret Actor C".into(), None), ("Secret Actor D".into(), None)]);
        assert_eq!(m.cast, ["Secret Actor A", "Secret Actor B", "Secret Actor C", "Secret Actor D"], "the names of `cast` are those of the links");
        assert_eq!(ids(&m.links.directors), [("Secret Director".into(), Some(21))]);
        assert_eq!(ids(&m.links.writers), [("Secret Writer A".into(), Some(31)), ("Secret Writer B".into(), Some(32))]);
        assert_eq!(ids(&m.links.genres), [("Secret Genre".into(), Some(41))]);
        assert_eq!(ids(&m.links.traits), [("Secret Mood A".into(), Some(51)), ("Secret Mood C".into(), Some(53))]);
        assert_eq!(m.traits, ["Secret Mood A", "Secret Mood C"]);
        let line = links_diag(&m);
        assert_eq!(line, "[catalog] detailmodal links directors=1 writers=2 ids=8/10");
        assert!(!line.contains("Secret"));
        // No keys: empty lists.
        let (m, _) = parse_detail_modal(&detail_modal_answer(None, 0).to_string()).unwrap();
        assert!(m.links.is_empty());
    }

    /// DEF-DETAIL-RIGHTCOL-NF (fix AC 1, 2): cast, genres and the displayable mood tags of a
    /// `DetailModal` in answer order; empty names, a false or missing `isDisplayable` and items of
    /// another type are left out; a missing key or another type is an empty list, not an error.
    /// The log line has counts only.
    #[test]
    fn detail_modal_right_column() {
        let mut v = detail_modal_answer(None, 0);
        let e = &mut v["data"]["unifiedEntities"][0];
        e["cast"] = json!({"edges": [
            {"node": {"personId": 1, "name": "Secret Actor A"}}, {"node": {"personId": 2, "name": ""}},
            {"node": {"personId": 3}}, {"node": {"personId": 4, "name": "Secret Actor B"}}, "x",
            {"node": {"personId": 5, "name": "Secret Actor C"}}, {"node": {"personId": 6, "name": "Secret Actor D"}}
        ], "pageInfo": {"hasNextPage": false}});
        e["genreTags"] = json!({"edges": [{"node": {"genreId": 1, "name": "Secret Genre A"}}, {"node": {"genreId": 2, "name": 7}}, {"node": {"genreId": 3, "name": "Secret Genre B"}}]});
        e["moodTags"] = json!([
            {"id": 1, "displayName": "Secret Mood A", "isMood": true, "isDisplayable": true},
            {"id": 2, "displayName": "Secret Mood B", "isMood": true, "isDisplayable": false},
            {"id": 3, "displayName": "Secret Mood C", "isMood": false},
            {"id": 4, "displayName": "", "isDisplayable": true},
            {"id": 5, "displayName": "Secret Mood D", "isMood": false, "isDisplayable": true}
        ]);
        let (m, _) = parse_detail_modal(&v.to_string()).unwrap();
        assert_eq!(m.cast, ["Secret Actor A", "Secret Actor B", "Secret Actor C", "Secret Actor D"]);
        assert_eq!(m.genres, ["Secret Genre A", "Secret Genre B"]);
        assert_eq!(m.traits, ["Secret Mood A", "Secret Mood B"], "only `isMood` true, whatever `isDisplayable` says");
        let line = right_diag(&m);
        assert_eq!(line, "[catalog] detailmodal right cast=4 genres=2 moods=5 displayable=2");
        assert!(!line.contains("Secret"));
        // Missing keys, then keys of another type: empty lists, no error.
        let (m, _) = parse_detail_modal(&detail_modal_answer(None, 0).to_string()).unwrap();
        assert!(m.cast.is_empty() && m.genres.is_empty() && m.traits.is_empty());
        assert_eq!(right_diag(&m), "[catalog] detailmodal right cast=0 genres=0 moods=0 displayable=0");
        let mut v = detail_modal_answer(None, 0);
        let e = &mut v["data"]["unifiedEntities"][0];
        e["cast"] = json!([{"node": {"name": "Secret Actor"}}]);
        e["genreTags"] = json!({"edges": {"node": {"name": "Secret Genre"}}});
        e["moodTags"] = json!({"displayName": "Secret Mood", "isDisplayable": true});
        let (m, _) = parse_detail_modal(&v.to_string()).unwrap();
        assert!(m.cast.is_empty() && m.genres.is_empty() && m.traits.is_empty());
        assert_eq!(right_diag(&m), "[catalog] detailmodal right cast=0 genres=0 moods=0 displayable=0");
    }

    /// DEF-TRAILER-NOID: `promoVideo` missing, of the wrong type or with a bad id is no trailer;
    /// a GraphQL error, no entity or not JSON is an error; the log has key names only.
    #[test]
    fn detail_modal_answers() {
        let trailer = |v: Value| parse_detail_modal(&v.to_string()).map(|(m, d)| (m.trailer_id, d));
        let (id, diag) = trailer(detail_modal_answer(None, 0)).unwrap();
        assert_eq!(id, None);
        assert!(diag.ends_with(" promo=no") && !diag.contains("Secret"), "{diag}");
        for p in [json!("81000001"), json!({"id": "81000001"}), json!({"id": 0}), json!({"id": -5}), json!(null), json!({"video": {"videoId": 81000001}})] {
            assert_eq!(trailer(detail_modal_answer(Some(p.clone()), 0)).unwrap().0, None, "{p}");
        }
        assert!(matches!(parse_detail_modal(r#"{"errors":[{"message":"Secret Title"}]}"#), Err(CatalogError::Api(m)) if !m.contains("Secret")));
        assert!(matches!(parse_detail_modal(r#"{"data":{"unifiedEntities":[]}}"#), Err(CatalogError::Parse(_))));
        assert!(matches!(parse_detail_modal("<html>"), Err(CatalogError::Parse(_))));
    }

    /// DEF-SIMILAR-IDS (lead decision 140): `detail_more` sends `DetailModal`, then
    /// `VideoDetailsModalSimilars` with its 25 similar ids in the same order (2 requests, no
    /// other). No similars: only the `DetailModal`, no cards. A failed `DetailModal`: an error,
    /// no similars request.
    #[test]
    fn detail_more_requests() {
        let sent = Arc::new(Mutex::new(Vec::<Value>::new()));
        let s2 = sent.clone();
        let n = Arc::new(AtomicUsize::new(25));
        let n2 = n.clone();
        let t = fake_gql(
            move |b, _| {
                s2.lock().unwrap().push(b.clone());
                match b["operationName"].as_str().unwrap() {
                    "DetailModal" => Ok((200, detail_modal_answer(Some(json!({"id": 81000001})), n2.load(Ordering::SeqCst)).to_string())),
                    _ => Ok((200, similars_answer(false).to_string())),
                }
            },
            |p| panic!("no Falcor request: {p:?}"),
        );
        let m = service::Source::detail_more(&t.cat, "83162991").unwrap();
        let want: Vec<String> = (1..=25).map(|i| (1000 + i).to_string()).collect();
        {
            let sent = sent.lock().unwrap();
            let ops: Vec<&str> = sent.iter().map(|b| b["operationName"].as_str().unwrap()).collect();
            assert_eq!(ops, ["DetailModal", "VideoDetailsModalSimilars"]);
            assert_eq!(sent[1]["variables"]["ids"], json!(want));
        }
        assert_eq!((m.trailer_id.as_deref(), m.similars.map(|v| v.len())), (Some("81000001"), Ok(3)));
        assert_eq!(m.modal.map(|x| x.similar_ids), Some(want));
        // No similars: no similars request.
        // (Another title: the `DetailModal` of the first is cached.)
        n.store(0, Ordering::SeqCst);
        let m = t.cat.detail_more(83_162_992).unwrap();
        assert_eq!((m.trailer_id.as_deref(), m.similars), (Some("81000001"), Ok(Vec::new())));
        assert_eq!(t.posts(), 3);
        assert!(t.logs.lock().unwrap().iter().any(|l| l == "[catalog] similars not sent: the DetailModal has no similars"));
        // Not a video id: an error, no request.
        assert!(service::Source::detail_more(&t.cat, "x").is_err());
        assert_eq!(t.posts(), 3);
        // A failed DetailModal: the error, no similars request.
        let f = fake_gql(|_, _| Ok((500, String::new())), |p| panic!("{p:?}"));
        assert_eq!(f.cat.detail_more(1), Err(CatalogError::Api("detailmodal: GraphQL HTTP 500".into())));
        assert_eq!(f.posts(), 1);
    }

    /// UX-HOVERCARD-NF (issue #514 AC 1, 5): the open card (`card_modal`) sends one `DetailModal`
    /// and nothing else; the same title again, and the details page (`detail_more`) after it,
    /// send no second one. Another title sends its own; a profile switch drops the cache.
    #[test]
    fn card_modal_cached_for_details_page() {
        let sent = Arc::new(Mutex::new(Vec::<String>::new()));
        let s2 = sent.clone();
        let t = fake_gql(
            move |b, _| {
                s2.lock().unwrap().push(format!("{}:{}", b["operationName"].as_str().unwrap(), b["variables"]["unifiedEntityId"]));
                match b["operationName"].as_str().unwrap() {
                    "DetailModal" => Ok((200, detail_modal_answer(Some(json!({"id": 81000001})), 3).to_string())),
                    _ => Ok((200, similars_answer(false).to_string())),
                }
            },
            |p| panic!("no Falcor request: {p:?}"),
        );
        let ops = || sent.lock().unwrap().iter().map(|s| s.split(':').next().unwrap().to_string()).collect::<Vec<_>>();
        let m = service::Source::card_modal(&t.cat, "83162991").unwrap().unwrap();
        assert_eq!((ops(), m.similar_ids.len()), (vec!["DetailModal".to_string()], 3));
        assert_eq!(service::Source::card_modal(&t.cat, "83162991").unwrap().map(|m| m.similar_ids), Some(m.similar_ids.clone()));
        assert_eq!(ops().len(), 1, "the second open of the same title: no request");
        let more = service::Source::detail_more(&t.cat, "83162991").unwrap();
        assert_eq!(ops(), ["DetailModal", "VideoDetailsModalSimilars"], "the details page: no second DetailModal");
        assert_eq!(more.trailer_id.as_deref(), Some("81000001"));
        // The cache keeps the modal as read: the details page's trailers and collection are not in it.
        assert!(service::Source::card_modal(&t.cat, "83162991").unwrap().unwrap().trailers.is_empty());
        service::Source::card_modal(&t.cat, "83162992").unwrap();
        assert_eq!(ops().len(), 3, "another title: its own request");
        assert!(service::Source::card_modal(&t.cat, "x").is_err());
        // A failed read is not cached.
        let f = fake_gql(|_, _| Ok((500, String::new())), |p| panic!("{p:?}"));
        assert!(service::Source::card_modal(&f.cat, "1").is_err());
        assert!(service::Source::card_modal(&f.cat, "1").is_err());
        assert_eq!(f.posts(), 2);
    }

    /// A `DetailModal` answer with `promoVideo` 82177340 and the `supplementalVideosList` nodes
    /// `nodes` (NF-OBS-TL141 items 1 to 3).
    fn detail_modal_with_nodes(nodes: &[Value], next: bool) -> Value {
        let mut a = detail_modal_answer(Some(json!({"id": 82177340})), 0);
        let edges: Vec<Value> = nodes.iter().map(|n| json!({"__typename": "SupplementalEdge", "node": n})).collect();
        a["data"]["unifiedEntities"][0]["supplementalVideosList"] = json!({"__typename": "SupplementalsConnection", "edges": edges, "pageInfo": {"__typename": "PageInfo", "hasNextPage": next}});
        a
    }

    /// A `DetailModalTrailers` answer (NF-OBS-TL141 item 6): (videoId, isPlayable) each.
    fn trailers_answer(videos: &[(u64, bool)]) -> Value {
        let v: Vec<Value> = videos
            .iter()
            .map(|&(id, playable)| {
                json!({
                    "__typename": "Supplemental", "videoId": id, "title": format!("Secret Trailer {id}"), "unifiedEntityId": format!("Video:{id}"),
                    "boxartMerchStill": {"__typename": "Image", "available": true, "height": 405, "width": 720, "key": "k", "status": "READY", "url": format!("https://img.invalid/{id}.jpg")},
                    "isPlayable": playable, "displayRuntimeSec": 108
                })
            })
            .collect();
        json!({"data": {"videos": v}})
    }

    /// UX-TRAILER-LIST (lead decision 141 addendum): the node ids in order without the
    /// `promoVideo` id and repeats; the diagnostic line has key names and counts only.
    #[test]
    fn detail_modal_supplementals() {
        let nodes = [json!({"__typename": "Supplemental", "videoId": 82616388}), json!({"__typename": "Supplemental", "videoId": 82177340}), json!({"videoId": 82616387}), json!({"videoId": 82616388}), json!({"videoId": "5"})];
        let a = detail_modal_with_nodes(&nodes, true);
        let (m, _) = parse_detail_modal(&a.to_string()).unwrap();
        assert_eq!(m.supplemental_ids, ["82616388", "82616387"]);
        assert!(m.trailers.is_empty());
        assert_eq!(supplementals_diag(&m.entity), "[catalog] trailers n=5 keys=__typename,videoId next=yes");
        let (m, _) = parse_detail_modal(&detail_modal_answer(Some(json!({"id": 1})), 0).to_string()).unwrap();
        assert!(m.supplemental_ids.is_empty());
        assert_eq!(supplementals_diag(&m.entity), "[catalog] trailers n=0 keys=- next=no");
    }

    /// UX-TRAILER-LIST: `detail_more` with nodes sends `DetailModalTrailers` once after the
    /// `DetailModal` (the 5 variables, `videoIds` as numbers, JPG); the list is the `promoVideo`
    /// item, then the playable videos with title, picture and length. No node: no request. A
    /// failure: no list (the page uses the `promoVideo` item), one line without a title.
    #[test]
    fn detail_more_trailers() {
        let sent = Arc::new(Mutex::new(Vec::<Value>::new()));
        let s2 = sent.clone();
        let fail = Arc::new(AtomicUsize::new(0));
        let f2 = fail.clone();
        let nodes = Arc::new(Mutex::new(vec![json!({"videoId": 82616388}), json!({"videoId": 82616387}), json!({"videoId": 82616389})]));
        let n2 = nodes.clone();
        let t = fake_gql(
            move |b, h| {
                s2.lock().unwrap().push(b.clone());
                match b["operationName"].as_str().unwrap() {
                    "DetailModal" => Ok((200, detail_modal_with_nodes(&n2.lock().unwrap(), false).to_string())),
                    "DetailModalTrailers" => {
                        assert!(h.iter().any(|(k, v)| *k == "x-netflix.context.operation-name" && v == "DetailModalTrailers"));
                        if f2.load(Ordering::SeqCst) == 1 {
                            return Ok((500, String::new()));
                        }
                        Ok((200, trailers_answer(&[(82616388, true), (82616387, false), (82616389, true)]).to_string()))
                    }
                    op => panic!("no {op}"),
                }
            },
            |p| panic!("no Falcor request: {p:?}"),
        );
        let m = t.cat.detail_more(81_697_769).unwrap();
        {
            let sent = sent.lock().unwrap();
            let ops: Vec<&str> = sent.iter().map(|b| b["operationName"].as_str().unwrap()).collect();
            assert_eq!(ops, ["DetailModal", "DetailModalTrailers"]);
            assert_eq!(sent[1]["extensions"]["persistedQuery"], json!({"id": "b7d883ac-ee4f-4b49-b8f1-d1b72bb01f6b", "version": 102}));
            assert_eq!(
                sent[1]["variables"],
                json!({"enableEntityCapabilityStates": false, "provideCanonicalEntityView": true, "artworkContext": {}, "videoIds": [82616388u64, 82616387u64, 82616389u64], "opaqueImageFormat": "JPG"})
            );
        }
        let list = m.modal.unwrap().trailers;
        let ids: Vec<&str> = list.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["82177340", "82616388", "82616389"], "promoVideo first, the unplayable one left out");
        assert_eq!(list[0], Trailer::id_only("82177340".into()));
        assert_eq!((list[1].title.as_deref(), list[1].runtime_s), (Some("Secret Trailer 82616388"), Some(108)));
        assert_eq!(list[1].image, Some(Image { url: "https://img.invalid/82616388.jpg".into(), width: 720, height: 405 }));
        {
            let logs = t.logs.lock().unwrap();
            assert!(logs.iter().any(|l| l == "[catalog] trailers n=3 keys=videoId next=no"), "{logs:?}");
            assert!(logs.iter().any(|l| l.starts_with("[catalog] trailers videos n=3 playable=2 keys=__typename,boxartMerchStill,")), "{logs:?}");
            assert!(!logs.iter().any(|l| l.contains("Secret") || l.contains("82616388")), "{logs:?}");
        }
        // A failure: no list, one line.
        fail.store(1, Ordering::SeqCst);
        let m = t.cat.detail_more(81_697_769).unwrap();
        assert!(m.modal.unwrap().trailers.is_empty());
        assert_eq!(m.trailer_id.as_deref(), Some("82177340"));
        assert!(t.logs.lock().unwrap().iter().any(|l| l.starts_with("[catalog] trailers failed (") && l.ends_with("the promoVideo item only")));
        // No node: no DetailModalTrailers.
        nodes.lock().unwrap().clear();
        let before = sent.lock().unwrap().len();
        t.cat.detail_more(83_162_991).unwrap();
        let sent = sent.lock().unwrap();
        assert_eq!(sent[before..].iter().map(|b| b["operationName"].as_str().unwrap()).collect::<Vec<_>>(), ["DetailModal"]);
    }

    /// UX-MYLIST-NF (issue #510 AC 2 to 5): `AddToPlaylist` and `RemoveFromPlaylist` requests
    /// (operation, persisted query, variables, headers), `trackId` from the cached details or
    /// null, one request per call, and the success and error answers.
    #[test]
    fn list_requests_and_answers() {
        let sent = Arc::new(Mutex::new(Vec::<Value>::new()));
        let s2 = sent.clone();
        let heads = Arc::new(Mutex::new(Vec::<Vec<(String, String)>>::new()));
        let h2 = heads.clone();
        let t = fake_gql(
            move |b, h| {
                s2.lock().unwrap().push(b.clone());
                h2.lock().unwrap().push(h.iter().map(|(k, v)| (k.to_string(), v.clone())).collect());
                Ok((200, json!({"data": {}}).to_string()))
            },
            |p| {
                let id = p[0][1][0].as_u64().unwrap();
                ok(json!({"videos": {id.to_string(): {
                    "summary": atom(json!({"id": id, "type": "movie"})),
                    "trackIds": atom(json!({"trackId_jaw": 14170286}))
                }}}))
            },
        );
        // Details not read yet: trackId null, no extra request.
        assert_eq!(service::Source::set_in_list(&t.cat, "11111111", true), Ok(true));
        assert_eq!(t.posts(), 1);
        {
            let sent = sent.lock().unwrap();
            let b = &sent[0];
            assert_eq!(b["operationName"], "AddToPlaylist");
            assert_eq!(b["extensions"]["persistedQuery"], json!({"id": "f3ab760d-ce38-413a-b580-f97a5d22f242", "version": 102}));
            assert_eq!(b["variables"], json!({"enableEntityCapabilityStates": false, "entityId": "Video:11111111", "trackId": null}));
            let mut bk: Vec<&str> = b.as_object().unwrap().keys().map(String::as_str).collect();
            bk.sort_unstable();
            assert_eq!(bk, ["extensions", "operationName", "variables"]);
            let h = &heads.lock().unwrap()[0];
            assert!(h.iter().any(|(k, v)| k == "x-netflix.context.operation-name" && v == "AddToPlaylist"));
            assert!(h.iter().any(|(k, v)| k == "Cookie" && v.contains(COOKIE_VAL)));
        }
        // Details read: trackId is its track id as a string.
        t.cat.details(11111111).unwrap();
        let before = t.posts();
        assert_eq!(service::Source::set_in_list(&t.cat, "11111111", false), Ok(false));
        assert_eq!(t.posts(), before + 1, "one request");
        let sent = sent.lock().unwrap();
        let b = &sent[1];
        assert_eq!(b["operationName"], "RemoveFromPlaylist");
        assert_eq!(b["extensions"]["persistedQuery"], json!({"id": "c853d043-209a-48da-9f75-c33b61c1dc88", "version": 102}));
        assert_eq!(b["variables"], json!({"enableEntityCapabilityStates": false, "entityId": "Video:11111111", "trackId": "14170286"}));
        drop(sent);
        assert!(service::Source::list_supported(&t.cat));
        // Not a video id: an error, no request.
        let before = t.posts();
        assert!(service::Source::set_in_list(&t.cat, "x", true).is_err());
        assert_eq!(t.posts(), before);
    }

    #[test]
    fn list_error_answers() {
        for (code, body) in [(500, String::new()), (200, r#"{"errors":[{"message":"Secret"}]}"#.to_string()), (200, "<html>".to_string())] {
            let b = body.clone();
            let t = fake_gql(move |_, _| Ok((code, b.clone())), |p| panic!("{p:?}"));
            let r = t.cat.set_in_list(5, true);
            assert!(matches!(&r, Err(CatalogError::Api(m) | CatalogError::Parse(m)) if !m.contains("Secret")), "{code} {body}: {r:?}");
        }
        assert!(check_list_answer(r#"{"data":{},"errors":[]}"#).is_ok());
    }

    /// UX-REMIND (REQ-UX-082, lead decision 175): `AddReminder` and `RemoveReminder` requests: the
    /// 3 keys of the body and the 3 `variables` keys, nothing else; `trackId` from the cached
    /// details or null; the state of the answer; the log line has no id.
    #[test]
    fn reminder_requests_and_answers() {
        let sent = Arc::new(Mutex::new(Vec::<Value>::new()));
        let s2 = sent.clone();
        let t = fake_gql(
            move |b, _| {
                s2.lock().unwrap().push(b.clone());
                let on = b["operationName"] == "AddReminder";
                let k = if on { "addUnifiedEntityToRemindMe" } else { "removeUnifiedEntityFromRemindMe" };
                Ok((200, json!({"data": {k: {"isInRemindMeList": on, "isInPlaylist": true}}}).to_string()))
            },
            |p| {
                let id = p[0][1][0].as_u64().unwrap();
                ok(json!({"videos": {id.to_string(): {
                    "summary": atom(json!({"id": id, "type": "movie"})),
                    "trackIds": atom(json!({"trackId_jaw": 14170286})),
                    "availability": atom(json!({"isPlayable": false})),
                    "inRemindMeList": atom(json!(false))
                }}}))
            },
        );
        assert!(service::Source::remind_supported(&t.cat));
        assert_eq!(service::Source::set_reminder(&t.cat, "11111111", true), Ok(service::Reminder { on: true, in_list: Some(true) }));
        assert_eq!(t.posts(), 1);
        assert_eq!(sent.lock().unwrap()[0]["extensions"]["persistedQuery"], json!({"id": "f207ca26-730b-46d5-955c-cbbe1b8c98cf", "version": 102}));
        {
            let sent = sent.lock().unwrap();
            let b = &sent[0];
            assert_eq!(b["operationName"], "AddReminder");
            assert_eq!(b["variables"], json!({"enableEntityCapabilityStates": false, "entityId": "Video:11111111", "trackId": null}));
            let mut bk: Vec<&str> = b.as_object().unwrap().keys().map(String::as_str).collect();
            bk.sort_unstable();
            assert_eq!(bk, ["extensions", "operationName", "variables"]);
            let mut vk: Vec<&str> = b["variables"].as_object().unwrap().keys().map(String::as_str).collect();
            vk.sort_unstable();
            assert_eq!(vk, ["enableEntityCapabilityStates", "entityId", "trackId"]);
        }
        // Details read: the state and the track id; the reminder changes the cached state.
        let d = t.cat.details(11111111).unwrap();
        assert_eq!((d.extra.playable, d.extra.in_remind_list), (Some(false), Some(false)));
        assert_eq!(service::Source::set_reminder(&t.cat, "11111111", true).map(|r| r.on), Ok(true));
        assert_eq!(t.cat.details(11111111).unwrap().extra.in_remind_list, Some(true));
        assert_eq!(service::Source::set_reminder(&t.cat, "11111111", false).map(|r| r.on), Ok(false));
        assert_eq!(t.cat.details(11111111).unwrap().extra.in_remind_list, Some(false));
        let sent = sent.lock().unwrap();
        assert_eq!(sent[2]["operationName"], "RemoveReminder");
        assert_eq!(sent[2]["extensions"]["persistedQuery"], json!({"id": "9068e090-bcd4-40ef-97cb-4503f8573a72", "version": 102}));
        assert_eq!(sent[2]["variables"]["trackId"], "14170286");
        assert!(t.logs.lock().unwrap().iter().filter(|l| l.starts_with("[catalog] reminder op=")).all(|l| !l.contains("11111111")));
    }

    /// UX-REMIND: the state of an answer; a missing `isInRemindMeList` is the asked state; an error
    /// answer or a bad one is an error without answer content.
    #[test]
    fn reminder_answer_parse() {
        let r = |on, in_list| service::Reminder { on, in_list };
        let add = r#"{"data":{"addUnifiedEntityToRemindMe":{"isInRemindMeList":true,"isInPlaylist":true}}}"#;
        assert_eq!(parse_reminder_answer(add, true), Ok(r(true, Some(true))));
        let rem = r#"{"data":{"removeUnifiedEntityFromRemindMe":{"isInRemindMeList":false,"isInPlaylist":false}}}"#;
        assert_eq!(parse_reminder_answer(rem, false), Ok(r(false, Some(false))));
        // The other operation's node, or no values: the asked state, no list state.
        assert_eq!(parse_reminder_answer(rem, true), Ok(r(true, None)));
        assert_eq!(parse_reminder_answer(r#"{"data":{}}"#, true), Ok(r(true, None)));
        for bad in [r#"{"errors":[{"message":"Secret"}]}"#, "<html>"] {
            let r = parse_reminder_answer(bad, true);
            assert!(matches!(&r, Err(CatalogError::Api(m) | CatalogError::Parse(m)) if !m.contains("Secret")), "{r:?}");
        }
    }

    /// UX-REMIND: no `availability` and no `inRemindMeList` in the details: out, not set.
    #[test]
    fn details_without_reminder_fields() {
        let t = fake_gql(|_, _| Ok((200, "{}".into())), |p| {
            let id = p[0][1][0].as_u64().unwrap();
            ok(json!({"videos": {id.to_string(): {"summary": atom(json!({"id": id, "type": "movie"}))}}}))
        });
        let d = t.cat.details(5).unwrap();
        assert_eq!((d.extra.playable, d.extra.in_remind_list), (None, None));
    }

    /// UX-RATING-NF: the `SetEntityThumbRating` request (operation, persisted query, the 4
    /// `variables` keys, `trackId` a number or null, the headers) and the state of the answer.
    #[test]
    fn thumb_requests_and_answers() {
        let sent: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
        let heads = Arc::new(Mutex::new(Vec::<Vec<(String, String)>>::new()));
        let (s2, h2) = (sent.clone(), heads.clone());
        let t = fake_gql(
            move |b, h| {
                let v = b.clone();
                let rating = v["variables"]["rating"].clone();
                s2.lock().unwrap().push(v);
                h2.lock().unwrap().push(h.iter().map(|(k, v)| (k.to_string(), v.clone())).collect());
                Ok((200, json!({"data": {"setEntityThumbRating": {"entity": {"thumbRating": rating}}}}).to_string()))
            },
            |p| {
                let id = p[0][1][0].as_u64().unwrap();
                ok(json!({"videos": {id.to_string(): {
                    "summary": atom(json!({"id": id, "type": "movie"})),
                    "trackIds": atom(json!({"trackId_jaw": 14170286}))
                }}}))
            },
        );
        // Details not read yet: trackId null, no extra request.
        assert_eq!(service::Source::set_thumb(&t.cat, "11111111", true), Ok(true));
        assert_eq!(t.posts(), 1);
        {
            let sent = sent.lock().unwrap();
            let b = &sent[0];
            assert_eq!(b["operationName"], "SetEntityThumbRating");
            assert_eq!(b["extensions"]["persistedQuery"], json!({"id": "41504e1e-dbdf-4ef9-9883-ddcca93eed94", "version": 102}));
            assert_eq!(b["variables"], json!({"enableEntityCapabilityStates": false, "entityId": "Video:11111111", "rating": "THUMBS_UP", "trackId": null}));
            assert_eq!(b["variables"].as_object().unwrap().len(), 4);
            let h = &heads.lock().unwrap()[0];
            assert!(h.iter().any(|(k, v)| k == "x-netflix.context.operation-name" && v == "SetEntityThumbRating"));
            assert!(h.iter().any(|(k, v)| k == "Cookie" && v.contains(COOKIE_VAL)));
        }
        // Details read: trackId is its track id as a number.
        t.cat.details(11111111).unwrap();
        assert_eq!(service::Source::set_thumb(&t.cat, "11111111", false), Ok(false));
        let sent = sent.lock().unwrap();
        assert_eq!(sent[1]["variables"], json!({"enableEntityCapabilityStates": false, "entityId": "Video:11111111", "rating": "THUMBS_UNRATED", "trackId": 14170286}));
        drop(sent);
        assert!(service::Source::thumb_supported(&t.cat));
        // Not a video id: an error, no request.
        let before = t.posts();
        assert!(service::Source::set_thumb(&t.cat, "x", true).is_err());
        assert_eq!(t.posts(), before);
    }

    #[test]
    fn thumb_answers() {
        for (code, body) in [(500, String::new()), (200, r#"{"errors":[{"message":"Secret"}]}"#.to_string()), (200, "<html>".to_string())] {
            let b = body.clone();
            let t = fake_gql(move |_, _| Ok((code, b.clone())), |p| panic!("{p:?}"));
            let r = t.cat.set_thumb(5, true);
            assert!(matches!(&r, Err(CatalogError::Api(m) | CatalogError::Parse(m)) if !m.contains("Secret")), "{code} {body}: {r:?}");
        }
        assert_eq!(check_thumb_answer(r#"{"data":{},"errors":[]}"#, true), Ok(true));
        assert_eq!(check_thumb_answer(r#"{"data":{}}"#, false), Ok(false));
        let a = |r: &str| json!({"data": {"setEntityThumbRating": {"entity": {"thumbRating": r}}}}).to_string();
        assert_eq!(check_thumb_answer(&a("THUMBS_UP"), false), Ok(true), "the answer wins");
        assert_eq!(check_thumb_answer(&a("THUMBS_UNRATED"), true), Ok(false));
        assert!(matches!(check_thumb_answer("<html>", true), Err(CatalogError::Parse(_))));
        assert!(matches!(check_thumb_answer(r#"{"errors":[{"message":"x"}]}"#, true), Err(CatalogError::Api(_))));
    }

    /// UX-RATING-NF: `DetailModal::thumb_rating` is the `thumbRating` string of the entity.
    #[test]
    fn detail_modal_thumb_rating() {
        let mut v = detail_modal_answer(None, 0);
        assert_eq!(parse_detail_modal(&v.to_string()).unwrap().0.thumb_rating, None);
        v["data"]["unifiedEntities"][0]["thumbRating"] = json!("THUMBS_UP");
        assert_eq!(parse_detail_modal(&v.to_string()).unwrap().0.thumb_rating.as_deref(), Some("THUMBS_UP"));
        v["data"]["unifiedEntities"][0]["thumbRating"] = json!(3);
        assert_eq!(parse_detail_modal(&v.to_string()).unwrap().0.thumb_rating, None);
    }

    /// `DetailModalTrailers` answers: a bad id is left out, no picture or title is None; a
    /// GraphQL error, no `data.videos` or not JSON is an error without values.
    #[test]
    fn trailers_answers() {
        let a = json!({"data": {"videos": [{"videoId": 0}, {"videoId": "7"}, {"videoId": 9, "title": " ", "boxartMerchStill": {"url": ""}}, {"videoId": 10, "isPlayable": true}]}});
        let (items, diag) = parse_trailers(&a.to_string()).unwrap();
        assert_eq!(items, [Trailer::id_only("9".into()), Trailer::id_only("10".into())]);
        assert_eq!(diag, "[catalog] trailers videos n=4 playable=2 keys=videoId");
        assert!(matches!(parse_trailers(r#"{"errors":[{"message":"Secret"}]}"#), Err(CatalogError::Api(m)) if !m.contains("Secret")));
        assert!(matches!(parse_trailers(r#"{"data":{}}"#), Err(CatalogError::Parse(_))));
        assert!(matches!(parse_trailers("<html>"), Err(CatalogError::Parse(_))));
    }

    /// The 7 siblings of NF-OBS-TG139 item 3, in its order (the title itself is the 4th).
    const TG_IDS: [&str; 7] = ["81033445", "60024788", "81033473", "83162991", "70129020", "70297628", "83163001"];

    /// A `DetailModal` answer of a `typename` entity with `memberships` as
    /// `titleGroupMemberships`, no similars.
    fn detail_modal_group(typename: &str, memberships: Value) -> Value {
        json!({"data": {"unifiedEntities": [{
            "__typename": typename, "videoId": 83162991, "title": "Secret Title", "similars": [],
            "titleGroupMemberships": memberships
        }]}})
    }

    /// One membership of kind `kind` with the siblings `TG_IDS`.
    fn membership(kind: &str) -> Value {
        json!([{
            "__typename": "TitleGroupMembership", "id": "81144076", "kind": kind, "title": "《秘密系列》選集",
            "siblings": TG_IDS.iter().map(|id| json!({"__typename": "Video", "videoId": id})).collect::<Vec<_>>()
        }])
    }

    /// A `PreviewModalVideoTitleGroup` answer: one entity per id of `TG_IDS`, the first a show.
    fn title_group_answer() -> Value {
        let entities: Vec<Value> = TG_IDS
            .iter()
            .enumerate()
            .map(|(i, id)| {
                if i == 0 {
                    json!({"__typename": "Show", "videoId": id.parse::<u64>().unwrap(), "title": "Secret Show", "numSeasonsLabel": "共 26 集", "latestYear": 1995})
                } else {
                    json!({"__typename": "Movie", "videoId": id.parse::<u64>().unwrap(), "title": "Secret Movie", "displayRuntimeSec": 5220 + i, "latestYear": 2007})
                }
            })
            .collect();
        json!({"data": {"entities": entities}})
    }

    /// UX-DETAIL-COLLECTION-NF (issue #422 AC 3): the series of a `DetailModal`: a movie whose
    /// first membership is `TITLE` with siblings; not an empty list, another kind, a show, no
    /// title or no sibling.
    #[test]
    fn detail_modal_title_group() {
        let group = |v: Value| parse_detail_modal(&v.to_string()).unwrap().0.title_group;
        let g = group(detail_modal_group("Movie", membership("TITLE"))).unwrap();
        assert_eq!((g.name.as_str(), g.ids.clone()), ("《秘密系列》選集", TG_IDS.map(str::to_string).to_vec()));
        assert_eq!(group(detail_modal_group("Movie", json!([]))), None, "in no series");
        assert_eq!(group(detail_modal_group("Movie", membership("COLLECTION"))), None, "not TITLE");
        assert_eq!(group(detail_modal_group("Show", membership("TITLE"))), None, "a show");
        let mut no_title = membership("TITLE");
        no_title[0]["title"] = json!(" ");
        assert_eq!(group(detail_modal_group("Movie", no_title)), None);
        let mut no_sibling = membership("TITLE");
        no_sibling[0]["siblings"] = json!([]);
        assert_eq!(group(detail_modal_group("Movie", no_sibling)), None);
        let mut numbers = membership("TITLE");
        numbers[0]["siblings"] = json!([{"videoId": 81033445_u64}, {"videoId": "60024788"}]);
        assert_eq!(group(detail_modal_group("Movie", numbers)).unwrap().ids, ["81033445", "60024788"]);
        assert_eq!(group(detail_modal_answer(None, 0)), None, "the DetailModal fixture: no series");
    }

    /// UX-DETAIL-COLLECTION-NF (issue #422 AC 2, 3): `detail_more` of a movie in a series sends
    /// `DetailModal`, then `PreviewModalVideoTitleGroup` once (persisted query id and version, the
    /// 5 variables of NF-OBS-TG139 item 3, `ids` in sibling order, the GraphQL headers with its
    /// operation name); 7 entities give 7 cards in answer order. A show, a movie in no series:
    /// no title group request.
    #[test]
    fn detail_more_title_group() {
        let sent = Arc::new(Mutex::new(Vec::<Value>::new()));
        let s2 = sent.clone();
        let answer = Arc::new(Mutex::new(detail_modal_group("Movie", membership("TITLE"))));
        let a2 = answer.clone();
        let t = fake_gql(
            move |b, h| {
                s2.lock().unwrap().push(b.clone());
                match b["operationName"].as_str().unwrap() {
                    "DetailModal" => Ok((200, a2.lock().unwrap().to_string())),
                    "PreviewModalVideoTitleGroup" => {
                        assert!(h.iter().any(|(k, v)| *k == "x-netflix.context.operation-name" && v == "PreviewModalVideoTitleGroup"));
                        assert!(h.iter().any(|(k, v)| *k == "x-netflix.request.originating.url" && v == msl::BROWSE_URL));
                        Ok((200, title_group_answer().to_string()))
                    }
                    op => panic!("{op}"),
                }
            },
            |p| panic!("no Falcor request: {p:?}"),
        );
        let m = service::Source::detail_more(&t.cat, "83162991").unwrap();
        {
            let sent = sent.lock().unwrap();
            let ops: Vec<&str> = sent.iter().map(|b| b["operationName"].as_str().unwrap()).collect();
            assert_eq!(ops, ["DetailModal", "PreviewModalVideoTitleGroup"]);
            let b = &sent[1];
            assert_eq!(b["extensions"], json!({"persistedQuery": {"id": "0c143185-1a50-4ce6-a3b7-f4e24c3c8cd4", "version": 102}}));
            assert_eq!(
                b["variables"],
                json!({"enableEntityCapabilityStates": false, "provideCanonicalEntityView": true, "artworkContext": {}, "loceEnabled": true, "ids": TG_IDS})
            );
            assert_eq!(b["variables"].as_object().unwrap().len(), 5);
            assert!(!b.to_string().contains("81144076"), "no series id");
        }
        let c = m.modal.unwrap().collection.unwrap().unwrap();
        assert_eq!(c.name, "《秘密系列》選集");
        let ids: Vec<&str> = c.cards.iter().map(|s| s.item.id.as_str()).collect();
        assert_eq!(ids, TG_IDS);
        assert_eq!((c.cards[0].item.kind, c.cards[0].facts.kind_text.as_deref()), (Kind::Show, Some("共 26 集")));
        assert_eq!((c.cards[1].item.kind, c.cards[1].item.runtime_s), (Kind::Movie, Some(5221)));
        let lines: Vec<String> = t.logs.lock().unwrap().iter().filter(|l| l.contains("titlegroup")).cloned().collect();
        assert_eq!(lines, ["[catalog] titlegroup n=7 keys=__typename,latestYear,numSeasonsLabel,title,videoId"]);
        // A show and a movie in no series: no title group request.
        for (i, a) in [detail_modal_group("Show", membership("TITLE")), detail_modal_group("Movie", json!([])), detail_modal_group("Movie", membership("OTHER"))].into_iter().enumerate() {
            *answer.lock().unwrap() = a;
            sent.lock().unwrap().clear();
            // Another title each time: the `DetailModal` of a title is cached.
            let m = t.cat.detail_more(83_162_992 + i as u64).unwrap();
            let ops: Vec<String> = sent.lock().unwrap().iter().map(|b| b["operationName"].as_str().unwrap().to_string()).collect();
            assert_eq!(ops, ["DetailModal"]);
            assert_eq!(m.modal.unwrap().collection, None);
        }
    }

    /// UX-DETAIL-COLLECTION-NF (issue #422 AC 1): a failed title group request is kept as the
    /// error of the collection; the trailer and the similars stay; the error has no title.
    #[test]
    fn title_group_failure() {
        let t = fake_gql(
            |b, _| match b["operationName"].as_str().unwrap() {
                "DetailModal" => Ok((200, detail_modal_group("Movie", membership("TITLE")).to_string())),
                _ => Ok((500, String::new())),
            },
            |p| panic!("{p:?}"),
        );
        let m = t.cat.detail_more(83_162_991).unwrap();
        assert_eq!(m.similars, Ok(Vec::new()));
        assert_eq!(m.modal.unwrap().collection, Some(Err(CatalogError::Api("titlegroup: GraphQL HTTP 500".into()))));
        assert!(matches!(parse_title_group(r#"{"errors":[{"message":"Secret Title"}]}"#), Err(CatalogError::Api(m)) if m == "titlegroup: GraphQL error"));
        assert!(matches!(parse_title_group("<html>"), Err(CatalogError::Parse(m)) if m.starts_with("titlegroup:")));
        assert_eq!(parse_title_group(r#"{"data":{"entities":[]}}"#).unwrap(), (Vec::new(), "[catalog] titlegroup n=0 keys=-".to_string()));
    }

    /// A GraphQL search answer: `sections` of (typename, [(entity typename, videoId)]).
    fn gql_answer(sections: &[(&str, &[(&str, Value)])]) -> Result<(u16, String), String> {
        let edges: Vec<Value> = sections
            .iter()
            .map(|(t, es)| {
                let es: Vec<Value> = es
                    .iter()
                    .map(|(et, id)| json!({"node": {"displayString": "x", "unifiedEntity": {"__typename": et, "videoId": id}}}))
                    .collect();
                json!({"node": {"__typename": t, "entities": {"edges": es}}})
            })
            .collect();
        Ok((200, json!({"data": {"page": {"sections": {"edges": edges}}}}).to_string()))
    }

    /// Falcor answer with the `videos` asked for in the first path.
    fn videos_answer(p: &[Value]) -> Result<(u16, String), String> {
        let mut videos = serde_json::Map::new();
        for k in p[0][1].as_array().unwrap() {
            let id: u64 = k.as_str().unwrap().parse().unwrap();
            videos.insert(k.as_str().unwrap().into(), video(id, if id % 2 == 1 { "show" } else { "movie" }));
        }
        ok(json!({ "videos": videos }))
    }

    /// A `GetBrowsePage` or `FetchMoreSections` answer for the genre tests: the page with `id`
    /// `page_id` and sections `(id, name, [video ids])`, then the cursor of the next sections
    /// (None: the last).
    fn browse_page_answer(page_id: &str, sections: &[(&str, &str, &[u64])], next: Option<&str>) -> (u16, String) {
        let edges: Vec<Value> = sections
            .iter()
            .enumerate()
            .map(|(i, (id, name, ids))| {
                let es: Vec<Value> = ids.iter().map(|v| json!({"node": {"displayString": "x", "unifiedEntity": {"__typename": "Movie", "videoId": v}}})).collect();
                json!({"cursor": format!("{page_id}-C{i}"), "node": {"__typename": "PinotCarouselSection", "id": id, "displayString": name, "entities": {"edges": es, "pageInfo": {"hasNextPage": false}}}})
            })
            .collect();
        let info = match next {
            Some(c) => json!({"hasNextPage": true, "endCursor": c}),
            None => json!({"hasNextPage": false}),
        };
        (200, json!({"data": {"page": {"id": page_id, "sections": {"edges": edges, "pageInfo": info}}}}).to_string())
    }

    /// UX-DETAIL-LINKS (lead decision 74): the cards of a genre page come from the entities of
    /// the `GetBrowsePage` answer; `videos` is asked only for the ids without title or poster.
    #[test]
    fn genre_page_cards_from_the_answer() {
        let videos = Arc::new(Mutex::new(Vec::<Value>::new()));
        let vs = videos.clone();
        let t = fake_gql(
            |_, _| {
                {
                    let es = json!([
                        {"node": {"unifiedEntity": {"__typename": "Movie", "videoId": 7001, "title": "From Answer", "boxart": {"url": "https://example.invalid/a/7001.jpg", "width": 342, "height": 192}}}},
                        {"node": {"unifiedEntity": {"__typename": "Show", "videoId": 7002, "title": "No Poster"}}}
                    ]);
                    let edge = json!({"cursor": "C0", "node": {"__typename": "PinotCarouselSection", "id": "S1", "displayString": "Row", "entities": {"edges": es, "pageInfo": {"hasNextPage": false}}}});
                    Ok((200, json!({"data": {"page": {"id": "P", "sections": {"edges": [edge], "pageInfo": {"hasNextPage": false}}}}}).to_string()))
                }
            },
            move |p| {
                vs.lock().unwrap().push(p[0].clone());
                videos_answer(p)
            },
        );
        let page = t.cat.genre(5, 20, 20).unwrap();
        let items = &page.home.rows[0].items;
        assert_eq!((items[0].title.as_str(), items[0].kind), ("From Answer", Kind::Movie));
        assert_eq!(items[0].poster.as_ref().unwrap().url, "https://example.invalid/a/7001.jpg");
        assert_eq!(items[1].title, "Title 7002", "no poster in the answer: from videos");
        assert_eq!(*videos.lock().unwrap(), [json!(["videos", ["7002"], ITEM_FIELDS])]);
        let log = t.logs.lock().unwrap().join("\n");
        assert!(log.contains("cards from answer, missing=1") && !log.contains("From Answer"), "{log}");
    }

    /// UX-DETAIL-LINKS (REQ-UX-087 (2), lead decision 163 addendum): a genre page. The
    /// `categoryId` is `genre-<genreId>` (lead decision 174), no request for it; the first request is
    /// `GetBrowsePage` with the keys of the web UI (`categoryId` a string, `pageSize` 40,
    /// `sectionCount` 8, a null `sectionsAfterCursor`); the titles in one Falcor `videos`
    /// request; `FetchMoreSections` goes on after the cursor of the page. No name, id or cursor
    /// in the log.
    #[test]
    fn genre_page_requests_and_more() {
        let ops = Arc::new(Mutex::new(Vec::<String>::new()));
        let o = ops.clone();
        let t = fake_gql(
            move |b, h| {
                let op = b["operationName"].as_str().unwrap().to_string();
                o.lock().unwrap().push(op.clone());
                assert!(h.iter().any(|(k, v)| *k == "x-netflix.context.operation-name" && *v == op));
                match op.as_str() {
                    "GetBrowsePage" => {
                        assert_eq!(b["extensions"]["persistedQuery"], json!({"id": "45fea3f2-7662-4ecc-ad63-df2167acba79", "version": 102}));
                        let v = &b["variables"];
                        assert_eq!((&v["categoryId"], &v["pageSize"], &v["sectionCount"], &v["sectionsAfterCursor"]), (&json!("genre-7424201"), &json!(40), &json!(8), &Value::Null));
                        assert!(v.get("pageId").is_none());
                        Ok((200, browse_page_answer("SECRETPAGE", &[("S1", "Row One", &[5001, 5002, 5002]), ("S2", "Row Two", &[5003]), ("S3", "Empty", &[])], Some("SECRETCURSOR")).1))
                    }
                    "FetchMoreSections" => {
                        let v = &b["variables"];
                        assert_eq!((&v["pageId"], &v["sectionsAfterCursor"], &v["sectionCount"]), (&json!("SECRETPAGE"), &json!("SECRETCURSOR"), &json!(8)));
                        Ok((200, browse_page_answer("SECRETPAGE", &[("S4", "Row Four", &[5004])], None).1))
                    }
                    other => panic!("unexpected {other}"),
                }
            },
            videos_answer,
        );
        let page = t.cat.genre(7_424_201, 20, 20).unwrap();
        let rows: Vec<(String, Vec<&str>, usize)> = page.home.rows.iter().map(|r| (r.name.clone(), r.items.iter().map(|i| i.id.as_str()).collect(), r.length)).collect();
        assert_eq!(rows, [("Row One".to_string(), vec!["5001", "5002"], 2), ("Row Two".to_string(), vec!["5003"], 1)], "rows with videos only, no repeats, length = the titles given");
        assert!(page.home.rows[0].items[0].poster.is_some());
        assert!(page.more.is_some());
        assert_eq!(*ops.lock().unwrap(), ["GetBrowsePage"], "no GetGenreUnifiedEntityId");
        assert_eq!(t.posts(), 2, "1 GraphQL and 1 Falcor videos request");
        // More: one FetchMoreSections, no more after it.
        let more = t.cat.genre_more(&page.more.unwrap(), 20, 20).unwrap();
        assert_eq!(more.home.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Row Four"]);
        assert!(more.more.is_none());
        // The same genre again: `GetBrowsePage` only.
        t.cat.genre(7_424_201, 20, 20).unwrap();
        assert_eq!(*ops.lock().unwrap(), ["GetBrowsePage", "FetchMoreSections", "GetBrowsePage"]);
        let log = t.logs.lock().unwrap().join("\n");
        assert!(log.contains("[catalog] genre page rows=2 more=yes") && log.contains("[catalog] genre sections rows=1 more=no"), "{log}");
        for secret in ["SECRET", "Row One", "7424201"] {
            assert!(!log.contains(secret), "{secret}: {log}");
        }
    }

    /// UX-DETAIL-LINKS: an error answer, or a page without sections, is an error that names no
    /// value. The `categoryId` is `genre-<genreId>` for a genre and a mood alike.
    #[test]
    fn genre_page_errors() {
        assert_eq!(pinot::genre_category_id(7_424_201), "genre-7424201");
        let t = fake_gql(|_, _| Ok((200, json!({"errors": [{"message": "Secret", "extensions": {"errorType": "BAD_REQUEST"}}]}).to_string())), |p| panic!("{p:?}"));
        assert_eq!(t.cat.genre(1, 20, 20).map(|_| ()), Err(CatalogError::Parse("genre page: graphql error".into())));
        assert_eq!(t.posts(), 1);
        let logs = t.logs.lock().unwrap().clone();
        assert!(logs.contains(&"[catalog] pinot error detail: type=BAD_REQUEST ext=errorType msg=Secret".to_string()), "{logs:?}");
        let t = fake_gql(|_, _| Ok((200, json!({"data": {"other": {}}}).to_string())), |p| panic!("{p:?}"));
        assert_eq!(t.cat.genre(1, 20, 20).map(|_| ()), Err(CatalogError::Parse("genre page: field data.page".into())));
        // Pinot answers `data.pinotBrowsePage` too; a page with no row is an empty page.
        let t = fake_gql(
            |_, _| Ok((200, json!({"data": {"pinotBrowsePage": {"id": 7, "sections": {"edges": [], "pageInfo": {"hasNextPage": false}}}}}).to_string())),
            |p| panic!("{p:?}"),
        );
        let p = t.cat.genre(1, 20, 20).unwrap();
        assert!(p.home.rows.is_empty() && p.more.is_none());
    }

    /// UX-NAV-GENRE (REQ-UX-060 (1), AC (8)): 節目 and 電影 are genre pages. The requests are
    /// `GetBrowsePage`, `GetGenreSubgenres` and `FetchMoreSections` only (GraphQL; the
    /// `categoryId` is `genre-<genreId>`, no `GetGenreUnifiedEntityId`, decision 174); the keys of `variables` are the web UI's. The billboard of the page comes
    /// in the Falcor `videos` request of its titles (no extra request). The genre ids are 83
    /// and 34399. No name, id or cursor in the log.
    #[test]
    fn feed_pages_requests_billboard_and_menu() {
        let sent = Arc::new(Mutex::new(Vec::<Value>::new()));
        let s = sent.clone();
        let videos = Arc::new(Mutex::new(Vec::<Vec<Value>>::new()));
        let vs = videos.clone();
        let t = fake_gql(
            move |b, _| {
                s.lock().unwrap().push(b.clone());
                match b["operationName"].as_str().unwrap() {
                    "GetBrowsePage" => {
                        let (_, text) = browse_page_answer("SECRETPAGE", &[("S1", "Row One", &[5001, 5002]), ("S2", "Row Two", &[5003])], Some("SECRETCURSOR"));
                        let mut v: Value = serde_json::from_str(&text).unwrap();
                        let edges = v["data"]["page"]["sections"]["edges"].as_array_mut().unwrap();
                        edges.insert(0, json!({"cursor": "B-0", "node": {"__typename": "PinotSingleItemSection", "id": "BB", "entity": {"promotedEntity": {"__typename": "Show", "videoId": 5009}}}}));
                        Ok((200, v.to_string()))
                    }
                    "GetGenreSubgenres" => Ok((
                        200,
                        json!({"data": {"navigationMenuCategories": [{"id": "genre-83", "title": "Page", "subGenres": [
                            {"id": "genre-1001", "title": "Alpha Genre"},
                            {"id": "genre-1002", "title": "Beta Genre"},
                            {"id": "genre-1001", "title": "Alpha Genre"}
                        ]}]}})
                        .to_string(),
                    )),
                    other => panic!("unexpected {other}"),
                }
            },
            move |p| {
                vs.lock().unwrap().push(p.to_vec());
                videos_answer(p)
            },
        );
        let f = service::Source::feed(&t.cat, service::NavPage::Shows, 8, 20).unwrap();
        let ops: Vec<String> = sent.lock().unwrap().iter().map(|b| b["operationName"].as_str().unwrap().to_string()).collect();
        assert_eq!(ops, ["GetBrowsePage", "GetGenreSubgenres"]);
        let sent = sent.lock().unwrap();
        let keys = |v: &Value| -> Vec<String> {
            let mut k: Vec<String> = v["variables"].as_object().unwrap().keys().cloned().collect();
            k.sort();
            k
        };
        // The keys of the web UI's `GetBrowsePage` (the persisted query of NF-OBS-LINKS N).
        assert_eq!(sent[0]["variables"]["categoryId"], json!("genre-83"));
        assert_eq!((&sent[0]["variables"]["pageSize"], &sent[0]["variables"]["sectionCount"], &sent[0]["variables"]["sectionsAfterCursor"]), (&json!(40), &json!(8), &Value::Null));
        assert!(sent[0]["variables"].get("pageId").is_none());
        assert_eq!(sent[0]["extensions"]["persistedQuery"]["id"], json!("45fea3f2-7662-4ecc-ad63-df2167acba79"));
        assert_eq!(keys(&sent[1]), ["options"]);
        assert_eq!(sent[1]["variables"]["options"], json!({"aroGalleryEnabled": true, "categoryFilter": ["genre-83"]}));
        assert_eq!(sent[1]["extensions"]["persistedQuery"]["id"], json!("563f7889-6145-41c4-a335-d3928c9edabd"));
        // Rows, the billboard (its title from the same `videos` request), the menu.
        assert_eq!(f.page.home.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Row One", "Row Two"]);
        assert_eq!(f.page.home.billboard.as_ref().map(|b| b.item.id.as_str()), Some("5009"));
        assert_eq!(videos.lock().unwrap().len(), 1, "one Falcor request for the rows and the billboard");
        assert_eq!(f.genres, [Subgenre { id: 1001, name: "Alpha Genre".into() }, Subgenre { id: 1002, name: "Beta Genre".into() }]);
        assert!(f.page.more.is_some());
        let log = t.logs.lock().unwrap().join("\n");
        assert!(log.contains("[catalog] genre subgenres n=2"), "{log}");
        for secret in ["SECRET", "Row One", "Alpha", "1001"] {
            assert!(!log.contains(secret), "{secret}: {log}");
        }
        drop(sent);
        // 電影 is another genre; the page without a billboard section has none; the menu that
        // fails is empty and the page stays (one log line).
        let t = fake_gql(
            |b, _| match b["operationName"].as_str().unwrap() {
                "GetBrowsePage" => {
                    assert_eq!(b["variables"]["categoryId"], json!("genre-34399"));
                    Ok(browse_page_answer("P", &[("S1", "Row", &[5001])], None))
                }
                _ => Ok((200, json!({"errors": [{"message": "Secret", "extensions": {"code": "BAD"}}]}).to_string())),
            },
            videos_answer,
        );
        let f = service::Source::feed(&t.cat, service::NavPage::Movies, 8, 20).unwrap();
        assert!(f.page.home.billboard.is_none() && f.genres.is_empty() && f.page.more.is_none());
        assert_eq!(f.page.home.rows.len(), 1);
        let log = t.logs.lock().unwrap().join("\n");
        assert!(log.contains("[catalog] genre subgenres failed") && !log.contains("Secret"), "{log}");
        // The other pages are not genre pages.
        assert_eq!(service::Source::feed(&t.cat, service::NavPage::My, 8, 20).map(|_| ()), Err(service::PageError::Unsupported));
    }

    /// UX-DETAIL-LINKS (REQ-UX-087 (1)): the person page. The 2 `person` paths of the web UI
    /// (docs/qa/NF-OBS-LINKS.md L2), then the titles of the videos it lists in one `videos`
    /// request. The name and the ids never reach the log.
    #[test]
    fn person_page_paths_and_titles() {
        let calls = Arc::new(AtomicUsize::new(0));
        let c = calls.clone();
        let t = fake(move |p| {
            if c.fetch_add(1, Ordering::SeqCst) == 0 {
                assert_eq!(p.len(), 2);
                assert_eq!(p[0], json!(["person", 9_000_123, ["id", "listId", "name", "requestId", "trackIds"]]));
                assert_eq!(p[1], json!(["person", 9_000_123, {"from": 0, "to": 48}, ["availability", "episodeCount", "inRemindMeList", "itemSummary", "queue", "summary"]]));
                ok(json!({
                    "person": {"9000123": {
                        "name": atom(json!("Secret Person")),
                        "0": {"$type": "ref", "value": ["videos", "6002"]}, "1": {"$type": "ref", "value": ["videos", "6001"]},
                        "2": {"$type": "ref", "value": ["videos", "6002"]}
                    }},
                    "videos": {"6001": {}, "6002": {"itemSummary": atom(json!({"id": 6002, "type": "movie", "title": "Summary Title", "boxArt": {"url": "https://example.invalid/s/6002.jpg", "width": 342, "height": 192}}))}}
                }))
            } else {
                // Only the id the answer has no itemSummary for.
                assert_eq!(p[0], json!(["videos", ["6001"], ITEM_FIELDS]));
                videos_answer(p)
            }
        });
        let page = t.cat.person(9_000_123).unwrap();
        assert_eq!(page.name, "Secret Person");
        assert_eq!(page.items.iter().map(|i| (i.id.as_str(), i.kind)).collect::<Vec<_>>(), [("6002", Kind::Movie), ("6001", Kind::Show)], "the order of the answer, no repeat");
        assert!(page.items.iter().all(|i| i.poster.is_some()));
        assert_eq!(page.items[0].title, "Summary Title", "from the itemSummary");
        assert_eq!(page.items[1].title, "Title 6001", "from the videos request");
        assert_eq!(t.posts(), 2);
        let log = t.logs.lock().unwrap().join("\n");
        assert!(log.contains("[catalog] person itemSummary titles=1 missing=1"), "{log}");
        assert!(log.contains("[catalog] person titles=2 name=yes") && !log.contains("Secret") && !log.contains("9000123"), "{log}");
        // No such person: an error, not an empty page.
        let t = fake(|_| ok(json!({"person": {}})));
        assert!(matches!(t.cat.person(5), Err(CatalogError::Parse(m)) if m.starts_with("person:")));
    }

    #[test]
    fn search_graphql_request_order_and_titles() {
        let term = "a&b+100% 中文";
        let t = fake_gql(
            move |b, h| {
                assert_eq!(b["operationName"], "SearchPageQueryResults");
                assert_eq!(b["extensions"]["persistedQuery"], json!({"id": "2904779b-8938-46ca-90c9-94a45527e40e", "version": 102}));
                assert_eq!(b["variables"]["searchTerm"], term, "term sent as is");
                assert_eq!(b["variables"]["pageSize"], 48);
                assert!(b["variables"]["endCursor"].is_null() && b["variables"].get("selectedSuggestionId").is_none());
                assert_eq!(b["variables"]["options"]["session"]["id"].as_str().unwrap().len(), 36);
                assert!(h.iter().any(|(k, v)| *k == "Content-Type" && v == "application/json"));
                assert!(h.iter().any(|(k, v)| *k == "Cookie" && v.contains(COOKIE_VAL)));
                assert!(!h.iter().any(|(k, _)| k.starts_with("X-Netflix.")), "no old X-Netflix.* headers");
                assert!(!h.iter().any(|(k, _)| k.contains("user.guid") || k.contains("nq.stack")), "no old headers");
                assert!(h.iter().any(|(k, v)| *k == "x-netflix.context.locales" && v == "zh-TW"));
                gql_answer(&[
                    ("PinotListSection", &[("Movie", json!(9999))]),
                    (
                        "PinotGallerySection",
                        &[
                            ("Show", json!(7003)),
                            ("Game", json!(8000)),
                            ("Movie", json!(7002)),
                            ("Show", json!(7003)),
                            ("Person", json!(8001)),
                            ("Movie", json!("7004")),
                        ],
                    ),
                ])
            },
            |p| {
                assert_eq!(p.len(), 2);
                assert_eq!(p[0], json!(["videos", ["7003", "7002", "7004"], ITEM_FIELDS]));
                assert_eq!(p[1], json!(["videos", ["7003", "7002", "7004"], "boxarts", "_665x375", "jpg"]));
                videos_answer(p)
            },
        );
        let page = t.cat.search(term, 0).unwrap();
        let got: Vec<(u64, Kind, &str)> = page.items.iter().map(|i| (i.id.parse().unwrap(), i.kind, i.title.as_str())).collect();
        assert_eq!(got, vec![(7003, Kind::Show, "Title 7003"), (7002, Kind::Movie, "Title 7002"), (7004, Kind::Movie, "Title 7004")]);
        assert!(page.items[0].poster.is_some());
        assert_eq!(page.next, None, "one page");
        assert_eq!(t.posts(), 2);
        let gql_body = t.bodies.lock().unwrap()[0].clone();
        assert!(!gql_body.contains(AUTH) && !gql_body.contains("authURL"), "{gql_body}");
        // Cached; other pages and empty terms send nothing.
        assert_eq!(t.cat.search(term, 0).unwrap(), page);
        assert!(t.cat.search(term, 45).unwrap().items.is_empty());
        assert!(t.cat.search("  ", 0).unwrap().items.is_empty());
        assert_eq!(t.posts(), 2);
    }

    #[test]
    fn search_graphql_limit_and_missing_videos() {
        let ids: Vec<(&str, Value)> = (1..=60).map(|i| ("Movie", json!(i))).collect();
        let t = fake_gql(
            move |_, _| gql_answer(&[("PinotGallerySection", &ids)]),
            |p| {
                let asked = p[0][1].as_array().unwrap();
                assert_eq!(asked.len(), 48, "SEARCH_MAX ids");
                // Netflix gives no entry for id 5.
                let mut r: Value = serde_json::from_str(&videos_answer(p).unwrap().1).unwrap();
                r["jsonGraph"]["videos"].as_object_mut().unwrap().remove("5");
                Ok((200, r.to_string()))
            },
        );
        let page = t.cat.search("many", 0).unwrap();
        assert_eq!(page.items.len(), 47);
        assert_eq!((page.items[3].id.as_str(), page.items[4].id.as_str()), ("4", "6"));
        let logs = t.logs.lock().unwrap().join("\n");
        assert!(logs.contains("[catalog] search: 1 of 48 ids without videos entry (graph keys: videos)"), "{logs}");
    }

    /// DEF-NF-WEB-ORDER-SEARCH: `Episode` entities stay in answer order when Falcor says show or
    /// movie, others are dropped; games are skipped. Logs have kind names and counts only.
    #[test]
    fn search_graphql_other_video_kinds() {
        let t = fake_gql(
            |_, _| {
                gql_answer(&[(
                    "PinotGallerySection",
                    &[
                        ("Episode", json!(7001)),
                        ("Game", json!(8000)),
                        ("Movie", json!(7002)),
                        ("Episode", json!(7003)),
                        ("Episode", json!(7005)),
                        ("Game", json!(8001)),
                        ("Episode", json!(7004)),
                    ],
                )])
            },
            |p| {
                let mut videos = serde_json::Map::new();
                for k in p[0][1].as_array().unwrap() {
                    let id: u64 = k.as_str().unwrap().parse().unwrap();
                    let kind = match id {
                        7001 => "show",
                        7003 => "movie",
                        7005 => "episode",
                        _ => "movie",
                    };
                    videos.insert(k.as_str().unwrap().into(), video(id, kind));
                }
                ok(json!({ "videos": videos }))
            },
        );
        let page = t.cat.search("ep", 0).unwrap();
        let got: Vec<(&str, Kind)> = page.items.iter().map(|i| (i.id.as_str(), i.kind)).collect();
        assert_eq!(got, vec![("7001", Kind::Show), ("7002", Kind::Movie), ("7003", Kind::Movie), ("7004", Kind::Movie)]);
        let logs = t.logs.lock().unwrap().join("\n");
        assert!(logs.contains("[catalog] search: skipped GraphQL kinds: Game=2"), "{logs}");
        assert!(logs.contains("[catalog] search: skipped Falcor kinds: episode=1"), "{logs}");
        for s in ["7005", "8000", "8001", "Title"] {
            assert!(!logs.contains(s), "{s} in {logs}");
        }
    }

    #[test]
    fn search_graphql_empty_and_errors() {
        // No sections: an empty page, no Falcor request.
        let t = fake_gql(|_, _| gql_answer(&[]), |_| panic!("no Falcor request"));
        let none = t.cat.search("zzqqxx123", 0).unwrap();
        assert!(none.items.is_empty() && none.next.is_none());
        assert_eq!(t.posts(), 1);
        // Only non-title entities: also empty.
        let t = fake_gql(|_, _| gql_answer(&[("PinotGallerySection", &[("Game", json!(1))])]), |_| panic!("no Falcor request"));
        assert!(t.cat.search("game", 0).unwrap().items.is_empty());

        // HTTP 400: an error with the code, no secret anywhere.
        let t = fake_gql(|_, _| Ok((400, format!("authURL={AUTH} NetflixId={COOKIE_VAL}"))), |_| panic!());
        let e = t.cat.search("x", 0).unwrap_err();
        assert_eq!(e, CatalogError::Api("search: GraphQL HTTP 400".into()));
        let text = format!("{e} {e:?} {}", t.logs.lock().unwrap().join("\n"));
        for s in [AUTH, COOKIE_VAL, "NetflixId", "GUID1"] {
            assert!(!text.contains(s), "{s} in {text}");
        }
        assert_eq!(t.sites.load(Ordering::SeqCst), 0);

        // GraphQL errors (for example an expired persisted query id): an error, not an empty page.
        let t = fake_gql(
            |_, _| {
                let b = json!({"errors": [{"message": format!("bad {AUTH}"), "extensions": {"code": "PERSISTED_QUERY_NOT_FOUND"}}], "data": null});
                Ok((200, b.to_string()))
            },
            |_| panic!(),
        );
        let e = t.cat.search("x", 0).unwrap_err();
        assert_eq!(e, CatalogError::Api("search: GraphQL error: PERSISTED_QUERY_NOT_FOUND".into()));
        assert!(!e.to_string().contains(AUTH));
        // Not JSON / no data.page: a parse error.
        let t = fake_gql(|_, _| Ok((200, "<html>".into())), |_| panic!());
        assert_eq!(t.cat.search("x", 0), Err(CatalogError::Parse("search: GraphQL response is not JSON".into())));
        // Nothing is cached after an error.
        assert_eq!(t.cat.search("x", 0), Err(CatalogError::Parse("search: GraphQL response is not JSON".into())));
        assert_eq!(t.posts(), 2);
    }

    #[test]
    fn search_graphql_404_refreshes_site_once() {
        let n = Arc::new(AtomicUsize::new(0));
        let sent = Arc::new(Mutex::new(Vec::new()));
        let s = sent.clone();
        let t = fake_gql(
            move |_, h| {
                s.lock().unwrap().extend(h.iter().map(|(_, v)| v.clone()));
                match n.fetch_add(1, Ordering::SeqCst) {
                    0 => Ok((404, String::new())),
                    _ => gql_answer(&[("PinotGallerySection", &[("Show", json!(11))])]),
                }
            },
            videos_answer,
        );
        assert_eq!(t.cat.search("x", 0).unwrap().items[0].id, "11");
        assert_eq!((t.posts(), t.sites.load(Ordering::SeqCst)), (3, 1));
        // The log has no header values (DEF-NF-WEB-ORDER-SEARCH Redo acceptance 1).
        let logs = t.logs.lock().unwrap().join("\n");
        assert!(logs.contains("GraphQL HTTP 404"), "{logs}");
        let sent = sent.lock().unwrap();
        assert!(sent.len() >= 30);
        for v in sent.iter().filter(|v| v.len() >= 5) {
            assert!(!logs.contains(v.as_str()), "header value in log: {logs}");
        }
        // 401 twice: one refresh, then the error.
        let t = fake_gql(|_, _| Ok((401, String::new())), |_| panic!());
        assert_eq!(t.cat.search("x", 0), Err(CatalogError::Api("search: GraphQL HTTP 401".into())));
        assert_eq!((t.posts(), t.sites.load(Ordering::SeqCst)), (2, 1));
        // Connection errors: 3 retries, then Network.
        let t = fake_gql(|_, _| Err("catalog request failed".into()), |_| panic!());
        assert_eq!(t.cat.search("x", 0), Err(CatalogError::Network));
        assert_eq!(t.posts(), 4);
    }

    /// A graph of the 最新熱門 page: `n` rows from rank `first` of loco `LATEST_LOCO`, 2 titles each.
    const LATEST_LOCO: &str = "NES_0123456789ABCDEFGHIJKLMNOPQRST_p_1234567890123";
    fn latest_graph(first: usize, n: usize) -> Value {
        let (mut loco, mut lists, mut videos) = (serde_json::Map::new(), serde_json::Map::new(), serde_json::Map::new());
        for r in first..first + n {
            let ids = [5000 + r as u64 * 10, 5001 + r as u64 * 10];
            let entries: serde_json::Map<String, Value> = ids.iter().enumerate().map(|(i, id)| (i.to_string(), json!({"$type": "ref", "value": ["videos", id.to_string()]}))).collect();
            lists.insert(format!("L{r}"), json!({"componentSummary": atom(json!({"context": "comingSoon", "displayName": format!("row{r}")})), "page": {"0": entries}}));
            loco.insert(r.to_string(), json!({"$type": "ref", "value": ["lists", format!("L{r}")]}));
            for id in ids {
                videos.insert(id.to_string(), json!({"itemSummary": atom(json!({"title": format!("t{id}"), "type": "show", "boxArt": {"url": format!("https://img.invalid/{id}.jpg"), "width": 665, "height": 375}}))}));
            }
        }
        json!({"lolomoByCategory": {"comingSoon": {"$type": "ref", "value": ["locos", LATEST_LOCO]}}, "locos": {LATEST_LOCO: loco}, "lists": lists, "videos": videos})
    }

    /// UX-NAV-NEW (REQ-UX-060 (2), AC (4)): the page is one GET of `/latest`; its first 4 rows come
    /// from the page and send no Falcor request. The next rows are one Falcor request with the 3
    /// paths of the web page, sent when `more` is asked for; no `CLCSInterstitialLolomo`. Logs
    /// have counts only.
    #[test]
    fn latest_page_reads_the_page_then_one_falcor_request() {
        use crate::service::{NavPage, Source};
        let t = fake_gql(
            |_, _| panic!("no GraphQL request: the interstitial lolomo is not sent"),
            |p| {
                assert_eq!(p, netflix_latest::more_paths(LATEST_LOCO), "the 3 paths of the web page");
                ok(latest_graph(4, 2))
            },
        );
        // 6 rows in the page: the page uses 4.
        *t.page.lock().unwrap() = Some(format!("<script>netflix.falcorCache = {};</script>", latest_graph(0, 6)));
        let f = Source::feed(&t.cat, NavPage::New, 10, 20).unwrap();
        assert_eq!((t.browses.load(Ordering::SeqCst), t.posts()), (1, 0), "one GET, no Falcor request for rows 0 to 3");
        assert!(f.genres.is_empty() && f.page.home.billboard.is_none(), "no 類型 menu and no billboard");
        assert_eq!(f.page.home.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["row0", "row1", "row2", "row3"]);
        let more = f.page.more.expect("the loco is the cursor");
        let g = Source::genre_more(&t.cat, &more, 10, 20).unwrap();
        assert_eq!(t.posts(), 1, "one Falcor request for the rest");
        assert_eq!(g.home.rows.iter().map(|r| (r.rank, r.name.as_str())).collect::<Vec<_>>(), [(4, "row4"), (5, "row5")]);
        assert!(g.more.is_none(), "the request has the ranks 4 to 50: nothing after it");
        let body = t.bodies.lock().unwrap().join("\n");
        assert!(!body.contains("CLCSInterstitialLolomo") && body.contains("locos"), "{body}");
        let logs = t.logs.lock().unwrap().join("\n");
        assert!(logs.contains("latest page rows=4 more=yes") && logs.contains("latest rows=2"), "{logs}");
        assert!(!logs.contains("row0") && !logs.contains("5000") && !logs.contains("NES_"), "{logs}");
    }

    /// A graph of the 按照語言瀏覽 page: the genre `LANG_CURRENT` with `n` cards in `su`, and the 3 kind
    /// genres with 2 languages each, the 2nd without a name.
    const LANG_CURRENT: u64 = 107548;
    const LANG_KINDS: [u64; 3] = [81555714, 81586477, 81586478];
    fn lang_graph(n: usize) -> Value {
        let entries: serde_json::Map<String, Value> = (0..n).map(|i| (i.to_string(), rf(json!(["videos", (6000 + i).to_string()])))).collect();
        let videos: serde_json::Map<String, Value> = (0..n).map(|i| ((6000 + i).to_string(), json!({"itemSummary": atom(json!({"title": format!("t{i}"), "type": "movie", "boxArt": {"url": format!("https://img.invalid/{i}.jpg"), "width": 665, "height": 375}}))}))).collect();
        let mut genres = serde_json::Map::new();
        genres.insert(LANG_CURRENT.to_string(), json!({"id": atom(json!(LANG_CURRENT)), "su": entries}));
        for (k, id) in LANG_KINDS.iter().enumerate() {
            let base = 90000000 + k as u64 * 100;
            genres.insert(id.to_string(), json!({"subgenres": {"0": {"id": atom(json!(base)), "name": atom(json!(format!("lang{k}a"))), "languageCode": atom(json!("ja"))}, "1": {"id": atom(json!(base + 1)), "name": {"$type": "atom"}}}}));
        }
        json!({"genres": genres, "videos": videos})
    }

    /// UX-NAV-LANG (REQ-UX-060 (3), AC (2), (3)): the page is one GET of `/browse/original-audio`;
    /// the 2 menus and the first cards come from its `falcorCache`, no other request (a menu opens
    /// with no request). A pick is one Falcor request with the `path` values of the web page for
    /// the option's genre; the next cards are one request for the cards after the loaded ones.
    #[test]
    fn languages_page_reads_the_page_then_one_falcor_request_for_each_pick() {
        use crate::service::{NavPage, Source};
        let t = fake_gql(
            |_, _| panic!("no GraphQL request"),
            |p| {
                let paths = serde_json::to_string(p).unwrap();
                if paths.contains("\"to\":48") {
                    assert_eq!(p, netflix_lang::paths(90000001, 0), "a pick: the first 49 cards with the fields of the genre");
                    ok(json!({"genres": {"90000001": {"su": {"0": rf(json!(["videos", "7000"]))}}}, "videos": {"7000": {"itemSummary": atom(json!({"title": "x", "type": "movie", "boxArt": {"url": "https://img.invalid/x.jpg", "width": 665, "height": 375}}))}}}))
                } else {
                    assert_eq!(p, netflix_lang::paths(LANG_CURRENT, 49), "the next cards: from the number loaded");
                    ok(json!({"genres": {LANG_CURRENT.to_string(): {"su": {}}}}))
                }
            },
        );
        *t.page.lock().unwrap() = Some(format!("<script>netflix.falcorCache = {};</script>", lang_graph(49)));
        let f = Source::feed(&t.cat, NavPage::Languages, 10, 20).unwrap();
        assert_eq!((t.browses.load(Ordering::SeqCst), t.posts()), (1, 0), "one GET, no Falcor request for the page");
        let lang = f.lang.expect("the grid page");
        assert_eq!(lang.items.len(), 49);
        assert_eq!(lang.kinds.iter().map(|k| (k.id, k.languages.len())).collect::<Vec<_>>(), [(LANG_KINDS[0], 1), (LANG_KINDS[1], 1), (LANG_KINDS[2], 1)], "the unnamed language is not listed");
        assert!(f.page.home.rows.is_empty() && f.genres.is_empty() && f.page.home.billboard.is_none());
        let more = f.page.more.expect("49 cards: there may be more");
        assert_eq!(netflix_lang::parse_cursor(&more), Some((LANG_CURRENT, 49)));
        // A pick of a language: one request, the genre is the option's id.
        let g = Source::genre_more(&t.cat, &netflix_lang::cursor(90000001, 0), 10, 20).unwrap();
        assert_eq!(t.posts(), 1);
        assert_eq!(g.home.rows.iter().map(|r| r.items.len()).sum::<usize>(), 1);
        assert!(g.more.is_none(), "fewer cards than asked for: the end of the list");
        // The cards after the first 49: one request, an empty answer.
        let g = Source::genre_more(&t.cat, &more, 10, 20).unwrap();
        assert_eq!(t.posts(), 2);
        assert!(g.home.rows.is_empty() && g.more.is_none());
        let logs = t.logs.lock().unwrap().join("\n");
        assert!(logs.contains("languages page items=49 kinds=3 options=3") && logs.contains("languages items=1 from=0"), "{logs}");
        assert!(!logs.contains("lang0a") && !logs.contains("t0") && !logs.contains("107548") && !logs.contains("90000001"), "counts only: {logs}");
    }

    /// A page without a readable cache is an error (the page shows its error); a page without
    /// genres has no menus and no cards.
    #[test]
    fn languages_page_errors() {
        use crate::service::{NavPage, Source};
        let t = fake(|_| panic!("no request"));
        *t.page.lock().unwrap() = Some("<html>no cache</html>".into());
        assert!(matches!(Source::feed(&t.cat, NavPage::Languages, 10, 20), Err(service::PageError::Failed(CatalogError::Parse(_)))));
        *t.page.lock().unwrap() = Some("<script>netflix.falcorCache = {\"genres\":{}};</script>".into());
        let f = Source::feed(&t.cat, NavPage::Languages, 10, 20).unwrap();
        let lang = f.lang.unwrap();
        assert!(lang.items.is_empty() && lang.kinds.is_empty() && f.page.more.is_none());
    }

    /// A page without a readable cache, and a page that is not 200, are errors (the page shows
    /// its error), not empty rows.
    #[test]
    fn latest_page_errors() {
        use crate::service::{NavPage, Source};
        let t = fake(|_| panic!("no request"));
        *t.page.lock().unwrap() = Some("<html>no cache</html>".into());
        assert!(matches!(Source::feed(&t.cat, NavPage::New, 10, 20), Err(service::PageError::Failed(CatalogError::Parse(_)))));
        // No `comingSoon`: a page without rows and without `more`.
        *t.page.lock().unwrap() = Some("<script>netflix.falcorCache = {\"locos\":{}};</script>".into());
        let f = Source::feed(&t.cat, NavPage::New, 10, 20).unwrap();
        assert!(f.page.home.rows.is_empty() && f.page.more.is_none());
    }

    #[test]
    fn continue_watching_row() {
        let t = fake(|p| {
            if is_home(p) {
                assert_eq!(p[2][2], json!({"from": 0, "to": 0}), "structure only, 1 item per row");
                return ok(home_graph(HOME1));
            }
            assert_eq!(first_list(p).as_deref(), Some("L-CW"));
            ok(row_graph("L-CW", 0, 3))
        });
        let cw = t.cat.continue_watching().unwrap().unwrap();
        assert_eq!((cw.rank, cw.context.as_str(), cw.id.generation), (1, "continueWatching", 1));
        assert_eq!(cw.items.len(), 3);
        // It carries a RowId: paging works on it.
        assert!(t.cat.row(&cw.id, 0).is_ok());
        assert_eq!(t.posts(), 2);
        // A profile without the row.
        let t2 = fake(|_| ok(home_graph(&[L("L-POP", "popularTitles", "Popular", 3)])));
        assert_eq!(t2.cat.continue_watching().unwrap(), None);
    }

    /// UX-NAV-MY: 我的清單 is the `queue` row of the home, the same data: no request after the
    /// home, items in the home order.
    #[test]
    fn my_list_is_home_queue_row() {
        use crate::service::{NavPage, PageError, Source};
        const LISTS: &[L] = &[
            L("L-CW", "continueWatching", "Continue", 3),
            L("L-MY", "queue", "My List", 2),
            L("L-POP", "popularTitles", "Popular", 30),
        ];
        let t = fake(|p| {
            assert!(is_home(p), "only the home is asked for");
            ok(home_graph(LISTS))
        });
        assert_eq!(Source::pages(&t.cat), [NavPage::Shows, NavPage::Movies, NavPage::New, NavPage::My, NavPage::Languages]);
        assert_eq!(t.posts(), 0, "pages sends no request");
        let home = Source::home(&t.cat, 10, 20).unwrap();
        assert_eq!(t.posts(), 1);
        let my = Source::page(&t.cat, NavPage::My, 10, 20).unwrap();
        assert_eq!(t.posts(), 1, "the page uses the home data");
        assert_eq!(my.generation, home.generation);
        assert_eq!(my.billboard, None);
        assert_eq!(my.rows, [home.rows[1].clone()]);
        let ids: Vec<&str> = my.rows[0].items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["2000", "2001"], "the order of the home row");
        // Paging the row is paging the home row (same RowId).
        assert_eq!(my.rows[0].id, RowId { generation: 1, list_id: "L-MY".into() });
        for k in [NavPage::Shows, NavPage::Movies, NavPage::New, NavPage::Languages] {
            assert_eq!(Source::page(&t.cat, k, 10, 20), Err(PageError::Unsupported));
        }
        assert_eq!(t.posts(), 1);
    }

    /// UX-NAV-MY: no `queue` row (an empty list is left out of the home): an empty page, no error.
    #[test]
    fn my_list_without_queue_row_is_empty() {
        use crate::service::{NavPage, Source};
        let t = fake(|_| ok(home_graph(HOME1)));
        let home = t.cat.home(10, 20).unwrap();
        let my = Source::page(&t.cat, NavPage::My, 10, 20).unwrap();
        assert!(my.rows.is_empty());
        assert_eq!(my.generation, home.generation);
        assert_eq!(t.posts(), 1);
    }

    /// UX-NAV-MY: without a fresh home the page fetches the home (one request, the same kind),
    /// and the home after it comes from the cache.
    #[test]
    fn my_list_fetches_home_when_not_cached() {
        use crate::service::{NavPage, Source};
        const LISTS: &[L] = &[L("L-MY", "queue", "My List", 2), L("L-POP", "popularTitles", "Popular", 30)];
        let t = fake(|p| {
            assert!(is_home(p));
            ok(home_graph(LISTS))
        });
        let my = Source::page(&t.cat, NavPage::My, 10, 20).unwrap();
        assert_eq!(t.posts(), 1);
        assert_eq!((my.rows.len(), my.rows[0].context.as_str(), my.rows[0].items.len()), (1, "queue", 2));
        t.cat.home(10, 20).unwrap();
        assert_eq!(t.posts(), 1);
        // An old home is fetched again: a new generation.
        t.advance(TTL_HOME);
        let again = Source::page(&t.cat, NavPage::My, 10, 20).unwrap();
        assert_eq!((t.posts(), again.generation), (2, 2));
    }

    /// UX-NAV-MY: a queue row past the rows with items gets its items as `home` fills rows.
    #[test]
    fn my_list_far_row_filled_once() {
        use crate::service::{NavPage, Source};
        const LISTS: &[L] = &[
            L("L-A", "genre", "A", 5),
            L("L-B", "genre", "B", 5),
            L("L-C", "genre", "C", 5),
            L("L-MY", "queue", "My List", 5),
        ];
        let t = fake(|p| {
            if is_home(p) {
                return ok(home_graph(LISTS));
            }
            assert_eq!(first_list(p).as_deref(), Some("L-MY"), "only the queue row lacks items");
            ok(row_graph("L-MY", 0, 3))
        });
        t.cat.home(1, 3).unwrap();
        assert_eq!(t.posts(), 1);
        let my = Source::page(&t.cat, NavPage::My, 1, 3).unwrap();
        assert_eq!(t.posts(), 2);
        assert_eq!(my.rows[0].items.len(), 3);
        Source::page(&t.cat, NavPage::My, 1, 3).unwrap();
        assert_eq!(t.posts(), 2, "filled once");
    }

    /// Server whose home is regenerated on each home request (list ids "L-POP-N", "L-NEW-N").
    /// Lists of an older server home answer with a sentinel. The counter lets a test regenerate it.
    fn rotating() -> (T, Arc<AtomicUsize>) {
        let n = Arc::new(AtomicUsize::new(0));
        let server = n.clone();
        let t = fake(move |p| {
            if is_home(p) {
                let k = n.fetch_add(1, Ordering::SeqCst) + 1;
                let pop: &'static str = Box::leak(format!("L-POP-{k}").into_boxed_str());
                let new: &'static str = Box::leak(format!("L-NEW-{k}").into_boxed_str());
                return ok(home_graph(&[L(pop, "popularTitles", "Popular", 30), L(new, "newRelease", "New", 30)]));
            }
            let list = first_list(p).unwrap();
            if list.ends_with(&format!("-{}", n.load(Ordering::SeqCst))) {
                ok(row_graph(&list, p[0][2]["from"].as_u64().unwrap() as usize, 45))
            } else {
                ok(json!({"lists": {list: {"$type": "sentinel"}}}))
            }
        });
        (t, server)
    }

    #[test]
    fn stale_rule1_older_generation_no_request() {
        let (t, _) = rotating();
        let h1 = t.cat.home(2, 2).unwrap();
        t.advance(TTL_HOME);
        let h2 = t.cat.home(2, 2).unwrap();
        assert_eq!((h1.generation, h2.generation), (1, 2), "rule 3: older than 10 min -> new generation");
        let before = t.posts();
        assert_eq!(t.cat.row(&h1.rows[0].id, 0), Err(CatalogError::StaleRow));
        assert_eq!(t.posts(), before, "rule 1 sends nothing");
        assert!(t.cat.row(&h2.rows[0].id, 0).is_ok());
    }

    #[test]
    fn stale_rule2_missing_or_sentinel_drops_home() {
        for missing in [true, false] {
            let t = fake(move |p| {
                if is_home(p) {
                    return ok(home_graph(HOME1));
                }
                if missing { ok(json!({"lists": {}})) } else { ok(json!({"lists": {"L-POP": {"$type": "sentinel"}}})) }
            });
            let h = t.cat.home(3, 2).unwrap();
            t.cat.home(3, 2).unwrap();
            assert_eq!(t.posts(), 1, "rule 3: cached within 10 min");
            assert_eq!(t.cat.row(&h.rows[1].id, 0), Err(CatalogError::StaleRow), "missing={missing}");
            let h2 = t.cat.home(3, 2).unwrap();
            assert_eq!(t.posts(), 3, "rule 2: the next home sends a request");
            assert_eq!(h2.generation, 2);
        }
    }

    #[test]
    fn stale_rules4_5_6_row_op() {
        // Rule 4: same context and name in the new home, same `from`.
        let (t, server) = rotating();
        let h1 = t.cat.home(2, 2).unwrap();
        server.fetch_add(1, Ordering::SeqCst); // the server regenerates its home: our list ids expire
        let old = h1.rows[1].clone();
        let posts = t.posts();
        match t.cat.row_op(&old, 45, 2, 2).unwrap() {
            RowOutcome::Refreshed { home, index, matched, page } => {
                assert!(matched);
                assert_eq!(home.generation, 2);
                assert_eq!(home.rows[index].id.list_id, "L-NEW-3");
                assert_eq!(page.items[0].id, "5045", "same from");
            }
            o => panic!("{o:?}"),
        }
        assert_eq!(t.posts(), posts + 3, "stale row + home + row");

        // Rule 5: no match -> first row from 0.
        let gone = Row { name: "Gone".into(), id: RowId { generation: 2, list_id: "L-OLD".into() }, ..old.clone() };
        match t.cat.row_op(&gone, 45, 2, 2).unwrap() {
            RowOutcome::Refreshed { home, index, matched, page } => {
                assert!(!matched);
                assert_eq!(index, 0);
                assert_eq!(home.rows[0].id.list_id, "L-POP-4");
                assert_eq!(page.items[0].id, "5000", "from 0");
            }
            o => panic!("{o:?}"),
        }

        // Rule 6: the new home's row is stale too -> StaleRow, one home fetch only.
        let t = fake(|p| if is_home(p) { ok(home_graph(HOME1)) } else { ok(json!({"lists": {}})) });
        let h = t.cat.home(3, 2).unwrap();
        assert_eq!(t.cat.row_op(&h.rows[1], 0, 3, 2), Err(CatalogError::StaleRow));
        assert_eq!(t.posts(), 4, "home, row, home again, row: then stop");
    }

    #[test]
    fn match_row_closest_rank() {
        let row = |rank: usize, ctx: &str, name: &str| Row {
            rank,
            id: RowId { generation: 1, list_id: format!("L{rank}") },
            context: ctx.into(),
            name: name.into(),
            length: 1,
            items: Vec::new(),
        };
        let home = Home {
            generation: 2,
            rows: vec![row(0, "genre", "Drama"), row(3, "genre", "Comedy"), row(6, "genre", "Drama"), row(9, "genre", "Drama")],
            billboard: None,
        };
        assert_eq!(match_row(&home, &row(7, "genre", "Drama")), Some(2));
        assert_eq!(match_row(&home, &row(1, "genre", "Drama")), Some(0));
        assert_eq!(match_row(&home, &row(9, "genre", "Drama")), Some(3));
        assert_eq!(match_row(&home, &row(3, "topTen", "Comedy")), None);
    }

    #[test]
    fn concurrent_home_calls_share_one_fetch() {
        let t = Arc::new(fake(|p| {
            assert!(is_home(p));
            std::thread::sleep(Duration::from_millis(5));
            ok(home_graph(HOME1))
        }));
        for round in 1..=50u64 {
            // Drop the cache (as rule 2 does): the next home calls must fetch once together.
            t.cat.lock().home = None;
            let start = Arc::new(std::sync::Barrier::new(8));
            let hs: Vec<_> = (0..8)
                .map(|_| {
                    let (t, start) = (t.clone(), start.clone());
                    std::thread::spawn(move || {
                        start.wait();
                        t.cat.home(3, 2).unwrap().generation
                    })
                })
                .collect();
            let gens: Vec<u64> = hs.into_iter().map(|h| h.join().unwrap()).collect();
            assert_eq!(gens, vec![round; 8], "round {round}: generation goes up by 1");
            assert_eq!(t.posts() as u64, round, "round {round}: one home request");
        }
    }

    #[test]
    fn home_after_panic_in_fetch_does_not_hang() {
        let n = Arc::new(AtomicUsize::new(0));
        let t = Arc::new(fake(move |_| {
            if n.fetch_add(1, Ordering::SeqCst) == 0 {
                panic!("fake HTTP panic");
            }
            ok(home_graph(HOME1))
        }));
        let t1 = t.clone();
        assert!(std::thread::spawn(move || t1.cat.home(3, 2)).join().is_err(), "first fetch panics");
        assert!(!t.cat.lock().home_busy, "busy flag cleared by the guard");
        let (tx, rx) = std::sync::mpsc::channel();
        let t2 = t.clone();
        std::thread::spawn(move || tx.send(t2.cat.home(3, 2).map(|h| h.generation)).unwrap());
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).expect("home() hangs after a panic"), Ok(1));
        // A panic in the fill request (second busy section) is cleared the same way.
        let n = Arc::new(AtomicUsize::new(0));
        let t = Arc::new(fake(move |p| {
            if is_home(p) {
                return ok(home_graph(HOME1));
            }
            if n.fetch_add(1, Ordering::SeqCst) == 0 {
                panic!("fake HTTP panic in fill");
            }
            ok(row_graph(&first_list(p).unwrap(), 0, 2))
        }));
        t.cat.home(3, 2).unwrap();
        t.cat.invalidate_after_play(1);
        let t1 = t.clone();
        assert!(std::thread::spawn(move || t1.cat.home(3, 2)).join().is_err());
        let (tx, rx) = std::sync::mpsc::channel();
        let t2 = t.clone();
        std::thread::spawn(move || tx.send(t2.cat.home(3, 2).map(|h| h.rows[0].items.len())).unwrap());
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).expect("home() hangs after a fill panic"), Ok(2));
    }

    #[test]
    fn stale_answer_of_older_generation_keeps_newer_home() {
        let t = Arc::new(fake(|p| {
            if is_home(p) {
                return ok(home_graph(HOME1));
            }
            std::thread::sleep(Duration::from_millis(300));
            ok(json!({"lists": {}}))
        }));
        let h1 = t.cat.home(3, 2).unwrap();
        let t1 = t.clone();
        let id = h1.rows[1].id.clone();
        let slow = std::thread::spawn(move || t1.cat.row(&id, 0));
        std::thread::sleep(Duration::from_millis(100));
        // While the row request runs, the home is fetched again (generation 2).
        t.cat.lock().home = None;
        assert_eq!(t.cat.home(3, 2).unwrap().generation, 2);
        assert_eq!(slow.join().unwrap(), Err(CatalogError::StaleRow));
        let posts = t.posts();
        assert_eq!(posts, 3, "home, row, home");
        let h3 = t.cat.home(3, 2).unwrap();
        assert_eq!((h3.generation, t.posts()), (2, posts), "generation 2 home kept: no request");
    }

    #[test]
    fn page_from_overflow_gives_empty_page() {
        let t = fake(|p| if is_home(p) { ok(home_graph(HOME1)) } else { panic!("no request expected: {p:?}") });
        let h = t.cat.home(3, 2).unwrap();
        assert_eq!(t.cat.row(&h.rows[1].id, u32::MAX - 10), Ok(Page { items: Vec::new(), next: None }));
        assert_eq!(t.cat.episodes(22222221, u32::MAX), Ok(Page { items: Vec::new(), next: None }));
        assert_eq!(t.posts(), 1);
        // Last full page below the limit: no `next` past u32::MAX.
        let t = fake(|p| ok(row_graph("L-X", p[0][2]["from"].as_u64().unwrap() as usize, 45)));
        let from = u32::MAX - (PAGE - 1); // to = u32::MAX: a full page, but from + 45 overflows
        assert_eq!(t.cat.row(&RowId { generation: 0, list_id: "L-X".into() }, from).unwrap().next, None);
    }

    #[test]
    fn cache_ttl_with_clock() {
        let t = fake_gql(|_, _| gql_answer(&[]), |_| ok(json!({"videos": {"11111111": {"title": atom(json!("x"))}}})));
        t.cat.details(11111111).unwrap();
        t.advance(TTL_DETAILS - Duration::from_secs(1));
        t.cat.details(11111111).unwrap();
        assert_eq!(t.posts(), 1, "details cached for 60 min");
        t.advance(Duration::from_secs(1));
        t.cat.details(11111111).unwrap();
        assert_eq!(t.posts(), 2, "expired after 60 min");
        t.cat.search("abc", 0).unwrap();
        t.advance(TTL_SEARCH - Duration::from_secs(1));
        t.cat.search("abc", 0).unwrap();
        assert_eq!(t.posts(), 3, "search cached for 15 min");
        t.advance(Duration::from_secs(1));
        t.cat.search("abc", 0).unwrap();
        assert_eq!(t.posts(), 4);
        // After play: details of the title are read again.
        t.cat.invalidate_after_play(11111111);
        t.cat.details(11111111).unwrap();
        assert_eq!(t.posts(), 5);
    }

    #[test]
    fn invalidate_after_play_refills_continue_watching() {
        let t = fake(|p| if is_home(p) { ok(home_graph(HOME1)) } else { ok(row_graph(&first_list(p).unwrap(), 0, 2)) });
        let h = t.cat.home(3, 2).unwrap();
        t.cat.invalidate_after_play(2000);
        let h2 = t.cat.home(3, 2).unwrap();
        assert_eq!(h2.generation, h.generation, "same list ids stay valid");
        assert_eq!(h2.rows[0].items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["5000", "5001"]);
        assert_eq!(t.posts(), 2, "home + continueWatching refill");
    }

    /// The not-logged-in message names the login command of the service (Netflix unchanged).
    #[test]
    fn not_logged_in_message() {
        let e = CatalogError::NotLoggedIn(service::ServiceId::Netflix.name());
        assert_eq!(e.to_string(), "catalog: not logged in (run `omniplay login netflix`)");
    }

    #[test]
    fn errors_and_logs_leak_nothing() {
        let secret_body = format!(
            "{{\"status\":\"error\",\"message\":\"authURL={AUTH} NetflixId={COOKIE_VAL} SecureNetflixId={COOKIE_VAL}\"}}"
        );
        let answers: Vec<Result<(u16, String), String>> = vec![
            Ok((200, secret_body.clone())),
            Ok((200, format!("<html>NetflixId={COOKIE_VAL} {AUTH}</html>"))),
            Ok((500, String::new())),
            Ok((200, format!("{{\"value\":\"{AUTH}\"}}"))),
        ];
        for a in answers {
            let a2 = a.clone();
            let t = fake(move |_| a2.clone());
            let e = t.cat.details(1).unwrap_err();
            let text = format!("{e} {e:?} {}", t.logs.lock().unwrap().join("\n"));
            for s in [AUTH, COOKIE_VAL, "NetflixId", "QSECRET"] {
                assert!(!text.contains(s), "{s} in {text:?} for {a:?}");
            }
        }
        // Connection errors: retries are logged without values; image query strings are not printed.
        let t = fake(|_| Err("catalog request failed".into()));
        assert_eq!(t.cat.home(1, 1), Err(CatalogError::Network));
        let logs = t.logs.lock().unwrap().clone();
        assert_eq!(logs.len(), 5, "{logs:?}");
        assert_eq!(logs[0], "[catalog] pinot failed: no reactContext; using loco");
        let logs = &logs[1..];
        assert!(logs[0].contains("retry 1/3") && logs[2].contains("retry 3/3") && logs[3].contains("giving up"));
        assert_eq!(t.posts(), 4, "1 attempt + 3 retries");
        let text = logs.join("\n");
        assert!(!text.contains(AUTH) && !text.contains(COOKIE_VAL));
    }

    #[test]
    fn http_404_refreshes_site_once() {
        let n = Arc::new(AtomicUsize::new(0));
        let t = fake(move |_| match n.fetch_add(1, Ordering::SeqCst) {
            0 => Ok((404, String::new())),
            _ => ok(json!({"videos": {"1": {"title": atom(json!("x"))}}})),
        });
        assert_eq!(t.cat.details(1).unwrap().title, "x");
        assert_eq!((t.posts(), t.sites.load(Ordering::SeqCst)), (2, 1));
        assert_eq!(msl::read_site(&t.shared).build_identifier, "v2", "shared Site replaced");
        // 401 twice: one refresh, then the error.
        let t = fake(|_| Ok((401, String::new())));
        assert_eq!(t.cat.details(1), Err(CatalogError::Api("details: HTTP 401".into())));
        assert_eq!((t.posts(), t.sites.load(Ordering::SeqCst)), (2, 1));
    }

    // ---- local fake shakti over TCP ----

    fn read_request(s: &mut std::net::TcpStream) -> (String, String) {
        let mut buf = Vec::new();
        let mut b = [0u8; 1];
        while !buf.ends_with(b"\r\n\r\n") {
            if s.read(&mut b).unwrap() == 0 {
                break;
            }
            buf.push(b[0]);
        }
        let head = String::from_utf8_lossy(&buf).to_string();
        let len = head
            .lines()
            .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap()))
            .unwrap_or(0);
        let mut body = vec![0u8; len];
        s.read_exact(&mut body).unwrap();
        let line = head.lines().next().unwrap_or_default().to_string();
        (line, String::from_utf8_lossy(&body).to_string())
    }

    fn browse_html(api: &str) -> String {
        let ctx = json!({"models": {
            "userInfo": {"data": {"membershipStatus": "CURRENT_MEMBER", "authURL": AUTH, "userGuid": "GUID1"}},
            "services": {"data": {"memberapi": api}},
            "esnAccessor": {"data": {"esn": "NFCDCH-02-X"}},
            "serverDefs": {"data": {"BUILD_IDENTIFIER": "v2"}},
        }});
        format!("<html><script>netflix.reactContext = {ctx};</script></html>")
    }

    #[test]
    fn local_server_404_then_browse_then_200() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let api = format!("{base}/api");
        let api2 = api.clone();
        let server = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for i in 0..3 {
                let (mut s, _) = l.accept().unwrap();
                let (line, body) = read_request(&mut s);
                let (code, text) = match i {
                    0 => (404, "not here".to_string()),
                    1 => (200, browse_html(&api2)),
                    _ => (200, json!({"jsonGraph": {"videos": {"11111111": {"title": atom(json!("ok"))}}}}).to_string()),
                };
                write!(s, "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()).unwrap();
                seen.push((line.split(' ').take(2).collect::<Vec<_>>().join(" "), body.contains("authURL=")));
            }
            seen
        });
        let shared = msl::shared(site(&api, "v1"));
        let http = UreqHttp { agent: msl::http_agent(Duration::from_secs(5)), browse_url: format!("{base}/browse"), cookies: cookies() };
        let logs = Arc::new(Mutex::new(Vec::new()));
        let l2 = logs.clone();
        let cat = Catalog::with_parts(
            cookies(),
            shared.clone(),
            Box::new(http),
            Arc::new(Instant::now),
            Arc::new(move |m| l2.lock().unwrap().push(m.to_string())),
            vec![Duration::from_millis(10); 3],
        );
        assert_eq!(cat.details(11111111).unwrap().title, "ok");
        let seen = server.join().unwrap();
        let q = format!("/api/pathEvaluator?{QUERY}");
        assert_eq!(
            seen,
            vec![(format!("POST {q}"), true), ("GET /browse".to_string(), false), (format!("POST {q}"), true)]
        );
        assert_eq!(msl::read_site(&shared).build_identifier, "v2");
        assert_eq!(
            logs.lock().unwrap().clone(),
            vec![
                "[catalog] details: HTTP 404, reading /browse again".to_string(),
                "[catalog] details extra keys maturity=- delivery=- label=no".to_string(),
            ]
        );
    }

    /// DEF-NF-COOKIE-ROTATE: a shakti and a `/browse` reply replace the session cookies.
    #[test]
    fn replies_rotate_the_session_cookies() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            for i in 1..=2 {
                let (mut s, _) = l.accept().unwrap();
                read_request(&mut s);
                write!(s, "HTTP/1.1 200 X\r\nSet-Cookie: NetflixId=FAKE-ROT-{i}; Path=/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            }
        });
        let c = cookies();
        let http = UreqHttp { agent: msl::http_agent(Duration::from_secs(5)), browse_url: format!("{base}/browse"), cookies: c.clone() };
        http.post(&format!("{base}/api/pathEvaluator?x=1"), &[("Cookie", c.header())], "a=b").unwrap();
        assert_eq!(c.netflix_id(), "FAKE-ROT-1");
        http.browse(&c).unwrap();
        assert_eq!(c.netflix_id(), "FAKE-ROT-2");
        server.join().unwrap();
    }

    #[test]
    fn local_server_connection_errors_give_network() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let api = format!("http://{}/api", l.local_addr().unwrap());
        let accepts = Arc::new(AtomicUsize::new(0));
        let a = accepts.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                a.fetch_add(1, Ordering::SeqCst);
                drop(s); // close without an answer
            }
        });
        let http = UreqHttp { agent: msl::http_agent(Duration::from_secs(2)), browse_url: "http://127.0.0.1:9/browse".into(), cookies: cookies() };
        let logs = Arc::new(Mutex::new(Vec::new()));
        let l2 = logs.clone();
        let cat = Catalog::with_parts(
            cookies(),
            msl::shared(site(&api, "v1")),
            Box::new(http),
            Arc::new(Instant::now),
            Arc::new(move |m| l2.lock().unwrap().push(m.to_string())),
            vec![Duration::from_millis(20), Duration::from_millis(40), Duration::from_millis(80)],
        );
        let t0 = Instant::now();
        assert_eq!(cat.details(1), Err(CatalogError::Network));
        let dt = t0.elapsed();
        assert_eq!(accepts.load(Ordering::SeqCst), 4, "1 attempt + 3 retries");
        // The home: `/browse` (the Pinot page) is not reachable either: Network, no `loco`.
        assert_eq!(cat.home(1, 1), Err(CatalogError::Network));
        assert_eq!(accepts.load(Ordering::SeqCst), 4, "no loco request after a /browse connection error");
        assert!(dt >= Duration::from_millis(140), "waits 20+40+80 ms: {dt:?}");
        let logs = logs.lock().unwrap().clone();
        eprintln!("{logs:#?}");
        assert_eq!(logs.iter().filter(|l| l.contains("details:") && l.contains("retry")).count(), 3);
        assert_eq!(logs.iter().filter(|l| l.contains("home page:") && l.contains("retry")).count(), 3);
    }

    /// Child half of `inject_check_window`: runs only in a child process started with
    /// `INJECT_CHILD` set, because `netinject::init` sets a process-wide `OnceLock`.
    const INJECT_CHILD: &str = "NFVIEW_TEST_INJECT_CHILD";

    #[test]
    fn inject_child() {
        let Ok(expect) = std::env::var(INJECT_CHILD) else { return };
        netinject::init();
        let t = fake(|_| Err("catalog request failed".into()));
        let r = t.cat.home(1, 1);
        let logs = t.logs.lock().unwrap().clone();
        match expect.as_str() {
            "err" => {
                assert_eq!(inject_check(), Err("injected network error (catalog)".into()));
                // Same path as a real network error: 1 attempt + 3 retries, then Network.
                assert_eq!(r, Err(CatalogError::Network));
                assert_eq!(t.posts(), 0, "injected errors send no request");
                assert_eq!(logs.len(), 4, "{logs:?}");
                assert!(logs.iter().all(|l| l.contains("injected network error (catalog)")), "{logs:?}");
                assert!(logs[0].contains("retry 1/3") && logs[3].contains("giving up"), "{logs:?}");
            }
            "ok" => {
                assert_eq!(inject_check(), Ok(()));
                assert_eq!(t.posts(), 4, "requests go to the transport");
                assert!(!logs.iter().any(|l| l.contains("injected")), "{logs:?}");
            }
            x => panic!("bad {INJECT_CHILD}={x}"),
        }
        println!("inject_child {expect} done");
    }

    #[test]
    fn inject_check_window() {
        let exe = std::env::current_exe().unwrap();
        for (spec, expect) in [("0:30:catalog", "err"), ("0:30", "err"), ("0:30:media", "ok"), ("0:30:msl", "ok"), ("100:30:catalog", "ok"), ("", "ok")] {
            let out = std::process::Command::new(&exe)
                .args(["--exact", "catalog::tests::inject_child", "--nocapture", "--test-threads=1"])
                .env(netinject::ENV, spec)
                .env(INJECT_CHILD, expect)
                .output()
                .unwrap();
            let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            assert!(out.status.success(), "{spec:?}: {text}");
            assert!(text.contains(&format!("inject_child {expect} done")), "{spec:?}: child test did not run: {text}");
        }
        // Without init() in this process, check never fails.
        assert_eq!(inject_check(), Ok(()));
    }

    // ---- profiles (P1) ----

    const PRF: [&str; 3] = ["FAKEPRF-AAAA-0001", "FAKEPRF-BBBB-0002", "FAKEPRF-CCCC-0003"];
    /// The fake PIN of `PRF[2]`, and a wrong one.
    const PIN: &str = "97531";
    const BAD_PIN: &str = "13579";

    fn fixture(name: &str) -> String {
        match name {
            "list" => include_str!("../tests/fixtures/profiles/list.json"),
            "switch_ok" => include_str!("../tests/fixtures/profiles/switch_ok.json"),
            "switch_error" => include_str!("../tests/fixtures/profiles/switch_error.json"),
            "pin_ok" => include_str!("../tests/fixtures/profiles/pin_ok.json"),
            "pin_bad" => include_str!("../tests/fixtures/profiles/pin_bad.json"),
            _ => unreachable!(),
        }
        .to_string()
    }

    #[derive(Clone, Debug)]
    struct Req {
        method: &'static str,
        url: String,
        headers: Vec<(String, String)>,
        body: String,
    }

    impl Req {
        fn header(&self, k: &str) -> Option<&str> {
            self.headers.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
        }
        fn guid(&self) -> &str {
            self.header("x-netflix.request.client.user.guid").unwrap()
        }
    }

    /// Fake server with a web session: the switch changes its current profile, `/browse` reports it
    /// (with a new `authURL` per profile). `pin_answer` overrides the PIN check answer.
    struct PFake {
        current: Arc<Mutex<String>>,
        reqs: Arc<Mutex<Vec<Req>>>,
        sites: Arc<AtomicUsize>,
        pin_answer: Arc<Mutex<Option<(u16, String)>>>,
        /// `/browse` reads that fail (connection error) before the next good one.
        site_fails: Arc<AtomicUsize>,
        /// pathEvaluator requests that answer HTTP 401 before the next good one.
        path_401: Arc<AtomicUsize>,
        hold_post: Hold,
        hold_site: Hold,
        /// Answer of the switch request instead of the fixture, and its `Set-Cookie` values.
        switch_answer: Arc<Mutex<Option<String>>>,
        switch_cookies: Arc<Mutex<Vec<String>>>,
        /// The switch answers well but the session keeps its profile.
        switch_stuck: Arc<AtomicBool>,
    }

    /// One-shot hold of the next request: it sends on the first channel when it arrives, then
    /// waits for one message on the second before it answers.
    type Hold = Arc<Mutex<Option<(Sender<()>, Receiver<()>)>>>;

    fn wait_hold(h: &Hold) {
        let held = h.lock().unwrap().take();
        if let Some((entered, release)) = held {
            entered.send(()).unwrap();
            release.recv().unwrap();
        }
    }

    /// Arm `h`: (request arrived, let it answer).
    fn arm(h: &Hold) -> (Receiver<()>, Sender<()>) {
        let (entered_tx, entered_rx) = channel();
        let (release_tx, release_rx) = channel();
        *h.lock().unwrap() = Some((entered_tx, release_rx));
        (entered_rx, release_tx)
    }

    /// Take one from a fault counter; true when there was one.
    fn take_fault(n: &AtomicUsize) -> bool {
        let mut v = n.load(Ordering::SeqCst);
        while v > 0 {
            match n.compare_exchange(v, v - 1, Ordering::SeqCst, Ordering::SeqCst) {
                Ok(_) => return true,
                Err(now) => v = now,
            }
        }
        false
    }

    fn auth_of(guid: &str) -> String {
        format!("{AUTH}-{}", PRF.iter().position(|p| *p == guid).unwrap())
    }

    impl Http for PFake {
        fn post(&self, url: &str, headers: &[(&str, String)], body: &str) -> Result<(u16, String), String> {
            self.reqs.lock().unwrap().push(Req {
                method: "POST",
                url: url.into(),
                headers: headers.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(),
                body: body.into(),
            });
            if url == PROFILE_LOCK_URL {
                if let Some(a) = self.pin_answer.lock().unwrap().clone() {
                    return Ok(a);
                }
                let v: Value = serde_json::from_str(body).unwrap();
                let ok = v["pin"] == PIN && v["guid"] == PRF[2];
                return Ok((200, fixture(if ok { "pin_ok" } else { "pin_bad" })));
            }
            assert!(url.ends_with(&format!("/pathEvaluator?{QUERY}")), "{url}");
            wait_hold(&self.hold_post);
            if take_fault(&self.path_401) {
                return Ok((401, String::new()));
            }
            let paths: Vec<Value> = body
                .split('&')
                .filter_map(|kv| kv.strip_prefix("path="))
                .map(|p| serde_json::from_str(&form_decode(p)).unwrap())
                .collect();
            if paths[0][0] == "profilesList" {
                return Ok((200, fixture("list")));
            }
            if is_home(&paths) {
                return ok(home_graph(HOME1));
            }
            if paths[0][0] == "videos" {
                return ok(json!({"videos": {"1001": {"title": atom(json!("x"))}}}));
            }
            let list = first_list(&paths).unwrap();
            ok(row_graph(&list, 0, 3))
        }
        fn get(&self, url: &str, headers: &[(&str, String)]) -> Result<(u16, String), String> {
            self.reqs.lock().unwrap().push(Req {
                method: "GET",
                url: url.into(),
                headers: headers.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(),
                body: String::new(),
            });
            let q = url.strip_prefix(&format!("{PROFILE_SWITCH_URL}?")).expect("switch URL");
            let guid = q.split('&').find_map(|kv| kv.strip_prefix("switchProfileGuid=")).unwrap();
            if PRF.contains(&guid) {
                if !self.switch_stuck.load(Ordering::SeqCst) {
                    *self.current.lock().unwrap() = guid.to_string();
                }
                Ok((200, fixture("switch_ok")))
            } else {
                Ok((200, fixture("switch_error")))
            }
        }
        fn get_set_cookies(&self, url: &str, headers: &[(&str, String)]) -> Result<(u16, String, Vec<String>), String> {
            let (code, body) = self.get(url, headers)?;
            let body = self.switch_answer.lock().unwrap().clone().unwrap_or(body);
            Ok((code, body, self.switch_cookies.lock().unwrap().clone()))
        }
        fn fetch_site(&self, _: &Cookies) -> Result<Site, SiteError> {
            self.sites.fetch_add(1, Ordering::SeqCst);
            // The session's profile when the request is sent: a held answer is of that profile.
            let cur = self.current.lock().unwrap().clone();
            wait_hold(&self.hold_site);
            if take_fault(&self.site_fails) {
                return Err(SiteError::Network("site request failed".into()));
            }
            let mut s = site("https://example.invalid/api", "v1");
            s.auth_url = auth_of(&cur);
            s.profile_guid = cur;
            Ok(s)
        }
        fn browse(&self, _: &Cookies) -> Result<(u16, String), String> {
            Ok((200, String::new()))
        }
    }

    struct P {
        cat: Catalog,
        reqs: Arc<Mutex<Vec<Req>>>,
        sites: Arc<AtomicUsize>,
        logs: Arc<Mutex<Vec<String>>>,
        shared: Arc<RwLock<Site>>,
        pin_answer: Arc<Mutex<Option<(u16, String)>>>,
        site_fails: Arc<AtomicUsize>,
        path_401: Arc<AtomicUsize>,
        hold_post: Hold,
        hold_site: Hold,
        switch_answer: Arc<Mutex<Option<String>>>,
        switch_cookies: Arc<Mutex<Vec<String>>>,
        switch_stuck: Arc<AtomicBool>,
    }

    impl P {
        fn reqs(&self) -> Vec<Req> {
            self.reqs.lock().unwrap().clone()
        }
        fn guid(&self) -> String {
            msl::read_site(&self.shared).profile_guid.clone()
        }
    }

    fn pfake() -> P {
        let current = Arc::new(Mutex::new(PRF[0].to_string()));
        let reqs = Arc::new(Mutex::new(Vec::new()));
        let sites = Arc::new(AtomicUsize::new(0));
        let logs = Arc::new(Mutex::new(Vec::new()));
        let pin_answer = Arc::new(Mutex::new(None));
        let mut s = site("https://example.invalid/api", "v1");
        s.profile_guid = PRF[0].into();
        s.auth_url = auth_of(PRF[0]);
        let shared = msl::shared(s);
        let site_fails = Arc::new(AtomicUsize::new(0));
        let path_401 = Arc::new(AtomicUsize::new(0));
        let hold_post: Hold = Arc::default();
        let hold_site: Hold = Arc::default();
        let switch_answer = Arc::new(Mutex::new(None));
        let switch_cookies = Arc::new(Mutex::new(Vec::new()));
        let switch_stuck = Arc::new(AtomicBool::new(false));
        let http = PFake {
            switch_answer: switch_answer.clone(),
            switch_cookies: switch_cookies.clone(),
            switch_stuck: switch_stuck.clone(),
            current,
            reqs: reqs.clone(),
            sites: sites.clone(),
            pin_answer: pin_answer.clone(),
            site_fails: site_fails.clone(),
            path_401: path_401.clone(),
            hold_post: hold_post.clone(),
            hold_site: hold_site.clone(),
        };
        let l = logs.clone();
        let cat = Catalog::with_parts(
            cookies(),
            shared.clone(),
            Box::new(http),
            Arc::new(Instant::now),
            Arc::new(move |m| l.lock().unwrap().push(m.to_string())),
            vec![Duration::from_millis(1); 3],
        );
        P { cat, reqs, sites, logs, shared, pin_answer, site_fails, path_401, hold_post, hold_site, switch_answer, switch_cookies, switch_stuck }
    }

    fn secret(s: &str) -> Option<Secret> {
        Some(Secret::new(s.to_string()))
    }

    #[test]
    fn profiles_list_matches_fixture() {
        let t = pfake();
        let list = t.cat.profiles().unwrap();
        let want = vec![
            Profile {
                id: PRF[0].into(),
                name: "Fake & Owner".into(),
                kids: false,
                pin: false,
                avatar: Some("https://example.invalid/avatar/1.png".into()),
            },
            Profile {
                id: PRF[1].into(),
                name: "Fake Kids 兒童".into(),
                kids: true,
                pin: false,
                avatar: Some("https://example.invalid/avatar/2.png".into()),
            },
            Profile { id: PRF[2].into(), name: "Fake <Locked>".into(), kids: false, pin: true, avatar: None },
        ];
        assert_eq!(list, want);
        // Through the Source trait too.
        assert_eq!(service::Source::profiles(&t.cat).unwrap(), want);
        // Two requests: the length, then the range 0..length-1 (not a fixed 0..5).
        let r = t.reqs();
        assert_eq!(r.len(), 4);
        let paths = |b: &str| -> Vec<Value> {
            b.split('&').filter_map(|kv| kv.strip_prefix("path=")).map(|p| serde_json::from_str(&form_decode(p)).unwrap()).collect()
        };
        assert_eq!(paths(&r[0].body), vec![json!(["profilesList", "summary"]), json!(["profilesList", "current", "summary"])]);
        assert_eq!(
            paths(&r[1].body),
            vec![
                json!(["profilesList", {"from": 0, "to": 2}, "summary"]),
                json!(["profilesList", {"from": 0, "to": 2}, "avatar", "images", "byWidth", 320])
            ]
        );
        assert!(r.iter().all(|q| q.guid() == PRF[0]));
    }

    #[test]
    fn profiles_empty_or_bad_list_is_error() {
        let t = fake(|_| ok(json!({"profilesList": {"summary": atom(json!({"length": 0}))}})));
        assert_eq!(t.cat.profiles(), Err(CatalogError::Parse("profiles: empty list".into())));
        let t = fake(|_| ok(json!({})));
        assert_eq!(t.cat.profiles(), Err(CatalogError::Parse("profiles: no list length".into())));
    }

    #[test]
    fn switch_without_pin_then_all_requests_use_new_profile() {
        let t = pfake();
        t.cat.profiles().unwrap();
        // Data of profile A is cached before the switch.
        let home_a = t.cat.home(3, 2).unwrap();
        let cw_a = t.cat.continue_watching().unwrap().unwrap();
        let before = t.reqs().len();
        t.cat.switch_profile(PRF[1], None).unwrap();
        let r = t.reqs();
        let sw = &r[before];
        assert_eq!(r.len(), before + 1, "only the switch request (no PIN check)");
        assert_eq!(sw.method, "GET");
        assert!(sw.url.starts_with(&format!("{PROFILE_SWITCH_URL}?switchProfileGuid={}&_=", PRF[1])), "{}", sw.url);
        assert!(
            sw.url.starts_with("https://www.netflix.com/nq/website/memberapi/release/profiles/switch?switchProfileGuid="),
            "{}",
            sw.url
        );
        assert!(!sw.url.contains("/api/shakti/"), "{}", sw.url);
        assert!(sw.url.ends_with(&format!("&authURL={}", form_encode(&auth_of(PRF[0])))));
        assert_eq!(sw.guid(), PRF[0], "the guid header is the profile before the switch");
        assert_eq!(sw.header("x-netflix.nq.stack"), Some("prod"));
        assert_eq!(sw.header("Accept"), Some("*/*"));
        assert_eq!(sw.header("Cookie"), Some(cookies().header().as_str()));
        assert_eq!(t.sites.load(Ordering::SeqCst), 1, "/browse read again after the switch");
        // Shared Site (also read by Msl for manifest, license and events) has the new profile and authURL.
        assert_eq!(t.guid(), PRF[1]);
        assert_eq!(msl::read_site(&t.shared).auth_url, auth_of(PRF[1]));
        // Old rows are stale; home, continue watching and list rows are fetched again for B.
        assert_eq!(t.cat.row(&cw_a.id, 0), Err(CatalogError::StaleRow));
        let home_b = t.cat.home(3, 2).unwrap();
        assert!(home_b.generation > home_a.generation);
        let cw_b = t.cat.continue_watching().unwrap().unwrap();
        let list = home_b.rows.iter().find(|r| r.context == "popularTitles").unwrap();
        t.cat.row(&list.id, 0).unwrap();
        assert_eq!(t.cat.details(1001).unwrap().title, "x");
        let after: Vec<Req> = t.reqs().into_iter().skip(before + 1).collect();
        assert!(after.len() >= 4, "{}", after.len());
        for q in &after {
            assert_eq!(q.guid(), PRF[1], "{}", q.url);
            assert!(q.body.ends_with(&format!("authURL={}", form_encode(&auth_of(PRF[1])))));
            assert_eq!(q.header("Cookie"), Some(cookies().header().as_str()), "same web session as Msl");
        }
        assert_eq!(cw_b.context, "continueWatching");
        // Through the Source trait: back to A.
        service::Source::switch_profile(&t.cat, PRF[0], None).unwrap();
        assert_eq!(t.guid(), PRF[0]);
    }

    /// Cached data of profile A, as an old `RowId` and a details entry.
    fn cache_a(t: &P) -> RowId {
        t.cat.details(1001).unwrap();
        let cw = t.cat.continue_watching().unwrap().unwrap();
        assert_eq!(t.cat.lock().details.len(), 1);
        cw.id
    }

    fn assert_cache_dropped(t: &P, old: &RowId) {
        assert_eq!(t.cat.row(old, 0), Err(CatalogError::StaleRow));
        let st = t.cat.lock();
        assert!(st.details.is_empty() && st.home.is_none() && st.rows.is_empty());
    }

    /// F1: the switch request succeeded, the /browse read after it failed. The session is on B,
    /// so the cache of A is dropped although `switch_profile` returns an error.
    #[test]
    fn switch_then_browse_fails_still_drops_cache() {
        let t = pfake();
        let old = cache_a(&t);
        t.site_fails.store(1, Ordering::SeqCst);
        assert_eq!(t.cat.switch_profile(PRF[1], None), Err(ProfileError::Failed(CatalogError::Network)));
        assert_eq!(t.guid(), PRF[0], "Site not re-read");
        assert_cache_dropped(&t, &old);
        // Again: the switch goes through this time.
        t.cat.switch_profile(PRF[1], None).unwrap();
        assert_eq!(t.guid(), PRF[1]);
    }

    /// Case 2 of the review: after the failed switch above, an HTTP 401 re-reads /browse, so the
    /// `Site` shows B. Switching to B again sends no request and still drops the cache.
    #[test]
    fn switch_to_profile_already_in_site_drops_cache() {
        let t = pfake();
        t.site_fails.store(1, Ordering::SeqCst);
        assert!(t.cat.switch_profile(PRF[1], None).is_err());
        // A 401 on a catalog request: /browse again, the Site now shows B.
        t.path_401.store(1, Ordering::SeqCst);
        let old = cache_a(&t);
        assert_eq!(t.guid(), PRF[1]);
        let before = t.reqs().len();
        t.cat.switch_profile(PRF[1], None).unwrap();
        assert_eq!(t.reqs().len(), before, "no request");
        assert_cache_dropped(&t, &old);
    }

    #[test]
    fn switch_to_current_profile_sends_nothing() {
        let t = pfake();
        t.cat.switch_profile(PRF[0], secret(PIN)).unwrap();
        assert!(t.reqs().is_empty());
        assert_eq!(t.sites.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn switch_with_pin_right_and_wrong() {
        let t = pfake();
        t.cat.profiles().unwrap();
        let n0 = t.reqs().len();
        // Wrong PIN: WrongPin, no switch request, still A.
        assert_eq!(t.cat.switch_profile(PRF[2], secret(BAD_PIN)), Err(ProfileError::WrongPin));
        let r = t.reqs();
        assert_eq!(r.len(), n0 + 1);
        assert_eq!(r[n0].url, PROFILE_LOCK_URL);
        assert_eq!(t.guid(), PRF[0]);
        // Right PIN: the check, then the switch.
        t.cat.switch_profile(PRF[2], secret(PIN)).unwrap();
        let r = t.reqs();
        assert_eq!(r.len(), n0 + 3);
        let lock = &r[n0 + 1];
        assert_eq!((lock.method, lock.url.as_str()), ("POST", PROFILE_LOCK_URL));
        assert_eq!(lock.header("Content-Type"), Some("application/json"));
        assert_eq!(lock.header("Accept"), Some("application/json, text/javascript, */*"));
        assert_eq!(lock.guid(), PRF[0]);
        assert!(!lock.body.contains(' '), "no spaces in the JSON body");
        let v: Value = serde_json::from_str(&lock.body).unwrap();
        assert_eq!(v, json!({"pin": PIN, "action": "verify", "guid": PRF[2], "authURL": auth_of(PRF[0])}));
        assert_eq!(r[n0 + 2].method, "GET");
        assert_eq!(t.guid(), PRF[2]);
    }

    #[test]
    fn pin_check_answers() {
        let cases = [
            ((401, ""), Err(ProfileError::WrongPin)),
            ((200, r#"{"success":false,"message":"x"}"#), Err(ProfileError::WrongPin)),
            ((200, r#"{"status":"error","message":"x"}"#), Err(ProfileError::Failed(CatalogError::Api("profile PIN: the service returned an error".into())))),
            ((500, ""), Err(ProfileError::Failed(CatalogError::Api("profile PIN: HTTP 500".into())))),
            ((200, "<html>"), Err(ProfileError::Failed(CatalogError::Parse("profile PIN: response is not JSON".into())))),
        ];
        for ((code, body), want) in cases {
            let t = pfake();
            *t.pin_answer.lock().unwrap() = Some((code, body.into()));
            assert_eq!(t.cat.switch_profile(PRF[2], secret(PIN)), want, "{code} {body}");
            assert_eq!(t.guid(), PRF[0], "not switched");
            assert!(t.reqs().iter().all(|q| q.method == "POST"), "no switch request");
        }
    }

    #[test]
    fn switch_refused_is_other_error() {
        let t = pfake();
        let e = t.cat.switch_profile("FAKEPRF-GONE-9999", None).unwrap_err();
        assert_eq!(e, ProfileError::Failed(CatalogError::Api("profile switch: the service refused the profile".into())));
        assert!(!e.to_string().contains("FAKEPRF"));
        assert_eq!(t.guid(), PRF[0]);
        assert_eq!(t.sites.load(Ordering::SeqCst), 0);
        assert!(t.cat.switch_profile("", None).is_err());
    }

    // ---- DEF-NF-PROFSW-PATH redo: the answer of the switch and its Set-Cookie ----

    const NEW_NID: &str = "FAKE-NEW-NETFLIXID-0001";
    const NEW_SNID: &str = "FAKE-NEW-SECURE-0002";
    const WEB_ANSWER: &str = r#"{"isKids": false, "showOnRamp": false}"#;

    fn web_cookies() -> Vec<String> {
        vec![
            format!("NetflixId={NEW_NID}; Domain=.netflix.com; Path=/; Expires=Wed, 01 Jan 2031 00:00:00 GMT; Secure; HttpOnly"),
            format!("SecureNetflixId={NEW_SNID}; Domain=.netflix.com; Path=/; Secure; HttpOnly"),
            "nfvdid=FAKE-OTHER; Path=/".into(),
            "OtherCookie=1".into(),
        ]
    }

    /// A temporary login data file with the fake old cookies, plus 2 other fields.
    fn login_dir(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("omniplay-profsw-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("cookies.json");
        // The session of `cookies()`: a file with other values is not overwritten.
        std::fs::write(&file, json!({"NetflixId": COOKIE_VAL, "SecureNetflixId": COOKIE_VAL, "nfvdid": "FAKE-KEEP", "extra": [1, 2]}).to_string()).unwrap();
        (dir, file)
    }

    #[test]
    fn switch_web_answer_replaces_and_saves_cookies() {
        let (dir, file) = login_dir("save");
        let mut t = pfake();
        t.cat.login_file = Some(file.clone());
        *t.switch_answer.lock().unwrap() = Some(WEB_ANSWER.into());
        *t.switch_cookies.lock().unwrap() = web_cookies();
        let n0 = t.reqs().len();
        t.cat.switch_profile(PRF[1], None).unwrap();
        assert_eq!(t.guid(), PRF[1]);
        assert_eq!(t.sites.load(Ordering::SeqCst), 1, "/browse read once after the switch");
        // Memory: the 2 session cookies are new, nfvdid is not taken from the answer.
        assert_eq!(t.cat.cookies.header(), format!("NetflixId={NEW_NID}; SecureNetflixId={NEW_SNID}"));
        // Every later request uses them.
        t.cat.home(3, 2).unwrap();
        let r = t.reqs();
        assert!(r.len() > n0 + 1);
        let sw = &r[n0];
        assert_eq!(sw.header("Cookie"), Some(cookies().header().as_str()), "the switch itself used the old cookies");
        for q in &r[n0 + 1..] {
            let c = q.header("Cookie").expect("Cookie header");
            assert!(c.contains(&format!("NetflixId={NEW_NID}")) && c.contains(&format!("SecureNetflixId={NEW_SNID}")), "{}", q.url);
        }
        // File: new values, other fields kept, mode 600, no temporary file left.
        let v: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(v, json!({"NetflixId": NEW_NID, "SecureNetflixId": NEW_SNID, "nfvdid": "FAKE-KEEP", "extra": [1, 2]}));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "the file and its lock, no temporary file");
        // The log has names only: no value, no path.
        let logs = t.logs.lock().unwrap().join("\n");
        assert!(logs.contains("NetflixId SecureNetflixId updated"), "{logs}");
        for bad in [NEW_NID, NEW_SNID, COOKIE_VAL, "FAKE-KEEP", dir.to_str().unwrap(), "cookies.json"] {
            assert!(!logs.contains(bad), "{bad} in log: {logs}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn switch_answer_decides_success() {
        for (body, ok) in [
            (WEB_ANSWER, true),
            (r#"{"isKids":true}"#, true),
            (r#"{"isKids":null}"#, true),
            (r#"{"status":"success"}"#, true),
            (r#"{}"#, false),
            (r#"{"showOnRamp":false}"#, false),
            (r#"{"status":"error"}"#, false),
            (r#"[{"isKids":false}]"#, false),
            (r#""isKids""#, false),
        ] {
            let t = pfake();
            *t.switch_answer.lock().unwrap() = Some(body.into());
            *t.switch_cookies.lock().unwrap() = web_cookies();
            let r = t.cat.switch_profile(PRF[1], None);
            if ok {
                assert_eq!(r, Ok(()), "{body}");
                assert_eq!(t.cat.cookies.netflix_id(), NEW_NID, "{body}");
            } else {
                assert_eq!(r, Err(ProfileError::Failed(CatalogError::Api("profile switch: the service refused the profile".into()))), "{body}");
                assert_eq!(t.cat.cookies.header(), cookies().header(), "refused: cookies unchanged: {body}");
                assert_eq!(t.sites.load(Ordering::SeqCst), 0, "{body}");
            }
        }
        // Not JSON, as before.
        let t = pfake();
        *t.switch_answer.lock().unwrap() = Some("<html>".into());
        assert_eq!(t.cat.switch_profile(PRF[1], None), Err(ProfileError::Failed(CatalogError::Parse("profile switch: response is not JSON".into()))));
    }

    #[test]
    fn switch_without_set_cookie_checks_the_profile() {
        let (dir, file) = login_dir("nocookie");
        let before = std::fs::read(&file).unwrap();
        let mut t = pfake();
        t.cat.login_file = Some(file.clone());
        *t.switch_answer.lock().unwrap() = Some(WEB_ANSWER.into());
        t.cat.switch_profile(PRF[1], None).unwrap();
        assert_eq!(t.guid(), PRF[1]);
        assert_eq!(t.cat.cookies.header(), cookies().header());
        assert_eq!(std::fs::read(&file).unwrap(), before, "no Set-Cookie: file not written");
        // The session kept the other profile: /browse shows it, so the switch fails.
        let t = pfake();
        *t.switch_answer.lock().unwrap() = Some(WEB_ANSWER.into());
        t.switch_stuck.store(true, Ordering::SeqCst);
        let e = t.cat.switch_profile(PRF[1], None).unwrap_err();
        assert_eq!(e, ProfileError::Failed(CatalogError::Api("profile switch: the session kept another profile".into())));
        assert_eq!(t.sites.load(Ordering::SeqCst), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cookie_save_failure_keeps_new_cookies_and_logs_the_kind() {
        let dir = std::env::temp_dir().join(format!("omniplay-profsw-{}-nofile", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut t = pfake();
        t.cat.login_file = Some(dir.join("cookies.json"));
        *t.switch_answer.lock().unwrap() = Some(WEB_ANSWER.into());
        *t.switch_cookies.lock().unwrap() = web_cookies();
        t.cat.switch_profile(PRF[1], None).unwrap();
        assert_eq!(t.guid(), PRF[1]);
        assert_eq!(t.cat.cookies.netflix_id(), NEW_NID, "the new values stay in use");
        let logs = t.logs.lock().unwrap().join("\n");
        assert!(logs.contains("cookie save failed reason=read"), "{logs}");
        for bad in [NEW_NID, NEW_SNID, dir.to_str().unwrap()] {
            assert!(!logs.contains(bad), "{bad} in log: {logs}");
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "no file made");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// REQ-MSV-042: only an open re-login screen watches the login data file. The write after a
    /// switch makes no request and no second switch or reload; a watch started after it sees no
    /// change.
    #[test]
    fn cookie_save_causes_no_repeated_switch_or_reload() {
        let (dir, file) = login_dir("mtime");
        let mut t = pfake();
        t.cat.login_file = Some(file.clone());
        *t.switch_answer.lock().unwrap() = Some(WEB_ANSWER.into());
        *t.switch_cookies.lock().unwrap() = web_cookies();
        let n0 = t.reqs().len();
        t.cat.switch_profile(PRF[1], None).unwrap();
        let every = Duration::from_millis(30);
        let watch = crate::browse_relogin::Watch::start(ServiceId::Netflix, file.clone(), every, Arc::new(|| {}));
        std::thread::sleep(every * 4);
        assert!(!watch.take_changed(), "a save before the watch is no change");
        let r = t.reqs();
        assert_eq!(r.len(), n0 + 1, "one switch request and nothing after the save");
        assert_eq!(t.sites.load(Ordering::SeqCst), 1);
        // Switching to the profile already current is no request, so no second save.
        let m = std::fs::metadata(&file).unwrap().modified().unwrap();
        t.cat.switch_profile(PRF[1], None).unwrap();
        assert_eq!(t.reqs().len(), n0 + 1);
        assert_eq!(std::fs::metadata(&file).unwrap().modified().unwrap(), m);
        drop(watch);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fetch_started_before_switch_is_not_cached() {
        let t = pfake();
        let epoch = t.cat.lock().profile_epoch;
        t.cat.switch_profile(PRF[1], None).unwrap();
        let d = Details {
            id: "1".into(),
            kind: Kind::Movie,
            title: "old".into(),
            synopsis: String::new(),
            year: None,
            maturity: None,
            runtime_s: None,
            season_count: None,
            episode_count: None,
            bookmark_s: None,
            credits_offset_s: None,
            intro_s: None,
            recap_s: None,
            request_id: None,
            track_id: None,
            backdrop: None,
            current_episode: None,
            extra: Default::default(),
        };
        t.cat.store(epoch, |st, at| {
            st.details.insert(1, Cached { at, value: d.clone() });
        });
        assert!(t.cat.lock().details.is_empty());
        let now = t.cat.lock().profile_epoch;
        t.cat.store(now, |st, at| {
            st.details.insert(1, Cached { at, value: d });
        });
        assert_eq!(t.cat.lock().details.len(), 1);
    }

    /// Run `fetch` on another thread, held in its pathEvaluator request; switch to B meanwhile,
    /// then let the request answer (data of A, epoch and generation of before the switch).
    fn fetch_across_switch<R: Send>(t: &P, fetch: impl FnOnce() -> R + Send) -> R {
        let (entered, release) = arm(&t.hold_post);
        std::thread::scope(|s| {
            let h = s.spawn(fetch);
            entered.recv().unwrap();
            t.cat.switch_profile(PRF[1], None).unwrap();
            release.send(()).unwrap();
            h.join().unwrap()
        })
    }

    /// Switch to B on another thread, held in its `/browse` read (after the first cache drop);
    /// run `fetch` in that window (new epoch, old `Site`), then let `/browse` answer.
    fn fetch_in_switch_window<R>(t: &P, fetch: impl FnOnce() -> R) -> (R, Result<(), ProfileError>) {
        let (entered, release) = arm(&t.hold_site);
        std::thread::scope(|s| {
            let h = s.spawn(|| t.cat.switch_profile(PRF[1], None));
            entered.recv().unwrap();
            let r = fetch();
            release.send(()).unwrap();
            (r, h.join().unwrap())
        })
    }

    /// POST requests after index `n` all use profile B (guid and authURL).
    fn assert_posts_for_b(t: &P, n: usize) {
        let after: Vec<Req> = t.reqs().into_iter().skip(n).filter(|q| q.method == "POST").collect();
        assert!(!after.is_empty());
        for q in &after {
            assert_eq!(q.guid(), PRF[1], "{}", q.url);
            assert!(q.body.ends_with(&format!("authURL={}", form_encode(&auth_of(PRF[1])))));
        }
    }

    #[test]
    fn details_started_before_switch_not_cached() {
        let t = pfake();
        assert_eq!(fetch_across_switch(&t, || t.cat.details(1001)).unwrap().title, "x");
        assert!(t.cat.lock().details.is_empty());
        let n = t.reqs().len();
        t.cat.details(1001).unwrap();
        assert_posts_for_b(&t, n);
    }

    #[test]
    fn row_started_before_switch_not_cached() {
        let t = pfake();
        let id = t.cat.home(3, 2).unwrap().rows[0].id.clone();
        assert!(fetch_across_switch(&t, || t.cat.row(&id, 0)).is_ok());
        assert!(t.cat.lock().rows.is_empty());
        assert_eq!(t.cat.row(&id, 0), Err(CatalogError::StaleRow));
    }

    #[test]
    fn home_started_before_switch_fetched_again() {
        let t = pfake();
        let h = fetch_across_switch(&t, || t.cat.home(3, 2)).unwrap();
        let r = t.reqs();
        let posts: Vec<&Req> = r.iter().filter(|q| q.method == "POST").collect();
        assert_eq!(posts.len(), 2, "the answer of A is dropped, home fetched again");
        assert_eq!(posts[0].guid(), PRF[0]);
        assert_eq!(posts[1].guid(), PRF[1]);
        let st = t.cat.lock();
        assert_eq!(st.home.as_ref().map(|c| c.generation), Some(h.generation));
        assert_eq!(h.generation, st.generation);
    }

    /// #205 review: a switch (new `profile_epoch` and `profile_guid`) while the home request of
    /// the catalog cache waits: no `home.json` for either profile. The next home, with no switch
    /// during it, is written to the new profile's directory.
    #[test]
    fn home_across_switch_writes_no_cache() {
        let base = std::env::temp_dir().join(format!("omniplay-m5-nswitch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let file = |id: &str| cache_dir(&base, ServiceId::Netflix, id).join(crate::catalog_cache::FILE);
        let mut t = pfake();
        t.cat.cache_base = Some(base.clone());
        let h = fetch_across_switch(&t, || service::Source::home(&t.cat, 3, 2)).unwrap();
        assert!(!h.rows.is_empty());
        assert_eq!(t.guid(), PRF[1]);
        assert!(!file(PRF[0]).exists(), "profile before: no cache");
        assert!(!file(PRF[1]).exists(), "profile after: no cache");
        assert!(!base.exists());
        service::Source::home(&t.cat, 3, 2).unwrap();
        assert!(file(PRF[1]).exists());
        assert!(!file(PRF[0]).exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// #205 review 2: a home in the switch window (after the switch request, before the new
    /// `Site`: new epoch, old guid and `authURL`): no `home.json` for either profile. The next
    /// home is written to the new profile.
    #[test]
    fn home_in_switch_window_writes_no_cache() {
        let base = std::env::temp_dir().join(format!("omniplay-m5-nwindow-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let file = |id: &str| cache_dir(&base, ServiceId::Netflix, id).join(crate::catalog_cache::FILE);
        let mut t = pfake();
        t.cat.cache_base = Some(base.clone());
        let (h, sw) = fetch_in_switch_window(&t, || service::Source::home(&t.cat, 3, 2));
        assert!(h.is_ok());
        assert_eq!(sw, Ok(()));
        assert_eq!(t.guid(), PRF[1]);
        assert!(!file(PRF[0]).exists(), "profile before: no cache");
        assert!(!file(PRF[1]).exists(), "profile after: no cache");
        assert!(!base.exists());
        service::Source::home(&t.cat, 3, 2).unwrap();
        assert!(file(PRF[1]).exists());
        assert!(!file(PRF[0]).exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// #205 review 2: the `/browse` read of a switch fails: the `Site` stays of the profile
    /// before, so no home goes to the disk cache until a new `Site` is read (here the next
    /// switch, which works).
    #[test]
    fn no_cache_after_failed_site_read() {
        let base = std::env::temp_dir().join(format!("omniplay-m5-nsitefail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let file = |id: &str| cache_dir(&base, ServiceId::Netflix, id).join(crate::catalog_cache::FILE);
        let mut t = pfake();
        t.cat.cache_base = Some(base.clone());
        t.site_fails.store(1, Ordering::SeqCst);
        assert!(t.cat.switch_profile(PRF[1], None).is_err());
        assert_eq!(t.guid(), PRF[0], "the old Site stays");
        let _ = service::Source::home(&t.cat, 3, 2);
        let _ = service::Source::home(&t.cat, 3, 2);
        assert!(!base.exists(), "stale Site: nothing written");
        assert_eq!(t.cat.switch_profile(PRF[1], None), Ok(()));
        service::Source::home(&t.cat, 3, 2).unwrap();
        assert!(file(PRF[1]).exists());
        assert!(!file(PRF[0]).exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// #205 review 3, case 1: a catalog request gets HTTP 401, its `/browse` read (sent before
    /// the switch request, so of profile A) answers after the first clear of a switch to B. The
    /// answer is dropped: the `Site` stays as it was and `site_stale` stays set, so a home in the
    /// rest of the switch window writes no cache. After the switch: `Site` B, no `home.json` of
    /// A or B; the next home is written to B.
    #[test]
    fn old_site_read_in_switch_window_dropped() {
        let base = std::env::temp_dir().join(format!("omniplay-m5-nsite1-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let file = |id: &str| cache_dir(&base, ServiceId::Netflix, id).join(crate::catalog_cache::FILE);
        let mut t = pfake();
        t.cat.cache_base = Some(base.clone());
        t.path_401.store(1, Ordering::SeqCst);
        let (old_in, old_go) = arm(&t.hold_site);
        std::thread::scope(|s| {
            let old = s.spawn(|| service::Source::home(&t.cat, 3, 2));
            old_in.recv().unwrap();
            let (sw_in, sw_go) = arm(&t.hold_site);
            let sw = s.spawn(|| t.cat.switch_profile(PRF[1], None));
            sw_in.recv().unwrap();
            // The old /browse answers inside the switch window (after the first clear).
            old_go.send(()).unwrap();
            assert!(old.join().unwrap().is_ok());
            assert_eq!(t.guid(), PRF[0], "the switch's own Site is not there yet");
            assert!(t.cat.lock().site_stale, "the dropped answer keeps site_stale");
            // A home in the rest of the window: new epoch, old Site: not written.
            assert!(service::Source::home(&t.cat, 3, 2).is_ok());
            sw_go.send(()).unwrap();
            assert_eq!(sw.join().unwrap(), Ok(()));
        });
        assert_eq!(t.guid(), PRF[1]);
        assert!(!t.cat.lock().site_stale);
        assert!(!file(PRF[0]).exists(), "profile before: no cache");
        assert!(!file(PRF[1]).exists(), "profile after: no cache");
        assert!(t.logs.lock().unwrap().iter().any(|l| l == "[catalog] service=netflix site dropped: profile changed"));
        service::Source::home(&t.cat, 3, 2).unwrap();
        assert!(file(PRF[1]).exists());
        assert!(!file(PRF[0]).exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// #205 review 3, case 2: the old `/browse` read (of A) answers after the switch to B is
    /// done. It does not put the `Site` of A back: the `Site` stays B, and the next home is
    /// written to B.
    #[test]
    fn old_site_read_after_switch_dropped() {
        let base = std::env::temp_dir().join(format!("omniplay-m5-nsite2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let file = |id: &str| cache_dir(&base, ServiceId::Netflix, id).join(crate::catalog_cache::FILE);
        let mut t = pfake();
        t.cat.cache_base = Some(base.clone());
        t.path_401.store(1, Ordering::SeqCst);
        let (old_in, old_go) = arm(&t.hold_site);
        std::thread::scope(|s| {
            let old = s.spawn(|| service::Source::home(&t.cat, 3, 2));
            old_in.recv().unwrap();
            assert_eq!(t.cat.switch_profile(PRF[1], None), Ok(()));
            assert_eq!(t.guid(), PRF[1]);
            old_go.send(()).unwrap();
            assert!(old.join().unwrap().is_ok());
        });
        assert_eq!(t.guid(), PRF[1], "the old answer does not put the Site of A back");
        assert!(!t.cat.lock().site_stale);
        assert!(!file(PRF[0]).exists());
        service::Source::home(&t.cat, 3, 2).unwrap();
        assert!(file(PRF[1]).exists());
        assert!(!file(PRF[0]).exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn details_in_switch_window_not_cached() {
        let t = pfake();
        let (stored, sw) = fetch_in_switch_window(&t, || {
            t.cat.details(1001).unwrap();
            t.cat.lock().details.len()
        });
        assert_eq!(sw, Ok(()));
        assert_eq!(stored, 1, "stored in the window (epoch after the first drop)");
        let r = t.reqs();
        let window = r.iter().find(|q| q.method == "POST").unwrap();
        assert_eq!(window.guid(), PRF[0], "the window fetch used the old Site");
        assert!(t.cat.lock().details.is_empty(), "dropped after the new Site");
        let n = t.reqs().len();
        t.cat.details(1001).unwrap();
        assert_posts_for_b(&t, n);
    }

    #[test]
    fn home_in_switch_window_not_cached() {
        let t = pfake();
        let (h, sw) = fetch_in_switch_window(&t, || t.cat.home(3, 2).unwrap());
        assert_eq!(sw, Ok(()));
        assert!(t.cat.lock().home.is_none());
        let n = t.reqs().len();
        let h2 = t.cat.home(3, 2).unwrap();
        assert!(h2.generation > h.generation);
        assert_posts_for_b(&t, n);
    }

    #[test]
    fn row_in_switch_window_not_cached() {
        let t = pfake();
        let (id, sw) = fetch_in_switch_window(&t, || {
            let id = t.cat.home(3, 2).unwrap().rows[0].id.clone();
            t.cat.row(&id, 0).unwrap();
            assert_eq!(t.cat.lock().rows.len(), 1);
            id
        });
        assert_eq!(sw, Ok(()));
        assert!(t.cat.lock().rows.is_empty());
        assert_eq!(t.cat.row(&id, 0), Err(CatalogError::StaleRow));
    }

    #[test]
    fn catalog_cache_dir_per_profile_hashed() {
        let base = Path::new("/cache/omniplay/catalog");
        let a = cache_dir(base, ServiceId::Netflix, PRF[0]);
        let b = cache_dir(base, ServiceId::Netflix, PRF[1]);
        assert_ne!(a, b);
        for (p, id) in [(&a, PRF[0]), (&b, PRF[1])] {
            let s = p.to_str().unwrap();
            assert!(!s.contains(id) && !s.contains("FAKEPRF"), "{s}");
            let h = p.file_name().unwrap().to_str().unwrap();
            assert_eq!(h.len(), 16);
            assert!(h.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
            assert_eq!(p.parent().unwrap(), base.join("netflix"));
        }
        // SHA-256("abc") = ba7816bf8f01cfea...
        assert_eq!(profile_hash("abc"), "ba7816bf8f01cfea");
        // The catalog's own directory follows the switch.
        let t = pfake();
        let before = t.cat.cache_dir();
        t.cat.switch_profile(PRF[1], None).unwrap();
        let after = t.cat.cache_dir();
        assert_ne!(before, after);
        assert_eq!(after.file_name(), b.file_name());
        assert!(after.ends_with(Path::new("omniplay/catalog/netflix").join(b.file_name().unwrap())));
    }

    #[test]
    fn decode_html_entities() {
        for (i, o) in [
            ("Tom &amp; Jerry", "Tom & Jerry"),
            ("&lt;a&gt; &quot;b&quot; &apos;c&#39;", "<a> \"b\" 'c'"),
            ("&#x5152;&#31461;", "兒童"),
            ("a & b", "a & b"),
            ("&unknown; &", "&unknown; &"),
            ("&#xZZ;&#99999999;", "&#xZZ;&#99999999;"),
            ("", ""),
        ] {
            assert_eq!(decode_html(i), o, "{i}");
        }
    }

    #[test]
    fn push_json_str_escapes() {
        let mut s = Secret::with_capacity(64);
        push_json_str(&mut s, "a\"b\\c\n\u{1}é");
        let v: Value = serde_json::from_str(s.expose()).unwrap();
        assert_eq!(v, json!("a\"b\\c\n\u{1}é"));
    }

    /// REQ-PRF-017, REQ-PRF-033: no profile id and no PIN in logs, errors or Debug output.
    #[test]
    fn profile_ids_and_pin_not_in_logs_or_errors() {
        let t = pfake();
        let mut text = Vec::new();
        let list = t.cat.profiles().unwrap();
        text.push(format!("{list:?}"));
        for r in [
            t.cat.switch_profile(PRF[2], secret(BAD_PIN)),
            t.cat.switch_profile(PRF[2], secret(PIN)),
            t.cat.switch_profile(PRF[1], None),
            t.cat.switch_profile(PRF[1], None),
            t.cat.switch_profile("FAKEPRF-GONE-9999", secret(PIN)),
            t.cat.switch_profile("FAKEPRF-GONE-9999", None),
        ] {
            text.push(format!("{r:?}"));
            if let Err(e) = r {
                text.push(e.to_string());
            }
        }
        *t.pin_answer.lock().unwrap() = Some((500, String::new()));
        let e = t.cat.switch_profile(PRF[2], secret(PIN)).unwrap_err();
        text.push(format!("{e} {e:?}"));
        let logs = t.logs.lock().unwrap().clone();
        assert!(logs.iter().any(|l| l.contains("profile #2: switched")), "{logs:?}");
        assert!(logs.iter().any(|l| l.contains("profile #3: switched")), "{logs:?}");
        text.extend(logs);
        let all = text.join("\n");
        for s in PRF.iter().chain(&["FAKEPRF", PIN, BAD_PIN, "Fake &", "Fake Kids", "Locked"]) {
            assert!(!all.contains(s), "{s} in {all}");
        }
    }

    /// UX-CARD-ART (REQ-UX-064): the version without a service badge; only a badged one as it is.
    #[test]
    fn pick_unbadged_versions() {
        let img = |u: &str| Image { url: u.into(), width: 600, height: 160 };
        let both = [(img("badged"), true), (img("plain"), false)];
        assert_eq!(pick_unbadged(&both), Some(&img("plain")));
        let both = [(img("plain"), false), (img("badged"), true)];
        assert_eq!(pick_unbadged(&both), Some(&img("plain")));
        let only = [(img("badged"), true)];
        assert_eq!(pick_unbadged(&only), Some(&img("badged")));
        assert_eq!(pick_unbadged(&[]), None);
    }
}
