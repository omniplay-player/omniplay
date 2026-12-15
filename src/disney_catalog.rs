//! Disney+ catalog through the `Source` trait (D1-CATALOG, REQ-DSN-040, REQ-MSV-060, 061, 064).
//! Protocol: docs/disney/research.md section 6 (BAM SDK "explore" endpoints).
//!
//! - Login is not here (lead decision, D1-CATALOG point 1): the catalog gets an endpoint table
//!   (endpoint name to URL template, from the SDK config `services.explore.client.endpoints`)
//!   and an `AccessToken` that gives the current access token.
//! - Identity (lead decision 56, REQ-MSV-064): the web client, Chrome on Linux. No other device
//!   type, no app identity of research section 0.2.
//! - All calls are blocking GETs (`ureq`). Responses stay in memory. Errors and log lines carry
//!   only request names, HTTP status codes and error codes: never the token, URLs or bodies
//!   (REQ-MSV-061).
//! - Ids: titles are page ids `entity-<id>` (`getPage` takes them as `pageId`), seasons are
//!   season ids (`getSeason`), home rows are set ids (`getSet`).
//! - A show's details page asks `details` and `seasons` of the same entity at the same time:
//!   the entity page is kept `PAGE_TTL` (30 s), so the two give one `getPage` (M1, review N2).
//! - `Row.rank` is the position on the service's page, hidden rows included (gaps such as 1, 2,
//!   5; review N4). The browse window orders rows by it and never uses it as an index.

use crate::catalog::{self, CatalogError, Details, Episode, Home, Image, Kind, Page, Row, RowId, RowOutcome, Season, TitleRef};
use crate::service::{Res, Source};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// `{version}` of the explore endpoints (research 6.2). [不確定] the web client's version (T1).
pub const EXPLORE_VERSION: &str = "v1.10";
/// `{apiVersion}` (research 6.2, fixed).
const API_VERSION: &str = "5.1";
/// `{partner}` (research 6.2, fixed).
const PARTNER: &str = "disney";
/// Set id of the "continue watching" row (research 6.2). [不確定] the web client may use another
/// id (research T9); qa checks it with a real account.
pub const CONTINUE_WATCHING_SET: &str = "76aed686-1837-49bd-b4f5-5d2a27c0c8d4";
/// Defaults when the `Session` has no value (research 6.2). The research gives no region default;
/// D1-LOGIN gives the account's region.
pub const DEFAULT_REGION: &str = "US";
pub const DEFAULT_MATURITY: u32 = 1850;
pub const DEFAULT_LANGUAGE: &str = "en-US";
/// `omniplay login` argument of this service (in the not-logged-in message).
const LOGIN: &str = "disney";
/// `x-bamsdk-platform` of the web SDK: the one value of `disney_auth` (PR #147 nit).
/// [不確定] the exact value (research T1).
pub const SDK_PLATFORM: &str = crate::disney_auth::PLATFORM;
/// Image host and path (research 6.2). The URL has the image id and size only, no token.
const IMAGE_BASE: &str = "https://disney.images.edge.bamgrid.com/ripcut-delivery/v2/variant/disney/";
/// Poster and episode still size, as the Netflix tile (`catalog::POSTER`, 16:9).
const POSTER: (u32, u32) = (665, 374);
const BACKDROP: (u32, u32) = (1920, 1080);
/// Items per `getSet` and `getSeason` request.
pub const PAGE: u32 = catalog::PAGE;
/// Waits between the attempts after a connection error (3 retries), as `catalog`.
const RETRY_DELAYS: [Duration; 3] = [Duration::from_secs(1), Duration::from_secs(2), Duration::from_secs(4)];
/// Characters of a service error code kept in an error.
const CODE_CHARS: usize = 60;
/// How long an entity page (`getPage` of a title) is kept (review N2).
pub const PAGE_TTL: Duration = Duration::from_secs(30);

/// Gives the access token for each request. D1-LOGIN implements it (refresh when expired).
pub trait AccessToken: Send + Sync {
    fn access_token(&self) -> Res<String>;
}

/// Account values for the URL templates (research 6.2). `None`: the default.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    /// `activeSession.portabilityLocation.countryCode`, else `location.countryCode`.
    pub region: Option<String>,
    /// `activeSession.preferredMaturityRating.impliedMaturityRating`.
    pub implied_maturity_rating: Option<u32>,
    /// The profile's `kidsModeEnabled`.
    pub kids_mode: Option<bool>,
    /// The profile's `appLanguage`.
    pub app_language: Option<String>,
}

/// Where the region may be in the claims of the access token (a JWT), in this order: the
/// portability location first, then the location, as the account query (research 6.2).
/// [不確定] the claim names of the web client's token: qa checks them with a real account.
pub const TOKEN_REGION_PATHS: [&str; 5] = [
    "/context/active_session/portability_location/country_code",
    "/context/portability_location/country_code",
    "/context/active_session/location/country_code",
    "/context/location/country_code",
    "/region",
];

impl Session {
    /// The session of an access token (M3): `region` from the token's claims
    /// (`TOKEN_REGION_PATHS`, 2 letters, upper case). Not a JWT, or no region: the defaults
    /// (`DEFAULT_REGION`). The token is only read here; it is not logged.
    pub fn from_token(access: &str) -> Session {
        Session { region: token_region(access), ..Session::default() }
    }
}

/// The region claim of a JWT access token: the payload (2nd part, base64url) as JSON.
fn token_region(access: &str) -> Option<String> {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;
    let payload = access.split('.').nth(1)?;
    let claims: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?).ok()?;
    TOKEN_REGION_PATHS
        .iter()
        .filter_map(|p| claims.pointer(p).and_then(Value::as_str))
        .find(|r| r.len() == 2 && r.bytes().all(|b| b.is_ascii_alphabetic()))
        .map(str::to_ascii_uppercase)
}

/// One HTTP GET. `Err` is a connection error (retried); the string is safe to log.
trait Http: Send + Sync {
    /// Returns the status code and, for 200, the body.
    fn get(&self, url: &str, headers: &[(String, String)]) -> Result<(u16, String), String>;
}

struct UreqHttp(ureq::Agent);

impl Http for UreqHttp {
    fn get(&self, url: &str, headers: &[(String, String)]) -> Result<(u16, String), String> {
        let mut req = self.0.get(url);
        for (k, v) in headers {
            req = req.set(k, v);
        }
        let msg = |e: &(dyn std::error::Error + 'static)| {
            if crate::msl::is_timeout(e) { "request timed out".to_string() } else { "request failed".to_string() }
        };
        match req.call() {
            Ok(r) => {
                let code = r.status();
                r.into_string().map(|b| (code, b)).map_err(|e| msg(&e))
            }
            Err(ureq::Error::Status(code, _)) => Ok((code, String::new())),
            Err(e) => Err(msg(&e)),
        }
    }
}

type Log = Arc<dyn Fn(&str) + Send + Sync>;

pub struct DisneyCatalog {
    endpoints: HashMap<String, String>,
    session: Session,
    token: Box<dyn AccessToken>,
    http: Box<dyn Http>,
    log: Log,
    retry: Vec<Duration>,
    generation: AtomicU64,
    /// Entity pages of the last `PAGE_TTL`. The lock is held during the request, so a second
    /// caller of the same entity waits and takes the kept page.
    pages: Mutex<HashMap<String, (Instant, Value)>>,
    /// Id of the logged-in profile, for the catalog cache path (M5). None until it is known
    /// (`set_profile_id`): then no catalog cache is written.
    profile: Mutex<Option<String>>,
}

impl DisneyCatalog {
    /// `endpoints`: endpoint name (`getPage`, `getSet`, ...) to URL template.
    pub fn new(endpoints: HashMap<String, String>, session: Session, token: Box<dyn AccessToken>) -> Self {
        let http = UreqHttp(crate::msl::http_agent(crate::msl::HTTP_READ_TIMEOUT));
        Self::with_parts(endpoints, session, token, Box::new(http), Arc::new(|m| eprintln!("{m}")), RETRY_DELAYS.to_vec())
    }

    fn with_parts(endpoints: HashMap<String, String>, session: Session, token: Box<dyn AccessToken>, http: Box<dyn Http>, log: Log, retry: Vec<Duration>) -> Self {
        DisneyCatalog { endpoints, session, token, http, log, retry, generation: AtomicU64::new(0), pages: Mutex::new(HashMap::new()), profile: Mutex::new(None) }
    }

    /// The logged-in profile (M5): the catalog cache goes to its directory from now on.
    pub fn set_profile_id(&self, id: &str) {
        *self.profile.lock().unwrap_or_else(|e| e.into_inner()) = Some(id.to_string());
    }

    /// The catalog cache directory of the logged-in profile (`catalog::cache_dir`). None: the
    /// profile id is not known.
    pub fn cache_dir(&self) -> Option<std::path::PathBuf> {
        let g = self.profile.lock().unwrap_or_else(|e| e.into_inner());
        g.as_deref().map(|id| catalog::cache_dir(&catalog::cache_base(), crate::service::ServiceId::Disney, id))
    }

    /// The URL of endpoint `name`: template parameters `{x}` from the session and `args`, then
    /// `query` appended. A parameter without a value is an error (the URL would be wrong).
    fn url(&self, name: &str, args: &[(&str, &str)], query: &[(&str, String)]) -> Res<String> {
        let href = self.endpoints.get(name).ok_or_else(|| CatalogError::Api(format!("{name}: endpoint not configured")))?;
        let s = &self.session;
        let maturity = s.implied_maturity_rating.unwrap_or(DEFAULT_MATURITY).to_string();
        let fixed = [
            ("version", EXPLORE_VERSION),
            ("apiVersion", API_VERSION),
            ("region", s.region.as_deref().unwrap_or(DEFAULT_REGION)),
            ("impliedMaturityRating", maturity.as_str()),
            ("kidsModeEnabled", if s.kids_mode.unwrap_or(false) { "true" } else { "false" }),
            ("appLanguage", s.app_language.as_deref().unwrap_or(DEFAULT_LANGUAGE)),
            ("partner", PARTNER),
        ];
        let mut url = href.clone();
        for (k, v) in fixed.iter().chain(args) {
            url = url.replace(&format!("{{{k}}}"), &encode(v));
        }
        if url.contains('{') {
            return Err(CatalogError::Api(format!("{name}: endpoint template has an unknown parameter")));
        }
        for (i, (k, v)) in query.iter().enumerate() {
            let sep = if i == 0 && !url.contains('?') { '?' } else { '&' };
            url.push(sep);
            url.push_str(&format!("{k}={}", encode(v)));
        }
        Ok(url)
    }

    /// GET `url`; returns the `data` object. Connection errors are retried 3 times.
    fn get(&self, what: &str, url: &str) -> Res<Value> {
        let token = self.token.access_token()?;
        let headers = headers(&token);
        let attempts = self.retry.len() + 1;
        let mut got = None;
        for i in 0..attempts {
            match catalog::inject_check().and_then(|()| self.http.get(url, &headers)) {
                Ok(r) => {
                    got = Some(r);
                    break;
                }
                Err(e) if i + 1 < attempts => {
                    let d = self.retry[i];
                    (self.log)(&format!("[disney] {what}: {e}, retry {}/{} in {} ms", i + 1, self.retry.len(), d.as_millis()));
                    std::thread::sleep(d);
                }
                Err(e) => (self.log)(&format!("[disney] {what}: {e}, giving up after {} retries", self.retry.len())),
            }
        }
        let (code, body) = got.ok_or(CatalogError::Network)?;
        match code {
            200 => parse_data(what, &body),
            401 => Err(CatalogError::NotLoggedIn(LOGIN)),
            c => Err(CatalogError::Api(format!("{what}: HTTP {c}"))),
        }
    }

    fn set_page(&self, set_id: &str, from: u32) -> Res<(Value, Page<TitleRef>)> {
        let url = self.url("getSet", &[("setId", set_id)], &[("limit", PAGE.to_string()), ("offset", from.to_string())])?;
        let set = self.get("getSet", &url)?.get("set").cloned().ok_or_else(|| CatalogError::Parse("getSet: no data.set".into()))?;
        let page = titles_page(&set, from);
        Ok((set, page))
    }
}

impl Source for DisneyCatalog {
    /// `getDeeplink` (`refId=home`) gives the home page id, `getPage` its rows. Hero and brand
    /// rows are left out (as the reference implementation), and so are empty rows.
    fn home(&self, rows: usize, per_row: usize) -> Res<Home> {
        let (rows, per_row) = (rows.max(1), per_row.clamp(1, PAGE as usize));
        let q = [("refId", "home".to_string()), ("refIdType", "deeplinkId".to_string()), ("action", "browse".to_string())];
        let link = self.get("getDeeplink", &self.url("getDeeplink", &[], &q)?)?;
        let page_id = link
            .pointer("/deeplink/actions")
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find(|x| str_at(x, "/type") == Some("browse")))
            .and_then(|x| str_at(x, "/pageId"))
            .ok_or_else(|| CatalogError::Parse("getDeeplink: no browse pageId".into()))?
            .to_string();
        let q = [
            ("disableSmartFocus", "true".to_string()),
            ("limit", per_row.to_string()),
            ("enhancedContainersLimit", rows.to_string()),
        ];
        let page = self.get("getPage", &self.url("getPage", &[("pageId", &page_id)], &q)?)?;
        let generation = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        let mut out = Vec::new();
        for (rank, c) in page.pointer("/page/containers").and_then(Value::as_array).into_iter().flatten().enumerate() {
            if out.len() >= rows {
                break;
            }
            let style = str_at(c, "/style/name").unwrap_or_default().to_ascii_lowercase();
            if str_at(c, "/type") != Some("set") || style.contains("hero") || style.contains("brand") {
                continue;
            }
            let Some(id) = str_at(c, "/id") else { continue };
            let mut p = titles_page(c, 0);
            if p.items.is_empty() {
                continue;
            }
            let length = row_length(c, 0, p.items.len());
            p.items.truncate(per_row);
            let context = if style.contains("continue_watching") { "continueWatching".to_string() } else { style.clone() };
            out.push(Row { rank, id: RowId { generation, list_id: id.to_string() }, context, name: name_of(c), length, items: p.items });
        }
        let home = Home { generation, rows: out };
        crate::catalog_cache::store(self.cache_dir(), crate::service::ServiceId::Disney, &home);
        Ok(home)
    }

    /// `getSet` with `offset = from`. Set ids do not expire, so this is never `Refreshed`.
    fn row_op(&self, old: &Row, from: u32, _rows: usize, _per_row: usize) -> Res<RowOutcome> {
        Ok(RowOutcome::Page(self.set_page(&old.id.list_id, from)?.1))
    }

    fn details(&self, id: &str) -> Res<Details> {
        let page = entity_page(self, id)?;
        let v = page.get("visuals").unwrap_or(&Value::Null);
        let meta = v.get("metastringParts").unwrap_or(&Value::Null);
        let seasons = parse_seasons(&page);
        let show = page_kind(&page) == Kind::Show;
        let details_box = containers(&page).find(|c| str_at(c, "/type") == Some("details"));
        let synopsis = details_box.and_then(|c| description(c.get("visuals"))).or_else(|| description(Some(v))).unwrap_or_default();
        Ok(Details {
            id: id.to_string(),
            kind: page_kind(&page),
            title: details_box.and_then(|c| str_at(c, "/visuals/title")).or_else(|| str_at(v, "/title")).unwrap_or_default().to_string(),
            synopsis,
            year: meta.pointer("/releaseYearRange/startYear").and_then(Value::as_u64).and_then(|y| u16::try_from(y).ok()),
            // [不確定] the rating path (research T9 compares the page with the web client).
            maturity: str_at(meta, "/ratingInfo/rating/text").map(str::to_string),
            runtime_s: ms_to_s(meta.pointer("/runtime/runtimeMs")),
            season_count: show.then_some(seasons.len() as u32),
            episode_count: show.then(|| seasons.iter().map(|s| s.episode_count).sum()),
            bookmark_s: None,
            credits_offset_s: None,
            request_id: None,
            track_id: None,
            backdrop: image(v, &["background", "hero", "tile"], "1.78", BACKDROP),
        })
    }

    /// The seasons of the `episodes` container of the show page.
    fn seasons(&self, show_id: &str) -> Res<Vec<Season>> {
        Ok(parse_seasons(&entity_page(self, show_id)?))
    }

    fn episodes(&self, season_id: &str, from: u32) -> Res<Page<Episode>> {
        let url = self.url("getSeason", &[("seasonId", season_id)], &[("limit", PAGE.to_string()), ("offset", from.to_string())])?;
        let data = self.get("getSeason", &url)?;
        let season = data.get("season").ok_or_else(|| CatalogError::Parse("getSeason: no data.season".into()))?;
        let raw = season.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        let items = raw
            .iter()
            .filter_map(|e| {
                let v = e.get("visuals")?;
                Some(Episode {
                    id: episode_id(e)?,
                    season: num_u32(v.get("seasonNumber")).unwrap_or(0),
                    number: num_u32(v.get("episodeNumber")).unwrap_or(0),
                    title: str_at(v, "/episodeTitle").unwrap_or_default().to_string(),
                    runtime_s: ms_to_s(v.get("durationMs")),
                    bookmark_s: None,
                    credits_offset_s: None,
                    still: image(v, &["thumbnail", "tile"], "1.78", POSTER),
                })
            })
            .collect();
        Ok(Page { items, next: next_from(season, from, raw.len()) })
    }

    /// One page of results (`next` is None): the first container of the search page.
    fn search(&self, term: &str, from: u32) -> Res<Page<TitleRef>> {
        let term = term.trim();
        if term.is_empty() || from != 0 {
            return Ok(Page { items: Vec::new(), next: None });
        }
        let data = self.get("search", &self.url("search", &[], &[("query", term.to_string())])?)?;
        let items = data.pointer("/page/containers/0").map(|c| titles_page(c, 0).items).unwrap_or_default();
        Ok(Page { items, next: None })
    }

    /// `getSet` of `CONTINUE_WATCHING_SET`. None: the set is empty.
    fn continue_watching(&self) -> Res<Option<Row>> {
        let (set, page) = self.set_page(CONTINUE_WATCHING_SET, 0)?;
        if page.items.is_empty() {
            return Ok(None);
        }
        let generation = self.generation.load(Ordering::Relaxed);
        Ok(Some(Row {
            rank: 0,
            id: RowId { generation, list_id: CONTINUE_WATCHING_SET.to_string() },
            context: "continueWatching".to_string(),
            name: name_of(&set),
            length: row_length(&set, 0, page.items.len()),
            items: page.items,
        }))
    }
}

/// Request headers: the web client headers of `disney_auth::request_headers` (Chrome on Linux,
/// lead decision 56), with the `X-Request-Yp-Id` of the home page (issue #188, lead decision 3).
/// The token goes only into `Authorization`.
fn headers(token: &str) -> Vec<(String, String)> {
    crate::disney_auth::request_headers(None, token, "application/json", None, crate::disney_auth::YP_SERVICE_ID_HOME, &[])
}

/// The `data` object of a response. A response with `errors` is an API error with the code only
/// (`extensions.code`, else `code`); the message text is not kept.
fn parse_data(what: &str, body: &str) -> Res<Value> {
    let mut v: Value = serde_json::from_str(body).map_err(|_| CatalogError::Parse(format!("{what}: response is not JSON")))?;
    if let Some(e) = v.get("errors").and_then(Value::as_array).and_then(|a| a.first()) {
        let code = str_at(e, "/extensions/code").or_else(|| str_at(e, "/code")).unwrap_or("unknown");
        let code: String = code.chars().filter(|c| c.is_ascii_alphanumeric() || "._-".contains(*c)).take(CODE_CHARS).collect();
        return Err(CatalogError::Api(format!("{what}: error {code}")));
    }
    match v.get_mut("data").map(Value::take) {
        Some(d) if d.is_object() => Ok(d),
        _ => Err(CatalogError::Parse(format!("{what}: no data"))),
    }
}

/// The query of `getPage` of a title id (also `disney_play`, DEF-DSN-DEEPLINK). The values need
/// no URL encoding.
pub fn entity_page_query() -> [(&'static str, String); 3] {
    [("disableSmartFocus", "true".to_string()), ("limit", PAGE.to_string()), ("enhancedContainersLimit", "0".to_string())]
}

/// `getPage` of a title id (`entity-<id>`); returns `data.page`. A page fetched in the last
/// `PAGE_TTL` is taken from `DisneyCatalog::pages` (review N2); errors are not kept.
fn entity_page(c: &DisneyCatalog, id: &str) -> Res<Value> {
    let mut pages = c.pages.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    pages.retain(|_, (at, _)| now.duration_since(*at) < PAGE_TTL);
    if let Some((_, page)) = pages.get(id) {
        return Ok(page.clone());
    }
    let data = c.get("getPage", &c.url("getPage", &[("pageId", id)], &entity_page_query())?)?;
    let page = data.get("page").cloned().ok_or_else(|| CatalogError::Parse("getPage: no data.page".into()))?;
    pages.insert(id.to_string(), (Instant::now(), page.clone()));
    Ok(page)
}

fn containers(page: &Value) -> impl Iterator<Item = &Value> {
    page.get("containers").and_then(Value::as_array).into_iter().flatten()
}

/// Show: the page has an `episodes` container. Movie: a runtime. Else unknown.
fn page_kind(page: &Value) -> Kind {
    if containers(page).any(|c| str_at(c, "/type") == Some("episodes")) {
        Kind::Show
    } else if page.pointer("/visuals/metastringParts/runtime").is_some() {
        Kind::Movie
    } else {
        Kind::Unknown
    }
}

fn parse_seasons(page: &Value) -> Vec<Season> {
    let list = containers(page).find(|c| str_at(c, "/type") == Some("episodes")).and_then(|c| c.get("seasons")).and_then(Value::as_array);
    list.into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(i, s)| {
            let short_name = str_at(s, "/visuals/name").unwrap_or_default().to_string();
            Some(Season {
                id: str_at(s, "/id")?.to_string(),
                number: first_number(&short_name).unwrap_or(i as u32 + 1),
                // [不確定] the only count in the page is this display text ("5 Episodes").
                episode_count: str_at(s, "/visuals/episodeCountDisplayText").and_then(first_number).unwrap_or(0),
                short_name,
            })
        })
        .collect()
}

/// The titles of a set (`items`), and the next `from` when `pagination.hasMore`.
fn titles_page(set: &Value, from: u32) -> Page<TitleRef> {
    let raw = set.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    Page { items: raw.iter().filter_map(title_ref).collect(), next: next_from(set, from, raw.len()) }
}

fn next_from(set: &Value, from: u32, count: usize) -> Option<u32> {
    let more = set.pointer("/pagination/hasMore").and_then(Value::as_bool).unwrap_or(false);
    let count = u32::try_from(count).ok().filter(|n| *n > 0)?;
    more.then(|| from.checked_add(count)).flatten()
}

/// `pagination.totalCount` when the response has it. Else the items so far, plus one page when
/// `hasMore` (so a caller asks for the next page). [不確定] whether the service sends totalCount.
fn row_length(set: &Value, from: u32, count: usize) -> usize {
    if let Some(n) = set.pointer("/pagination/totalCount").and_then(Value::as_u64) {
        return n as usize;
    }
    let seen = from as usize + count;
    if next_from(set, from, count).is_some() { seen + PAGE as usize } else { seen }
}

fn title_ref(v: &Value) -> Option<TitleRef> {
    let vis = v.get("visuals")?;
    let meta = vis.get("metastringParts").filter(|m| m.as_object().is_some_and(|o| !o.is_empty()));
    let kind = if vis.get("episodeTitle").is_some() {
        Kind::Episode
    } else if meta.is_some_and(|m| m.get("runtime").is_some()) {
        Kind::Movie
    } else if meta.is_some() {
        Kind::Show
    } else {
        Kind::Unknown
    };
    let title = str_at(vis, "/title").or_else(|| str_at(vis, "/episodeTitle"))?.to_string();
    Some(TitleRef {
        id: entity_id(v)?,
        kind,
        title,
        poster: image(vis, &["tile", "thumbnail"], "1.78", POSTER),
        runtime_s: ms_to_s(vis.get("durationMs")).or_else(|| ms_to_s(meta.and_then(|m| m.pointer("/runtime/runtimeMs")))),
        bookmark_s: None,
    })
}

/// The page id of an item: the `browse` action's `pageId`, else `entity-` and the `playback`
/// action's `deeplinkId`, else `entity-` and the item id.
fn entity_id(v: &Value) -> Option<String> {
    let actions = v.get("actions").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let action = |t: &str, k: &str| actions.iter().find(|a| str_at(a, "/type") == Some(t)).and_then(|a| str_at(a, &format!("/{k}")));
    let raw = action("browse", "pageId").or_else(|| action("playback", "deeplinkId")).or_else(|| str_at(v, "/id"))?;
    let bare = raw.strip_prefix("entity-").unwrap_or(raw);
    (!bare.is_empty()).then(|| format!("entity-{bare}"))
}

/// The id of an episode (DEF-DSN-DEEPLINK 7.3): with only a `playback` action (no `browse`),
/// its `deeplinkId` as it is (no `entity-`), played with `getDeeplink` directly
/// (`disney_play::TitleRef::from_catalog_id`). Else `entity_id`.
fn episode_id(v: &Value) -> Option<String> {
    let actions = v.get("actions").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let has = |t: &str| actions.iter().any(|a| str_at(a, "/type") == Some(t));
    let deeplink = actions.iter().find(|a| str_at(a, "/type") == Some("playback")).and_then(|a| str_at(a, "/deeplinkId")).filter(|s| !s.is_empty());
    match deeplink {
        Some(d) if !has("browse") => Some(d.to_string()),
        _ => entity_id(v),
    }
}

/// Image of the first `kinds` entry in `visuals.artwork.standard` with `ratio` (research 6.2).
/// The image id must be letters, digits and `-` only, so the URL has nothing else in it.
fn image(visuals: &Value, kinds: &[&str], ratio: &str, (width, height): (u32, u32)) -> Option<Image> {
    let art = visuals.pointer("/artwork/standard")?;
    let id = kinds.iter().find_map(|k| art.get(*k).and_then(|a| a.get(ratio)).and_then(|a| str_at(a, "/imageId")))?;
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    let url = format!("{IMAGE_BASE}{id}/scale?width={width}&aspectRatio={ratio}&format=jpeg");
    Some(Image { url, width, height })
}

fn description(visuals: Option<&Value>) -> Option<String> {
    let d = visuals?.get("description")?;
    ["medium", "brief", "full"].iter().find_map(|k| str_at(d, &format!("/{k}")).filter(|s| !s.is_empty())).map(str::to_string)
}

fn name_of(set: &Value) -> String {
    str_at(set, "/visuals/name").unwrap_or_default().to_string()
}

fn str_at<'a>(v: &'a Value, ptr: &str) -> Option<&'a str> {
    v.pointer(ptr).and_then(Value::as_str)
}

fn num_u32(v: Option<&Value>) -> Option<u32> {
    v.and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok())
}

fn ms_to_s(v: Option<&Value>) -> Option<u32> {
    v.and_then(Value::as_u64).and_then(|ms| u32::try_from(ms / 1000).ok())
}

fn first_number(s: &str) -> Option<u32> {
    let digits: String = s.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// Percent-encoding of a URL parameter (RFC 3986 unreserved characters stay).
fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Mutex;

    /// A made-up token. It must never be in a URL, an error or a log line.
    const TOKEN: &str = "FAKE-TOKEN-9f8e7d6c5b4a";
    const U: &str = "00000000-0000-4000-8000-0000000000";

    fn fixture(name: &str) -> String {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/disney").join(name);
        std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
    }

    /// Endpoint table of the tests: some parameters in the path, some in the query (both forms
    /// exist in BAM SDK configs).
    fn endpoints() -> HashMap<String, String> {
        let base = "https://explore.test/explore/{version}";
        let common = "apiVersion={apiVersion}&region={region}&impliedMaturityRating={impliedMaturityRating}&kidsModeEnabled={kidsModeEnabled}&appLanguage={appLanguage}&partner={partner}";
        [
            ("getDeeplink", format!("{base}/getDeeplink?{common}")),
            ("getPage", format!("{base}/getPage/{{pageId}}?{common}")),
            ("getSet", format!("{base}/getSet/{{setId}}?{common}")),
            ("getSeason", format!("{base}/getSeason/{{seasonId}}?{common}")),
            ("search", format!("{base}/search?{common}")),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect()
    }

    struct Token(Res<String>);
    impl AccessToken for Token {
        fn access_token(&self) -> Res<String> {
            self.0.clone()
        }
    }

    type Reply = Result<(u16, String), String>;
    type Route = Box<dyn Fn(&str) -> Reply + Send + Sync>;
    type Seen = Arc<Mutex<Vec<(String, Vec<(String, String)>)>>>;

    /// Fake HTTP: `route` gives the reply for a URL; every request is recorded.
    struct Fake {
        route: Route,
        seen: Seen,
    }

    impl Http for Fake {
        fn get(&self, url: &str, headers: &[(String, String)]) -> Reply {
            self.seen.lock().unwrap().push((url.to_string(), headers.to_vec()));
            (self.route)(url)
        }
    }

    /// The fixture for a URL of `endpoints()`.
    fn fixtures(url: &str) -> Reply {
        let path = url.split('?').next().unwrap();
        let offset = url.split(['?', '&']).find_map(|p| p.strip_prefix("offset=")).unwrap_or("0");
        let name = if path.ends_with("/getDeeplink") {
            "deeplink_home.json".to_string()
        } else if path.ends_with("/getPage/fake-home-page") {
            "page_home.json".into()
        } else if path.ends_with(&format!("/getPage/entity-{U}12")) {
            "page_movie.json".into()
        } else if path.ends_with(&format!("/getPage/entity-{U}11")) {
            "page_series.json".into()
        } else if path.ends_with("/getSet/set-trending") {
            format!("set_trending_{offset}.json")
        } else if path.ends_with(&format!("/getSet/{CONTINUE_WATCHING_SET}")) {
            "set_continue_watching.json".into()
        } else if path.ends_with("/getSeason/season-fake-0001") {
            format!("season_1_{offset}.json")
        } else if path.ends_with("/getSeason/season-fake-0002") {
            format!("season_2_{offset}.json")
        } else if path.ends_with("/search") {
            if url.contains("query=nothing") { "search_empty.json".into() } else { "search.json".into() }
        } else {
            return Ok((404, String::new()));
        };
        Ok((200, fixture(&name)))
    }

    struct T {
        cat: DisneyCatalog,
        seen: Seen,
        logs: Arc<Mutex<Vec<String>>>,
    }

    impl T {
        fn urls(&self) -> Vec<String> {
            self.seen.lock().unwrap().iter().map(|(u, _)| u.clone()).collect()
        }
        fn last_url(&self) -> String {
            self.urls().pop().unwrap()
        }
        fn count(&self) -> usize {
            self.seen.lock().unwrap().len()
        }
    }

    fn make(route: impl Fn(&str) -> Reply + Send + Sync + 'static, session: Session, token: Res<String>) -> T {
        let seen: Seen = Arc::default();
        let logs: Arc<Mutex<Vec<String>>> = Arc::default();
        let l = logs.clone();
        let http = Fake { route: Box::new(route), seen: seen.clone() };
        let cat = DisneyCatalog::with_parts(
            endpoints(),
            session,
            Box::new(Token(token)),
            Box::new(http),
            Arc::new(move |m| l.lock().unwrap().push(m.to_string())),
            vec![Duration::ZERO; 3],
        );
        T { cat, seen, logs }
    }

    fn t() -> T {
        make(fixtures, Session::default(), Ok(TOKEN.into()))
    }

    fn ids(items: &[TitleRef]) -> Vec<String> {
        items.iter().map(|i| i.id.clone()).collect()
    }

    fn e(n: u32) -> String {
        format!("entity-{U}{n:02}")
    }

    #[test]
    fn home_rows_names_ranks_ids() {
        let t = t();
        let h = t.cat.home(10, 20).unwrap();
        assert_eq!(h.generation, 1);
        let got: Vec<(usize, &str, &str, usize)> = h.rows.iter().map(|r| (r.rank, r.context.as_str(), r.name.as_str(), r.length)).collect();
        // Hero (rank 0), the empty row (3) and the brand row (4) are left out.
        assert_eq!(
            got,
            [
                (1, "continueWatching", "Continue Watching", 2),
                (2, "standard_compact_list", "Trending", 5),
                (5, "standard_compact_list", "New Movies", 2 + PAGE as usize),
            ]
        );
        assert_eq!(h.rows[0].id, RowId { generation: 1, list_id: CONTINUE_WATCHING_SET.into() });
        assert_eq!(h.rows[1].id.list_id, "set-trending");
        assert_eq!(ids(&h.rows[0].items), [e(11), e(12)]);
        assert_eq!(ids(&h.rows[1].items), [e(21), e(22), e(23)]);
        let titles: Vec<&str> = h.rows[1].items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, ["Fake Trending 1", "Fake Trending 2", "Fake Trending 3"]);
        let kinds: Vec<Kind> = h.rows[1].items.iter().map(|i| i.kind).collect();
        assert_eq!(kinds, [Kind::Movie, Kind::Show, Kind::Movie]);
        assert_eq!(h.rows[1].items[0].runtime_s, Some(6000));
        // 2 requests: deeplink, then the home page with the limits.
        let urls = t.urls();
        assert_eq!(urls.len(), 2);
        assert!(urls[0].starts_with("https://explore.test/explore/v1.10/getDeeplink?"), "{}", urls[0]);
        assert!(urls[0].ends_with("&refId=home&refIdType=deeplinkId&action=browse"), "{}", urls[0]);
        assert!(urls[1].contains("/getPage/fake-home-page?"), "{}", urls[1]);
        assert!(urls[1].ends_with("&disableSmartFocus=true&limit=20&enhancedContainersLimit=10"), "{}", urls[1]);
        // A second home is a new generation.
        assert_eq!(t.cat.home(10, 20).unwrap().generation, 2);
    }

    #[test]
    fn home_limits_rows_and_items() {
        let h = t().cat.home(2, 2).unwrap();
        assert_eq!(h.rows.len(), 2);
        assert_eq!(ids(&h.rows[1].items), [e(21), e(22)]);
        assert_eq!(h.rows[1].length, 5, "length is the whole row");
    }

    #[test]
    fn row_paging_has_more_and_offset() {
        let t = t();
        let h = t.cat.home(10, 20).unwrap();
        let row = &h.rows[1];
        let RowOutcome::Page(p0) = t.cat.row_op(row, 0, 10, 20).unwrap() else { panic!("not a page") };
        assert_eq!((ids(&p0.items), p0.next), (vec![e(21), e(22), e(23)], Some(3)));
        assert!(t.last_url().contains("/getSet/set-trending?"));
        assert!(t.last_url().ends_with(&format!("&limit={PAGE}&offset=0")), "{}", t.last_url());
        let RowOutcome::Page(p1) = t.cat.row_op(row, 3, 10, 20).unwrap() else { panic!("not a page") };
        assert_eq!((ids(&p1.items), p1.next), (vec![e(24), e(25)], None));
        assert!(t.last_url().ends_with("&offset=3"), "{}", t.last_url());
        let titles: Vec<&str> = p1.items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, ["Fake Trending 4", "Fake Trending 5"]);
    }

    #[test]
    fn details_movie() {
        let t = t();
        let d = t.cat.details(&e(12)).unwrap();
        assert_eq!((d.id.as_str(), d.kind, d.title.as_str()), (e(12).as_str(), Kind::Movie, "Fake Movie Two"));
        assert_eq!(d.synopsis, "Medium fake synopsis of the movie.");
        assert_eq!((d.year, d.maturity.as_deref(), d.runtime_s), (Some(2021), Some("PG-13"), Some(6000)));
        assert_eq!((d.season_count, d.episode_count), (None, None));
        let bd = d.backdrop.unwrap();
        assert_eq!((bd.width, bd.height), BACKDROP);
        assert!(bd.url.contains("/FAKEBG12/scale?"), "{}", bd.url);
        assert!(t.last_url().contains(&format!("/getPage/entity-{U}12?")), "{}", t.last_url());
    }

    #[test]
    fn details_show_and_seasons() {
        let t = t();
        let d = t.cat.details(&e(11)).unwrap();
        assert_eq!((d.kind, d.title.as_str(), d.year, d.runtime_s), (Kind::Show, "Fake Series One", Some(2019), None));
        assert_eq!((d.season_count, d.episode_count), (Some(2), Some(7)));
        let s = t.cat.seasons(&e(11)).unwrap();
        let got: Vec<(&str, u32, &str, u32)> = s.iter().map(|s| (s.id.as_str(), s.number, s.short_name.as_str(), s.episode_count)).collect();
        assert_eq!(got, [("season-fake-0001", 1, "Season 1", 5), ("season-fake-0002", 2, "Season 2", 2)]);
        // A movie has no seasons.
        assert!(t.cat.seasons(&e(12)).unwrap().is_empty());
    }

    /// Review N2: the details page of a show asks `details` and `seasons` of the same entity at
    /// the same time; that is one `getPage`. Another entity, or the same one after `PAGE_TTL`, is
    /// a new request.
    #[test]
    fn entity_page_kept_30_s() {
        let t = t();
        std::thread::scope(|s| {
            let a = s.spawn(|| t.cat.details(&e(11)).unwrap());
            let b = s.spawn(|| t.cat.seasons(&e(11)).unwrap());
            assert_eq!(a.join().unwrap().season_count, Some(2));
            assert_eq!(b.join().unwrap().len(), 2);
        });
        assert_eq!(t.count(), 1, "one getPage for details and seasons");
        t.cat.details(&e(11)).unwrap();
        assert_eq!(t.count(), 1);
        t.cat.details(&e(12)).unwrap();
        assert_eq!(t.count(), 2, "another entity");
        // Older than PAGE_TTL: asked again.
        for (at, _) in t.cat.pages.lock().unwrap().values_mut() {
            *at = Instant::now().checked_sub(PAGE_TTL).unwrap();
        }
        t.cat.seasons(&e(11)).unwrap();
        assert_eq!(t.count(), 3);
        // An error is not kept.
        let f = make(|_| Err("request failed".into()), Session::default(), Ok(TOKEN.into()));
        assert!(f.cat.details(&e(11)).is_err());
        assert!(f.cat.pages.lock().unwrap().is_empty());
    }

    /// M3: the region of the session comes from the access token's claims; none: US.
    #[test]
    fn session_region_from_token() {
        use base64::engine::general_purpose::URL_SAFE_NO_PAD;
        use base64::Engine;
        let jwt = |claims: serde_json::Value| format!("eyJhbGciOiJub25lIn0.{}.sig", URL_SAFE_NO_PAD.encode(claims.to_string()));
        let both = serde_json::json!({"context": {"active_session": {"portability_location": {"country_code": "tw"}, "location": {"country_code": "JP"}}}});
        assert_eq!(Session::from_token(&jwt(both)).region.as_deref(), Some("TW"));
        let loc = serde_json::json!({"context": {"location": {"country_code": "JP"}}});
        assert_eq!(Session::from_token(&jwt(loc)).region.as_deref(), Some("JP"));
        assert_eq!(Session::from_token(&jwt(serde_json::json!({"region": "SG"}))).region.as_deref(), Some("SG"));
        for bad in [jwt(serde_json::json!({"region": "USA"})), jwt(serde_json::json!({"sub": "x"})), "not-a-jwt".into(), "a.%%%.b".into()] {
            assert_eq!(Session::from_token(&bad), Session::default(), "{bad}");
        }
        // The URL uses the token's region.
        let s = Session::from_token(&jwt(serde_json::json!({"region": "TW"})));
        let c = DisneyCatalog::new(HashMap::from([("getSet".into(), "https://x/{region}/".into())]), s, Box::new(NoToken));
        assert_eq!(c.url("getSet", &[], &[]).unwrap(), "https://x/TW/");
    }

    struct NoToken;
    impl AccessToken for NoToken {
        fn access_token(&self) -> Res<String> {
            Err(CatalogError::Network)
        }
    }

    #[test]
    fn episodes_paging() {
        let t = t();
        let p0 = t.cat.episodes("season-fake-0001", 0).unwrap();
        assert_eq!(p0.items.len(), 3);
        assert_eq!(p0.next, Some(3));
        assert!(t.last_url().contains("/getSeason/season-fake-0001?"));
        assert!(t.last_url().ends_with(&format!("&limit={PAGE}&offset=0")), "{}", t.last_url());
        let p1 = t.cat.episodes("season-fake-0001", 3).unwrap();
        assert_eq!((p1.items.len(), p1.next), (2, None));
        let all: Vec<(String, u32, u32, &str)> = p0.items.iter().chain(&p1.items).map(|e| (e.id.clone(), e.season, e.number, e.title.as_str())).collect();
        assert_eq!(
            all,
            [
                (e(51), 1, 1, "Fake Episode 1"),
                (e(52), 1, 2, "Fake Episode 2"),
                (e(53), 1, 3, "Fake Episode 3"),
                (e(54), 1, 4, "Fake Episode 4"),
                (e(55), 1, 5, "Fake Episode 5"),
            ]
        );
        // The count equals the season's episode count.
        let s = t.cat.seasons(&e(11)).unwrap();
        assert_eq!(all.len() as u32, s[0].episode_count);
        let s2 = t.cat.episodes("season-fake-0002", 0).unwrap();
        assert_eq!((s2.items.len() as u32, s2.next), (s[1].episode_count, None));
        assert_eq!(p0.items[0].runtime_s, Some(2700));
        assert!(p0.items[0].still.as_ref().unwrap().url.contains("/FAKEEP51/"));
    }

    #[test]
    fn search_results() {
        let t = t();
        let p = t.cat.search("  fake title ", 0).unwrap();
        assert_eq!((ids(&p.items), p.next), (vec![e(22), e(12), e(41)], None));
        let titles: Vec<&str> = p.items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, ["Fake Trending 2", "Fake Movie Two", "Fake New 1"]);
        assert!(t.last_url().ends_with("&query=fake%20title"), "{}", t.last_url());
        assert!(t.cat.search("nothing", 0).unwrap().items.is_empty());
        let n = t.count();
        assert!(t.cat.search("  ", 0).unwrap().items.is_empty());
        assert!(t.cat.search("fake", 1).unwrap().items.is_empty());
        assert_eq!(t.count(), n, "no request for an empty term or a later page");
    }

    #[test]
    fn continue_watching_row() {
        let t = t();
        let r = t.cat.continue_watching().unwrap().unwrap();
        assert_eq!((r.context.as_str(), r.name.as_str(), r.length), ("continueWatching", "Continue Watching", 2));
        assert_eq!(r.id.list_id, CONTINUE_WATCHING_SET);
        assert_eq!(ids(&r.items), [e(11), e(12)]);
        assert!(t.last_url().contains(&format!("/getSet/{CONTINUE_WATCHING_SET}?")), "{}", t.last_url());
        let empty = make(|_| Ok((200, fixture("set_empty.json"))), Session::default(), Ok(TOKEN.into()));
        assert_eq!(empty.cat.continue_watching().unwrap(), None);
    }

    #[test]
    fn session_values_and_defaults_in_urls() {
        let t = t();
        t.cat.search("x", 0).unwrap();
        let u = t.last_url();
        assert!(u.contains("apiVersion=5.1&region=US&impliedMaturityRating=1850&kidsModeEnabled=false&appLanguage=en-US&partner=disney"), "{u}");
        let s = Session { region: Some("TW".into()), implied_maturity_rating: Some(1450), kids_mode: Some(true), app_language: Some("zh-Hant".into()) };
        let t = make(fixtures, s, Ok(TOKEN.into()));
        t.cat.search("x", 0).unwrap();
        let u = t.last_url();
        assert!(u.contains("region=TW&impliedMaturityRating=1450&kidsModeEnabled=true&appLanguage=zh-Hant&"), "{u}");
    }

    #[test]
    fn endpoint_errors() {
        let t = t();
        let mut eps = endpoints();
        eps.insert("getSet".into(), "https://explore.test/{version}/getSet/{setId}/{unknownParam}".into());
        eps.remove("search");
        let c = DisneyCatalog::with_parts(eps, Session::default(), Box::new(Token(Ok(TOKEN.into()))), Box::new(Fake { route: Box::new(fixtures), seen: t.seen.clone() }), Arc::new(|_| {}), vec![]);
        assert_eq!(c.continue_watching(), Err(CatalogError::Api("getSet: endpoint template has an unknown parameter".into())));
        assert_eq!(c.search("x", 0), Err(CatalogError::Api("search: endpoint not configured".into())));
        assert_eq!(t.count(), 0, "no request with a bad URL");
    }

    #[test]
    fn posters_have_no_token() {
        let t = t();
        let h = t.cat.home(10, 20).unwrap();
        let mut urls: Vec<String> = h.rows.iter().flat_map(|r| &r.items).filter_map(|i| i.poster.as_ref()).map(|p| p.url.clone()).collect();
        urls.extend(t.cat.details(&e(12)).unwrap().backdrop.map(|b| b.url));
        urls.extend(t.cat.episodes("season-fake-0001", 0).unwrap().items.into_iter().filter_map(|e| e.still).map(|s| s.url));
        assert_eq!(urls.len(), 7 + 1 + 3);
        for u in &urls {
            assert!(u.starts_with(IMAGE_BASE), "{u}");
            assert!(!u.contains(TOKEN) && !u.to_ascii_lowercase().contains("token") && !u.contains("Bearer"), "{u}");
        }
        assert_eq!(
            h.rows[1].items[0].poster.as_ref().unwrap().url,
            format!("{IMAGE_BASE}FAKEIMG21/scale?width=665&aspectRatio=1.78&format=jpeg")
        );
        // An image id with other characters gives no image.
        let v: Value = serde_json::json!({"artwork": {"standard": {"tile": {"1.78": {"imageId": "x?token=1"}}}}});
        assert_eq!(image(&v, &["tile"], "1.78", POSTER), None);
    }

    /// REQ-MSV-064: Chrome on Linux, no other device identity.
    #[test]
    fn request_headers_chrome_linux() {
        let t = t();
        t.cat.home(10, 20).unwrap();
        let seen = t.seen.lock().unwrap();
        assert_eq!(seen.len(), 2);
        let other_os = ["andr", "oid"].concat();
        for (_, h) in seen.iter() {
            let get = |k: &str| h.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| v.as_str()).unwrap();
            let ua = get("User-Agent");
            assert_eq!(ua, crate::disney_auth::USER_AGENT, "same UA as the login requests");
            assert!(ua.contains("Linux") && ua.contains("Chrome"), "{ua}");
            assert!(!ua.to_ascii_lowercase().contains(&other_os), "{ua}");
            assert!(!get("x-bamsdk-platform").contains(&other_os));
            assert_eq!(get("x-bamsdk-platform"), SDK_PLATFORM);
            assert_eq!(get("Authorization"), format!("Bearer {TOKEN}"));
            // Issue #188 acceptance 2: after the login, the home page's `X-Request-Yp-Id`.
            assert_eq!(get("X-Request-Yp-Id"), crate::disney_auth::YP_SERVICE_ID_HOME);
            assert_ne!(get("X-Request-Yp-Id"), crate::disney_auth::YP_SERVICE_ID);
            assert_eq!(get("X-Request-ID").len(), 36);
            for (k, v) in h.iter().filter(|(k, _)| k != "Authorization") {
                assert!(!v.contains(TOKEN), "token in header {k}");
            }
        }
    }

    /// REQ-MSV-061: errors and log lines never have the token (network errors, HTTP errors,
    /// service errors, bad JSON).
    #[test]
    fn token_not_in_errors_or_logs() {
        let mut errors = Vec::new();
        let routes: Vec<Route> = vec![
            Box::new(|_| Err("request failed".into())),
            Box::new(|_| Ok((401, String::new()))),
            Box::new(|_| Ok((500, String::new()))),
            Box::new(|_| Ok((200, fixture("error.json")))),
            Box::new(|_| Ok((200, format!("not json {TOKEN}")))),
        ];
        let mut logs = Vec::new();
        for r in routes {
            let t = make(r, Session::default(), Ok(TOKEN.into()));
            errors.push(t.cat.home(5, 5).unwrap_err());
            errors.push(t.cat.details(&e(12)).unwrap_err());
            logs.extend(t.logs.lock().unwrap().iter().cloned());
        }
        assert_eq!(errors[0], CatalogError::Network);
        assert_eq!(errors[2], CatalogError::NotLoggedIn(LOGIN));
        assert_eq!(errors[2].to_string(), "catalog: not logged in (run `omniplay login disney`)");
        assert_eq!(errors[4], CatalogError::Api("getDeeplink: HTTP 500".into()));
        assert_eq!(errors[6], CatalogError::Api("getDeeplink: error fake.error.code".into()));
        assert_eq!(errors[8], CatalogError::Parse("getDeeplink: response is not JSON".into()));
        assert_eq!(logs.len(), 2 * 4, "3 retries and a give-up line, for 2 calls");
        assert!(logs[0].starts_with("[disney] getDeeplink: request failed, retry 1/3"), "{}", logs[0]);
        let text = format!("{errors:?} {}", errors.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ")) + &logs.join("\n");
        assert!(!text.contains(TOKEN), "{text}");
        assert!(!text.contains("fake failure message"), "service message text is not kept");
    }

    #[test]
    fn token_error_sends_nothing() {
        let t = make(fixtures, Session::default(), Err(CatalogError::NotLoggedIn(LOGIN)));
        assert_eq!(t.cat.home(5, 5), Err(CatalogError::NotLoggedIn(LOGIN)));
        assert_eq!(t.cat.search("x", 0), Err(CatalogError::NotLoggedIn(LOGIN)));
        assert_eq!(t.count(), 0);
    }

    #[test]
    fn entity_ids() {
        let v = |j: Value| entity_id(&j);
        assert_eq!(v(serde_json::json!({"id": "x", "actions": [{"type": "browse", "pageId": "entity-a"}]})), Some("entity-a".into()));
        assert_eq!(v(serde_json::json!({"id": "x", "actions": [{"type": "playback", "deeplinkId": "b"}]})), Some("entity-b".into()));
        assert_eq!(v(serde_json::json!({"id": "c"})), Some("entity-c".into()));
        assert_eq!(v(serde_json::json!({"id": "entity-"})), None);
        assert_eq!(v(serde_json::json!({})), None);
        // DEF-DSN-DEEPLINK 7.5 case 5: an episode with only a playback action keeps the bare
        // deeplinkId; with a browse action, the page id.
        let e = |j: Value| episode_id(&j);
        assert_eq!(e(serde_json::json!({"id": "x", "actions": [{"type": "playback", "deeplinkId": "d1"}]})), Some("d1".into()));
        assert_eq!(e(serde_json::json!({"id": "x", "actions": [{"type": "browse", "pageId": "entity-a"}, {"type": "playback", "deeplinkId": "d1"}]})), Some("entity-a".into()));
        assert_eq!(e(serde_json::json!({"id": "c"})), Some("entity-c".into()));
    }

    #[test]
    fn encode_params() {
        assert_eq!(encode("a b/c?d&e=f%"), "a%20b%2Fc%3Fd%26e%3Df%25");
        assert_eq!(encode("山"), "%E5%B1%B1");
        assert_eq!(encode("A-z_0.9~"), "A-z_0.9~");
    }
}
