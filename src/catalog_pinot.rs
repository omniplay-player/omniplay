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
/// Persisted query of `FetchMoreSections`: a constant of the web UI seen 2026-12-17
/// (docs/qa/DEF-NF-WEB-ORDER-obs.md O1 item 3). A new web UI build can drop it; the home then
/// falls back to `loco`.
pub(crate) const FETCH_MORE_ID: &str = "9c523c6d-5a35-4420-aa9e-369570afc52d";
pub(crate) const FETCH_MORE_VERSION: u32 = 102;
/// `sectionCount`, `pageSize`, `carouselPageSize` of the web UI (O1 item 3).
pub(crate) const SECTION_COUNT: usize = 8;
const PAGE_SIZE: usize = 40;
pub(crate) const CAROUSEL_PAGE_SIZE: usize = 13;
/// Variables of `FetchMoreSections` whose values qa recorded in the search request (O3 item 1);
/// O1 item 3 has the same names. The 20 `imageParamsFor*` of O3 are sent too. The other names of
/// O1 (5 more `imageParamsFor*`) have no recorded value and are not sent.
const SHARED_VARIABLES: [&str; 7] = [
    "enableTheming",
    "includeSearchDestinationCards",
    "fetchHighResCards",
    "channelsCardV2Enabled",
    "loceEnabled",
    "eddEnabled",
    "includeEntryPointSectionBackground",
];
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
    /// The page has no Pinot page and looks like the profile gate ("who is watching"), not the
    /// home of a selected profile (`is_profile_gate`, **[不確定]**).
    ProfileGate,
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
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SectionKind {
    Row(RowSection),
    /// `PinotSingleItemSection`: the video id of the promoted entity.
    Billboard(Option<u64>),
    Other,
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

/// `ProfileGate` instead of a missing cache or page when `html` looks like the profile gate.
fn gate_kind(html: &str, r: Result<PinotPage, PinotError>) -> Result<PinotPage, PinotError> {
    r.map_err(|e| match e {
        PinotError::NoContext | PinotError::NoGraphql | PinotError::GraphqlData | PinotError::Field("ROOT_QUERY" | "pinotBrowsePage")
            if is_profile_gate(html) =>
        {
            PinotError::ProfileGate
        }
        e => e,
    })
}

/// The Pinot page of a `/browse` HTML (its reactContext, then `from_context`, then the gate check).
pub fn from_html(html: &str, at: Instant) -> Result<PinotPage, PinotError> {
    let r = match crate::msl::react_context(html) {
        None => Err(PinotError::NoContext),
        Some(Err(_)) => Err(PinotError::Field("reactContext")),
        Some(Ok(ctx)) => from_context(&ctx, at),
    };
    gate_kind(html, r)
}

/// `from_html` with the reactContext `ctx` of `html` already parsed (`Site::parse`).
pub fn from_page(html: &str, ctx: &Value, at: Instant) -> Result<PinotPage, PinotError> {
    gate_kind(html, from_context(ctx, at))
}

/// The Pinot page in a parsed `netflix.reactContext`.
pub fn from_context(ctx: &Value, at: Instant) -> Result<PinotPage, PinotError> {
    let graphql = ctx.pointer("/models/graphql").ok_or(PinotError::NoGraphql)?;
    let cache = graphql.get("data").filter(|v| v.is_object()).ok_or(PinotError::GraphqlData)?;
    let root = cache.get("ROOT_QUERY").ok_or(PinotError::Field("ROOT_QUERY"))?;
    let page = deref(cache, arg_field(root, "pinotBrowsePage").ok_or(PinotError::Field("pinotBrowsePage"))?);
    let page_id = page.get("id").and_then(Value::as_str).ok_or(PinotError::Field("id"))?.to_string();
    let conn = deref(cache, arg_field(page, "sections").ok_or(PinotError::Field("sections"))?);
    Ok(PinotPage { at, page_id, first: parse_sections(cache, conn)? })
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
    let info = conn.get("pageInfo").map(|p| deref(cache, p));
    Ok(RowSection {
        name: node.get("displayString").and_then(Value::as_str).unwrap_or_default().to_string(),
        context: context(cache, node, &entities),
        more: info.and_then(|p| p.get("hasNextPage")).and_then(Value::as_bool).unwrap_or(false),
        total: conn.get("totalCount").and_then(Value::as_u64).map(|n| n as usize),
        id,
        ids,
    })
}

fn parse_billboard(cache: &Value, node: &Value) -> Option<u64> {
    let entity = deref(cache, arg_field(node, "entity")?);
    let promoted = arg_field(entity, "promotedEntity").or_else(|| arg_field(entity, "unifiedEntity"))?;
    video_id(cache, promoted)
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

/// JSON body of a `FetchMoreSections` request: `count` sections after `after` (None: from the
/// start), each with up to `carousel` entities.
pub(crate) fn fetch_more_body(page_id: &str, after: Option<&str>, count: usize, carousel: usize) -> String {
    let search: Value = serde_json::from_str(&catalog_gql::search_body("")).expect("search body is JSON");
    let mut vars = serde_json::Map::new();
    if let Some(sv) = search.get("variables").and_then(Value::as_object) {
        for (k, v) in sv {
            if SHARED_VARIABLES.contains(&k.as_str()) || k.starts_with("imageParamsFor") {
                vars.insert(k.clone(), v.clone());
            }
        }
    }
    vars.insert("pageId".into(), json!(page_id));
    vars.insert("sectionsAfterCursor".into(), json!(after));
    vars.insert("sectionCount".into(), json!(count));
    vars.insert("pageSize".into(), json!(PAGE_SIZE));
    vars.insert("carouselPageSize".into(), json!(carousel));
    json!({
        "operationName": FETCH_MORE_OPERATION,
        "variables": vars,
        "extensions": {"persistedQuery": {"id": FETCH_MORE_ID, "version": FETCH_MORE_VERSION}}
    })
    .to_string()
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

    #[test]
    fn embedded_cache_sections() {
        let p = page();
        assert_eq!(p.page_id, "PAGE-FAKE-1");
        assert_eq!((p.first.end_cursor.as_deref(), p.first.has_next), (Some("C-03"), true));
        assert_eq!(p.first.sections.len(), 4);
        assert_eq!(p.first.sections[0].kind, SectionKind::Billboard(Some(90000001)));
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
        // The gate strings with each missing cache or page; other kinds stay.
        for ctx in [r#"{"models":{}}"#, r#"{"models":{"graphql":{}}}"#, r#"{"models":{"graphql":{"data":{}}}}"#, r#"{"models":{"graphql":{"data":{"ROOT_QUERY":{}}}}}"#] {
            for m in GATE_MARKERS {
                let page = format!("{}<div class=\"{m}\"></div>", html(ctx));
                assert_eq!(from_html(&page, Instant::now()), Err(PinotError::ProfileGate), "{ctx} {m}");
            }
        }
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

    #[test]
    fn fetch_more_request() {
        let b: Value = serde_json::from_str(&fetch_more_body("PAGE-FAKE-1", Some("C-03"), 13, 20)).unwrap();
        assert_eq!(b["operationName"], "FetchMoreSections");
        assert_eq!(b["extensions"]["persistedQuery"], json!({"id": FETCH_MORE_ID, "version": 102}));
        let v = &b["variables"];
        assert_eq!((v["pageId"].as_str(), v["sectionsAfterCursor"].as_str()), (Some("PAGE-FAKE-1"), Some("C-03")));
        assert_eq!((v["sectionCount"].as_u64(), v["pageSize"].as_u64(), v["carouselPageSize"].as_u64()), (Some(13), Some(40), Some(20)));
        // Only names that O1 recorded for FetchMoreSections, with values recorded in O3.
        let names: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(names.iter().filter(|n| n.starts_with("imageParamsFor")).count(), 20);
        assert_eq!(names.len(), 20 + 7 + 5);
        for n in ["searchTerm", "options", "endCursor", "carouselAfterCursor", "carouselVersion"] {
            assert!(!names.contains(&n), "{n}");
        }
        let b: Value = serde_json::from_str(&fetch_more_body("P", None, 1, 45)).unwrap();
        assert!(b["variables"]["sectionsAfterCursor"].is_null());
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
        let cookies = Cookies { netflix_id: "NID".into(), secure_netflix_id: "SNID".into(), nfvdid: None };
        let h = headers(&site, &cookies);
        let get = |k: &str| h.iter().find(|(n, _)| *n == k).map(|(_, v)| v.as_str());
        assert_eq!(get("x-netflix.context.operation-name"), Some("FetchMoreSections"));
        assert_eq!(get("x-netflix.request.originating.url"), Some("https://www.netflix.com/browse"));
        assert_eq!(get("x-netflix.context.locales"), Some("zh-TW"));
        for n in ["x-netflix.nq.stack", "x-netflix.request.client.user.guid", "X-Netflix.osName"] {
            assert_eq!(get(n), None, "{n}");
        }
    }
}
