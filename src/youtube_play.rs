//! YouTube playback control plane (Y-PLAY, REQ-YT-020, 021, 026, 027, 028).
//!
//! Steps of [`prepare`] (`docs/youtube/spec.md` section 5):
//! 1. Read the cookie file. No cookie: stop, no request.
//! 2. Run the helper `omniplay-ytbg` once ([`crate::youtube_bg`]): PO token, `INNERTUBE_CONTEXT`
//!    and the engine's User-Agent. Every later request uses that User-Agent (REQ-YT-020, 021).
//! 3. Load `base.js` from the `PLAYER_JS_URL` path the helper returns (cached in the user cache directory, never in the repo) for
//!    `signatureTimestamp` and the `n` transform ([`crate::youtube_jsc`]).
//! 4. `POST /youtubei/v1/player` with the helper's context and the PO token. `playabilityStatus`
//!    other than `OK`: stop with the service's reason.
//! 5. `adPlacements` with a real or unknown ad item: stop before any SABR request (REQ-YT-028, until Y-ADS-PLAY).
//!    With pre-roll ads: the SABR stream of each ad comes from its
//!    `playerVars`, without a request (decision 230). An ad without one stops.
//!    When the media server asks for a new `player` response (`RELOAD_PLAYER_RESPONSE`), the
//!    `Reload` of the playback repeats steps 4 to 6 with its token (decision 226).
//!    A mid-roll break is asked for during the video; [`Midrolls`] gives its ads as stages and the
//!    video that goes on after them (decision 239).
//! 6. Pick the formats ([`select_formats`]) and transform `n` in `serverAbrStreamingUrl`.
//!
//! The SABR loop (media plane) is [`crate::youtube_media`]. [`open`] joins both into an engine
//! `Source`. Playback statistics ([`Stats`], sent by [`StatsReporter`]) follow `playbackTracking`
//! with the engine's real position and state.
//!
//! The only client is the web client: no other client name exists in this module. Logs carry
//! cookie names and count, token length and `ttl_s`; URLs go through
//! [`crate::seek_index::url_for_log`]. `Debug` of every secret holder hides the values.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, mpsc};
use std::time::{Duration, Instant};

use rand::Rng;
use regex::Regex;
use serde_json::{Value, json};

use crate::nfsource::{AudioSource, LicenseProvider, Source, Track};
use crate::playreport::Snapshot;
use crate::seek_index::url_for_log;
use crate::youtube_bg::{self, Cookie};
use crate::youtube_jsc::{self, Solver};
use crate::youtube_media::{AdAdder, AdStream, LiveStatus, Reloaded, SabrConfig, SabrMedia};
use crate::youtube_ads::{Ad, AdBreak, AdRun, BreakVerdict, Breaks, MidrollGate, PingSender};
use crate::youtube_sabr::{ClientInfo, FormatId, ReloadToken};

/// Text for `adPlacements` with a real or unknown ad (REQ-YT-028). A forecast only plays.
pub const ADS_MSG: &str = "這部影片有廣告，播放器還不支援廣告";
/// itag of the ads' audio format the player decodes: AAC (decision 215, no Opus).
const AD_AUDIO_ITAG: u32 = 140;
/// Text for a video without H.264 and AAC formats.
pub const NO_FORMAT_MSG: &str = "這部影片沒有播放器支援的格式";
/// Text for a `player` answer that asks for a login (`LOGIN_REQUIRED`, REQ-YT-095): playback stops.
pub const NOT_LOGGED_IN_MSG: &str = "YouTube 要求登入才能播放這部影片，可以先執行 omniplay login youtube";
/// Text for a video that is for members of the channel only (REQ-YT-194).
pub const MEMBERS_ONLY_MSG: &str = "這是頻道會員專屬的影片，加入會員後才能看。";
/// Text for a live stream that has encryption (REQ-YT-221 (e4)).
pub const LIVE_ENCRYPTED_MSG: &str = "這部直播有加密，播放器還不支援加密的直播";
/// Text for a missing or failing helper.
pub const NO_HELPER_MSG: &str = "YouTube 元件沒有安裝";
/// Text for protocol parse failures (decision 68 L5).
pub const PROTOCOL_MSG: &str = youtube_jsc::ProtocolChanged::USER_MESSAGE;

const ORIGIN: &str = "https://www.youtube.com";
const PLAYER_URL: &str = "https://www.youtube.com/youtubei/v1/player?prettyPrint=false";
const AD_BREAK_URL: &str = "https://www.youtube.com/youtubei/v1/player/ad_break?prettyPrint=false";
/// Highest video height when the caller sets no limit.
pub const DEFAULT_MAX_HEIGHT: u32 = 1080;
/// The web client's numeric name for the `X-Youtube-Client-Name` header.
const WEB_CLIENT_ID: &str = "1";
/// Reported to the web client rule: the only `clientName` accepted in the helper's context.
pub(crate) const WEB_CLIENT_NAME: &str = "WEB";

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// The video id is not 11 characters of `A-Za-z0-9_-`.
    BadVideoId,
    /// No cookie file, or no cookie in it.
    NotLoggedIn,
    /// The helper could not run.
    Helper(youtube_bg::Error),
    /// An HTTP request failed. The text has a status code or an error kind, never a URL.
    Http(String),
    /// `playabilityStatus` is not `OK`. `reason` is the service's text for the user.
    Playability { status: String, reason: String },
    /// The video is for members of the channel only (REQ-YT-194). Not tried again.
    MembersOnly,
    /// A field of a service response is missing or has the wrong type.
    Protocol(&'static str),
    /// The `n` transform or `base.js` parse failed.
    Js(youtube_jsc::ProtocolChanged),
    /// `adPlacements` is not empty (REQ-YT-028).
    Ads,
    /// No H.264 video or no AAC audio format.
    NoFormat,
    /// A cache file could not be written.
    Cache(String),
    /// The media connection could not start.
    Media(String),
    /// The video is at a mid-roll break whose ads cannot be played (decision 242).
    Midroll,
    /// A live stream with a `drmFamilies` field (REQ-YT-221 (e4)).
    LiveEncrypted,
    /// A new `player` response of a live stream says it is not live any more.
    NotLive,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::BadVideoId => f.write_str("不是影片 id（11 個字元，只有英數字、- 與 _）"),
            Error::NotLoggedIn => f.write_str(NOT_LOGGED_IN_MSG),
            Error::Helper(youtube_bg::Error::Spawn(_)) => f.write_str(NO_HELPER_MSG),
            Error::Helper(e) => write!(f, "YouTube 元件失敗：{e}"),
            Error::Http(e) => write!(f, "YouTube 請求失敗：{e}"),
            Error::Playability { status, reason } if reason.is_empty() => write!(f, "這部影片不能播放（{status}）"),
            Error::Playability { reason, .. } => write!(f, "這部影片不能播放：{reason}"),
            Error::MembersOnly => f.write_str(MEMBERS_ONLY_MSG),
            Error::Protocol(field) => write!(f, "{PROTOCOL_MSG}（{field}）"),
            Error::Js(_) => f.write_str(PROTOCOL_MSG),
            Error::Ads => f.write_str(ADS_MSG),
            Error::NoFormat => f.write_str(NO_FORMAT_MSG),
            Error::Cache(e) => write!(f, "無法寫入快取：{e}"),
            Error::Media(e) => write!(f, "無法開始播放：{e}"),
            Error::Midroll => f.write_str(crate::youtube_ads::MIDROLL_MSG),
            Error::LiveEncrypted => f.write_str(LIVE_ENCRYPTED_MSG),
            Error::NotLive => f.write_str("這部直播已經結束"),
        }
    }
}

impl std::error::Error for Error {}

impl From<youtube_bg::Error> for Error {
    fn from(e: youtube_bg::Error) -> Self {
        Error::Helper(e)
    }
}

impl From<youtube_jsc::ProtocolChanged> for Error {
    fn from(e: youtube_jsc::ProtocolChanged) -> Self {
        Error::Js(e)
    }
}

// ---------------------------------------------------------------------------
// HTTP seam
// ---------------------------------------------------------------------------

/// One HTTP call. Tests replace it with a fake that records the requests.
pub trait Http {
    /// Returns the response body as text. A non-2xx status is an [`Error::Http`].
    fn request(&self, method: &str, url: &str, headers: &[(String, String)], body: Option<&str>) -> Result<String, Error>;
}

/// The production implementation on `ureq`.
pub struct UreqHttp {
    agent: ureq::Agent,
}

impl UreqHttp {
    pub fn new() -> Self {
        UreqHttp {
            agent: ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(10))
                .timeout_read(Duration::from_secs(30))
                .build(),
        }
    }
}

impl Default for UreqHttp {
    fn default() -> Self {
        Self::new()
    }
}

impl Http for UreqHttp {
    fn request(&self, method: &str, url: &str, headers: &[(String, String)], body: Option<&str>) -> Result<String, Error> {
        let mut req = self.agent.request(method, url);
        for (k, v) in headers {
            req = req.set(k, v);
        }
        let res = match body {
            Some(b) => req.send_string(b),
            None => req.call(),
        };
        let res = res.map_err(|e| Error::Http(crate::seek_index::http_error(e).to_string()))?;
        res.into_string().map_err(|e| Error::Http(crate::seek_index::read_error(&e)))
    }
}

// ---------------------------------------------------------------------------
// Client identity
// ---------------------------------------------------------------------------

/// What every request needs: the engine's User-Agent, the cookie header and the helper's context.
#[derive(Clone)]
pub struct Client {
    user_agent: String,
    cookie_header: String,
    context: Value,
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Client {{ user_agent: <{} bytes>, cookie_header: <{} bytes>, context: <{}> }}", self.user_agent.len(), self.cookie_header.len(), self.context_kind())
    }
}

impl Client {
    pub fn new(user_agent: &str, cookies: &[Cookie], context: &Value) -> Result<Client, Error> {
        let name = context.pointer("/client/clientName").and_then(Value::as_str);
        if name != Some(WEB_CLIENT_NAME) {
            return Err(Error::Protocol("INNERTUBE_CONTEXT.client.clientName"));
        }
        Ok(Client {
            user_agent: user_agent.to_string(),
            cookie_header: cookies.iter().map(|c| format!("{}={}", c.name, c.value)).collect::<Vec<_>>().join("; "),
            context: context.clone(),
        })
    }

    /// Headers of a plain GET (the subtitle download): identity and cookie, as the `player` request.
    pub fn page_headers(&self, url: &str) -> Vec<(String, String)> {
        self.headers(url, false, now_s())
    }

    fn context_kind(&self) -> &'static str {
        if self.context.is_object() { "object" } else { "other" }
    }

    /// Headers of a non-innertube request to `url` (a ping): identity and, for `youtube.com`, the cookie.
    pub(crate) fn request_headers(&self, url: &str) -> Vec<(String, String)> {
        self.headers(url, false, now_s())
    }

    /// The engine's User-Agent: the only one this module sends (REQ-YT-020).
    pub fn user_agent(&self) -> &str {
        &self.user_agent
    }

    /// Headers for a request to `youtube.com`: identity, cookie, and (for innertube) the
    /// `SAPISIDHASH` authorization the web client sends.
    fn headers(&self, url: &str, innertube: bool, now_s: u64) -> Vec<(String, String)> {
        let mut h = vec![("User-Agent".to_string(), self.user_agent.clone())];
        if !is_youtube(url) {
            return h;
        }
        if !self.cookie_header.is_empty() {
            h.push(("Cookie".into(), self.cookie_header.clone()));
        }
        let version = self.context.pointer("/client/clientVersion").and_then(Value::as_str);
        if innertube {
            // The one header maker, shared with the catalog: `SAPISIDHASH`, `SAPISID1PHASH`, `SAPISID3PHASH`.
            let visitor = self.context.pointer("/client/visitorData").and_then(Value::as_str);
            let cookie = (!self.cookie_header.is_empty()).then_some(self.cookie_header.as_str());
            let (ident, _) = crate::youtube_catalog::identity(version.unwrap_or(""), visitor, cookie, now_s);
            h.extend(ident.into_iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.to_string(), v)));
        } else {
            h.push(("Origin".into(), ORIGIN.into()));
            h.push(("X-Youtube-Client-Name".into(), WEB_CLIENT_ID.into()));
            if let Some(v) = version {
                h.push(("X-Youtube-Client-Version".into(), v.into()));
            }
        }
        h
    }
}

fn is_youtube(url: &str) -> bool {
    url::Url::parse(url).ok().and_then(|u| u.host_str().map(|h| h == "www.youtube.com" || h == "youtube.com")).unwrap_or(false)
}

fn now_s() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Cookies
// ---------------------------------------------------------------------------

/// Reads the cookie file written by `omniplay login youtube` (a `Cookie` header value).
/// Missing file or no cookie: [`Error::NotLoggedIn`]. Values stay in memory only.
pub fn load_cookies(path: &Path) -> Result<Vec<Cookie>, Error> {
    let text = std::fs::read_to_string(path).map_err(|_| Error::NotLoggedIn)?;
    let cookies = parse_cookie_header(&text);
    if cookies.is_empty() { Err(Error::NotLoggedIn) } else { Ok(cookies) }
}

/// [`load_cookies`] for playback: no file or no cookie is the anonymous mode (REQ-YT-095), an
/// empty list. The helper then gets no cookie and the `player` request has no `Cookie` header.
/// A cookie whose refresh failed (`youtube_login::is_dead`) is not sent either (REQ-YT-094/095),
/// nor is one without the login name (`youtube_login::usable`, REQ-YT-251).
pub fn load_cookies_or_anon(path: &Path) -> Vec<Cookie> {
    if let Ok(text) = std::fs::read_to_string(path) {
        let text = text.trim();
        if crate::youtube_login::is_dead(text) {
            eprintln!("[youtube] play cookie=dead mode=anon");
            return Vec::new();
        }
        if !text.is_empty() && !crate::youtube_login::usable_or_log(text) {
            eprintln!("[youtube] play cookie=incomplete mode=anon");
            return Vec::new();
        }
    }
    load_cookies(path).unwrap_or_default()
}

/// `a=b; c=d` into cookies for `.youtube.com`.
pub fn parse_cookie_header(header: &str) -> Vec<Cookie> {
    header
        .trim()
        .split(';')
        .filter_map(|p| p.split_once('='))
        .map(|(n, v)| (n.trim(), v.trim()))
        .filter(|(n, _)| !n.is_empty())
        .map(|(n, v)| Cookie {
            name: n.to_string(),
            value: v.to_string(),
            domain: ".youtube.com".into(),
            path: "/".into(),
            secure: true,
            http_only: false,
            expires: None,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Format selection
// ---------------------------------------------------------------------------

/// One chosen stream format. `last_modified` and `xtags` identify the format in SABR requests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selected {
    pub itag: u32,
    pub mime_type: String,
    /// Full codec string, for example `avc1.640028` or `mp4a.40.2`.
    pub codec: String,
    /// Video only; 0 for audio.
    pub height: u32,
    pub bitrate: u64,
    pub last_modified: Option<u64>,
    pub xtags: Option<String>,
}

/// The pair for playback: H.264 or AV1 video and AAC audio.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    pub video: Selected,
    pub audio: Selected,
    /// The video formats the user may pick (REQ-YT-091): one per height up to the limit, highest
    /// first, the same choice as `video` at each height. The first is `video`.
    pub qualities: Vec<Selected>,
}

/// An AAC format of the default language track, not a DRC variant.
fn default_aac(f: &Value, s: &Selected) -> bool {
    // Dubbed tracks and DRC variants are not the default track.
    s.mime_type.starts_with("audio/mp4")
        && s.codec == "mp4a.40.2"
        && f.get("isDrc").and_then(Value::as_bool) != Some(true)
        && f.pointer("/audioTrack/audioIsDefault").and_then(Value::as_bool) != Some(false)
}

/// MP4 video up to `max_height` and MP4 `mp4a.40.2` audio (highest bitrate, the default language
/// track). Video: the highest height first; at one height H.264 (`avc1`) before AV1 (`av01`, 8 bit,
/// SDR, only when libav has an AV1 decoder), then the higher bitrate. No VP9, no 10 bit, no HDR,
/// no format with a DRM signal (decision 59, 207). Without both kinds: [`Error::NoFormat`].
pub fn select_formats(adaptive: &[Value], max_height: u32) -> Result<Selection, Error> {
    select_formats_with(adaptive, max_height, crate::ffdec::av1_available())
}

/// `true` for an `av01` codec string of 8 bit depth (`av01.P.LLT.DD`).
fn av1_8bit(codec: &str) -> bool {
    codec.split('.').nth(3) == Some("08")
}

/// SDR when there is no `colorInfo`, or its transfer is BT.709 (or not given).
fn is_sdr(f: &Value) -> bool {
    f.pointer("/colorInfo/transferCharacteristics").and_then(Value::as_str).is_none_or(|t| t.contains("BT709"))
}

/// [`select_formats`] with the AV1 decoder switch given (`av1_ok`).
pub fn select_formats_with(adaptive: &[Value], max_height: u32, av1_ok: bool) -> Result<Selection, Error> {
    let mut video: Option<Selected> = None;
    let mut audio: Option<Selected> = None;
    let mut qualities: Vec<Selected> = Vec::new();
    let rank = |s: &Selected| (s.height, s.codec.starts_with("avc1."), s.bitrate);
    for f in adaptive {
        let Some(s) = parse_format(f) else { continue };
        let v_ok = s.mime_type.starts_with("video/mp4")
            && (s.codec.starts_with("avc1.") || (av1_ok && s.codec.starts_with("av01.") && av1_8bit(&s.codec) && is_sdr(f)))
            && f.get("drmFamilies").is_none();
        if v_ok {
            if s.height == 0 || s.height > max_height {
                continue;
            }
            match qualities.iter_mut().find(|q| q.height == s.height) {
                Some(q) if rank(&s) > rank(q) => *q = s.clone(),
                Some(_) => {}
                None => qualities.push(s.clone()),
            }
            if video.as_ref().is_none_or(|b| rank(&s) > rank(b)) {
                video = Some(s);
            }
        } else if default_aac(f, &s) && audio.as_ref().is_none_or(|b| s.bitrate > b.bitrate) {
            audio = Some(s);
        }
    }
    match (video, audio) {
        (Some(video), Some(audio)) => {
            qualities.sort_by_key(|q| std::cmp::Reverse(q.height));
            Ok(Selection { video, audio, qualities })
        }
        _ => Err(Error::NoFormat),
    }
}

static MIME_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^([a-z]+/[a-z0-9]+)\s*;\s*codecs="([^",]+)"$"#).unwrap());

fn parse_format(f: &Value) -> Option<Selected> {
    let mime = f.get("mimeType")?.as_str()?;
    let c = MIME_RE.captures(mime)?;
    Some(Selected {
        itag: u32::try_from(f.get("itag")?.as_u64()?).ok()?,
        mime_type: c[1].to_string(),
        codec: c[2].to_string(),
        height: f.get("height").and_then(Value::as_u64).and_then(|h| u32::try_from(h).ok()).unwrap_or(0),
        bitrate: f.get("bitrate").and_then(Value::as_u64).unwrap_or(0),
        last_modified: f.get("lastModified").and_then(|v| v.as_str().and_then(|s| s.parse().ok()).or_else(|| v.as_u64())),
        xtags: f.get("xtags").and_then(Value::as_str).map(str::to_string),
    })
}

// ---------------------------------------------------------------------------
// player response
// ---------------------------------------------------------------------------

/// `playbackTracking` URLs. Both are optional: without them no statistics are sent.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Tracking {
    pub playback_url: Option<String>,
    pub watchtime_url: Option<String>,
}

impl fmt::Debug for Tracking {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Tracking {{ playback: {}, watchtime: {} }}", self.playback_url.is_some(), self.watchtime_url.is_some())
    }
}

/// What the `player` response gives.
pub struct PlayerInfo {
    pub selection: Selection,
    /// `serverAbrStreamingUrl` before the `n` transform.
    pub sabr_url: String,
    pub tracking: Tracking,
    /// `videoPlaybackUstreamerConfig`, decoded: SABR requests carry it unchanged.
    pub ustreamer_config: Vec<u8>,
    /// `videoDetails.lengthSeconds`; 0 when the response has none.
    pub length_s: f64,
    /// The pre-roll ads to play (Y-ADS-PLAY). Empty when the video has none.
    pub ads: Vec<Ad>,
    /// Where `ad_break` is asked for.
    pub breaks: Breaks,
    /// `videoDetails.isLive` is true. `isLiveContent` says nothing: an ended stream has it too.
    pub live: bool,
}

/// The pre-roll ads play (Y-ADS-PLAY 2b: the control bar of the ads is merged, so the variable
/// is gone). `Config::ads` stays so that tests can run the path that stops at a real ad.
pub fn ads_enabled() -> bool {
    true
}

/// Bytes of a base64 text, URL-safe or standard alphabet, with or without padding.
fn decode_b64(text: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    use base64::alphabet::URL_SAFE;
    use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
    const LENIENT: GeneralPurpose =
        GeneralPurpose::new(&URL_SAFE, GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent).with_decode_allow_trailing_bits(true));
    let t: String = text.chars().map(|c| match c {
        '+' => '-',
        '/' => '_',
        c => c,
    }).collect();
    LENIENT.decode(t).ok().filter(|b| !b.is_empty())
}

/// `videoPlaybackUstreamerConfig` of a `player` response, decoded.
pub(crate) fn ustreamer_config(player: &Value) -> Option<Vec<u8>> {
    player.pointer("/playerConfig/mediaCommonConfig/mediaUstreamerRequestConfig/videoPlaybackUstreamerConfig").and_then(Value::as_str).and_then(decode_b64)
}

fn is_live(player: &Value) -> bool {
    player.pointer("/videoDetails/isLive").and_then(Value::as_bool) == Some(true)
}

/// `streamingData` or one of its formats has `drmFamilies`.
fn has_drm(streaming_data: Option<&Value>) -> bool {
    let Some(sd) = streaming_data else { return false };
    let formats = ["adaptiveFormats", "formats"].iter().filter_map(|k| sd.get(k).and_then(Value::as_array)).flatten();
    std::iter::once(sd).chain(formats).any(|f| f.get("drmFamilies").is_some())
}

/// What a repeated `player` response says about the live stream `video_id`. Only `isLive` is read,
/// and only from a playable response about this video.
fn live_status(resp: &str, video_id: &str) -> LiveStatus {
    let Ok(v) = serde_json::from_str::<Value>(resp) else { return LiveStatus::Failed };
    let playable = v.pointer("/playabilityStatus/status").and_then(Value::as_str) == Some("OK");
    if !playable || v.pointer("/videoDetails/videoId").and_then(Value::as_str) != Some(video_id) {
        LiveStatus::Failed
    } else if is_live(&v) {
        LiveStatus::Live
    } else {
        LiveStatus::Ended
    }
}

/// Reads a `player` response: playability, ads, streaming data. Checks in this order, so an ad
/// video stops before anything about streaming is read.
pub fn parse_player(resp: &str, max_height: u32) -> Result<PlayerInfo, Error> {
    parse_player_with(resp, max_height, |_| {})
}

/// How many `adPlacements` items are a forecast only, a real ad, a break position, or not known.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AdCounts {
    pub forecast_only: usize,
    pub real: usize,
    /// `adBreakServiceRenderer`: `ad_break` tells whether an ad plays there.
    pub breaks: usize,
    pub unknown: usize,
}

fn has_key(v: &Value, key: &str) -> bool {
    match v {
        Value::Object(m) => m.contains_key(key) || m.values().any(|x| has_key(x, key)),
        Value::Array(a) => a.iter().any(|x| has_key(x, key)),
        _ => false,
    }
}

/// Sorts the `adPlacements` items. A real ad (`instreamVideoAdRenderer`, `adSlotRenderer`) wins.
/// Only `clientForecastingAdRenderer` is a forecast; `adBreakServiceRenderer` is a position. Anything else counts as unknown, which
/// stops like a real ad: better to stop than to skip an ad and play the video.
pub fn count_ads(items: &[Value]) -> AdCounts {
    let mut c = AdCounts::default();
    for it in items {
        if has_key(it, "instreamVideoAdRenderer") || has_key(it, "adSlotRenderer") {
            c.real += 1;
        } else if has_key(it, "clientForecastingAdRenderer") {
            c.forecast_only += 1;
        } else if has_key(it, "adBreakServiceRenderer") {
            c.breaks += 1;
        } else {
            c.unknown += 1;
        }
    }
    c
}

/// The pre-roll ads of `pl`. An item that is not known stops, and with `real` (the response has a
/// real ad) an ad that cannot be played stops too, and so does a break that cannot be asked for:
/// no ad is left out. Logs why, names only.
fn playable_ads(pl: crate::youtube_ads::Placements, real: bool, log: fn(&str)) -> Result<Vec<Ad>, Error> {
    for why in &pl.no_stream {
        log(&format!("ads stop: {why}"));
    }
    for line in &pl.moved {
        log(line);
    }
    let not_known = (!pl.not_known.is_empty()).then(|| format!("not known: {}", pl.not_known.join(", ")));
    let reason = pl.bad_break.clone().or(not_known).or_else(|| pl.stop_reason().filter(|_| real));
    if let Some(r) = reason {
        log(&format!("ads stop: {r}"));
        // The slots are logged on a stop too: they may tell why no ad was found.
        log_not_listed(&pl, log);
        return Err(Error::Ads);
    }
    log_not_listed(&pl, log);
    Ok(pl.preroll)
}

fn log_not_listed(pl: &crate::youtube_ads::Placements, log: fn(&str)) {
    for names in &pl.beside_ad {
        log(&format!("ad item has unknown renderers beside the ad: {names}"));
    }
    for (i, names) in pl.without_video.iter().enumerate() {
        log(&format!("ad{} not listed: the item has no video id ({names})", pl.preroll.len() + i + 1));
    }
}

/// [`parse_player`] that logs the ad counts (numbers only).
pub fn parse_player_with(resp: &str, max_height: u32, log: fn(&str)) -> Result<PlayerInfo, Error> {
    parse_player_ads(resp, max_height, log, ads_enabled())
}

/// [`parse_player_with`] with the ad switch given: `ads_on` lets a break of playable pre-roll
/// ads through (Y-ADS-PLAY 2a); without it a real ad stops (REQ-YT-028).
pub fn parse_player_ads(resp: &str, max_height: u32, log: fn(&str), ads_on: bool) -> Result<PlayerInfo, Error> {
    let v: Value = serde_json::from_str(resp).map_err(|_| Error::Protocol("player response"))?;
    let status = v.pointer("/playabilityStatus/status").and_then(Value::as_str).ok_or(Error::Protocol("playabilityStatus.status"))?;
    if status == "LOGIN_REQUIRED" {
        log("service=youtube logged_out=1 status=LOGIN_REQUIRED");
        return Err(Error::NotLoggedIn);
    }
    if status == "OK" && crate::youtube_catalog::signed_out(&v) {
        // Playback goes on (the web page plays logged out too, REQ-YT-094); the signal is logged and the update runs in the background.
        log("service=youtube logged_out=1 status=OK");
        // The same one-try refresher as the browse window; playback does not wait for it.
        #[cfg(not(test))]
        std::thread::spawn(|| {
            let _ = crate::youtube_login::refresh_once();
        });
    }
    let offer = v.pointer("/playabilityStatus/errorScreen/playerLegacyDesktopYpcOfferRenderer/offerId").and_then(Value::as_str);
    if status == "UNPLAYABLE" && offer == Some("sponsors_only_video") {
        return Err(Error::MembersOnly);
    }
    if status != "OK" {
        let reason = v.pointer("/playabilityStatus/reason").and_then(Value::as_str).unwrap_or("");
        return Err(Error::Playability { status: status.to_string(), reason: reason.to_string() });
    }
    let mut ads = Vec::new();
    // `adPlacements` and `adSlots` are read the same way as `parse_placements` reads them.
    let mut items: Vec<Value> = Vec::new();
    for key in ["adPlacements", "adSlots"] {
        match v.get(key) {
            None | Some(Value::Null) => {}
            Some(Value::Array(a)) => items.extend(a.iter().cloned()),
            Some(_) => return Err(Error::Protocol(if key == "adSlots" { "adSlots" } else { "adPlacements" })),
        }
    }
    let live = is_live(&v);
    if live {
        // Before the formats are picked: `select_formats` only leaves out the encrypted video
        // formats.
        if has_drm(v.get("streamingData")) {
            return Err(Error::LiveEncrypted);
        }
        // Version 1 plays a live stream without any ad item, also a forecast (lead).
        if !items.is_empty() {
            log(&format!("ads stop: live stream with {} ad item(s)", items.len()));
            return Err(Error::Ads);
        }
    }
    let mut breaks = Breaks::default();
    if !items.is_empty() {
        let c = count_ads(&items);
        let pl = crate::youtube_ads::parse_placements(&v, ads_on.then_some(max_height));
        if ads_on {
            log(&format!("ads forecast_only={} real={} breaks={} unknown={}", c.forecast_only, c.real, c.breaks, c.unknown));
            breaks = pl.breaks.clone();
            ads = playable_ads(pl, c.real > 0, log)?;
        } else {
            // Without the switch a break position stops as an unknown item.
            let unknown = c.unknown + c.breaks;
            log(&format!("ads forecast_only={} real={} unknown={unknown}", c.forecast_only, c.real));
            if c.real + unknown > 0 {
                if let Some(r) = pl.stop_reason() {
                    log(&format!("ads stop: {r}"));
                }
                return Err(Error::Ads);
            }
        }
    }
    let sd = v.get("streamingData").filter(|s| s.is_object()).ok_or(Error::Protocol("streamingData"))?;
    let sabr_url = sd.get("serverAbrStreamingUrl").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or(Error::Protocol("streamingData.serverAbrStreamingUrl"))?;
    let formats = sd.get("adaptiveFormats").and_then(Value::as_array).ok_or(Error::Protocol("streamingData.adaptiveFormats"))?;
    let selection = select_formats(formats, max_height)?;
    let ustreamer_config = ustreamer_config(&v).ok_or(Error::Protocol("videoPlaybackUstreamerConfig"))?;
    let length_s = v
        .pointer("/videoDetails/lengthSeconds")
        .and_then(|l| l.as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| l.as_f64()))
        .filter(|l| l.is_finite() && *l > 0.0)
        .unwrap_or(0.0);
    let url_of = |p: &str| v.pointer(&format!("/playbackTracking/{p}/baseUrl")).and_then(Value::as_str).map(str::to_string);
    Ok(PlayerInfo {
        selection,
        sabr_url: sabr_url.to_string(),
        ustreamer_config,
        length_s,
        ads,
        breaks,
        live,
        tracking: Tracking { playback_url: url_of("videostatsPlaybackUrl"), watchtime_url: url_of("videostatsWatchtimeUrl") },
    })
}

/// The `player` request body (REQ-YT-027): the helper's context, the PO token in
/// `serviceIntegrityDimensions.poToken`, and the `signatureTimestamp` of the loaded `base.js`.
pub fn player_body(context: &Value, video_id: &str, po_token: &str, signature_timestamp: Option<u32>) -> Value {
    let mut playback = json!({ "html5Preference": "HTML5_PREF_WANTS" });
    if let Some(sts) = signature_timestamp {
        playback["signatureTimestamp"] = json!(sts);
    }
    json!({
        "context": context,
        "videoId": video_id,
        "playbackContext": { "contentPlaybackContext": playback },
        "serviceIntegrityDimensions": { "poToken": po_token },
        "contentCheckOk": true,
        "racyCheckOk": true,
    })
}

// ---------------------------------------------------------------------------
// base.js and `n`
// ---------------------------------------------------------------------------

/// `base.js` of the page the engine loaded: the helper hands back `PLAYER_JS_URL` (a path, already
/// checked by `youtube_bg`). Cached as `base-<id>-ias.js` in `cache_dir`. The request carries the
/// engine's User-Agent and no cookie. No other request finds the player version.
fn load_base_js(http: &dyn Http, client: &Client, bg: &youtube_bg::PoTokens, cache_dir: &Path, log: fn(&str)) -> Result<String, Error> {
    let ua = vec![("User-Agent".to_string(), client.user_agent.clone())];
    let id = bg.player_id();
    let path = ias_base_js_path(&bg.player_js_url)?;
    let url = format!("{ORIGIN}{path}");
    let file = cache_dir.join(format!("base-{id}-ias.js"));
    if let Ok(src) = std::fs::read_to_string(&file) {
        log(&format!("base.js player={id} cached len={}", src.len()));
        return Ok(src);
    }
    let src = http.request("GET", &url, &ua, None)?;
    log(&format!("base.js player={id} downloaded len={}", src.len()));
    if let Err(e) = write_cache(cache_dir, &file, &src) {
        // A cache failure does not stop playback.
        log(&format!("base.js cache not written: {e}"));
    }
    Ok(src)
}

/// The page may load a variant of `base.js` that hides the strings the solver looks for
/// (`player_ias_tcl.vflset`). The solver always gets `player_ias.vflset`, same version and locale.
fn ias_base_js_path(player_js_url: &str) -> Result<String, Error> {
    let parts: Vec<&str> = player_js_url.split('/').collect();
    // ["", "s", "player", <version>, <variant>, <locale>, "base.js"]
    let version = parts.get(3).copied().unwrap_or("");
    let locale = match parts.as_slice() {
        ["", "s", "player", _, _, loc, "base.js"] if !loc.is_empty() && loc.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') => *loc,
        _ => "en_US",
    };
    let path = format!("/s/player/{version}/player_ias.vflset/{locale}/base.js");
    if youtube_bg::valid_player_js_path(&path) { Ok(path) } else { Err(Error::Protocol("player_js_url")) }
}

fn write_cache(dir: &Path, file: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    crate::fsperm::dir(std::fs::DirBuilder::new().recursive(true), 0o700).create(dir).map_err(|e| format!("{:?}", e.kind()))?;
    let tmp = dir.join(format!(".base-{}.tmp", std::process::id()));
    let r = std::fs::File::create(&tmp).and_then(|mut f| f.write_all(text.as_bytes())).and_then(|_| std::fs::rename(&tmp, file));
    if let Err(e) = r {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{:?}", e.kind()));
    }
    Ok(())
}

/// `url` with the value of its `n` query parameter replaced by `solve(old)`. Other parts of the
/// URL stay byte for byte. A URL without `n` is returned as it is.
pub fn transform_n(url: &str, solve: impl FnOnce(&str) -> Result<String, youtube_jsc::ProtocolChanged>) -> Result<String, Error> {
    let Some(q) = url.find('?') else { return Ok(url.to_string()) };
    let (head, query) = url.split_at(q + 1);
    let (query, frag) = match query.find('#') {
        Some(i) => query.split_at(i),
        None => (query, ""),
    };
    let mut solve = Some(solve);
    let mut out = Vec::new();
    for pair in query.split('&') {
        match pair.strip_prefix("n=") {
            Some(raw) if solve.is_some() => {
                let decoded: String = url::form_urlencoded::parse(format!("n={raw}").as_bytes()).next().map(|(_, v)| v.into_owned()).unwrap_or_default();
                let new = (solve.take().unwrap())(&decoded)?;
                let enc: String = url::form_urlencoded::byte_serialize(new.as_bytes()).collect();
                out.push(format!("n={enc}"));
            }
            _ => out.push(pair.to_string()),
        }
    }
    Ok(format!("{head}{}{frag}", out.join("&")))
}

// ---------------------------------------------------------------------------
// prepare
// ---------------------------------------------------------------------------

/// Everything the media plane (Y-PLAY-SABR) needs to start. `Debug` shows lengths only.
pub struct Prepared {
    pub video_id: String,
    pub selection: Selection,
    /// `serverAbrStreamingUrl` after the `n` transform.
    pub sabr_url: String,
    pub po_token: String,
    pub ttl_s: u64,
    pub tracking: Tracking,
    pub client: Client,
    /// `videoPlaybackUstreamerConfig`, decoded.
    pub ustreamer_config: Vec<u8>,
    /// Video length in seconds; 0 when not known.
    pub length_s: f64,
    /// The pre-roll ads (see [`PlayerInfo::ads`]).
    pub ads: Vec<Ad>,
    /// The breaks to ask for during the video (the one before it is done, see [`prepare`]).
    pub breaks: Breaks,
    /// The nonce of this playback, in the statistics and in `ad_break`.
    pub cpn: String,
    /// The `signatureTimestamp` of the `player` request, for `ad_break`.
    sts: Option<u32>,
    /// `ads` came from `ad_break`, not from the `player` response.
    ads_from_break: bool,
    /// The caption tracks of the `player` response (Y-SUBS).
    pub caption_tracks: Vec<crate::youtube_subs::Track>,
    /// The quality cap of this playback (the setting, or the default).
    pub max_height: u32,
    /// For a new `player` request (decision 226, and the status of a stopped live stream). None
    /// for a video without [`Config::ads`].
    reload: Option<ReloadSeed>,
}

/// What the first `player` request was made of. No `Debug` on purpose: it holds the PO token.
#[derive(Clone)]
struct ReloadSeed {
    bg: youtube_bg::PoTokens,
    body: Value,
    /// A live stream ([`PlayerInfo::live`]).
    live: bool,
}

impl fmt::Debug for Prepared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Prepared {{ video_id: {:?}, selection: {:?}, sabr_url: {}, po_token: <{} bytes>, ttl_s: {}, tracking: {:?}, client: {:?}, ustreamer_config: <{} bytes>, length_s: {} }}",
            self.video_id,
            self.selection,
            url_for_log(&self.sabr_url),
            self.po_token.len(),
            self.ttl_s,
            self.tracking,
            self.client,
            self.ustreamer_config.len(),
            self.length_s
        )
    }
}

/// How to run [`prepare`]. Tests give a fake helper, a fake `Http` and temporary paths.
pub struct Config<'a> {
    pub bg: youtube_bg::Config,
    pub http: &'a dyn Http,
    pub cookies_file: PathBuf,
    pub cache_dir: PathBuf,
    pub max_height: Option<u32>,
    /// Play the pre-roll ads ([`ads_enabled`]: true in every command).
    pub ads: bool,
    pub log: fn(&str),
}

/// Production paths: the helper next to the executable, `ureq`, the login cookie file and
/// `<cache>/omniplay/youtube/`.
pub fn default_cache_dir() -> PathBuf {
    crate::platform::cache_home().join("omniplay").join("youtube")
}

pub fn log_stderr(line: &str) {
    eprintln!("[youtube_play] {line}");
}

fn valid_video_id(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Asks `ad_break` for the breaks of one playback (REQ-YT-083).
#[derive(Clone)]
struct AdBreaks {
    client: Client,
    cpn: String,
    sts: Option<u32>,
    log: fn(&str),
}

/// `POST` that is tried again once when it fails (REQ-YT-028: an `ad_break` that was not answered
/// is a stop, but a single failure may be a short break of the network). `None` after 2 failures
/// (an empty answer is a stop). `on_fail` gets the error and the number of the try.
fn post_twice(http: &dyn Http, url: &str, headers: &[(String, String)], body: &str, mut on_fail: impl FnMut(&Error, u32)) -> Option<String> {
    for n in 1..=2 {
        match http.request("POST", url, headers, Some(body)) {
            Ok(r) => return Some(r),
            Err(e) => on_fail(&e, n),
        }
    }
    None
}

/// The break `b` in the log.
fn ad_break_at(b: &AdBreak) -> String {
    format!("ad_break pos={} index={}", b.pos_ms, b.index)
}

impl AdBreaks {
    /// One request for the break `b` at the play position `now_ms`. An empty response: it failed.
    /// Logs numbers only. No cookie when not logged in.
    fn request(&self, http: &dyn Http, b: &AdBreak, now_ms: u64) -> String {
        let at = ad_break_at(b);
        (self.log)(&format!("{at} params_len={} now={now_ms}", b.token.len()));
        let body = crate::youtube_ads::ad_break_body(&self.client.context, b, &self.cpn, now_ms, self.sts);
        let headers = self.client.headers(AD_BREAK_URL, true, now_s());
        post_twice(http, AD_BREAK_URL, &headers, &body.to_string(), |e, n| (self.log)(&format!("{at} failed (try {n} of 2): {e}"))).unwrap_or_default()
    }

    /// [`AdBreaks::request`] with the verdict on its response (no ads are read). A request that
    /// failed is a stop.
    fn ask(&self, http: &dyn Http, b: &AdBreak, now_ms: u64) -> (BreakVerdict, String) {
        let resp = self.request(http, b, now_ms);
        let verdict = crate::youtube_ads::ad_break_verdict(&resp);
        self.log_verdict(b, &verdict);
        (verdict, resp)
    }

    fn log_verdict(&self, b: &AdBreak, v: &BreakVerdict) {
        let v = match v {
            BreakVerdict::PlayOn => "play_on".to_string(),
            BreakVerdict::Stop => "stop".to_string(),
            BreakVerdict::Ads(ads) => format!("ads n={}", ads.len()),
        };
        (self.log)(&format!("{} verdict={v}", ad_break_at(b)));
    }

    /// The break `b` during the video (decision 239): the ads to play, all with a stream up to
    /// `max_height`. An ad that cannot be played or an item that is not known is a stop. With only
    /// items that are not a video of the player, the video plays on (decision 243).
    fn during_video(&self, http: &dyn Http, b: &AdBreak, now_ms: u64, max_height: u32) -> BreakVerdict {
        let resp = self.request(http, b, now_ms);
        let mut verdict = crate::youtube_ads::ad_break_verdict(&resp);
        if verdict == BreakVerdict::Stop {
            let pl = crate::youtube_ads::midroll_placements(&resp, max_height);
            if pl.breaks != Breaks::default() {
                (self.log)("ads stop: the ad_break response has other breaks");
            } else if pl.only_without_video() {
                (self.log)(&format!("{} no video ad: {} item(s) without a video", ad_break_at(b), pl.without_video.len()));
                log_not_listed(&pl, self.log);
                verdict = BreakVerdict::PlayOn;
            } else if let Ok(ads) = playable_ads(pl, true, self.log) {
                verdict = BreakVerdict::Ads(ads);
            }
        }
        self.log_verdict(b, &verdict);
        verdict
    }

    /// The break `b` before the video: the ads to play (none: the video plays), with video formats
    /// up to `max_height`.
    fn before_video(&self, http: &dyn Http, b: &AdBreak, max_height: u32) -> Result<Vec<Ad>, Error> {
        let (verdict, resp) = self.ask(http, b, 0);
        if verdict == BreakVerdict::PlayOn {
            return Ok(Vec::new());
        }
        let pl = crate::youtube_ads::ad_break_placements(&resp, max_height);
        if pl.breaks != Breaks::default() {
            (self.log)("ads stop: the ad_break response has other breaks");
            return Err(Error::Ads);
        }
        playable_ads(pl, true, self.log)
    }
}

/// Runs steps 1 to 6 of the playback flow. No SABR request is sent here. With [`Config::ads`], a
/// break before the video (`adBreakServiceRenderer`) is asked for with `ad_break` when the `player`
/// response has no pre-roll ad. A forecast is not: the video plays, as on the web page (decision 234).
pub fn prepare(cfg: &Config, video_id: &str) -> Result<Prepared, Error> {
    let log = cfg.log;
    if !valid_video_id(video_id) {
        return Err(Error::BadVideoId);
    }
    let cookies = load_cookies_or_anon(&cfg.cookies_file);
    let names: Vec<&str> = cookies.iter().map(|c| c.name.as_str()).collect();
    log(&format!("cookies n={} names={names:?}", cookies.len()));
    log(if cookies.is_empty() { "youtube mode=anon" } else { "youtube mode=login" });

    let bg = youtube_bg::fetch_with(&cfg.bg, &cookies, &[video_id])?;
    let po_token = bg.token_for(video_id).ok_or(Error::Protocol("helper po_tokens"))?.to_string();
    let client = Client::new(&bg.user_agent, &cookies, &bg.innertube_context)?;

    let src = load_base_js(cfg.http, &client, &bg, &cfg.cache_dir, log)?;
    let solver = Solver::from_base_js_cached(&src, &cfg.cache_dir)?;
    let sts = Solver::signature_timestamp(&src);
    drop(src);

    let body = player_body(&bg.innertube_context, video_id, &po_token, sts);
    let headers = client.headers(PLAYER_URL, true, now_s());
    let resp = cfg.http.request("POST", PLAYER_URL, &headers, Some(&body.to_string()))?;
    let lo = serde_json::from_str::<Value>(&resp).ok().and_then(|v| crate::youtube_catalog::logged_out(&v)).map_or("none".to_string(), |b| b.to_string());
    log(&format!("player response len={} loggedOut={lo}", resp.len()));
    let mut info = parse_player_ads(&resp, cfg.max_height.unwrap_or(DEFAULT_MAX_HEIGHT), log, cfg.ads)?;
    let (v, a) = (&info.selection.video, &info.selection.audio);
    log(&format!("selected video itag={} height={} codec={} audio itag={} codec={}", v.itag, v.height, v.codec, a.itag, a.codec));

    let cpn = random_cpn();
    let ads_from_break = !info.breaks.start.is_empty() && info.ads.is_empty();
    if ads_from_break {
        let breaks = AdBreaks { client: client.clone(), cpn: cpn.clone(), sts, log };
        // One request for each position (REQ-FML-034).
        let mut asked = std::collections::BTreeSet::new();
        for b in &info.breaks.start {
            if !asked.insert(b.pos_ms) {
                log(&format!("{} not asked for: the same position as the one before", ad_break_at(b)));
                continue;
            }
            info.ads.extend(breaks.before_video(cfg.http, b, cfg.max_height.unwrap_or(DEFAULT_MAX_HEIGHT))?);
        }
    }

    let sabr_url = transform_n(&info.sabr_url, |n| solver.n(n))?;
    transform_ads(&mut info.ads, &solver)?;
    log(&format!("sabr url {}", url_for_log(&sabr_url)));
    Ok(Prepared {
        video_id: video_id.to_string(),
        selection: info.selection,
        sabr_url,
        po_token,
        ttl_s: bg.ttl_s,
        tracking: info.tracking,
        client,
        ustreamer_config: info.ustreamer_config,
        length_s: info.length_s,
        ads: info.ads,
        breaks: info.breaks,
        cpn,
        sts,
        ads_from_break,
        caption_tracks: crate::youtube_subs::parse_tracks(&resp),
        max_height: cfg.max_height.unwrap_or(DEFAULT_MAX_HEIGHT),
        reload: (cfg.ads || info.live).then_some(ReloadSeed { bg, body, live: info.live }),
    })
}

/// The `n` transform for the URL of each ad, as for the video's.
fn transform_ads(ads: &mut [Ad], solver: &Solver) -> Result<(), Error> {
    for s in ads.iter_mut().filter_map(|a| a.stream.as_mut()) {
        s.url = transform_n(&s.url, |n| solver.n(n))?;
    }
    Ok(())
}

/// The SABR streams of the ads for the media plane. An ad that has none stops: it is not left out.
fn ad_streams(ads: &[Ad], client: &Client) -> Result<Vec<AdStream>, Error> {
    ads.iter()
        .map(|a| {
            let s = a.stream.as_ref().ok_or(Error::Ads)?;
            Ok(AdStream { video_id: a.video_id.clone(), url: s.url.clone(), ustreamer_config: s.ustreamer_config.clone(), headers: client.headers(&s.url, false, now_s()), audio: vec![s.audio.clone()], video: s.video.clone() })
        })
        .collect()
}

/// Repeats the `player` request of a playback for `RELOAD_PLAYER_RESPONSE` (decision 226).
struct Reload {
    seed: ReloadSeed,
    http: Arc<dyn Http + Send + Sync>,
    cache_dir: PathBuf,
    max_height: u32,
    client: Client,
    log: fn(&str),
    /// The SABR URL used now (to log whether it changed) and the ads used now.
    url: String,
    ads: Vec<Ad>,
    /// The ads came from `ad_break`: a new `player` response does not have them.
    ads_from_break: bool,
    run: Option<Arc<AdRun>>,
    /// The first response had a break before the video.
    start: bool,
    /// Gets the mid-roll breaks of the new response.
    gate: Arc<MidrollGate>,
    /// The break after the video, to ask for at the end.
    end: Arc<Mutex<Option<AdBreak>>>,
    /// The playback is a live stream: the new response must be one too.
    live: bool,
}

impl Reload {
    /// The first `player` request again with the token, then the same steps as [`prepare`].
    /// Logs numbers and the status only: no token, URL or configuration.
    fn run(&mut self, n: u32, token: &ReloadToken) -> Result<Reloaded, Error> {
        let log = self.log;
        log(&format!("reload n={n} token_len={}", token.0.len()));
        let mut body = self.seed.body.clone();
        body["playbackContext"]["reloadPlaybackContext"] = json!({ "reloadPlaybackParams": { "token": token.0 } });
        let headers = self.client.headers(PLAYER_URL, true, now_s());
        let resp = self.http.request("POST", PLAYER_URL, &headers, Some(&body.to_string()))?;
        let v: Value = serde_json::from_str(&resp).map_err(|_| Error::Protocol("player response"))?;
        let status = v.pointer("/playabilityStatus/status").and_then(Value::as_str).unwrap_or("none");
        let placements = v.get("adPlacements").and_then(Value::as_array).map_or(0, Vec::len);
        log(&format!("reload n={n} playabilityStatus={status} adPlacements={placements}"));
        let mut info = parse_player_ads(&resp, self.max_height, log, true)?;
        if self.live && !info.live {
            return Err(Error::NotLive);
        }
        // Before the video goes on: no fragment passes a new break without an answer (decision 232).
        let new_mid = self.gate.add(&info.breaks.mid);
        let new_end = info.breaks.end.take().is_some_and(|b| self.end.lock().unwrap_or_else(|e| e.into_inner()).replace(b).is_none());
        if new_mid > 0 || new_end {
            log(&format!("reload n={n} new breaks mid={new_mid} end={}", u8::from(new_end)));
        }
        if !info.breaks.start.is_empty() && !self.start {
            log(&format!("reload n={n} new break before the video: not asked for, the play has started"));
        }
        // From the cache; the solver of `prepare` (a child process) is not kept for this.
        let src = load_base_js(&*self.http, &self.client, &self.seed.bg, &self.cache_dir, log)?;
        let solver = Solver::from_base_js_cached(&src, &self.cache_dir)?;
        let url = transform_n(&info.sabr_url, |x| solver.n(x))?;
        transform_ads(&mut info.ads, &solver)?;
        if self.ads_from_break && info.ads.is_empty() {
            // `ad_break` is asked for once per break: its ads stay.
            info.ads = self.ads.clone();
        }
        let ads = ad_streams(&info.ads, &self.client)?;
        log(&format!("reload n={n} url_changed={}", if url == self.url { "no" } else { "yes" }));
        if let Some(run) = &self.run
            && !run.replace(info.ads.clone())
        {
            log(&format!("ads stop: the new response has other ads ({}) than the ones that play ({})", info.ads.len(), self.ads.len()));
            return Err(Error::Ads);
        }
        self.url = url.clone();
        self.ads = info.ads;
        Ok(Reloaded {
            headers: self.client.headers(&url, false, now_s()),
            url,
            ustreamer_config: info.ustreamer_config,
            ads,
        })
    }
}

/// The AAC 140 format of an ad's `player_response`.
pub(crate) fn ad_audio_format(player: &Value) -> Option<FormatId> {
    let formats = player.pointer("/streamingData/adaptiveFormats")?.as_array()?;
    formats
        .iter()
        .filter_map(|f| parse_format(f).filter(|s| s.itag == AD_AUDIO_ITAG && default_aac(f, s)))
        .max_by_key(|s| s.bitrate)
        .map(|s| format_id(&s))
}

/// The video format of an ad's `player_response`, by the rules of the video itself
/// ([`select_formats`], decision 233). The error is the list of the itags, for the log.
pub(crate) fn ad_video_format(player: &Value, max_height: u32) -> Result<FormatId, String> {
    let formats = player.pointer("/streamingData/adaptiveFormats").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    select_formats(formats, max_height)
        .map(|s| format_id(&s.video))
        .map_err(|_| formats.iter().filter_map(|f| f.get("itag")?.as_u64()).map(|i| i.to_string()).collect::<Vec<_>>().join(","))
}

// ---------------------------------------------------------------------------
// Playback statistics
// ---------------------------------------------------------------------------

/// Player state in a watch-time report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayState {
    Playing,
    Paused,
    Ended,
}

impl PlayState {
    fn as_str(self) -> &'static str {
        match self {
            PlayState::Playing => "playing",
            PlayState::Paused => "paused",
            PlayState::Ended => "ended",
        }
    }
}

/// Seconds of playback before the first watch-time report (web client, YT-OBS).
pub const WATCHTIME_FIRST_S: f64 = 3.0;
/// Seconds between the next 2 reports after the first one.
pub const WATCHTIME_SHORT_S: f64 = 10.0;
/// Seconds between the later reports.
pub const WATCHTIME_INTERVAL_S: f64 = 40.0;

/// A client playback nonce: 16 characters of the web client's alphabet.
pub fn random_cpn() -> String {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut rng = rand::thread_rng();
    (0..16).map(|_| alphabet[rng.gen_range(0..alphabet.len())] as char).collect()
}

/// Playback statistics for one playback: the start ping and watch-time reports built from
/// `playbackTracking` and the real position and state (spec section 3).
pub struct Stats {
    tracking: Tracking,
    cpn: String,
    reported_to: f64,
    reports: u32,
    /// Where the playback begins (`start_at`). No report is sent before the position gets here.
    start: f64,
}

impl Stats {
    pub fn new(tracking: Tracking) -> Stats {
        Stats::with_cpn(tracking, random_cpn())
    }

    fn with_cpn(tracking: Tracking, cpn: String) -> Stats {
        Stats { tracking, cpn, reported_to: 0.0, reports: 0, start: 0.0 }
    }

    /// The playback begins at `pos` seconds (a resumed video): the first watch-time report
    /// starts there, not at 0.
    pub fn start_at(&mut self, pos: f64) {
        if self.reports == 0 {
            self.reported_to = pos.max(0.0);
            self.start = self.reported_to;
        }
    }

    /// The client playback nonce of this playback.
    pub fn cpn(&self) -> &str {
        &self.cpn
    }

    /// URL of the start ping (position 0).
    pub fn playback_url(&self) -> Option<String> {
        add_params(self.tracking.playback_url.as_deref()?, &[("ver", "2".into()), ("cpn", self.cpn.clone()), ("cmt", "0".into())])
    }

    /// True when a watch-time report is due at media time `cmt` seconds.
    pub fn watchtime_due(&self, cmt: f64) -> bool {
        let next = match self.reports {
            0 => WATCHTIME_FIRST_S,
            1 | 2 => self.reported_to + WATCHTIME_SHORT_S,
            _ => self.reported_to + WATCHTIME_INTERVAL_S,
        };
        cmt >= next
    }

    /// URL of the watch-time report from the last reported position to `cmt`, with the real
    /// `state` and the video length `len_s`. The final report (`Ended`) has `final=1`.
    pub fn watchtime_url(&mut self, cmt: f64, state: PlayState, len_s: f64) -> Option<String> {
        let base = self.tracking.watchtime_url.as_deref()?;
        // A resumed playback still at 0 (the start seek is not done): no report of 0 to start.
        if self.reports == 0 && cmt < self.start {
            return None;
        }
        let st = self.reported_to.min(cmt);
        self.reported_to = cmt;
        self.reports += 1;
        let mut p = vec![
            ("ver", "2".to_string()),
            ("cpn", self.cpn.clone()),
            ("cmt", fmt_s(cmt)),
            ("st", fmt_s(st)),
            ("et", fmt_s(cmt)),
            ("state", state.as_str().to_string()),
            ("len", fmt_s(len_s)),
        ];
        if state == PlayState::Ended {
            p.push(("final", "1".into()));
        }
        add_params(base, &p)
    }
}

fn fmt_s(s: f64) -> String {
    format!("{:.3}", s.max(0.0))
}

/// `base` with the query parameters in `params` set (an existing one with the same name is replaced).
fn add_params(base: &str, params: &[(&str, String)]) -> Option<String> {
    let mut u = url::Url::parse(base).ok()?;
    let keep: Vec<(String, String)> = u.query_pairs().filter(|(k, _)| !params.iter().any(|(p, _)| p == k)).map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
    u.query_pairs_mut().clear().extend_pairs(keep.iter().map(|(k, v)| (k.as_str(), v.as_str()))).extend_pairs(params.iter().map(|(k, v)| (*k, v.as_str())));
    Some(u.to_string())
}

/// Sends one statistics URL (a `GET`). A failure is logged and does not stop playback.
pub fn send_stat(http: &dyn Http, client: &Client, url: &str, log: fn(&str)) {
    let headers = client.headers(url, false, now_s());
    match http.request("GET", url, &headers, None) {
        Ok(_) => log(&format!("stats sent {}", url_for_log(url))),
        Err(e) => log(&format!("stats failed {}: {e}", url_for_log(url))),
    }
}

// ---------------------------------------------------------------------------
// Playback wiring (Y-PLAY-WIRE)
// ---------------------------------------------------------------------------

/// The license side of a YouTube `Source`: there is none. The engine plays the clear path
/// (`path=clear`) only; a stream with an encryption signal in an init segment goes to the CDM
/// path, which fails here (the service's protected path is not built; REQ-CLR-002).
struct NoLicense;

impl LicenseProvider for NoLicense {
    fn license(&mut self, _: &mut crate::cdm::Cdm, _: &[u8]) -> anyhow::Result<()> {
        Err(anyhow::anyhow!("這部影片有加密，播放器還不支援。"))
    }
    fn release(&mut self) -> bool {
        true
    }
    fn clear_manifest(&self) -> bool {
        true
    }
}

fn format_id(s: &Selected) -> FormatId {
    FormatId { itag: i32::try_from(s.itag).ok(), last_modified: s.last_modified, xtags: s.xtags.clone() }
}

/// What the SABR connection needs, from the prepared playback. The helper's context gives the
/// `ClientInfo`; the PO token goes in as bytes (it is base64 text in the helper's output).
pub fn sabr_config(p: &Prepared) -> Result<SabrConfig, Error> {
    let c = |k: &str| p.client.context.pointer(&format!("/client/{k}")).and_then(Value::as_str).map(str::to_string);
    let po_token = decode_b64(&p.po_token).ok_or(Error::Protocol("po_token"))?;
    Ok(SabrConfig {
        url: p.sabr_url.clone(),
        ustreamer_config: p.ustreamer_config.clone(),
        po_token: Some(po_token),
        playback_cookie: None,
        client: ClientInfo {
            hl: c("hl"),
            device_make: c("deviceMake"),
            device_model: c("deviceModel"),
            client_name: WEB_CLIENT_ID.parse().ok(),
            client_version: c("clientVersion"),
            os_name: c("osName"),
            os_version: c("osVersion"),
        },
        video: format_id(&p.selection.video),
        audio: format_id(&p.selection.audio),
        headers: p.client.headers(&p.sabr_url, false, now_s()),
        video_id: Some(p.video_id.clone()),
        ads: ad_streams(&p.ads, &p.client)?,
        extra: crate::userenv::var(crate::userenv::YT_ABR).map_or_else(Default::default, |v| {
            let [w, h] = crate::theme::window_size();
            crate::youtube_media::AbrExtra::parse(&v, p.max_height, crate::ffdec::av1_available(), (w.round() as i32, h.round() as i32))
        }),
    })
}

impl Opened {
    /// The user picked the format `itag` of [`Opened::qualities`] (None: back to the automatic
    /// choice, the first one). The SABR connection asks for it from now on; the player then
    /// restarts the video track at the position (`SabrMedia::set_quality`). The pick is for this
    /// video only. False when `itag` is not in the list.
    pub fn set_quality(&self, itag: Option<u32>) -> bool {
        set_quality(&self.media, &self.qualities, itag)
    }
}

/// [`Opened::set_quality`] for the parts the player keeps (the browse window moves the rest of
/// `Opened` into the engine).
pub fn set_quality(media: &SabrMedia, qualities: &[Selected], itag: Option<u32>) -> bool {
    let Some(q) = (match itag {
        Some(i) => qualities.iter().find(|q| q.itag == i),
        None => qualities.first(),
    }) else {
        return false;
    };
    media.set_quality(format_id(q));
    true
}

/// One pre-roll ad as a stage of the playback: its own `Source`, played by its own engine
/// (Y-ADS-PLAY). `n` counts from 1.
pub struct AdStage {
    pub source: Source,
    pub n: usize,
    pub m: usize,
}

impl AdStage {
    /// The ad does not play (the user skipped one before it): its stream ends.
    pub fn close(self) {
        crate::nfsource::close_provider(&self.source.video.url);
        self.source.audio.iter().for_each(|a| crate::nfsource::close_provider(&a.track.url));
    }
}

/// The engine source of the video or of an ad.
fn source(name: String, video: Track, audio: Track) -> Source {
    let audio = vec![AudioSource { lang: "und".into(), name: "audio".into(), track: audio }];
    Source { name, video, video_alternates: Vec::new(), audio, pssh: Vec::new(), license: Box::new(NoLicense) }
}

/// The ads of one break as stages, from their tracks (video, audio).
fn ad_stages(tracks: &[(Track, Track)]) -> Vec<AdStage> {
    let stage = |(i, (v, a)): (usize, &(Track, Track))| AdStage { source: source(format!("youtube-ad{}", i + 1), v.clone(), a.clone()), n: i + 1, m: tracks.len() };
    tracks.iter().enumerate().map(stage).collect()
}

/// The ad break of `ads`, which sends its reports with `http`.
fn ad_run(ads: Vec<Ad>, http: &Arc<dyn Http + Send + Sync>, client: &Client, log: fn(&str)) -> Arc<AdRun> {
    Arc::new(AdRun::new(ads, &random_cpn(), PingSender::start(http.clone(), client.clone(), log), log))
}

/// The ads of a mid-roll break, ready to play: the video stops at the break, the stages play in
/// order, then the video goes on ([`Midrolls::resume`]).
pub struct Midroll {
    /// The position of the break.
    pub pos_ms: i64,
    /// Where the video goes on.
    pub resume_us: i64,
    pub stages: Vec<AdStage>,
    pub run: Arc<AdRun>,
}

/// The mid-roll breaks of a playback, for a player that can play them (Y-ADS-MIDROLL, decision
/// 239). Without [`Midrolls::enable`] a real ad stops the video with `youtube_ads::MIDROLL_MSG`.
///
/// The player calls [`Midrolls::due`] on each pass of the video stage. When it gives a [`Midroll`],
/// the player finishes the engine of the video (the video is not over: no final statistics), plays
/// the stages, and starts an engine with [`Midrolls::resume`], which it seeks to `resume_us`.
pub struct Midrolls {
    gate: Arc<MidrollGate>,
    adder: AdAdder,
    /// The video's own tracks, not behind the gate.
    video: Track,
    audio: Track,
    http: Arc<dyn Http + Send + Sync>,
    client: Client,
    bg: youtube_bg::PoTokens,
    cache_dir: PathBuf,
    log: fn(&str),
    ready: Mutex<Vec<Midroll>>,
    reporter: Arc<StatsReporter>,
}

impl Midrolls {
    /// This player plays the ads of the breaks. It must end the playback with
    /// `SabrMedia::close_all`.
    pub fn enable(self: &Arc<Self>) {
        let me = Arc::downgrade(self);
        self.gate.set_receiver(Box::new(move |b, ads| me.upgrade().is_some_and(|m| m.take(b, ads))));
    }

    fn take(&self, b: &AdBreak, ads: Vec<Ad>) -> bool {
        match self.build(b, ads) {
            Ok(m) => {
                self.ready.lock().unwrap_or_else(|e| e.into_inner()).push(m);
                true
            }
            Err(e) => {
                (self.log)(&format!("midroll index={} failed: {e}", b.index));
                false
            }
        }
    }

    /// Opens a SABR stream for each ad. No request for the media goes out before its stage starts.
    fn build(&self, b: &AdBreak, mut ads: Vec<Ad>) -> Result<Midroll, Error> {
        let src = load_base_js(&*self.http, &self.client, &self.bg, &self.cache_dir, self.log)?;
        transform_ads(&mut ads, &Solver::from_base_js_cached(&src, &self.cache_dir)?)?;
        let streams = ad_streams(&ads, &self.client)?;
        let itag = |f: Option<&FormatId>| f.and_then(|f| f.itag).unwrap_or(0);
        let itags: Vec<String> = streams.iter().map(|s| format!("{}+{}", itag(Some(&s.video)), itag(s.audio.first()))).collect();
        let run = ad_run(ads, &self.http, &self.client, self.log);
        let tracks = self.adder.add_break(&streams, run.skipped()).ok_or_else(|| Error::Media("the connection is closed".into()))?;
        (self.log)(&format!("midroll index={} pos={} ads={} itags={}", b.index, b.pos_ms, tracks.len(), itags.join(",")));
        Ok(Midroll { pos_ms: b.pos_ms, resume_us: b.pos_ms * 1000, stages: ad_stages(&tracks), run })
    }

    /// The video is at a break with ads: its [`Midroll`], once. `paused`: the state of the player.
    /// At a break that stops the play the [`Midroll`] has no stages, and [`Midrolls::resume`] gives
    /// the error: the engine of the video ends now and no other one starts (decision 242).
    pub fn due(&self, paused: bool) -> Option<Midroll> {
        let (pos_ms, resume_us) = self.gate.reached(paused)?;
        // From now on until the video is back here, a stop sends no last watch-time report.
        self.reporter.resume_at(resume_us as f64 / 1e6);
        if self.gate.stops_at(pos_ms) {
            (self.log)(&format!("midroll pos={pos_ms}: the play stops, its ads cannot be played"));
            return Some(Midroll { pos_ms, resume_us, stages: Vec::new(), run: ad_run(Vec::new(), &self.http, &self.client, self.log) });
        }
        let mut ready = self.ready.lock().unwrap_or_else(|e| e.into_inner());
        let i = ready.iter().position(|m| m.pos_ms == pos_ms)?;
        (self.log)(&format!("midroll pos={pos_ms}: the video stops, ads={}", ready[i].stages.len()));
        Some(Midroll { resume_us, ..ready.remove(i) })
    }

    /// The video after the ads of the break at `pos_ms`: the same streams, from `resume_us` on. The
    /// break is done; the video passes it from now on. [`Error::Midroll`]: the play stops at it.
    pub fn resume(&self, pos_ms: i64, resume_us: i64) -> Result<Source, Error> {
        if self.gate.stops_at(pos_ms) {
            return Err(Error::Midroll);
        }
        self.gate.played(pos_ms);
        let wrap = |t| self.gate.wrap_from(t, Some(resume_us)).ok_or_else(|| Error::Media("no provider for a track".into()));
        (self.log)(&format!("midroll pos={pos_ms}: the video goes on at {} ms", resume_us / 1000));
        Ok(source("youtube".into(), wrap(&self.video)?, wrap(&self.audio)?))
    }
}

/// What the player needs to start: the engine source, and the sink of the playback statistics.
/// `stages` are the pre-roll ads, played before `source` in order; empty without ads. The video's
/// statistics (`reporter`) start with the video, not with the ads.
pub struct Opened {
    pub source: Source,
    pub video: Selected,
    pub audio: Selected,
    /// The heights the quality menu lists, highest first (REQ-YT-091).
    pub qualities: Vec<Selected>,
    pub reporter: Arc<StatsReporter>,
    pub stages: Vec<AdStage>,
    /// The ad break (reports, skip, view). Some when `stages` is not empty.
    pub run: Option<Arc<AdRun>>,
    /// The ads during the video. None without [`Config::ads`].
    pub midrolls: Option<Arc<Midrolls>>,
    /// The connection. [`SabrMedia::close_all`] ends it when the playback is over.
    pub media: Arc<SabrMedia>,
    /// Caption tracks and the PO token for the subtitle menu (Y-SUBS).
    pub captions: crate::youtube_subs::Captions,
    /// A live stream: no length, no quality choice, no breaks.
    pub live: bool,
}

/// `prepare`, then the SABR connection and the engine `Source`. An ad video stops in `prepare`,
/// before any SABR request (REQ-YT-028). The first SABR request goes out when the engine
/// loads a track, not here (decision 245). `stats_http` sends the statistics requests on a
/// thread of its own, and a repeated `player` request ([`Reload`]).
pub fn open(cfg: &Config, video_id: &str, stats_http: Arc<dyn Http + Send + Sync>) -> Result<Opened, Error> {
    open_sized(cfg, video_id, stats_http, None)
}

/// [`open`] for a player that knows its window: `viewport` (logical pixels) is f18 and f19 from
/// request #1 on, also when that goes out before the player calls `SabrMedia::set_viewport`.
pub fn open_sized(cfg: &Config, video_id: &str, stats_http: Arc<dyn Http + Send + Sync>, viewport: Option<(i32, i32)>) -> Result<Opened, Error> {
    let mut p = prepare(cfg, video_id)?;
    let live = p.reload.as_ref().is_some_and(|s| s.live);
    let start = if live { SabrMedia::start_live } else { SabrMedia::start };
    let mut media = start(sabr_config(&p)?).map_err(|e| Error::Media(format!("{e:#}")))?;
    if live {
        (cfg.log)(&format!("[youtube] live play id={video_id} path=sabr"));
        if let Some(seed) = &p.reload {
            let (seed, http, client, id) = (seed.clone(), stats_http.clone(), p.client.clone(), video_id.to_string());
            media.set_live_check(Box::new(move || {
                let headers = client.headers(PLAYER_URL, true, now_s());
                http.request("POST", PLAYER_URL, &headers, Some(&seed.body.to_string())).map_or(LiveStatus::Failed, |r| live_status(&r, &id))
            }));
        }
    }
    if let Some((w, h)) = viewport {
        media.set_viewport(w, h);
    }
    let breaks = AdBreaks { client: p.client.clone(), cpn: p.cpn.clone(), sts: p.sts, log: cfg.log };
    let (asker, http, max_height) = (breaks.clone(), stats_http.clone(), p.max_height);
    let gate = Arc::new(MidrollGate::new(&p.breaks.mid, Box::new(move |b, now_ms| asker.during_video(&*http, b, now_ms, max_height))));
    let end = Arc::new(Mutex::new(p.breaks.end.take()));
    // Only with `Config::ads`; also without a break now, a reload may add one. Not for a live
    // stream: the gate finds its fragments by an index.
    let ads_on = p.reload.is_some() && !live;
    let reporter = StatsReporter::start(Stats::with_cpn(p.tracking.clone(), p.cpn.clone()), p.length_s, stats_http.clone(), p.client.clone(), cfg.log);
    let midrolls = p.reload.as_ref().filter(|_| ads_on).map(|seed| {
        Arc::new(Midrolls {
            gate: gate.clone(),
            adder: media.ad_adder(),
            video: media.video.clone(),
            audio: media.audio.clone(),
            http: stats_http.clone(),
            client: p.client.clone(),
            bg: seed.bg.clone(),
            cache_dir: cfg.cache_dir.clone(),
            log: cfg.log,
            ready: Mutex::default(),
            reporter: reporter.clone(),
        })
    });
    if ads_on {
        let wrap = |t| gate.wrap(t).ok_or_else(|| Error::Media("no provider for a track".into()));
        // `media` owns the gated tracks: `close_all` closes them and the ones inside.
        (media.video, media.audio) = (wrap(&media.video)?, wrap(&media.audio)?);
    }
    let source = source("youtube".into(), media.video.clone(), media.audio.clone());
    let stages = ad_stages(&media.ads);
    let run = (!stages.is_empty()).then(|| ad_run(p.ads.clone(), &stats_http, &p.client, cfg.log));
    if let Some(seed) = p.reload.take() {
        let mut r = Reload { seed, http: stats_http.clone(), cache_dir: cfg.cache_dir.clone(), max_height: p.max_height, client: p.client.clone(), log: cfg.log, url: p.sabr_url.clone(), ads: p.ads.clone(), ads_from_break: p.ads_from_break, run: run.clone(), start: !p.breaks.start.is_empty(), gate: gate.clone(), end: end.clone(), live };
        media.set_reloader(Box::new(move |n, token| r.run(n, token)));
    }
    if let Some(run) = &run {
        media.set_skipped(run.skipped());
    }
    if ads_on {
        // The video is over: the answer goes to the log only.
        reporter.set_on_end(Box::new(move |pos_s| {
            let b = end.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(b) = b {
                breaks.ask(&*stats_http, &b, (pos_s * 1000.0) as u64);
            }
        }));
    }
    let captions = crate::youtube_subs::Captions { tracks: p.caption_tracks.clone(), po_token: p.po_token.clone(), client: p.client.clone() };
    // Version 1 does not change the quality of a live stream.
    let qualities = if live { Vec::new() } else { p.selection.qualities };
    Ok(Opened { source, video: p.selection.video, audio: p.selection.audio, qualities, reporter, captions, stages, run, midrolls, media: Arc::new(media), live })
}

/// Sends the playback statistics from the player's snapshots (`playreport::Link::observer`):
/// the start ping at the first position, a watch-time report when one is due, and at once
/// when the state changes (pause, resume), a seek happens, or playback ends or is stopped
/// ([`StatsReporter::close`]). The position is
/// the engine's own (`View::position`). Requests go out on a thread of its own, so a slow
/// server never stops the player.
pub struct StatsReporter {
    state: Mutex<Reporting>,
    tx: Mutex<Option<mpsc::Sender<Job>>>,
    /// Runs once on the statistics thread, with the position (s), when the video played to its end.
    on_end: Mutex<Option<OnEnd>>,
    done: Mutex<Option<mpsc::Receiver<()>>>,
}

type OnEnd = Box<dyn FnOnce(f64) + Send>;

/// Work of the statistics thread.
enum Job {
    Stat(String),
    Call(Box<dyn FnOnce() + Send>),
}

struct Reporting {
    stats: Stats,
    len_s: f64,
    started: bool,
    finished: bool,
    last: Option<(PlayState, u64)>,
    /// The position (s) of `last`.
    last_pos: f64,
    /// The resume second the player seeks to after the first frame (None: the first position).
    begin: Option<f64>,
    /// The video goes on here after the ads of a break: nothing is sent before the position gets
    /// back to it. Set from the break on.
    resume: Option<f64>,
}

/// How long `StatsReporter::finish` waits for the last requests.
pub const FINISH_WAIT: Duration = Duration::from_secs(3);

impl StatsReporter {
    pub fn start(stats: Stats, len_s: f64, http: Arc<dyn Http + Send + Sync>, client: Client, log: fn(&str)) -> Arc<StatsReporter> {
        let (tx, rx) = mpsc::channel::<Job>();
        let (done_tx, done_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("yt-stats".into()).spawn(move || {
            for job in rx {
                match job {
                    Job::Stat(url) => send_stat(&*http, &client, &url, log),
                    Job::Call(f) => f(),
                }
            }
            let _ = done_tx.send(());
        });
        // No thread: the statistics are dropped, playback goes on.
        let (tx, done) = if spawned.is_ok() { (Some(tx), Some(done_rx)) } else { (None, None) };
        Arc::new(StatsReporter {
            state: Mutex::new(Reporting { stats, len_s, started: false, finished: false, last: None, last_pos: 0.0, begin: None, resume: None }),
            tx: Mutex::new(tx),
            on_end: Mutex::new(None),
            done: Mutex::new(done),
        })
    }

    fn set_on_end(&self, f: OnEnd) {
        *self.on_end.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }

    /// The player state of one pass. No position yet (before the first frame): nothing.
    pub fn observe(&self, s: Snapshot) {
        let mut jobs: Vec<Job> = self.urls(&s).into_iter().map(Job::Stat).collect();
        if let (true, Some(pos)) = (s.ended, s.position_s) {
            let f = self.on_end.lock().unwrap_or_else(|e| e.into_inner()).take();
            jobs.extend(f.map(|f| Job::Call(Box::new(move || f(pos)))));
        }
        if jobs.is_empty() {
            return;
        }
        if let Some(tx) = &*self.tx.lock().unwrap_or_else(|e| e.into_inner()) {
            for j in jobs {
                let _ = tx.send(j);
            }
        }
    }

    /// The playback begins at `pos` seconds (a resumed video). The first snapshot is still at 0,
    /// before the player seeks: no watch-time report is sent until the position gets to `pos`.
    pub fn set_start(&self, pos: f64) {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).begin = (pos > 0.0).then_some(pos);
    }

    /// The video goes on at `pos` seconds in a new engine, after the ads of a break (REQ-YT-029). The
    /// reports go on where they were; the new engine is no start, no seek and no change of state.
    pub fn resume_at(&self, pos: f64) {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).resume = Some(pos);
    }

    fn urls(&self, s: &Snapshot) -> Vec<String> {
        let Some(pos) = s.position_s else { return Vec::new() };
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.finished {
            return Vec::new();
        }
        let state = if s.ended {
            PlayState::Ended
        } else if s.paused {
            PlayState::Paused
        } else {
            PlayState::Playing
        };
        if let Some(at) = st.resume {
            // `seeks` counts from 0 in the new player: more than that is a seek of the user.
            if pos < at - 1.0 && s.seeks == 0 {
                return Vec::new();
            }
            st.resume = None;
            if st.last.is_some() {
                st.last = Some((state, 0));
            }
        }
        let mut out = Vec::new();
        if st.last.is_none() {
            // The first position is where the playback begins (0, or the resume second).
            let begin = st.begin.unwrap_or(pos);
            st.stats.start_at(begin);
        }
        if !st.started {
            st.started = true;
            out.extend(st.stats.playback_url());
        }
        let changed = st.last != Some((state, s.seeks));
        let first = st.last.is_none();
        if (changed && !first) || st.stats.watchtime_due(pos) || state == PlayState::Ended {
            let len = st.len_s;
            out.extend(st.stats.watchtime_url(pos, state, len));
        }
        st.last = Some((state, s.seeks));
        st.last_pos = pos;
        st.finished = state == PlayState::Ended;
        out
    }

    /// The last watch-time report of a video that the user (or an error) stops: the last real
    /// position and state, without `final=1`. Once. None before the first frame, after the end of
    /// the video, and from a break until the video goes on after its ads.
    fn stop_url(&self) -> Option<String> {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !st.started || st.finished || st.resume.is_some() {
            return None;
        }
        st.finished = true;
        let ((state, _), pos, len) = (st.last?, st.last_pos, st.len_s);
        st.stats.watchtime_url(pos, state, len)
    }

    /// Playback is over: [`StatsReporter::close`], then wait for the queue, at most [`FINISH_WAIT`].
    pub fn finish(&self) {
        self.finish_within(FINISH_WAIT);
    }

    /// Queues the last watch-time report (`stop_url`). Nothing more is sent from now on, except
    /// what is queued. Does not wait.
    pub fn close(&self) {
        let tx = self.tx.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let (Some(tx), Some(url)) = (tx, self.stop_url()) {
            let _ = tx.send(Job::Stat(url));
        }
    }

    /// [`StatsReporter::finish`] with a time limit of the caller.
    pub fn finish_within(&self, wait: Duration) {
        self.close();
        if let Some(done) = self.done.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = done.recv_timeout(wait);
        }
    }
}

/// Waits for the last reports of one kind, at most the given time.
type Wait = Box<dyn FnOnce(Duration) + Send>;

/// The reports of the ended playbacks (`wait_later`) that `wait_sent` has not waited for yet.
static ENDED: Mutex<Vec<Wait>> = Mutex::new(Vec::new());

/// The tests that call `wait_sent`: one at a time (`ENDED` is one list for the program).
#[cfg(test)]
pub(crate) static WAIT_LOCK: Mutex<()> = Mutex::new(());

/// A playback is over: the next [`wait_sent`] calls `wait` with the time that is left. It must
/// return as soon as the reports are sent.
pub fn wait_later(wait: impl FnOnce(Duration) + Send + 'static) {
    ENDED.lock().unwrap_or_else(|e| e.into_inner()).push(Box::new(wait));
}

/// Waits at most [`FINISH_WAIT`] in all for the last statistics and ad reports of every ended
/// playback. Called before the next playback starts and before the program ends
/// (`omniplay browse`), not on the UI thread, as `disney_play::wait_sent`. No ended playback:
/// returns at once, no log line.
pub fn wait_sent() {
    let ended = std::mem::take(&mut *ENDED.lock().unwrap_or_else(|e| e.into_inner()));
    wait_all(ended, log_stderr);
}

fn wait_all(ended: Vec<Wait>, log: fn(&str)) {
    if ended.is_empty() {
        return;
    }
    let t = Instant::now();
    let deadline = t + FINISH_WAIT;
    for wait in ended {
        wait(deadline.saturating_duration_since(Instant::now()));
    }
    if Instant::now() >= deadline {
        log(&format!("stats: last reports not sent within {} s", FINISH_WAIT.as_secs()));
    }
    log(&format!("stats: waited {} ms for the last reports", t.elapsed().as_millis()));
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;
    use std::sync::Mutex;

    const FAKE_COOKIE: &str = "FAKEcookieVALUE-yplay-31d9";
    const FAKE_SAPISID: &str = "FAKEsapisidVALUE-yplay-77ab";
    const FAKE_TOKEN: &str = "FAKEpoTOKEN-bgproto-MnAbCdEfGhIjKlMnOpQrStUvWxYz0123456789";
    const FAKE_VISITOR: &str = "FAKEvisitorDATA-yplay-55e1";
    const ID: &str = "dQw4w9WgXcQ";
    /// `[1, 2, 3, 4]` as base64url.
    const USTREAMER_B64: &str = "AQIDBA";
    const BASE_JS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/youtube/synthetic_a_base.js"));

    static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

    fn capture(line: &str) {
        LOG.lock().unwrap().push(line.to_string());
    }

    #[derive(Clone, Debug)]
    struct Rec {
        method: String,
        url: String,
        headers: Vec<(String, String)>,
        body: Option<String>,
    }

    /// Answers by URL part and records every request.
    struct Fake {
        player: String,
        /// Answers of the 2nd, 3rd, ... `player` request of [`ID`]; `player` when there is none.
        reloaded: Mutex<std::collections::VecDeque<String>>,
        /// Answers of the `ad_break` requests, in order (`None`: the request fails); a forecast when there is none.
        ad_breaks: Mutex<std::collections::VecDeque<Option<String>>>,
        recs: Mutex<Vec<Rec>>,
        base_js_downloads: Mutex<u32>,
    }

    impl Fake {
        fn new(player: &str) -> Fake {
            Fake { player: player.to_string(), reloaded: Mutex::default(), ad_breaks: Mutex::default(), recs: Mutex::new(Vec::new()), base_js_downloads: Mutex::new(0) }
        }
        fn recs(&self) -> Vec<Rec> {
            self.recs.lock().unwrap().clone()
        }
    }

    impl Http for Fake {
        fn request(&self, method: &str, url: &str, headers: &[(String, String)], body: Option<&str>) -> Result<String, Error> {
            self.recs.lock().unwrap().push(Rec { method: method.into(), url: url.into(), headers: headers.to_vec(), body: body.map(str::to_string) });
            if url.ends_with("/base.js") {
                *self.base_js_downloads.lock().unwrap() += 1;
                Ok(BASE_JS.to_string())
            } else if url.contains("/youtubei/v1/player/ad_break") {
                self.ad_breaks.lock().unwrap().pop_front().unwrap_or_else(|| Some(FORECAST_BREAK.into())).ok_or(Error::Http("HTTP 500".into()))
            } else if url.contains("/youtubei/v1/player") {
                let id = body.and_then(|b| serde_json::from_str::<Value>(b).ok()).and_then(|v| v["videoId"].as_str().map(str::to_string));
                let again = body.is_some_and(|b| b.contains("reloadPlaybackContext"));
                assert_eq!(id.as_deref(), Some(ID), "a `player` request for another video");
                Ok(again.then(|| self.reloaded.lock().unwrap().pop_front()).flatten().unwrap_or_else(|| self.player.clone()))
            } else if url.contains("/api/stats/") {
                Ok(String::new())
            } else {
                Err(Error::Http("HTTP 404".into()))
            }
        }
    }

    const FORECAST_BREAK: &str = r#"{"adThrottled":false,"playerAds":[{"adPlacementRenderer":{"renderer":{"clientForecastingAdRenderer":{}}}}]}"#;

    /// An `adPlacements` item of this kind that holds only `renderer`. The break index is 0 before
    /// the video, 1 during it and 2 after it.
    fn placement(kind: &str, ms: &str, renderer: &str) -> Value {
        let index = ["START", "MILLISECONDS", "END"].iter().position(|k| *k == kind).unwrap();
        let url = format!("https://www.youtube.com/get_midroll_info?ei=x&token=SECRETSIG%2B{ms}&index={index}&cpn=[CPN]&m_pos_ms={ms}");
        json!({"adPlacementRenderer": {"config": {"adPlacementConfig": {"kind": format!("AD_PLACEMENT_KIND_{kind}"), "adTimeOffset": {"offsetStartMilliseconds": ms}}}, "renderer": {renderer: {"getAdBreakUrl": url}}}})
    }

    /// A forecast before the video, a break at 30 s and one after the video.
    fn breaks_player(sabr_url: &str) -> String {
        let items = json!([placement("START", "0", "clientForecastingAdRenderer"), placement("MILLISECONDS", "30000", "adBreakServiceRenderer"), placement("END", "-1", "adBreakServiceRenderer")]);
        let mut v: Value = serde_json::from_str(&player_json("OK", Some(items), vec![avc(137, 576, 1_500_000), aac(140, 128_000)])).unwrap();
        v["streamingData"]["serverAbrStreamingUrl"] = json!(sabr_url);
        v.to_string()
    }

    /// [`breaks_player`] with a break before the video in place of the forecast.
    fn start_break_player(sabr_url: &str) -> String {
        let mut v: Value = serde_json::from_str(&breaks_player(sabr_url)).unwrap();
        v["adPlacements"][0] = placement("START", "0", "adBreakServiceRenderer");
        v.to_string()
    }

    /// (index, position) of the `ad_break` requests, and whether each had a cookie.
    fn ad_break_requests(http: &Fake) -> Vec<(u64, String, bool)> {
        let recs = http.recs().into_iter().filter(|r| r.url.contains("/player/ad_break"));
        recs.map(|r| {
            assert_eq!(r.method, "POST");
            let b: Value = serde_json::from_str(r.body.as_ref().unwrap()).unwrap();
            let keys: Vec<&str> = b.as_object().unwrap().keys().map(String::as_str).collect();
            assert_eq!(keys.len(), 8, "{keys:?}");
            assert_eq!(b["params"], format!("SECRETSIG+{}", b["breakPositionMs"].as_str().unwrap()));
            assert_eq!(b["getAdBreakContext"], json!({"isSabr": true}));
            assert_eq!(b["overridePlaybackContext"], json!({"contentPlaybackContext": {"signatureTimestamp": 20114}}));
            assert!(b["currentMediaTimeMs"].is_u64());
            assert_eq!(b["context"]["client"]["clientName"], "WEB");
            (b["breakIndex"].as_u64().unwrap(), b["breakPositionMs"].as_str().unwrap().to_string(), r.headers.iter().any(|(k, _)| k == "Cookie" || k == "Authorization"))
        })
        .collect()
    }

    /// 40 s of the video in fragments of 2 s.
    fn sabr_40_s() -> crate::youtube_media::tests::Fake {
        use crate::youtube_media::tests::{AUDIO_ITAG, Fake as Sabr, Prog, VIDEO_ITAG};
        Sabr { progs: vec![Prog { video_id: ID.into(), itags: [VIDEO_ITAG, AUDIO_ITAG], count: 20, fim: true, corrupt_init: false, silent: false }], ..Sabr::default() }
    }

    /// Decision 234: the forecast is not asked for, the video plays, and the break at 30 s is
    /// asked for once, 10 s before it (decision 239). Only a forecast: the video goes on. A real ad or
    /// a failed request: it stops with `MIDROLL_MSG`, and no fragment past 30 s was given.
    #[test]
    fn a_forecast_plays_the_video_and_the_break_at_30_s_is_asked_for_once() {
        use crate::youtube_media::tests::serve;
        use std::sync::atomic::{AtomicI64, Ordering};
        let slot = r#"{"adThrottled":false,"adSlots":[{"adSlotRenderer":{}}]}"#;
        for (i, (answer, login)) in [(Some(FORECAST_BREAK), true), (Some(FORECAST_BREAK), false), (Some(slot), true), (None, true)].into_iter().enumerate() {
            let (url, _seen) = serve(sabr_40_s());
            let e = env(&format!("mid{i}"));
            let fake = Fake::new(&breaks_player(&url));
            // A failed request is tried once more (REQ-YT-028): the failure is queued twice.
            let tries = if answer.is_none() { 2 } else { 1 };
            fake.ad_breaks.lock().unwrap().extend(std::iter::repeat_n(answer.map(str::to_string), tries));
            let http = Arc::new(fake);
            let mut c = ad_cfg(&e, &http);
            if !login {
                c.cookies_file = e.dir.join("missing");
            }
            let opened = open(&c, ID, http.clone()).unwrap();
            assert!(opened.stages.is_empty() && opened.run.is_none());
            let clock = Arc::new(AtomicI64::new(crate::nfsource::CLOCK_UNSET));
            let tracks = [&opened.source.video, &opened.source.audio[0].track].map(|t| crate::nfsource::provider_of(&t.url).unwrap());
            for t in &tracks {
                t.load().unwrap();
                t.set_clock(clock.clone());
                t.begin(None);
            }
            // Fragments 0 to 14 end at 30 s. 10 s before the break is not reached yet.
            for n in 0..15 {
                clock.store((n * 1_800_000).min(19_900_000), Ordering::Relaxed);
                for t in &tracks {
                    assert!(t.segment(n as usize).unwrap().is_some());
                }
            }
            assert!(ad_break_requests(&http).is_empty(), "not before the position gets there");
            clock.store(20_000_000, Ordering::Relaxed);
            wait_for("the request", || ad_break_requests(&http).len() == tries);
            clock.store(29_500_000, Ordering::Relaxed);
            for t in &tracks {
                let r = t.segment(15);
                if answer == Some(FORECAST_BREAK) {
                    assert!(r.unwrap().is_some());
                } else {
                    assert_eq!(crate::engine::start_error_text(&r.unwrap_err(), "hint"), crate::youtube_ads::MIDROLL_MSG);
                }
            }
            assert_eq!(ad_break_requests(&http), vec![(1, "30000".to_string(), login); tries], "a failed request is tried twice, an answer once");
            let body = http.recs().into_iter().find(|r| r.url.contains("ad_break")).unwrap().body.unwrap();
            assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["currentMediaTimeMs"], 20_000);
            let verdict = if answer == Some(FORECAST_BREAK) { "play_on" } else { "stop" };
            assert!(LOG.lock().unwrap().contains(&format!("ad_break pos=30000 index=1 verdict={verdict}")));
            assert!(answer.is_some() || LOG.lock().unwrap().iter().any(|l| l.starts_with("ad_break pos=30000 index=1 failed (try 2 of 2): ") && l.ends_with("HTTP 500")));
            opened.media.close_all();
            let _ = std::fs::remove_dir_all(&e.dir);
        }
        assert!(LOG.lock().unwrap().iter().any(|l| l == "ads forecast_only=1 real=0 breaks=2 unknown=0"));
        no_secret_in_log();
    }

    /// A forecast during the video, without an `adBreakServiceRenderer`, is not asked for: the video
    /// plays through its position (REQ-YT-028, decision 234).
    #[test]
    fn a_forecast_during_the_video_is_not_asked_for() {
        use std::sync::atomic::AtomicI64;
        let (url, _seen) = crate::youtube_media::tests::serve(sabr_40_s());
        let e = env("midforecast");
        let mut v: Value = serde_json::from_str(&breaks_player(&url)).unwrap();
        v["adPlacements"] = json!([placement("MILLISECONDS", "5000", "clientForecastingAdRenderer")]);
        let http = Arc::new(Fake::new(&v.to_string()));
        let opened = open(&ad_cfg(&e, &http), ID, http.clone()).unwrap();
        let clock = Arc::new(AtomicI64::new(crate::nfsource::CLOCK_UNSET));
        for t in [&opened.source.video, &opened.source.audio[0].track].map(|t| crate::nfsource::provider_of(&t.url).unwrap()) {
            t.load().unwrap();
            t.set_clock(clock.clone());
            t.begin(None);
            for n in 0..5 {
                clock.store(n * 2_000_000 + 1, Ordering::Relaxed);
                assert!(t.segment(n as usize).unwrap().is_some());
            }
        }
        assert!(ad_break_requests(&http).is_empty());
        opened.media.close_all();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    fn wait_for(what: &str, mut f: impl FnMut() -> bool) {
        let t0 = Instant::now();
        while !f() {
            assert!(t0.elapsed() < Duration::from_secs(10), "timeout: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    type Provider = Arc<dyn crate::nfsource::SegmentProvider>;

    /// The tracks (video, audio) of `src` as a new engine starts them, and its clock.
    fn start_tracks(src: &Source) -> ([Provider; 2], Arc<std::sync::atomic::AtomicI64>) {
        let clock = Arc::new(std::sync::atomic::AtomicI64::new(crate::nfsource::CLOCK_UNSET));
        let tracks = [&src.video, &src.audio[0].track].map(|t| crate::nfsource::provider_of(&t.url).unwrap());
        for t in &tracks {
            t.load().unwrap();
            t.set_clock(clock.clone());
            t.begin(None);
        }
        (tracks, clock)
    }

    /// The `ad_break` response with ads as Y-ADS-OBS12 saw it: `adSlots` → `instreamVideoAdRenderer` →
    /// `playerVars` → `player_response`. The trigger event is not the one of a pre-roll ad.
    fn ad_slots(ads: &[(&str, &str)]) -> String {
        let slots: Vec<Value> = ads
            .iter()
            .map(|(id, url)| {
                let mut item = ad_item_at(id, Some(5000), url);
                let instream = item["adPlacementRenderer"]["renderer"].take();
                json!({"adSlotRenderer": {"adSlotMetadata": {"slotType": "SLOT_TYPE_PLAYER_BYTES", "triggerEvent": "SLOT_TRIGGER_EVENT_TEST"}, "fulfillmentContent": {"fulfilledLayout": instream}}})
            })
            .collect();
        json!({"adThrottled": false, "adSlots": slots}).to_string()
    }

    type SabrSeen = Arc<Mutex<Vec<crate::youtube_media::tests::Seen>>>;

    /// A playback of 120 s with a break at 30 s that has 2 ads.
    struct MidrollRun {
        e: Env,
        http: Arc<Fake>,
        opened: Opened,
        video: SabrSeen,
        ads: [SabrSeen; 2],
    }

    /// The `ad_break` response has the items Y-ADS-MIDROLL saw at 204500: slots without a video and
    /// 2 ads. `broken_ad`: the init segment of ad 1 is broken.
    fn midroll_run(tag: &str, login: bool, broken_ad: bool) -> MidrollRun {
        use crate::youtube_media::tests::{Fake as Sabr, Prog, serve};
        let prog = |id: &str, itags: [i32; 2], count: usize, corrupt_init: bool| Sabr { progs: vec![Prog { video_id: id.into(), itags, count, fim: true, corrupt_init, silent: false }], ..Sabr::default() };
        let (url, video) = serve(prog(ID, [137, 140], 60, false));
        let (url1, ad1) = serve(prog("adAAAAAAAA1", [160, 140], 3, broken_ad));
        let (url2, ad2) = serve(prog("adBBBBBBBB2", [160, 140], 3, false));
        let e = env(tag);
        let fake = Fake::new(&breaks_player(&url));
        let mut resp: Value = serde_json::from_str(&ad_slots(&[("adAAAAAAAA1", &url1), ("adBBBBBBBB2", &url2)])).unwrap();
        resp["adSlots"].as_array_mut().unwrap().splice(0..0, crate::youtube_ads::tests::slots_without_a_video());
        fake.ad_breaks.lock().unwrap().push_back(Some(resp.to_string()));
        let http = Arc::new(fake);
        let mut c = ad_cfg(&e, &http);
        if !login {
            c.cookies_file = e.dir.join("missing");
        }
        let opened = open(&c, ID, http.clone()).unwrap();
        MidrollRun { e, http, opened, video, ads: [ad1, ad2] }
    }

    impl MidrollRun {
        /// Plays the video to the break and gives what plays there. The fragment at 30 s is asked
        /// for all the time and not given.
        fn to_the_break(&self) -> Midroll {
            let m = self.opened.midrolls.as_ref().unwrap();
            m.enable();
            let (tracks, clock) = start_tracks(&self.opened.source);
            for n in 0..15 {
                clock.store(n * 2_000_000, Ordering::Relaxed);
                self.opened.reporter.observe(snap(Some(n as f64 * 2.0), false, false, 0));
                if n == 10 {
                    wait_for("ad_break at 20 s", || !ad_break_requests(&self.http).is_empty());
                }
                for t in &tracks {
                    assert!(t.segment(n as usize).unwrap().is_some());
                }
                assert!(m.due(false).is_none());
            }
            let waiting = tracks.clone().map(|t| std::thread::spawn(move || t.segment(15)));
            clock.store(29_950_000, Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(150));
            assert!(m.due(false).is_none());
            clock.store(30_000_000, Ordering::Relaxed);
            let mut due = None;
            wait_for("the break", || {
                due = m.due(false);
                due.is_some()
            });
            assert!(m.due(false).is_none(), "once");
            assert!(waiting.iter().all(|h| !h.is_finished()), "a fragment from 30 s on was given");
            tracks.iter().for_each(|t| t.close());
            for h in waiting {
                assert!(h.join().unwrap().unwrap().is_none());
            }
            due.unwrap()
        }

        fn watchtimes(&self) -> Vec<String> {
            stat_urls(&self.http).into_iter().filter(|u| u.contains("/watchtime?")).collect()
        }

        fn end(self) {
            self.opened.media.close_all();
            no_secret_in_log();
            let _ = std::fs::remove_dir_all(&self.e.dir);
        }
    }

    /// REQ-YT-083 version 2, decision 239: the request 10 s before the break, the video to 30 s, ad 1,
    /// ad 2, the video from 30 s on its own configuration; no `watchtime` during the ads, no new
    /// `player` request, and no 2nd `ad_break` when the break is played over again.
    #[test]
    fn a_midroll_break_plays_its_ads_and_the_video_goes_on_from_there() {
        for login in [true, false] {
            let r = midroll_run(if login { "midads" } else { "midadsanon" }, login, false);
            let m = r.to_the_break();
            assert_eq!(ad_break_requests(&r.http), [(1, "30000".to_string(), login)]);
            let body = r.http.recs().into_iter().find(|x| x.url.contains("ad_break")).unwrap().body.unwrap();
            assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["currentMediaTimeMs"], 20_000);
            assert_eq!((m.pos_ms, m.resume_us), (30_000, 30_000_000));
            assert_eq!(m.stages.iter().map(|s| (s.n, s.m, s.source.name.as_str())).collect::<Vec<_>>(), [(1, 2, "youtube-ad1"), (2, 2, "youtube-ad2")]);

            // The ads, each in its own stream from 0 on.
            let video_requests = r.video.lock().unwrap().len();
            std::thread::sleep(Duration::from_millis(100));
            let watch = r.watchtimes().len();
            for (i, s) in m.stages.iter().enumerate() {
                assert!(r.ads[i].lock().unwrap().is_empty(), "ad {} was asked for before its stage", i + 1);
                let (tracks, clock) = start_tracks(&s.source);
                for n in 0..3 {
                    clock.store(n * 2_000_000, Ordering::Relaxed);
                    m.run.observe(&snap(Some(n as f64 * 2.0), false, false, 0));
                    for t in &tracks {
                        assert!(t.segment(n as usize).unwrap().is_some());
                    }
                }
                tracks.iter().for_each(|t| t.close());
                let seen = r.ads[i].lock().unwrap();
                assert_eq!((seen[0].player_ms, seen[0].ustreamer.as_deref()), (0, Some(&AD_USTREAMER[..])));
                drop(seen);
                assert_eq!(m.run.stage_ended(), i == 0, "is another ad next?");
            }
            assert_eq!(r.watchtimes().len(), watch, "a watchtime of the video during the ads");
            assert_eq!(r.video.lock().unwrap().len(), video_requests, "a request of the video during the ads");

            // The video again: a new engine, which starts at 0 and then seeks to the break.
            r.opened.reporter.resume_at(30.0);
            let src = r.opened.midrolls.as_ref().unwrap().resume(m.pos_ms, m.resume_us).unwrap();
            let (tracks, clock) = start_tracks(&src);
            r.opened.reporter.observe(snap(Some(0.0), false, false, 0));
            tracks.iter().for_each(|t| t.begin(Some(m.resume_us)));
            for t in &tracks {
                assert!(t.segment(15).unwrap().is_some());
            }
            let first = r.video.lock().unwrap()[video_requests].clone();
            assert!((29_000..=31_000).contains(&first.player_ms), "{}", first.player_ms);
            assert_eq!(first.ustreamer.as_deref(), Some(&[1, 2, 3, 4][..]));
            r.opened.reporter.observe(snap(Some(30.0), false, false, 0));

            // Back to 20 s and over the break.
            tracks.iter().for_each(|t| t.begin(Some(20_000_000)));
            for n in 10..20 {
                clock.store(n * 2_000_000 + 1, Ordering::Relaxed);
                for t in &tracks {
                    assert!(t.segment(n as usize).unwrap().is_some());
                }
                assert!(r.opened.midrolls.as_ref().unwrap().due(false).is_none());
            }
            assert_eq!(ad_break_requests(&r.http).len(), 1);
            assert_eq!(player_requests(&r.http).iter().filter(|x| !x.url.contains("ad_break")).count(), 1);
            r.opened.reporter.finish();
            for u in r.watchtimes() {
                let cmt: f64 = param(&u, "cmt").unwrap().parse().unwrap();
                assert!((3.0..=30.0).contains(&cmt), "{u}");
            }
            assert!(LOG.lock().unwrap().iter().any(|l| l == "midroll index=1 pos=30000 ads=2 itags=160+140,160+140"));
            r.end();
        }
    }

    /// REQ-YT-083 (8) on the connection: from 20 s a seek to 50 s, over the break. The ads are due, no
    /// fragment of the video is given before, and the video goes on at 50 s after 1 `ad_break`.
    #[test]
    fn a_seek_over_the_break_goes_on_at_its_target() {
        for login in [true, false] {
            let r = midroll_run("midseek", login, false);
            let m = r.opened.midrolls.as_ref().unwrap();
            m.enable();
            let (tracks, clock) = start_tracks(&r.opened.source);
            for n in 0..=10usize {
                clock.store(n as i64 * 2_000_000, Ordering::Relaxed);
                assert!(tracks.iter().all(|t| t.segment(n).unwrap().is_some()));
            }
            tracks.iter().for_each(|t| t.begin(Some(50_000_000)));
            let waiting = tracks.clone().map(|t| std::thread::spawn(move || t.segment(25)));
            let mut due = None;
            wait_for("the break", || {
                due = m.due(false);
                due.is_some()
            });
            let due = due.unwrap();
            assert_eq!((due.pos_ms, due.resume_us, due.stages.len()), (30_000, 50_000_000, 2));
            tracks.iter().for_each(|t| t.close());
            assert!(waiting.into_iter().all(|h| h.join().unwrap().unwrap().is_none()));
            let before = r.video.lock().unwrap().len();
            let (tracks, _) = start_tracks(&m.resume(due.pos_ms, due.resume_us).unwrap());
            tracks.iter().for_each(|t| t.begin(Some(due.resume_us)));
            assert!(tracks.iter().all(|t| t.segment(25).unwrap().is_some()));
            let first = r.video.lock().unwrap()[before].player_ms;
            assert!((49_000..=51_000).contains(&first), "{first}");
            assert_eq!(ad_break_requests(&r.http).len(), 1);
            r.end();
        }
    }

    /// Skip in ad 1: ad 2 is not asked for, and the video goes on from the break. From the skip on, a
    /// segment of a video that no list names does not stop the play (REQ-FML-030).
    #[test]
    fn a_skip_in_the_first_midroll_ad_leaves_out_the_second() {
        use crate::youtube_media::tests::unlisted_stops_now;
        for login in [true, false] {
            let r = midroll_run("midskip", login, false);
            let mut m = r.to_the_break();
            let (tracks, _) = start_tracks(&m.stages[0].source);
            m.run.observe(&snap(Some(0.0), false, false, 0));
            m.run.observe(&snap(Some(5.0), false, false, 0));
            assert!(unlisted_stops_now(&r.opened.media), "before the skip");
            assert!(m.run.skip() && !m.run.stage_ended());
            assert!(!unlisted_stops_now(&r.opened.media), "after the skip");
            assert_eq!(m.run.phase(), crate::youtube_ads::Phase::Content);
            tracks.iter().for_each(|t| t.close());
            m.stages.drain(..).for_each(AdStage::close);
            let src = r.opened.midrolls.as_ref().unwrap().resume(m.pos_ms, m.resume_us).unwrap();
            let (tracks, _) = start_tracks(&src);
            for t in &tracks {
                t.begin(Some(m.resume_us));
            }
            for t in &tracks {
                assert!(t.segment(15).unwrap().is_some());
            }
            assert!(r.ads[1].lock().unwrap().is_empty());
            // Stopped before the video is back at the break: no last `watchtime` (it was at 28 s).
            r.opened.reporter.finish();
            assert!(!r.watchtimes().is_empty() && r.watchtimes().iter().all(|u| param(u, "cmt").as_deref() != Some("28.000")), "{:?}", r.watchtimes());
            r.end();
        }
    }

    /// A seek over 2 breaks plays both, one after the other (decision 239). The skip of the first one
    /// does not count for the second one: there a segment of a video that no list names stops the play.
    #[test]
    fn a_skip_after_a_seek_over_2_breaks_counts_for_the_first_only() {
        use crate::youtube_media::tests::{Fake as Sabr, Prog, serve, unlisted_stops_now};
        let r = midroll_run("mid2skip", true, false);
        let (url3, _) = serve(Sabr { progs: vec![Prog { video_id: "adCCCCCCCC3".into(), itags: [160, 140], count: 3, fim: true, corrupt_init: false, silent: false }], ..Sabr::default() });
        r.http.ad_breaks.lock().unwrap().push_back(Some(ad_slots(&[("adCCCCCCCC3", &url3)])));
        let m = r.opened.midrolls.as_ref().unwrap();
        m.enable();
        assert_eq!(m.gate.add(&[AdBreak { index: 2, pos_ms: 40_000, token: "SECRETSIG+40000".into() }]), 1);
        let to_a_break = |tracks: &[Provider; 2]| {
            tracks.iter().for_each(|t| t.begin(Some(50_000_000)));
            let waiting = tracks.clone().map(|t| std::thread::spawn(move || t.segment(25)));
            let mut due = None;
            wait_for("the break", || {
                due = m.due(false);
                due.is_some()
            });
            tracks.iter().for_each(|t| t.close());
            assert!(waiting.into_iter().all(|h| h.join().unwrap().unwrap().is_none()));
            due.unwrap()
        };
        let (tracks, _) = start_tracks(&r.opened.source);
        assert!(tracks.iter().all(|t| t.segment(0).unwrap().is_some()));

        let mut first = to_a_break(&tracks);
        assert_eq!((first.pos_ms, first.resume_us, first.stages.len()), (30_000, 50_000_000, 2));
        let (ad, _) = start_tracks(&first.stages[0].source);
        first.run.observe(&snap(Some(0.0), false, false, 0));
        first.run.observe(&snap(Some(5.0), false, false, 0));
        assert!(unlisted_stops_now(&r.opened.media), "before the skip of break 1");
        assert!(first.run.skip());
        assert!(!unlisted_stops_now(&r.opened.media), "after the skip of break 1");
        ad.iter().for_each(|t| t.close());
        first.stages.drain(..).for_each(AdStage::close);

        let (tracks, _) = start_tracks(&m.resume(first.pos_ms, first.resume_us).unwrap());
        let second = to_a_break(&tracks);
        assert_eq!((second.pos_ms, second.resume_us, second.stages.len()), (40_000, 50_000_000, 1));
        let (ad, _) = start_tracks(&second.stages[0].source);
        assert!(unlisted_stops_now(&r.opened.media), "nobody skipped break 2");
        ad.iter().for_each(|t| t.close());

        let (tracks, _) = start_tracks(&m.resume(second.pos_ms, second.resume_us).unwrap());
        tracks.iter().for_each(|t| t.begin(Some(second.resume_us)));
        assert!(tracks.iter().all(|t| t.segment(25).unwrap().is_some()));
        r.end();
    }

    /// An ad whose data is broken gives an error, and the video gets nothing more.
    #[test]
    fn a_broken_midroll_ad_is_an_error_and_the_video_does_not_go_on() {
        for login in [true, false] {
            let r = midroll_run("midbroken", login, true);
            let m = r.to_the_break();
            let n = r.video.lock().unwrap().len();
            let ad = crate::nfsource::provider_of(&m.stages[0].source.video.url).unwrap();
            assert!(ad.load().is_err());
            std::thread::sleep(Duration::from_millis(200));
            assert_eq!(r.video.lock().unwrap().len(), n);
            r.end();
        }
    }

    /// One ad of the 2 cannot be played: the video stops at the break, also with a receiver. So it
    /// does without a receiver (the browse window). The engine stops before the break: this is an error
    /// in the video, so 1 last `watchtime` goes out with the position there, and nothing after it.
    #[test]
    fn a_midroll_ad_that_cannot_be_played_or_has_no_receiver_stops() {
        for (tag, receiver, login) in [("midbad", true, true), ("midbad", true, false), ("midnorecv", false, true), ("midnorecv", false, false)] {
            let (url, _) = crate::youtube_media::tests::serve(sabr_40_s());
            let e = env(tag);
            let mut v: Value = serde_json::from_str(&ad_slots(&[("adAAAAAAAA1", "http://127.0.0.1:9/sabr"), ("adBBBBBBBB2", "http://127.0.0.1:9/sabr")])).unwrap();
            if receiver {
                v["adSlots"][1]["adSlotRenderer"]["fulfillmentContent"]["fulfilledLayout"]["instreamVideoAdRenderer"]["playerVars"] = json!("length_seconds=10");
            }
            let fake = Fake::new(&breaks_player(&url));
            fake.ad_breaks.lock().unwrap().push_back(Some(v.to_string()));
            let http = Arc::new(fake);
            let mut c = ad_cfg(&e, &http);
            if !login {
                c.cookies_file = e.dir.join("missing");
            }
            let opened = open(&c, ID, http.clone()).unwrap();
            let m = opened.midrolls.clone().unwrap();
            if receiver {
                m.enable();
            }
            let (tracks, clock) = start_tracks(&opened.source);
            for t in &tracks {
                assert!(t.segment(14).unwrap().is_some());
            }
            clock.store(29_500_000, Ordering::Relaxed);
            for t in &tracks {
                assert_eq!(crate::engine::start_error_text(&t.segment(15).unwrap_err(), "hint"), crate::youtube_ads::MIDROLL_MSG, "{tag}");
            }
            assert!(m.due(false).is_none());
            opened.reporter.observe(snap(Some(29.5), false, false, 0));
            opened.reporter.observe(snap(Some(29.6), false, false, 0));
            // As `youtube_open::EngineEnd` does; then 60 s more.
            opened.reporter.close();
            for s in 0..=60 {
                opened.reporter.observe(snap(Some(29.6 + f64::from(s)), s % 2 == 1, false, 0));
            }
            opened.reporter.finish();
            let watch: Vec<_> = stat_urls(&http).iter().filter(|u| u.contains("/watchtime?")).map(|u| (param(u, "cmt"), param(u, "final"))).collect();
            assert_eq!(watch, [(Some("29.500".to_string()), None), (Some("29.600".to_string()), None)], "{tag}");
            opened.media.close_all();
            no_secret_in_log();
            let _ = std::fs::remove_dir_all(&e.dir);
        }
    }

    /// Decision 242: the engine has the fragments up to 40 s when a new `player` response adds a break
    /// at 30 s that stops. The play stops at 30 s with `MIDROLL_MSG`, and nothing starts the video again.
    #[test]
    fn a_break_added_after_its_fragments_were_given_stops_the_play() {
        let (url, _) = crate::youtube_media::tests::serve(sabr_40_s());
        let e = env("midlate");
        let mut v: Value = serde_json::from_str(&breaks_player(&url)).unwrap();
        v["adPlacements"] = json!([]);
        let fake = Fake::new(&v.to_string());
        fake.ad_breaks.lock().unwrap().push_back(Some(r#"{"adSlots":[{"adSlotRenderer":{}}]}"#.into()));
        let http = Arc::new(fake);
        let opened = open(&ad_cfg(&e, &http), ID, http.clone()).unwrap();
        let m = opened.midrolls.clone().unwrap();
        m.enable();
        let (tracks, clock) = start_tracks(&opened.source);
        for n in 0..20usize {
            clock.store((n as i64 * 2_000_000).min(28_000_000), Ordering::Relaxed);
            assert!(tracks.iter().all(|t| t.segment(n).unwrap().is_some()));
        }
        // As `Reload::run` does.
        let new = placement("MILLISECONDS", "30000", "adBreakServiceRenderer");
        let new = crate::youtube_ads::parse_placements(&json!({"adPlacements": [new]}), Some(1080)).breaks.mid;
        assert_eq!(m.gate.add(&new), 1);
        wait_for("the answer", || m.gate.stops_at(30_000));
        opened.reporter.observe(snap(Some(28.0), false, false, 0));
        clock.store(29_958_000, Ordering::Relaxed);
        opened.reporter.observe(snap(Some(29.958), false, false, 0));
        assert!(m.due(false).is_none(), "one frame before the break");
        clock.store(30_000_000, Ordering::Relaxed);
        let due = m.due(false).expect("the play stops");
        assert_eq!((due.pos_ms, due.stages.len()), (30_000, 0));
        // The play ends at the break: no last `watchtime`, only the one that was due at 28 s.
        opened.reporter.finish();
        let watch: Vec<_> = stat_urls(&http).iter().filter(|u| u.contains("/watchtime?")).map(|u| param(u, "cmt")).collect();
        assert_eq!(watch, [Some("28.000".to_string())]);
        let err = m.resume(due.pos_ms, due.resume_us).err().unwrap();
        assert_eq!(err.to_string(), crate::youtube_ads::MIDROLL_MSG);
        assert_eq!(ad_break_requests(&http).len(), 1);
        opened.media.close_all();
        no_secret_in_log();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// REQ-FML-034, decision 240: 2 breaks before the video at the same position are asked for once.
    #[test]
    fn two_start_breaks_at_one_position_are_asked_for_once() {
        let e = env("startonce");
        let mut v: Value = serde_json::from_str(&start_break_player("http://127.0.0.1:9/sabr")).unwrap();
        let first = v["adPlacements"][0].clone();
        v["adPlacements"].as_array_mut().unwrap().insert(1, first);
        let http = Fake::new(&v.to_string());
        let p = prepare(&ad_cfg(&e, &http), ID).unwrap();
        assert_eq!((p.breaks.start.len(), p.ads.len()), (2, 0));
        assert_eq!(ad_break_requests(&http), [(0, "0".to_string(), true)]);
        no_secret_in_log();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// REQ-FML-033 (c): beside an ad that can be played, only the controls of an ad
    /// (`SLOT_TYPE_IN_PLAYER`, `LAYOUT_ID_ENTERED`) are left to the log. Any other item without a
    /// video stops.
    #[test]
    fn a_midroll_item_without_a_video_stops_but_for_the_controls_of_an_ad() {
        let (player, controls) = ("SLOT_TYPE_PLAYER_BYTES", "SLOT_TYPE_IN_PLAYER");
        let (entered, other) = ("SLOT_TRIGGER_EVENT_LAYOUT_ID_ENTERED", "SLOT_TRIGGER_EVENT_TEST");
        let e = env("midslots");
        let http = Fake::new(&breaks_player("http://127.0.0.1:9/sabr"));
        let p = prepare(&ad_cfg(&e, &http), ID).unwrap();
        let breaks = AdBreaks { client: p.client.clone(), cpn: p.cpn.clone(), sts: p.sts, log: capture };
        for (slot_type, event, plays) in [(controls, entered, true), (player, other, false), (player, entered, false), (controls, other, false)] {
            let mut v: Value = serde_json::from_str(&ad_slots(&[("adAAAAAAAA1", "http://127.0.0.1:9/sabr")])).unwrap();
            v["adSlots"].as_array_mut().unwrap().push(json!({"adSlotRenderer": {"adSlotMetadata": {"slotType": slot_type, "triggerEvent": event}, "fulfillmentContent": {"newAdLayoutRenderer": {}}}}));
            http.ad_breaks.lock().unwrap().push_back(Some(v.to_string()));
            let verdict = breaks.during_video(&http, &p.breaks.mid[0], 20_000, 1080);
            match verdict {
                BreakVerdict::Ads(ads) => assert!(plays && ads.len() == 1, "{slot_type} {event}"),
                v => assert!(!plays && v == BreakVerdict::Stop, "{slot_type} {event}"),
            }
        }
        no_secret_in_log();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// Decision 243: a mid-roll response with only slots above the feed and controls plays on, past
    /// the break. With one more item that is not known, it stops.
    #[test]
    fn a_midroll_break_with_only_slots_without_a_video_plays_on() {
        let slots = crate::youtube_ads::tests::slots_without_a_video();
        let (url, _) = crate::youtube_media::tests::serve(sabr_40_s());
        let e = env("midfeed");
        let http = Arc::new(Fake::new(&breaks_player(&url)));
        let answer = |items: &[Value]| http.ad_breaks.lock().unwrap().push_back(Some(json!({"adSlots": items}).to_string()));
        let c = ad_cfg(&e, &http);
        let p = prepare(&c, ID).unwrap();
        let breaks = AdBreaks { client: p.client.clone(), cpn: p.cpn.clone(), sts: p.sts, log: capture };
        let verdict = |items: &[Value]| {
            answer(items);
            breaks.during_video(&*http, &p.breaks.mid[0], 20_000, 1080)
        };
        assert_eq!(verdict(&slots), BreakVerdict::PlayOn);
        assert_eq!(verdict(&[json!({"x": {"clientForecastingAdRenderer": {}}}), slots[0].clone()]), BreakVerdict::PlayOn);
        let unknown = json!({"adSlotRenderer": {"adSlotMetadata": {"slotType": "SLOT_TYPE_X"}}});
        assert_eq!(verdict(&[slots.clone(), vec![unknown]].concat()), BreakVerdict::Stop);

        answer(&slots);
        let opened = open(&c, ID, http.clone()).unwrap();
        let m = opened.midrolls.clone().unwrap();
        m.enable();
        let (tracks, clock) = start_tracks(&opened.source);
        clock.store(29_500_000, Ordering::Relaxed);
        for t in &tracks {
            assert!(t.segment(14).unwrap().is_some());
            assert!(t.segment(15).unwrap().is_some(), "the fragment at the break");
        }
        clock.store(30_000_000, Ordering::Relaxed);
        assert!(m.due(false).is_none());
        opened.media.close_all();
        no_secret_in_log();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// The new engine of a video that goes on starts at 0: no report until it is back at the break,
    /// unless the user seeks; then the reports go on, with the same nonce.
    #[test]
    fn reporter_goes_on_after_a_break_without_a_report_for_the_new_engine() {
        for user_seeks in [false, true] {
            let e = env("goeson");
            let http = Arc::new(Fake::new(&player_json("OK", None, good_formats())));
            let p = prepare(&cfg(&e, &http, "ok"), ID).unwrap();
            let rep = StatsReporter::start(Stats::new(p.tracking.clone()), 600.0, http.clone(), p.client.clone(), capture);
            rep.observe(snap(Some(0.0), false, false, 3));
            rep.observe(snap(Some(4.0), false, false, 3));
            rep.resume_at(30.0);
            rep.observe(snap(Some(0.0), false, false, 0));
            rep.observe(snap(Some(0.0), true, false, 0));
            if user_seeks {
                rep.observe(snap(Some(10.0), false, false, 1));
            } else {
                rep.observe(snap(Some(30.0), false, false, 0));
            }
            rep.finish();
            let urls = stat_urls(&http);
            assert_eq!(urls.iter().filter(|u| u.contains("/playback?")).count(), 1, "{urls:?}");
            let last = param(urls.last().unwrap(), "cmt");
            // The start, 4 s, back in the video, and the stop there.
            assert_eq!((urls.len(), last.as_deref()), (4, Some(if user_seeks { "10.000" } else { "30.000" })), "{urls:?}");
            assert_eq!(param(&urls[0], "cpn"), param(&urls[2], "cpn"));
            let _ = std::fs::remove_dir_all(&e.dir);
        }
    }

    /// The break after the video is asked for once, when the video played to its end.
    #[test]
    fn the_break_after_the_video_is_asked_for_at_the_end() {
        let e = env("endbreak");
        let http = Arc::new(Fake::new(&breaks_player("http://127.0.0.1:9/sabr")));
        let opened = open(&ad_cfg(&e, &http), ID, http.clone()).unwrap();
        opened.reporter.observe(snap(Some(59.0), false, false, 0));
        opened.reporter.observe(snap(Some(60.0), false, true, 0));
        opened.reporter.observe(snap(Some(60.0), false, true, 0));
        opened.reporter.finish();
        assert_eq!(ad_break_requests(&http), [(2, "-1".to_string(), true)]);
        // The same nonce as the statistics.
        let bodies = http.recs().into_iter().filter(|r| r.url.contains("ad_break")).map(|r| serde_json::from_str::<Value>(&r.body.unwrap()).unwrap()["clientPlaybackNonce"].as_str().map(str::to_string));
        let cpn = param(&stat_urls(&http)[0], "cpn");
        assert!(cpn.is_some() && bodies.into_iter().all(|b| b == cpn));
        opened.media.close_all();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// Decision 232: the reload comes with the first request of the video. A new mid-roll position
    /// is asked for once and holds the fragments; the same positions are asked for once as before.
    /// A new break after the video is asked for at the end, a new one before the video is not.
    #[test]
    fn a_reload_adds_its_new_breaks_and_does_not_ask_again_for_the_old() {
        use crate::youtube_media::tests::{Fake as Sabr, serve};
        use std::sync::atomic::AtomicI64;
        let mid = |ms: &str| placement("MILLISECONDS", ms, "adBreakServiceRenderer");
        let (start, end) = (placement("START", "0", "adBreakServiceRenderer"), placement("END", "-1", "adBreakServiceRenderer"));
        let slot = r#"{"adSlots":[{"adSlotRenderer":{}}]}"#;
        type Case<'a> = (Vec<Value>, Vec<Value>, Option<&'a str>, &'a [(u64, &'a str)]);
        let cases: [Case; 4] = [
            (vec![mid("4000")], vec![mid("4000"), mid("10000")], None, &[(1, "4000"), (1, "10000")]),
            (vec![mid("4000")], vec![mid("4000")], None, &[(1, "4000")]),
            // No break in the first response.
            (vec![], vec![start, mid("4000"), end], None, &[(1, "4000"), (2, "-1")]),
            // The new break is in the fragment the reload was for, and has an ad.
            (vec![], vec![mid("1000")], Some(slot), &[(1, "1000")]),
        ];
        for (i, (old, new, answer, want)) in cases.into_iter().enumerate() {
            let (old_url, _) = serve(Sabr { reload: Some(RELOAD_TOKEN), ..Sabr::default() });
            let (new_url, _) = serve(sabr_40_s());
            let player = |url: &str, items: Vec<Value>| {
                let mut v: Value = serde_json::from_str(&breaks_player(url)).unwrap();
                v["adPlacements"] = json!(items);
                v.to_string()
            };
            let e = env(&format!("reloadbreaks{i}"));
            let fake = Fake::new(&player(&old_url, old));
            fake.reloaded.lock().unwrap().push_back(player(&new_url, new));
            fake.ad_breaks.lock().unwrap().extend(answer.map(|a| Some(a.to_string())));
            let http = Arc::new(fake);
            let opened = open(&ad_cfg(&e, &http), ID, http.clone()).unwrap();
            let clock = Arc::new(AtomicI64::new(crate::nfsource::CLOCK_UNSET));
            let tracks = [&opened.source.video, &opened.source.audio[0].track].map(|t| crate::nfsource::provider_of(&t.url).unwrap());
            for t in &tracks {
                t.load().unwrap();
                t.set_clock(clock.clone());
                t.begin(None);
            }
            if answer.is_some() {
                let err = tracks[0].segment(0).unwrap_err();
                assert_eq!(crate::engine::start_error_text(&err, "hint"), crate::youtube_ads::MIDROLL_MSG);
            } else {
                for n in 0..8 {
                    clock.store(n * 2_000_000 + 1, Ordering::Relaxed);
                    for t in &tracks {
                        assert!(t.segment(n as usize).unwrap().is_some());
                    }
                }
                opened.reporter.observe(snap(Some(60.0), false, true, 0));
            }
            opened.reporter.finish();
            let asked = ad_break_requests(&http);
            assert_eq!(asked.iter().map(|r| (r.0, r.1.as_str())).collect::<Vec<_>>(), want, "case {i}");
            opened.media.close_all();
            let _ = std::fs::remove_dir_all(&e.dir);
        }
        let log = LOG.lock().unwrap().clone();
        for line in ["reload n=1 new breaks mid=1 end=1", "reload n=1 new break before the video: not asked for, the play has started"] {
            assert!(log.iter().any(|l| l == line), "{line}");
        }
        no_secret_in_log();
    }

    /// The `ad_break` before the video has a playable ad: it is a stage in front of the video, and
    /// a new `player` response (part 46) keeps it. An ad that cannot be played, or a failed
    /// request, stops before any SABR request.
    #[test]
    fn the_break_before_the_video_gives_an_ad_stage_or_stops() {
        use crate::youtube_media::tests::{Fake as Sabr, Prog, serve};
        let prog = |id: &str, itags: [i32; 2]| Prog { video_id: id.into(), itags, count: 3, fim: true, corrupt_init: false, silent: false };
        let (reload_url, _) = serve(Sabr { reload: Some(RELOAD_TOKEN), ..Sabr::default() });
        let (main_url, _) = serve(Sabr { progs: vec![prog(ID, [137, 140])], ..Sabr::default() });
        let (ad_url, ad_seen) = serve(Sabr { progs: vec![prog("adAAAAAAAA1", [160, 140])], ..Sabr::default() });
        let mut ad = ad_item_at("adAAAAAAAA1", None, &ad_url);
        let instream = ad["adPlacementRenderer"]["renderer"].take();
        let slot = json!({"adSlotRenderer": {"adSlotMetadata": {"slotType": "SLOT_TYPE_PLAYER_BYTES", "triggerEvent": "SLOT_TRIGGER_EVENT_BEFORE_CONTENT"}, "fulfillmentContent": instream}});
        let e = env("prebreak");
        let fake = Fake::new(&start_break_player(&reload_url));
        fake.reloaded.lock().unwrap().push_back(start_break_player(&main_url));
        fake.ad_breaks.lock().unwrap().push_back(Some(json!({"adThrottled": false, "adSlots": [slot]}).to_string()));
        let http = Arc::new(fake);
        let opened = open(&ad_cfg(&e, &http), ID, http.clone()).unwrap();
        assert_eq!((opened.stages.len(), opened.run.is_some()), (1, true));
        crate::nfsource::provider_of(&opened.stages[0].source.video.url).unwrap().load().unwrap();
        assert!(!ad_seen.lock().unwrap().is_empty());
        assert_eq!(ad_break_requests(&http), [(0, "0".to_string(), true)], "not asked for again after the reload");
        opened.media.close_all();

        for answer in [Some(r#"{"adSlots":[{"adSlotRenderer":{}}]}"#), Some("not json"), None] {
            let (url, seen) = serve(Sabr::default());
            let fake = Fake::new(&start_break_player(&url));
            // A failed request (no answer) is tried once more: the failure is queued twice.
            fake.ad_breaks.lock().unwrap().extend(std::iter::repeat_n(answer.map(str::to_string), if answer.is_none() { 2 } else { 1 }));
            let http = Arc::new(fake);
            assert_eq!(open(&ad_cfg(&e, &http), ID, http.clone()).err(), Some(Error::Ads), "{answer:?}");
            assert!(seen.lock().unwrap().is_empty());
        }
        no_secret_in_log();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// Decision 234: a break whose URL lacks a parameter stops before any request for it; the log
    /// has the names only.
    #[test]
    fn a_break_without_a_token_stops() {
        let e = env("notoken");
        let http = Fake::new(&breaks_player("http://127.0.0.1:9/sabr").replace("&token=SECRETSIG", "&x=SECRETSIG"));
        assert_eq!(prepare(&ad_cfg(&e, &http), ID).err(), Some(Error::Ads));
        assert!(ad_break_requests(&http).is_empty());
        assert!(LOG.lock().unwrap().iter().any(|l| l == "ads stop: break has no token (keys: ei,x,index,cpn,m_pos_ms)"));
        no_secret_in_log();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// Without the switch a break position stops and is logged as on main; no `ad_break`.
    #[test]
    fn breaks_without_the_switch_stop_as_before() {
        static OFF: Mutex<Vec<String>> = Mutex::new(Vec::new());
        let e = env("breaksoff");
        let http = Fake::new(&breaks_player("http://127.0.0.1:9/sabr"));
        let c = Config { log: |l| OFF.lock().unwrap().push(l.into()), ..cfg(&e, &http, "ok") };
        assert_eq!(prepare(&c, ID).err(), Some(Error::Ads));
        assert!(ad_break_requests(&http).is_empty());
        let log: Vec<String> = OFF.lock().unwrap().iter().filter(|l| l.starts_with("ads")).cloned().collect();
        assert_eq!(log, ["ads forecast_only=1 real=0 unknown=2", "ads stop: preroll is empty"]);
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// `lastModified` of the ads' 140, not the video's.
    const AD_LMT: u64 = 1_700_000_000_000_001;

    /// The ads' configuration: 4 bytes whose standard base64 is not URL-safe.
    const AD_USTREAMER: [u8; 4] = [0xfb, 0xff, 0xfe, 7];
    const AD_USTREAMER_B64: &str = "+//+Bw==";

    /// The `player_response` in the `playerVars` of an ad.
    fn ad_player_response(sabr_url: &str) -> Value {
        let mut audio = aac(140, 130_000);
        audio["lastModified"] = json!(AD_LMT.to_string());
        let mut drc = aac(140, 200_000);
        drc["isDrc"] = json!(true);
        json!({
            "streamingData": {"serverAbrStreamingUrl": sabr_url, "adaptiveFormats": [fmt_json(278, "video/webm; codecs=\"vp9\"", 144, 900_000), avc(160, 144, 100_000), drc, audio, aac(139, 48_000)]},
            "playerConfig": {"mediaCommonConfig": {"mediaUstreamerRequestConfig": {"videoPlaybackUstreamerConfig": AD_USTREAMER_B64}}},
        })
    }

    fn ad_cfg<'a>(e: &Env, http: &'a Fake) -> Config<'a> {
        Config { ads: true, ..cfg(e, http, "ok") }
    }

    fn two_ads_player(sabr_url: &str) -> String {
        let items = json!([ad_item_at("adAAAAAAAA1", Some(5000), sabr_url), ad_item_at("adBBBBBBBB2", None, sabr_url)]);
        let formats = vec![avc(137, 576, 1_500_000), aac(140, 128_000)];
        let mut v: Value = serde_json::from_str(&player_json("OK", Some(items), formats)).unwrap();
        v["streamingData"]["serverAbrStreamingUrl"] = json!(sabr_url);
        v.to_string()
    }

    fn player_requests(http: &Fake) -> Vec<Rec> {
        http.recs().into_iter().filter(|r| r.url.contains("/youtubei/v1/player")).collect()
    }

    /// Decision 230: no `player` request for the ads. Request #1 is the video's; the next one has
    /// the URL and the configuration of ad 1, and f16 is the ads' 140 (decision 221),
    /// and f17 is the ad's H.264 160, not its VP9 278 (decision 233).
    #[test]
    fn the_ads_get_no_player_request_and_play_with_their_player_vars() {
        use crate::youtube_media::tests::{Fake as Sabr, Prog, serve};
        let prog = |id: &str, itags: [i32; 2]| Prog { video_id: id.into(), itags, count: 3, fim: true, corrupt_init: false, silent: false };
        let (main_url, main_seen) = serve(Sabr { progs: vec![prog(ID, [137, 140])], ..Sabr::default() });
        let (ad_url, ad_seen) = serve(Sabr { progs: vec![prog("adAAAAAAAA1", [160, 140])], ..Sabr::default() });
        let e = env("adfmt");
        let mut v: Value = serde_json::from_str(&two_ads_player(&ad_url)).unwrap();
        v["streamingData"]["serverAbrStreamingUrl"] = json!(main_url);
        let http = Arc::new(Fake::new(&v.to_string()));
        let opened = open(&ad_cfg(&e, &http), ID, http.clone()).unwrap();
        assert!(main_seen.lock().unwrap().is_empty() && ad_seen.lock().unwrap().is_empty(), "no SABR request before a track loads");
        crate::nfsource::provider_of(&opened.stages[0].source.video.url).unwrap().load().unwrap();
        let players = player_requests(&http);
        assert_eq!(players.len(), 1);
        assert!(players[0].body.as_ref().unwrap().contains(ID));
        let (main, ad) = (main_seen.lock().unwrap().clone(), ad_seen.lock().unwrap().clone());
        assert_eq!((main.len(), main[0].ustreamer.as_deref()), (1, Some(&[1, 2, 3, 4][..])));
        let itags = |ids: &[FormatId]| ids.iter().filter_map(|f| f.itag).collect::<Vec<_>>();
        assert_eq!((itags(&main[0].audio_ids), itags(&main[0].video_ids)), (vec![140], vec![137]));
        assert!(!ad.is_empty() && ad.iter().all(|r| r.ustreamer.as_deref() == Some(&AD_USTREAMER[..])));
        assert_eq!(ad[0].audio_ids.iter().map(|f| (f.itag, f.last_modified, f.xtags.as_deref())).collect::<Vec<_>>(), [(Some(140), Some(AD_LMT), Some("x")); 2]);
        assert!(ad.iter().all(|r| itags(&r.video_ids) == [160]));
        opened.media.close_all();
        no_secret_in_log();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// The `n` of an ad's URL is transformed as the video's.
    #[test]
    fn n_of_the_ad_url_is_transformed() {
        let e = env("adn");
        let http = Fake::new(&two_ads_player("https://rr2---sn-fake.googlevideo.com/videoplayback?sabr=1&n=ab%7Bc&sig=SECRETSIG"));
        let p = prepare(&ad_cfg(&e, &http), ID).unwrap();
        assert!(p.ads.len() == 2 && p.ads.iter().all(|a| a.stream.as_ref().unwrap().url == "https://rr2---sn-fake.googlevideo.com/videoplayback?sabr=1&n=Z3cba&sig=SECRETSIG"));
        assert!(!format!("{:?}", p.ads).contains("SECRETSIG"));
        no_secret_in_log();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    const RELOAD_TOKEN: &str = "FAKEreloadTOKEN-9c41";

    /// The bodies of the `player` requests for the video itself.
    fn video_players(http: &Fake) -> Vec<Value> {
        let bodies = http.recs().into_iter().filter(|r| r.url.contains("/youtubei/v1/player")).map(|r| serde_json::from_str::<Value>(&r.body.unwrap()).unwrap());
        bodies.filter(|b| b["videoId"] == ID).collect()
    }

    fn load_error(url: &str) -> String {
        let e = crate::nfsource::provider_of(url).unwrap().load().unwrap_err();
        crate::engine::start_error_text(&e, "network hint")
    }

    /// Decision 226: part 46 in an ad stage sends the `player` request again, the same body plus
    /// the token of field 1.1; the stage goes on with the new URL, configuration and ads.
    #[test]
    fn part_46_sends_player_again_and_the_stage_goes_on_with_the_new_url() {
        use crate::youtube_media::tests::{Fake as Sabr, Prog, serve};
        let prog = |id: &str, itags: [i32; 2]| Prog { video_id: id.into(), itags, count: 3, fim: true, corrupt_init: false, silent: false };
        let (old_url, old_seen) = serve(Sabr { reload: Some(RELOAD_TOKEN), ..Sabr::default() });
        // The new response: ad 1 is another one, ad 2 the same.
        let (new_url, new_seen) = serve(Sabr { progs: vec![prog("adCCCCCCCC3", [160, 140])], ..Sabr::default() });
        let e = env("reload");
        let fake = Fake::new(&two_ads_player(&old_url));
        let mut second: Value = serde_json::from_str(&two_ads_player(&new_url).replace("adAAAAAAAA1", "adCCCCCCCC3")).unwrap();
        second["playerConfig"]["mediaCommonConfig"]["mediaUstreamerRequestConfig"]["videoPlaybackUstreamerConfig"] = json!("CQkJ");
        fake.reloaded.lock().unwrap().push_back(second.to_string());
        let http = Arc::new(fake);
        let c = ad_cfg(&e, &http);
        let opened = open(&c, ID, http.clone()).unwrap();
        let load = |u: &str| crate::nfsource::provider_of(u).unwrap().load().unwrap();
        load(&opened.stages[0].source.video.url);
        load(&opened.stages[0].source.audio[0].track.url);

        let players = video_players(&http);
        assert_eq!(players.len(), 2);
        assert_eq!(players[1]["playbackContext"]["reloadPlaybackContext"], json!({"reloadPlaybackParams": {"token": RELOAD_TOKEN}}));
        let mut same = players[1].clone();
        same["playbackContext"].as_object_mut().unwrap().remove("reloadPlaybackContext");
        assert_eq!(same, players[0], "only the token is new");
        assert_eq!(old_seen.lock().unwrap().len(), 1, "the old URL is not used again");
        let seen = new_seen.lock().unwrap().clone();
        assert!(!seen.is_empty() && seen.iter().all(|r| r.ustreamer.as_deref() == Some(&AD_USTREAMER[..]) && r.audio_ids.len() == 2));
        {
            let log = LOG.lock().unwrap();
            assert!(log.iter().any(|l| l == &format!("reload n=1 token_len={}", RELOAD_TOKEN.len())));
            assert!(log.iter().any(|l| l == "reload n=1 playabilityStatus=OK adPlacements=2"));
            assert!(log.iter().any(|l| l == "reload n=1 url_changed=yes"));
            assert!(!log.iter().any(|l| l.contains(RELOAD_TOKEN) || l.contains("CQkJ") || l.contains(AD_USTREAMER_B64)));
        }
        opened.media.close_all();
        no_secret_in_log();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// The 3rd part 46 of a load ends the ad stage with `ADS_MSG`: 3 `player` requests in all, and
    /// the video does not play.
    #[test]
    fn a_third_part_46_fails_the_ad_stage() {
        use crate::youtube_media::tests::{Fake as Sabr, serve};
        let (url, seen) = serve(Sabr { reload: Some(RELOAD_TOKEN), ..Sabr::default() });
        let e = env("reload3");
        let http = Arc::new(Fake::new(&two_ads_player(&url)));
        let opened = open(&ad_cfg(&e, &http), ID, http.clone()).unwrap();
        assert_eq!(load_error(&opened.stages[0].source.video.url), ADS_MSG);
        assert_eq!(video_players(&http).len(), 3);
        assert_eq!(seen.lock().unwrap().len(), 3);
        assert_eq!(load_error(&opened.source.video.url), ADS_MSG);
        opened.media.close_all();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// New ads that do not fit the stages stop the play: no ad is left out.
    #[test]
    fn a_new_response_with_fewer_ads_stops() {
        use crate::youtube_media::tests::{Fake as Sabr, serve};
        let (url, _) = serve(Sabr { reload: Some(RELOAD_TOKEN), ..Sabr::default() });
        for (i, ads) in [None, Some(json!([ad_item("adAAAAAAAA1", None)]))].into_iter().enumerate() {
            let e = env(&format!("reloadfew{i}"));
            let fake = Fake::new(&two_ads_player(&url));
            fake.reloaded.lock().unwrap().push_back(player_json("OK", ads, good_formats()));
            let http = Arc::new(fake);
            let opened = open(&ad_cfg(&e, &http), ID, http.clone()).unwrap();
            assert_eq!(load_error(&opened.stages[0].source.video.url), ADS_MSG, "case {i}");
            assert_eq!(video_players(&http).len(), 2);
            opened.media.close_all();
            let _ = std::fs::remove_dir_all(&e.dir);
        }
    }

    /// Without ads on part 46 is only logged: 1 `player` request, the same transport
    /// error as before. With it, the video stage reloads, and fails with a transport error.
    #[test]
    fn part_46_without_the_ad_switch_sends_no_new_player_request() {
        use crate::youtube_media::tests::{Fake as Sabr, serve};
        for (ads, players, requests) in [(false, 1, 5), (true, 3, 3)] {
            let (url, seen) = serve(Sabr { reload: Some(RELOAD_TOKEN), ..Sabr::default() });
            let e = env(&format!("reloadoff{ads}"));
            let mut v: Value = serde_json::from_str(&player_json("OK", None, good_formats())).unwrap();
            v["streamingData"]["serverAbrStreamingUrl"] = json!(url);
            let http = Arc::new(Fake::new(&v.to_string()));
            let opened = open(&Config { ads, ..cfg(&e, &http, "ok") }, ID, http.clone()).unwrap();
            assert_eq!(load_error(&opened.source.video.url), "network hint");
            assert_eq!((video_players(&http).len(), seen.lock().unwrap().len()), (players, requests));
            opened.media.close_all();
            let _ = std::fs::remove_dir_all(&e.dir);
        }
    }

    /// Decision 233: an ad with VP9 video only, in the `player` or the `ad_break` response, stops
    /// before any SABR request; the log has the itags.
    #[test]
    fn an_ad_with_vp9_only_stops_before_sabr() {
        use crate::youtube_media::tests::{Fake as Sabr, serve};
        let (url, seen) = serve(Sabr::default());
        let mut pr = ad_player_response(&url);
        pr["streamingData"]["adaptiveFormats"].as_array_mut().unwrap().remove(1);
        let mut bad = ad_item("adBBBBBBBB2", None);
        *bad.pointer_mut("/adPlacementRenderer/renderer/instreamVideoAdRenderer/playerVars").unwrap() = json!(player_vars(&pr));
        let mut v: Value = serde_json::from_str(&two_ads_player(&url)).unwrap();
        v["adPlacements"][1] = bad.clone();
        let from_break = Fake::new(&start_break_player(&url));
        from_break.ad_breaks.lock().unwrap().push_back(Some(json!({"adPlacements": [bad]}).to_string()));
        for (i, (fake, n)) in [(Fake::new(&v.to_string()), 2), (from_break, 1)].into_iter().enumerate() {
            let e = env(&format!("advp9{i}"));
            let http = Arc::new(fake);
            assert_eq!(open(&ad_cfg(&e, &http), ID, http.clone()).err(), Some(Error::Ads));
            let line = format!("ads stop: ad{n} playerVars has no video format (itags: 278,140,140,139)");
            assert!(LOG.lock().unwrap().contains(&line), "{line}");
            let _ = std::fs::remove_dir_all(&e.dir);
        }
        assert!(seen.lock().unwrap().is_empty(), "a SABR request was sent");
        no_secret_in_log();
    }

    /// An ad whose `playerVars` lack a part of its stream stops: no SABR request, the video does
    /// not play, and the log has the names of the parameters only.
    #[test]
    fn an_ad_without_a_stream_stops_before_sabr() {
        use crate::youtube_media::tests::{Fake as Sabr, serve};
        let (url, seen) = serve(Sabr::default());
        let cases = [("/playerConfig", "config"), ("/streamingData/serverAbrStreamingUrl", "url"), ("/streamingData/adaptiveFormats", "audio 140"), ("", "player_response")];
        for (i, (path, what)) in cases.into_iter().enumerate() {
            let e = env(&format!("adfail{i}"));
            let mut pr = ad_player_response(&url);
            *pr.pointer_mut(path).unwrap() = Value::Null;
            let mut bad = ad_item("adBBBBBBBB2", None);
            let vars = bad.pointer_mut("/adPlacementRenderer/renderer/instreamVideoAdRenderer/playerVars").unwrap();
            *vars = json!(if path.is_empty() { "length_seconds=10&adformat=SECRETSIG".to_string() } else { player_vars(&pr) });
            let mut v: Value = serde_json::from_str(&two_ads_player(&url)).unwrap();
            v["adPlacements"][1] = bad;
            let http = Arc::new(Fake::new(&v.to_string()));
            assert_eq!(open(&ad_cfg(&e, &http), ID, http.clone()).err(), Some(Error::Ads), "{what}");
            let keys = if path.is_empty() { "length_seconds,adformat" } else { "length_seconds,x,player_response" };
            let line = format!("ads stop: ad2 playerVars has no {what} (keys: {keys})");
            assert!(LOG.lock().unwrap().contains(&line), "{line}");
            assert!(stat_urls(&http).is_empty());
            // Without the switch the stream is not read, so the log has no such line.
            static OFF: Mutex<Vec<String>> = Mutex::new(Vec::new());
            assert_eq!(parse_player_ads(&v.to_string(), 1080, |l| OFF.lock().unwrap().push(l.into()), false).err(), Some(Error::Ads));
            assert_eq!(std::mem::take(&mut *OFF.lock().unwrap()), ["ads forecast_only=0 real=2 unknown=0"]);
            let _ = std::fs::remove_dir_all(&e.dir);
        }
        std::thread::sleep(Duration::from_millis(100));
        assert!(seen.lock().unwrap().is_empty(), "a SABR request was sent");
        no_secret_in_log();
    }

    /// A `player` response of a live stream.
    fn live_player(items: Option<Value>, formats: Vec<Value>) -> Value {
        let mut v: Value = serde_json::from_str(&player_json("OK", items, formats)).unwrap();
        v["videoDetails"] = json!({"videoId": ID, "isLive": true, "isLiveContent": true, "lengthSeconds": "0"});
        v["streamingData"]["serverAbrStreamingUrl"] = json!("http://127.0.0.1:9/sabr");
        v
    }

    fn live_formats() -> Vec<Value> {
        vec![avc(137, 576, 1_500_000), aac(140, 128_000)]
    }

    #[test]
    fn a_live_stream_takes_the_sabr_path_and_only_is_live_says_so() {
        let e = env("live");
        let http = Arc::new(Fake::new(&live_player(None, live_formats()).to_string()));
        let opened = open(&ad_cfg(&e, &http), ID, http.clone()).unwrap();
        assert!(opened.live && opened.qualities.is_empty() && opened.midrolls.is_none() && opened.stages.is_empty());
        assert!(crate::nfsource::provider_of(&opened.source.video.url).unwrap().live());
        assert!(LOG.lock().unwrap().contains(&format!("[youtube] live play id={ID} path=sabr")));
        assert!(http.recs().iter().all(|r| !r.url.contains(".m3u8") && !r.url.contains(".mpd") && !r.url.contains("manifest")));
        opened.media.close_all();
        let mut v = live_player(None, live_formats());
        v["videoDetails"]["isLive"] = json!(false);
        assert!(!parse_player(&v.to_string(), 1080).unwrap().live);
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    #[test]
    fn a_live_stream_with_drm_or_any_ad_item_stops_before_any_request() {
        let mut drm = live_formats();
        let mut other = avc(299, 2160, 9);
        other["drmFamilies"] = json!(["WIDEVINE"]);
        drm.push(other);
        let brk = placement("MILLISECONDS", "30000", "adBreakServiceRenderer");
        let forecast = placement("START", "0", "clientForecastingAdRenderer");
        let mut slot_only = live_player(None, live_formats());
        slot_only["adSlots"] = json!([{"adSlotRenderer": {}}]);
        let cases = [
            (live_player(None, drm), Error::LiveEncrypted),
            (live_player(Some(json!([brk])), live_formats()), Error::Ads),
            (live_player(Some(json!([forecast.clone()])), live_formats()), Error::Ads),
            (slot_only, Error::Ads),
        ];
        for (i, (player, want)) in cases.into_iter().enumerate() {
            let e = env(&format!("livestop{i}"));
            let http = Arc::new(Fake::new(&player.to_string()));
            assert_eq!(open(&ad_cfg(&e, &http), ID, http.clone()).err(), Some(want));
            assert!(ad_break_requests(&http).is_empty());
            let _ = std::fs::remove_dir_all(&e.dir);
        }
        // A video with a forecast only plays, as before.
        let mut vod = live_player(Some(json!([forecast])), live_formats());
        vod["videoDetails"]["isLive"] = json!(false);
        assert!(parse_player(&vod.to_string(), 1080).is_ok());
    }

    #[test]
    fn only_a_playable_answer_about_this_stream_says_that_it_ended() {
        let live = live_player(None, live_formats());
        assert_eq!(live_status(&live.to_string(), ID), LiveStatus::Live);
        let mut ended = live.clone();
        ended["videoDetails"].as_object_mut().unwrap().remove("isLive");
        assert_eq!(live_status(&ended.to_string(), ID), LiveStatus::Ended);
        assert_eq!(live_status(&ended.to_string(), "otherVideo1"), LiveStatus::Failed);
        let mut login = ended.clone();
        login["playabilityStatus"]["status"] = json!("LOGIN_REQUIRED");
        ended.as_object_mut().unwrap().remove("videoDetails");
        for v in [login.to_string(), ended.to_string(), "<html>".into()] {
            assert_eq!(live_status(&v, ID), LiveStatus::Failed);
        }
    }

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/youtube")
    }

    /// A new directory on each call: tests that run in parallel can use the same tag.
    fn tmp(tag: &str) -> PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let d = std::env::temp_dir().join(format!("omniplay-yplay-{}-{n}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn tmp_gives_a_new_directory_for_the_same_tag() {
        let (a, b) = (tmp("same"), tmp("same"));
        assert_ne!(a, b);
        assert!(a.is_dir() && b.is_dir());
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
    }

    fn fmt_json(itag: u32, mime: &str, h: u32, br: u64) -> Value {
        json!({"itag": itag, "mimeType": mime, "height": h, "bitrate": br, "lastModified": "1766000000000000", "xtags": "x"})
    }

    fn avc(itag: u32, h: u32, br: u64) -> Value {
        fmt_json(itag, "video/mp4; codecs=\"avc1.640028\"", h, br)
    }
    fn av1(itag: u32, h: u32, br: u64, codec: &str) -> Value {
        fmt_json(itag, &format!("video/mp4; codecs=\"{codec}\""), h, br)
    }
    fn aac(itag: u32, br: u64) -> Value {
        let mut v = fmt_json(itag, "audio/mp4; codecs=\"mp4a.40.2\"", 0, br);
        v.as_object_mut().unwrap().remove("height");
        v
    }

    #[test]
    fn av1_selection_rules() {
        let mut f = vec![avc(137, 1080, 5), av1(399, 1080, 9, "av01.0.08M.08"), av1(701, 2160, 20, "av01.0.12M.08"), av1(702, 1440, 30, "av01.0.12M.10"), aac(140, 1)];
        // 1080p has both: H.264.
        assert_eq!(select_formats_with(&f, 1080, true).unwrap().video.itag, 137);
        // Limit 2160: AV1 2160p.
        assert_eq!(select_formats_with(&f, 2160, true).unwrap().video.itag, 701);
        // No AV1 decoder: no AV1.
        assert_eq!(select_formats_with(&f, 2160, false).unwrap().video.itag, 137);
        // 10 bit is not chosen.
        f.retain(|v| v["itag"] != 701);
        assert_eq!(select_formats_with(&f, 2160, true).unwrap().video.itag, 137);
        // HDR is not chosen.
        let mut hdr = av1(703, 2160, 40, "av01.0.12M.08");
        hdr["colorInfo"] = json!({"transferCharacteristics": "COLOR_TRANSFER_CHARACTERISTICS_SMPTEST2084"});
        f.push(hdr);
        assert_eq!(select_formats_with(&f, 2160, true).unwrap().video.itag, 137);
        // A DRM signal is not chosen.
        let mut drm = av1(704, 2160, 40, "av01.0.12M.08");
        drm["drmFamilies"] = json!(["WIDEVINE"]);
        f.push(drm);
        assert_eq!(select_formats_with(&f, 2160, true).unwrap().video.itag, 137);
    }

    fn player_json(status: &str, ads: Option<Value>, formats: Vec<Value>) -> String {
        let mut v = json!({
            "playabilityStatus": {"status": status, "reason": "請先登入"},
            "streamingData": {
                "serverAbrStreamingUrl": "https://rr1---sn-fake.googlevideo.com/videoplayback?sabr=1&n=ab%7Bc&sig=SECRETSIG&c=WEB",
                "adaptiveFormats": formats,
            },
            "playerConfig": {"mediaCommonConfig": {"mediaUstreamerRequestConfig": {"videoPlaybackUstreamerConfig": USTREAMER_B64}}},
            "videoDetails": {"lengthSeconds": "60"},
            "playbackTracking": {
                "videostatsPlaybackUrl": {"baseUrl": "https://www.youtube.com/api/stats/playback?docid=x&ei=y&cmt=99"},
                "videostatsWatchtimeUrl": {"baseUrl": "https://www.youtube.com/api/stats/watchtime?docid=x&ei=y"},
            },
        });
        if let Some(a) = ads {
            v["adPlacements"] = a;
        }
        v.to_string()
    }

    fn good_formats() -> Vec<Value> {
        vec![avc(137, 1080, 4_000_000), avc(136, 720, 2_000_000), avc(299, 1080, 6_000_000), avc(298, 1440, 9_000_000), aac(140, 130_000), aac(139, 48_000)]
    }

    struct Env {
        dir: PathBuf,
        cookies: PathBuf,
        cache: PathBuf,
    }

    fn env(tag: &str) -> Env {
        let dir = tmp(tag);
        let cookies = dir.join("cookies");
        std::fs::write(&cookies, format!("SID=abc; SAPISID={FAKE_SAPISID}; X={FAKE_COOKIE}")).unwrap();
        Env { cache: dir.join("cache"), cookies, dir }
    }

    fn bg_cfg(mode: &str, rec: &Path) -> youtube_bg::Config {
        youtube_bg::Config {
            program: PathBuf::from("/bin/sh"),
            args: vec![
                fixtures().join("bgproto_fake_helper.sh").to_string_lossy().into_owned(),
                mode.into(),
                rec.to_string_lossy().into_owned(),
                fixtures().to_string_lossy().into_owned(),
            ],
            timeout: Duration::from_secs(20),
            kill_grace: Duration::from_secs(2),
            log: capture,
        }
    }

    fn cfg<'a>(e: &Env, http: &'a Fake, mode: &str) -> Config<'a> {
        std::fs::create_dir_all(e.dir.join("rec")).unwrap();
        Config { bg: bg_cfg(mode, &e.dir.join("rec")), http, cookies_file: e.cookies.clone(), cache_dir: e.cache.clone(), max_height: None, ads: false, log: capture }
    }

    fn no_secret_in_log() {
        let log = LOG.lock().unwrap();
        for l in log.iter() {
            for s in [FAKE_COOKIE, FAKE_SAPISID, FAKE_TOKEN, FAKE_VISITOR, "SECRETSIG"] {
                assert!(!l.contains(s), "secret in log: {l}");
            }
        }
    }

    #[test]
    fn selects_avc_up_to_1080_and_aac() {
        let e = env("select");
        let http = Fake::new(&player_json("OK", Some(json!([])), good_formats()));
        let p = prepare(&cfg(&e, &http, "ok"), ID).unwrap();
        // 299 is the highest bitrate among the 1080 formats; 1440 is above the limit.
        assert_eq!(p.selection.video.itag, 299);
        assert_eq!(p.selection.video.height, 1080);
        assert_eq!(p.selection.video.codec, "avc1.640028");
        assert_eq!(p.selection.audio.itag, 140);
        assert_eq!(p.selection.audio.codec, "mp4a.40.2");
        assert_eq!(p.selection.video.last_modified, Some(1766000000000000));
        assert_eq!(p.selection.video.xtags.as_deref(), Some("x"));
        assert!(p.tracking.playback_url.is_some() && p.tracking.watchtime_url.is_some());
        assert_eq!(p.ttl_s, 21600);
        no_secret_in_log();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    #[test]
    fn max_height_option_is_used() {
        let sel = select_formats(&good_formats(), 720).unwrap();
        assert_eq!(sel.video.itag, 136);
        let sel = select_formats(&good_formats(), 2160).unwrap();
        assert_eq!(sel.video.itag, 298);
        assert_eq!(select_formats(&good_formats(), 360), Err(Error::NoFormat));
    }

    #[test]
    fn same_user_agent_as_helper_on_every_request() {
        let e = env("ua");
        let http = Fake::new(&player_json("OK", None, good_formats()));
        let mut p = prepare(&cfg(&e, &http, "ok"), ID).unwrap();
        let mut stats = Stats::new(p.tracking.clone());
        send_stat(&http, &p.client, &stats.playback_url().unwrap(), capture);
        send_stat(&http, &p.client, &stats.watchtime_url(12.0, PlayState::Playing, 200.0).unwrap(), capture);
        let want = youtube_bg::user_agent_with(&bg_cfg("ok", &e.dir.join("rec"))).unwrap();
        let recs = http.recs();
        // base.js, player, 2 stats.
        assert_eq!(recs.len(), 4, "{:?}", recs.iter().map(|r| &r.url).collect::<Vec<_>>());
        for r in &recs {
            let ua: Vec<&str> = r.headers.iter().filter(|(k, _)| k == "User-Agent").map(|(_, v)| v.as_str()).collect();
            assert_eq!(ua, [want.as_str()], "{}", r.url);
        }
        assert!(want.contains("Linux") && want.contains("Safari") && !want.contains("Chrome"));
        assert_eq!(p.client.user_agent(), want);
        p.po_token.clear();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    #[test]
    fn player_request_has_context_token_and_web_identity() {
        let e = env("req");
        let http = Fake::new(&player_json("OK", None, good_formats()));
        prepare(&cfg(&e, &http, "ok"), ID).unwrap();
        let recs = http.recs();
        let r = recs.iter().find(|r| r.url.contains("/youtubei/v1/player")).unwrap();
        assert_eq!(r.method, "POST");
        let body: Value = serde_json::from_str(r.body.as_deref().unwrap()).unwrap();
        let fake: Value = serde_json::from_str(&std::fs::read_to_string(fixtures().join("bgproto_ok.json")).unwrap()).unwrap();
        assert_eq!(body["context"], fake["innertube_context"]);
        assert_eq!(body["serviceIntegrityDimensions"]["poToken"], FAKE_TOKEN);
        assert_eq!(body["videoId"], ID);
        assert_eq!(body["playbackContext"]["contentPlaybackContext"]["signatureTimestamp"], 20114);
        let h = |k: &str| r.headers.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        assert_eq!(h("X-Youtube-Client-Name").as_deref(), Some("1"));
        assert_eq!(h("X-Youtube-Client-Version").as_deref(), Some("2.20261215.00.00"));
        assert!(h("Authorization").unwrap().starts_with("SAPISIDHASH "));
        assert!(h("Cookie").unwrap().contains("SAPISID="));
        // The base.js request carries no cookie.
        for r in recs.iter().filter(|r| !r.url.contains("/youtubei/")) {
            assert!(!r.headers.iter().any(|(k, _)| k == "Cookie" || k == "Authorization"), "{}", r.url);
        }
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    #[test]
    fn ads_stop_before_any_sabr_request() {
        for ads in [json!([{"adPlacementRenderer": {}}]), json!([{}, {}])] {
            let e = env("ads");
            let http = Fake::new(&player_json("OK", Some(ads), good_formats()));
            let err = prepare(&cfg(&e, &http, "ok"), ID).unwrap_err();
            assert_eq!(err, Error::Ads);
            assert_eq!(err.to_string(), ADS_MSG);
            assert!(http.recs().iter().all(|r| !r.url.contains("googlevideo.com")), "SABR request sent");
            let _ = std::fs::remove_dir_all(&e.dir);
        }
        // Forecast only plays; a real ad beside a forecast stops; an unknown renderer stops.
        let fc = json!({"adPlacementRenderer": {"renderer": {"clientForecastingAdRenderer": {}}}});
        let real = json!({"adPlacementRenderer": {"renderer": {"adSlotRenderer": {}}}});
        let instream = json!({"adPlacementRenderer": {"renderer": {"instreamVideoAdRenderer": {}}}});
        let unk = json!({"adPlacementRenderer": {"renderer": {"somethingNewRenderer": {}}}});
        assert!(parse_player(&player_json("OK", Some(json!([fc.clone(), fc.clone()])), good_formats()), 1080).is_ok());
        for ads in [json!([fc.clone(), real]), json!([instream]), json!([fc.clone(), unk])] {
            assert_eq!(parse_player(&player_json("OK", Some(ads), good_formats()), 1080).err(), Some(Error::Ads));
        }
        assert_eq!(count_ads(&[fc.clone(), unk, instream]), AdCounts { forecast_only: 1, real: 1, breaks: 0, unknown: 1 });
        // Empty list and missing field are no ads.
        assert!(parse_player(&player_json("OK", Some(json!([])), good_formats()), 1080).is_ok());
        assert!(parse_player(&player_json("OK", None, good_formats()), 1080).is_ok());
        assert_eq!(parse_player(&player_json("OK", Some(json!("x")), good_formats()), 1080).err(), Some(Error::Protocol("adPlacements")));
    }

    /// DEF-YT-ADS-SABR-CTX: `adSlots` counts like `adPlacements` (the same items decide).
    #[test]
    fn ad_slots_are_counted_and_stop_like_ad_placements() {
        let with_slots = |slots: Value| {
            let mut v: Value = serde_json::from_str(&player_json("OK", None, good_formats())).unwrap();
            v["adSlots"] = slots;
            v.to_string()
        };
        let slot = json!({"adSlotRenderer": {"adSlotMetadata": {"triggerEvent": "SLOT_TRIGGER_EVENT_BEFORE_CONTENT"}}});
        let unk = json!({"somethingNewRenderer": {}});
        let fc = json!({"adSlotRenderer": {"fulfillmentContent": {"clientForecastingAdRenderer": {}}}});
        assert_eq!(count_ads(std::slice::from_ref(&slot)), AdCounts { forecast_only: 0, real: 1, breaks: 0, unknown: 0 });
        assert_eq!(parse_player_ads(&with_slots(json!([slot])), 1080, |_| {}, false).err(), Some(Error::Ads));
        assert_eq!(parse_player_ads(&with_slots(json!([unk])), 1080, |_| {}, true).err(), Some(Error::Ads));
        // A slot that is only a forecast (the real ad key wins in `count_ads`, so it stops).
        assert_eq!(parse_player_ads(&with_slots(json!([fc])), 1080, |_| {}, true).err(), Some(Error::Ads));
        assert!(parse_player_ads(&with_slots(json!([])), 1080, |_| {}, false).is_ok());
        // `null` is no ads, not an error (switch off: a video without ads plays as before).
        assert!(parse_player_ads(&with_slots(Value::Null), 1080, |_| {}, false).is_ok());
        let mut nulled: Value = serde_json::from_str(&player_json("OK", None, good_formats())).unwrap();
        nulled["adPlacements"] = Value::Null;
        assert!(parse_player_ads(&nulled.to_string(), 1080, |_| {}, false).is_ok());
        assert_eq!(parse_player_ads(&with_slots(json!("x")), 1080, |_| {}, false).err(), Some(Error::Protocol("adSlots")));
    }

    /// Counts the requests; the first `fail` of them fail.
    struct Flaky(Mutex<u32>, u32);
    impl Http for Flaky {
        fn request(&self, _: &str, _: &str, _: &[(String, String)], _: Option<&str>) -> Result<String, Error> {
            let mut n = self.0.lock().unwrap();
            *n += 1;
            if *n <= self.1 { Err(Error::Http("500".into())) } else { Ok("{}".into()) }
        }
    }

    /// REQ-YT-028: a failed `ad_break` request is tried once more; 2 failures give no answer
    /// (`ask` reads that as a stop).
    #[test]
    fn a_failed_ad_break_request_is_tried_twice_then_stops() {
        let fails = Mutex::new(Vec::new());
        let run = |fail: u32| {
            fails.lock().unwrap().clear();
            let h = Flaky(Mutex::new(0), fail);
            let r = post_twice(&h, "https://www.youtube.com/x", &[], "{}", |_, n| fails.lock().unwrap().push(n));
            (r, *h.0.lock().unwrap())
        };
        assert_eq!(run(2).0, None, "2 failures: no answer");
        assert_eq!(run(2).1, 2, "no third try");
        assert_eq!(*fails.lock().unwrap(), [1, 2]);
        assert_eq!(run(1), (Some("{}".to_string()), 2), "the second try answers");
        assert_eq!(run(0), (Some("{}".to_string()), 1), "no retry after an answer");
        // No answer is `ad_break_verdict("")`: a stop.
        assert_eq!(crate::youtube_ads::ad_break_verdict(""), crate::youtube_ads::BreakVerdict::Stop);
    }

    /// REQ-YT-083 (3), REQ-YT-095: with no cookie file the `ad_break` request has no `Cookie`,
    /// no `Authorization` and no `X-Goog-AuthUser`.
    #[test]
    fn a_logged_out_ad_break_request_has_no_cookie_or_authorization() {
        let ctx = json!({"client": {"clientName": "WEB", "clientVersion": "2.0"}});
        let client = Client::new("UA", &[], &ctx).unwrap();
        let h = client.headers(AD_BREAK_URL, true, 1);
        assert!(h.iter().all(|(k, _)| !matches!(k.as_str(), "Cookie" | "Authorization" | "X-Goog-AuthUser")), "{h:?}");
        assert!(h.iter().any(|(k, _)| k == "User-Agent"));
    }

    #[test]
    fn vp9_and_opus_only_is_not_supported() {
        let e = env("novp9");
        let fmts = vec![
            fmt_json(248, "video/webm; codecs=\"vp9\"", 1080, 3_000_000),
            fmt_json(399, "video/mp4; codecs=\"av01.0.08M.08\"", 1080, 2_000_000),
            fmt_json(251, "audio/webm; codecs=\"opus\"", 0, 130_000),
        ];
        let http = Fake::new(&player_json("OK", None, fmts));
        let err = prepare(&cfg(&e, &http, "ok"), ID).unwrap_err();
        assert_eq!(err, Error::NoFormat);
        assert_eq!(err.to_string(), "這部影片沒有播放器支援的格式");
        // H.264 without AAC is no pair either.
        assert_eq!(select_formats(&[avc(137, 1080, 1)], 1080), Err(Error::NoFormat));
        assert_eq!(select_formats(&[aac(140, 1)], 1080), Err(Error::NoFormat));
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    #[test]
    fn login_required_is_not_logged_in_and_stops() {
        let e = env("login");
        let http = Fake::new(&player_json("LOGIN_REQUIRED", None, vec![]));
        let err = prepare(&cfg(&e, &http, "ok"), ID).unwrap_err();
        assert_eq!(err, Error::NotLoggedIn);
        assert_eq!(err.to_string(), NOT_LOGGED_IN_MSG);
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// REQ-YT-194: `UNPLAYABLE` with the members offer has its own error, after 1 `player` request.
    #[test]
    fn members_only_video_stops_with_one_player_request() {
        let e = env("members");
        let answer = |status: &str, offer: &str| {
            let mut v: Value = serde_json::from_str(&player_json(status, None, vec![])).unwrap();
            v["playabilityStatus"]["errorScreen"] = json!({"playerLegacyDesktopYpcOfferRenderer": {"itemTitle": "Members-only content", "offerId": offer}});
            v.as_object_mut().unwrap().remove("streamingData");
            v.to_string()
        };
        let http = Fake::new(&answer("UNPLAYABLE", "sponsors_only_video"));
        let err = prepare(&cfg(&e, &http, "ok"), ID).unwrap_err();
        assert_eq!(err, Error::MembersOnly);
        assert_eq!(err.to_string(), "這是頻道會員專屬的影片，加入會員後才能看。");
        assert_eq!(http.recs().iter().filter(|r| r.url.contains("/youtubei/v1/player")).count(), 1);
        // Another offer, or no offer: the general error.
        assert!(matches!(parse_player(&answer("UNPLAYABLE", "other"), 1080), Err(Error::Playability { .. })));
        assert!(matches!(parse_player(&player_json("UNPLAYABLE", None, vec![]), 1080), Err(Error::Playability { .. })));
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    #[test]
    fn n_is_transformed_and_the_rest_of_the_url_is_kept() {
        let e = env("n");
        let http = Fake::new(&player_json("OK", None, good_formats()));
        let p = prepare(&cfg(&e, &http, "ok"), ID).unwrap();
        assert_eq!(p.sabr_url, "https://rr1---sn-fake.googlevideo.com/videoplayback?sabr=1&n=Z3cba&sig=SECRETSIG&c=WEB");
        // No n: unchanged. Solver error: ProtocolChanged text.
        assert_eq!(transform_n("https://h/p?a=1", |_| panic!("not called")).unwrap(), "https://h/p?a=1");
        assert_eq!(transform_n("https://h/p", |_| panic!("not called")).unwrap(), "https://h/p");
        let limits = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/youtube/synthetic_limits_base.js"));
        let s = Solver::from_base_js(limits).unwrap();
        let err = transform_n("https://h/p?n=loop", |n| s.n(n)).unwrap_err();
        assert_eq!(err.to_string(), "服務協定改變");
        assert!(LOG.lock().unwrap().iter().all(|l| !l.contains("SECRETSIG")));
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    #[test]
    fn base_js_is_cached_outside_the_repo() {
        let e = env("cache");
        let http = Fake::new(&player_json("OK", None, good_formats()));
        prepare(&cfg(&e, &http, "ok"), ID).unwrap();
        prepare(&cfg(&e, &http, "ok"), ID).unwrap();
        // Second run reads the cache file.
        assert_eq!(*http.base_js_downloads.lock().unwrap(), 1);
        assert!(e.cache.join("base-6a2b8527-ias.js").exists());
        assert!(!Path::new(env!("CARGO_MANIFEST_DIR")).join("base-6a2b8527-ias.js").exists());
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    #[test]
    fn helper_gets_cookies_and_ids_only() {
        let e = env("helper");
        let http = Fake::new(&player_json("OK", None, good_formats()));
        prepare(&cfg(&e, &http, "ok"), ID).unwrap();
        let stdin: Value = serde_json::from_str(&std::fs::read_to_string(e.dir.join("rec/stdin")).unwrap()).unwrap();
        assert_eq!(stdin.as_object().unwrap().keys().collect::<Vec<_>>(), ["content_bindings", "cookies"]);
        let argv = std::fs::read_to_string(e.dir.join("rec/argv")).unwrap();
        assert!(!argv.contains(FAKE_COOKIE) && !argv.contains(FAKE_SAPISID));
        // Log: start and end of the helper, token length, cookie names and count.
        let log = LOG.lock().unwrap();
        assert!(log.iter().any(|l| l.contains("start /bin/sh")));
        assert!(log.iter().any(|l| l.contains("helper ended")));
        assert!(log.iter().any(|l| l.contains(&format!("lens=[{}]", FAKE_TOKEN.len()))));
        assert!(log.iter().any(|l| l.contains("cookies n=3") && l.contains("SAPISID")));
        drop(log);
        no_secret_in_log();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    #[test]
    fn helper_failure_sends_no_youtube_request() {
        let e = env("hfail");
        let http = Fake::new(&player_json("OK", None, good_formats()));
        let err = prepare(&cfg(&e, &http, "error"), ID).unwrap_err();
        assert!(matches!(err, Error::Helper(youtube_bg::Error::Helper(_))));
        assert!(http.recs().is_empty());
        let mut c = cfg(&e, &http, "ok");
        c.bg.program = PathBuf::from("/nonexistent/omniplay-ytbg");
        let err = prepare(&c, ID).unwrap_err();
        assert_eq!(err.to_string(), NO_HELPER_MSG);
        assert!(http.recs().is_empty());
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// REQ-YT-095 (4), (6): no cookie file is the anonymous mode. The helper gets an empty
    /// cookie list (its engine store is always ephemeral), the `player` request has no
    /// `Cookie` and no `Authorization`, and `LOGIN_REQUIRED` stops after the first request.
    #[test]
    fn no_cookie_file_plays_in_anonymous_mode() {
        let e = env("nocookie");
        let http = Fake::new(&player_json("OK", None, good_formats()));
        let mut c = cfg(&e, &http, "ok");
        c.cookies_file = e.dir.join("missing");
        prepare(&c, ID).unwrap();
        let stdin: Value = serde_json::from_str(&std::fs::read_to_string(e.dir.join("rec/stdin")).unwrap()).unwrap();
        assert_eq!(stdin["cookies"], json!([]));
        let recs = http.recs();
        let r = recs.iter().find(|r| r.url.contains("/youtubei/v1/player")).unwrap();
        assert!(!r.headers.iter().any(|(k, _)| k == "Cookie" || k == "Authorization"));
        assert!(LOG.lock().unwrap().iter().any(|l| l == "youtube mode=anon"));
        std::fs::write(e.dir.join("empty"), "  \n").unwrap();
        c.cookies_file = e.dir.join("empty");
        prepare(&c, ID).unwrap();
        assert_eq!(prepare(&cfg(&e, &http, "ok"), "bad id!").err(), Some(Error::BadVideoId));
        no_secret_in_log();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    #[test]
    fn anonymous_login_required_stops_with_one_player_request() {
        let e = env("anonlogin");
        let http = Fake::new(&player_json("LOGIN_REQUIRED", None, vec![]));
        let mut c = cfg(&e, &http, "ok");
        c.cookies_file = e.dir.join("missing");
        let err = prepare(&c, ID).unwrap_err();
        assert_eq!(err, Error::NotLoggedIn);
        assert!(err.to_string().contains("登入"));
        assert_eq!(http.recs().iter().filter(|r| r.url.contains("/youtubei/v1/player")).count(), 1);
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    #[test]
    fn broken_responses_name_the_field() {
        assert_eq!(parse_player("{", 1080).err(), Some(Error::Protocol("player response")));
        assert_eq!(parse_player("{}", 1080).err(), Some(Error::Protocol("playabilityStatus.status")));
        assert_eq!(parse_player(r#"{"playabilityStatus":{"status":"OK"}}"#, 1080).err(), Some(Error::Protocol("streamingData")));
        assert_eq!(
            parse_player(r#"{"playabilityStatus":{"status":"OK"},"streamingData":{}}"#, 1080).err(),
            Some(Error::Protocol("streamingData.serverAbrStreamingUrl"))
        );
        assert_eq!(
            parse_player(r#"{"playabilityStatus":{"status":"OK"},"streamingData":{"serverAbrStreamingUrl":"u"}}"#, 1080).err(),
            Some(Error::Protocol("streamingData.adaptiveFormats"))
        );
        assert_eq!(Error::Protocol("x").to_string(), "服務協定改變（x）");
    }

    #[test]
    fn non_web_client_context_is_refused() {
        for name in ["ANDROID", "IOS", "TVHTML5", ""] {
            let ctx = json!({"client": {"clientName": name}});
            assert_eq!(Client::new("ua", &[], &ctx).err(), Some(Error::Protocol("INNERTUBE_CONTEXT.client.clientName")));
        }
    }

    #[test]
    fn qualities_one_per_height_high_to_low() {
        let f = [avc(137, 1080, 4), avc(298, 720, 3), avc(136, 720, 2), avc(18, 360, 1), aac(140, 1)];
        let sel = select_formats_with(&f, 1080, true).unwrap();
        assert_eq!(sel.qualities.iter().map(|q| (q.height, q.itag)).collect::<Vec<_>>(), [(1080, 137), (720, 298), (360, 18)]);
        assert_eq!(sel.qualities[0], sel.video);
        // The limit cuts the list.
        let sel = select_formats_with(&f, 720, true).unwrap();
        assert_eq!(sel.qualities.iter().map(|q| q.height).collect::<Vec<_>>(), [720, 360]);
    }

    #[test]
    fn debug_output_hides_secrets() {
        let cookies = parse_cookie_header(&format!("SAPISID={FAKE_SAPISID}; X={FAKE_COOKIE}"));
        let ctx = json!({"client": {"clientName": "WEB", "visitorData": FAKE_VISITOR}});
        let client = Client::new("UA", &cookies, &ctx).unwrap();
        let p = Prepared {
            breaks: Breaks::default(),
            cpn: random_cpn(),
            sts: None,
            ads_from_break: false,
            video_id: ID.into(),
            selection: select_formats(&good_formats(), 1080).unwrap(),
            sabr_url: "https://h/videoplayback?sig=SECRETSIG&n=x".into(),
            po_token: FAKE_TOKEN.into(),
            ttl_s: 1,
            tracking: Tracking { playback_url: Some("https://www.youtube.com/api/stats/playback?ei=SECRETSIG".into()), watchtime_url: None },
            client: client.clone(),
            ustreamer_config: vec![9; 7],
            length_s: 60.0,
            ads: Vec::new(),
            caption_tracks: Vec::new(),
            max_height: 1080,
            reload: None,
        };
        let all = format!("{p:?} {client:?} {cookies:?}");
        for s in [FAKE_COOKIE, FAKE_SAPISID, FAKE_TOKEN, FAKE_VISITOR, "SECRETSIG"] {
            assert!(!all.contains(s), "{s} in Debug");
        }
        assert!(all.contains("SAPISID"));
    }

    #[test]
    fn stats_follow_tracking_and_real_state() {
        let t = Tracking {
            playback_url: Some("https://www.youtube.com/api/stats/playback?docid=x&ei=y&cmt=99".into()),
            watchtime_url: Some("https://www.youtube.com/api/stats/watchtime?docid=x&ei=y".into()),
        };
        let mut s = Stats::new(t);
        assert_eq!(s.cpn().len(), 16);
        let q = |u: &str| -> std::collections::HashMap<String, String> { url::Url::parse(u).unwrap().query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())).collect() };
        let p = q(&s.playback_url().unwrap());
        assert_eq!((p["cmt"].as_str(), p["ver"].as_str(), p["docid"].as_str(), p["cpn"].as_str()), ("0", "2", "x", s.cpn()));
        assert!(!s.watchtime_due(2.0));
        assert!(s.watchtime_due(WATCHTIME_FIRST_S));
        let w = q(&s.watchtime_url(10.4, PlayState::Playing, 213.0).unwrap());
        assert_eq!((w["st"].as_str(), w["et"].as_str(), w["cmt"].as_str(), w["state"].as_str()), ("0.000", "10.400", "10.400", "playing"));
        assert!(!w.contains_key("final"));
        assert!(!s.watchtime_due(10.4 + WATCHTIME_SHORT_S - 1.0));
        assert!(s.watchtime_due(10.4 + WATCHTIME_SHORT_S));
        let w = q(&s.watchtime_url(20.0, PlayState::Paused, 213.0).unwrap());
        assert_eq!((w["st"].as_str(), w["et"].as_str(), w["state"].as_str()), ("10.400", "20.000", "paused"));
        let w = q(&s.watchtime_url(213.0, PlayState::Ended, 213.0).unwrap());
        assert_eq!((w["state"].as_str(), w["final"].as_str(), w["len"].as_str()), ("ended", "1", "213.000"));
        // No tracking URLs: nothing to send.
        let mut none = Stats::new(Tracking::default());
        assert!(none.playback_url().is_none() && none.watchtime_url(1.0, PlayState::Playing, 2.0).is_none());
    }

    #[test]
    fn watchtime_schedule_is_3_13_23_63_103() {
        let mut s = Stats::new(Tracking { playback_url: None, watchtime_url: Some("https://www.youtube.com/api/stats/watchtime?docid=x".into()) });
        let mut sent = Vec::new();
        for t in 0..=110 {
            let pos = t as f64;
            if s.watchtime_due(pos) {
                s.watchtime_url(pos, PlayState::Playing, 200.0);
                sent.push(t);
            }
        }
        assert_eq!(sent, [3, 13, 23, 63, 103]);
    }

    #[test]
    fn stats_requests_carry_cookie_and_client_headers() {
        let e = env("statshdr");
        let http = Fake::new(&player_json("OK", None, good_formats()));
        let p = prepare(&cfg(&e, &http, "ok"), ID).unwrap();
        let mut stats = Stats::new(p.tracking.clone());
        send_stat(&http, &p.client, &stats.playback_url().unwrap(), capture);
        send_stat(&http, &p.client, &stats.watchtime_url(3.0, PlayState::Playing, 200.0).unwrap(), capture);
        let recs = http.recs();
        let stat: Vec<_> = recs.iter().filter(|r| r.url.contains("/api/stats/")).collect();
        assert_eq!(stat.len(), 2);
        for r in stat {
            let h = |k: &str| r.headers.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
            assert!(h("Cookie").unwrap().contains(FAKE_COOKIE), "{}", r.url);
            assert_eq!(h("X-Youtube-Client-Name").as_deref(), Some("1"));
            assert!(h("X-Youtube-Client-Version").is_some());
        }
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    #[test]
    fn innertube_headers_use_the_catalog_maker_with_1p_and_3p() {
        let cookies = parse_cookie_header("SAPISID=FAKEa; __Secure-1PAPISID=FAKEb; __Secure-3PAPISID=FAKEc; X=1");
        let ctx = json!({"client": {"clientName": "WEB", "clientVersion": "2.1", "visitorData": FAKE_VISITOR}});
        let c = Client::new("UA", &cookies, &ctx).unwrap();
        let h = c.headers("https://www.youtube.com/youtubei/v1/player", true, 1_700_000_000);
        let get = |k: &str| h.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        let auth = get("Authorization").unwrap();
        assert!(auth.starts_with("SAPISIDHASH 1700000000_") && auth.contains(" SAPISID1PHASH ") && auth.contains(" SAPISID3PHASH "), "{} bytes", auth.len());
        assert_eq!(get("X-Goog-Visitor-Id").as_deref(), Some(FAKE_VISITOR));
        let (want, _) = crate::youtube_catalog::identity("2.1", Some(FAKE_VISITOR), Some(c.cookie_header.as_str()), 1_700_000_000);
        assert_eq!(auth, want.iter().find(|(k, _)| *k == "Authorization").unwrap().1);
    }

    #[test]
    fn cookie_header_parse() {
        let c = parse_cookie_header("A=1; B=x=y ;; =z; C=");
        assert_eq!(c.iter().map(|c| (c.name.as_str(), c.value.as_str())).collect::<Vec<_>>(), [("A", "1"), ("B", "x=y"), ("C", "")]);
        assert!(c.iter().all(|c| c.domain == ".youtube.com" && c.secure));
    }

    #[test]
    fn base_js_path_is_always_the_ias_variant() {
        for v in ["player_ias_tcl.vflset", "player_es6.vflset", "player_ias.vflset"] {
            let p = format!("/s/player/4c4e7363/{v}/de_DE/base.js");
            assert_eq!(ias_base_js_path(&p).unwrap(), "/s/player/4c4e7363/player_ias.vflset/de_DE/base.js");
        }
        // No locale segment: en_US.
        assert_eq!(ias_base_js_path("/s/player/4c4e7363/player_ias_tcl.vflset/base.js").unwrap(), "/s/player/4c4e7363/player_ias.vflset/en_US/base.js");
        assert!(ias_base_js_path("/s/player/zz/x/en_US/base.js").is_err());
    }

    /// Reads a `base.js` file named by `OMNIPLAY_TEST_BASE_JS` (not in the repo). Prints no source or value.
    #[test]
    #[ignore]
    fn solver_handles_a_real_ias_base_js() {
        let path = std::env::var("OMNIPLAY_TEST_BASE_JS").expect("OMNIPLAY_TEST_BASE_JS");
        let src = std::fs::read_to_string(path).unwrap();
        // Temporary cache directory: first run preprocesses, second run reads the cache.
        let cache = std::env::temp_dir().join(format!("omniplay_real_base_{}", std::process::id()));
        let t = Instant::now();
        let solver = Solver::from_base_js_cached(&src, &cache).expect("from_base_js");
        println!("first build (preprocess + load): {} ms, engine memory {} KiB", t.elapsed().as_millis(), solver.memory_usage() >> 10);
        let out = solver.n("abcdefghijklmnop").expect("n");
        assert!(!out.is_empty() && out != "abcdefghijklmnop");
        let sig = solver.sig("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrs").expect("sig");
        assert!(!sig.is_empty());
        let t = Instant::now();
        let again = Solver::from_base_js_cached(&src, &cache).expect("cached build");
        println!("cached build (load only): {} ms, engine memory {} KiB", t.elapsed().as_millis(), again.memory_usage() >> 10);
        assert_eq!(again.n("abcdefghijklmnop").unwrap(), out);
        let _ = std::fs::remove_dir_all(&cache);
        println!("n ok, output len={}", out.len());
    }

    #[test]
    fn base_js_url_comes_from_the_helper_and_no_iframe_api_request() {
        let e = env("pjs");
        let http = Fake::new(&player_json("OK", None, good_formats()));
        prepare(&cfg(&e, &http, "ok"), ID).unwrap();
        let recs = http.recs();
        let js = recs.iter().find(|r| r.url.ends_with("/base.js")).unwrap();
        assert_eq!(js.url, "https://www.youtube.com/s/player/6a2b8527/player_ias.vflset/en_US/base.js");
        assert!(recs.iter().all(|r| !r.url.contains("iframe_api")));
        assert!(e.cache.join("base-6a2b8527-ias.js").exists());
        let _ = std::fs::remove_dir_all(&e.dir);
        let _ = Instant::now();
    }

    /// REQ-YT-020: no other client name and no fixed User-Agent string in the source.
    #[test]
    fn source_has_no_other_client_or_fixed_user_agent() {
        let src = include_str!("youtube_play.rs");
        let code = src.split("#[cfg(all(test, unix))]").next().unwrap();
        for bad in ["ANDROID", "IOS", "TVHTML5", "Mozilla/", "Chrome/"] {
            let hits = code.lines().filter(|l| !l.trim_start().starts_with("//")).filter(|l| l.contains(bad)).count();
            // The only mention is the refusal list in the test above, which is in the test part.
            assert_eq!(hits, 0, "{bad}");
        }
    }

    // ---- Y-PLAY-WIRE ----

    /// REQ-YT-093: a playback that begins at 120 s reports `st=120`, not `st=0`.
    #[test]
    fn a_resumed_playback_reports_from_its_start() {
        let t = Tracking { playback_url: None, watchtime_url: Some("https://www.youtube.com/api/stats/watchtime?docid=x".into()) };
        let mut s = Stats::new(t.clone());
        s.start_at(120.0);
        let u = s.watchtime_url(125.0, PlayState::Playing, 797.0).unwrap();
        assert!(u.contains("st=120.000") && u.contains("et=125.000"), "{u}");
        let mut z = Stats::new(t);
        z.start_at(0.0);
        assert!(z.watchtime_url(10.0, PlayState::Playing, 797.0).unwrap().contains("st=0.000"));
    }

    /// A resumed playback at position 0 (before the start seek) sends no watch-time report.
    #[test]
    fn a_resumed_playback_sends_nothing_before_its_start() {
        let t = Tracking { playback_url: None, watchtime_url: Some("https://www.youtube.com/api/stats/watchtime?docid=x".into()) };
        let mut s = Stats::new(t);
        s.start_at(120.0);
        assert!(s.watchtime_url(0.0, PlayState::Paused, 797.0).is_none());
        let u = s.watchtime_url(120.0, PlayState::Playing, 797.0).unwrap();
        assert!(u.contains("st=120.000"), "{u}");
    }

    fn cookie_file(name: &str, text: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("yplay-dead-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("cookies");
        std::fs::write(&f, text).unwrap();
        f
    }

    /// A reporter told to start at 120 s: the first snapshot is at 0; a state change there sends
    /// nothing; after the seek the first report has `st=120`.
    #[test]
    fn reporter_resumed_at_120_sends_nothing_before_it() {
        let e = env("resume");
        let http = Arc::new(Fake::new(&player_json("OK", None, good_formats())));
        let p = prepare(&cfg(&e, &http, "ok"), ID).unwrap();
        let rep = StatsReporter::start(Stats::new(p.tracking.clone()), 600.0, http.clone(), p.client.clone(), capture);
        rep.set_start(120.0);
        rep.observe(snap(Some(0.0), false, false, 0));
        rep.observe(snap(Some(0.0), true, false, 0));
        rep.observe(snap(Some(0.0), false, false, 0));
        rep.observe(snap(Some(120.0), true, false, 0));
        rep.finish();
        let watch: Vec<String> = stat_urls(&http).into_iter().filter(|u| u.contains("/watchtime?")).collect();
        // At 120 s, and the stop there.
        assert_eq!(watch.len(), 2, "{watch:?}");
        assert!(watch.iter().all(|u| param(u, "st").as_deref() == Some("120.000")), "{watch:?}");
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    #[test]
    fn dead_cookie_is_not_used_for_playback() {
        let _g = crate::youtube_login::DEAD_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let text = "SAPISID=a; __Secure-3PAPISID=b";
        // The file ends with a newline; browse marks the trimmed text (`RealYt::cookie_text`).
        let f = cookie_file("dead", &format!("{text}\n"));
        crate::youtube_login::mark_dead(text);
        let dead = load_cookies_or_anon(&f);
        // A new cookie text (a new login) is used again.
        std::fs::write(&f, "SAPISID=c; __Secure-3PAPISID=d").unwrap();
        let fresh = load_cookies_or_anon(&f);
        crate::youtube_login::clear_dead();
        assert!(dead.is_empty());
        assert_eq!(fresh.len(), 2);
        let _ = std::fs::remove_dir_all(f.parent().unwrap());
    }

    /// REQ-YT-251 (b): the file stays, its cookies are not sent.
    #[test]
    fn incomplete_cookie_is_not_used_for_playback() {
        let _g = crate::youtube_login::DEAD_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::youtube_login::clear_dead();
        let f = cookie_file("partial", "LOGIN_INFO=a; __Secure-3PAPISID=b; __Secure-3PSID=c");
        assert!(load_cookies_or_anon(&f).is_empty());
        assert!(f.exists());
        let _ = std::fs::remove_dir_all(f.parent().unwrap());
    }

    #[test]
    fn valid_cookie_and_no_file_for_playback() {
        let _g = crate::youtube_login::DEAD_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::youtube_login::clear_dead();
        let f = cookie_file("ok", "SAPISID=a; __Secure-3PAPISID=b");
        assert_eq!(load_cookies_or_anon(&f).len(), 2);
        assert!(load_cookies_or_anon(&f.with_file_name("none")).is_empty());
    }

    #[test]
    fn player_response_gives_ustreamer_config_and_length() {
        let info = parse_player(&player_json("OK", None, good_formats()), 1080).unwrap();
        assert_eq!(info.ustreamer_config, [1, 2, 3, 4]);
        assert_eq!(info.length_s, 60.0);
        // Standard alphabet and padding give the same bytes.
        assert_eq!(decode_b64("AQIDBA=="), Some(vec![1, 2, 3, 4]));
        assert_eq!(decode_b64("+/8"), Some(vec![0xfb, 0xff]));
        let mut v: Value = serde_json::from_str(&player_json("OK", None, good_formats())).unwrap();
        v["playerConfig"] = json!({});
        assert_eq!(parse_player(&v.to_string(), 1080).err(), Some(Error::Protocol("videoPlaybackUstreamerConfig")));
    }

    #[test]
    fn sabr_config_comes_from_the_prepared_playback() {
        let e = env("sabrcfg");
        let http = Fake::new(&player_json("OK", None, good_formats()));
        let p = prepare(&cfg(&e, &http, "ok"), ID).unwrap();
        let c = sabr_config(&p).unwrap();
        assert_eq!(c.ustreamer_config, [1, 2, 3, 4]);
        assert_eq!((c.video.itag, c.audio.itag), (Some(299), Some(140)));
        assert_eq!(c.video.last_modified, Some(1766000000000000));
        assert_eq!(c.client.client_name, Some(1));
        assert_eq!(c.client.client_version.as_deref(), Some("2.20261215.00.00"));
        assert_eq!(c.client.os_name.as_deref(), Some("X11"));
        assert_eq!(c.client.hl.as_deref(), Some("en"));
        assert!(c.po_token.as_ref().is_some_and(|t| !t.is_empty() && t.len() < FAKE_TOKEN.len()));
        // The media host is not youtube.com: only the User-Agent goes along, no cookie.
        assert_eq!(c.headers.iter().map(|h| h.0.as_str()).collect::<Vec<_>>(), ["User-Agent"]);
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    fn snap(pos: Option<f64>, paused: bool, ended: bool, seeks: u64) -> Snapshot {
        Snapshot { position_s: pos, paused, ended, audio_track: 0, seeks }
    }

    fn param(url: &str, name: &str) -> Option<String> {
        url::Url::parse(url).unwrap().query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned())
    }

    fn stat_urls(http: &Fake) -> Vec<String> {
        http.recs().into_iter().filter(|r| r.url.contains("/api/stats/")).map(|r| r.url).collect()
    }

    /// The start ping at the first position, a report when one is due and at each change of
    /// state or seek, the final one at the end, nothing after it.
    #[test]
    fn reporter_follows_position_state_seek_and_end() {
        let e = env("reporter");
        let http = Arc::new(Fake::new(&player_json("OK", None, good_formats())));
        let p = prepare(&cfg(&e, &http, "ok"), ID).unwrap();
        let rep = StatsReporter::start(Stats::new(p.tracking.clone()), 60.0, http.clone(), p.client.clone(), capture);
        rep.observe(snap(None, false, false, 0));
        rep.observe(snap(Some(0.5), false, false, 0));
        rep.observe(snap(Some(5.0), false, false, 0));
        rep.observe(snap(Some(10.25), false, false, 0));
        rep.observe(snap(Some(12.0), false, false, 0));
        rep.observe(snap(Some(12.5), true, false, 0));
        rep.observe(snap(Some(12.5), true, false, 0));
        rep.observe(snap(Some(40.0), false, false, 1));
        rep.observe(snap(Some(60.0), false, true, 1));
        rep.observe(snap(Some(60.0), false, true, 1));
        rep.finish();
        let urls = stat_urls(&http);
        let kinds: Vec<(&str, Option<String>, Option<String>)> = urls
            .iter()
            .map(|u| (if u.contains("/playback?") { "start" } else { "watch" }, param(u, "cmt"), param(u, "state")))
            .collect();
        let s = |a: &str| Some(a.to_string());
        assert_eq!(
            kinds,
            [
                ("start", s("0"), None),
                ("watch", s("5.000"), s("playing")),
                ("watch", s("12.500"), s("paused")),
                ("watch", s("40.000"), s("playing")),
                ("watch", s("60.000"), s("ended")),
            ],
            "{urls:?}"
        );
        assert_eq!(param(&urls[4], "final").as_deref(), Some("1"));
        assert!(urls.iter().all(|u| param(u, "len").is_none_or(|l| l == "60.000")));
        assert_eq!(param(&urls[1], "cpn"), param(&urls[0], "cpn"));
        no_secret_in_log();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// A reporter of a 600 s video with fake URLs, over `http`.
    fn reporter_over(http: Arc<dyn Http + Send + Sync>) -> Arc<StatsReporter> {
        let url = |k: &str| Some(format!("https://www.youtube.com/api/stats/{k}?docid=x"));
        let client = Client::new("UA", &[], &json!({"client": {"clientName": "WEB", "clientVersion": "2.0"}})).unwrap();
        StatsReporter::start(Stats::new(Tracking { playback_url: url("playback"), watchtime_url: url("watchtime") }), 600.0, http, client, capture)
    }

    /// The `watchtime` requests of `play`, then those that `close` adds (2 calls: 1 report at most).
    fn watchtimes_of_close(play: impl FnOnce(&StatsReporter)) -> (usize, Vec<String>) {
        let http = Arc::new(Fake::new(""));
        let rep = reporter_over(http.clone());
        play(&rep);
        // The queue is in order: the count of `play` is known once its marker ran.
        let (tx, rx) = mpsc::channel();
        rep.tx.lock().unwrap().as_ref().unwrap().send(Job::Call(Box::new(move || tx.send(()).unwrap()))).ok().unwrap();
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let watch = || stat_urls(&http).into_iter().filter(|u| u.contains("/watchtime?")).collect::<Vec<_>>();
        let before = watch().len();
        rep.close();
        rep.close();
        rep.observe(snap(Some(500.0), true, false, 9));
        rep.finish();
        (before, watch().split_off(before))
    }

    /// REQ-YT-029: a stop by the user sends 1 last `watchtime` with the last position and state.
    #[test]
    fn close_sends_the_last_position_and_state_once() {
        for (paused, state) in [(false, "playing"), (true, "paused")] {
            let (before, last) = watchtimes_of_close(|r| {
                for s in 0..=20 {
                    r.observe(snap(Some(s as f64), paused && s == 20, false, 0));
                }
            });
            // Reports at 3 s and 13 s, and at the pause.
            let st = if paused { "20.000" } else { "13.000" };
            assert_eq!((before, last.len()), (if paused { 3 } else { 2 }, 1), "{last:?}");
            let get = |k: &str| param(&last[0], k);
            assert_eq!([get("cmt"), get("st"), get("et"), get("state"), get("final")], [Some("20.000".into()), Some(st.into()), Some("20.000".into()), Some(state.into()), None]);
        }
    }

    #[test]
    fn close_sends_nothing_before_the_first_frame_after_the_end_and_at_a_break() {
        assert_eq!(watchtimes_of_close(|r| r.observe(snap(None, false, false, 0))), (0, vec![]));
        assert_eq!(watchtimes_of_close(|r| {
            r.observe(snap(Some(1.0), false, false, 0));
            r.observe(snap(Some(600.0), false, true, 0));
        }), (1, vec![]));
        // At the break, and in the new engine before it is back there.
        assert_eq!(watchtimes_of_close(|r| {
            r.observe(snap(Some(5.0), false, false, 0));
            r.resume_at(30.0);
        }), (1, vec![]));
        assert_eq!(watchtimes_of_close(|r| {
            r.observe(snap(Some(5.0), false, false, 0));
            r.resume_at(30.0);
            r.observe(snap(Some(0.0), false, false, 0));
        }), (1, vec![]));
    }

    /// Answers after a delay.
    struct Slow(Duration);
    impl Http for Slow {
        fn request(&self, _: &str, _: &str, _: &[(String, String)], _: Option<&str>) -> Result<String, Error> {
            std::thread::sleep(self.0);
            Ok(String::new())
        }
    }

    static WAIT_LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

    /// `wait_sent` without its program-wide list: a server that answers after 10 s (2 playbacks)
    /// holds it 3 s in all.
    #[test]
    fn wait_sent_has_a_limit_of_3_s_and_says_so() {
        let log: fn(&str) = |l| WAIT_LOG.lock().unwrap().push(l.to_string());
        let ended = |delay: Duration| -> Wait {
            let rep = reporter_over(Arc::new(Slow(delay)));
            rep.observe(snap(Some(1.0), false, false, 0));
            rep.close();
            Box::new(move |w| rep.finish_within(w))
        };
        wait_all(Vec::new(), log);
        assert!(WAIT_LOG.lock().unwrap().is_empty());
        wait_all(vec![ended(Duration::ZERO)], log);
        let fast = std::mem::take(&mut *WAIT_LOG.lock().unwrap());
        assert!(fast.len() == 1 && fast[0].starts_with("stats: waited "), "{fast:?}");
        let t = Instant::now();
        wait_all(vec![ended(Duration::from_secs(10)), ended(Duration::from_secs(10))], log);
        let took = t.elapsed();
        assert!(took >= FINISH_WAIT && took < FINISH_WAIT + Duration::from_millis(500), "{took:?}");
        assert_eq!(WAIT_LOG.lock().unwrap()[0], "stats: last reports not sent within 3 s");
    }

    /// An ad video stops after the `player` request: no SABR request, no engine source.
    #[test]
    fn ad_video_sends_no_sabr_request() {
        use crate::youtube_media::tests::{Fake as Sabr, serve};
        let e = env("ads");
        let (url, seen) = serve(Sabr::default());
        let mut v: Value = serde_json::from_str(&player_json("OK", Some(json!([{"adPlacementRenderer": {}}])), good_formats())).unwrap();
        v["streamingData"]["serverAbrStreamingUrl"] = json!(url);
        let http = Arc::new(Fake::new(&v.to_string()));
        let err = open(&cfg(&e, &http, "ok"), ID, http.clone()).err();
        assert_eq!(err, Some(Error::Ads));
        std::thread::sleep(Duration::from_millis(200));
        assert!(seen.lock().unwrap().is_empty(), "a SABR request was sent");
        assert!(stat_urls(&http).is_empty());
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// The gap between 2 stages: from the end of one engine's play (its limit) through
    /// `Engine::finish` to the first frame of the next engine, over the clear Angel One files and
    /// the fake SABR server. The player loop adds only its loading screen. Needs the network for
    /// the test files: `cargo test --lib stage_gap -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn stage_gap_is_under_a_second() {
        use crate::engine::{Engine, Options};
        use crate::youtube_media::tests::{Data, Fake as Sabr, load_file, serve};
        let base = crate::trailer::CLEAR_BASE;
        let ((vi, vs), (ai, asg)) = (load_file(&format!("{base}video_576p_1.5M_h264.mp4")), load_file(&format!("{base}audio_en_2c_128k_aac.mp4")));
        let (url, _seen) = serve(Sabr { per_response: 2, data: Some(Arc::new(Data { init: [vi, ai], segs: [vs, asg] })), ..Sabr::default() });
        let e = env("gap");
        let formats = vec![avc(137, 576, 1_500_000), aac(140, 128_000)];
        let mut v: Value = serde_json::from_str(&player_json("OK", None, formats)).unwrap();
        v["streamingData"]["serverAbrStreamingUrl"] = json!(url);
        let http = Arc::new(Fake::new(&v.to_string()));
        let start = |limit: f64| {
            let opened = open(&cfg(&e, &http, "ok"), ID, http.clone()).unwrap();
            let (engine, view) = Engine::start(Options { limit_secs: limit, no_audio: true, inject_decode_err: Vec::new(), content: opened.source }).unwrap();
            (engine, view, opened.media)
        };
        let mut gaps = Vec::new();
        for _ in 0..3 {
            // Stage 1 plays 2 s and ends at its limit.
            let (engine, mut view, media) = start(2.0);
            while view.tick().wait.is_some() {
                std::thread::sleep(Duration::from_millis(20));
            }
            let t_end = Instant::now();
            let _ = engine.finish();
            media.close_all();
            // Stage 2: its first frame.
            let (engine, mut view, media) = start(1.0);
            while view.position().is_none() {
                assert!(view.tick().wait.is_some(), "stage 2 ended before its first frame");
                assert!(t_end.elapsed() < Duration::from_secs(20), "no first frame");
                std::thread::sleep(Duration::from_millis(5));
            }
            gaps.push(t_end.elapsed().as_millis());
            let _ = engine.finish();
            media.close_all();
        }
        println!("[stage-gap] ms from the end of stage 1 to the first frame of stage 2: {gaps:?}");
        assert!(gaps.iter().all(|g| *g < 1000), "{gaps:?}");
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    fn player_vars(player_response: &Value) -> String {
        url::form_urlencoded::Serializer::new(String::new()).extend_pairs([("length_seconds", "10"), ("x", "y"), ("player_response", &player_response.to_string())]).finish()
    }

    fn ad_item(id: &str, skip_ms: Option<u64>) -> Value {
        ad_item_at(id, skip_ms, "http://127.0.0.1:9/sabr")
    }

    /// An ad whose SABR stream is at `sabr_url`.
    fn ad_item_at(id: &str, skip_ms: Option<u64>, sabr_url: &str) -> Value {
        let list = |n: &str| json!([{"baseUrl": format!("https://www.youtube.com/pagead/{n}?id={id}&ev={n}")}, {"baseUrl": format!("https://ads.example.com/{n}?id={id}&ev={n}")}]);
        let mut r = json!({
            "externalVideoId": id,
            "playerVars": player_vars(&ad_player_response(sabr_url)),
            "pings": {
                "impressionPings": list("impressionPings"), "startPings": list("startPings"), "completePings": list("completePings"),
                "skipPings": list("skipPings"), "activeViewViewablePings": list("activeViewViewablePings"),
            },
        });
        if let Some(s) = skip_ms {
            r["playerOverlay"] = json!({"instreamAdPlayerOverlayRenderer": {"skipOrPreviewRenderer": {"skipAdRenderer": {"skipOffsetMilliseconds": s.to_string()}}}});
        }
        json!({"adPlacementRenderer": {"config": {"adPlacementConfig": {"kind": "AD_PLACEMENT_KIND_START"}}, "renderer": {"instreamVideoAdRenderer": r}}})
    }

    /// Without the switch a pre-roll ad stops; with it the ads become stages. An ad that cannot
    /// be read as a pre-roll ad stops in both cases.
    #[test]
    fn the_ad_switch_decides_between_stop_and_stages() {
        let two = json!([ad_item("adAAAAAAAA1", None), ad_item("adBBBBBBBB2", Some(5000))]);
        let resp = player_json("OK", Some(two), good_formats());
        assert_eq!(parse_player_ads(&resp, 1080, |_| {}, false).err(), Some(Error::Ads));
        let info = parse_player_ads(&resp, 1080, |_| {}, true).unwrap();
        assert_eq!(info.ads.iter().map(|a| a.video_id.as_str()).collect::<Vec<_>>(), ["adAAAAAAAA1", "adBBBBBBBB2"]);
        let broken = player_json("OK", Some(json!([ad_item("adAAAAAAAA1", None), {"adPlacementRenderer": {"renderer": {"instreamVideoAdRenderer": {"externalVideoId": "adCCCCCCCC3"}}}}])), good_formats());
        assert_eq!(parse_player_ads(&broken, 1080, |_| {}, true).err(), Some(Error::Ads));
        let slot_only = player_json("OK", Some(json!([{"adSlotRenderer": {}}])), good_formats());
        assert_eq!(parse_player_ads(&slot_only, 1080, |_| {}, true).err(), Some(Error::Ads));
        // No ad: no stages, with or without the switch.
        let none = player_json("OK", None, good_formats());
        assert!(parse_player_ads(&none, 1080, |_| {}, true).unwrap().ads.is_empty());
    }

    /// `open` with 2 ads: 2 stages in order, then the video; the ad reports go out in order, each
    /// list once per URL, the cookie only to `www.youtube.com`, no `activeView*`. A skip sends the
    /// `skipPings` of this ad and none of `completePings`; the other ad does not play.
    #[test]
    fn open_gives_ad_stages_and_the_reports_follow_the_run() {
        use crate::youtube_ads::Phase;
        use crate::youtube_media::tests::{AUDIO_ITAG, Fake as Sabr, Prog, VIDEO_ITAG, serve};
        let prog = |id: &str, itags: [i32; 2]| Prog { video_id: id.into(), itags, count: 3, fim: true, corrupt_init: false, silent: false };
        let (url, _seen) = serve(Sabr { progs: vec![prog("adAAAAAAAA1", [301, 302]), prog("adBBBBBBBB2", [303, 304]), prog(ID, [VIDEO_ITAG, AUDIO_ITAG])], ..Sabr::default() });
        let e = env("adson");
        let items = json!([ad_item("adAAAAAAAA1", Some(5000)), ad_item("adBBBBBBBB2", None)]);
        let formats = vec![avc(137, 576, 1_500_000), aac(140, 128_000)];
        let mut v: Value = serde_json::from_str(&player_json("OK", Some(items), formats)).unwrap();
        v["streamingData"]["serverAbrStreamingUrl"] = json!(url);
        let http = Arc::new(Fake::new(&v.to_string()));
        let opened = open(&ad_cfg(&e, &http), ID, http.clone()).unwrap();
        assert_eq!(opened.stages.iter().map(|s| (s.n, s.m, s.source.name.clone())).collect::<Vec<_>>(), [(1, 2, "youtube-ad1".to_string()), (2, 2, "youtube-ad2".to_string())]);
        assert_eq!(opened.source.name, "youtube");
        let run = opened.run.clone().expect("an ad run");
        let at = |s: f64| snap(Some(s), false, false, 0);
        run.observe(&at(0.0));
        let view = run.view().unwrap();
        assert_eq!((view.n, view.m, view.skip.clone()), (1, 2, crate::youtube_ads::SkipUi::Countdown(5)));
        run.observe(&at(2.0));
        assert!(!run.skip(), "no skip before the skip time");
        run.observe(&at(5.0));
        assert!(run.skip());
        assert_eq!(run.phase(), Phase::Content);
        assert!(!run.stage_ended(), "after a skip no other ad follows");
        run.finish();
        opened.media.close_all();
        let sent: Vec<(String, bool)> = http
            .recs()
            .into_iter()
            .filter(|r| r.url.contains("ev="))
            .map(|r| (r.url.clone(), r.headers.iter().any(|(k, _)| k == "Cookie")))
            .collect();
        let evs = |name: &str| sent.iter().filter(|(u, _)| u.contains(&format!("ev={name}"))).count();
        assert_eq!((evs("impressionPings"), evs("startPings"), evs("skipPings")), (2, 2, 2), "{sent:?}");
        assert_eq!((evs("completePings"), evs("activeViewViewablePings")), (0, 0));
        assert!(sent.iter().all(|(u, cookie)| *cookie == u.starts_with("https://www.youtube.com/")), "{sent:?}");
        assert!(sent.iter().all(|(u, _)| u.contains("id=adAAAAAAAA1")), "only the ad that played reports");
        no_secret_in_log();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// REQ-YT-080, decision 245: no `adPlacements`, and the SABR stream sends another video first. `open`
    /// sends no SABR request; the load of the video stops with `ADS_MSG`, logged in or not.
    #[test]
    fn an_ad_that_no_list_names_stops_the_load_of_the_video() {
        use crate::youtube_media::tests::{Fake as Sabr, Prog, serve};
        for login in [true, false] {
            let prog = |id: &str, itags: [i32; 2]| Prog { video_id: id.into(), itags, count: 3, fim: true, corrupt_init: false, silent: false };
            let (url, seen) = serve(Sabr { progs: vec![prog("adUUUUUUUU9", [160, 139]), prog(ID, [137, 140])], prefetch_last: true, ..Sabr::default() });
            let e = env(if login { "unlisted" } else { "unlistedanon" });
            let mut v: Value = serde_json::from_str(&player_json("OK", None, vec![avc(137, 576, 1_500_000), aac(140, 128_000)])).unwrap();
            v["streamingData"]["serverAbrStreamingUrl"] = json!(url);
            let http = Arc::new(Fake::new(&v.to_string()));
            let mut c = ad_cfg(&e, &http);
            if !login {
                c.cookies_file = e.dir.join("missing");
            }
            let opened = open(&c, ID, http.clone()).unwrap();
            assert!(opened.stages.is_empty() && opened.run.is_none());
            let sent = http.recs().len();
            std::thread::sleep(Duration::from_millis(100));
            assert!(seen.lock().unwrap().is_empty(), "no SABR request before a track loads");
            for t in [&opened.source.video, &opened.source.audio[0].track] {
                assert_eq!(load_error(&t.url), ADS_MSG);
            }
            assert_eq!(seen.lock().unwrap().len(), 1);
            opened.media.close_all();
            opened.reporter.finish();
            assert_eq!(http.recs().len(), sent, "no pings and no statistics");
            no_secret_in_log();
            assert!(!LOG.lock().unwrap().iter().any(|l| l.contains("adUUUUUUUU9")));
            let _ = std::fs::remove_dir_all(&e.dir);
        }
    }

    /// The browse window gives its size to `open_sized`, so f18 and f19 are in request #1 as in
    /// every later request; `yt-play` gives none and sends none.
    #[test]
    fn request_1_has_the_window_size_of_the_browse_window() {
        use crate::youtube_media::tests::serve;
        for size in [Some((1280, 720)), None] {
            let (url, seen) = serve(sabr_40_s());
            let e = env("viewport");
            let mut v: Value = serde_json::from_str(&player_json("OK", None, vec![avc(137, 576, 1_500_000), aac(140, 128_000)])).unwrap();
            v["streamingData"]["serverAbrStreamingUrl"] = json!(url);
            let http = Arc::new(Fake::new(&v.to_string()));
            let c = ad_cfg(&e, &http);
            let opened = match size {
                Some(_) => open_sized(&c, ID, http.clone(), size),
                None => open(&c, ID, http.clone()),
            }
            .unwrap();
            assert!(seen.lock().unwrap().is_empty(), "no SABR request before a track loads");
            crate::nfsource::provider_of(&opened.source.video.url).unwrap().load().unwrap();
            let r = seen.lock().unwrap().clone();
            assert_eq!((r[0].abr.client_viewport_width, r[0].abr.client_viewport_height), (size.map(|s| s.0), size.map(|s| s.1)));
            opened.media.close_all();
            let _ = std::fs::remove_dir_all(&e.dir);
        }
    }

    /// PR #869 review: a response with a mid-roll time and an item that has neither a known renderer
    /// nor a time stops; the time alone plays.
    #[test]
    fn an_unknown_item_next_to_a_midroll_time_stops() {
        let mid = placement("MILLISECONDS", "30000", "adBreakServiceRenderer");
        let parse = |items: Value| parse_player_ads(&player_json("OK", Some(items), good_formats()), 1080, |_| {}, true);
        assert_eq!(parse(json!([mid])).unwrap().breaks.mid.len(), 1);
        assert_eq!(parse(json!([mid, {"adPlacementRenderer": {}}])).err(), Some(Error::Ads));
    }

    /// From the entry (`open`: fake helper, fake `player` response, fake SABR server over the clear
    /// Angel One files) through the engine to the first frame. The statistics carry the engine's
    /// own position: after a seek and after a pause, the request's `cmt` is `View::position`.
    /// Needs the network for the test files.
    #[test]
    fn open_plays_to_the_first_frame_and_reports_the_engine_position() {
        use crate::engine::{Engine, Options};
        use crate::youtube_media::tests::{Data, Fake as Sabr, load_file, serve};
        let base = crate::trailer::CLEAR_BASE;
        let ((vi, vs), (ai, asg)) = (load_file(&format!("{base}video_576p_1.5M_h264.mp4")), load_file(&format!("{base}audio_en_2c_128k_aac.mp4")));
        let (url, seen) = serve(Sabr { per_response: 2, data: Some(Arc::new(Data { init: [vi, ai], segs: [vs, asg] })), ..Sabr::default() });
        let e = env("play");
        let formats = vec![avc(137, 576, 1_500_000), aac(140, 128_000)];
        let mut v: Value = serde_json::from_str(&player_json("OK", None, formats)).unwrap();
        v["streamingData"]["serverAbrStreamingUrl"] = json!(url);
        let http = Arc::new(Fake::new(&v.to_string()));
        let opened = open(&cfg(&e, &http, "ok"), ID, http.clone()).unwrap();
        assert_eq!((opened.video.itag, opened.audio.itag), (137, 140));
        let content = opened.source;
        let (engine, mut view) = Engine::start(Options { limit_secs: f64::INFINITY, no_audio: true, inject_decode_err: Vec::new(), content }).unwrap();
        let t0 = Instant::now();
        let mut stage = 0;
        let mut at = Vec::new();
        let rep = opened.reporter.clone();
        let observe = |view: &crate::engine::View, rep: &StatsReporter, seeks: u64| {
            let pos = view.position();
            rep.observe(snap(pos, view.is_paused(), view.ended(), seeks));
            pos
        };
        while t0.elapsed() < Duration::from_secs(90) {
            let tick = view.tick();
            let Some(wait) = tick.wait else { break };
            match (stage, view.position()) {
                // First frame shown.
                (0, Some(_)) => {
                    at.push(observe(&view, &rep, 0).unwrap());
                    view.seek(30.0);
                    stage = 1;
                }
                (1, Some(p)) if p >= 30.0 => {
                    at.push(observe(&view, &rep, 1).unwrap());
                    view.pause(true);
                    stage = 2;
                }
                (2, Some(_)) if view.is_paused() => {
                    at.push(observe(&view, &rep, 1).unwrap());
                    stage = 3;
                }
                _ => {}
            }
            if stage == 3 {
                break;
            }
            std::thread::sleep(wait.min(Duration::from_millis(40)));
        }
        let report = engine.finish();
        rep.finish();
        assert_eq!(report.error, None);
        assert_eq!(stage, 3, "positions {at:?}");
        let urls = stat_urls(&http);
        // The last one is the stop, where the pause was.
        assert_eq!(urls.len(), 4, "{urls:?}");
        assert_eq!(param(&urls[3], "cmt"), param(&urls[2], "cmt"));
        assert!(urls[0].contains("/playback?"));
        assert_eq!(param(&urls[1], "cmt"), Some(format!("{:.3}", at[1])));
        assert_eq!(param(&urls[1], "state").as_deref(), Some("playing"));
        assert_eq!(param(&urls[2], "cmt"), Some(format!("{:.3}", at[2])));
        assert_eq!(param(&urls[2], "state").as_deref(), Some("paused"));
        assert!(at[1] >= 30.0, "{at:?}");
        assert!(!seen.lock().unwrap().is_empty());
        no_secret_in_log();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// The real engine over the gate: it plays through the break at 5 s (a forecast) without a
    /// pause in the clock, and stops with `MIDROLL_MSG` before the break at 11 s (a real ad).
    /// Needs the network for the test files.
    #[test]
    fn the_engine_plays_through_a_forecast_break_and_stops_before_an_ad() {
        use crate::engine::{Engine, Options};
        use crate::youtube_media::tests::{Data, Fake as Sabr, load_file, serve};
        let base = crate::trailer::CLEAR_BASE;
        let ((vi, vs), (ai, asg)) = (load_file(&format!("{base}video_576p_1.5M_h264.mp4")), load_file(&format!("{base}audio_en_2c_128k_aac.mp4")));
        let (url, _seen) = serve(Sabr { per_response: 2, data: Some(Arc::new(Data { init: [vi, ai], segs: [vs, asg] })), ..Sabr::default() });
        let e = env("gateplay");
        let mut v: Value = serde_json::from_str(&breaks_player(&url)).unwrap();
        v["adPlacements"] = json!([placement("MILLISECONDS", "5000", "adBreakServiceRenderer"), placement("MILLISECONDS", "11000", "adBreakServiceRenderer")]);
        let fake = Fake::new(&v.to_string());
        fake.ad_breaks.lock().unwrap().extend([Some(FORECAST_BREAK.to_string()), Some(r#"{"adSlots":[{"adSlotRenderer":{}}]}"#.to_string())]);
        let http = Arc::new(fake);
        let opened = open(&ad_cfg(&e, &http), ID, http.clone()).unwrap();
        let (engine, mut view) = Engine::start(Options { limit_secs: f64::INFINITY, no_audio: true, inject_decode_err: Vec::new(), content: opened.source }).unwrap();
        let (t0, mut last) = (Instant::now(), 0.0f64);
        while let Some(wait) = view.tick().wait {
            assert!(t0.elapsed() < Duration::from_secs(40), "the play hangs at {last}");
            last = view.position().unwrap_or(last);
            std::thread::sleep(wait.min(Duration::from_millis(40)));
        }
        let report = engine.finish();
        println!("[gate] stopped at {last:.3}s after {:.3}s", t0.elapsed().as_secs_f64());
        assert_eq!(report.error.as_deref(), Some(crate::youtube_ads::MIDROLL_MSG));
        assert!(last > 5.0 && last < 11.0, "stopped at {last}");
        assert_eq!(ad_break_requests(&http).iter().map(|r| r.1.as_str()).collect::<Vec<_>>(), ["5000", "11000"]);
        opened.media.close_all();
        let _ = std::fs::remove_dir_all(&e.dir);
    }

    /// The real engine with a break inside a fragment: the video stops within a frame of the
    /// break, and a new engine goes on from there. Needs the network for the test files.
    #[test]
    fn the_engine_stops_at_a_break_inside_a_fragment_and_goes_on_from_it() {
        use crate::engine::{Engine, Options};
        use crate::youtube_media::tests::{Data, Fake as Sabr, load_file, serve};
        const FRAME_S: f64 = 1.0 / 24.0;
        let base = crate::trailer::CLEAR_BASE;
        let ((vi, vs), (ai, asg)) = (load_file(&format!("{base}video_576p_1.5M_h264.mp4")), load_file(&format!("{base}audio_en_2c_128k_aac.mp4")));
        // The middle of the 2nd video fragment.
        let at_ms = vs[1].0 + vs[1].1 / 2;
        let at_s = at_ms as f64 / 1000.0;
        let (url, _seen) = serve(Sabr { per_response: 2, data: Some(Arc::new(Data { init: [vi, ai], segs: [vs, asg] })), ..Sabr::default() });
        let e = env("midengine");
        let mut v: Value = serde_json::from_str(&breaks_player(&url)).unwrap();
        v["adPlacements"] = json!([placement("MILLISECONDS", &at_ms.to_string(), "adBreakServiceRenderer")]);
        let fake = Fake::new(&v.to_string());
        fake.ad_breaks.lock().unwrap().push_back(Some(ad_slots(&[("adAAAAAAAA1", "http://127.0.0.1:9/sabr")])));
        let http = Arc::new(fake);
        let opened = open(&ad_cfg(&e, &http), ID, http.clone()).unwrap();
        let midrolls = opened.midrolls.clone().unwrap();
        midrolls.enable();
        let start = |content| Engine::start(Options { limit_secs: f64::INFINITY, no_audio: true, inject_decode_err: Vec::new(), content }).unwrap();
        let (engine, mut view) = start(opened.source);
        let (t0, mut last) = (Instant::now(), 0.0f64);
        let mut m = loop {
            let wait = view.tick().wait.expect("the engine ended before the break");
            assert!(t0.elapsed() < Duration::from_secs(40), "the play hangs at {last}");
            last = view.position().unwrap_or(last);
            if let Some(m) = midrolls.due(false) {
                break m;
            }
            std::thread::sleep(wait.min(Duration::from_millis(5)));
        };
        view.pause(true);
        assert_eq!(engine.finish().error, None);
        println!("[midroll] break at {at_s:.3}, the video stopped at {last:.3}");
        assert!((last - at_s).abs() <= FRAME_S + 0.02, "stopped at {last}, break at {at_s}");
        assert_eq!((m.pos_ms, m.resume_us, m.stages.len()), (at_ms, at_ms * 1000, 1));
        m.stages.drain(..).for_each(AdStage::close);

        let (engine, mut view) = start(midrolls.resume(m.pos_ms, m.resume_us).unwrap());
        view.seek(m.resume_us as f64 / 1e6);
        let (t0, mut first) = (Instant::now(), None);
        loop {
            let wait = view.tick().wait.expect("the engine ended after the break");
            assert!(t0.elapsed() < Duration::from_secs(40), "the play hangs after the break");
            // The picture tells that a frame is there; before it the position is the target.
            if let Some(p) = view.position() {
                let from = *first.get_or_insert(p);
                if p > from + 1.0 {
                    break;
                }
            }
            std::thread::sleep(wait.min(Duration::from_millis(5)));
        }
        let first = first.unwrap();
        println!("[midroll] the video went on at {first:.3}");
        assert!((first - at_s).abs() <= FRAME_S + 0.02, "went on at {first}, break at {at_s}");
        assert_eq!(engine.finish().error, None);
        assert_eq!(ad_break_requests(&http).len(), 1);
        opened.media.close_all();
        let _ = std::fs::remove_dir_all(&e.dir);
    }
}
