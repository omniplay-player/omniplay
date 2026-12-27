//! Disney+ playback: playback URL, license, release, progress (D1-PLAY, REQ-DSN-010..017,
//! REQ-MSV-060, 061, 064). Protocol: docs/disney/research.md sections 2 to 7.
//!
//! - Identity (lead decision 56, REQ-MSV-064): the web client, Chrome on Linux, as `disney_auth`.
//!   No value of the TV app client of research section 0.2.
//! - Endpoints come from the SDK configuration file (`PlayEndpoints::from_config`), never
//!   hard-coded (lead decision, D1-PLAY point 1).
//! - Before any playback request, the account must have the no-ads entitlement
//!   (`Account::ad_free`). An ad plan is "not supported": no playback request, no ad skipping,
//!   no other stream (REQ-DSN-015, research 2.5).
//! - Playback URL (research 2.2, triage DEF-DSN-DEEPLINK 7): a page id (`TitleRef::Page`) first
//!   asks `getPage` for the page's playback action and takes its `deeplinkId`; a `/play/` id or
//!   a catalog episode id (`TitleRef::Deeplink`) is that `deeplinkId`. `getDeeplink`
//!   (`refIdType=deeplinkId`, `action=playback`) gives the `resourceId`; POST `mediaPayload`
//!   with it gives the master playlist URL. The playlists then go through
//!   `hls::open` (track choice, encryption per track, REQ-DSN-017, 022).
//! - License (`DisneyLicense`, research 4.2): the raw challenge goes to the `widevineLicense`
//!   endpoint, the answer is the raw license (`cdm::license_exchange`, with CDM privacy mode on
//!   the same session, lead decision 77 addition). Video only through `DecryptAndDecodeFrame`.
//! - Release (research 4.3): the service has no release request. At the end the progress
//!   reports end (`Progress::finish`), `license released` goes to the log, and the engine
//!   destroys the CDM right after `release` (the CDM session ends with it).
//! - Progress (REQ-DSN-016, research 6.2, [不確定] T10): start, pause, resume, every 30 s while
//!   playing, and end, all with the playback session id of the `mediaPayload` request. Each
//!   report is a batch of CloudEvents envelopes and a `client` block, the web SDK's format
//!   (`event_body`, triage DEF-DSN-PROGRESS-400 2). The `send` URL's `{condition}` is `fresh`.
//!   A failed report is a log line only: the playback goes on, the player and the screen get no
//!   error (lead decision 93). The `data` of each envelope has the ids of the playback that the
//!   service needs to store the position (triage DEF-DSN-PROGRESS-400 6.4, 6.6): `entityId`,
//!   `actionInfoBlock` (`getDeeplink`), `playbackInfoBlock` (`mediaPayload`) and
//!   `subscriptionId` (one account query per program). After the end, one `getUserState` read
//!   gives the stored position for the log (`progress userstate`).
//! - Errors (REQ-DSN-014, research 7): `PlayError`, Chinese messages without the service name
//!   (the login hint names the login command only). `NFVIEW_FAKE_LICENSE_ERR=disney:<kind>`
//!   injects one (`fake_license_error`).
//!
//! Nothing here prints or logs a token, the license, the challenge or a full URL: errors carry
//! a request name, an HTTP status or a service error code only (REQ-MSV-061).

use crate::disney_auth::{self, Api, DisneyError, Endpoint, Endpoints, Req, Resp, Secret, Session, WebClient};
use crate::nfsource::LicenseProvider;
use crate::playreport::Snapshot;
use crate::cdm::Cdm;
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------- constants

/// Public login page of the web client (client id).
const LOGIN_PAGE: &str = disney_auth::LOGIN_PAGE;
/// `{scenario}` of `mediaPayload`: the web client on Linux Chrome (`docs/qa/D0.md` T2,
/// triage DEF-DSN-MEDIA 3.1).
pub const SCENARIO: &str = "ctr-regular";
/// `{version}` of the explore endpoints (research 6.2). [不確定] the web client's version (T1).
pub const EXPLORE_VERSION: &str = "v1.10";
/// Resolution limit asked for: the web client's with Widevine L3 (research 2.2, 5.3; triage
/// DEF-DSN-MEDIA 4.3). Not higher.
pub const MAX_RESOLUTION: (u32, u32) = (1280, 720);
/// Entitlement of a plan without ads (research 2.5, `dsn/api.py:356`). [不確定] the web value.
pub const NO_ADS_ENTITLEMENT: &str = "DISNEY_PLUS_NO_ADS";
/// Account query for the entitlements. [不確定] the web client's query (research 8.2, T1).
/// Also the progress `subject` ids (triage DEF-DSN-PROGRESS-400 2.4): the service session id
/// (`activeSession.sessionId`) and the active profile id (`account.activeProfile.id`, the field
/// `disney_catalog::Q_PROFILES` reads in the same query).
pub const Q_ENTITLEMENTS: &str = "query EntitledGraphMeQuery { me { account { id activeProfile { id attributes { languagePreferences { playbackLanguage } } } } activeSession { sessionId entitlements } } }";
/// Where the entitlements may be in the answer. [不確定]
pub const ENTITLEMENT_PATHS: [&str; 2] = ["/data/me/activeSession/entitlements", "/data/me/account/entitlements"];
/// `getDeeplink` reference type of a page id `entity-<id>` and of the id of a `/play/<id>` URL.
/// The web client makes `/play/<id>` from the `deeplinkId` of the playback action, and reads it
/// back with `refIdType=deeplinkId` (triage DEF-DSN-DEEPLINK 3.2, 3.3). `playbackId` is not a
/// `refIdType`: it is a field of the `mediaPayload` body.
pub const REF_DEEPLINK: &str = "deeplinkId";
/// The progress events of one playback, by the names of the log lines. `event_body` gives the
/// envelopes of each one (triage DEF-DSN-PROGRESS-400 2.5): `EV_START` is the startup
/// envelopes of `STARTUP_ACTIVITIES`, event `started` and one heartbeat; `EV_PAUSE`, `EV_RESUME`, `EV_END` are event
/// `paused`, `resumed`, `ended`; `EV_HEARTBEAT` is one periodic heartbeat.
pub const EV_START: &str = "playbackStarted";
pub const EV_PAUSE: &str = "playbackPaused";
pub const EV_RESUME: &str = "playbackResumed";
pub const EV_HEARTBEAT: &str = "playbackHeartbeat";
pub const EV_END: &str = "playbackEnded";
/// Envelope `type` URNs (triage DEF-DSN-PROGRESS-400 2.5).
pub const T_STARTUP: &str = "urn:dss:event:client:playback:startup:v1";
pub const T_EVENT: &str = "urn:dss:event:client:playback:event:v1";
pub const T_HEARTBEAT: &str = "urn:dss:event:client:playback:heartbeat:v1";
/// Envelope `datacontenttype` of the web SDK (triage 2.2).
pub const DATA_CONTENT_TYPE: &str = "application/json;charset=utf-8";
/// `client.device` values the player does not know (lead addition 2 of issue #277).
pub const UNKNOWN_DEVICE: &str = "n/a";
/// `startupActivity` of the startup envelopes of `EV_START`, in order (triage
/// DEF-DSN-PROGRESS-400 6.6 step 5; SG `progress.py` `STARTUP_ACTIVITIES`).
pub const STARTUP_ACTIVITIES: [&str; 9] = ["requested", "fetched", "preparing", "masterFetched", "drmKeyFetched", "variantFetched", "variantFetched", "initialized", "ready"];
/// Account query for the progress `subscriptionId` (triage 6.6 step 4). [不確定] the web
/// client's query: this is SG's `SubscriptionQuery`.
pub const Q_SUBSCRIPTIONS: &str = "query SubscriptionQuery { me { identity { subscriber { subscriptions { id isEntitled } } } } }";
/// A progress event every this long while playing (research 6.2: 30 s).
pub const HEARTBEAT: Duration = Duration::from_secs(30);
/// `{condition}` of the progress `send` URL: the web client's value for the current token
/// (triage DEF-DSN-PROGRESS 3.2, lead decision 93).
pub const TOKEN_STATE: &str = "fresh";
/// Failed progress events of one kind with one cause: the first this many are all logged
/// (lead decision 93).
pub const PROGRESS_LOG_FIRST: u32 = 3;
/// After `PROGRESS_LOG_FIRST`: one line for every this many failures (the 10th, 20th, ...).
pub const PROGRESS_LOG_EVERY: u32 = 10;
/// `wait_sent` waits at most this long for the last events.
pub const FINISH_WAIT: Duration = Duration::from_secs(3);
/// Largest answer read.
const MAX_BODY: u64 = 8 << 20;

// ---------------------------------------------------------------- errors (REQ-DSN-014, 015)

/// Playback errors the user acts on. `Display` is the message for the screen: Chinese, the
/// cause and the action, no service name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayError {
    /// Too many streams at once (research 7.2, error 75).
    Quota,
    /// Not available in the current location.
    Region,
    /// Login expired.
    Auth,
    /// The plan has ads (REQ-DSN-015).
    AdPlan,
    /// The plan does not include this title (`not-entitled`).
    NotEntitled,
    /// The service is not available now (5xx, network).
    Unavailable,
    /// The title page has no playback action (triage DEF-DSN-DEEPLINK 7.4).
    NoPlayback,
    /// The profile of the login data differs from the profile the browse window chose
    /// (DEF-DSN-NOPLAYBACK): another program replaced the login. No request is sent.
    ProfileChanged,
}

impl fmt::Display for PlayError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            PlayError::Quota => "同時播放的裝置數已達上限，已停止播放。請先停止其他裝置上的播放，再重新播放。",
            PlayError::Region => "這部片在目前所在的地區不能播放，已停止播放。",
            PlayError::Auth => "登入已失效，已停止播放。請執行 omniplay login disney 重新登入，再重新播放。",
            PlayError::AdPlan => "這個方案有廣告，目前不支援。",
            PlayError::NotEntitled => "目前的方案不能播放這部片。",
            PlayError::Unavailable => "服務暫時無法使用，已停止播放。請稍後再重新播放。",
            PlayError::NoPlayback => "這個片名沒有播放動作。",
            PlayError::ProfileChanged => "設定檔已改變，請重新選擇設定檔。",
        })
    }
}

impl std::error::Error for PlayError {}

/// Service error codes of the playback and license answers (research 7.2). The codes are
/// [不確定] (research T11): qa adds the real ones. Matched without case, as a part of the code.
pub const ERROR_CODES: &[(&str, PlayError)] = &[
    ("not-entitled", PlayError::NotEntitled),
    // [不確定] quota (error 75 on screen).
    ("concurrency", PlayError::Quota),
    ("concurrent", PlayError::Quota),
    ("too-many", PlayError::Quota),
    ("stream-limit", PlayError::Quota),
    // [不確定] region.
    ("location", PlayError::Region),
    ("region", PlayError::Region),
    ("geo", PlayError::Region),
    ("blackout", PlayError::Region),
    // [不確定] login.
    ("unauthorized", PlayError::Auth),
    ("token", PlayError::Auth),
    ("auth", PlayError::Auth),
];

/// The first service error code of an answer: `errors[0].extensions.code`, `errors[0].code` or
/// `error_code` (research 7.2).
pub fn error_code(body: &[u8]) -> Option<String> {
    let v: Value = serde_json::from_slice(body).ok()?;
    ["/errors/0/extensions/code", "/errors/0/code", "/error_code", "/code"]
        .iter()
        .find_map(|p| v.pointer(p).and_then(Value::as_str))
        .map(str::to_string)
}

/// The `PlayError` of an answer that is not a success. None: not one of the known errors.
/// HTTP 429 is a rate limit: `Unavailable` whatever the error code (TD-DSN-PLAY-NITS).
pub fn classify(status: u16, body: &[u8]) -> Option<PlayError> {
    if status == 429 {
        return Some(PlayError::Unavailable);
    }
    if let Some(code) = error_code(body) {
        let c = code.to_ascii_lowercase();
        if let Some((_, e)) = ERROR_CODES.iter().find(|(k, _)| c.contains(k)) {
            return Some(e.clone());
        }
    }
    match status {
        401 => Some(PlayError::Auth),
        500..=599 => Some(PlayError::Unavailable),
        _ => None,
    }
}

/// The error for the user of an answer that is not a success; the detail (request name,
/// status, error code) goes to stderr.
fn answer_error(op: &str, status: u16, body: &[u8]) -> anyhow::Error {
    let code = short_code(body);
    eprintln!("[disney] {op}: HTTP {status}, error code {code}");
    match classify(status, body) {
        Some(e) => e.into(),
        None => anyhow!("無法開始播放（{op}：HTTP {status}），已停止播放。請稍後再重新播放。"),
    }
}

/// The service error code of an answer for the log (at most 60 characters), "-" when none.
fn short_code(body: &[u8]) -> String {
    error_code(body).unwrap_or_else(|| "-".into()).chars().take(60).collect()
}

/// Why a progress event was not sent (`Account::send_event`). `Display` is for the log only:
/// no URL, no token, no message for the user (lead decision 93).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgressFailure {
    /// The service answered with this status (not 200) and error code ("-" when none).
    Http { status: u16, code: String },
    /// No answer: the network error kind.
    Net(String),
    /// Not sent: no endpoint, or no usable login data.
    NotSent(&'static str),
    /// HTTP 202: the service refused some events; the `status` of each one.
    Rejected(Vec<String>),
}

impl fmt::Display for ProgressFailure {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ProgressFailure::Http { status, .. } => write!(f, "HTTP {status}"),
            ProgressFailure::Net(kind) => write!(f, "network error: {kind}"),
            ProgressFailure::NotSent(why) => f.write_str(why),
            ProgressFailure::Rejected(_) => f.write_str("HTTP 202"),
        }
    }
}

impl std::error::Error for ProgressFailure {}

/// The progress `send` URL: `{condition}` replaced with `TOKEN_STATE`; no other change.
pub fn progress_url(href: &str) -> String {
    href.replace("{condition}", TOKEN_STATE)
}

/// Environment variable: progress events of the test content in `browse --fake` (`disney_open`)
/// that take this many milliseconds each and send nothing (TD-DSN-PLAY-NITS, lead decision 5).
/// Not used for a Disney+ title.
pub const FAKE_PROGRESS_DELAY_ENV: &str = "NFVIEW_FAKE_PROGRESS_DELAY_MS";

/// `NFVIEW_FAKE_PROGRESS_DELAY_MS=<ms>`: the time of one fake progress event. None: not set or
/// not a number (logged).
pub fn fake_progress_delay() -> Option<Duration> {
    parse_delay(std::env::var(FAKE_PROGRESS_DELAY_ENV).ok().as_deref())
}

fn parse_delay(v: Option<&str>) -> Option<Duration> {
    let v = v?.trim();
    match v.parse::<u64>() {
        Ok(ms) => Some(Duration::from_millis(ms)),
        Err(_) => {
            eprintln!("[disney] {FAKE_PROGRESS_DELAY_ENV}: not a number of milliseconds; not used");
            None
        }
    }
}

/// `NFVIEW_FAKE_LICENSE_ERR=disney:quota|region|auth` (REQ-DSN-014): the license request
/// fails with that error, without a request. Checked by the license of Disney+ titles and of
/// the test content, so the messages can be seen without an account.
pub fn fake_license_error() -> Option<PlayError> {
    parse_fake(std::env::var("NFVIEW_FAKE_LICENSE_ERR").ok().as_deref())
}

fn parse_fake(v: Option<&str>) -> Option<PlayError> {
    let kind = v?.trim().strip_prefix("disney:")?;
    match kind {
        "quota" => Some(PlayError::Quota),
        "region" => Some(PlayError::Region),
        "auth" => Some(PlayError::Auth),
        other => {
            eprintln!("[disney] NFVIEW_FAKE_LICENSE_ERR: unknown kind {other:?} (quota, region, auth); not used");
            None
        }
    }
}

// ---------------------------------------------------------------- transport

/// One HTTP request with a byte body. No `Debug`: the headers hold the bearer value.
pub struct Request {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

/// Transport: every status comes back as (status, body); `Err` is a network failure only.
pub trait Net: Send + Sync {
    fn send(&self, req: &Request) -> Result<(u16, Vec<u8>)>;
}

/// `ureq` transport. Errors name the failure kind only (no URL, no header).
pub struct UreqNet(ureq::Agent);

impl UreqNet {
    pub fn new() -> Self {
        UreqNet(crate::msl::http_agent(Duration::from_secs(30)))
    }
}

impl Default for UreqNet {
    fn default() -> Self {
        Self::new()
    }
}

impl Net for UreqNet {
    fn send(&self, req: &Request) -> Result<(u16, Vec<u8>)> {
        let mut r = self.0.request(req.method, &req.url);
        for (k, v) in &req.headers {
            r = r.set(k, v);
        }
        let res = match &req.body {
            Some(b) => r.send_bytes(b),
            None => r.call(),
        };
        let resp = match res {
            Ok(x) | Err(ureq::Error::Status(_, x)) => x,
            Err(e) => return Err(crate::seek_index::http_error(e)),
        };
        let status = resp.status();
        let mut body = Vec::new();
        resp.into_reader().take(MAX_BODY).read_to_end(&mut body).map_err(|e| anyhow!("{}", crate::seek_index::read_error(&e)))?;
        Ok((status, body))
    }
}

/// `disney_auth::Http` over a `Net` (login data, refresh, account queries).
struct AuthHttp(Arc<dyn Net>);

impl disney_auth::Http for AuthHttp {
    fn send(&self, req: &Req) -> Result<Resp> {
        let r = Request { method: req.method, url: req.url.clone(), headers: req.headers.clone(), body: req.body.clone().map(String::into_bytes) };
        let (status, body) = self.0.send(&r)?;
        Ok(Resp { status, body: String::from_utf8_lossy(&body).into_owned() })
    }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A random UUID (version 4), for the playback session id.
pub fn new_uuid() -> String {
    let mut b: [u8; 16] = rand::random();
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

// ---------------------------------------------------------------- titles and endpoints

/// A title to play, from `omniplay play <url|id>` or a catalog id (`from_catalog_id`). The 2
/// kinds of id are 2 variants: the id text is never used to guess the kind during playback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TitleRef {
    /// A page id `entity-<uuid>` (a details page URL, an `entity-` id, a movie or a show):
    /// `getPage` gives the `deeplinkId` of the page's playback action (triage 7.2, 7.4).
    Page(String),
    /// A `deeplinkId` (a `/play/<uuid>` URL, a catalog episode with only a playback action):
    /// asked with `getDeeplink` directly (triage 3.3, 7.3).
    Deeplink(String),
}

impl TitleRef {
    pub fn id(&self) -> &str {
        match self {
            TitleRef::Page(id) | TitleRef::Deeplink(id) => id,
        }
    }

    /// The kind, for the log: `page` or `deeplink`.
    pub fn kind(&self) -> &'static str {
        match self {
            TitleRef::Page(_) => "page",
            TitleRef::Deeplink(_) => "deeplink",
        }
    }

    /// A `disney_catalog` id (`TitleRef.id`, `Episode.id`): a page id always has the prefix
    /// `entity-` (`disney_catalog::entity_id` adds it; the rest is not always a UUID); an id
    /// without it is an episode's `deeplinkId` (`disney_catalog::episode_id`), a UUID (the web
    /// client's `/play/<deeplinkId>`, triage 3.2). None for anything else, or for a character
    /// that cannot go into a request URL as it is.
    pub fn from_catalog_id(id: &str) -> Option<TitleRef> {
        match id.strip_prefix("entity-") {
            Some(rest) => url_safe(rest).then(|| TitleRef::Page(id.to_string())),
            None => is_uuid(id).then(|| TitleRef::Deeplink(id.to_ascii_lowercase())),
        }
    }
}

/// An id that goes into a URL as it is: letters, digits, `-`, `_`, `.` only.
fn url_safe(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

/// A UUID (8-4-4-4-12 hex digits).
fn is_uuid(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    parts.iter().map(|p| p.len()).eq([8, 4, 4, 4, 12]) && parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// A Disney+ id: `entity-<uuid>` or a bare UUID (taken as `entity-<uuid>`).
pub fn parse_id(s: &str) -> Option<TitleRef> {
    let u = s.strip_prefix("entity-").unwrap_or(s);
    is_uuid(u).then(|| TitleRef::Page(format!("entity-{}", u.to_ascii_lowercase())))
}

/// A Disney+ URL (host disneyplus.com or a subdomain): a path segment `entity-<uuid>`
/// (`/browse/entity-<uuid>`), or `/play/<uuid>` (the UUID without a prefix). The query
/// (`contextId`) is not used. None for anything else.
pub fn parse_url(arg: &str) -> Option<TitleRef> {
    let rest = arg.strip_prefix("https://").or_else(|| arg.strip_prefix("http://")).unwrap_or(arg);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.to_ascii_lowercase();
    if host != "disneyplus.com" && !host.ends_with(".disneyplus.com") {
        return None;
    }
    let path = path.split(['?', '#']).next().unwrap_or("");
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if let Some(w) = segs.windows(2).find(|w| w[0] == "play" && is_uuid(w[1])) {
        return Some(TitleRef::Deeplink(w[1].to_ascii_lowercase()));
    }
    segs.iter().filter(|s| s.starts_with("entity-")).find_map(|s| parse_id(s))
}

/// Playback endpoints from the SDK configuration (research 2.2, 4.2, 6.2). Each one with its
/// `headers` of the SDK configuration (for example `X-DSS-Feature-Filtering` of `mediaPayload`,
/// triage DEF-DSN-MEDIA 3.2), sent as `disney_auth::request_headers` does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayEndpoints {
    /// `services.explore.client.endpoints.getDeeplink`.
    pub deeplink: Endpoint,
    /// `services.explore.client.endpoints.getPage`, `{pageId}` in the href.
    pub page: Endpoint,
    /// `services.media.client.endpoints.mediaPayload`, `{scenario}` in the href.
    pub media: Endpoint,
    /// `services.drm.client.endpoints.widevineLicense`.
    pub license: Endpoint,
    /// `services.httpEnvelope.client.endpoints.send` (progress). [不確定] (T10)
    pub progress: Option<Endpoint>,
    /// `services.explore.client.endpoints.getUserState`, `{version}` in the href: the stored
    /// position after the end (`Account::user_state_line`).
    pub user_state: Option<Endpoint>,
}

impl PlayEndpoints {
    pub fn from_config(cfg: &Value) -> Result<PlayEndpoints> {
        let need = |service: &str, name: &str| disney_auth::endpoint(cfg, service, name);
        Ok(PlayEndpoints {
            deeplink: need("explore", "getDeeplink")?,
            page: need("explore", "getPage")?,
            media: need("media", "mediaPayload")?,
            license: need("drm", "widevineLicense")?,
            progress: need("httpEnvelope", "send").ok(),
            user_state: need("explore", "getUserState").ok(),
        })
    }
}

// ---------------------------------------------------------------- account

/// The logged-in web client: endpoints, and the login data file for the access token (refreshed
/// by `disney_auth::Session` when needed). Shared by the opener, the license and the progress.
pub struct Account {
    net: Arc<dyn Net>,
    web: WebClient,
    auth: Endpoints,
    play: PlayEndpoints,
    path: PathBuf,
    now: fn() -> u64,
    /// One token refresh at a time (the login data file is rewritten by a refresh).
    token_lock: Mutex<()>,
    /// `client.application.id` of the progress batches: the login page's `application.id`
    /// (`parse_app_id`), else `UNKNOWN_DEVICE`.
    app_id: String,
    /// The progress `subscriptionId`: asked once per program (`subscription_id`).
    subscription: std::sync::OnceLock<Option<String>>,
    /// The profile the browse window chose (DEF-DSN-NOPLAYBACK). Not set: no check.
    browse: std::sync::OnceLock<Arc<BrowseProfile>>,
}

/// The profile the browse window chose for the account, kept by the browse window's catalog
/// (`set_list`, `set_current`) and read before a playback (`Account::playback`): when the
/// profile of the login data is another one (the login was replaced by another program), the
/// playback stops before `getPage`. Logs name a profile as `#n` only (no id).
#[derive(Default)]
pub struct BrowseProfile {
    state: Mutex<BrowseState>,
}

#[derive(Default)]
struct BrowseState {
    ids: Vec<String>,
    current: Option<String>,
}

impl BrowseProfile {
    fn lock(&self) -> std::sync::MutexGuard<'_, BrowseState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The profile ids in the order of the list (for the `#n` of the log).
    pub fn set_list(&self, ids: Vec<String>) {
        self.lock().ids = ids;
    }

    /// The profile the browse window switched to.
    pub fn set_current(&self, id: &str) {
        self.lock().current = Some(id.to_string());
    }

    /// The log line when the profile of the token (`token`) is not the chosen one, else None.
    /// No profile chosen, or the answer has no profile: no check.
    fn mismatch(&self, token: Option<&str>) -> Option<String> {
        let st = self.lock();
        let (cur, tok) = (st.current.as_deref()?, token?);
        if cur == tok {
            return None;
        }
        let no = |id: &str| st.ids.iter().position(|p| p == id).map_or("#?".to_string(), |i| format!("#{}", i + 1));
        Some(format!("[disney] play profile token={} browse={}", no(tok), no(cur)))
    }
}

/// The log line of a title page without a playback action: the action types only
/// (`disney_catalog::action_types`), no id.
fn no_playback_line(page: &Value) -> String {
    format!("[disney] getPage no playback action types={}", crate::disney_catalog::action_types(page))
}

/// What `getDeeplink` (and `getPage`) give for the progress reports of one playback (triage
/// DEF-DSN-PROGRESS-400 6.6 steps 1, 3, 8).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlaybackTarget {
    /// `resourceId` of the playback action (the `mediaPayload` `playbackId`).
    pub resource_id: String,
    /// `data.entityId`: the playback action's `deeplinkId` (else the one asked for), without
    /// an `entity-` prefix, as SG.
    pub entity_id: String,
    /// `data.actionInfoBlock`: the first non-empty `infoBlock` of the action's `options[]`.
    /// [不確定] the place (SG `plugin.py` 903 to 907).
    pub action_info: Option<String>,
    /// `data.mediaTitle`: the action's `internalTitle`.
    pub media_title: Option<String>,
    /// `personalization.pid` of the title, for `getUserState`. [不確定] the place.
    pub pid: Option<String>,
}

/// What the `mediaPayload` answer gives besides the playlist URL (`tracking.qoe`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaQoe {
    /// `data.playbackInfoBlock`.
    pub playback_info: Option<String>,
    /// `data.pboVersion`.
    pub pbo_version: Option<u64>,
}

/// One playback: the master playlist URL, the account answer and the progress ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Playback {
    pub master: String,
    pub me: Me,
    pub target: PlaybackTarget,
    pub qoe: MediaQoe,
}

/// A non-empty string at `ptr` of `v`.
fn str_at(v: &Value, ptr: &str) -> Option<String> {
    v.pointer(ptr).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)
}

/// The account answer of `Account::me`: the ad plan check and the progress `subject` ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Me {
    pub ad_free: bool,
    /// The service's device session id (`activeSession.sessionId`), not the playback session id.
    pub session_id: Option<String>,
    pub profile_id: Option<String>,
    /// `languagePreferences.playbackLanguage` of the active profile (DSN-AUDIO-PREF): only this
    /// field of the profile is read. None: not in the answer.
    pub playback_language: Option<String>,
}

/// `application.id` of the login page's inline SDK settings, the object the web app gives the
/// SDK at start (triage 2.3; the page has `{"name", "id", "version"}`). [不確定] that the web
/// SDK sends this object as `client.application` unchanged: the JS that does it is not in the
/// files triage has. Only ids of letters, digits, `.`, `-`, `_` are taken.
pub fn parse_app_id(html: &str) -> Option<String> {
    let pos = html.find(r#""sdk":{"clientId""#)?;
    let v: Value = serde_json::Deserializer::from_str(&html[pos + r#""sdk":"#.len()..]).into_iter::<Value>().next()?.ok()?;
    let id = v.pointer("/application/id")?.as_str()?;
    (!id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c))).then(|| id.to_string())
}

impl Account {
    /// Read the public login page (client id) and the SDK configuration (endpoints). The login
    /// data file is read for each request (`access`): missing gives `PlayError::Auth`.
    pub fn connect(net: Arc<dyn Net>, path: &Path) -> Result<Account> {
        // DEF-DSN-WIN-ENTRY: before the public login page.
        if cfg!(windows) {
            return Err(DisneyError::UnsupportedOs.into());
        }
        let get = |url: &str, what: &str| -> Result<Vec<u8>> {
            let headers = vec![("User-Agent".into(), disney_auth::USER_AGENT.into()), ("Accept-Language".into(), "en-US".into())];
            let (status, body) = net.send(&Request { method: "GET", url: url.into(), headers, body: None }).with_context(|| format!("Disney+ {what}"))?;
            if status != 200 {
                bail!("Disney+ {what}: HTTP {status}");
            }
            Ok(body)
        };
        let page = String::from_utf8_lossy(&get(LOGIN_PAGE, "login page")?).into_owned();
        let web = disney_auth::parse_web_client(&page)?;
        let cfg: Value = serde_json::from_slice(&get(&disney_auth::config_url(&web.client_id), "SDK config")?).map_err(|_| anyhow!("Disney+ SDK config is not JSON"))?;
        let mut a = Self::from_parts(net, web, disney_auth::parse_endpoints(&cfg)?, PlayEndpoints::from_config(&cfg)?, path, unix_now);
        if let Some(id) = parse_app_id(&page) {
            a.app_id = id;
        }
        Ok(a)
    }

    pub fn from_parts(net: Arc<dyn Net>, web: WebClient, auth: Endpoints, play: PlayEndpoints, path: &Path, now: fn() -> u64) -> Account {
        Account { net, web, auth, play, path: path.to_path_buf(), now, token_lock: Mutex::new(()), app_id: UNKNOWN_DEVICE.into(), subscription: std::sync::OnceLock::new(), browse: std::sync::OnceLock::new() }
    }

    /// Tell the account the profile the browse window chose (once; a later call is ignored).
    pub fn set_browse_profile(&self, b: Arc<BrowseProfile>) {
        let _ = self.browse.set(b);
    }

    /// Run `f` on a `disney_auth::Session` of the login data file.
    fn with_session<T>(&self, f: impl FnOnce(&mut Session) -> Result<T>) -> Result<T> {
        let _g = self.token_lock.lock().unwrap_or_else(|e| e.into_inner());
        let http = AuthHttp(self.net.clone());
        let api = Api::from_parts(&http, self.web.clone(), self.auth.clone(), self.now);
        let r = Session::open(api, &self.path).and_then(|mut s| f(&mut s));
        r.map_err(auth_error)
    }

    /// A valid access token (refreshed when it expires soon).
    fn access(&self) -> Result<Secret> {
        self.with_session(|s| s.access_token())
    }

    /// Send to `url` of endpoint `ep` with the access token and the web client headers
    /// (`disney_auth::request_headers`, `X-Request-Yp-Id` of the home page); a 200 answer's
    /// body, else the error for the user. `OMNIPLAY_DISNEY_DEBUG=1`: one diagnostic line
    /// (`disney_auth::debug_error_line`).
    fn call(&self, op: &str, method: &'static str, ep: &Endpoint, url: String, accept: &str, body: Option<(&str, Vec<u8>)>) -> Result<Vec<u8>> {
        let token = self.access()?;
        let (status, answer) = self.send_with(&token, op, method, ep, url, accept, body).map_err(|e| {
            eprintln!("[disney] {op}: {e:#}");
            anyhow::Error::from(PlayError::Unavailable)
        })?;
        if status != 200 {
            return Err(answer_error(op, status, &answer));
        }
        Ok(answer)
    }

    /// The request of `call` with `token`: the status and body of any answer; `Err` is a
    /// network error only (not logged here).
    #[allow(clippy::too_many_arguments)]
    fn send_with(&self, token: &Secret, op: &str, method: &'static str, ep: &Endpoint, url: String, accept: &str, body: Option<(&str, Vec<u8>)>) -> Result<(u16, Vec<u8>)> {
        let content_type = body.as_ref().map(|(c, _)| *c);
        let headers = disney_auth::request_headers(Some(&self.web), token.expose(), accept, content_type, disney_auth::YP_SERVICE_ID_HOME, &ep.headers);
        let req = Request { method, url, headers, body: body.map(|(_, b)| b) };
        let (status, answer) = self.net.send(&req)?;
        if std::env::var(disney_auth::DEBUG_ENV).is_ok_and(|v| v == "1") {
            let v: Option<Value> = serde_json::from_slice(&answer).ok();
            eprintln!("{}", disney_auth::debug_error_line(op, status, v.as_ref()));
        }
        Ok((status, answer))
    }

    /// True when the account has the no-ads entitlement (REQ-DSN-015). Entitlements not found
    /// in the answer count as "no" (the player does not play a plan it cannot check).
    pub fn ad_free(&self) -> Result<bool> {
        Ok(self.me()?.ad_free)
    }

    /// The account query of `ad_free`, with the progress `subject` ids of the same answer.
    pub fn me(&self) -> Result<Me> {
        let v = self.with_session(|s| s.query("EntitledGraphMeQuery", Q_ENTITLEMENTS, json!({})))?;
        let id = |p: &str| v.pointer(p).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
        let mut me = Me { ad_free: false, session_id: id("/data/me/activeSession/sessionId"), profile_id: id("/data/me/account/activeProfile/id"), playback_language: id("/data/me/account/activeProfile/attributes/languagePreferences/playbackLanguage") };
        let Some(list) = ENTITLEMENT_PATHS.iter().find_map(|p| v.pointer(p).and_then(Value::as_array)) else {
            eprintln!("[disney] entitlements not found in the account answer");
            return Ok(me);
        };
        let names: Vec<&str> = list.iter().filter_map(|e| e.as_str().or_else(|| e.get("name").and_then(Value::as_str))).collect();
        eprintln!("[disney] entitlements: {} (no-ads: {})", names.len(), names.contains(&NO_ADS_ENTITLEMENT));
        me.ad_free = names.contains(&NO_ADS_ENTITLEMENT);
        Ok(me)
    }

    /// The `deeplinkId` of `t`. A page: `getPage` (the parameters of
    /// `disney_catalog::entity_page_query`), then the first `playback` action's `deeplinkId`,
    /// else the first `playbackDeeplink` action's `refId` (triage 7.4). No playback action is
    /// `PlayError::NoPlayback`. With the page's `personalization.pid` when it has one.
    pub fn deeplink_id(&self, t: &TitleRef) -> Result<(String, Option<String>)> {
        let page_id = match t {
            TitleRef::Deeplink(id) => return Ok((id.clone(), None)),
            TitleRef::Page(id) => id,
        };
        if !url_safe(page_id) {
            bail!("Disney+ page id has a character that is not allowed");
        }
        let base = self.play.page.href.replace("{version}", EXPLORE_VERSION).replace("{pageId}", page_id);
        if base.contains('{') {
            bail!("Disney+ getPage endpoint has an unknown parameter");
        }
        let mut url = base;
        for (k, v) in crate::disney_catalog::entity_page_query() {
            url.push(if url.contains('?') { '&' } else { '?' });
            url.push_str(&format!("{k}={v}"));
        }
        let body = self.call("getPage", "GET", &self.play.page, url, "application/json", None)?;
        let v: Value = serde_json::from_slice(&body).map_err(|_| anyhow!("Disney+ getPage: answer is not JSON"))?;
        let actions = v.pointer("/data/page/actions").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        let find = |kind: &str, key: &str| {
            actions.iter().filter(|a| a.get("type").and_then(Value::as_str) == Some(kind)).find_map(|a| a.get(key).and_then(Value::as_str)).filter(|s| !s.is_empty())
        };
        let Some(id) = find("playback", "deeplinkId").or_else(|| find("playbackDeeplink", "refId")) else {
            eprintln!("{}", no_playback_line(v.pointer("/data/page").unwrap_or(&Value::Null)));
            return Err(PlayError::NoPlayback.into());
        };
        Ok((id.to_string(), str_at(&v, "/data/page/personalization/pid")))
    }

    /// `getDeeplink` (`refId=<deeplinkId>`, `refIdType=deeplinkId`, `action=playback`): the
    /// `resourceId` of the playback action, with the progress ids of the same answer. No
    /// `infoBlock`: one log line `progress field actionInfoBlock missing` (no value in it).
    pub fn playback_target(&self, t: &TitleRef) -> Result<PlaybackTarget> {
        let (deeplink_id, page_pid) = self.deeplink_id(t)?;
        if !url_safe(&deeplink_id) {
            bail!("Disney+ deeplink id has a character that is not allowed");
        }
        let base = self.play.deeplink.href.replace("{version}", EXPLORE_VERSION);
        if base.contains('{') {
            bail!("Disney+ getDeeplink endpoint has an unknown parameter");
        }
        let sep = if base.contains('?') { '&' } else { '?' };
        let url = format!("{base}{sep}refId={deeplink_id}&refIdType={REF_DEEPLINK}&action=playback");
        let body = self.call("getDeeplink", "GET", &self.play.deeplink, url, "application/json", None)?;
        let v: Value = serde_json::from_slice(&body).map_err(|_| anyhow!("Disney+ getDeeplink: answer is not JSON"))?;
        let action = v
            .pointer("/data/deeplink/actions")
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find(|x| x.get("type").and_then(Value::as_str) == Some("playback")));
        let resource_id = action.and_then(|x| str_at(x, "/resourceId")).ok_or_else(|| anyhow!("Disney+ getDeeplink: no playback action"))?;
        let action = action.cloned().unwrap_or_default();
        let action_info = action.get("options").and_then(Value::as_array).and_then(|o| o.iter().find_map(|x| str_at(x, "/infoBlock")));
        if action_info.is_none() {
            eprintln!("[disney] progress field actionInfoBlock missing");
        }
        let entity = str_at(&action, "/deeplinkId").unwrap_or(deeplink_id);
        Ok(PlaybackTarget {
            resource_id,
            entity_id: entity.strip_prefix("entity-").unwrap_or(&entity).to_string(),
            action_info,
            media_title: str_at(&action, "/internalTitle"),
            pid: str_at(&action, "/personalization/pid").or_else(|| str_at(&v, "/data/deeplink/personalization/pid")).or(page_pid),
        })
    }

    /// The `mediaPayload` request body: the shape of the web client's playback session on
    /// Chrome (triage DEF-DSN-MEDIA 3.3, 4). `resourceId` as it is; `assetInsertionStrategies`
    /// SGAI for both kinds (4.1); H.264 and AAC only, a part of what Chrome asks for (4.2,
    /// lead decision 56); 1280x720 (4.3); `ONLINE`, FMP4 segments, `ctr` (4.4). Chrome sends no
    /// `videoRanges`, `audioTypes` or `supportsMultiCodecMaster`: no HDR, no Atmos, no HEVC.
    /// No `frameRates`, `adTracking` or `targeting` (4.6, 4.7).
    pub fn media_request(resource_id: &str, session_id: &str) -> Value {
        json!({
            "playbackId": resource_id,
            "playback": {
                "attributes": {
                    "resolution": {"max": [format!("{}x{}", MAX_RESOLUTION.0, MAX_RESOLUTION.1)]},
                    "protocol": "HTTPS",
                    "assetInsertionStrategies": {"point": "SGAI", "range": "SGAI"},
                    "playbackInitiationContext": "ONLINE",
                    "videoSegmentTypes": ["FMP4"],
                    "encryption": ["ctr"],
                    "codecs": {"video": ["h.264"], "audio": [{"name": "aac", "muxed": false}]},
                    "supportsPlaylistFiltering": true,
                    "iframe": false,
                },
                "tracking": {"playbackSessionId": session_id},
            },
        })
    }

    /// POST `mediaPayload`: the master playlist URL (`stream.sources[0].complete.url`) and the
    /// progress values of `tracking.qoe` (no `playbackInfoBlock`: one log line
    /// `progress field playbackInfoBlock missing`). The request has `X-Disney-PlaybackId` =
    /// `resource_id`, as the web client (triage 3.2).
    pub fn master_url(&self, resource_id: &str, session_id: &str) -> Result<(String, MediaQoe)> {
        let mut ep = self.play.media.clone();
        let url = ep.href.replace("{scenario}", SCENARIO);
        ep.headers.push(("X-Disney-PlaybackId".into(), resource_id.into()));
        let body = Self::media_request(resource_id, session_id).to_string().into_bytes();
        let answer = self.call("mediaPayload", "POST", &ep, url, "application/vnd.media-service+json", Some(("application/json", body)))?;
        let v: Value = serde_json::from_slice(&answer).map_err(|_| anyhow!("Disney+ mediaPayload: answer is not JSON"))?;
        let url = v
            .pointer("/stream/sources/0/complete/url")
            .and_then(Value::as_str)
            .filter(|u| u.starts_with("https://"))
            .map(str::to_string)
            .ok_or_else(|| anyhow!("Disney+ mediaPayload: no playlist URL"))?;
        let qoe = MediaQoe {
            playback_info: str_at(&v, "/tracking/qoe/playbackInfoBlock"),
            pbo_version: v.pointer("/tracking/qoe/pboVersion").and_then(|p| p.as_u64().or_else(|| p.as_str().and_then(|s| s.parse().ok()))),
        };
        if qoe.playback_info.is_none() {
            eprintln!("[disney] progress field playbackInfoBlock missing");
        }
        Ok((url, qoe))
    }

    /// The master playlist URL of `t`: ad plan check, then (a page) `getPage`, then
    /// `getDeeplink`, then `mediaPayload`.
    /// An ad plan is `PlayError::AdPlan` before any playback request.
    pub fn playback_url(&self, t: &TitleRef, session_id: &str) -> Result<String> {
        Ok(self.playback(t, session_id)?.master)
    }

    /// `playback_url`, with the account answer (`me`) and the ids for the progress reports.
    pub fn playback(&self, t: &TitleRef, session_id: &str) -> Result<Playback> {
        let me = self.me()?;
        if !me.ad_free {
            return Err(PlayError::AdPlan.into());
        }
        // The login data was replaced by another profile: no `getPage` (DEF-DSN-NOPLAYBACK).
        if let Some(line) = self.browse.get().and_then(|b| b.mismatch(me.profile_id.as_deref())) {
            eprintln!("{line}");
            return Err(PlayError::ProfileChanged.into());
        }
        let target = self.playback_target(t)?;
        eprintln!("{}", kind_line(false));
        let (master, qoe) = self.master_url(&target.resource_id, session_id)?;
        Ok(Playback { master, me, target, qoe })
    }

    /// The master playlist URL of a trailer (UX-TRAILER-DSN, REQ-UX-086 (3), lead decision 146):
    /// ad plan check, then `mediaPayload` with the trailer action's `resourceId` as `playbackId`
    /// and the scenario of a title (`SCENARIO`). No `getPage` and no `getDeeplink`: the details
    /// page already has the `resourceId`. Log `[disney] playback kind=trailer` (no id).
    pub fn trailer_url(&self, resource_id: &str, session_id: &str) -> Result<String> {
        if !self.me()?.ad_free {
            return Err(PlayError::AdPlan.into());
        }
        eprintln!("{}", kind_line(true));
        Ok(self.master_url(resource_id, session_id)?.0)
    }

    /// The progress `subscriptionId` (triage 6.6 step 4): the id of the first subscription with
    /// `isEntitled` true, from `Q_SUBSCRIPTIONS`. Asked once per program; a failure or no such
    /// subscription is None for the program, with one log line
    /// `progress field subscriptionId missing` (no id, no answer in it).
    pub fn subscription_id(&self) -> Option<String> {
        self.subscription
            .get_or_init(|| {
                let id = self.with_session(|s| s.query("SubscriptionQuery", Q_SUBSCRIPTIONS, json!({}))).ok().and_then(|v| {
                    v.pointer("/data/me/identity/subscriber/subscriptions")
                        .and_then(Value::as_array)?
                        .iter()
                        .filter(|r| r.get("isEntitled").and_then(Value::as_bool) == Some(true))
                        .find_map(|r| str_at(r, "/id"))
                });
                if id.is_none() {
                    eprintln!("[disney] progress field subscriptionId missing");
                }
                id
            })
            .clone()
    }

    /// The log line of the stored position of the title with `pid` (triage 6.6 step 8): POST
    /// `{"pids": [pid]}` to `getUserState`, then `progressPercentage` and `secondsRemaining` of
    /// `data.entityStates[pid].progress`. One request, only numbers in the line:
    /// `[disney] progress userstate: progressPercentage=<n> secondsRemaining=<n>`, or
    /// `no state`, or `not read (<reason>)`. No pid: `not read (no pid)` with no request.
    pub fn user_state_line(&self, pid: Option<&str>) -> String {
        let head = "[disney] progress userstate:";
        let Some(pid) = pid else { return format!("{head} not read (no pid)") };
        let Some(ep) = &self.play.user_state else { return format!("{head} not read (no getUserState endpoint in the SDK config)") };
        let url = ep.href.replace("{version}", EXPLORE_VERSION);
        if url.contains('{') {
            return format!("{head} not read (getUserState endpoint has an unknown parameter)");
        }
        let Ok(token) = self.access() else { return format!("{head} not read (login data not usable)") };
        let body = json!({"pids": [pid]}).to_string().into_bytes();
        let (status, answer) = match self.send_with(&token, "getUserState", "POST", ep, url, "application/json", Some(("application/json", body))) {
            Ok(r) => r,
            Err(_) => return format!("{head} not read (network error)"),
        };
        if status != 200 {
            return format!("{head} not read (HTTP {status}, error code {})", short_code(&answer));
        }
        let Ok(v) = serde_json::from_slice::<Value>(&answer) else { return format!("{head} not read (answer is not JSON)") };
        let state = match v.pointer("/data/entityStates") {
            Some(Value::Object(m)) => m.get(pid),
            Some(Value::Array(a)) => a.iter().find(|s| s.get("pid").and_then(Value::as_str) == Some(pid)),
            _ => None,
        };
        let Some(progress) = state.and_then(|s| s.get("progress")).filter(|p| p.is_object()) else { return format!("{head} no state") };
        let num = |k: &str| progress.get(k).filter(|n| n.is_number()).map_or("-".to_string(), Value::to_string);
        format!("{head} progressPercentage={} secondsRemaining={}", num("progressPercentage"), num("secondsRemaining"))
    }

    /// The `client` block of the progress batches (triage DEF-DSN-PROGRESS-400 2.3): the web
    /// client on Linux Chrome as `disney_auth` (lead decision 56). `sdk` from the `disney_auth`
    /// constants and the client id; `device` the SDK's `n/a` for each browser value the player
    /// does not know, `platformId` the device family; `application` the login page's id and
    /// version.
    pub fn progress_client(&self) -> Value {
        let d = UNKNOWN_DEVICE;
        json!({
            "application": {"id": self.app_id, "version": self.web.app_version},
            "device": {
                "os": d, "model": d, "brand": d, "modelFamily": d, "platformId": disney_auth::DEVICE_FAMILY,
                "manufacturer": d, "operatingSystem": d, "operatingSystemVersion": d,
            },
            "sdk": {
                "version": disney_auth::SDK_VERSION,
                "platform": disney_auth::PLATFORM,
                "clientId": self.web.client_id,
                "deviceFamily": disney_auth::DEVICE_FAMILY,
            },
        })
    }

    /// The context of the progress events of one playback: `session_id` (the `mediaPayload`
    /// playback session id), the `subject` ids of `p.me`, the master playlist URL and the ids of
    /// `p.target` and `p.qoe`. No service session id: one log line `subject without sessionId`
    /// (no id in it). The `subscriptionId` is not asked here (`Progress::for_account`).
    pub fn progress_context(&self, session_id: &str, p: &Playback) -> ProgressContext {
        let me = &p.me;
        if me.session_id.is_none() {
            eprintln!("[disney] progress: subject without sessionId");
        }
        if me.profile_id.is_none() {
            eprintln!("[disney] progress: subject without profileId");
        }
        let mut c = ProgressContext::new(session_id);
        c.subject = subject(me.session_id.as_deref(), me.profile_id.as_deref());
        c.client = self.progress_client();
        c.stream_url = p.master.clone();
        c.entity_id = Some(p.target.entity_id.clone()).filter(|s| !s.is_empty());
        c.action_info = p.target.action_info.clone();
        c.playback_info = p.qoe.playback_info.clone();
        c.pbo_version = p.qoe.pbo_version;
        c.media_title = p.target.media_title.clone();
        c
    }

    /// POST one CDM message to the license server; the raw answer.
    pub fn license(&self, msg: &[u8]) -> Result<Vec<u8>> {
        self.call("license", "POST", &self.play.license, self.play.license.href.clone(), "application/octet-stream", Some(("application/octet-stream", msg.to_vec())))
    }

    /// POST one progress event to the `send` URL (`progress_url`). Any failure is a
    /// `ProgressFailure`, not a playback error: it does not go through `answer_error` and the
    /// playback goes on (lead decision 93). No progress endpoint in the configuration: not sent.
    /// 202 (some events refused) is `ProgressFailure::Rejected` with the `status` of each
    /// refused event (`rejected_statuses`).
    pub fn send_event(&self, body: &Value) -> Result<()> {
        let Some(ep) = &self.play.progress else { return Err(ProgressFailure::NotSent("no progress endpoint in the SDK config").into()) };
        let token = self.access().map_err(|e| {
            ProgressFailure::NotSent(match e.downcast_ref::<PlayError>() {
                Some(PlayError::Auth) => "login expired",
                Some(PlayError::Unavailable) => "token refresh failed",
                _ => "login data not usable",
            })
        })?;
        let url = progress_url(&ep.href);
        let (status, answer) = self
            .send_with(&token, "progress", "POST", ep, url, "application/json", Some(("application/json", body.to_string().into_bytes())))
            .map_err(|e| ProgressFailure::Net(crate::seek_index::redact_queries(&format!("{e:#}"))))?;
        match status {
            200 => Ok(()),
            202 => Err(ProgressFailure::Rejected(rejected_statuses(&answer)).into()),
            _ => Err(ProgressFailure::Http { status, code: short_code(&answer) }.into()),
        }
    }
}

/// The `status` of each event a 202 answer refused (`failAcks`, triage 6.2; or a top-level
/// array): only the characters of a status name, at most 40 each, at most 10. No `eventId`.
pub fn rejected_statuses(answer: &[u8]) -> Vec<String> {
    let v: Option<Value> = serde_json::from_slice(answer).ok();
    let list = v.as_ref().and_then(|v| v.get("failAcks").or(Some(v))).and_then(Value::as_array);
    list.map(|l| {
        l.iter()
            .take(10)
            .map(|e| {
                let s = match e.get("status") {
                    Some(Value::String(s)) => s.clone(),
                    Some(n @ Value::Number(_)) => n.to_string(),
                    _ => String::new(),
                };
                let s: String = s.chars().filter(|c| c.is_ascii_alphanumeric() || "._:-".contains(*c)).take(40).collect();
                if s.is_empty() { "-".into() } else { s }
            })
            .collect()
    })
    .unwrap_or_default()
}

/// The sender of the progress batches of `account`.
pub fn progress_sender(account: &Arc<Account>) -> EventSender {
    let acc = account.clone();
    Arc::new(move |b: &Value| acc.send_event(b))
}

/// Login data errors as playback errors: login expired is `PlayError::Auth`, a refresh the
/// service did not answer and a 429 or 5xx answer are `PlayError::Unavailable`.
fn auth_error(e: anyhow::Error) -> anyhow::Error {
    if disney_auth::is_login_expired(&e) {
        return PlayError::Auth.into();
    }
    match e.downcast_ref::<DisneyError>() {
        Some(DisneyError::Unavailable) => PlayError::Unavailable.into(),
        Some(DisneyError::Http { status: 401, .. }) => PlayError::Auth.into(),
        Some(DisneyError::Http { status: 429 | 500..=599, .. }) => PlayError::Unavailable.into(),
        _ => e,
    }
}

// ---------------------------------------------------------------- progress (REQ-DSN-016)

/// The progress `subject` (triage DEF-DSN-PROGRESS-400 2.4): `sessionId=<id>,profileId=<id>`;
/// a part whose id is not known is left out.
pub fn subject(session_id: Option<&str>, profile_id: Option<&str>) -> String {
    let parts: Vec<String> = [("sessionId", session_id), ("profileId", profile_id)].iter().filter_map(|(k, v)| v.map(|v| format!("{k}={v}"))).collect();
    parts.join(",")
}

/// `ms` (Unix milliseconds) as ISO 8601 UTC with milliseconds, as `Date.toISOString()`.
pub fn iso_time(ms: u64) -> String {
    let (secs, milli) = (ms / 1000, ms % 1000);
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    // Days to civil date (H. Hinnant, `civil_from_days`).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{milli:03}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

fn unix_now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// What the progress envelopes of one playback carry besides the position and the time.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgressContext {
    /// The playback session id of the `mediaPayload` request (`data.playbackSessionId`).
    pub playback_session_id: String,
    /// `subject` of every envelope (`subject`).
    pub subject: String,
    /// `client` of every batch (`Account::progress_client`).
    pub client: Value,
    /// `data.streamUrl`: the master playlist URL. Sent to the service only, never logged.
    pub stream_url: String,
    /// Unix milliseconds of the start (`requestedStartTime`, `videoStartTimestamp`).
    pub started_ms: u64,
    /// Ids of one playback in every `data` (new UUIDs, as the SG set).
    pub activity_session_id: String,
    pub page_view_id: String,
    pub interaction_id: String,
    pub cp_session_id: String,
    /// The ids of the playback the service needs to store the position (triage 6.4): each one
    /// is in `data` only when known and not empty.
    pub entity_id: Option<String>,
    pub action_info: Option<String>,
    pub playback_info: Option<String>,
    pub subscription_id: Option<String>,
    /// `data.pboVersion` (else 0) and `data.mediaTitle` (else `unknown`).
    pub pbo_version: Option<u64>,
    pub media_title: Option<String>,
}

impl ProgressContext {
    /// A context with no `subject` ids, an empty `client` and no stream URL.
    pub fn new(playback_session_id: &str) -> ProgressContext {
        ProgressContext {
            playback_session_id: playback_session_id.to_string(),
            subject: String::new(),
            client: json!({}),
            stream_url: String::new(),
            started_ms: unix_now_ms(),
            activity_session_id: new_uuid(),
            page_view_id: new_uuid(),
            interaction_id: new_uuid(),
            cp_session_id: new_uuid(),
            entity_id: None,
            action_info: None,
            playback_info: None,
            subscription_id: None,
            pbo_version: None,
            media_title: None,
        }
    }

    /// The log line of the progress ids (triage 6.6 step 8): `yes` or `no` for each, no value.
    pub fn fields_line(&self) -> String {
        let yn = |b: bool| if b { "yes" } else { "no" };
        let has = |v: &Option<String>| yn(v.as_deref().is_some_and(|s| !s.is_empty()));
        let part = |k: &str| yn(self.subject.split(',').any(|p| p.strip_prefix(k).and_then(|r| r.strip_prefix('=')).is_some_and(|v| !v.is_empty())));
        format!(
            "[disney] progress fields: entityId={} actionInfoBlock={} playbackInfoBlock={} subscriptionId={} subject sessionId={} profileId={}",
            has(&self.entity_id),
            has(&self.action_info),
            has(&self.playback_info),
            has(&self.subscription_id),
            part("sessionId"),
            part("profileId"),
        )
    }
}

/// The `data` fields of every envelope: the field names of the SG set (triage 2.6; SG: without
/// the whole set the service answers 200 and stores no position). Values: the player's own
/// (`playbackSessionId`, `streamUrl`, SGAI of `media_request`, the no-ads plan that `ad_free`
/// requires, `MAX_RESOLUTION`), the service's own (the ids of triage 6.4, `pboVersion`,
/// `mediaTitle`, as they came) or neutral (`0`, `false`, `unknown`, empty). No value of SG's
/// Android TV capture (lead decision 56).
fn base_data(c: &ProgressContext, now_ms: u64) -> serde_json::Map<String, Value> {
    let u = "unknown";
    let since = now_ms.saturating_sub(c.started_ms);
    let v = json!({
        "adInsertionType": "sgai",
        "adSessionId": "00000000-0000-0000-0000-000000000000",
        "audioBitrate": 0,
        "bufferSegmentDuration": 0,
        "cdnName": u,
        "clientGroupIds": u,
        "containsSmashed": false,
        "hasAds": false,
        "hasDisclaimers": false,
        "hasNetworkBumpers": false,
        "hasPromos": false,
        "hasSlugs": false,
        "hasTuneInCards": false,
        "maxAllowedVideoBitrate": 0,
        "maxAttainedBitrate": 0,
        "maxConcurrents": 0,
        "maxContentAudioType": u,
        "maxContentResolution": u,
        "maxDeviceAudioType": u,
        "maxDeviceResolution": format!("{}x{}", MAX_RESOLUTION.0, MAX_RESOLUTION.1),
        "maxTierAudioType": u,
        "maxTierResolution": u,
        "mediaBytesDownloaded": 0,
        "mediaDownloadTotalCount": 0,
        "mediaDownloadTotalTime": 0,
        "mediaFetchSucceeded": true,
        "playlistAudioChannels": 0,
        "playlistAudioCodec": u,
        "playlistAudioLanguage": u,
        "playlistAudioName": u,
        "playlistAudioTrackType": u,
        "videoAverageBitrate": 0,
        "videoBitrate": 0,
        "videoPlayerName": u,
        "videoPlayerVersion": u,
        "partner": "disney",
        "productType": "VOD",
        "streamType": "VOD",
        "pboVersion": c.pbo_version.unwrap_or(0),
        "playbackSessionId": c.playback_session_id,
        "activitySessionId": c.activity_session_id,
        "pageViewId": c.page_view_id,
        "interactionId": c.interaction_id,
        "cpSessionId": c.cp_session_id,
        "cpVideoIndex": 0,
        "mediaTitle": c.media_title.as_deref().unwrap_or(u),
        "streamUrl": c.stream_url,
        "contentKeys": {},
        "contentDurationMs": 0,
        "experimentKeys": [],
        "experiments": [],
        "localMedia": false,
        "preloaded": false,
        "networkType": u,
        "serverGroupIds": u,
        "subscriptionType": "NO_ADS_REQUIRED",
        "monotonicTimestamp": since,
    });
    let Value::Object(mut m) = v else { unreachable!() };
    for (k, val) in [("entityId", &c.entity_id), ("actionInfoBlock", &c.action_info), ("playbackInfoBlock", &c.playback_info), ("subscriptionId", &c.subscription_id)] {
        if let Some(val) = val.as_deref().filter(|s| !s.is_empty()) {
            m.insert(k.into(), val.into());
        }
    }
    m
}

/// One envelope (triage 2.2): `base_data` with `extra`.
fn envelope(c: &ProgressContext, kind_type: &str, extra: Value, now_ms: u64) -> Value {
    let mut data = base_data(c, now_ms);
    if let Value::Object(x) = extra {
        data.extend(x);
    }
    json!({
        "id": new_uuid(),
        "time": iso_time(now_ms),
        "type": kind_type,
        "source": format!("urn:dss:source:sdk:{}", disney_auth::PLATFORM.replace('/', ":")),
        "data": data,
        "datacontenttype": DATA_CONTENT_TYPE,
        "subject": c.subject,
    })
}

/// The progress batch of event `kind` (`EV_*`) at `position_ms`, time `now_ms` (triage
/// DEF-DSN-PROGRESS-400 2.1, 2.5): `{"events": [envelopes], "client": c.client}`.
pub fn event_body(kind: &str, c: &ProgressContext, position_ms: u64, now_ms: u64) -> Value {
    let startup = |activity: &str| {
        envelope(c, T_STARTUP, json!({"startupActivity": activity, "requestedStartTime": c.started_ms, "playbackIntent": "userAction"}), now_ms)
    };
    let event = |activity: &str| {
        envelope(
            c,
            T_EVENT,
            json!({"playbackActivity": activity, "playheadPosition": position_ms, "cause": "user", "periodType": "deprecated", "presentationType": "unknown", "playbackIntent": "userAction"}),
            now_ms,
        )
    };
    let heartbeat = |duration_ms: u64| {
        envelope(
            c,
            T_HEARTBEAT,
            json!({
                "playheadPosition": position_ms,
                "playbackDuration": duration_ms,
                "playbackState": "playing",
                "sampleType": "periodic",
                "subtitleVisibility": false,
                "periodType": "deprecated",
                "presentationType": "unknown",
                "totalVst": now_ms.saturating_sub(c.started_ms),
                "videoStartTimestamp": c.started_ms,
            }),
            now_ms,
        )
    };
    let events = match kind {
        EV_START => STARTUP_ACTIVITIES.iter().map(|a| startup(a)).chain([event("started"), heartbeat(0)]).collect(),
        EV_PAUSE => vec![event("paused")],
        EV_RESUME => vec![event("resumed")],
        EV_END => vec![event("ended")],
        _ => vec![heartbeat(HEARTBEAT.as_millis() as u64)],
    };
    json!({"events": events, "client": c.client})
}

/// Sends one progress batch.
pub type EventSender = Arc<dyn Fn(&Value) -> Result<()> + Send + Sync>;

/// The log lines of the progress results of one playback. Repeats of one failure (same event
/// kind, same cause) are thinned out: the first `PROGRESS_LOG_FIRST` are all logged, then one
/// line every `PROGRESS_LOG_EVERY`, with the count. A sent event starts the counts again
/// (lead decision 93).
#[derive(Default)]
struct ProgressLog {
    fails: std::collections::HashMap<(String, String), u32>,
}

impl ProgressLog {
    fn lines(&mut self, kind: &str, result: &Result<()>) -> Vec<String> {
        let e = match result {
            Ok(()) => {
                self.fails.clear();
                return vec![format!("[disney] progress {kind} sent")];
            }
            Err(e) => e,
        };
        let failure = e.downcast_ref::<ProgressFailure>();
        let cause = match failure {
            Some(f) => f.to_string(),
            None => crate::seek_index::redact_queries(&format!("{e:#}")),
        };
        let n = self.fails.entry((kind.to_string(), cause.clone())).or_insert(0);
        *n = n.saturating_add(1);
        let n = *n;
        if n > PROGRESS_LOG_FIRST && !n.is_multiple_of(PROGRESS_LOG_EVERY) {
            return Vec::new();
        }
        let mut out = Vec::new();
        match failure {
            Some(ProgressFailure::Http { status, code }) => out.push(format!("[disney] progress: HTTP {status}, error code {code}")),
            Some(ProgressFailure::Rejected(st)) => out.push(format!("[disney] progress: HTTP 202, rejected {}: {}", st.len(), if st.is_empty() { "-".into() } else { st.join(", ") })),
            _ => {}
        }
        let count = if n > PROGRESS_LOG_FIRST { format!(" ({n} failures since the last sent event)") } else { String::new() };
        out.push(format!("[disney] progress {kind} not sent ({cause}); playback continues{count}"));
        out
    }
}

#[derive(Default)]
struct ProgressState {
    started: bool,
    paused: bool,
    finished: bool,
    position_ms: u64,
    last_sent: Option<Instant>,
}

/// One queued event: kind (`EV_*`), position and time in milliseconds.
type Queued = (&'static str, u64, u64);

/// The account side of the progress of one playback besides the sending
/// (`Progress::for_account`), both on the `disney-progress` thread: `subscription` before the
/// first batch (then the `progress fields` line), `user_state` (the `progress userstate` line)
/// after the end event.
pub struct ProgressAccount {
    pub subscription: Box<dyn FnOnce() -> Option<String> + Send>,
    pub user_state: Box<dyn FnOnce() -> String + Send>,
}

/// Progress reports of one playback: one playback session id for all events. `observe` gets
/// the player state on the UI thread and never waits: the event kind, position and time go
/// through a channel to the `disney-progress` thread, which makes the batches and sends them.
/// `end` (license release) queues the end event and does not wait; `wait_sent` waits for the
/// events after the playback screen has closed (TD-DSN-PLAY-NITS, PR #155 review nit 1).
pub struct Progress {
    session_id: String,
    state: Mutex<ProgressState>,
    tx: Mutex<Option<mpsc::Sender<Queued>>>,
    done: Mutex<Option<mpsc::Receiver<()>>>,
}

impl Progress {
    /// Reports with a bare context (`ProgressContext::new`: no `subject` ids, no `client`), for
    /// the fake opener and the tests. `_content_id` is not sent: the service knows the title by
    /// the playback session id.
    pub fn new(send: EventSender, session_id: String, _content_id: String) -> Arc<Progress> {
        Self::with_context(send, ProgressContext::new(&session_id))
    }

    pub fn with_context(send: EventSender, ctx: ProgressContext) -> Arc<Progress> {
        Self::spawn(send, ctx, None)
    }

    /// The reports of a Disney+ playback on `account` (`open_with`): `ctx` gets the
    /// `subscriptionId` before the first batch (`Account::subscription_id`), and after the end
    /// event one `getUserState` read of the title `pid` (`Account::user_state_line`).
    pub fn for_account(account: &Arc<Account>, ctx: ProgressContext, pid: Option<String>) -> Arc<Progress> {
        let (a, b) = (account.clone(), account.clone());
        let extra = ProgressAccount { subscription: Box::new(move || a.subscription_id()), user_state: Box::new(move || b.user_state_line(pid.as_deref())) };
        Self::spawn(progress_sender(account), ctx, Some(extra))
    }

    fn spawn(send: EventSender, ctx: ProgressContext, extra: Option<ProgressAccount>) -> Arc<Progress> {
        let session_id = ctx.playback_session_id.clone();
        let (tx, rx) = mpsc::channel::<Queued>();
        let (done_tx, done_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("disney-progress".into()).spawn(move || {
            let mut ctx = ctx;
            let (mut subscription, mut user_state) = match extra {
                Some(x) => (Some(x.subscription), Some(x.user_state)),
                None => (None, None),
            };
            let mut log = ProgressLog::default();
            for (kind, position_ms, now_ms) in rx {
                if let Some(f) = subscription.take() {
                    ctx.subscription_id = f();
                    eprintln!("{}", ctx.fields_line());
                }
                for line in log.lines(kind, &send(&event_body(kind, &ctx, position_ms, now_ms))) {
                    eprintln!("{line}");
                }
                if kind == EV_END
                    && let Some(f) = user_state.take()
                {
                    eprintln!("{}", f());
                }
            }
            let _ = done_tx.send(());
        });
        let tx = match spawned {
            Ok(_) => Some(tx),
            Err(e) => {
                eprintln!("[disney] progress thread not started ({e}); no progress reports");
                None
            }
        };
        Arc::new(Progress { session_id, state: Mutex::default(), tx: Mutex::new(tx), done: Mutex::new(Some(done_rx)) })
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    fn queue(&self, kind: &'static str, position_ms: u64) {
        if let Some(tx) = &*self.tx.lock().unwrap_or_else(|e| e.into_inner()) {
            let _ = tx.send((kind, position_ms, unix_now_ms()));
        }
    }

    /// Player state on one pass (`playreport::Link::observer`).
    pub fn observe(&self, s: Snapshot) {
        self.observe_at(s, Instant::now());
    }

    fn observe_at(&self, s: Snapshot, now: Instant) {
        let Some(pos) = s.position_s else { return };
        let ms = (pos.max(0.0) * 1000.0).round() as u64;
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.finished {
            return;
        }
        st.position_ms = ms;
        let kind = if !st.started {
            st.started = true;
            st.paused = s.paused;
            Some(EV_START)
        } else if s.paused != st.paused {
            st.paused = s.paused;
            Some(if s.paused { EV_PAUSE } else { EV_RESUME })
        } else if !s.paused && !s.ended && st.last_sent.is_none_or(|t| now.duration_since(t) >= HEARTBEAT) {
            Some(EV_HEARTBEAT)
        } else {
            None
        };
        if let Some(k) = kind {
            st.last_sent = Some(now);
            drop(st);
            self.queue(k, ms);
        }
    }

    /// Playback has ended: queue the end event (when a start was sent) and close the channel;
    /// no wait. `wait_sent` waits for the events to go out. Only the first call does anything.
    pub fn end(&self) {
        let (started, ms) = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if std::mem::replace(&mut st.finished, true) {
                return;
            }
            (st.started, st.position_ms)
        };
        if started {
            self.queue(EV_END, ms);
        }
        // Closing the channel ends the thread after the last event.
        self.tx.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(done) = self.done.lock().unwrap_or_else(|e| e.into_inner()).take() {
            ENDED.lock().unwrap_or_else(|e| e.into_inner()).push(done);
        }
    }
}

/// The progress threads of the ended playbacks (`Progress::end`) that `wait_sent` has not
/// waited for yet.
static ENDED: Mutex<Vec<mpsc::Receiver<()>>> = Mutex::new(Vec::new());

/// Wait at most `FINISH_WAIT` in all for the last events of every ended playback. Called after
/// the playback screen has closed: before the next playback starts and before the program ends
/// (`omniplay play`, `omniplay browse`), so the end event goes out before the next start event.
/// No ended playback: returns at once, with no log line.
pub fn wait_sent() {
    let ended = std::mem::take(&mut *ENDED.lock().unwrap_or_else(|e| e.into_inner()));
    if ended.is_empty() {
        return;
    }
    let t = Instant::now();
    let deadline = t + FINISH_WAIT;
    let mut late = false;
    for done in ended {
        late |= done.recv_timeout(deadline.saturating_duration_since(Instant::now())).is_err();
    }
    if late {
        eprintln!("[disney] progress: last events not sent within {} s", FINISH_WAIT.as_secs());
    }
    eprintln!("[disney] progress: waited {} ms for the last events", t.elapsed().as_millis());
}

// ---------------------------------------------------------------- license (research 4)

/// License of a Disney+ title for the engine. `release` ends the progress reports (the end
/// event is queued, not waited for: `wait_sent`) and logs `license released`: the service has
/// no release request (research 4.3), and the engine destroys the CDM (and its session) right
/// after `release`.
pub struct DisneyLicense {
    pub account: Arc<Account>,
    pub progress: Arc<Progress>,
}

impl LicenseProvider for DisneyLicense {
    fn license(&mut self, c: &mut Cdm, pssh: &[u8]) -> Result<()> {
        if let Some(e) = fake_license_error() {
            eprintln!("[disney] license: fake error (NFVIEW_FAKE_LICENSE_ERR), no request sent");
            return Err(e.into());
        }
        let account = self.account.clone();
        let x = crate::cdm::license_exchange(c, pssh, &mut |m| account.license(m)).map_err(license_error)?;
        eprintln!("[disney] license {} bytes (service certificate: {})", x.license, x.cert.map_or("no".into(), |n| format!("{n} bytes")));
        Ok(())
    }

    fn release(&mut self) -> bool {
        self.progress.end();
        eprintln!("license released");
        true
    }
}

/// The log line of a playback request (REQ-UX-086 (5)): `[disney] playback kind=trailer` or
/// `kind=main`. No id, no name.
pub fn kind_line(trailer: bool) -> &'static str {
    if trailer { "[disney] playback kind=trailer" } else { "[disney] playback kind=main" }
}

/// A `PlayError` as it is; any other license failure: the detail to stderr, a general message.
fn license_error(e: anyhow::Error) -> anyhow::Error {
    if let Some(p) = e.downcast_ref::<PlayError>() {
        return p.clone().into();
    }
    eprintln!("[disney] license failed: {}", crate::seek_index::redact_queries(&format!("{e:#}")));
    anyhow!("無法取得授權，已停止播放。請檢查網路後重新播放。")
}

// ---------------------------------------------------------------- opener

/// A Disney+ title ready for the engine.
pub struct Opened {
    pub source: crate::nfsource::Source,
    /// Subtitle tracks: (language, forced, media playlist URL).
    pub subs: Vec<(String, bool, String)>,
    pub progress: Arc<Progress>,
    /// Where the default audio language came from (`default_audio`, `profile`, `en` or
    /// `fallback`); None for a trailer. `browse::start_work` and the play command
    /// log it (`audio_default_line`).
    pub audio_source: Option<&'static str>,
}

/// Open `t` for playback: playback URL (`Account::playback_url`, one new playback session id),
/// playlists and track choice (`hls::open`, the web client's resolution limit), and the engine
/// source with `DisneyLicense`. Titles without an encryption signal are not played here: the
/// engine has no clear path for HLS yet.
pub fn open(account: &Arc<Account>, t: &TitleRef) -> Result<Opened> {
    open_with(account, t, |master| crate::hls::open(&crate::testcontent::agent(), master, MAX_RESOLUTION))
}

/// `open` with the playlists step given: master playlist URL to `hls::Title` (M3: the tests of
/// the `browse` opener give fixture playlists).
pub fn open_with(account: &Arc<Account>, t: &TitleRef, playlists: impl FnOnce(&str) -> Result<crate::hls::Title>) -> Result<Opened> {
    let session_id = new_uuid();
    let pb = account.playback(t, &session_id)?;
    let title = playlists(&pb.master)?;
    opened(account, t.id().to_string(), &title, pb.me.playback_language.as_deref(), || {
        let ctx = account.progress_context(&session_id, &pb);
        Progress::for_account(account, ctx, pb.target.pid.clone())
    })
}

/// Open the trailer whose `resourceId` is `resource_id` (UX-TRAILER-DSN, REQ-UX-086 (3), lead
/// decision 146): `Account::trailer_url`, the playlists, and the engine source as a title:
/// encrypted only (no encryption signal: an error, no other stream), `DisneyLicense` (the CDM
/// `DecryptAndDecodeFrame` path, one license, no release request). No progress reports: the
/// `Progress` has a sender that sends nothing, and it never starts (the trailer's
/// `playreport::Link` gives it no snapshot). The source name is `trailer` (no id in the log).
pub fn open_trailer_with(account: &Arc<Account>, resource_id: &str, playlists: impl FnOnce(&str) -> Result<crate::hls::Title>) -> Result<Opened> {
    let session_id = new_uuid();
    let master = account.trailer_url(resource_id, &session_id)?;
    let title = playlists(&master)?;
    opened(account, "trailer".into(), &title, None, || Progress::new(no_progress(), session_id.clone(), String::new()))
}

/// The progress sender of a trailer: nothing is sent (REQ-UX-072, REQ-DSN-016 not for a trailer).
pub fn no_progress() -> EventSender {
    Arc::new(|_| Err(anyhow!("no progress reports for a trailer")))
}

/// The engine source of `title` named `name`: encrypted only (an error otherwise, before
/// `progress` is made), the chosen audio and subtitle renditions, `DisneyLicense`.
fn opened(account: &Arc<Account>, name: String, title: &crate::hls::Title, profile_lang: Option<&str>, progress: impl FnOnce() -> Arc<Progress>) -> Result<Opened> {
    if title.protection == crate::hls::Protection::Clear || title.pssh.is_empty() {
        bail!("這部片沒有可用的加密資訊，目前不支援，已停止播放。");
    }
    let sel = &title.selection;
    let lang = |r: &crate::hls::Rendition| r.lang.clone().unwrap_or_else(|| r.name.clone());
    let mut audio = sel
        .audio
        .iter()
        .filter_map(|r| {
            let track = crate::nfsource::Track { url: r.uri.clone()?, sidx: None };
            Some(crate::nfsource::AudioSource { lang: lang(r), name: if r.name.is_empty() { lang(r) } else { r.name.clone() }, track })
        })
        .collect::<Vec<_>>();
    // A trailer keeps the order of its playlist (no profile language, no log line).
    let audio_source = (name != "trailer").then(|| default_audio(&mut audio, profile_lang).1);
    let subs = sel.subtitles.iter().filter_map(|r| Some((lang(r), r.forced, r.uri.clone()?))).collect();
    let progress = progress();
    let license = DisneyLicense { account: account.clone(), progress: progress.clone() };
    let source = crate::nfsource::Source {
        name,
        video: crate::nfsource::Track { url: sel.video.uri.clone(), sidx: None },
        video_alternates: Vec::new(),
        audio,
        pssh: title.pssh.clone(),
        license: Box::new(license),
    };
    Ok(Opened { source, subs, progress, audio_source })
}

/// A rendition name of an audio description track (never the default).
fn described(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("descri")
}

/// The default audio language (REQ-DSN-017, DSN-AUDIO-PREF, lead decision 178): the track of the
/// profile's playback language (case does not matter), else `en`, else the order of the playlist
/// stays (the first track). The chosen track goes first (the engine starts with `audio[0]`); the
/// others keep their order. An audio description track is not chosen. Returns the language and the
/// source: `profile`, `en` or `fallback`. Nothing is sent and nothing is kept (no profile change).
pub fn default_audio(audio: &mut Vec<crate::nfsource::AudioSource>, profile: Option<&str>) -> (String, &'static str) {
    let find = |audio: &[crate::nfsource::AudioSource], l: &str| audio.iter().position(|a| a.lang.eq_ignore_ascii_case(l) && !described(&a.name));
    let (i, source) = match profile.and_then(|l| find(audio, l)) {
        Some(i) => (i, "profile"),
        None => match find(audio, "en") {
            Some(i) => (i, "en"),
            None => (0, "fallback"),
        },
    };
    if i < audio.len() {
        let a = audio.remove(i);
        audio.insert(0, a);
    }
    (audio.first().map_or_else(|| "-".into(), |a| a.lang.clone()), source)
}

/// The log line of the default audio (no title, no profile name).
pub fn audio_line(lang: &str, source: &str) -> String {
    format!("[disney] audio default lang={lang} source={source}")
}

/// The `[disney] audio default` line (DSN-AUDIO-PREF): the carried language of the episode before
/// when it matched (`source=next`, REQ-PLAY-063), else the default of `default_audio` (`source`).
/// `audio`: the tracks after the carry, the first one is what the engine starts with.
pub fn audio_default_line(source: &str, tracks: Option<&crate::player_next::NextTracks>, audio: &[crate::nfsource::AudioSource]) -> String {
    let lang = audio.first().map_or("-", |a| a.lang.as_str());
    audio_line(lang, if tracks.is_some_and(|t| t.audio_match) { "next" } else { source })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disney_auth::Tokens;
    use std::collections::VecDeque;

    // Fake values. Tests search the requests and the errors for them.
    const ACCESS: &str = "FAKE-ACCESS-TOKEN-D1PLAY";
    const REFRESH: &str = "FAKE-REFRESH-TOKEN-D1PLAY";
    const API_KEY: &str = "FAKE-APIKEY-D1PLAY";
    const NOW: u64 = 1_800_000_000;
    const ENTITY: &str = "entity-00000000-0000-4000-8000-000000000001";

    macro_rules! fixture {
        ($f:literal) => {
            include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/disney/", $f)).to_vec()
        };
    }

    /// One request seen by the fake transport (the headers that tests check).
    #[derive(Clone, Debug)]
    struct Seen {
        method: &'static str,
        url: String,
        auth: String,
        ua: String,
        content_type: String,
        body: Vec<u8>,
        headers: Vec<(String, String)>,
    }

    impl Seen {
        /// The value of header `k` (any case).
        fn h(&self, k: &str) -> Option<&str> {
            self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| v.as_str())
        }
    }

    /// Fake transport: answers in order from a script of (part of the URL, status, body).
    #[derive(Default)]
    struct Fake {
        script: Mutex<VecDeque<(&'static str, u16, Vec<u8>)>>,
        seen: Mutex<Vec<Seen>>,
    }

    impl Fake {
        fn new(script: Vec<(&'static str, u16, Vec<u8>)>) -> Arc<Fake> {
            Arc::new(Fake { script: Mutex::new(script.into()), seen: Mutex::default() })
        }
        fn seen(&self) -> Vec<Seen> {
            self.seen.lock().unwrap().clone()
        }
        fn names(&self) -> Vec<String> {
            self.seen().iter().map(|s| name(&s.url).to_string()).collect()
        }
    }

    /// A short name of a fake URL, for the order checks.
    fn name(url: &str) -> &'static str {
        if url.contains("operationName=EntitledGraphMeQuery") {
            "me"
        } else if url.contains("operationName=refreshToken") {
            "refresh"
        } else if url.contains("operationName=SubscriptionQuery") {
            "subscription"
        } else if url.contains("/userState") {
            "userstate"
        } else if url.contains("/deeplink") {
            "deeplink"
        } else if url.contains("/page/") {
            "page"
        } else if url.contains("/playback/") {
            "media"
        } else if url.contains("obtain-license") {
            "license"
        } else if url.contains("/events") {
            "progress"
        } else {
            "other"
        }
    }

    impl Net for Fake {
        fn send(&self, req: &Request) -> Result<(u16, Vec<u8>)> {
            self.seen.lock().unwrap().push(Seen {
                method: req.method,
                url: req.url.clone(),
                auth: req.header("Authorization").unwrap_or("").into(),
                ua: req.header("User-Agent").unwrap_or("").into(),
                content_type: req.header("Content-Type").unwrap_or("").into(),
                body: req.body.clone().unwrap_or_default(),
                headers: req.headers.clone(),
            });
            let (want, status, body) = self.script.lock().unwrap().pop_front().unwrap_or(("(none)", 500, Vec::new()));
            assert!(req.url.contains(want), "unexpected request {} (want {want})", name(&req.url));
            Ok((status, body))
        }
    }

    fn tmp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("omniplay-d1play-{}", new_uuid()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// An account on the fake transport with a valid login data file in `dir`.
    fn account(net: Arc<Fake>, dir: &Path) -> Arc<Account> {
        account_with(net, dir, NOW + 3600)
    }

    /// `account` with the access token expiring at `expires_at`, and the `mediaPayload`
    /// endpoint header of the real SDK configuration (`X-DSS-Feature-Filtering`, triage 3.2).
    fn account_with(net: Arc<Fake>, dir: &Path, expires_at: u64) -> Arc<Account> {
        let path = dir.join("login.json");
        disney_auth::save_tokens(&path, &Tokens { access: Secret::new(ACCESS), refresh: Secret::new(REFRESH), expires_at }).unwrap();
        let mut cfg: Value = serde_json::from_slice(&fixture!("play_sdk_config.json")).unwrap();
        cfg["services"]["media"]["client"]["endpoints"]["mediaPayload"]["headers"] = json!({"X-DSS-Feature-Filtering": "true"});
        let web = WebClient { client_id: "fake-client".into(), app_version: "1.0.0".into(), api_key: Secret::new(API_KEY) };
        let net: Arc<dyn Net> = net;
        Arc::new(Account::from_parts(net, web, disney_auth::parse_endpoints(&cfg).unwrap(), PlayEndpoints::from_config(&cfg).unwrap(), &path, || NOW))
    }

    fn entity() -> TitleRef {
        parse_id(ENTITY).unwrap()
    }

    /// No request, error, header or body carries a token outside the `Authorization` header.
    fn assert_no_token(seen: &[Seen], texts: &[String]) {
        for s in seen {
            for v in [&s.url, &s.ua, &String::from_utf8_lossy(&s.body).into_owned()] {
                assert!(!v.contains(ACCESS) && !v.contains(REFRESH) && !v.contains(API_KEY), "token in a request");
            }
        }
        for t in texts {
            assert!(!t.contains(ACCESS) && !t.contains(REFRESH) && !t.contains(API_KEY) && !t.contains("Bearer"), "token in {t}");
        }
    }

    #[test]
    fn targets_from_urls_and_ids() {
        let e = Some(TitleRef::Page(ENTITY.into()));
        assert_eq!(parse_id(ENTITY), e);
        assert_eq!(parse_id("00000000-0000-4000-8000-000000000001"), e);
        assert_eq!(parse_url("https://www.disneyplus.com/browse/entity-00000000-0000-4000-8000-000000000001"), e);
        assert_eq!(parse_url("https://www.disneyplus.com/zh-tw/browse/entity-00000000-0000-4000-8000-000000000001?x=1"), e);
        assert_eq!(
            parse_url("disneyplus.com/play/00000000-0000-4000-8000-0000000000AB"),
            Some(TitleRef::Deeplink("00000000-0000-4000-8000-0000000000ab".into()))
        );
        // DEF-DSN-DEEPLINK case 1: the `/play/` UUID is a `deeplinkId`, no `entity-` prefix, no query.
        assert_eq!(
            parse_url("https://www.disneyplus.com/zh-hant/play/00000000-0000-4000-8000-0000000000cd?contextId=x"),
            Some(TitleRef::Deeplink("00000000-0000-4000-8000-0000000000cd".into()))
        );
        // Catalog ids: a page id has `entity-`; an episode's `deeplinkId` has not.
        assert_eq!(TitleRef::from_catalog_id(ENTITY), Some(TitleRef::Page(ENTITY.into())));
        assert_eq!(TitleRef::from_catalog_id("entity-abc_12"), Some(TitleRef::Page("entity-abc_12".into())));
        assert_eq!(
            TitleRef::from_catalog_id("00000000-0000-4000-8000-0000000000E1"),
            Some(TitleRef::Deeplink("00000000-0000-4000-8000-0000000000e1".into()))
        );
        for bad in ["", "entity-", "entity-a&b=c", "entity-a/b", "81034", "season-1", "d1"] {
            assert_eq!(TitleRef::from_catalog_id(bad), None, "{bad}");
        }
        for bad in ["https://www.disneyplus.com/browse", "https://evildisneyplus.com/play/00000000-0000-4000-8000-000000000001", "https://www.netflix.com/browse/entity-00000000-0000-4000-8000-000000000001"] {
            assert_eq!(parse_url(bad), None, "{bad}");
        }
        for bad in ["123", "entity-123", "", "00000000-0000-4000-8000-00000000000g"] {
            assert_eq!(parse_id(bad), None, "{bad}");
        }
    }

    #[test]
    fn endpoints_from_config() {
        let cfg: Value = serde_json::from_slice(&fixture!("play_sdk_config.json")).unwrap();
        let ep = PlayEndpoints::from_config(&cfg).unwrap();
        assert!(ep.media.href.ends_with("/v7/playback/{scenario}"));
        assert!(ep.license.href.ends_with("/widevine/v1/obtain-license"));
        assert!(ep.progress.is_some());
        assert!(ep.user_state.unwrap().href.ends_with("/explore/{version}/userState"));
        let mut v = cfg.clone();
        v["services"]["explore"]["client"]["endpoints"]["getUserState"] = Value::Null;
        assert!(PlayEndpoints::from_config(&v).unwrap().user_state.is_none(), "getUserState is optional");
        let mut bad = cfg.clone();
        bad["services"]["drm"] = json!({});
        assert!(PlayEndpoints::from_config(&bad).is_err());
    }

    /// Acceptance 1: the 2 playback URL requests, after the ad plan check; Chrome on Linux.
    #[cfg_attr(windows, ignore = "Windows 版不支援 Disney+")]
    #[test]
    fn playback_url_requests() {
        let dir = tmp();
        let net = Fake::new(vec![
            ("operationName=EntitledGraphMeQuery", 200, fixture!("play_me_no_ads.json")),
            ("/page/entity-00000000-0000-4000-8000-000000000001?", 200, page_with(json!([{"type": "browse"}, {"type": "playback", "deeplinkId": "d1"}]))),
            ("/deeplink", 200, fixture!("play_deeplink.json")),
            ("/playback/ctr-regular", 200, fixture!("play_media_payload.json")),
        ]);
        let a = account(net.clone(), &dir);
        let url = a.playback_url(&entity(), "sid-1").unwrap();
        assert_eq!(url, "https://cdn.example.invalid/ps01/disney/fake/ctr-all.m3u8");
        assert_eq!(net.names(), ["me", "page", "deeplink", "media"]);
        let seen = net.seen();
        // DEF-DSN-DEEPLINK 7.5 case 1: getPage of the page id, then the action's deeplinkId.
        assert!(seen[1].url.contains("/explore/v1.10/page/entity-00000000-0000-4000-8000-000000000001?disableSmartFocus=true&limit="), "{}", seen[1].url);
        assert!(seen[2].url.ends_with("/explore/v1.10/deeplink?refId=d1&refIdType=deeplinkId&action=playback"), "{}", seen[2].url);
        assert!(!seen[2].url.contains("refId=entity-"));
        assert_eq!(seen[3].method, "POST");
        let body: Value = serde_json::from_slice(&seen[3].body).unwrap();
        assert_eq!(body["playbackId"], "fake-resource-id-1");
        assert_eq!(body["playback"]["tracking"]["playbackSessionId"], "sid-1");
        assert_eq!(body["playback"]["attributes"]["resolution"]["max"], json!(["1280x720"]));
        // REQ-MSV-064: every request says Chrome on Linux, nothing of Android.
        for s in &seen {
            assert!(s.ua.contains("Linux") && s.ua.contains("Chrome") && !s.ua.contains("Android"), "{}", s.ua);
            assert_eq!(s.auth, format!("Bearer {ACCESS}"));
        }
        assert_no_token(&seen, &[url]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// DEF-DSN-DEEPLINK cases 3, 5: a `/play/` URL asks `getDeeplink` with `refIdType=deeplinkId`;
    /// `playbackId` is only the `mediaPayload` body field; `contextId` is not sent.
    #[test]
    fn play_url_uses_deeplink_id() {
        let dir = tmp();
        let net = Fake::new(vec![
            ("operationName=EntitledGraphMeQuery", 200, fixture!("play_me_no_ads.json")),
            ("/deeplink", 200, fixture!("play_deeplink.json")),
            ("/playback/ctr-regular", 200, fixture!("play_media_payload.json")),
        ]);
        let a = account(net.clone(), &dir);
        let t = parse_url("https://www.disneyplus.com/zh-hant/play/00000000-0000-4000-8000-0000000000CD?contextId=ctx-1").unwrap();
        a.playback_url(&t, "sid-1").unwrap();
        let seen = net.seen();
        // 7.5 case 4: no getPage.
        assert_eq!(net.names(), ["me", "deeplink", "media"]);
        let u = &seen[1].url;
        assert!(u.contains("/explore/v1.10/deeplink?refId=00000000-0000-4000-8000-0000000000cd&refIdType=deeplinkId&action=playback"), "{u}");
        assert!(!u.contains("playbackId") && !u.contains("contextId") && !u.contains("ctx-1") && !u.contains("entity-"), "{u}");
        assert_ne!(REF_DEEPLINK, "playbackId");
        let body: Value = serde_json::from_slice(&seen[2].body).unwrap();
        assert_eq!(body["playbackId"], "fake-resource-id-1");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The fixture playlists of `play_master.m3u8` (no request), as the `browse` opener tests.
    fn fixture_title(url: &str) -> Result<crate::hls::Title> {
        let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
        let m = crate::hls::parse_master(&text(fixture!("play_master.m3u8")), url)?;
        let selection = crate::hls::select(&m, MAX_RESOLUTION)?;
        let v = crate::hls::parse_media(&text(fixture!("play_video.m3u8")), &selection.video.uri)?;
        Ok(crate::hls::Title { protection: crate::hls::title_protection(&m, &[&v]), pssh: crate::hls::widevine_pssh(&m, &[&v]), selection })
    }

    /// UX-TRAILER-DSN (REQ-UX-086 acceptance 3): a trailer asks the ad plan, then `mediaPayload`
    /// with the trailer's `resourceId` as `playbackId` (body and `X-Disney-PlaybackId`) and the
    /// scenario of a title; no `getPage`, no `getDeeplink`. The source is encrypted, named
    /// `trailer`, with `DisneyLicense`. Its progress sends nothing, even when it is given
    /// snapshots; the release sends no request.
    #[test]
    fn trailer_playback_requests() {
        let _g = WAIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tmp();
        let net = Fake::new(vec![
            ("operationName=EntitledGraphMeQuery", 200, fixture!("play_me_no_ads.json")),
            ("/playback/ctr-regular", 200, fixture!("play_media_payload.json")),
        ]);
        let a = account(net.clone(), &dir);
        let mut o = open_trailer_with(&a, "RID-TRAILER-1", |url| {
            assert_eq!(url, "https://cdn.example.invalid/ps01/disney/fake/ctr-all.m3u8");
            fixture_title(url)
        })
        .unwrap();
        assert_eq!(net.names(), ["me", "media"]);
        let seen = net.seen();
        assert!(seen[1].url.contains(&format!("/playback/{SCENARIO}")), "{}", seen[1].url);
        let body: Value = serde_json::from_slice(&seen[1].body).unwrap();
        assert_eq!(body, Account::media_request("RID-TRAILER-1", body["playback"]["tracking"]["playbackSessionId"].as_str().unwrap()));
        assert_eq!(seen[1].h("X-Disney-PlaybackId"), Some("RID-TRAILER-1"));
        assert_eq!(o.source.name, "trailer");
        assert!(!o.source.pssh.is_empty(), "the encrypted path");
        o.progress.observe(snap(1.0, false));
        o.progress.observe(snap(2.0, true));
        assert!(o.source.license.release());
        wait_sent();
        assert_eq!(net.names(), ["me", "media"], "no progress, no release request");
        assert_eq!(kind_line(true), "[disney] playback kind=trailer");
        assert_eq!(kind_line(false), "[disney] playback kind=main");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// REQ-UX-086 (3), lead decision 54: an ad plan stops a trailer before `mediaPayload`; a
    /// trailer playlist without an encryption signal is an error (no other stream is asked).
    #[test]
    fn trailer_ad_plan_and_clear_refused() {
        let dir = tmp();
        let net = Fake::new(vec![("operationName=EntitledGraphMeQuery", 200, fixture!("play_me_ads.json"))]);
        let e = open_trailer_with(&account(net.clone(), &dir), "RID-TRAILER-1", |_| panic!("no playlists")).err().unwrap();
        assert_eq!(e.downcast_ref::<PlayError>(), Some(&PlayError::AdPlan));
        assert_eq!(net.names(), ["me"]);
        let net = Fake::new(vec![
            ("operationName=EntitledGraphMeQuery", 200, fixture!("play_me_no_ads.json")),
            ("/playback/ctr-regular", 200, fixture!("play_media_payload.json")),
        ]);
        let e = open_trailer_with(&account(net.clone(), &dir), "RID-TRAILER-1", |url| {
            let mut t = fixture_title(url)?;
            t.protection = crate::hls::Protection::Clear;
            Ok(t)
        })
        .err()
        .unwrap();
        assert!(e.to_string().starts_with("這部片沒有可用的加密資訊"), "{e}");
        assert_eq!(net.names(), ["me", "media"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A `getPage` answer with these page actions.
    fn page_with(actions: Value) -> Vec<u8> {
        json!({"data": {"page": {"id": "x", "actions": actions}}}).to_string().into_bytes()
    }

    /// DEF-DSN-DEEPLINK 7.5 cases 2, 3: only a `playbackDeeplink` action gives its `refId`; no
    /// playback action is an error, and no `getDeeplink` or `mediaPayload` is sent.
    #[test]
    fn page_playback_actions() {
        let dir = tmp();
        let net = Fake::new(vec![
            ("operationName=EntitledGraphMeQuery", 200, fixture!("play_me_no_ads.json")),
            ("/page/", 200, page_with(json!([{"type": "trailer"}, {"type": "playbackDeeplink", "refId": "r1"}]))),
            ("/deeplink", 200, fixture!("play_deeplink.json")),
            ("/playback/ctr-regular", 200, fixture!("play_media_payload.json")),
        ]);
        account(net.clone(), &dir).playback_url(&entity(), "sid").unwrap();
        assert!(net.seen()[2].url.ends_with("/deeplink?refId=r1&refIdType=deeplinkId&action=playback"), "{}", net.seen()[2].url);
        for actions in [json!([{"type": "browse", "pageId": "entity-x"}, {"type": "playback"}]), json!([]), json!(null)] {
            let net = Fake::new(vec![("operationName=EntitledGraphMeQuery", 200, fixture!("play_me_no_ads.json")), ("/page/", 200, page_with(actions.clone()))]);
            let e = account(net.clone(), &dir).playback_url(&entity(), "sid").unwrap_err();
            assert_eq!(e.downcast_ref::<PlayError>(), Some(&PlayError::NoPlayback), "{actions}");
            assert_eq!(e.to_string(), "這個片名沒有播放動作。");
            assert_eq!(net.names(), ["me", "page"], "{actions}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The `EntitledGraphMeQuery` answer of a no-ads account whose active profile is `profile`.
    fn me_with_profile(profile: &str) -> Vec<u8> {
        json!({"data": {"me": {"account": {"id": "fake-account-1", "activeProfile": {"id": profile}},
            "activeSession": {"sessionId": "fake-session-1", "entitlements": ["DISNEY_PLUS", "DISNEY_PLUS_NO_ADS"]}}}})
        .to_string()
        .into_bytes()
    }

    /// DEF-DSN-NOPLAYBACK: the log line of a page without a playback action has the action
    /// types and no id, whatever the actions carry.
    #[test]
    fn no_playback_line_has_types_not_ids() {
        let page = json!({"id": "FAKEPAGE-91", "actions": [
            {"type": "trailer", "resourceId": "FAKERES-92"},
            {"type": "modifySaves", "pageId": "FAKEPAGE-93"},
            {"type": "bad id/1", "deeplinkId": "FAKEDL-94"}]});
        let line = no_playback_line(&page);
        assert_eq!(line, "[disney] getPage no playback action types=trailer,modifySaves,badid1");
        assert_eq!(line.matches("FAKE").count(), 0, "{line}");
        assert!(no_playback_line(&Value::Null).ends_with("types=-"));
    }

    /// DEF-DSN-NOPLAYBACK: the profile of the token is not the one the browse window chose:
    /// `ProfileChanged`, only the account query is sent (no `getPage`), and the log line has
    /// `#n` numbers only. The same profile, or no chosen profile, plays on.
    #[test]
    fn playback_stops_when_token_profile_differs() {
        let dir = tmp();
        let list = || vec!["FAKEPRF-A".to_string(), "FAKEPRF-B".to_string(), "FAKEPRF-C".to_string()];
        let b = Arc::new(BrowseProfile::default());
        b.set_list(list());
        b.set_current("FAKEPRF-B");
        assert_eq!(b.mismatch(Some("FAKEPRF-C")).as_deref(), Some("[disney] play profile token=#3 browse=#2"));
        assert_eq!(b.mismatch(Some("FAKEPRF-OTHER")).as_deref(), Some("[disney] play profile token=#? browse=#2"));
        assert_eq!(b.mismatch(Some("FAKEPRF-B")), None);
        assert_eq!(b.mismatch(None), None);

        let net = Fake::new(vec![("operationName=EntitledGraphMeQuery", 200, me_with_profile("FAKEPRF-C"))]);
        let acc = account(net.clone(), &dir);
        acc.set_browse_profile(b.clone());
        let e = acc.playback_url(&entity(), "sid").unwrap_err();
        assert_eq!(e.downcast_ref::<PlayError>(), Some(&PlayError::ProfileChanged));
        assert_eq!(e.to_string(), "設定檔已改變，請重新選擇設定檔。");
        assert_eq!(net.names(), ["me"]);

        // The same profile: the page is asked (no playback action here: `NoPlayback`).
        let net = Fake::new(vec![("operationName=EntitledGraphMeQuery", 200, me_with_profile("FAKEPRF-B")), ("/page/", 200, page_with(json!([])))]);
        let acc = account(net.clone(), &dir);
        acc.set_browse_profile(b);
        let e = acc.playback_url(&entity(), "sid").unwrap_err();
        assert_eq!(e.downcast_ref::<PlayError>(), Some(&PlayError::NoPlayback));
        assert_eq!(net.names(), ["me", "page"]);

        // No profile chosen by the browse window: no check.
        let net = Fake::new(vec![("operationName=EntitledGraphMeQuery", 200, me_with_profile("FAKEPRF-C")), ("/page/", 200, page_with(json!([])))]);
        let e = account(net.clone(), &dir).playback_url(&entity(), "sid").unwrap_err();
        assert_eq!(e.downcast_ref::<PlayError>(), Some(&PlayError::NoPlayback));
        assert_eq!(net.names(), ["me", "page"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// DEF-DSN-DEEPLINK 7.5 case 5: a catalog episode id (a bare `deeplinkId`) asks
    /// `getDeeplink` directly with it.
    #[test]
    fn catalog_episode_id_is_a_deeplink() {
        let dir = tmp();
        let net = Fake::new(vec![
            ("operationName=EntitledGraphMeQuery", 200, fixture!("play_me_no_ads.json")),
            ("/deeplink", 200, fixture!("play_deeplink.json")),
            ("/playback/ctr-regular", 200, fixture!("play_media_payload.json")),
        ]);
        let t = TitleRef::from_catalog_id("00000000-0000-4000-8000-0000000000e1").unwrap();
        account(net.clone(), &dir).playback_url(&t, "sid").unwrap();
        assert_eq!(net.names(), ["me", "deeplink", "media"]);
        assert!(net.seen()[1].url.ends_with("/deeplink?refId=00000000-0000-4000-8000-0000000000e1&refIdType=deeplinkId&action=playback"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// REQ-DSN-015: no no-ads entitlement (or none found): "not supported", no playback request.
    #[test]
    fn ad_plan_is_refused_before_any_playback_request() {
        let dir = tmp();
        for me in [fixture!("play_me_ads.json"), b"{\"data\":{\"me\":{}}}".to_vec()] {
            let net = Fake::new(vec![("operationName=EntitledGraphMeQuery", 200, me)]);
            let a = account(net.clone(), &dir);
            let e = a.playback_url(&entity(), "sid").unwrap_err();
            assert_eq!(e.downcast_ref::<PlayError>(), Some(&PlayError::AdPlan));
            assert_eq!(e.to_string(), "這個方案有廣告，目前不支援。");
            assert_eq!(net.names(), ["me"]);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Acceptance 1: the license request: raw challenge, raw answer; errors of the answer.
    #[test]
    fn license_request_and_errors() {
        let dir = tmp();
        let net = Fake::new(vec![("obtain-license", 200, b"\x08\x02LICENSE".to_vec())]);
        let a = account(net.clone(), &dir);
        assert_eq!(a.license(b"\x08\x01CHALLENGE").unwrap(), b"\x08\x02LICENSE");
        let s = &net.seen()[0];
        assert_eq!((s.method, s.content_type.as_str(), s.body.as_slice()), ("POST", "application/octet-stream", &b"\x08\x01CHALLENGE"[..]));
        // REQ-DSN-014: the 3 errors, as answers of the license server.
        let cases = [
            (403, fixture!("play_error_quota.json"), PlayError::Quota),
            (403, fixture!("play_error_region.json"), PlayError::Region),
            (401, fixture!("play_error_auth.json"), PlayError::Auth),
            (401, Vec::new(), PlayError::Auth),
            (503, Vec::new(), PlayError::Unavailable),
        ];
        let mut texts = Vec::new();
        for (status, body, want) in cases {
            let net = Fake::new(vec![("obtain-license", status, body)]);
            let e = account(net.clone(), &dir).license(b"c").unwrap_err();
            assert_eq!(e.downcast_ref::<PlayError>(), Some(&want), "{want:?}");
            texts.push(format!("{e:#}"));
        }
        // The messages: Chinese, no service name.
        for t in &texts {
            assert!(!t.contains("Disney") && !t.contains("disney+"), "{t}");
        }
        assert_no_token(&net.seen(), &texts);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn fake_license_errors() {
        assert_eq!(parse_fake(Some("disney:quota")), Some(PlayError::Quota));
        assert_eq!(parse_fake(Some("disney:region")), Some(PlayError::Region));
        assert_eq!(parse_fake(Some("disney:auth")), Some(PlayError::Auth));
        for v in [None, Some(""), Some("quota"), Some("disney:x"), Some("netflix:quota")] {
            assert_eq!(parse_fake(v), None, "{v:?}");
        }
        for e in [PlayError::Quota, PlayError::Region, PlayError::Auth, PlayError::AdPlan, PlayError::NoPlayback, PlayError::ProfileChanged] {
            let m = e.to_string();
            assert!(!m.contains("Disney") && !m.contains('+'), "{m}");
        }
    }

    /// Login data missing: login expired, no request.
    #[test]
    fn missing_login_is_auth() {
        let dir = tmp();
        let net = Fake::new(vec![]);
        let a = account(net.clone(), &dir);
        std::fs::remove_file(dir.join("login.json")).unwrap();
        let e = a.license(b"c").unwrap_err();
        assert_eq!(e.downcast_ref::<PlayError>(), Some(&PlayError::Auth));
        assert!(net.seen().is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn snap(pos: f64, paused: bool) -> Snapshot {
        Snapshot { position_s: Some(pos), paused, ..Snapshot::default() }
    }

    /// The `EV_*` of a progress batch, from its envelopes.
    fn kind_of(b: &Value) -> &'static str {
        let e = &b["events"][0];
        match (e["type"].as_str().unwrap(), e["data"]["playbackActivity"].as_str()) {
            (T_STARTUP, _) => EV_START,
            (T_HEARTBEAT, _) => EV_HEARTBEAT,
            (T_EVENT, Some("paused")) => EV_PAUSE,
            (T_EVENT, Some("resumed")) => EV_RESUME,
            (T_EVENT, Some("ended")) => EV_END,
            other => panic!("unexpected envelope {other:?}"),
        }
    }

    /// The account answer with both `subject` ids (fake values).
    fn me_full() -> Vec<u8> {
        json!({"data": {"me": {"account": {"id": "fake-account-1", "activeProfile": {"id": "FAKEPRF-77"}}, "activeSession": {"sessionId": "FAKESESS-55", "entitlements": ["DISNEY_PLUS_NO_ADS"]}}}}).to_string().into_bytes()
    }

    /// A context as `open_with` makes it, on an account whose login page gave `disneyplus`.
    fn full_context(a: &Account) -> ProgressContext {
        let me = Me { ad_free: true, session_id: Some("FAKESESS-55".into()), profile_id: Some("FAKEPRF-77".into()), playback_language: None };
        let pb = Playback { master: "https://cdn.example.invalid/ps01/disney/fake/ctr-all.m3u8".into(), me, ..Playback::default() };
        a.progress_context("sid-1", &pb)
    }

    /// DEF-DSN-PROGRESS-400 acceptance 1: a batch has `events` and `client`; each envelope has
    /// exactly the 7 fields of the web SDK; `type` is one of the 3 URNs; `id` a new UUID, `time`
    /// ISO 8601.
    #[test]
    fn progress_batch_is_envelopes() {
        let dir = tmp();
        let a = account(Fake::new(vec![]), &dir);
        let c = full_context(&a);
        let mut ids = Vec::new();
        for kind in [EV_START, EV_PAUSE, EV_RESUME, EV_HEARTBEAT, EV_END] {
            let b = event_body(kind, &c, 1234, NOW * 1000 + 5);
            let keys: Vec<&String> = b.as_object().unwrap().keys().collect();
            assert_eq!(keys, ["client", "events"], "{kind}");
            assert_eq!(b["client"], a.progress_client());
            for e in b["events"].as_array().unwrap() {
                let mut keys: Vec<&str> = e.as_object().unwrap().keys().map(String::as_str).collect();
                keys.sort();
                assert_eq!(keys, ["data", "datacontenttype", "id", "source", "subject", "time", "type"], "{kind}");
                assert!([T_STARTUP, T_EVENT, T_HEARTBEAT].contains(&e["type"].as_str().unwrap()));
                assert!(is_uuid(e["id"].as_str().unwrap()));
                ids.push(e["id"].as_str().unwrap().to_string());
                assert_eq!(e["time"], "2027-01-15T08:00:00.005Z");
                assert_eq!(e["datacontenttype"], "application/json;charset=utf-8");
                assert_eq!(e["subject"], "sessionId=FAKESESS-55,profileId=FAKEPRF-77");
                let d = &e["data"];
                assert_eq!(d["playbackSessionId"], "sid-1");
                assert_eq!(d["streamUrl"], "https://cdn.example.invalid/ps01/disney/fake/ctr-all.m3u8");
                assert_eq!(d["subscriptionType"], "NO_ADS_REQUIRED");
                assert_eq!(d["videoPlayerName"], "unknown");
            }
        }
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n, "a new id for each envelope");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// DEF-DSN-PROGRESS-400 acceptance 2: `source` and `client.sdk` are the `disney_auth`
    /// constants (Linux Chrome); `device` is `n/a` but `platformId`; no Android value.
    #[cfg(not(windows))]
    #[test]
    fn progress_identity_is_linux_chrome() {
        let dir = tmp();
        let a = account(Fake::new(vec![]), &dir);
        let b = event_body(EV_START, &full_context(&a), 0, NOW * 1000);
        let platform = disney_auth::PLATFORM.replace('/', ":");
        assert_eq!(b["events"][0]["source"], format!("urn:dss:source:sdk:{platform}"));
        assert_eq!(b["events"][0]["source"], "urn:dss:source:sdk:javascript:linux:chrome");
        let sdk = &b["client"]["sdk"];
        assert_eq!(sdk["version"], disney_auth::SDK_VERSION);
        assert_eq!(sdk["platform"], disney_auth::PLATFORM);
        assert_eq!(sdk["deviceFamily"], disney_auth::DEVICE_FAMILY);
        assert_eq!(sdk["clientId"], "fake-client");
        let dev = b["client"]["device"].as_object().unwrap();
        assert_eq!(dev.len(), 8);
        for (k, v) in dev {
            assert_eq!(v, if k == "platformId" { disney_auth::DEVICE_FAMILY } else { "n/a" }, "{k}");
        }
        assert_eq!(b["client"]["application"], json!({"id": "n/a", "version": "1.0.0"}));
        let text = b.to_string().to_ascii_lowercase();
        for bad in ["android", "shield", "nvidia", "com.disney.disneyplus", "mediax", "atmos", "3840x2160"] {
            assert!(!text.contains(bad), "{bad}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The login page's `application.id` (fake page); anything else is not taken.
    #[test]
    fn app_id_from_login_page() {
        let page = r#"<script>{"sdk":{"clientId":"fake-client","clientApiKey":"FAKE","application":{"name":"x","id":"fakeapp","version":"1.0.0"}}}</script>"#;
        assert_eq!(parse_app_id(page).as_deref(), Some("fakeapp"));
        assert_eq!(parse_app_id(&page.replace("fakeapp", "a b")), None);
        assert_eq!(parse_app_id(r#"{"sdk":{"clientId":"c"}}"#), None);
        assert_eq!(parse_app_id("<html></html>"), None);
    }

    /// `subject` (triage 2.4); `iso_time` as `Date.toISOString()`.
    #[test]
    fn subject_and_time() {
        assert_eq!(subject(Some("S"), Some("P")), "sessionId=S,profileId=P");
        assert_eq!(subject(None, Some("P")), "profileId=P");
        assert_eq!(subject(Some("S"), None), "sessionId=S");
        assert_eq!(subject(None, None), "");
        assert_eq!(iso_time(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso_time(951_782_400_999), "2000-02-29T00:00:00.999Z");
        assert_eq!(iso_time(1_800_000_000_123), "2027-01-15T08:00:00.123Z");
    }

    // ---- DSN-AUDIO-PREF (REQ-DSN-017 default audio) ----

    fn tracks(langs: &[&str]) -> Vec<crate::nfsource::AudioSource> {
        langs
            .iter()
            .map(|l| crate::nfsource::AudioSource { lang: l.to_string(), name: l.to_string(), track: crate::nfsource::Track { url: format!("https://example.invalid/{l}"), sidx: None } })
            .collect()
    }

    fn pick(langs: &[&str], profile: Option<&str>) -> (String, &'static str, Vec<String>) {
        let mut a = tracks(langs);
        let (l, s) = default_audio(&mut a, profile);
        (l, s, a.iter().map(|t| t.lang.clone()).collect())
    }

    /// (a) the profile language is in the list; (b) not in the list, `en` is; (c) neither: the order stays.
    #[test]
    fn disney_audio_profile_en_fallback() {
        assert_eq!(pick(&["ko", "cmn-TW", "en"], Some("cmn-TW")), ("cmn-TW".into(), "profile", vec!["cmn-TW".into(), "ko".into(), "en".into()]));
        assert_eq!(pick(&["ko", "en"], Some("cmn-TW")), ("en".into(), "en", vec!["en".into(), "ko".into()]));
        assert_eq!(pick(&["ko", "ja"], Some("cmn-TW")), ("ko".into(), "fallback", vec!["ko".into(), "ja".into()]));
        // The profile language is `en` itself.
        assert_eq!(pick(&["ko", "en"], Some("en")).1, "profile");
    }

    /// (d) no profile language: `en` when the title has it, else the playlist order.
    #[test]
    fn disney_audio_no_profile_language() {
        assert_eq!(pick(&["ko", "en"], None), ("en".into(), "en", vec!["en".into(), "ko".into()]));
        assert_eq!(pick(&["ko", "ja"], None).1, "fallback");
        assert_eq!(pick(&[], None), ("-".into(), "fallback", vec![]));
    }

    /// (f) letter case of the profile language and the list differ.
    #[test]
    fn disney_audio_case_insensitive() {
        assert_eq!(pick(&["ko", "CMN-tw"], Some("cmn-TW")), ("CMN-tw".into(), "profile", vec!["CMN-tw".into(), "ko".into()]));
    }

    /// An audio description track is not the default, whatever the language.
    #[test]
    fn disney_audio_description_not_default() {
        let mut a = tracks(&["en", "en", "ko"]);
        a[0].name = "English Audio Description".into();
        let (l, s) = default_audio(&mut a, Some("en"));
        assert_eq!((l.as_str(), s), ("en", "profile"));
        assert_eq!(a[0].name, "en", "the regular en track goes first");
        let mut a = tracks(&["en", "ko"]);
        a[0].name = "English Audio Description".into();
        assert_eq!(default_audio(&mut a, Some("en")).1, "fallback");
    }

    /// The log line has the language and the source, and nothing else.
    #[test]
    fn disney_audio_log_line() {
        assert_eq!(audio_line("cmn-TW", "profile"), "[disney] audio default lang=cmn-TW source=profile");
    }

    /// The profile language comes from the one `me` request (the same operation name and a field of
    /// the query), and nothing else of the profile is kept.
    #[test]
    fn disney_audio_me_reads_playback_language() {
        let dir = tmp();
        let v = json!({"data": {"me": {"account": {"id": "A", "activeProfile": {"id": "P", "attributes": {"languagePreferences": {"playbackLanguage": "cmn-TW", "appLanguage": "zh-Hant"}}}}, "activeSession": {"sessionId": "S", "entitlements": ["DISNEY_PLUS_NO_ADS"]}}}});
        let net = Fake::new(vec![("operationName=EntitledGraphMeQuery", 200, v.to_string().into_bytes())]);
        let a = account(net.clone(), &dir);
        assert_eq!(a.me().unwrap().playback_language.as_deref(), Some("cmn-TW"));
        assert_eq!(net.names(), ["me"]);
        let seen = String::from_utf8_lossy(&net.seen()[0].body).into_owned();
        assert!(!seen.contains("updateProfileLanguagePreferences"), "{seen}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The ids of `subject` come from the ad plan query (one request); missing ids are None.
    #[test]
    fn me_has_subject_ids() {
        let dir = tmp();
        let net = Fake::new(vec![("operationName=EntitledGraphMeQuery", 200, me_full()), ("operationName=EntitledGraphMeQuery", 200, fixture!("play_me_no_ads.json"))]);
        let a = account(net.clone(), &dir);
        assert_eq!(a.me().unwrap(), Me { ad_free: true, session_id: Some("FAKESESS-55".into()), profile_id: Some("FAKEPRF-77".into()), playback_language: None });
        assert_eq!(a.me().unwrap(), Me { ad_free: true, session_id: Some("fake-session-1".into()), profile_id: None, playback_language: None });
        let q: Value = serde_json::from_slice(&net.seen()[0].body).unwrap();
        assert!(q["query"].as_str().unwrap().contains("account { id activeProfile { id attributes { languagePreferences { playbackLanguage } } } }"), "{q}");
        assert_eq!(net.names(), ["me", "me"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// DEF-DSN-PROGRESS-400 acceptance 3: the envelopes of start, pause, resume, end and the
    /// heartbeat, in order, with their `startupActivity`, `playbackActivity`, `sampleType`.
    #[test]
    fn progress_envelope_order_and_values() {
        let _g = WAIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tmp();
        let net = Fake::new((0..5).map(|_| ("/events", 200, b"{}".to_vec())).collect());
        let a = account(net.clone(), &dir);
        let p = Progress::with_context(progress_sender(&a), full_context(&a));
        let t = Instant::now();
        p.observe_at(snap(3.0, false), t);
        p.observe_at(snap(10.0, true), t + Duration::from_secs(7));
        p.observe_at(snap(10.0, false), t + Duration::from_secs(9));
        p.observe_at(snap(40.0, false), t + Duration::from_secs(39));
        p.end();
        wait_sent();
        let got: Vec<Vec<(String, String)>> = net
            .seen()
            .iter()
            .map(|s| {
                let b: Value = serde_json::from_slice(&s.body).unwrap();
                b["events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|e| {
                        let d = &e["data"];
                        let v = ["startupActivity", "playbackActivity", "sampleType"].iter().find_map(|k| d[*k].as_str()).unwrap();
                        (e["type"].as_str().unwrap().rsplit(':').nth(1).unwrap().to_string(), v.to_string())
                    })
                    .collect()
            })
            .collect();
        let w = |t: &str, v: &str| (t.to_string(), v.to_string());
        let mut start: Vec<(String, String)> = STARTUP_ACTIVITIES.iter().map(|a| w("startup", a)).collect();
        start.extend([w("event", "started"), w("heartbeat", "periodic")]);
        assert_eq!(
            got,
            [
                start,
                vec![w("event", "paused")],
                vec![w("event", "resumed")],
                vec![w("heartbeat", "periodic")],
                vec![w("event", "ended")],
            ]
        );
        let batches: Vec<Value> = net.seen().iter().map(|s| serde_json::from_slice(&s.body).unwrap()).collect();
        assert_eq!(batches[0]["events"][10]["data"]["playbackState"], "playing");
        assert_eq!(batches[0]["events"][10]["data"]["playbackDuration"], 0);
        assert_eq!(batches[3]["events"][0]["data"]["playbackDuration"], 30_000);
        assert_eq!(batches[3]["events"][0]["data"]["playheadPosition"], 40_000);
        assert_eq!(batches[4]["events"][0]["data"]["playheadPosition"], 40_000);
        assert_no_token(&net.seen(), &[]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The fake values of the progress ids; no log line may have one.
    const IDS: [&str; 9] = ["FAKEPID", "FAKESUB", "FAKEACTIONINFO", "FAKEPLAYINFO", "FAKESESS", "FAKEPRF", "fake-internal-title", "0000000000d1", "sid-1"];

    fn assert_no_ids(lines: &[String]) {
        for l in lines {
            for id in IDS {
                assert!(!l.contains(id), "{id} in {l}");
            }
        }
        assert_clean_log(lines);
    }

    /// The playback of `TitleRef::Deeplink("d1")` with these `getDeeplink` and `mediaPayload`
    /// answers.
    fn playback_with(deeplink: Vec<u8>, media: Vec<u8>) -> (Arc<Account>, Playback, PathBuf) {
        let dir = tmp();
        let net = Fake::new(vec![("operationName=EntitledGraphMeQuery", 200, me_full()), ("/deeplink", 200, deeplink), ("/playback/ctr-regular", 200, media)]);
        let a = account(net.clone(), &dir);
        let pb = a.playback(&TitleRef::Deeplink("d1".into()), "sid-1").unwrap();
        assert_eq!(net.names(), ["me", "deeplink", "media"], "no other request");
        (a, pb, dir)
    }

    /// Redo acceptance 1 (triage 6.6): with `infoBlock` and `playbackInfoBlock` in the answers,
    /// the `data` of every envelope of the 3 types has `entityId`, `actionInfoBlock`,
    /// `playbackInfoBlock` (and `subscriptionId` when known), the service's `pboVersion` and
    /// `internalTitle`; without them the fields are not there (not empty strings).
    #[test]
    fn progress_ids_in_every_data() {
        let (a, pb, dir) = playback_with(fixture!("play_deeplink_ids.json"), fixture!("play_media_payload_qoe.json"));
        assert_eq!(
            pb.target,
            PlaybackTarget {
                resource_id: "fake-resource-id-1".into(),
                entity_id: "00000000-0000-4000-8000-0000000000d1".into(),
                action_info: Some("FAKEACTIONINFO-1".into()),
                media_title: Some("fake-internal-title-1".into()),
                pid: Some("FAKEPID-1".into()),
            }
        );
        assert_eq!(pb.qoe, MediaQoe { playback_info: Some("FAKEPLAYINFO-1".into()), pbo_version: Some(7) });
        let mut c = a.progress_context("sid-1", &pb);
        c.subscription_id = Some("FAKESUB-2".into());
        let mut types = std::collections::BTreeSet::new();
        for kind in [EV_START, EV_PAUSE, EV_RESUME, EV_HEARTBEAT, EV_END] {
            for e in event_body(kind, &c, 0, NOW * 1000)["events"].as_array().unwrap() {
                types.insert(e["type"].as_str().unwrap().to_string());
                let d = &e["data"];
                assert_eq!(d["entityId"], "00000000-0000-4000-8000-0000000000d1", "{kind}");
                assert_eq!(d["actionInfoBlock"], "FAKEACTIONINFO-1", "{kind}");
                assert_eq!(d["playbackInfoBlock"], "FAKEPLAYINFO-1", "{kind}");
                assert_eq!(d["subscriptionId"], "FAKESUB-2", "{kind}");
                assert_eq!(d["pboVersion"], 7);
                assert_eq!(d["mediaTitle"], "fake-internal-title-1");
            }
        }
        assert_eq!(types.len(), 3);
        std::fs::remove_dir_all(dir).unwrap();
        // Without the ids in the answers: the fields are left out.
        let (a, pb, dir) = playback_with(fixture!("play_deeplink.json"), fixture!("play_media_payload.json"));
        assert_eq!(pb.target.action_info, None);
        assert_eq!(pb.qoe, MediaQoe::default());
        assert_eq!(pb.target.entity_id, "d1", "the deeplinkId asked for");
        let mut c = a.progress_context("sid-1", &pb);
        c.entity_id = None;
        for kind in [EV_START, EV_PAUSE, EV_RESUME, EV_HEARTBEAT, EV_END] {
            for e in event_body(kind, &c, 0, NOW * 1000)["events"].as_array().unwrap() {
                let d = &e["data"];
                for k in ["entityId", "actionInfoBlock", "playbackInfoBlock", "subscriptionId"] {
                    assert!(d.get(k).is_none(), "{kind} {k}");
                }
                assert_eq!(d["pboVersion"], 0);
                assert_eq!(d["mediaTitle"], "unknown");
            }
        }
        // Empty values count as missing.
        c.action_info = Some(String::new());
        assert!(event_body(EV_END, &c, 0, NOW * 1000)["events"][0]["data"].get("actionInfoBlock").is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Redo acceptance 2: the start batch is 9 startup envelopes (SG's activities, in order), one
    /// event `started` and one heartbeat.
    #[test]
    fn progress_start_batch_counts() {
        let b = event_body(EV_START, &ProgressContext::new("sid"), 0, NOW * 1000);
        let ev = b["events"].as_array().unwrap();
        let of = |t: &str| ev.iter().filter(|e| e["type"] == t).count();
        assert_eq!((ev.len(), of(T_STARTUP), of(T_EVENT), of(T_HEARTBEAT)), (11, 9, 1, 1));
        let acts: Vec<&str> = ev[..9].iter().map(|e| e["data"]["startupActivity"].as_str().unwrap()).collect();
        assert_eq!(acts, ["requested", "fetched", "preparing", "masterFetched", "drmKeyFetched", "variantFetched", "variantFetched", "initialized", "ready"]);
        assert_eq!(ev[9]["data"]["playbackActivity"], "started");
        assert_eq!(ev[10]["data"]["sampleType"], "periodic");
    }

    /// Redo acceptance 3: a 202 answer is `Rejected`; the log has `rejected`, the count and the
    /// `status` of each refused event, no `eventId`.
    #[test]
    fn progress_202_logs_rejected_statuses() {
        let dir = tmp();
        let answer = json!({"failAcks": [{"eventId": "FAKEEVT-1", "status": "invalid-schema"}, {"eventId": "FAKEEVT-2", "status": "missing <field> FAKEEVT-3"}]});
        let net = Fake::new(vec![("envelope/v2", 202, answer.to_string().into_bytes())]);
        let a = account_progress(net.clone(), &dir, "https://disney.api.edge.bamgrid.com/envelope/v2?tokenState={condition}");
        let r = a.send_event(&event_body(EV_HEARTBEAT, &ProgressContext::new("sid"), 0, NOW * 1000));
        let lines = ProgressLog::default().lines(EV_HEARTBEAT, &r);
        assert_eq!(lines, [
            "[disney] progress: HTTP 202, rejected 2: invalid-schema, missingfieldFAKEEVT-3".to_string(),
            format!("[disney] progress {EV_HEARTBEAT} not sent (HTTP 202); playback continues"),
        ]);
        assert_eq!(rejected_statuses(b"[{\"eventId\":\"FAKEEVT-1\",\"status\":409}]"), ["409"]);
        assert_eq!(rejected_statuses(b"not json"), Vec::<String>::new());
        let all = lines.join("\n");
        assert!(!all.contains("FAKEEVT-1") && !all.contains("FAKEEVT-2") && !all.contains("eventId"), "{all}");
        assert_clean_log(&lines);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Redo acceptance 4: the validate diagnostic is gone: no environment variable, no validate
    /// endpoint, no validate request in a whole playback's progress.
    #[test]
    fn no_validate_diagnostic() {
        let src = include_str!("disney_play.rs");
        for gone in [concat!("NFVIEW_DSN_PROGRESS_", "VALIDATE"), concat!("validate", "_event"), concat!("validate", "_line"), concat!("\"httpEnvelope\", \"", "validate\"")] {
            assert!(!src.contains(gone), "{gone}");
        }
        let _g = WAIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (net, _) = account_flow(Some("FAKEPID-1"));
        assert!(net.seen().iter().all(|s| !s.url.contains("validate")));
    }

    /// The progress of one playback through `Progress::for_account` (start, end) on a fresh
    /// account: the requests and the log lines of the account side.
    fn account_flow(pid: Option<&str>) -> (Arc<Fake>, Arc<Account>) {
        let mut script = vec![("operationName=SubscriptionQuery", 200, fixture!("play_subscriptions.json")), ("/events", 200, Vec::new()), ("/events", 200, Vec::new())];
        if pid.is_some() {
            script.push(("/userState", 200, fixture!("play_user_state.json")));
        }
        let net = Fake::new(script);
        let dir = tmp();
        let a = account(net.clone(), &dir);
        let p = Progress::for_account(&a, full_context(&a), pid.map(str::to_string));
        p.observe(snap(1.0, false));
        p.end();
        wait_sent();
        std::fs::remove_dir_all(dir).unwrap();
        (net, a)
    }

    /// `for_account`: the subscription query before the first batch (its id in the `data`),
    /// once per program; `getUserState` once, after the end event, with the title's pid; no pid:
    /// no `getUserState` request.
    #[test]
    fn progress_account_side_requests() {
        let _g = WAIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (net, a) = account_flow(Some("FAKEPID-1"));
        assert_eq!(net.names(), ["subscription", "progress", "progress", "userstate"]);
        let seen = net.seen();
        let start: Value = serde_json::from_slice(&seen[1].body).unwrap();
        assert!(start["events"].as_array().unwrap().iter().all(|e| e["data"]["subscriptionId"] == "FAKESUB-2"));
        let end: Value = serde_json::from_slice(&seen[2].body).unwrap();
        assert_eq!(kind_of(&end), EV_END);
        assert_eq!((seen[3].method, serde_json::from_slice::<Value>(&seen[3].body).unwrap()), ("POST", json!({"pids": ["FAKEPID-1"]})));
        assert!(seen[3].url.ends_with("/explore/v1.10/userState"), "{}", seen[3].url);
        // The same account again: no second subscription query.
        assert_eq!(a.subscription_id().as_deref(), Some("FAKESUB-2"));
        assert_eq!(net.seen().len(), 4);
        let (net, _) = account_flow(None);
        assert_eq!(net.names(), ["subscription", "progress", "progress"]);
        assert_no_token(&net.seen(), &[]);
    }

    /// A failed subscription query: no `subscriptionId`, the reports go on.
    #[test]
    fn subscription_failure_keeps_reports() {
        for (status, body) in [(500u16, Vec::new()), (200, br#"{"data":{"me":{"identity":{"subscriber":{"subscriptions":[{"id":"FAKESUB-1","isEntitled":false}]}}}}}"#.to_vec())] {
            let dir = tmp();
            let net = Fake::new(vec![("operationName=SubscriptionQuery", status, body.clone())]);
            let a = account(net.clone(), &dir);
            assert_eq!(a.subscription_id(), None, "{status}");
            assert_eq!(a.subscription_id(), None);
            assert_eq!(net.names(), ["subscription"], "asked once");
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    /// Redo acceptance 5: the `progress fields` and `progress userstate` lines have `yes`, `no`
    /// and numbers only: no id, no `infoBlock`.
    #[test]
    fn progress_fields_and_userstate_lines() {
        let dir = tmp();
        let a = account(Fake::new(vec![]), &dir);
        let mut c = full_context(&a);
        c.entity_id = Some("00000000-0000-4000-8000-0000000000d1".into());
        c.action_info = Some("FAKEACTIONINFO-1".into());
        c.playback_info = Some("FAKEPLAYINFO-1".into());
        c.subscription_id = Some("FAKESUB-2".into());
        let all = c.fields_line();
        assert_eq!(all, "[disney] progress fields: entityId=yes actionInfoBlock=yes playbackInfoBlock=yes subscriptionId=yes subject sessionId=yes profileId=yes");
        let none = ProgressContext::new("sid-1").fields_line();
        assert_eq!(none, "[disney] progress fields: entityId=no actionInfoBlock=no playbackInfoBlock=no subscriptionId=no subject sessionId=no profileId=no");
        c.subject = subject(None, Some("FAKEPRF-77"));
        assert!(c.fields_line().ends_with("subject sessionId=no profileId=yes"));
        let mut lines = vec![all, none];
        // userstate: numbers, no state, errors; no pid: no request.
        let state = |body: Vec<u8>, status: u16| {
            let net = Fake::new(vec![("/userState", status, body)]);
            let l = account(net.clone(), &dir).user_state_line(Some("FAKEPID-1"));
            assert_eq!(net.names(), ["userstate"]);
            l
        };
        let ok = state(fixture!("play_user_state.json"), 200);
        assert_eq!(ok, "[disney] progress userstate: progressPercentage=23 secondsRemaining=6900");
        let arr = state(br#"{"data":{"entityStates":[{"pid":"FAKEPID-1","progress":{"progressPercentage":1.5}}]}}"#.to_vec(), 200);
        assert_eq!(arr, "[disney] progress userstate: progressPercentage=1.5 secondsRemaining=-");
        let other = state(br#"{"data":{"entityStates":{"FAKEPID-9":{"progress":{"progressPercentage":5}}}}}"#.to_vec(), 200);
        assert_eq!(other, "[disney] progress userstate: no state");
        let err = state(fixture!("error.json"), 403);
        assert!(err.starts_with("[disney] progress userstate: not read (HTTP 403, error code "), "{err}");
        let net = Fake::new(vec![]);
        let no_pid = account(net.clone(), &dir).user_state_line(None);
        assert_eq!(no_pid, "[disney] progress userstate: not read (no pid)");
        assert!(net.seen().is_empty());
        lines.extend([ok, arr, other, err, no_pid]);
        assert_no_ids(&lines);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Acceptance 1 and REQ-DSN-016: start, pause, resume, every 30 s, end; one session id.
    #[test]
    fn progress_start_pause_heartbeat_end_same_id() {
        let _g = WAIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tmp();
        let net = Fake::new((0..6).map(|_| ("/events", 200, b"{}".to_vec())).collect());
        let a = account(net.clone(), &dir);
        let acc = a.clone();
        let p = Progress::new(Arc::new(move |b: &Value| acc.send_event(b)), "sid-7".into(), ENTITY.into());
        let t = Instant::now();
        p.observe_at(Snapshot::default(), t); // no position yet: nothing
        p.observe_at(snap(0.0, false), t);
        p.observe_at(snap(10.0, false), t + Duration::from_secs(10));
        p.observe_at(snap(12.0, true), t + Duration::from_secs(12));
        p.observe_at(snap(12.0, true), t + Duration::from_secs(60)); // paused: no heartbeat
        p.observe_at(snap(12.0, false), t + Duration::from_secs(61));
        p.observe_at(snap(42.0, false), t + Duration::from_secs(91));
        p.end();
        p.end();
        p.observe_at(snap(50.0, false), t + Duration::from_secs(200));
        wait_sent();
        let seen = net.seen();
        let batches: Vec<Value> = seen.iter().map(|s| serde_json::from_slice(&s.body).unwrap()).collect();
        let kinds: Vec<&str> = batches.iter().map(kind_of).collect();
        assert_eq!(kinds, [EV_START, EV_PAUSE, EV_RESUME, EV_HEARTBEAT, EV_END]);
        let all: Vec<&Value> = batches.iter().flat_map(|b| b["events"].as_array().unwrap()).collect();
        assert!(all.iter().all(|e| e["data"]["playbackSessionId"] == "sid-7"));
        let pos: Vec<u64> = batches.iter().map(|b| b["events"].as_array().unwrap().last().unwrap()["data"]["playheadPosition"].as_u64().unwrap()).collect();
        assert_eq!(pos, [0, 12000, 12000, 42000, 42000]);
        assert_no_token(&seen, &[]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// An account whose progress `send` URL is `href`.
    fn account_progress(net: Arc<Fake>, dir: &Path, href: &str) -> Arc<Account> {
        let path = dir.join("login.json");
        disney_auth::save_tokens(&path, &Tokens { access: Secret::new(ACCESS), refresh: Secret::new(REFRESH), expires_at: NOW + 3600 }).unwrap();
        let mut cfg: Value = serde_json::from_slice(&fixture!("play_sdk_config.json")).unwrap();
        cfg["services"]["httpEnvelope"]["client"]["endpoints"]["send"] = json!({"href": href, "method": "POST", "templated": true});
        let web = WebClient { client_id: "fake-client".into(), app_version: "1.0.0".into(), api_key: Secret::new(API_KEY) };
        let net: Arc<dyn Net> = net;
        Arc::new(Account::from_parts(net, web, disney_auth::parse_endpoints(&cfg).unwrap(), PlayEndpoints::from_config(&cfg).unwrap(), &path, || NOW))
    }

    /// The `not sent` lines of `lines`.
    fn not_sent(lines: &[String]) -> usize {
        lines.iter().filter(|l| l.contains(" not sent (")).count()
    }

    /// REQ-MSV-061: no log line has a token or a signed URL part.
    fn assert_clean_log(lines: &[String]) {
        let re = regex::Regex::new("hmac=|psid=|aid=|did=|eyJ|Bearer").unwrap();
        for l in lines {
            assert!(!re.is_match(l) && !l.contains(ACCESS) && !l.contains(REFRESH) && !l.contains(API_KEY), "{l}");
            assert!(!l.contains("已停止播放"), "{l}");
        }
    }

    /// DEF-DSN-PROGRESS test 1: `{condition}` becomes `fresh`, no `{` left.
    #[test]
    fn progress_url_condition_is_fresh() {
        let href = "https://disney.api.edge.bamgrid.com/envelope/v2?tokenState={condition}";
        assert_eq!(progress_url(href), "https://disney.api.edge.bamgrid.com/envelope/v2?tokenState=fresh");
        let dir = tmp();
        let net = Fake::new(vec![("/envelope/v2?tokenState=fresh", 200, b"{}".to_vec())]);
        let a = account_progress(net.clone(), &dir, href);
        a.send_event(&json!({})).unwrap();
        let seen = net.seen();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].url, "https://disney.api.edge.bamgrid.com/envelope/v2?tokenState=fresh");
        assert!(!seen[0].url.contains('{'));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// DEF-DSN-PROGRESS test 2: a URL without `{condition}` is sent as it is.
    #[test]
    fn progress_url_without_condition_unchanged() {
        let href = "https://telemetry.example.invalid/v1/events?x={other}";
        assert_eq!(progress_url(href), href);
        let dir = tmp();
        let net = Fake::new(vec![("/events", 200, b"{}".to_vec())]);
        let a = account(net.clone(), &dir);
        a.send_event(&json!({})).unwrap();
        assert_eq!(net.seen()[0].url, "https://telemetry.example.invalid/v1/events");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// DEF-DSN-PROGRESS tests 3, 4: a 400, 401 or 503 answer is a `ProgressFailure`, not a
    /// playback error; the log says the playback continues, never "已停止播放".
    #[test]
    fn progress_http_errors_log_only() {
        for status in [400u16, 401, 503] {
            let dir = tmp();
            let net = Fake::new(vec![("envelope/v2", status, Vec::new())]);
            let a = account_progress(net.clone(), &dir, "https://disney.api.edge.bamgrid.com/envelope/v2?tokenState={condition}");
            let r = a.send_event(&event_body(EV_HEARTBEAT, &ProgressContext::new("sid"), 0, NOW * 1000));
            let e = r.as_ref().unwrap_err();
            assert_eq!(e.downcast_ref::<ProgressFailure>(), Some(&ProgressFailure::Http { status, code: "-".into() }));
            assert!(e.downcast_ref::<PlayError>().is_none(), "{status}");
            assert!(!format!("{e:#}").contains("已停止播放"));
            let lines = ProgressLog::default().lines(EV_HEARTBEAT, &r);
            assert_eq!(
                lines,
                [format!("[disney] progress: HTTP {status}, error code -"), format!("[disney] progress {EV_HEARTBEAT} not sent (HTTP {status}); playback continues")]
            );
            assert_clean_log(&lines);
            assert_no_token(&net.seen(), &lines);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    /// DEF-DSN-PROGRESS test 3: failed reports do not stop the reports or reach the player:
    /// every later event is still sent, in order.
    #[test]
    fn progress_failures_do_not_stop_reports() {
        let _g = WAIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tmp();
        let net = Fake::new(vec![("envelope/v2", 400, Vec::new()), ("envelope/v2", 401, Vec::new()), ("envelope/v2", 503, Vec::new()), ("envelope/v2", 200, Vec::new())]);
        let a = account_progress(net.clone(), &dir, "https://disney.api.edge.bamgrid.com/envelope/v2?tokenState={condition}");
        let acc = a.clone();
        let p = Progress::new(Arc::new(move |b: &Value| acc.send_event(b)), "sid-5".into(), ENTITY.into());
        let t = Instant::now();
        p.observe_at(snap(0.0, false), t);
        p.observe_at(snap(5.0, true), t + Duration::from_secs(5));
        p.observe_at(snap(5.0, false), t + Duration::from_secs(6));
        p.end();
        wait_sent();
        let kinds: Vec<&str> = net.seen().iter().map(|s| kind_of(&serde_json::from_slice::<Value>(&s.body).unwrap())).collect();
        assert_eq!(kinds, [EV_START, EV_PAUSE, EV_RESUME, EV_END]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// DEF-DSN-PROGRESS test 5: 20 failures in a row (same kind, same status) give the lines
    /// 1, 2, 3, 10 and 20; a sent event starts the count again; another status or kind has its
    /// own count.
    #[test]
    fn progress_repeated_failures_thinned() {
        let fail = |status: u16| -> Result<()> { Err(ProgressFailure::Http { status, code: "-".into() }.into()) };
        let mut log = ProgressLog::default();
        let mut all = Vec::new();
        let mut logged = Vec::new();
        for n in 1..=20u32 {
            let lines = log.lines(EV_HEARTBEAT, &fail(400));
            if not_sent(&lines) > 0 {
                logged.push(n);
            }
            all.extend(lines);
        }
        assert_eq!(logged, [1, 2, 3, 10, 20]);
        assert_eq!(not_sent(&all), 5);
        assert!(all.contains(&format!("[disney] progress {EV_HEARTBEAT} not sent (HTTP 400); playback continues (20 failures since the last sent event)")));
        assert_clean_log(&all);
        // Another status and another kind: counted on their own.
        assert_eq!(not_sent(&log.lines(EV_HEARTBEAT, &fail(503))), 1);
        assert_eq!(not_sent(&log.lines(EV_PAUSE, &fail(400))), 1);
        // A sent event: the count starts again.
        assert_eq!(log.lines(EV_HEARTBEAT, &Ok(())), [format!("[disney] progress {EV_HEARTBEAT} sent")]);
        let again: Vec<String> = (0..4).flat_map(|_| log.lines(EV_HEARTBEAT, &fail(400))).collect();
        assert_eq!(not_sent(&again), 3);
    }

    /// A network error: the error kind only, no URL query, no token (REQ-MSV-061).
    #[test]
    fn progress_network_error_kind_only() {
        struct Down;
        impl Net for Down {
            fn send(&self, _: &Request) -> Result<(u16, Vec<u8>)> {
                bail!("Transport (TimedOut) https://h/x/aid=1~did=2~psid=3~hmac=4/e?tokenState=fresh&sig=eyJabc")
            }
        }
        let dir = tmp();
        let path = dir.join("login.json");
        disney_auth::save_tokens(&path, &Tokens { access: Secret::new(ACCESS), refresh: Secret::new(REFRESH), expires_at: NOW + 3600 }).unwrap();
        let cfg: Value = serde_json::from_slice(&fixture!("play_sdk_config.json")).unwrap();
        let web = WebClient { client_id: "fake-client".into(), app_version: "1.0.0".into(), api_key: Secret::new(API_KEY) };
        let a = Account::from_parts(Arc::new(Down), web, disney_auth::parse_endpoints(&cfg).unwrap(), PlayEndpoints::from_config(&cfg).unwrap(), &path, || NOW);
        let r = a.send_event(&json!({}));
        assert!(matches!(r.as_ref().unwrap_err().downcast_ref::<ProgressFailure>(), Some(ProgressFailure::Net(_))));
        let lines = ProgressLog::default().lines(EV_START, &r);
        assert_eq!(not_sent(&lines), 1);
        assert!(lines[0].contains("not sent (network error: Transport (TimedOut)"), "{lines:?}");
        assert!(lines[0].ends_with("; playback continues"), "{lines:?}");
        assert_clean_log(&lines);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Playback that never showed a frame: no events at all; `finish` returns at once.
    #[test]
    fn progress_without_start_sends_nothing() {
        let _g = WAIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let sent = Arc::new(Mutex::new(0));
        let s2 = sent.clone();
        let p = Progress::new(Arc::new(move |_: &Value| { *s2.lock().unwrap() += 1; Ok(()) }), "sid".into(), "x".into());
        let t = Instant::now();
        p.end();
        wait_sent();
        assert!(t.elapsed() < Duration::from_secs(1));
        assert_eq!(*sent.lock().unwrap(), 0);
    }

    /// Release (research 4.3): the end event goes out, then `license released`; true.
    #[test]
    fn release_sends_the_end_event() {
        let _g = WAIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tmp();
        let net = Fake::new(vec![("/events", 200, b"{}".to_vec()), ("/events", 200, b"{}".to_vec())]);
        let a = account(net.clone(), &dir);
        let acc = a.clone();
        let progress = Progress::new(Arc::new(move |b: &Value| acc.send_event(b)), "sid-9".into(), ENTITY.into());
        progress.observe(snap(1.0, false));
        let mut l = DisneyLicense { account: a, progress };
        assert!(l.release());
        wait_sent();
        assert_eq!(net.names(), ["progress", "progress"]);
        let last: Value = serde_json::from_slice(&net.seen()[1].body).unwrap();
        assert_eq!(kind_of(&last), EV_END);
        assert_eq!(last["events"][0]["data"]["playbackSessionId"], "sid-9");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// DEF-DSN-MEDIA case 1: the `mediaPayload` body is the web client's shape (triage 5.1).
    #[test]
    fn media_request_shape() {
        let want = json!({
            "playbackId": "rid-1",
            "playback": {
                "attributes": {
                    "resolution": {"max": ["1280x720"]},
                    "protocol": "HTTPS",
                    "assetInsertionStrategies": {"point": "SGAI", "range": "SGAI"},
                    "playbackInitiationContext": "ONLINE",
                    "videoSegmentTypes": ["FMP4"],
                    "encryption": ["ctr"],
                    "codecs": {"video": ["h.264"], "audio": [{"name": "aac", "muxed": false}]},
                    "supportsPlaylistFiltering": true,
                    "iframe": false,
                },
                "tracking": {"playbackSessionId": "sid-1"},
            },
        });
        assert_eq!(Account::media_request("rid-1", "sid-1"), want);
    }

    /// DEF-DSN-MEDIA cases 2, 3: no old field names; only H.264 and AAC, no HDR, Atmos, HEVC
    /// or higher resolution (lead decision 56).
    #[test]
    fn media_request_no_old_fields_no_more_than_chrome() {
        let v = Account::media_request("rid-1", "sid-1");
        let a = &v["playback"]["attributes"];
        for k in ["assetInsertionStrategy", "videoRanges", "audioTypes", "frameRates"] {
            assert!(a.get(k).is_none(), "{k}");
        }
        assert!(a["codecs"].get("supportsMultiCodecMaster").is_none());
        assert!(v["playback"].get("adTracking").is_none() && v.get("targeting").is_none());
        assert_eq!(a["codecs"]["video"], json!(["h.264"]));
        assert_eq!(a["codecs"]["audio"], json!([{"name": "aac", "muxed": false}]));
        let text = v.to_string().to_ascii_lowercase();
        for bad in ["h.265", "hevc", "eac3", "atmos", "hdr10", "dolby_vision", "1920x1080", "3840x2160", "\"h264\""] {
            assert!(!text.contains(bad), "{bad}");
        }
    }

    /// The `mediaPayload` flow on the fake transport: (me, deeplink, media) twice.
    fn two_media_requests() -> Vec<Seen> {
        let dir = tmp();
        let net = Fake::new(vec![
            ("operationName=EntitledGraphMeQuery", 200, fixture!("play_me_no_ads.json")),
            ("/deeplink", 200, fixture!("play_deeplink.json")),
            ("/playback/ctr-regular", 200, fixture!("play_media_payload.json")),
            ("operationName=EntitledGraphMeQuery", 200, fixture!("play_me_no_ads.json")),
            ("/deeplink", 200, fixture!("play_deeplink.json")),
            ("/playback/ctr-regular", 200, fixture!("play_media_payload.json")),
        ]);
        let a = account(net.clone(), &dir);
        let t = TitleRef::Deeplink("d1".into());
        a.playback_url(&t, "sid-1").unwrap();
        a.playback_url(&t, "sid-2").unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        net.seen()
    }

    /// DEF-DSN-MEDIA case 4: the `mediaPayload` headers of the web client (triage 3.2, 5.2).
    #[test]
    fn media_request_headers() {
        let seen = two_media_requests();
        let media: Vec<&Seen> = seen.iter().filter(|s| name(&s.url) == "media").collect();
        assert_eq!(media.len(), 2);
        let m = media[0];
        assert_eq!(m.h("X-DSS-Feature-Filtering"), Some("true"), "endpoint header of the SDK config");
        assert_eq!(m.h("X-Disney-PlaybackId"), Some("fake-resource-id-1"));
        let body: Value = serde_json::from_slice(&m.body).unwrap();
        assert_eq!(m.h("X-Disney-PlaybackId"), body["playbackId"].as_str());
        assert_eq!(m.h("X-DSS-Edge-Accept"), Some("vnd.dss.edge+json; version=2"));
        let id = m.h("X-Request-ID").unwrap();
        assert!(is_uuid(id) && &id[14..15] == "4", "{id}");
        assert_eq!(m.h("X-Request-Yp-Id"), Some(disney_auth::YP_SERVICE_ID_HOME));
        assert_eq!(m.h("Accept"), Some("application/vnd.media-service+json"));
        assert_eq!(m.h("Content-Type"), Some("application/json"));
        assert_eq!(m.h("X-BAMSDK-Platform"), Some(disney_auth::PLATFORM));
        assert_eq!(m.h("X-BAMSDK-Client-ID"), Some("fake-client"));
        // Only `mediaPayload` has `X-Disney-PlaybackId` and the endpoint header.
        for s in seen.iter().filter(|s| name(&s.url) != "media") {
            assert_eq!(s.h("X-Disney-PlaybackId"), None, "{}", name(&s.url));
            assert_eq!(s.h("X-DSS-Feature-Filtering"), None, "{}", name(&s.url));
        }
        assert_no_token(&seen, &[]);
    }

    /// DEF-DSN-MEDIA case 5: each request has a new `X-Request-ID`.
    #[test]
    fn request_id_is_new_for_each_request() {
        let seen = two_media_requests();
        let media: Vec<&str> = seen.iter().filter(|s| name(&s.url) == "media").map(|s| s.h("X-Request-ID").unwrap()).collect();
        assert_ne!(media[0], media[1]);
        let mut all: Vec<&str> = seen.iter().map(|s| s.h("X-Request-ID").unwrap()).collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), seen.len());
    }

    /// Issue #188 acceptance 2: after the login (account query, getPage, getDeeplink,
    /// mediaPayload, license, progress) the home page's `X-Request-Yp-Id`; the token refresh
    /// (a login request) the login page's.
    #[test]
    fn yp_id_login_and_after_login() {
        let dir = tmp();
        let refreshed = json!({"extensions": {"sdk": {"token": {"accessToken": ACCESS, "refreshToken": REFRESH, "expiresIn": 14400, "accessTokenType": "Account"}}}});
        let net = Fake::new(vec![
            ("operationName=refreshToken", 200, refreshed.to_string().into_bytes()),
            ("operationName=EntitledGraphMeQuery", 200, fixture!("play_me_no_ads.json")),
            ("/page/", 200, page_with(json!([{"type": "playback", "deeplinkId": "d1"}]))),
            ("/deeplink", 200, fixture!("play_deeplink.json")),
            ("/playback/ctr-regular", 200, fixture!("play_media_payload.json")),
            ("obtain-license", 200, b"LICENSE".to_vec()),
            ("/events", 200, Vec::new()),
        ]);
        let a = account_with(net.clone(), &dir, NOW - 10);
        a.playback_url(&entity(), "sid").unwrap();
        a.license(b"CHALLENGE").unwrap();
        a.send_event(&json!({})).unwrap();
        let seen = net.seen();
        assert_eq!(net.names(), ["refresh", "me", "page", "deeplink", "media", "license", "progress"]);
        for s in &seen {
            let want = if name(&s.url) == "refresh" { disney_auth::YP_SERVICE_ID } else { disney_auth::YP_SERVICE_ID_HOME };
            assert_eq!(s.h("X-Request-Yp-Id"), Some(want), "{}", name(&s.url));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Issue #188 decision 6: the diagnostic line of a playback request has the operation, the
    /// status, the error code and the error field names, no other value.
    #[test]
    fn media_debug_line_names_only() {
        let v = json!({"errors": [{"message": "SECRET-TEXT", "extensions": {"code": "internal-server-error", "detail": "SECRET-DETAIL"}}]});
        let l = disney_auth::debug_error_line("mediaPayload", 500, Some(&v));
        assert_eq!(l, "[disney debug] op=mediaPayload status=500 error=internal-server-error error_fields=extensions,message error_ext_fields=code,detail");
        assert!(!l.contains("SECRET"));
        assert_eq!(disney_auth::debug_error_line("mediaPayload", 200, None), "[disney debug] op=mediaPayload status=200 error=- error_fields=- error_ext_fields=-");
    }

    /// One scripted answer of `Fake`: part of the URL, status, body.
    type Answer = (&'static str, u16, Vec<u8>);

    /// The login data file: its bytes and its modification time.
    fn login_state(dir: &Path) -> (Vec<u8>, std::time::SystemTime) {
        let p = dir.join("login.json");
        (std::fs::read(&p).unwrap(), std::fs::metadata(&p).unwrap().modified().unwrap())
    }

    /// TD-DSN-PLAY-NITS acceptance 1 (PR #155 review nit 3): HTTP 429 of the token refresh,
    /// the account query, `getDeeplink`, `mediaPayload` and the license is "service not
    /// available now", never "login expired"; the login data file keeps its content and its
    /// modification time.
    #[test]
    fn http_429_is_unavailable_and_keeps_the_login() {
        let me = || ("operationName=EntitledGraphMeQuery", 200, fixture!("play_me_no_ads.json"));
        let deeplink = || ("/deeplink", 200, fixture!("play_deeplink.json"));
        let auth_code = br#"{"errors":[{"message":"x","extensions":{"code":"token.rate-limited"}}]}"#.to_vec();
        let bodies = [Vec::new(), b"{}".to_vec(), b"<html>slow down</html>".to_vec(), auth_code];
        let t = TitleRef::Deeplink("d1".into());
        for body in bodies {
            let cases: Vec<(&str, Vec<Answer>, u64)> = vec![
                ("refresh", vec![("operationName=refreshToken", 429, body.clone())], NOW - 10),
                ("me", vec![("operationName=EntitledGraphMeQuery", 429, body.clone())], NOW + 3600),
                ("deeplink", vec![me(), ("/deeplink", 429, body.clone())], NOW + 3600),
                ("media", vec![me(), deeplink(), ("/playback/ctr-regular", 429, body.clone())], NOW + 3600),
            ];
            for (what, script, expires) in cases {
                let dir = tmp();
                let net = Fake::new(script);
                let a = account_with(net.clone(), &dir, expires);
                let before = login_state(&dir);
                let e = a.playback_url(&t, "sid").unwrap_err();
                assert_eq!(e.downcast_ref::<PlayError>(), Some(&PlayError::Unavailable), "{what} {}", String::from_utf8_lossy(&body));
                assert_eq!(format!("{e:#}"), "服務暫時無法使用，已停止播放。請稍後再重新播放。");
                assert_eq!(net.names().last().map(String::as_str), Some(what));
                assert_eq!(login_state(&dir), before, "{what}: login data changed");
                std::fs::remove_dir_all(dir).unwrap();
            }
            let dir = tmp();
            let net = Fake::new(vec![("obtain-license", 429, body.clone())]);
            let a = account(net.clone(), &dir);
            let before = login_state(&dir);
            let e = a.license(b"c").unwrap_err();
            assert_eq!(e.downcast_ref::<PlayError>(), Some(&PlayError::Unavailable), "license");
            assert_eq!(login_state(&dir), before, "license: login data changed");
            std::fs::remove_dir_all(dir).unwrap();
        }
        // The login errors stay: 401 and a refused refresh are "login expired".
        assert_eq!(classify(401, b""), Some(PlayError::Auth));
        assert_eq!(classify(429, &fixture!("play_error_auth.json")), Some(PlayError::Unavailable));
        let dir = tmp();
        let refused = br#"{"errors":[{"message":"x","extensions":{"code":"refresh.token.invalid"}}]}"#.to_vec();
        let net = Fake::new(vec![("operationName=refreshToken", 400, refused)]);
        let e = account_with(net, &dir, NOW - 10).playback_url(&t, "sid").unwrap_err();
        assert_eq!(e.downcast_ref::<PlayError>(), Some(&PlayError::Auth));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The tests that end progress reports: one at a time (`ENDED` is one list for the program).
    static WAIT_LOCK: Mutex<()> = Mutex::new(());

    /// TD-DSN-PLAY-NITS (nit 1): the release does not wait for a slow end event; `wait_sent`
    /// waits for it, at most `FINISH_WAIT` in all, and the event goes out.
    #[test]
    fn release_does_not_wait_wait_sent_does() {
        let _g = WAIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let sent = Arc::new(Mutex::new(Vec::new()));
        let s2 = sent.clone();
        let send: EventSender = Arc::new(move |b: &Value| {
            std::thread::sleep(Duration::from_millis(400));
            s2.lock().unwrap().push(kind_of(b).to_string());
            Ok(())
        });
        let progress = Progress::new(send, "sid".into(), "x".into());
        progress.observe(snap(1.0, false));
        let dir = tmp();
        let mut l = DisneyLicense { account: account(Fake::new(vec![]), &dir), progress };
        let t = Instant::now();
        assert!(l.release());
        assert!(t.elapsed() < Duration::from_millis(100), "release waited {:?}", t.elapsed());
        wait_sent();
        // No lower bound: START is already being sent before `t` starts, so the
        // two sleeps do not always add up to 700 ms after `t`. That `wait_sent`
        // waited is proven by the next line: END is already sent when it returns.
        assert!(t.elapsed() < FINISH_WAIT, "{:?}", t.elapsed());
        assert_eq!(*sent.lock().unwrap(), [EV_START, EV_END]);
        // Nothing left: returns at once.
        let t = Instant::now();
        wait_sent();
        assert!(t.elapsed() < Duration::from_millis(50));
        // A sender slower than `FINISH_WAIT`: the wait stops at `FINISH_WAIT`.
        let slow: EventSender = Arc::new(|_: &Value| {
            std::thread::sleep(Duration::from_secs(5));
            Ok(())
        });
        let p = Progress::new(slow, "sid".into(), "x".into());
        p.observe(snap(1.0, false));
        p.end();
        let t = Instant::now();
        wait_sent();
        let e = t.elapsed();
        assert!(e >= FINISH_WAIT - Duration::from_millis(50) && e < FINISH_WAIT + Duration::from_secs(1), "{e:?}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn fake_progress_delay_values() {
        assert_eq!(parse_delay(Some("3000")), Some(Duration::from_secs(3)));
        assert_eq!(parse_delay(Some(" 0 ")), Some(Duration::ZERO));
        assert_eq!(parse_delay(Some("3s")), None);
        assert_eq!(parse_delay(None), None);
    }

    #[test]
    fn uuid_v4_form() {
        let u = new_uuid();
        assert!(is_uuid(&u), "{u}");
        assert_eq!(&u[14..15], "4");
        assert_ne!(u, new_uuid());
    }
}
