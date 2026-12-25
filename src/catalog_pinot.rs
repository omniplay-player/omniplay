//! Netflix home rows from the web UI's GraphQL Pinot page (TD-NF-HOME-PINOT, issue #350).
//! Design: docs/catalog/api.md 2.1, docs/triage/DEF-NF-WEB-ORDER.md 5.1.
//!
//! The web UI reads the first sections of the home from the GraphQL cache inside the `/browse`
//! HTML (`netflix.reactContext.models.graphql.data`, root field `pinotBrowsePage(...)`) and the
//! next sections with `POST /graphql` `FetchMoreSections` (docs/qa/DEF-NF-WEB-ORDER-obs.md O1).
//! This module reads both into `Section`s; `catalog.rs` sends the requests, gets titles and
//! posters from Falcor `videos`, and falls back to `loco` when this module gives a `PinotError`.
//!
//! **[不確定]** qa recorded only type and field names, not the shape of the cache or the answer.
//! The shape here is the usual Apollo normalized cache: objects keyed `<Type>:<json>`, links
//! `{"__ref": key}`, fields with arguments keyed `name({...})`, connections with `edges[].cursor`,
//! `edges[].node` and `pageInfo`. To be checked by qa observation O6. A different shape gives a
//! `PinotError::Field` and the home falls back to `loco`.
//!
//! Only the sections are kept, in memory. Nothing here is written to disk or logged but the
//! `PinotError` kind.

use crate::catalog_gql;
use crate::msl::{Cookies, Site};
use serde_json::{json, Value};
use std::time::Instant;

pub(crate) const FETCH_MORE_OPERATION: &str = "FetchMoreSections";
/// Persisted query of `FetchMoreSections`: a constant of the web UI seen 2026-12-18
/// (docs/qa/DEF-NF-PINOT-FETCHMORE.md, section "NF-OBS-NEXT 第 34 項：網頁版 `FetchMoreSections`
/// 的本文", lead decision 123). A new web UI build can drop it; the home then falls back to
/// `loco`.
pub(crate) const FETCH_MORE_ID: &str = "23353d4c-804d-4494-8461-d534c2761004";
pub(crate) const FETCH_MORE_VERSION: u32 = 102;
/// `sectionCount` and `carouselPageSize` of the web UI: the home requests send these
/// (docs/qa/TD-NF-HOME-PINOT.md "DEF-NF-PINOT-FETCHMORE", lead decision 122).
pub(crate) const SECTION_COUNT: usize = 8;
pub(crate) const CAROUSEL_PAGE_SIZE: usize = 13;
/// The other variables of `FetchMoreSections` (all but `pageId`, `sectionsAfterCursor`,
/// `sectionCount`, `carouselPageSize`): the values of the web UI, the same in all 30 recorded
/// requests. Source: docs/qa/TD-NF-HOME-PINOT.md, section "DEF-NF-PINOT-FETCHMORE：網頁版
/// `FetchMoreSections` 的常數" (commit 42889484), lead decision 122. No variable the web UI does
/// not send.
const FETCH_MORE_VARIABLES: &str = r#"{
  "pageSize": 40,
  "fetchHighResCards": true,
  "loceEnabled": true,
  "channelsCardV2Enabled": false,
  "eddEnabled": false,
  "enableTheming": false,
  "includeEntryPointSectionBackground": false,
  "includeSearchDestinationCards": false,
  "imageParamsForAppIcon": {"artworkType":"APP_ICON","dimension":{"height":200,"width":200},"formats":["WEBP","JPG","PNG"]},
  "imageParamsForBillboardLogo": {"artworkType":"LOGO_UNBRANDED_STACKED","dimension":{"height":260,"width":650},"formats":["WEBP","JPG","PNG"]},
  "imageParamsForBrandLogo": {"artworkType":"BRAND_LOGO_SMALL_FLEX","dimension":{"height":30},"features":{"graybox":false,"tone":"LIGHT"},"formats":["WEBP","JPG","PNG"]},
  "imageParamsForChannel": {"artworkType":"CHANNEL_TILE_BACKGROUND","dimension":{"height":192,"width":342},"formats":["WEBP","JPG","PNG"]},
  "imageParamsForChannelLogo": {"artworkType":"CHANNEL_LOGO_COLOR_CROPPED","dimension":{"height":44},"formats":["WEBP","PNG"]},
  "imageParamsForCharacterCircle": {"artworkType":"SQUAREHEADSHOT_1000x1000","dimension":{"height":200,"width":200},"formats":["WEBP","JPG","PNG"]},
  "imageParamsForCloudGameBoxart": {"artworkType":"SDP","dimension":{"height":192,"width":342},"features":{"fallbackStrategy":"STILL"}},
  "imageParamsForCloudGameBoxartHighRes": {"artworkType":"SDP","dimension":{"height":375,"width":665},"features":{"fallbackStrategy":"STILL"}},
  "imageParamsForContinueWatchingBoxart": {"artworkType":"SDP","dimension":{"height":192,"width":342},"features":{"fallbackStrategy":"STILL"}},
  "imageParamsForContinueWatchingBoxartHighRes": {"artworkType":"SDP","dimension":{"height":375,"width":665},"features":{"fallbackStrategy":"STILL"}},
  "imageParamsForCreatorHubHeaderAvatar": {"artworkType":"COLLECTION_AVATAR_CIRCLE","dimension":{"height":200,"width":200},"formats":["WEBP","JPG","PNG"]},
  "imageParamsForEntryPointBackground": {"artworkType":"MLP_ENTRY_POINT_BACKGROUND","dimension":{"width":1024},"features":{"fallbackStrategy":"STILL"}},
  "imageParamsForEntryPointLogo": {"artworkType":"LOGO_STACKED_CROPPED","dimension":{"height":260},"formats":["WEBP","JPG","PNG"]},
  "imageParamsForEntryPointSectionBackground": {"artworkType":"MLP_BACKGROUND_SHARED","dimension":{"width":3840},"formats":["WEBP","JPG","PNG"]},
  "imageParamsForHorizontalBillboardBackground": {"artworkType":"ECLIPSE_BILLBOARD_REDUX","dimension":{"height":544,"width":1190},"formats":["WEBP","JPG","PNG"]},
  "imageParamsForHubHeaderBackground": {"artworkType":"COLLECTION_HUB_HEADER","dimension":{"height":800,"width":2560},"formats":["WEBP","JPG","PNG"]},
  "imageParamsForHubHeaderMobileBackground": {"artworkType":"MLP_MOBILE_BILLBOARD","dimension":{"height":720,"width":1280},"formats":["WEBP","JPG","PNG"]},
  "imageParamsForMobileGameBoxart": {"artworkType":"APP_ICON","dimension":{"height":200,"width":200},"formats":["WEBP","JPG","PNG"]},
  "imageParamsForMobileGameBoxartHighRes": {"artworkType":"APP_ICON","dimension":{"height":400,"width":400},"formats":["WEBP","JPG","PNG"]},
  "imageParamsForPodcastEpisodicLogo": {"artworkType":"LOGO_UNBRANDED_HORIZONTAL","dimension":{"height":160,"scaleStrategy":"CONTAIN","width":600},"features":{"tone":"LIGHT"}},
  "imageParamsForPodcastEpisodicStill": {"artworkType":"SEGMENT_STILL","dimension":{"height":192,"scaleStrategy":"COVER","width":342},"features":{"graybox":false}},
  "imageParamsForPodcastEpisodicStillHighRes": {"artworkType":"SEGMENT_STILL","dimension":{"height":375,"scaleStrategy":"COVER","width":665},"features":{"graybox":false}},
  "imageParamsForRankedBoxart": {"artworkType":"BOXSHOT","dimension":{"height":607,"width":426},"features":{"fallbackStrategy":"STILL","suppressTop10Badge":true}},
  "imageParamsForSportClipStill": {"artworkType":"SPORTS_CLIP_STILL","dimension":{"height":192,"scaleStrategy":"COVER","width":342},"features":{"graybox":false}},
  "imageParamsForSportClipStillHighRes": {"artworkType":"SPORTS_CLIP_STILL","dimension":{"height":375,"scaleStrategy":"COVER","width":665},"features":{"graybox":false}},
  "imageParamsForStandardBoxart": {"artworkType":"SDP","dimension":{"height":192,"width":342},"features":{"enableLockBadgeChecks":true,"fallbackStrategy":"STILL"}},
  "imageParamsForStandardBoxartHighRes": {"artworkType":"SDP","dimension":{"height":375,"width":665},"features":{"enableLockBadgeChecks":true,"fallbackStrategy":"STILL"}},
  "imageParamsForVerticalBackgroundFallback": {"artworkType":"ECLIPSE_BOXART_BACKGROUND","dimension":{"width":500},"formats":["WEBP","JPG","PNG"]},
  "imageParamsForVerticalBillboardBackground": {"artworkType":"VERTICAL_BILLBOARD_PLUS","dimension":{"height":1000,"width":640},"formats":["WEBP","JPG","PNG"]}
}"#;
pub(crate) const UPDATE_PAGE_OPERATION: &str = "UpdatePage";
/// Persisted query of the `UpdatePage` mutation of the web UI (seen 2026-12-24,
/// docs/qa/NF-OBS-REFRESH.md "UpdatePage", lead decision 164). A new web UI build can drop it;
/// the answer is then a GraphQL error and the home stays as it is.
pub(crate) const UPDATE_PAGE_ID: &str = "d7ba2a51-1706-49cc-bd21-5e851068fa7d";
pub(crate) const UPDATE_PAGE_VERSION: u32 = 102;
/// `carouselPageSize` of the web UI's `GetBrowsePage` (docs/qa/NF-OBS-REFRESH.md).
pub(crate) const UPDATE_CAROUSEL_PAGE_SIZE: usize = 18;
/// Unified entity kinds that are videos (others, such as games, are skipped).
const VIDEO_KINDS: [&str; 5] = ["Movie", "Show", "Episode", "Season", "Supplemental"];

/// Why the Pinot page could not be used. `Display` is the kind only (for the log line
/// `[catalog] pinot failed: <kind>; using loco`), never a value of the page or the answer.
#[derive(Debug, Clone, PartialEq)]
pub enum PinotError {
    /// The `/browse` HTML has no `netflix.reactContext`.
    NoContext,
    /// The reactContext has no `models.graphql`.
    NoGraphql,
    /// `models.graphql.data` is missing or not an object.
    GraphqlData,
    /// The page has no Pinot page, the HTML has no `ROOT_QUERY` and it looks like the profile
    /// gate ("who is watching", `is_profile_gate`, **[不確定]**). DEF-NF-PINOT-GATE: the web gate
    /// has the cache too (docs/qa/DEF-NF-PINOT-NOCACHE.md item 32), so a gate page with
    /// `ROOT_QUERY` does not get this kind.
    ProfileGate,
    /// The page has no Pinot page, but the HTML has `ROOT_QUERY` outside the reactContext text
    /// that `msl::react_context` parses (DEF-NF-PINOT-GATE).
    CacheOutside,
    /// A field is missing or has another type.
    Field(&'static str),
    /// A non-200 status.
    Http(u16),
    /// A GraphQL answer with `errors`.
    Errors,
    /// Connection errors (after the retries).
    Network,
    /// `FetchMoreSections` sent the maximum number of times without any row.
    FetchMoreLimit,
    /// `FetchMoreSections` gave the same `endCursor` again, without any row.
    CursorStuck,
}

impl std::fmt::Display for PinotError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PinotError::NoContext => f.write_str("no reactContext"),
            PinotError::NoGraphql => f.write_str("no graphql"),
            PinotError::GraphqlData => f.write_str("graphql data not object"),
            PinotError::ProfileGate => f.write_str("profile gate"),
            PinotError::CacheOutside => f.write_str("cache outside reactContext"),
            PinotError::Field(n) => write!(f, "field {n}"),
            PinotError::Http(c) => write!(f, "http {c}"),
            PinotError::Errors => f.write_str("graphql error"),
            PinotError::Network => f.write_str("network"),
            PinotError::FetchMoreLimit => f.write_str("fetch-more limit"),
            PinotError::CursorStuck => f.write_str("cursor stuck"),
        }
    }
}

/// One carousel section: a home row.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RowSection {
    pub id: String,
    /// `displayString`.
    pub name: String,
    /// Row kind, as the `loco` contexts (see `context`).
    pub context: String,
    /// Video ids of the entities, in order, without duplicates.
    pub ids: Vec<u64>,
    /// The entities connection has a next page (`pageInfo.hasNextPage`).
    pub more: bool,
    /// `totalCount` of the entities connection, when given.
    pub total: Option<usize>,
    /// The cards the entities carry themselves (title and poster), by video id. Only entities
    /// that have both. UX-DETAIL-LINKS: the genre page takes its cards from here and asks
    /// `videos` only for the ids not in this list.
    pub cards: Vec<(u64, EntityCard)>,
}

/// Title and poster of a unified entity of a `GetBrowsePage` / `FetchMoreSections` answer.
/// Field names `title` and `boxart.url` **[不確定]**: seen as keys of the `Movie`/`Show`
/// entities of other operations (docs/qa/UX-DETAIL-SIMILAR.md), not in these answers.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EntityCard {
    /// `__typename`.
    pub kind: String,
    pub title: String,
    pub poster: (String, u32, u32),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SectionKind {
    Row(RowSection),
    /// `PinotSingleItemSection`: the promoted entity (None: not a video, or no entity).
    Billboard(Option<Promoted>),
    Other,
}

/// The promoted entity of a billboard (DEF-BILLBOARD-UNAVAILABLE, lead decision 134).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Promoted {
    /// A `Movie` or `Show`: its video id.
    Video(u64),
    /// A `Season`, `Episode` or `Supplemental` with a link to exactly 1 `Show`: the video id of
    /// that show.
    ShowOf(u64),
    /// A `Season`, `Episode` or `Supplemental` without a link to exactly 1 `Show`: its kind and
    /// the key names of its object (sorted, without arguments). Not shown, never played.
    Skipped { kind: String, keys: Vec<String> },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Section {
    /// `edges[].cursor` of this section: `sectionsAfterCursor` of the section after it.
    pub cursor: Option<String>,
    pub kind: SectionKind,
}

/// A batch of sections, with the cursor and flag to ask for the next batch.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sections {
    pub sections: Vec<Section>,
    pub end_cursor: Option<String>,
    pub has_next: bool,
}

/// The Pinot home page of one `/browse` read.
#[derive(Debug, Clone, PartialEq)]
pub struct PinotPage {
    /// When `/browse` was read.
    pub(crate) at: Instant,
    /// `pageId` of `FetchMoreSections`.
    pub(crate) page_id: String,
    pub(crate) first: Sections,
    /// The version and the events of the page (REQ-UX-089).
    pub(crate) meta: PageMeta,
    /// Where the GraphQL cache was read (lead decision 120).
    pub(crate) source: CacheSource,
    /// The notifications of the same cache (UX-NOTIFY). None: the cache has none.
    pub(crate) notifications: Option<Vec<Notification>>,
}

/// One notification of `ROOT_QUERY.notifications(...)` (UX-NOTIFY, REQ-UX-061): the texts and the
/// picture as the service gives them. Never logged (only the counts).
#[derive(Debug, Clone, PartialEq)]
pub struct Notification {
    pub id: String,
    pub is_read: bool,
    /// `text.header` and `text.body`.
    pub header: String,
    pub body: String,
    /// `image.url` (the size is the one the list draws).
    pub image: Option<crate::catalog::Image>,
    /// `trackingInfo.titleId`: the title the notification opens. None: it opens nothing.
    pub title_id: Option<u64>,
}

/// Size of a notification picture in the list (`Notification::image`): the key of its cache file.
pub const NOTIFICATION_IMAGE: (u32, u32) = (192, 108);

/// The notifications of the GraphQL `cache`: `ROOT_QUERY.notifications(...)` (any arguments, the
/// key starts with `notifications(`), a `NotificationsConnection` whose `edges[].node` links to a
/// `Notification`. None: no `notifications` in the cache (not an error). A connection without
/// edges gives an empty list. An edge without a node, or a node without `id`, is left out.
pub fn notifications(cache: &Value) -> Option<Vec<Notification>> {
    let root = cache.get("ROOT_QUERY")?;
    let conn = deref(cache, arg_field(root, "notifications")?);
    if !conn.is_object() {
        return None;
    }
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    Some(
        nodes(cache, conn)
            .filter_map(|n| {
                let id = n.get("id").and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| n.to_string())))?;
                let t = n.get("text").map(|t| deref(cache, t));
                let image = n
                    .get("image")
                    .map(|i| deref(cache, i))
                    .and_then(|i| i.get("url").and_then(Value::as_str))
                    .filter(|u| !u.is_empty())
                    .map(|u| crate::catalog::Image { url: u.to_string(), width: NOTIFICATION_IMAGE.0, height: NOTIFICATION_IMAGE.1 });
                let title_id = n.get("trackingInfo").map(|t| deref(cache, t)).and_then(|t| t.get("titleId")).and_then(id_num).filter(|id| *id != 0);
                Some(Notification {
                    id,
                    is_read: n.get("isRead").and_then(Value::as_bool).unwrap_or(false),
                    header: t.map_or(String::new(), |t| text(t, "header")),
                    body: t.map_or(String::new(), |t| text(t, "body")),
                    image,
                    title_id,
                })
            })
            .collect(),
    )
}

/// What the page says about its own update (REQ-UX-089, docs/design/UX-HOME-REFRESH.md).
/// **[不確定]** qa recorded the type names (`PinotExitPlayerEventListener`,
/// `PinotTimeoutEventListener` with `timestamp`, `PinotPageUpdateAction`) but not the field
/// names of the action id and the page version. They are read as `version` of the page and
/// `actionId` (else `id`) of an action in `actions`. A different shape gives no event, so no
/// request is sent.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct PageMeta {
    /// `version` of the page: `pageVersion` of `UpdatePage`.
    pub version: Option<String>,
    /// The action id of the exit-player event.
    pub exit_action: Option<String>,
    /// `timestamp` of each timeout event, in Unix milliseconds.
    pub timeouts_ms: Vec<u64>,
}

impl PageMeta {
    /// The home can be updated after a playback: it has the page version and an action.
    pub(crate) fn can_update(&self) -> bool {
        self.version.is_some() && self.exit_action.is_some()
    }

    /// Time from `now_ms` (Unix ms) to the earliest timeout in the future.
    pub(crate) fn timeout_in(&self, now_ms: u64) -> Option<std::time::Duration> {
        self.timeouts_ms.iter().filter(|t| **t > now_ms).min().map(|t| std::time::Duration::from_millis(t - now_ms))
    }
}

/// A string or a number as a string.
fn text_of(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| n.to_string()))
}

/// Unix milliseconds of a `timestamp`: a number or a digit string; below 10^11 it is seconds.
fn timestamp_ms(v: &Value) -> Option<u64> {
    let n = id_num(v)?;
    Some(if n < 100_000_000_000 { n.saturating_mul(1000) } else { n })
}

/// The listeners of `node` (`eventListeners`).
fn listeners<'a>(cache: &'a Value, node: &'a Value) -> impl Iterator<Item = &'a Value> {
    node.get("eventListeners").map(|l| deref(cache, l)).and_then(Value::as_array).into_iter().flatten().map(move |l| deref(cache, l))
}

/// The id of the action a listener runs: `PinotPageUpdateAction` first, else any action with an id.
fn action_id(cache: &Value, listener: &Value) -> Option<String> {
    let acts: Vec<&Value> = listener.get("actions").map(|a| deref(cache, a)).and_then(Value::as_array).into_iter().flatten().map(|a| deref(cache, a)).collect();
    let id = |a: &&Value| a.get("actionId").or_else(|| a.get("id")).and_then(text_of);
    acts.iter().filter(|a| typename(cache, a) == "PinotPageUpdateAction").find_map(id).or_else(|| acts.iter().find_map(id)).or_else(|| listener.get("actionId").and_then(text_of))
}

/// The events of `page` and of its sections in `conn`.
fn page_meta(cache: &Value, page: &Value, conn: &Value) -> PageMeta {
    let mut meta = PageMeta { version: page.get("version").and_then(text_of), ..PageMeta::default() };
    let sections = conn.get("edges").and_then(Value::as_array).into_iter().flatten().filter_map(|e| e.get("node")).map(|n| deref(cache, n));
    for l in std::iter::once(page).chain(sections).flat_map(|n| listeners(cache, n)) {
        match typename(cache, l) {
            "PinotExitPlayerEventListener" if meta.exit_action.is_none() => meta.exit_action = action_id(cache, l),
            "PinotTimeoutEventListener" => meta.timeouts_ms.extend(l.get("timestamp").and_then(timestamp_ms)),
            _ => {}
        }
    }
    meta
}

/// Where `from_html` and `from_page` read the GraphQL cache (DEF-NF-PINOT-GATE, lead decision 120).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum CacheSource {
    /// `models.graphql` of the parsed `netflix.reactContext`; the HTML has no `ASSIGNMENT` script.
    Context,
    /// The `ASSIGNMENT` script: the reactContext has no `models.graphql`.
    Assignment,
    /// The reactContext has `models.graphql` and the HTML has an `ASSIGNMENT` script too: the
    /// reactContext one is read, the script is not.
    ContextOverAssignment,
}

impl CacheSource {
    /// The log line for the catalog (`[catalog] pinot cache: <note>`), None for `Context`.
    /// No value or id of the page.
    pub(crate) fn note(self) -> Option<&'static str> {
        match self {
            CacheSource::Context => None,
            CacheSource::Assignment => Some("read from models.graphql assignment"),
            CacheSource::ContextOverAssignment => Some("read from reactContext; models.graphql assignment not read"),
        }
    }
}

/// The start of the `<script>` with the Pinot cache outside `netflix.reactContext = ...;`
/// (docs/qa/DEF-NF-PINOT-GATE.md): `netflix.reactContext.models.graphql = JSON.parse(<string>);`.
const ASSIGNMENT: &str = r"^\s*netflix\.reactContext\.models\.graphql\s*=\s*JSON\.parse\(";

/// The bodies of the `<script>` elements of `html`, in order.
fn scripts(html: &str) -> impl Iterator<Item = &str> {
    html.match_indices("<script").filter_map(move |(i, _)| {
        let rest = &html[i..];
        let body = &rest[rest.find('>')? + 1..];
        Some(&body[..body.find("</script")?])
    })
}

/// The body of the first `<script>` that starts with `ASSIGNMENT`, after that start.
fn assignment_script(html: &str) -> Option<&str> {
    let re = regex::Regex::new(ASSIGNMENT).unwrap();
    scripts(html).find_map(|b| re.find(b).map(|m| &b[m.end()..]))
}

/// The cache of the `ASSIGNMENT` script: its argument is one JS string literal, then `)` and
/// an optional `;` end the script. The string is the JSON of the cache. None: no such script,
/// another form, or not JSON. Nothing else is read and no JS is run (lead decision 120 item 3).
fn assigned_graphql(html: &str) -> Option<Value> {
    let rest = assignment_script(html)?.trim_start();
    let (text, n) = crate::msl::js_string_literal(rest)?;
    let tail = rest[n..].trim_start().strip_prefix(')')?.trim();
    if !(tail.is_empty() || tail == ";") {
        return None;
    }
    serde_json::from_str(&text).ok()
}

/// Strings of the profile gate page. **[不確定]** The gate HTML was not recorded (qa clicked the
/// profile before reading it, docs/qa/TD-NF-HOME-PINOT.md): these are the class names of the
/// gate (`profile-gate-label`, `profile-gate-container`, `list-profiles`) and the name of its
/// former route `/ProfilesGate`. They only name the failure kind; the home falls back to `loco`
/// in every case.
const GATE_MARKERS: [&str; 3] = ["profile-gate", "list-profiles", "ProfilesGate"];

/// The page looks like the profile gate (`GATE_MARKERS`). The HTML stays in memory.
fn is_profile_gate(html: &str) -> bool {
    GATE_MARKERS.iter().any(|m| html.contains(m))
}

impl PinotError {
    /// The page has no readable cache or Pinot page (not a field of the page or a request
    /// error), and a reactContext or a cache string: `pinot_page` then logs `CacheDiag`.
    pub(crate) fn cache_miss(&self) -> bool {
        matches!(
            self,
            PinotError::NoGraphql
                | PinotError::GraphqlData
                | PinotError::Field("ROOT_QUERY" | "pinotBrowsePage")
                | PinotError::ProfileGate
                | PinotError::CacheOutside
        )
    }
}

/// Where a string first is in the `/browse` HTML (DEF-NF-PINOT-GATE).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Spot {
    /// Not in the HTML.
    None,
    /// In the reactContext text that `msl::react_context` parses.
    Inside,
    /// In the HTML, but not in that text (or the page has no reactContext).
    Outside,
}

impl std::fmt::Display for Spot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Spot::None => "none",
            Spot::Inside => "inside",
            Spot::Outside => "outside",
        })
    }
}

fn spot(html: &str, what: &str) -> Spot {
    match (html.find(what), crate::msl::react_context_span(html)) {
        (None, _) => Spot::None,
        (Some(i), Some(r)) if r.contains(&i) => Spot::Inside,
        _ => Spot::Outside,
    }
}

/// Longest assignment name printed by `CacheDiag`.
const SCRIPT_NAME_MAX: usize = 60;

/// The name at the start of the `<script>` that has `pos` (for example `netflix.reactContext`):
/// only `[A-Za-z0-9_.]`, at most `SCRIPT_NAME_MAX` characters, starting with a letter or `_`.
/// None when `pos` is not in a script or the script does not start with a name.
fn script_name(html: &str, pos: usize) -> Option<String> {
    let before = &html[..pos];
    let open = before.rfind("<script")?;
    if before[open..].contains("</script") {
        return None;
    }
    let body = open + before[open..].find('>')? + 1;
    let name: String = before[body..]
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '.')
        .take(SCRIPT_NAME_MAX)
        .collect();
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_').then_some(name)
}

/// Structure of a `/browse` HTML without a readable Pinot cache (lead decision 2, issue #362):
/// only where `ROOT_QUERY` and `pinotBrowsePage` are, and the assignment name of the script with
/// `ROOT_QUERY`. `Display`: `ROOT_QUERY <spot>, pinotBrowsePage <spot>, script <name or ->`.
/// No value of the page, no HTML, no id.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CacheDiag {
    pub root: Spot,
    pub page: Spot,
    pub script: Option<String>,
}

impl std::fmt::Display for CacheDiag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ROOT_QUERY {}, pinotBrowsePage {}, script {}", self.root, self.page, self.script.as_deref().unwrap_or("-"))
    }
}

pub(crate) fn cache_diag(html: &str) -> CacheDiag {
    CacheDiag {
        root: spot(html, "ROOT_QUERY"),
        page: spot(html, "pinotBrowsePage"),
        script: html.find("ROOT_QUERY").and_then(|i| script_name(html, i)),
    }
}

/// The kind of a missing cache or page from the HTML (DEF-NF-PINOT-GATE, lead decision 4):
/// `ROOT_QUERY` outside the parsed reactContext: `CacheOutside`; no `ROOT_QUERY` and the gate
/// strings: `ProfileGate`; else the kind stays.
fn gate_kind(html: &str, r: Result<PinotPage, PinotError>) -> Result<PinotPage, PinotError> {
    r.map_err(|e| match e {
        PinotError::NoContext | PinotError::NoGraphql | PinotError::GraphqlData | PinotError::Field("ROOT_QUERY" | "pinotBrowsePage") => {
            match spot(html, "ROOT_QUERY") {
                Spot::Outside => PinotError::CacheOutside,
                Spot::None if is_profile_gate(html) => PinotError::ProfileGate,
                _ => e,
            }
        }
        e => e,
    })
}

/// The Pinot page of a `/browse` HTML (its reactContext, then `from_context`, then the gate check).
pub fn from_html(html: &str, at: Instant) -> Result<PinotPage, PinotError> {
    match crate::msl::react_context(html) {
        None => gate_kind(html, Err(PinotError::NoContext)),
        Some(Err(_)) => gate_kind(html, Err(PinotError::Field("reactContext"))),
        Some(Ok(ctx)) => from_page(html, &ctx, at),
    }
}

/// `from_html` with the reactContext `ctx` of `html` already parsed (`Site::parse`). Without
/// `models.graphql` in `ctx`, the cache of the `ASSIGNMENT` script (lead decision 120).
pub fn from_page(html: &str, ctx: &Value, at: Instant) -> Result<PinotPage, PinotError> {
    let r = match ctx.pointer("/models/graphql") {
        Some(g) => from_graphql(g, at).map(|p| PinotPage {
            source: if assignment_script(html).is_some() { CacheSource::ContextOverAssignment } else { CacheSource::Context },
            ..p
        }),
        None => match assigned_graphql(html) {
            Some(g) => from_graphql(&g, at).map(|p| PinotPage { source: CacheSource::Assignment, ..p }),
            None => Err(PinotError::NoGraphql),
        },
    };
    gate_kind(html, r)
}

/// The Pinot page in a parsed `netflix.reactContext`.
pub fn from_context(ctx: &Value, at: Instant) -> Result<PinotPage, PinotError> {
    from_graphql(ctx.pointer("/models/graphql").ok_or(PinotError::NoGraphql)?, at)
}

/// The Pinot page in a `models.graphql` value.
fn from_graphql(graphql: &Value, at: Instant) -> Result<PinotPage, PinotError> {
    let cache = graphql.get("data").filter(|v| v.is_object()).ok_or(PinotError::GraphqlData)?;
    let root = cache.get("ROOT_QUERY").ok_or(PinotError::Field("ROOT_QUERY"))?;
    let page = deref(cache, arg_field(root, "pinotBrowsePage").ok_or(PinotError::Field("pinotBrowsePage"))?);
    let page_id = page.get("id").and_then(Value::as_str).ok_or(PinotError::Field("id"))?.to_string();
    let conn = deref(cache, arg_field(page, "sections").ok_or(PinotError::Field("sections"))?);
    let meta = page_meta(cache, page, conn);
    Ok(PinotPage { at, page_id, first: parse_sections(cache, conn)?, meta, source: CacheSource::Context, notifications: notifications(cache) })
}

/// Follow an Apollo `{"__ref": key}` link in `cache` (the object itself when it is not a link or
/// the key is not in the cache).
fn deref<'a>(cache: &'a Value, v: &'a Value) -> &'a Value {
    match v.get("__ref").and_then(Value::as_str) {
        Some(k) => cache.get(k).unwrap_or(v),
        None => v,
    }
}

/// Field `name`, also when it is keyed with its arguments (`name({...})`).
fn arg_field<'a>(obj: &'a Value, name: &str) -> Option<&'a Value> {
    obj.get(name).or_else(|| {
        obj.as_object()?.iter().find(|(k, _)| k.strip_prefix(name).is_some_and(|r| r.starts_with('('))).map(|(_, v)| v)
    })
}

/// `__typename` of `v`, or the type part of its `__ref` key.
fn typename<'a>(cache: &'a Value, v: &'a Value) -> &'a str {
    deref(cache, v)
        .get("__typename")
        .and_then(Value::as_str)
        .or_else(|| v.get("__ref").and_then(Value::as_str).and_then(|k| k.split(':').next()))
        .unwrap_or("")
}

fn id_num(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

/// The video id of a unified entity: its `videoId`, or the `videoId` in its `__ref` key
/// (`Movie:{"videoId":1}`). None for other kinds (games, channels, ...).
fn video_id(cache: &Value, v: &Value) -> Option<u64> {
    if !VIDEO_KINDS.contains(&typename(cache, v)) {
        return None;
    }
    deref(cache, v).get("videoId").and_then(id_num).or_else(|| {
        let key = v.get("__ref")?.as_str()?;
        let args: Value = serde_json::from_str(key.split_once(':')?.1).ok()?;
        args.get("videoId").and_then(id_num)
    })
}

fn nodes<'a>(cache: &'a Value, conn: &'a Value) -> impl Iterator<Item = &'a Value> {
    conn.get("edges").and_then(Value::as_array).into_iter().flatten().filter_map(move |e| e.get("node").map(|n| deref(cache, n)))
}

/// The row kind of a carousel, as the `loco` contexts (docs/catalog/api.md 2.1):
/// 1. `loggingData.listContext` when it is a string. **[不確定]** not seen.
/// 2. `continueWatching` when an entity is a `PinotContinueWatchingEntityTreatment`, `topTen` when
///    one is a `PinotRankedBoxshotEntityTreatment` (R-UXDATA A4).
/// 3. `queue` (我的清單) when the section has a `PinotAddToPlaylistEventListener`
///    (R-UXDATA A3). **[不確定]** other rows may have it too.
/// 4. Else empty.
fn context(cache: &Value, node: &Value, entities: &[&Value]) -> String {
    if let Some(c) = node.get("loggingData").map(|l| deref(cache, l)).and_then(|l| l.get("listContext")).and_then(Value::as_str) {
        return c.to_string();
    }
    let kinds: Vec<&str> = entities.iter().map(|e| typename(cache, e)).collect();
    if kinds.contains(&"PinotContinueWatchingEntityTreatment") {
        return "continueWatching".into();
    }
    if kinds.contains(&"PinotRankedBoxshotEntityTreatment") {
        return "topTen".into();
    }
    let listeners = node.get("eventListeners").map(|l| deref(cache, l)).and_then(Value::as_array);
    if listeners.into_iter().flatten().any(|l| typename(cache, l) == "PinotAddToPlaylistEventListener") {
        return "queue".into();
    }
    String::new()
}

fn parse_row(cache: &Value, node: &Value) -> Result<RowSection, PinotError> {
    let id = node.get("id").and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| n.to_string())));
    let id = id.ok_or(PinotError::Field("section id"))?;
    let conn = deref(cache, arg_field(node, "entities").ok_or(PinotError::Field("entities"))?);
    if !conn.get("edges").is_some_and(Value::is_array) {
        return Err(PinotError::Field("entities.edges"));
    }
    let entities: Vec<&Value> = nodes(cache, conn).collect();
    let mut ids = Vec::new();
    for e in &entities {
        if let Some(id) = e.get("unifiedEntity").and_then(|u| video_id(cache, u)).filter(|id| !ids.contains(id)) {
            ids.push(id);
        }
    }
    let mut cards = Vec::new();
    for e in &entities {
        let Some(u) = e.get("unifiedEntity") else { continue };
        let Some(id) = video_id(cache, u) else { continue };
        if cards.iter().any(|(i, _)| *i == id) {
            continue;
        }
        let u = deref(cache, u);
        let title = u.get("title").and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty());
        let art = u.get("boxart").map(|b| deref(cache, b));
        let url = art.and_then(|b| b.get("url")).and_then(Value::as_str).filter(|x| !x.is_empty());
        if let (Some(title), Some(url)) = (title, url) {
            let dim = |k: &str, d: u32| art.and_then(|b| b.get(k)).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).unwrap_or(d);
            cards.push((id, EntityCard { kind: typename(cache, u).to_string(), title: title.to_string(), poster: (url.to_string(), dim("width", 342), dim("height", 192)) }));
        }
    }
    let info = conn.get("pageInfo").map(|p| deref(cache, p));
    Ok(RowSection {
        cards,
        name: node.get("displayString").and_then(Value::as_str).unwrap_or_default().to_string(),
        context: context(cache, node, &entities),
        more: info.and_then(|p| p.get("hasNextPage")).and_then(Value::as_bool).unwrap_or(false),
        total: conn.get("totalCount").and_then(Value::as_u64).map(|n| n as usize),
        id,
        ids,
    })
}

fn parse_billboard(cache: &Value, node: &Value) -> Option<Promoted> {
    let entity = deref(cache, arg_field(node, "entity")?);
    let promoted = arg_field(entity, "promotedEntity").or_else(|| arg_field(entity, "unifiedEntity"))?;
    promoted_entity(cache, promoted)
}

/// The billboard entity `v` (a link or an object). A `Season`, `Episode` or `Supplemental` is
/// never played: its fields are searched for links to a `Show` (`__ref` or an inline object, any
/// key name, triage 7.2). `cache` is `Value::Null` when there are no links to follow.
pub(crate) fn promoted_entity(cache: &Value, v: &Value) -> Option<Promoted> {
    let id = video_id(cache, v)?;
    let kind = typename(cache, v);
    if matches!(kind, "Movie" | "Show") {
        return Some(Promoted::Video(id));
    }
    let obj = deref(cache, v);
    let mut shows: Vec<u64> = Vec::new();
    for f in obj.as_object().into_iter().flat_map(|o| o.values()) {
        if !f.is_object() || typename(cache, f) != "Show" {
            continue;
        }
        if let Some(s) = video_id(cache, f).filter(|s| !shows.contains(s)) {
            shows.push(s);
        }
    }
    if let [show] = shows[..] {
        return Some(Promoted::ShowOf(show));
    }
    let mut keys: Vec<String> = obj.as_object().into_iter().flat_map(|o| o.keys()).map(|k| k.split('(').next().unwrap_or_default().to_string()).collect();
    keys.sort();
    keys.dedup();
    Some(Promoted::Skipped { kind: name_or_mark(kind).to_string(), keys: keys.iter().map(|k| name_or_mark(k).to_string()).collect() })
}

/// A sections connection (`edges`, `pageInfo`). `cache` is `Value::Null` for an answer without
/// links.
fn parse_sections(cache: &Value, conn: &Value) -> Result<Sections, PinotError> {
    let edges = conn.get("edges").and_then(Value::as_array).ok_or(PinotError::Field("sections.edges"))?;
    let mut sections = Vec::new();
    for edge in edges {
        let node = deref(cache, edge.get("node").ok_or(PinotError::Field("sections.node"))?);
        let kind = match node.get("__typename").and_then(Value::as_str) {
            Some("PinotCarouselSection") => SectionKind::Row(parse_row(cache, node)?),
            Some("PinotSingleItemSection") => SectionKind::Billboard(parse_billboard(cache, node)),
            _ => SectionKind::Other,
        };
        sections.push(Section { cursor: edge.get("cursor").and_then(Value::as_str).map(str::to_string), kind });
    }
    let info = conn.get("pageInfo").map(|p| deref(cache, p));
    let end_cursor = info
        .and_then(|p| p.get("endCursor"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| sections.last().and_then(|s| s.cursor.clone()));
    Ok(Sections { sections, end_cursor, has_next: info.and_then(|p| p.get("hasNextPage")).and_then(Value::as_bool).unwrap_or(false) })
}

/// JSON body of a `FetchMoreSections` request: `count` sections after the section cursor
/// `after`, each with up to `carousel` entities. The cursor is a value the service gave
/// (`pageInfo.endCursor` or `edges[].cursor`), sent as is; never `null` (the web UI sends a cursor
/// in every request, lead decision 122).
pub(crate) fn fetch_more_body(page_id: &str, after: &str, count: usize, carousel: usize) -> String {
    let mut vars: serde_json::Map<String, Value> = serde_json::from_str(FETCH_MORE_VARIABLES).expect("FETCH_MORE_VARIABLES is JSON");
    vars.insert("pageId".into(), json!(page_id));
    vars.insert("sectionsAfterCursor".into(), json!(after));
    vars.insert("sectionCount".into(), json!(count));
    vars.insert("carouselPageSize".into(), json!(carousel));
    json!({
        "operationName": FETCH_MORE_OPERATION,
        "variables": vars,
        "extensions": {"persistedQuery": {"id": FETCH_MORE_ID, "version": FETCH_MORE_VERSION}}
    })
    .to_string()
}

/// JSON body of an `UpdatePage` mutation (REQ-UX-089): the page id and version of the home data
/// and the action id of the event. The other variables are those of the web UI's page requests
/// (`FETCH_MORE_VARIABLES`, `carouselPageSize` 18, `sectionCount` 8).
pub(crate) fn update_page_body(page_id: &str, version: &str, action_id: &str) -> String {
    let mut vars: serde_json::Map<String, Value> = serde_json::from_str(FETCH_MORE_VARIABLES).expect("FETCH_MORE_VARIABLES is JSON");
    vars.insert("carouselPageSize".into(), json!(UPDATE_CAROUSEL_PAGE_SIZE));
    vars.insert("sectionCount".into(), json!(SECTION_COUNT));
    vars.insert("input".into(), json!({"pageId": page_id, "pageVersion": version, "actionData": [{"actionId": action_id}]}));
    json!({
        "operationName": UPDATE_PAGE_OPERATION,
        "variables": vars,
        "extensions": {"persistedQuery": {"id": UPDATE_PAGE_ID, "version": UPDATE_PAGE_VERSION}}
    })
    .to_string()
}

/// The answer of `UpdatePage`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum UpdateAnswer {
    /// No `modifiedPage`: the page stays.
    Unchanged,
    /// `PinotModifiedPageResponse`: the new page (its version and sections).
    Modified { version: Option<String>, sections: Sections },
    /// The service does not know the page (a `__typename` with `NotFound`): the web UI builds it
    /// again, so the home is read again.
    NotFound,
}

/// Read an `UpdatePage` answer (`data.updatePinotPage`). **[不確定]** The shape of `modifiedPage`
/// is that of a page: `version` and `sections` with `edges`/`pageInfo` (no links).
pub(crate) fn parse_update_page(text: &str) -> Result<UpdateAnswer, PinotError> {
    let v: Value = serde_json::from_str(text).map_err(|_| PinotError::Field("json"))?;
    if v.get("errors").and_then(Value::as_array).is_some_and(|e| !e.is_empty()) {
        return Err(PinotError::Errors);
    }
    let node = v.pointer("/data/updatePinotPage").filter(|p| p.is_object()).ok_or(PinotError::Field("data.updatePinotPage"))?;
    if let Some(page) = node.get("modifiedPage").filter(|p| p.is_object()) {
        let (sections, _) = parse_update_sections(page);
        return Ok(UpdateAnswer::Modified { version: page.get("version").and_then(text_of), sections });
    }
    let kind = node.get("__typename").and_then(Value::as_str).unwrap_or_default();
    Ok(if kind.contains("NotFound") { UpdateAnswer::NotFound } else { UpdateAnswer::Unchanged })
}

/// Most lines of the shape log of an `UpdatePage` answer.
const SHAPE_MAX_LINES: usize = 40;

/// A key name for the shape log: itself if plain, else `?`.
fn shape_key(k: &str) -> String {
    let ok = !k.is_empty() && k.len() <= 40 && k.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
    if ok { k.to_string() } else { "?".to_string() }
}

fn shape_type(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// `key:type,...` of an object (no values), or the type of a non-object.
fn shape_keys(v: &Value) -> String {
    match v.as_object() {
        Some(o) => o.iter().map(|(k, x)| format!("{}:{}", shape_key(k), shape_type(x))).collect::<Vec<_>>().join(","),
        None => shape_type(v).to_string(),
    }
}

/// Shape log lines of the `sections` of a `modifiedPage`: the element count, then one line per
/// element with key names and value types. Never a value. At most `SHAPE_MAX_LINES` lines.
fn sections_shape_lines(sections: Option<&Value>, items: &[&Value]) -> Vec<String> {
    let mut out = vec![format!("[nfpage] modifiedPage.sections type={} elements={}", sections.map_or("missing", shape_type), items.len())];
    for (i, e) in items.iter().enumerate() {
        if out.len() >= SHAPE_MAX_LINES {
            out.push(format!("[nfpage] more={}", items.len() - i));
            break;
        }
        let node = e.get("node").filter(|n| n.is_object());
        out.push(format!("[nfpage] [{i}] {{{}}} node{{{}}}", shape_keys(e), node.map(shape_keys).unwrap_or_default()));
    }
    out
}

/// The sections of an `UpdatePage` `modifiedPage`, one by one (DEF-HOME-UPDATEPAGE-2). A section
/// that cannot be read or is of an unknown type is skipped and counted; the others stay. The
/// `sections` may be a connection (`edges`) or a plain array. Prints `sections=<n> skipped=<m>`,
/// and the shape (no values) when something is skipped or `sections` is not a connection.
fn parse_update_sections(page: &Value) -> (Sections, usize) {
    let raw = arg_field(page, "sections");
    let is_conn = raw.is_some_and(|c| c.get("edges").is_some_and(Value::is_array));
    let edges: Vec<&Value> = match raw {
        Some(c) if is_conn => c["edges"].as_array().map(|a| a.iter().collect()).unwrap_or_default(),
        Some(Value::Array(a)) => a.iter().collect(),
        _ => Vec::new(),
    };
    let mut sections = Vec::new();
    let mut skipped = 0usize;
    for edge in &edges {
        let node = deref(&Value::Null, edge.get("node").unwrap_or(edge));
        let kind = match node.get("__typename").and_then(Value::as_str) {
            Some("PinotCarouselSection") => parse_row(&Value::Null, node).ok().map(SectionKind::Row),
            Some("PinotSingleItemSection") => Some(SectionKind::Billboard(parse_billboard(&Value::Null, node))),
            _ => None,
        };
        match kind {
            Some(kind) => sections.push(Section { cursor: edge.get("cursor").and_then(Value::as_str).map(str::to_string), kind }),
            None => skipped += 1,
        }
    }
    eprintln!("[nfpage] sections={} skipped={skipped}", edges.len());
    if skipped > 0 || !is_conn {
        for l in sections_shape_lines(raw, &edges) {
            eprintln!("{l}");
        }
    }
    let info = raw.and_then(|c| c.get("pageInfo"));
    let end_cursor = info.and_then(|p| p.get("endCursor")).and_then(Value::as_str).map(str::to_string).or_else(|| sections.last().and_then(|s| s.cursor.clone()));
    (Sections { sections, end_cursor, has_next: info.and_then(|p| p.get("hasNextPage")).and_then(Value::as_bool).unwrap_or(false) }, skipped)
}

/// The sections of a `FetchMoreSections` answer (`data.page.sections`).
pub(crate) fn parse_fetch_more(text: &str) -> Result<Sections, PinotError> {
    let v: Value = serde_json::from_str(text).map_err(|_| PinotError::Field("json"))?;
    if v.get("errors").and_then(Value::as_array).is_some_and(|e| !e.is_empty()) {
        return Err(PinotError::Errors);
    }
    let page = v.pointer("/data/page").filter(|p| p.is_object()).ok_or(PinotError::Field("data.page"))?;
    parse_sections(&Value::Null, arg_field(page, "sections").ok_or(PinotError::Field("sections"))?)
}

// ---------------------------------------------------------------------------------------------
// Genre pages (UX-DETAIL-LINKS, REQ-UX-087 (2), REQ-UX-060 (1)): `GetBrowsePage`, then
// `FetchMoreSections` as the home. Source: docs/qa/NF-OBS-GENREID.md, lead decision 174.
//
// - The `categoryId` is `genre-<genreId>`, built by the web client (`genre_category_id`); the
//   service gives no such field. `GetGenreUnifiedEntityId` is not sent.
// - The `variables` of `GetBrowsePage` are those of `FetchMoreSections` without `pageId` and
//   `sectionsAfterCursor`, with `categoryId`, `sectionCount` and a null `sectionsAfterCursor`.
//   The web UI also sends `options` (one `pageCapabilities` object); rc.2 left it out and the
//   service answered `BAD_REQUEST`. Its text is `src/netflix_page_options.json`, copied from
//   docs/qa/NF-OBS-GENREID.md (NF-OBS-BROWSEPAGE). `channelsCardV2Enabled` is in
//   `FETCH_MORE_VARIABLES` already. `viewportWidthInBoxshots` stays 8, whatever the window.

pub(crate) const BROWSE_PAGE_OPERATION: &str = "GetBrowsePage";
pub(crate) const BROWSE_PAGE_ID: &str = "45fea3f2-7662-4ecc-ad63-df2167acba79";
pub(crate) const BROWSE_PAGE_VERSION: u32 = 102;
/// The `options` variable of `GetBrowsePage`, as the web UI sends it (228 scalars, no account data).
const BROWSE_PAGE_OPTIONS: &str = include_str!("netflix_page_options.json");

/// The `categoryId` of a genre or mood page: `genre-<genreId>`, as the web UI builds it.
pub(crate) fn genre_category_id(genre_id: u64) -> String {
    format!("genre-{genre_id}")
}

/// JSON body of a `GetBrowsePage` request for `category_id` (`genre_category_id`): the
/// first `count` sections, each with up to `carousel` entities.
pub(crate) fn browse_page_body(category_id: &str, count: usize, carousel: usize) -> String {
    let mut vars: serde_json::Map<String, Value> = serde_json::from_str(FETCH_MORE_VARIABLES).expect("FETCH_MORE_VARIABLES is JSON");
    vars.insert("categoryId".into(), json!(category_id));
    vars.insert("sectionsAfterCursor".into(), Value::Null);
    vars.insert("sectionCount".into(), json!(count));
    vars.insert("carouselPageSize".into(), json!(carousel));
    vars.insert("options".into(), serde_json::from_str(BROWSE_PAGE_OPTIONS).expect("netflix_page_options.json is JSON"));
    json!({
        "operationName": BROWSE_PAGE_OPERATION,
        "variables": vars,
        "extensions": {"persistedQuery": {"id": BROWSE_PAGE_ID, "version": BROWSE_PAGE_VERSION}}
    })
    .to_string()
}

pub(crate) const SUBGENRES_OPERATION: &str = "GetGenreSubgenres";
pub(crate) const SUBGENRES_ID: &str = "563f7889-6145-41c4-a335-d3928c9edabd";
pub(crate) const SUBGENRES_VERSION: u32 = 102;

/// JSON body of a `GetGenreSubgenres` request for `category_id` (UX-NAV-GENRE, the 類型 menu of
/// the 節目 and 電影 pages). The `variables` are those of the web UI (qa, NF-OBS-GENREID):
/// `{"options":{"aroGalleryEnabled":true,"categoryFilter":["<categoryId>"]}}`.
pub(crate) fn subgenres_body(category_id: &str) -> String {
    json!({
        "operationName": SUBGENRES_OPERATION,
        "variables": {"options": {"aroGalleryEnabled": true, "categoryFilter": [category_id]}},
        "extensions": {"persistedQuery": {"id": SUBGENRES_ID, "version": SUBGENRES_VERSION}}
    })
    .to_string()
}

/// The genres of a `GetGenreSubgenres` answer and the number of entries skipped (UX-NAV-GENRE-R3).
/// Only `data.navigationMenuCategories[].subGenres[]` is read (the page's own genre,
/// `navigationMenuCategories[].id`, is not a sub genre). An entry is `id` (`genre-<n>`) and a
/// non-empty `title`; any other entry is skipped. Document order, each id once. A GraphQL error is
/// an error; no entry is an empty list (the page shows no menu).
pub(crate) fn parse_subgenres(text: &str) -> Result<(Vec<(u64, String)>, usize), PinotError> {
    let v: Value = serde_json::from_str(text).map_err(|_| PinotError::Field("json"))?;
    if v.get("errors").and_then(Value::as_array).is_some_and(|e| !e.is_empty()) {
        return Err(PinotError::Errors);
    }
    let mut out: Vec<(u64, String)> = Vec::new();
    let mut skipped = 0;
    let cats = v.pointer("/data/navigationMenuCategories").and_then(Value::as_array).into_iter().flatten();
    for sub in cats.filter_map(|c| c.get("subGenres").and_then(Value::as_array)).flatten() {
        let id = sub.get("id").and_then(Value::as_str).and_then(|s| s.strip_prefix("genre-")).and_then(|n| n.parse::<u64>().ok());
        let name = sub.get("title").and_then(Value::as_str).filter(|n| !n.is_empty());
        match (id, name) {
            (Some(id), Some(name)) => {
                if !out.iter().any(|(i, _)| *i == id) {
                    out.push((id, name.to_string()));
                }
            }
            _ => skipped += 1,
        }
    }
    Ok((out, skipped))
}

/// The page id and the sections of a `GetBrowsePage` answer (`data.page`, else
/// `data.pinotBrowsePage`).
pub(crate) fn parse_browse_page(text: &str) -> Result<(String, Sections), PinotError> {
    let v: Value = serde_json::from_str(text).map_err(|_| PinotError::Field("json"))?;
    if v.get("errors").and_then(Value::as_array).is_some_and(|e| !e.is_empty()) {
        return Err(PinotError::Errors);
    }
    let page = ["/data/page", "/data/pinotBrowsePage"]
        .iter()
        .find_map(|p| v.pointer(p).filter(|p| p.is_object()))
        .ok_or(PinotError::Field("data.page"))?;
    let page_id = page.get("id").and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| n.to_string()))).ok_or(PinotError::Field("id"))?;
    let sections = parse_sections(&Value::Null, arg_field(page, "sections").ok_or(PinotError::Field("sections"))?)?;
    Ok((page_id, sections))
}

/// Keys of `errors[].extensions` that give the kind of a GraphQL error (lead decision 122).
const ERROR_KIND_KEYS: [&str; 3] = ["classification", "errorType", "code"];

/// `s` when it is a name (letters, digits, `_`, `.`, `-`; 1 to 64 characters), else `?`. Kinds,
/// path segments and variable names are names; a value of the request never gets into the log.
fn name_or_mark(s: &str) -> &str {
    let ok = !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'));
    if ok {
        s
    } else {
        "?"
    }
}

/// The variable name of a `message` of the fixed form `Variable '<name>'` or `Variable '$<name>'`
/// (the start of the GraphQL validation messages), else None. Nothing after the name is read.
fn message_variable(msg: &str) -> Option<&str> {
    let rest = msg.strip_prefix("Variable '")?;
    let rest = rest.strip_prefix('$').unwrap_or(rest);
    let name = &rest[..rest.find('\'')?];
    let ok = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.len() <= 64
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    ok.then_some(name)
}

/// The kind of the first error of a GraphQL answer with a non-empty `errors`: the first of
/// `errorType`, `classification` in its `extensions` (a name, else `-`). None when the answer has
/// no errors. No `message` text and no other value.
pub(crate) fn first_error_kind(text: &str) -> Option<String> {
    let v: Value = serde_json::from_str(text).ok()?;
    let e = v.get("errors").and_then(Value::as_array)?.first()?;
    let ext = e.get("extensions");
    let k = ["errorType", "classification"].iter().find_map(|key| ext.and_then(|x| x.get(*key)).and_then(Value::as_str));
    Some(k.map_or("-", name_or_mark).to_string())
}

/// The structure of the `errors` of a GraphQL answer, for the log line
/// `[catalog] pinot errors: <this>` (lead decision 122):
/// `n=<count> kinds=<kinds> paths=<first path segments>`, plus ` vars=<names>` when a `message`
/// names a variable (`message_variable`). One kind and one path per error, in order, joined by
/// `,`: the kind is the `extensions` values of `ERROR_KIND_KEYS` joined by `/` (`-`: none); the
/// path is the first segment of `path` (`-`: none). No `message` text, id, cursor or other value.
pub(crate) fn errors_diag(text: &str) -> String {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    let errors = v.get("errors").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let mut kinds = Vec::new();
    let mut paths = Vec::new();
    let mut vars: Vec<&str> = Vec::new();
    for e in errors {
        let ext = e.get("extensions");
        let k: Vec<&str> = ERROR_KIND_KEYS
            .iter()
            .filter_map(|key| ext.and_then(|x| x.get(*key)).and_then(Value::as_str))
            .map(name_or_mark)
            .collect();
        kinds.push(if k.is_empty() { "-".to_string() } else { k.join("/") });
        paths.push(match e.get("path").and_then(Value::as_array).and_then(|p| p.first()) {
            Some(Value::String(s)) => name_or_mark(s).to_string(),
            Some(Value::Number(_)) => "#".to_string(),
            _ => "-".to_string(),
        });
        if let Some(name) = e.get("message").and_then(Value::as_str).and_then(message_variable)
            && !vars.contains(&name)
        {
            vars.push(name);
        }
    }
    let mut line = format!("n={} kinds={} paths={}", errors.len(), kinds.join(","), paths.join(","));
    if !vars.is_empty() {
        line.push_str(&format!(" vars={}", vars.join(",")));
    }
    line
}

/// One more log line for an answer with `errors` (DEF-GENRE-CATEGORYID-R2), the first error only:
/// `type=<errorType or classification, a name or ?, - if none> ext=<extensions key names, a name
/// each, sorted> msg=<first 120 characters of message, control characters as spaces>`. No id,
/// cursor or account value is looked for; the text is the service's own message.
pub(crate) fn errors_detail(text: &str) -> String {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    let Some(e) = v.get("errors").and_then(Value::as_array).and_then(|a| a.first()) else {
        return "type=- ext=- msg=-".into();
    };
    let ext = e.get("extensions").and_then(Value::as_object);
    let kind = ["errorType", "classification"].iter().find_map(|k| ext.and_then(|x| x.get(*k)).and_then(Value::as_str)).map_or("-", name_or_mark);
    let mut keys: Vec<&str> = ext.map(|x| x.keys().map(|k| name_or_mark(k)).collect()).unwrap_or_default();
    keys.sort_unstable();
    let keys = if keys.is_empty() { "-".to_string() } else { keys.join(",") };
    let msg: String = e.get("message").and_then(Value::as_str).unwrap_or("-").chars().take(120).map(|c| if c.is_control() { ' ' } else { c }).collect();
    format!("type={kind} ext={keys} msg={msg}")
}

/// Headers of a `FetchMoreSections` request: the web UI GraphQL headers of the search request
/// (docs/qa/DEF-NF-WEB-ORDER-obs.md O1 item 4 has the same names), with this operation name and
/// the home as the originating URL. No new identity value (lead decision 56).
pub(crate) fn headers(site: &Site, cookies: &Cookies) -> Vec<(&'static str, String)> {
    let mut h = catalog_gql::headers(site, cookies, "");
    for (k, v) in h.iter_mut() {
        match *k {
            "x-netflix.context.operation-name" => *v = FETCH_MORE_OPERATION.to_string(),
            "x-netflix.request.originating.url" => *v = crate::msl::BROWSE_URL.to_string(),
            _ => {}
        }
    }
    h
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The fake `/browse` page (tests/fixtures/pinot/browse.html): the reactContext object.
    pub(crate) fn fixture_html() -> &'static str {
        include_str!("../tests/fixtures/pinot/browse.html")
    }

    pub(crate) fn fixture_more() -> &'static str {
        include_str!("../tests/fixtures/pinot/fetch-more.json")
    }

    fn page() -> PinotPage {
        let ctx = crate::msl::react_context(fixture_html()).unwrap().unwrap();
        from_context(&ctx, Instant::now()).unwrap()
    }

    fn rows(s: &Sections) -> Vec<(String, String, String, Vec<u64>, bool)> {
        s.sections
            .iter()
            .filter_map(|s| match &s.kind {
                SectionKind::Row(r) => Some((r.id.clone(), r.name.clone(), r.context.clone(), r.ids.clone(), r.more)),
                _ => None,
            })
            .collect()
    }

    /// A page with `listeners` on the page and on its one section (REQ-UX-089).
    fn page_with(listeners: Value, section_listeners: Value) -> PinotPage {
        let ctx = json!({"models": {"graphql": {"data": {
            "ROOT_QUERY": {"pinotBrowsePage({})": {"__ref": "Page:P1"}},
            "Page:P1": {"__typename": "PinotDefaultBrowsePage", "id": "P1", "version": "v7", "eventListeners": listeners,
                "sections({})": {"edges": [{"cursor": "C0", "node": {"__ref": "Sec:S1"}}], "pageInfo": {"hasNextPage": false}}},
            "Sec:S1": {"__typename": "PinotCarouselSection", "id": "S1", "displayString": "x", "eventListeners": section_listeners,
                "entities({})": {"edges": [], "pageInfo": {}}}
        }}}});
        from_context(&ctx, Instant::now()).unwrap()
    }

    /// A cache with the notifications of a web page (UX-NOTIFY): the edges link to the nodes.
    fn notify_cache() -> Value {
        json!({
            "ROOT_QUERY": {"notifications({\"first\":8,\"options\":{}})": {"__ref": "NotificationsConnection:1"}},
            "NotificationsConnection:1": {"__typename": "NotificationsConnection", "totalCount": 3, "edges": [
                {"__typename": "NotificationEdge", "node": {"__ref": "Notification:a"}},
                {"__typename": "NotificationEdge", "node": {"__ref": "Notification:b"}},
                {"__typename": "NotificationEdge", "node": {"__ref": "Notification:gone"}},
                {"__typename": "NotificationEdge", "node": {"__ref": "Notification:c"}}
            ]},
            "Notification:a": {"__typename": "Notification", "id": "a", "isRead": false, "landingPage": null,
                "text": {"__typename": "NotificationText", "header": "H-A", "body": "B-A", "tts": "t", "textTarget": "x", "targetUrl": "u"},
                "image": {"__typename": "NotificationImage", "url": "http://img/a.jpg", "altText": "alt", "imageTarget": "x", "targetUrl": "u"},
                "trackingInfo": {"__typename": "TrackingInfo", "action": "x", "titleId": 81234567, "trackId": 9}},
            "Notification:b": {"__typename": "Notification", "id": "b", "isRead": true,
                "text": {"header": "H-B", "body": "B-B"}, "image": null,
                "trackingInfo": {"titleId": null, "trackId": 9}},
            "Notification:c": {"__typename": "Notification", "id": "c", "isRead": false,
                "text": {"header": "H-C"}, "trackingInfo": {"titleId": "70000001"}}
        })
    }

    #[test]
    fn notifications_follow_the_references() {
        let list = notifications(&notify_cache()).expect("has notifications");
        // The edge whose node is not in the cache is left out; the rest keep their order.
        assert_eq!(list.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
        let a = &list[0];
        assert_eq!((a.is_read, a.header.as_str(), a.body.as_str(), a.title_id), (false, "H-A", "B-A", Some(81234567)));
        assert_eq!(a.image.as_ref().map(|i| i.url.as_str()), Some("http://img/a.jpg"));
        // `isRead` true, `titleId` null, no image.
        let b = &list[1];
        assert_eq!((b.is_read, b.title_id, b.image.is_none()), (true, None, true));
        // A title id as a string, and no body.
        let c = &list[2];
        assert_eq!((c.title_id, c.body.as_str()), (Some(70000001), ""));
    }

    #[test]
    fn no_notifications_is_none_not_an_error() {
        assert_eq!(notifications(&json!({"ROOT_QUERY": {"other": 1}})), None);
        assert_eq!(notifications(&json!({})), None);
        // A connection without edges: the page has the bell, the list is empty.
        let c = json!({"ROOT_QUERY": {"notifications({})": {"edges": []}}});
        assert_eq!(notifications(&c), Some(Vec::new()));
        // The Pinot page of the fixture has none, and it still reads.
        assert_eq!(page().notifications, None);
    }

    #[test]
    fn the_page_has_its_notifications() {
        let mut ctx: Value = crate::msl::react_context(fixture_html()).unwrap().unwrap();
        let data = ctx.pointer_mut("/models/graphql/data").unwrap().as_object_mut().unwrap();
        let more = notify_cache();
        for (k, v) in more.as_object().unwrap() {
            if k == "ROOT_QUERY" {
                let root = data.get_mut("ROOT_QUERY").unwrap().as_object_mut().unwrap();
                for (rk, rv) in v.as_object().unwrap() {
                    root.insert(rk.clone(), rv.clone());
                }
            } else {
                data.insert(k.clone(), v.clone());
            }
        }
        let p = from_context(&ctx, Instant::now()).unwrap();
        assert_eq!(p.notifications.as_ref().map(Vec::len), Some(3));
    }

    #[test]
    fn page_events_read() {
        let exit = json!({"__typename": "PinotExitPlayerEventListener", "actions": [{"__typename": "PinotPageUpdateAction", "actionId": "ACT-1"}]});
        let timeout = |t: Value| json!({"__typename": "PinotTimeoutEventListener", "timestamp": t, "actions": [{"__typename": "PinotPageRefreshAction"}]});
        // The exit-player event on the section, the timeouts on the page (ms number, ms string, seconds).
        let p = page_with(json!([timeout(json!(2_000_000_000_000u64)), timeout(json!("1900000000000")), timeout(json!(1_700_000_000u64))]), json!([exit.clone()]));
        assert_eq!(p.meta.version.as_deref(), Some("v7"));
        assert_eq!(p.meta.exit_action.as_deref(), Some("ACT-1"));
        assert_eq!(p.meta.timeouts_ms, vec![2_000_000_000_000, 1_900_000_000_000, 1_700_000_000_000]);
        assert!(p.meta.can_update());
        // The earliest time in the future; times that passed do not count.
        let now = 1_800_000_000_000;
        assert_eq!(p.meta.timeout_in(now), Some(std::time::Duration::from_millis(100_000_000_000)));
        assert_eq!(p.meta.timeout_in(2_100_000_000_000), None);
        // Other listeners give no event; an exit-player event without an action id gives none.
        let other = page_with(json!([{"__typename": "PinotServerNotificationEventListener", "notificationMessage": "x"}]), json!([{"__typename": "PinotExitPlayerEventListener", "actions": []}]));
        assert_eq!((other.meta.exit_action.as_deref(), other.meta.timeouts_ms.len(), other.meta.can_update()), (None, 0, false));
        // The fixture has no listener: no event.
        assert_eq!(page().meta.exit_action, None);
    }

    #[test]
    fn update_page_request_keys() {
        let v: Value = serde_json::from_str(&update_page_body("PG", "v7", "ACT-1")).unwrap();
        assert_eq!(v["operationName"], "UpdatePage");
        assert_eq!(v["extensions"]["persistedQuery"], json!({"id": "d7ba2a51-1706-49cc-bd21-5e851068fa7d", "version": 102}));
        assert_eq!(v["variables"]["input"], json!({"pageId": "PG", "pageVersion": "v7", "actionData": [{"actionId": "ACT-1"}]}));
        assert_eq!((&v["variables"]["pageSize"], &v["variables"]["carouselPageSize"]), (&json!(40), &json!(18)));
        // The other variables are those of `FetchMoreSections`, but its own cursor and page id.
        let more: Value = serde_json::from_str(&fetch_more_body("PG", "C", 8, 13)).unwrap();
        let (mut a, mut b) = (v["variables"].as_object().unwrap().clone(), more["variables"].as_object().unwrap().clone());
        for k in ["input", "carouselPageSize", "sectionCount"].iter().chain(["pageId", "sectionsAfterCursor"].iter()) {
            a.remove(*k);
            b.remove(*k);
        }
        assert_eq!(a, b);
    }

    #[test]
    fn update_page_answers() {
        let none = r#"{"data": {"updatePinotPage": {"__typename": "PinotUnchangedPageResponse"}}}"#;
        assert_eq!(parse_update_page(none), Ok(UpdateAnswer::Unchanged));
        let missing = r#"{"data": {"updatePinotPage": {"__typename": "PinotPageNotFoundResponse"}}}"#;
        assert_eq!(parse_update_page(missing), Ok(UpdateAnswer::NotFound));
        assert_eq!(parse_update_page(r#"{"errors": [{"message": "x"}]}"#), Err(PinotError::Errors));
        assert_eq!(parse_update_page(r#"{"data": {}}"#), Err(PinotError::Field("data.updatePinotPage")));
        let modified = json!({"data": {"updatePinotPage": {"__typename": "PinotModifiedPageResponse", "modifiedPage": {"id": "P1", "version": 8,
            "sections": {"edges": [{"cursor": "C1", "node": {"__typename": "PinotCarouselSection", "id": "S1", "displayString": "x",
                "entities": {"edges": [{"node": {"unifiedEntity": {"__typename": "Movie", "videoId": 5}}}, {"node": {"unifiedEntity": {"__typename": "Movie", "videoId": 4}}}], "pageInfo": {"hasNextPage": false}}}}],
                "pageInfo": {"hasNextPage": false}}}}}});
        match parse_update_page(&modified.to_string()) {
            Ok(UpdateAnswer::Modified { version, sections }) => {
                assert_eq!(version.as_deref(), Some("8"));
                assert_eq!(rows(&sections).iter().map(|r| (r.0.as_str(), r.3.clone())).collect::<Vec<_>>(), vec![("S1", vec![5, 4])]);
            }
            other => panic!("{other:?}"),
        }
    }

    /// DEF-HOME-UPDATEPAGE-2: an unknown section is skipped, the others are read.
    #[test]
    fn update_page_skips_unknown_section() {
        let row = |id: &str, vid: u64| json!({"cursor": id, "node": {"__typename": "PinotCarouselSection", "id": id, "displayString": "x",
            "entities": {"edges": [{"node": {"unifiedEntity": {"__typename": "Movie", "videoId": vid}}}], "pageInfo": {"hasNextPage": false}}}});
        let text = json!({"data": {"updatePinotPage": {"modifiedPage": {"version": 9, "sections": {
            "edges": [row("S1", 5), {"cursor": "C2", "node": {"__typename": "PinotMysterySection", "secret": "tok"}}, {"cursor": "C3"}, row("S2", 6)],
            "pageInfo": {"hasNextPage": false}}}}}})
        .to_string();
        let v: Value = serde_json::from_str(&text).unwrap();
        let (sections, skipped) = parse_update_sections(&v["data"]["updatePinotPage"]["modifiedPage"]);
        assert_eq!(skipped, 2);
        assert_eq!(rows(&sections).iter().map(|r| r.0.clone()).collect::<Vec<_>>(), vec!["S1", "S2"]);
        assert!(matches!(parse_update_page(&text), Ok(UpdateAnswer::Modified { .. })));
        let page = json!({"sections": {"edges": [{"cursor": "C2", "node": {"__typename": "Mystery", "secret": "tok"}}]}});
        let lines = sections_shape_lines(arg_field(&page, "sections"), &page["sections"]["edges"].as_array().unwrap().iter().collect::<Vec<_>>());
        let l = lines.join("\n");
        assert!(l.contains("elements=1") && l.contains("__typename:string") && !l.contains("tok") && !l.contains("Mystery"), "{l}");
        // `sections` missing: nothing is updated, no failure.
        assert!(matches!(parse_update_page(r#"{"data": {"updatePinotPage": {"modifiedPage": {"version": 1}}}}"#), Ok(UpdateAnswer::Modified { .. })));
    }

    #[test]
    fn embedded_cache_sections() {
        let p = page();
        assert_eq!(p.page_id, "PAGE-FAKE-1");
        assert_eq!((p.first.end_cursor.as_deref(), p.first.has_next), (Some("C-03"), true));
        assert_eq!(p.first.sections.len(), 4);
        assert_eq!(p.first.sections[0].kind, SectionKind::Billboard(Some(Promoted::Video(90000001))));
        assert_eq!(p.first.sections[0].cursor.as_deref(), Some("C-00"));
        assert_eq!(
            rows(&p.first),
            vec![
                ("SEC-CW".into(), "繼續觀看（假）".into(), "continueWatching".into(), vec![90000011, 90000012], false),
                ("SEC-TOP".into(), "排名（假）".into(), "topTen".into(), vec![90000021, 90000022, 90000023], false),
                ("SEC-A".into(), "一般排 A（假）".into(), String::new(), vec![90000031, 90000032], true),
            ]
        );
        // The game entity of SEC-A is skipped; the id of the second comes from its `__ref` key.
        if let SectionKind::Row(r) = &p.first.sections[3].kind {
            assert_eq!(r.total, Some(30));
        }
    }

    /// DEF-BILLBOARD-UNAVAILABLE: a season is mapped to the show it links to (`__ref` or inline,
    /// any key), else skipped with its kind and key names.
    #[test]
    fn promoted_season_to_show() {
        let cache = json!({"Show:{\"videoId\":7}": {"__typename": "Show", "videoId": 7}, "Season:{\"videoId\":5}": {"__typename": "Season", "videoId": 5, "x": {"__ref": "Show:{\"videoId\":7}"}}});
        let p = |v: Value| promoted_entity(&cache, &v);
        assert_eq!(p(json!({"__typename": "Movie", "videoId": 1})), Some(Promoted::Video(1)));
        assert_eq!(p(json!({"__ref": "Show:{\"videoId\":7}"})), Some(Promoted::Video(7)));
        assert_eq!(p(json!({"__ref": "Season:{\"videoId\":5}"})), Some(Promoted::ShowOf(7)), "__ref");
        assert_eq!(p(json!({"__typename": "Season", "videoId": 5, "y": {"__typename": "Show", "videoId": 7}})), Some(Promoted::ShowOf(7)), "inline");
        assert_eq!(p(json!({"__typename": "Season", "videoId": 5, "a": {"__typename": "Show", "videoId": 7}, "b": {"__ref": "Show:{\"videoId\":7}"}})), Some(Promoted::ShowOf(7)), "the same show twice");
        let skipped = |kind: &str, keys: &[&str]| Some(Promoted::Skipped { kind: kind.into(), keys: keys.iter().map(|k| k.to_string()).collect() });
        assert_eq!(p(json!({"__typename": "Season", "videoId": 5, "number": 2})), skipped("Season", &["__typename", "number", "videoId"]));
        assert_eq!(
            p(json!({"__typename": "Episode", "videoId": 5, "a": {"__typename": "Show", "videoId": 7}, "b({\"k\":\"v\"})": {"__typename": "Show", "videoId": 8}})),
            skipped("Episode", &["__typename", "a", "b", "videoId"]),
            "2 shows; no argument values"
        );
        assert_eq!(p(json!({"__typename": "Game", "gameId": 5})), None);
    }

    #[test]
    fn fetch_more_answer_sections() {
        let s = parse_fetch_more(fixture_more()).unwrap();
        assert_eq!((s.end_cursor.as_deref(), s.has_next), (Some("C-06"), false));
        assert_eq!(
            rows(&s),
            vec![
                ("SEC-LIST".into(), "我的清單（假）".into(), "queue".into(), vec![90000041], false),
                ("SEC-B".into(), "一般排 B（假）".into(), String::new(), vec![90000051, 90000052], false),
                ("SEC-EMPTY".into(), "空排（假）".into(), String::new(), vec![], false),
            ]
        );
    }

    #[test]
    fn errors_are_kinds() {
        assert_eq!(parse_fetch_more("not json"), Err(PinotError::Field("json")));
        assert_eq!(parse_fetch_more(r#"{"errors":[{"message":"SECRET-BODY"}]}"#), Err(PinotError::Errors));
        assert_eq!(parse_fetch_more(r#"{"data":{}}"#), Err(PinotError::Field("data.page")));
        assert_eq!(parse_fetch_more(r#"{"data":{"page":{"sections":{}}}}"#), Err(PinotError::Field("sections.edges")));
        let no_entities = r#"{"data":{"page":{"sections":{"edges":[{"node":{"__typename":"PinotCarouselSection","id":"S"}}]}}}}"#;
        assert_eq!(parse_fetch_more(no_entities), Err(PinotError::Field("entities")));
        for (e, s) in [
            (PinotError::NoContext, "no reactContext"),
            (PinotError::NoGraphql, "no graphql"),
            (PinotError::GraphqlData, "graphql data not object"),
            (PinotError::ProfileGate, "profile gate"),
            (PinotError::CacheOutside, "cache outside reactContext"),
            (PinotError::Field("entities"), "field entities"),
            (PinotError::Http(500), "http 500"),
            (PinotError::Errors, "graphql error"),
            (PinotError::Network, "network"),
            (PinotError::FetchMoreLimit, "fetch-more limit"),
            (PinotError::CursorStuck, "cursor stuck"),
        ] {
            assert_eq!(e.to_string(), s);
        }
    }

    /// The fake profile gate (tests/fixtures/pinot/profile-gate.html).
    pub(crate) fn fixture_gate() -> &'static str {
        include_str!("../tests/fixtures/pinot/profile-gate.html")
    }

    /// DEF-NF-PINOT-NOCACHE: each failure of the embedded cache has its own kind; a page with the
    /// profile gate strings gives `profile gate` instead of a missing cache or page.
    #[test]
    fn cache_failure_kinds() {
        let html = |ctx: &str| format!("<html><script>netflix.reactContext = {ctx};</script></html>");
        let cases = [
            ("<html>login</html>".to_string(), PinotError::NoContext),
            (html("{not json"), PinotError::Field("reactContext")),
            (html(r#"{"models":{}}"#), PinotError::NoGraphql),
            (html(r#"{"models":{"graphql":{}}}"#), PinotError::GraphqlData),
            (html(r#"{"models":{"graphql":{"data":"x"}}}"#), PinotError::GraphqlData),
            (html(r#"{"models":{"graphql":{"data":{}}}}"#), PinotError::Field("ROOT_QUERY")),
            (html(r#"{"models":{"graphql":{"data":{"ROOT_QUERY":{}}}}}"#), PinotError::Field("pinotBrowsePage")),
            (fixture_gate().to_string(), PinotError::ProfileGate),
        ];
        for (page, kind) in cases {
            assert_eq!(from_html(&page, Instant::now()), Err(kind.clone()), "{kind}");
        }
        // The gate strings with each missing cache or page and no `ROOT_QUERY` in the HTML; other
        // kinds stay. With `ROOT_QUERY` in the parsed reactContext the kind stays too
        // (DEF-NF-PINOT-GATE: the web gate has the cache).
        for ctx in [r#"{"models":{}}"#, r#"{"models":{"graphql":{}}}"#, r#"{"models":{"graphql":{"data":{}}}}"#] {
            for m in GATE_MARKERS {
                let page = format!("{}<div class=\"{m}\"></div>", html(ctx));
                assert_eq!(from_html(&page, Instant::now()), Err(PinotError::ProfileGate), "{ctx} {m}");
            }
        }
        let page = format!("{}<div class=\"profile-gate\"></div>", html(r#"{"models":{"graphql":{"data":{"ROOT_QUERY":{}}}}}"#));
        assert_eq!(from_html(&page, Instant::now()), Err(PinotError::Field("pinotBrowsePage")));
        assert_eq!(from_html("<div class=\"profile-gate-label\"></div>", Instant::now()), Err(PinotError::ProfileGate), "no reactContext");
        let mismatch = fixture_html().replace("\"entities(", "\"items(") + "<div class=\"profile-gate\"></div>";
        assert_eq!(from_html(&mismatch, Instant::now()), Err(PinotError::Field("entities")));
        // The home of a selected profile: the Pinot page.
        assert_eq!(from_html(fixture_html(), Instant::now()).unwrap().page_id, "PAGE-FAKE-1");
        // `Site::parse` keeps the same kinds.
        let site = Site::parse(fixture_gate(), "u").unwrap();
        assert_eq!(site.pinot, Some(Err(PinotError::ProfileGate)));
        assert_eq!(site.profile_guid, "GUID1");
        assert!(matches!(Site::parse(fixture_html(), "u").unwrap().pinot, Some(Ok(_))));
    }

    /// DEF-NF-PINOT-GATE: the cache in another assignment than the parsed reactContext, in the
    /// form that qa saw (`JSON.parse` of a JS string), with the gate strings
    /// (tests/fixtures/pinot/split-cache.html, fake values).
    pub(crate) fn fixture_split() -> &'static str {
        include_str!("../tests/fixtures/pinot/split-cache.html")
    }

    /// DEF-NF-PINOT-GATE (issue #362) acceptance (a), (b): where `ROOT_QUERY` is gives the kind
    /// and the structure line.
    #[test]
    fn cache_outside_kind_and_diag() {
        // (a) The cache in another assignment of another form: `cache outside reactContext`,
        // both strings outside, the name of that assignment.
        let other = fixture_split().replace("JSON.parse(", "JSON.parse(x+");
        assert_eq!(from_html(&other, Instant::now()), Err(PinotError::CacheOutside));
        let site = Site::parse(&other, "u").unwrap();
        assert_eq!(site.pinot, Some(Err(PinotError::CacheOutside)));
        assert_eq!(
            cache_diag(fixture_split()).to_string(),
            "ROOT_QUERY outside, pinotBrowsePage outside, script netflix.reactContext.models.graphql"
        );
        // (b) No `ROOT_QUERY` in the HTML: `profile gate` with the gate strings, else the kind stays.
        assert_eq!(from_html(fixture_gate(), Instant::now()), Err(PinotError::ProfileGate));
        assert_eq!(cache_diag(fixture_gate()).to_string(), "ROOT_QUERY none, pinotBrowsePage none, script -");
        // (The assignment is read since issue #362 step 2: its missing field is the kind.)
        let no_gate = fixture_split().replace("ROOT_QUERY", "ROOT_X").replace("profile-gate", "x");
        assert_eq!(from_html(&no_gate, Instant::now()), Err(PinotError::Field("ROOT_QUERY")));
        let no_gate = other.replace("ROOT_QUERY", "ROOT_X").replace("profile-gate", "x");
        assert_eq!(from_html(&no_gate, Instant::now()), Err(PinotError::NoGraphql));
        // The cache in the parsed reactContext.
        let d = cache_diag(fixture_html());
        assert_eq!((d.root, d.page, d.script.as_deref()), (Spot::Inside, Spot::Inside, Some("netflix.reactContext")));
        // No reactContext: every string outside; the assignment is not read.
        let no_ctx = fixture_split().replace("netflix.reactContext = ", "netflix.other = ");
        assert_eq!(from_html(&no_ctx, Instant::now()), Err(PinotError::CacheOutside));
        // Script names: only `[A-Za-z0-9_.]`, at most 60 characters, a name at the start; no
        // name when `ROOT_QUERY` is not in a script.
        let name = |h: &str| cache_diag(h).script;
        assert_eq!(name(r#"<script type="x">  window.__S__["k"] = {"ROOT_QUERY":{}};</script>"#).as_deref(), Some("window.__S__"));
        assert_eq!(name(r#"<script>{"ROOT_QUERY":1}</script>"#), None);
        assert_eq!(name(r#"<script>9a.b = {"ROOT_QUERY":1}</script>"#), None);
        assert_eq!(name(r#"<script>x = 1;</script><div>ROOT_QUERY</div>"#), None);
        assert_eq!(name(&format!("<script>{} = {{\"ROOT_QUERY\":1}}</script>", "a".repeat(80))).map(|n| n.len()), Some(60));
    }

    /// The `<script>` of the fake page with the `models.graphql` assignment.
    fn split_script() -> &'static str {
        let h = fixture_split();
        let i = h.find("<script>netflix.reactContext.models.graphql").unwrap();
        &h[i..i + h[i..].find("</script>").unwrap() + "</script>".len()]
    }

    /// Issue #362 step 2, acceptance 1 (lead decision 120): the cache of the
    /// `netflix.reactContext.models.graphql = JSON.parse("...");` script gives the same Pinot page
    /// as the cache inside the reactContext, from `from_html` and `Site::parse`.
    #[test]
    fn split_cache_assignment() {
        let p = from_html(fixture_split(), Instant::now()).unwrap();
        assert_eq!((p.page_id.as_str(), p.source), ("PAGE-FAKE-1", CacheSource::Assignment));
        assert_eq!(p.first, page().first);
        assert_eq!(rows(&p.first)[0].1, "繼續觀看（假）", "\\u escapes");
        let site = Site::parse(fixture_split(), "u").unwrap();
        assert_eq!(site.pinot.map(|r| r.map(|p| p.source)), Some(Ok(CacheSource::Assignment)));
        assert_eq!((site.esn.as_str(), site.profile_guid.as_str()), ("NFCDCH-02-FAKEESN", "GUID1"));
        assert_eq!(CacheSource::Assignment.note(), Some("read from models.graphql assignment"));
        assert_eq!(CacheSource::Context.note(), None);
        // Spaces and a single-quoted string are the same form; no `;` at the end too.
        let spaced = fixture_split()
            .replace("graphql = JSON.parse(\"", "graphql=JSON.parse( '")
            .replace("\");</script>\n<div", "' )</script>\n<div");
        assert_eq!(from_html(&spaced, Instant::now()).map(|p| p.source), Ok(CacheSource::Assignment));
    }

    /// Issue #362 step 2, acceptance 2: another form of the assignment or a bad string or JSON
    /// gives `cache outside reactContext` (the home then uses `loco`), without a panic.
    #[test]
    fn split_cache_other_forms() {
        let s = fixture_split();
        let end = "\");</script>\n<div";
        let cases = [
            ("not a literal", s.replace("JSON.parse(\"", "JSON.parse(x+\"")),
            ("concatenation", s.replace(end, "\"+\"\");</script>\n<div")),
            ("more code", s.replace(end, "\");f();</script>\n<div")),
            ("no JSON.parse", s.replace("JSON.parse(\"", "(\"")),
            ("other function", s.replace("JSON.parse(", "JSON.parse2(")),
            ("object literal", s.replace("JSON.parse(\"{", "({").replace(end, ");</script>\n<div")),
            ("broken JSON", s.replace("{\\x22data\\x22:", "{\\x22data\\x22")),
            ("bad \\x", s.replace("\\x22data", "\\x2Gdata")),
            ("JS-only escape", s.replace("\\x22data", "\\v\\x22data")),
            ("no string end", s.replace(end, ");</script>\n<div")),
            ("not at the start", s.replace("<script>netflix.reactContext.models.graphql", "<script>x=1;netflix.reactContext.models.graphql")),
        ];
        for (what, html) in cases {
            assert_ne!(html, s, "{what}");
            assert_eq!(from_html(&html, Instant::now()), Err(PinotError::CacheOutside), "{what}");
            assert_eq!(Site::parse(&html, "u").unwrap().pinot, Some(Err(PinotError::CacheOutside)), "{what}");
        }
        // Valid JSON in the assignment: no page there gives the same kind; another field gives
        // the kind of that field.
        let no_page = s.replace("pinotBrowsePage(", "pinotOther(");
        assert_eq!(from_html(&no_page, Instant::now()), Err(PinotError::CacheOutside));
        let wrong = s.replace("entities(", "items(");
        assert_eq!(from_html(&wrong, Instant::now()), Err(PinotError::Field("entities")));
    }

    /// Issue #362 step 2, acceptance 3: the cache in the reactContext and the assignment too:
    /// the reactContext one, with a note for the log.
    #[test]
    fn split_cache_both() {
        let other = split_script().replace("PAGE-FAKE-1", "PAGE-FAKE-2");
        let html = fixture_html().replace("</body>", &format!("{other}</body>"));
        assert!(html.contains("PAGE-FAKE-2"));
        let p = from_html(&html, Instant::now()).unwrap();
        assert_eq!((p.page_id.as_str(), p.source), ("PAGE-FAKE-1", CacheSource::ContextOverAssignment));
        assert_eq!(p.source.note(), Some("read from reactContext; models.graphql assignment not read"));
        assert_eq!(from_html(fixture_html(), Instant::now()).unwrap().source, CacheSource::Context);
    }

    /// `msl::js_string_literal`: JSON escapes, `\'`, `\xNN` only where the backslash starts an
    /// escape; None for other literals.
    #[test]
    fn js_string_literals() {
        let lit = crate::msl::js_string_literal;
        assert_eq!(lit(r#""a\x41\\x41\'\"\u4e2d" rest"#), Some((r#"aA\x41'"中"#.to_string(), 22)));
        assert_eq!(lit(r#"'a"b\'c'"#), Some((r#"a"b'c"#.to_string(), 8)));
        assert_eq!(lit(r#""""#), Some((String::new(), 2)));
        for bad in [r#"x"a""#, r#""abc"#, r#""\x4""#, r#""\v""#, "\"a\nb\"", r#""\"#, ""] {
            assert_eq!(lit(bad), None, "{bad}");
        }
    }

    /// Acceptance (c): the structure line has a fixed format; no value or id of the page.
    #[test]
    fn cache_diag_format() {
        let re = regex::Regex::new(
            r"^ROOT_QUERY (none|inside|outside), pinotBrowsePage (none|inside|outside), script ([A-Za-z_][A-Za-z0-9_.]{0,59}|-)$",
        )
        .unwrap();
        let secret = r#"<script>app.cache = {"ROOT_QUERY":{"pinotBrowsePage":"PAGE-ID-9"}}</script>"#;
        for h in [fixture_split(), fixture_gate(), fixture_html(), "", "<html>login</html>", secret] {
            let line = cache_diag(h).to_string();
            assert!(re.is_match(&line), "{line}");
            for v in ["FAKE-AUTH", "GUID1", "FAKEESN", "PAGE-FAKE-1", "SEC-", "example.invalid", "PAGE-ID-9", "__ref"] {
                assert!(!line.contains(v), "{v} in {line}");
            }
        }
    }

    /// The `imageParamsFor*` of the qa report (docs/qa/TD-NF-HOME-PINOT.md, section
    /// "DEF-NF-PINOT-FETCHMORE"): one line `<name>: <JSON>` each.
    fn report_image_params() -> serde_json::Map<String, Value> {
        image_params(include_str!("../docs/qa/TD-NF-HOME-PINOT.md"))
    }

    /// The `imageParamsFor*` lines of the report's "DEF-NF-PINOT-FETCHMORE" section: from its
    /// heading to the next line that starts with `## `, or to the end (review N2 of PR #372).
    fn image_params(report: &str) -> serde_json::Map<String, Value> {
        let section = &report[report.find("\n## DEF-NF-PINOT-FETCHMORE").unwrap() + 1..];
        section
            .lines()
            .enumerate()
            .take_while(|(i, l)| *i == 0 || !l.starts_with("## "))
            .map(|(_, l)| l)
            .filter(|l| l.starts_with("imageParamsFor"))
            .map(|l| {
                let (k, v) = l.split_once(": ").unwrap();
                (k.to_string(), serde_json::from_str(v).unwrap())
            })
            .collect()
    }

    /// N2 of PR #372: a later `## ` section of the report does not change the 29 values.
    #[test]
    fn report_section_ends_at_next_heading() {
        let report = include_str!("../docs/qa/TD-NF-HOME-PINOT.md");
        let extended = format!("{report}\n## LATER\n\nimageParamsForLater: {{\"artworkType\":\"X\"}}\n");
        let (want, got) = (image_params(report), image_params(&extended));
        assert_eq!(want.len(), 29);
        assert_eq!(got, want);
    }

    /// Acceptance 1: the variables are the web UI ones of the qa report, no more, no less.
    #[test]
    fn fetch_more_request() {
        let b: Value = serde_json::from_str(&fetch_more_body("PAGE-FAKE-1", "C-03", SECTION_COUNT, CAROUSEL_PAGE_SIZE)).unwrap();
        assert_eq!(b["operationName"], "FetchMoreSections");
        assert_eq!(FETCH_MORE_ID, "23353d4c-804d-4494-8461-d534c2761004");
        assert_eq!(b["extensions"]["persistedQuery"], json!({"id": "23353d4c-804d-4494-8461-d534c2761004", "version": 102}));
        let mut want = report_image_params();
        assert_eq!(want.len(), 29);
        // The 10 other fields of the report's table, and the 2 per request values.
        for (k, v) in [
            ("sectionCount", json!(8)),
            ("pageSize", json!(40)),
            ("carouselPageSize", json!(13)),
            ("fetchHighResCards", json!(true)),
            ("loceEnabled", json!(true)),
            ("channelsCardV2Enabled", json!(false)),
            ("eddEnabled", json!(false)),
            ("enableTheming", json!(false)),
            ("includeEntryPointSectionBackground", json!(false)),
            ("includeSearchDestinationCards", json!(false)),
            ("pageId", json!("PAGE-FAKE-1")),
            ("sectionsAfterCursor", json!("C-03")),
        ] {
            want.insert(k.into(), v);
        }
        assert_eq!(want.len(), 29 + 10 + 2);
        assert_eq!(b["variables"], Value::Object(want));
        // Row requests change only the counts.
        let b: Value = serde_json::from_str(&fetch_more_body("P", "C-00", 1, 45)).unwrap();
        let v = &b["variables"];
        assert_eq!((v["sectionsAfterCursor"].as_str(), v["sectionCount"].as_u64(), v["carouselPageSize"].as_u64()), (Some("C-00"), Some(1), Some(45)));
        assert_eq!(v.as_object().unwrap().len(), 41);
    }

    /// Acceptance 2: the `errors` diagnostic line: kinds, first path segments and variable names
    /// only; no `message` text, id or cursor.
    #[test]
    fn errors_diag_format() {
        let secret = ["SECRET-ID-81234567", "CURSOR-eyJwYWdlSWQiOiJ4In0", "has an invalid value"];
        let cases = [
            // `classification` (and the other kind keys).
            (
                json!({"errors": [
                    {"message": "Validation error SECRET-ID-81234567", "path": ["page", "sections"], "extensions": {"classification": "ValidationError"}},
                    {"message": "x", "path": ["page"], "extensions": {"errorType": "BAD_REQUEST", "code": "E1", "id": "SECRET-ID-81234567"}}
                ], "data": null}),
                "n=2 kinds=ValidationError,BAD_REQUEST/E1 paths=page,page",
            ),
            // No `extensions`, no `path`.
            (json!({"errors": [{"message": "Internal SECRET-ID-81234567"}]}), "n=1 kinds=- paths=-"),
            // A `message` naming a variable: the name only.
            (
                json!({"errors": [
                    {"message": "Variable 'imageParamsForAppIcon' has an invalid value: CURSOR-eyJwYWdlSWQiOiJ4In0", "extensions": {"classification": "ValidationError"}},
                    {"message": "Variable '$sectionsAfterCursor' has an invalid value: CURSOR-eyJwYWdlSWQiOiJ4In0", "extensions": {"classification": "ValidationError"}}
                ]}),
                "n=2 kinds=ValidationError,ValidationError paths=-,- vars=imageParamsForAppIcon,sectionsAfterCursor",
            ),
            // Other `message` text; a kind or path that is not a name.
            (
                json!({"errors": [{"message": "PersistedQueryNotFound SECRET-ID-81234567", "path": ["SECRET-ID-81234567 x", 0], "extensions": {"classification": "has an invalid value"}}]}),
                "n=1 kinds=? paths=?",
            ),
        ];
        for (answer, line) in cases {
            let text = answer.to_string();
            assert_eq!(parse_fetch_more(&text), Err(PinotError::Errors));
            let got = errors_diag(&text);
            assert_eq!(got, line);
            for s in secret {
                assert!(!got.contains(s), "{got}");
            }
        }
        assert_eq!(errors_diag(r#"{"errors":[{"path":[3]}]}"#), "n=1 kinds=- paths=#");
        assert_eq!(message_variable("Variable 'a b' x"), None);
        assert_eq!(message_variable("The Variable 'a'"), None);
    }

    /// DEF-GENRE-CATEGORYID-R2: `GetBrowsePage` keys are the web UI's; `options` is the recorded text.
    #[test]
    fn browse_page_body_keys_and_options() {
        let b: Value = serde_json::from_str(&browse_page_body("genre-81427756", SECTION_COUNT, CAROUSEL_PAGE_SIZE)).unwrap();
        let v = b["variables"].as_object().unwrap();
        let mut want: Vec<String> = serde_json::from_str::<serde_json::Map<String, Value>>(FETCH_MORE_VARIABLES).unwrap().keys().cloned().collect();
        want.retain(|k| k != "pageId");
        want.extend(["categoryId", "sectionsAfterCursor", "sectionCount", "carouselPageSize", "options"].map(String::from));
        want.sort();
        let mut got: Vec<String> = v.keys().cloned().collect();
        got.sort();
        got.dedup();
        want.dedup();
        assert_eq!(got, want);
        assert_eq!(v["channelsCardV2Enabled"], json!(false));
        assert_eq!(v["categoryId"], json!("genre-81427756"));
        assert!(v["sectionsAfterCursor"].is_null());
        let opt: Value = serde_json::from_str(include_str!("netflix_page_options.json")).unwrap();
        assert_eq!(v["options"], opt);
        assert_eq!(v["options"].as_object().unwrap().keys().collect::<Vec<_>>(), ["pageCapabilities"]);
        assert_eq!(v["options"]["pageCapabilities"]["base"]["viewportWidthInBoxshots"], json!(8));
        assert_eq!(v["options"]["pageCapabilities"]["base"]["maxTotalSections"], json!(72));
        // The home requests do not carry `options`.
        let m: Value = serde_json::from_str(&fetch_more_body("P", "C", 8, 13)).unwrap();
        assert!(m["variables"].get("options").is_none());
    }

    /// DEF-GENRE-CATEGORYID-R2: the detail line has the kind, the key names and 120 characters.
    #[test]
    fn errors_detail_line() {
        let long = "x".repeat(300);
        let t = json!({"errors": [{"message": long, "extensions": {"errorType": "BAD_REQUEST", "zeta": 1, "alpha": {"id": "SECRET"}}}]}).to_string();
        assert_eq!(errors_detail(&t), format!("type=BAD_REQUEST ext=alpha,errorType,zeta msg={}", "x".repeat(120)));
        let t = json!({"errors": [{"message": "a\nb", "extensions": {"classification": "ValidationError"}}]}).to_string();
        assert_eq!(errors_detail(&t), "type=ValidationError ext=classification msg=a b");
        assert_eq!(errors_detail(r#"{"errors":[{}]}"#), "type=- ext=- msg=-");
        assert_eq!(errors_detail("{}"), "type=- ext=- msg=-");
    }

    #[test]
    fn request_headers() {
        let site = Site {
            esn: String::new(),
            build_identifier: String::new(),
            locale: "zh-TW".into(),
            ui_version: "vFAKE".into(),
            browser_version: String::new(),
            os_name: String::new(),
            os_version: String::new(),
            client_version: String::new(),
            auth_url: String::new(),
            api_url: String::new(),
            profile_guid: "GUID1".into(),
            ads_plan: false,
            catalog_diag: String::new(),
            pinot: None,
        };
        let cookies = Cookies::new("NID".into(), "SNID".into(), None);
        let h = headers(&site, &cookies);
        let get = |k: &str| h.iter().find(|(n, _)| *n == k).map(|(_, v)| v.as_str());
        assert_eq!(get("x-netflix.context.operation-name"), Some("FetchMoreSections"));
        assert_eq!(get("x-netflix.request.originating.url"), Some("https://www.netflix.com/browse"));
        assert_eq!(get("x-netflix.context.locales"), Some("zh-TW"));
        for n in ["x-netflix.nq.stack", "x-netflix.request.client.user.guid", "X-Netflix.osName"] {
            assert_eq!(get(n), None, "{n}");
        }
    }

    /// UX-CARD-ART (REQ-UX-063, lead decision 176 point 4): the card picture request of the home
    /// is the web UI's: `SDP`, 342x192 and 665x375, `enableLockBadgeChecks` and
    /// `fallbackStrategy` `STILL` (docs/qa/NF-OBS-BATCH1.md item 73). There is no version choice.
    #[test]
    fn card_picture_params_are_the_web_ui() {
        let body: Value = serde_json::from_str(&fetch_more_body("page", "cursor", SECTION_COUNT, CAROUSEL_PAGE_SIZE)).unwrap();
        let vars = &body["variables"];
        let features = json!({"enableLockBadgeChecks": true, "fallbackStrategy": "STILL"});
        assert_eq!(vars["imageParamsForStandardBoxart"], json!({"artworkType": "SDP", "dimension": {"height": 192, "width": 342}, "features": features}));
        assert_eq!(vars["imageParamsForStandardBoxartHighRes"], json!({"artworkType": "SDP", "dimension": {"height": 375, "width": 665}, "features": features}));
        // The title logo of the billboard stays LOGO_UNBRANDED_STACKED (the billboard is not changed).
        assert_eq!(vars["imageParamsForBillboardLogo"]["artworkType"], "LOGO_UNBRANDED_STACKED");
    }

    /// UX-NAV-GENRE: the genres of a `GetGenreSubgenres` answer, in document order, each once.
    #[test]
    fn subgenres_body_and_parse() {
        let b: Value = serde_json::from_str(&subgenres_body("CAT-1")).unwrap();
        assert_eq!(b["operationName"], "GetGenreSubgenres");
        assert_eq!(b["variables"], json!({"options": {"aroGalleryEnabled": true, "categoryFilter": ["CAT-1"]}}));
        assert_eq!(b["extensions"]["persistedQuery"]["id"], "563f7889-6145-41c4-a335-d3928c9edabd");
        let text = json!({"data": {"navigationMenuCategories": [{
            "id": "genre-83", "title": "Page",
            "subGenres": [
                {"id": "genre-7", "title": "Seven", "unifiedEntityId": "Genre:7"},
                {"id": "genre-8", "title": "Eight", "unifiedEntityId": "Genre:8"},
                {"id": "genre-7", "title": "Again"},
                {"id": "lolomo-9", "title": "Other"},
                {"id": "genre-x", "title": "Bad"},
                {"id": "genre-10", "title": ""}
            ]}]}})
        .to_string();
        assert_eq!(parse_subgenres(&text), Ok((vec![(7, "Seven".to_string()), (8, "Eight".to_string())], 3)));
        assert_eq!(parse_subgenres(r#"{"data":{"navigationMenuCategories":[{"id":"genre-83","subGenres":[]}]}}"#), Ok((Vec::new(), 0)));
        assert_eq!(parse_subgenres(r#"{"data":{}}"#), Ok((Vec::new(), 0)));
        assert_eq!(parse_subgenres(r#"{"errors":[{"message":"x"}]}"#), Err(PinotError::Errors));
        assert_eq!(parse_subgenres("<html>"), Err(PinotError::Field("json")));
    }
}
