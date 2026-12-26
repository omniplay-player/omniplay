//! Apple TV playback: URL, playlists, track choice, license and release (APPLETV-PLAY, REQ-ATV-020..028).
//!
//! - Identity (lead decision 56): the web client on Linux, an unmodified CDM. No HDCP claim: only
//!   `avc1` variants with `HDCP-LEVEL=NONE` are kept (REQ-ATV-022).
//! - Region (REQ-ATV-010, 011): always the region of the account. The region part of the URL of
//!   the user is not used. No table of countries and `sf` values.
//! - Steps (`open`): login data, account region, the movie page, the assets of the movie, the
//!   master playlist (tokens, no cookie), the media playlists (at most 4 cookies, only to the hosts
//!   that the master playlist names).
//! - The assets (`Service::find_assets`, APPLETV-OBS7): from the JSON embedded in the movie page
//!   (`page_assets`), as the web client does when it loads the page. Only when the page has none:
//!   `uts/v3/movies/<id>` with the common parameters from the page (`page_params`).
//! - Those 4 cookies come from the login data and from `Set-Cookie` of the movie page and the
//!   master playlist. They stay in the memory of this process (`PlaylistCookies`).
//! - The engine reads the media playlists again without cookies, so their texts stay in memory
//!   for it (`hls::keep_texts`) until the release.
//! - License (`AppleLicense`): 1 CDM session and 1 `fpsRequest` (`start`) per key. The licenses are
//!   installed only when every `status` is 0, and every key must be usable then. Anything else
//!   ends playback (decision 54).
//! - Release (REQ-ATV-025): 1 `fpsRequest` with `stop` for the audio key, as the web client. Then
//!   all sessions are closed. The `stop` goes out after any `start` that was sent, whatever its
//!   result: the service can have given a license that did not arrive.
//! - No renewal, no subtitles, no viewing progress requests (REQ-ATV-026, 029, 030).
//!
//! No token, cookie, challenge, license, PSSH, key URI or URL query goes to the log or an error.
use anyhow::{anyhow, bail, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Value};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::Arc;
use std::time::Duration;
use url::Url;

use crate::appletv_auth::{account_region, AuthError, Client, Region};
use crate::appletv_login::{self, Cookies};
use crate::cdm::{self, Cdm};
use crate::disney_auth::Secret;
use crate::hls;
use crate::nfsource::{AudioSource, LicenseProvider, Source, Track};
use crate::seek_index::{http_error, read_error, redact_queries};

const WEB: &str = "https://tv.apple.com";
/// Common query parameters of the catalog API, from the JSON in the movie page.
const PARAMS: [&str; 7] = ["caller", "locale", "pfm", "sf", "utscf", "utsk", "v"];
/// The cookies of the media playlist requests (APPLETV-OBS4 section 1.2).
const PLAYLIST_COOKIES: [&str; 4] = ["cmrc_shld_mk_ck", "geo", "itspod", "vrep"];
/// Playable ids of the subscription channel start with this (APPLETV-PROGRESS-OBS section 2.1).
const CHANNEL: &str = "tvs.sbd.4000";
const KEY_SYSTEM: &str = "com.widevine.alpha";
/// System id in a Widevine `pssh` box.
const WIDEVINE_ID: [u8; 16] = [0xed, 0xef, 0x8b, 0xa9, 0x79, 0xd6, 0x4a, 0xce, 0xa3, 0xc8, 0x27, 0xdc, 0xd5, 0x1d, 0x21, 0xed];
const MAX_BODY: u64 = 10 << 20;
const MAX_REDIRECTS: usize = 3;
/// Limit of one license request, also of the one at the end of playback.
const LICENSE_TIMEOUT: Duration = Duration::from_secs(10);

pub const MOVIE_ONLY: &str = "第 1 版只支援電影的網址";
const NO_QUALITY: &str = "沒有可以播放的畫質";
const NOT_IN_REGION: &str = "你的地區沒有這部影片";
const NOT_LOGGED_IN: &str = "需要登入。請先執行 omniplay login appletv，再重新播放。";
const NO_ENCRYPTION: &str = "這部片沒有可用的加密資訊，目前不支援，已停止播放。";
const GENERAL: &str = "無法開始播放。請檢查網路後重新播放。";
const LICENSE_GENERAL: &str = "無法取得授權，已停止播放。請檢查網路後重新播放。";
const LICENSE_PARTIAL: &str = "服務只發出了部分的播放授權，已停止播放。";

/// An error text for the user.
#[derive(Debug)]
struct Shown(String);

impl std::fmt::Display for Shown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Shown {}

fn shown(text: impl Into<String>) -> anyhow::Error {
    Shown(text.into()).into()
}

/// The error for the user: a text made for the user stays, any other error goes to the log and
/// the user gets `general`.
fn for_user(e: anyhow::Error, general: &str) -> anyhow::Error {
    if e.is::<Shown>() || e.is::<AuthError>() || e.is::<crate::engine::Unsupported>() {
        return e;
    }
    eprintln!("[appletv] {}", redact_queries(&format!("{e:#}")));
    anyhow!("{general}")
}

// ---------------------------------------------------------------- URL

/// A movie of the service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Movie {
    /// The name part of the URL, percent-encoded.
    name: String,
    /// `umc.cmc.<id>`.
    pub id: String,
    /// `ctx_agid` of the URL of the user. Never made up: without it the parameter is not sent.
    ctx_agid: Option<String>,
}

/// The movie of a `tv.apple.com` URL: `/<region>/movie/<name>/umc.cmc.<id>`. The region part is not
/// kept (REQ-ATV-011 (b)), and of the query only `ctx_agid`. `None`: no title URL. `Some(Err)`: an episode or a show (`MOVIE_ONLY`).
pub fn parse_url(url: &Url) -> Option<Result<Movie, &'static str>> {
    if !matches!(url.scheme(), "http" | "https") || url.host_str() != Some("tv.apple.com") {
        return None;
    }
    let (_, kind, name, id) = title_path(url)?;
    match kind {
        "movie" => {
            let ctx_agid = url.query_pairs().find(|(k, v)| k == "ctx_agid" && !v.is_empty()).map(|(_, v)| v.into_owned());
            Some(Ok(Movie { name: name.to_string(), id: id.to_string(), ctx_agid }))
        }
        "episode" | "show" => Some(Err(MOVIE_ONLY)),
        _ => None,
    }
}

/// (region, kind, name, id) of the path of a title page.
fn title_path(url: &Url) -> Option<(&str, &str, &str, &str)> {
    let parts: Vec<&str> = url.path_segments()?.filter(|s| !s.is_empty()).collect();
    let [region, kind, name, id] = parts[..] else { return None };
    let tail = id.strip_prefix("umc.cmc.")?;
    let ok = region.len() == 2 && region.bytes().all(|b| b.is_ascii_alphabetic()) && !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_alphanumeric());
    ok.then_some((region, kind, name, id))
}

// ---------------------------------------------------------------- page and catalog

/// The values of `PARAMS` from the JSON in the scripts of `html`. The place of the JSON is not
/// known, so they are found by name: the object that has all of them, else for each name the
/// only value it has in the page. An error names what is missing, never a value.
fn page_params(html: &str) -> Result<Vec<(&'static str, String)>> {
    let docs = script_json(html, 1);
    let mut objects = Vec::new();
    docs.iter().for_each(|d| collect_objects(d, &mut objects));
    if let Some(o) = objects.iter().find(|o| PARAMS.iter().all(|n| scalar(o.get(*n)).is_some())) {
        return Ok(PARAMS.iter().filter_map(|n| Some((*n, scalar(o.get(*n))?))).collect());
    }
    let mut out = Vec::new();
    let mut missing = Vec::new();
    for n in PARAMS {
        let mut values: Vec<String> = objects.iter().filter_map(|o| scalar(o.get(n))).collect();
        values.sort();
        values.dedup();
        match values.len() {
            1 => out.push((n, values.remove(0))),
            _ => missing.push(n),
        }
    }
    if !missing.is_empty() {
        return Err(shown(format!("服務的網頁沒有需要的參數（{}），已停止播放。", missing.join("、"))));
    }
    Ok(out)
}

/// The JSON values of each `<script>` of `html` (a JSON script, or `name = {...}`). Only the
/// first `max` brackets outside of a value are tried per script.
fn script_json(html: &str, max: usize) -> Vec<Value> {
    let mut out = Vec::new();
    for s in html.split("<script").skip(1) {
        let Some((_, body)) = s.split_once('>') else { continue };
        let mut rest = body.split("</script").next().unwrap_or("");
        for _ in 0..max {
            let Some(at) = rest.find(['{', '[']) else { break };
            rest = &rest[at..];
            let mut values = serde_json::Deserializer::from_str(rest).into_iter::<Value>();
            let value = values.next();
            let end = values.byte_offset();
            match value {
                Some(Ok(v)) => {
                    out.push(v);
                    rest = &rest[end..];
                }
                // Program text: the next bracket.
                _ => rest = &rest[1..],
            }
        }
    }
    out
}

fn collect_objects<'a>(v: &'a Value, out: &mut Vec<&'a serde_json::Map<String, Value>>) {
    match v {
        Value::Object(o) => {
            out.push(o);
            o.values().for_each(|v| collect_objects(v, out));
        }
        Value::Array(a) => a.iter().for_each(|v| collect_objects(v, out)),
        _ => {}
    }
}

/// A text that is not empty, or a number.
fn scalar(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// The used fields of `playables[].assets`. No `Debug`: the URLs have queries.
struct Assets {
    hls: Url,
    certificate: Url,
    key_server: Url,
    /// `fpsKeyServerQueryParameters`: `adamId`, `svcId`, `isExternal`, as the service gives them.
    adam_id: Value,
    svc_id: Value,
    is_external: Value,
}

/// The entries of `playables` with a playlist, with their ids. It is a list or an object by id.
fn playables(v: Option<&Value>) -> Vec<(&str, &Value)> {
    let all: Vec<(&str, &Value)> = match v {
        Some(Value::Array(a)) => a.iter().map(|p| (p.get("id").and_then(Value::as_str).unwrap_or(""), p)).collect(),
        Some(Value::Object(o)) => o.iter().map(|(k, p)| (k.as_str(), p)).collect(),
        _ => Vec::new(),
    };
    all.into_iter().filter(|(_, p)| p.pointer("/assets/hlsUrl").is_some_and(Value::is_string)).collect()
}

/// The playable of the subscription channel, else the first one.
fn choose<'a>(list: &[(&str, &'a Value)]) -> Option<&'a Value> {
    list.iter().find(|(id, _)| id.starts_with(CHANNEL)).or(list.first()).map(|(_, p)| *p)
}

/// The assets of the movie in a `uts/v3/movies/<id>` answer.
fn api_assets(answer: &Value, allowed: fn(&Url) -> bool) -> Result<Assets> {
    let list = playables(answer.pointer("/data/playables"));
    assets(choose(&list).ok_or_else(|| shown("這部影片沒有可以播放的內容"))?, allowed)
}

/// The assets of the movie `id` in the JSON of its page. The place of the JSON is not known, so
/// `playables` is found by name. An entry is taken only when it is of this movie: the title that
/// the entry names, else the title that the object around `playables` names. `None`: no such entry.
fn page_assets(html: &str, id: &str, allowed: fn(&Url) -> bool) -> Option<Result<Assets>> {
    let docs = script_json(html, usize::MAX);
    let mut objects = Vec::new();
    docs.iter().for_each(|d| collect_objects(d, &mut objects));
    let (mut found, mut own) = (0, Vec::new());
    for o in objects {
        let list = playables(o.get("playables"));
        found += list.len();
        let around = names_title(o, id);
        own.extend(list.into_iter().filter(|(key, p)| {
            let entry = p.as_object().and_then(|p| names_title(p, id));
            entry.or((*key == id).then_some(true)).or(around) == Some(true)
        }));
    }
    eprintln!("[appletv] page playables={found} of this movie={}", own.len());
    choose(&own).map(|p| assets(p, allowed))
}

/// Whether the titles (`umc.cmc.<id>`) that `o` names, in its own fields or as `content.id`, are
/// all `id`. `None`: it names no title.
fn names_title(o: &serde_json::Map<String, Value>, id: &str) -> Option<bool> {
    let content = o.get("content").and_then(|c| c.get("id"));
    let mut titles = o.values().chain(content).filter_map(Value::as_str).filter(|s| s.starts_with("umc.cmc.")).peekable();
    titles.peek()?;
    Some(titles.all(|t| t == id))
}

/// The `assets` of a playable.
fn assets(playable: &Value, allowed: fn(&Url) -> bool) -> Result<Assets> {
    let a = &playable["assets"];
    let url = |name: &str| {
        let u = a.get(name).and_then(Value::as_str).and_then(|u| Url::parse(u).ok());
        // The tokens go to these addresses: only the service's own hosts.
        u.filter(allowed).ok_or_else(|| anyhow!("assets.{name}: missing or not an address of the service"))
    };
    let param = |name: &str| {
        let v = a.get("fpsKeyServerQueryParameters").and_then(|q| q.get(name)).filter(|v| !v.is_null());
        v.cloned().ok_or_else(|| anyhow!("assets.fpsKeyServerQueryParameters.{name}: missing"))
    };
    Ok(Assets {
        hls: url("hlsUrl")?,
        certificate: url("wideVineCertificateUrl")?,
        key_server: url("fpsKeyServerUrl")?,
        adam_id: param("adamId")?,
        svc_id: param("svcId")?,
        is_external: param("isExternal")?,
    })
}

/// The master playlist URL with `cc` of the account's region (REQ-ATV-010). A `cc` of another
/// region is an error.
fn with_region(mut url: Url, region: &Region) -> Result<Url> {
    let cc = url.query_pairs().find(|(k, _)| k == "cc").map(|(_, v)| v.into_owned());
    match cc {
        Some(c) if c == region.cc => {}
        Some(_) => return Err(shown("影片的地區和帳號的地區不同，已停止播放。")),
        None => {
            url.query_pairs_mut().append_pair("cc", &region.cc);
        }
    }
    Ok(url)
}

// ---------------------------------------------------------------- requests

type HeaderList = Vec<(&'static str, String)>;

/// `h` without the 2 tokens: the general headers of the browser.
fn without_tokens(h: HeaderList) -> HeaderList {
    h.into_iter().filter(|(k, _)| !matches!(*k, "authorization" | "media-user-token" | "x-apple-music-user-token")).collect()
}

struct Answer {
    status: u16,
    location: Option<String>,
    set_cookie: Vec<String>,
    body: Vec<u8>,
}

/// 1 request. Every HTTP status is an `Answer`. An error has no URL and no header.
fn send(agent: &ureq::Agent, url: &Url, headers: &HeaderList, body: Option<&[u8]>) -> Result<Answer> {
    let mut r = agent.request(if body.is_some() { "POST" } else { "GET" }, url.as_str());
    for (k, v) in headers {
        r = r.set(k, v);
    }
    let sent = match body {
        Some(b) => r.send_bytes(b),
        None => r.call(),
    };
    let resp = match sent {
        Ok(x) | Err(ureq::Error::Status(_, x)) => x,
        Err(e) => return Err(http_error(e)),
    };
    let (status, location) = (resp.status(), resp.header("location").map(str::to_string));
    let set_cookie = resp.all("set-cookie").into_iter().map(str::to_string).collect();
    let mut b = Vec::new();
    resp.into_reader().take(MAX_BODY + 1).read_to_end(&mut b).map_err(|e| anyhow!("{}", read_error(&e)))?;
    if b.len() as u64 > MAX_BODY {
        bail!("answer larger than {MAX_BODY} bytes");
    }
    Ok(Answer { status, location, set_cookie, body: b })
}

/// The body of an HTTP 200; `what` names the request in the error.
fn ok_body(a: Answer, what: &str) -> Result<Vec<u8>> {
    if a.status != 200 {
        bail!("{what}: HTTP {}", a.status);
    }
    Ok(a.body)
}

/// No redirect is followed: ureq would send the tokens and cookies on to the new host.
fn agent(timeout: Duration) -> ureq::AgentBuilder {
    ureq::AgentBuilder::new().timeout(timeout).redirects(0)
}

fn cookie_header(c: &Cookies, names: &[&str]) -> String {
    names.iter().filter_map(|n| Some(format!("{n}={}", c.get(n)?))).collect::<Vec<_>>().join("; ")
}

/// 1 cookie for the media playlists. No `Debug`: the value is secret.
struct PlaylistCookie {
    name: &'static str,
    value: String,
    /// `None`: from the login data, for every host of `PlaylistHeaders::hosts`.
    domain: Option<CookieDomain>,
}

enum CookieDomain {
    /// No `Domain` attribute: only the host of the answer.
    Host(String),
    /// The `Domain` attribute without the leading dot: that host and its subdomains.
    Under(String),
}

impl CookieDomain {
    fn matches(&self, host: &str) -> bool {
        match self {
            CookieDomain::Host(h) => h == host,
            CookieDomain::Under(d) => host == d || host.strip_suffix(d.as_str()).is_some_and(|h| h.ends_with('.')),
        }
    }
}

/// The cookies with a name in `PLAYLIST_COOKIES`, in the memory of this process only. A later one
/// goes before an earlier one of the same name.
struct PlaylistCookies(Vec<PlaylistCookie>);

impl PlaylistCookies {
    fn from_login(c: &Cookies) -> PlaylistCookies {
        PlaylistCookies(PLAYLIST_COOKIES.iter().filter_map(|n| Some(PlaylistCookie { name: n, value: c.get(n)?.to_string(), domain: None })).collect())
    }

    /// Take the `Set-Cookie` values of an answer from `url`, as a browser does: a `Domain` that
    /// does not cover the host is refused. Other names, and cookies that are removed, are dropped.
    fn take(&mut self, url: &Url, set_cookie: &[String]) {
        let Some(host) = url.host_str() else { return };
        for line in set_cookie {
            let mut parts = line.split(';').map(str::trim);
            let Some((name, value)) = parts.next().and_then(|p| p.split_once('=')) else { continue };
            let Some(name) = PLAYLIST_COOKIES.into_iter().find(|n| *n == name.trim()) else { continue };
            let value = value.trim();
            let mut domain = CookieDomain::Host(host.to_string());
            let mut removed = value.is_empty() || !value.bytes().all(|b| (0x20..=0x7e).contains(&b));
            for (k, v) in parts.filter_map(|p| p.split_once('=')) {
                match k.trim().to_ascii_lowercase().as_str() {
                    "domain" if !v.trim().is_empty() => domain = CookieDomain::Under(v.trim().trim_start_matches('.').to_ascii_lowercase()),
                    "max-age" => removed |= v.trim().parse::<i64>().is_ok_and(|n| n <= 0),
                    _ => {}
                }
            }
            if !removed && domain.matches(host) {
                self.0.push(PlaylistCookie { name, value: value.to_string(), domain: Some(domain) });
            }
        }
    }

    /// How many of the names there are.
    fn count(&self) -> usize {
        PLAYLIST_COOKIES.iter().filter(|n| self.0.iter().any(|c| c.name == **n)).count()
    }

    /// The `Cookie` header for `host`. `None`: no cookie for it.
    fn header(&self, host: &str) -> Option<String> {
        let one = |n: &&str| self.0.iter().rev().find(|c| c.name == *n && c.domain.as_ref().is_none_or(|d| d.matches(host)));
        let all: Vec<String> = PLAYLIST_COOKIES.iter().filter_map(one).map(|c| format!("{}={}", c.name, c.value)).collect();
        (!all.is_empty()).then(|| all.join("; "))
    }
}

/// Adds the headers of the media playlist requests. The cookies go only to `hosts`.
struct PlaylistHeaders {
    general: HeaderList,
    cookies: PlaylistCookies,
    hosts: Vec<String>,
    /// HTTP status of the last answer (0: no answer), for the error text.
    last_status: Arc<AtomicU16>,
}

impl ureq::Middleware for PlaylistHeaders {
    fn handle(&self, mut r: ureq::Request, next: ureq::MiddlewareNext) -> Result<ureq::Response, ureq::Error> {
        for (k, v) in &self.general {
            r = r.set(k, v);
        }
        let host = r.request_url().ok().map(|u| u.host().to_string()).filter(|h| self.hosts.contains(h));
        if let Some(c) = host.and_then(|h| self.cookies.header(&h)) {
            r = r.set("cookie", &c);
        }
        let a = next.handle(r);
        // The middleware sees an HTTP error as an answer; ureq makes the `Err` after it.
        self.last_status.store(a.as_ref().map_or(0, |r| r.status()), Ordering::SeqCst);
        a
    }
}

/// The addresses of the service.
struct Service {
    web: Url,
    /// Hosts that can get tokens and cookies.
    allowed: fn(&Url) -> bool,
}

fn service_host(u: &Url) -> bool {
    u.scheme() == "https" && u.host_str().is_some_and(|h| h.ends_with(".apple.com"))
}

impl Service {
    /// The HTML of the page of `m` in the region of the account, as the web client loads it. A
    /// redirect is followed only to the page of the same title in the same region.
    fn page(&self, agent: &ureq::Agent, m: &Movie, region: &Region, headers: &HeaderList, cookies: &mut PlaylistCookies) -> Result<String> {
        let mut url = self.web.join(&format!("/{}/movie/{}/{}", region.storefront, m.name, m.id))?;
        for _ in 0..=MAX_REDIRECTS {
            let a = send(agent, &url, headers, None)?;
            cookies.take(&url, &a.set_cookie);
            match a.status {
                200 => return Ok(String::from_utf8_lossy(&a.body).into_owned()),
                404 => return Err(shown(NOT_IN_REGION)),
                300..=399 => {
                    let next = a.location.and_then(|l| url.join(&l).ok()).filter(|n| n.origin() == self.web.origin());
                    let next = next.ok_or_else(|| anyhow!("movie page: redirect to another site"))?;
                    let same = title_path(&next).is_some_and(|(r, k, _, id)| r.eq_ignore_ascii_case(&region.storefront) && k == "movie" && id == m.id);
                    if !same {
                        eprintln!("[appletv] movie page: redirect to another page");
                        return Err(shown(NOT_IN_REGION));
                    }
                    url = next;
                }
                s => bail!("movie page: HTTP {s}"),
            }
        }
        bail!("movie page: too many redirects")
    }

    /// The assets of `m` and where they are from: `page` (its HTML), else `api`.
    fn find_assets(&self, agent: &ureq::Agent, m: &Movie, html: &str, api_headers: &HeaderList) -> Result<(Assets, &'static str)> {
        match page_assets(html, &m.id, self.allowed) {
            Some(Ok(a)) => return Ok((a, "page")),
            Some(Err(e)) => eprintln!("[appletv] page: {e:#}"),
            None => {}
        }
        let params = page_params(html)?;
        eprintln!("[appletv] page parameters: {}", params.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(","));
        Ok((self.movie(agent, m, &params, api_headers)?, "api"))
    }

    /// `GET uts/v3/movies/<id>`.
    fn movie(&self, agent: &ureq::Agent, m: &Movie, params: &[(&str, String)], headers: &HeaderList) -> Result<Assets> {
        let mut url = self.web.join(&format!("/api/uts/v3/movies/{}", m.id))?;
        url.query_pairs_mut().extend_pairs(params).extend_pairs(m.ctx_agid.iter().map(|v| ("ctx_agid", v)));
        let a = send(agent, &url, headers, None)?;
        if a.status == 404 {
            return Err(shown(NOT_IN_REGION));
        }
        let v: Value = serde_json::from_slice(&ok_body(a, "movie data")?).map_err(|_| anyhow!("movie data: not JSON"))?;
        api_assets(&v, self.allowed)
    }

    /// The engine source of `m`. `dir`: the login data. `refresh`: the background login update.
    fn open(&self, client: &Client, dir: &Path, m: &Movie, refresh: &mut dyn FnMut() -> Result<Secret>) -> Result<Source> {
        let Some(c) = appletv_login::load(dir) else {
            eprintln!("{}", appletv_login::NOT_LOGGED_IN);
            return Err(shown(NOT_LOGGED_IN));
        };
        let region = account_region(client, &c.user_token(), refresh)?;
        eprintln!("[appletv] region={}", region.storefront);
        // The update writes new login data.
        let c = appletv_login::load(dir).unwrap_or(c);
        let headers = client.headers(&c.user_token())?;
        let general = without_tokens(headers.media());

        let plain = agent(Duration::from_secs(20)).build();
        let cookie = ("cookie", cookie_header(&c, appletv_login::COOKIE_NAMES));
        let mut web = general.clone();
        web.push(cookie.clone());
        let mut cookies = PlaylistCookies::from_login(&c);
        let html = self.page(&plain, m, &region, &web, &mut cookies)?;
        // The same site: a cookie and no `origin` (APPLETV-OBS7 section 2.1).
        let mut api = headers.media();
        api.push(cookie);
        let (a, from) = self.find_assets(&plain, m, &html, &api)?;
        eprintln!("[appletv] assets from={from}");

        let master_url = with_region(a.hls.clone(), &region)?;
        let answer = send(&plain, &master_url, &headers.media(), None)?;
        cookies.take(&master_url, &answer.set_cookie);
        eprintln!("[appletv] playlist cookies have={}/{}", cookies.count(), PLAYLIST_COOKIES.len());
        let text = ok_body(answer, "master playlist")?;
        let master = hls::parse_master(&String::from_utf8_lossy(&text), master_url.as_str())?;
        let (title, kept) = self.tracks(master, general, cookies)?;
        let license = AppleLicense::new(&a, headers.license(), &title.keys, title.audio_key, kept);
        Ok(Source {
            name: m.id.clone(),
            video: Track { url: title.video, sidx: None },
            video_alternates: Vec::new(),
            audio: title.audio,
            pssh: title.video_pssh,
            license: Box::new(license),
        })
    }

    /// Choose the tracks of `master` and read their playlists (REQ-ATV-021, 022).
    fn tracks(&self, mut master: hls::Master, general: HeaderList, cookies: PlaylistCookies) -> Result<(Tracks, hls::KeptTexts)> {
        master.variants.retain(|v| v.hdcp_level.as_deref() == Some("NONE"));
        // The service's limit is `HDCP-LEVEL`; no limit of our own.
        let no_limit = (u32::MAX, u32::MAX);
        hls::select(&master, no_limit).map_err(|e| {
            eprintln!("[appletv] track choice: {e:#}");
            shown(NO_QUALITY)
        })?;
        let uris = master.variants.iter().map(|v| &v.uri).chain(master.media.iter().filter_map(|r| r.uri.as_ref()));
        let mut hosts: Vec<String> = uris.filter_map(|u| Url::parse(u).ok()).filter(|u| (self.allowed)(u)).filter_map(|u| u.host_str().map(String::from)).collect();
        hosts.sort();
        hosts.dedup();
        let last_status = Arc::new(AtomicU16::new(0));
        let add = PlaylistHeaders { general, cookies, hosts, last_status: last_status.clone() };
        let o = hls::open_master(&agent(Duration::from_secs(20)).middleware(add).build(), &master, no_limit).map_err(|e| match last_status.load(Ordering::SeqCst) {
            s @ 400..=499 => shown(format!("服務拒絕了播放清單（HTTP {s}），已停止播放。")),
            _ => e,
        })?;
        let (w, h) = o.title.selection.video.resolution.unwrap_or_default();
        eprintln!("[appletv] video {w}x{h} hdcp=NONE");
        let kept = hls::keep_texts(o.texts.clone());
        Ok((Tracks::new(&o)?, kept))
    }
}

/// Open `m` for playback. The error text is for the user.
pub fn open(client: &Client, m: &Movie) -> Result<Source> {
    let s = Service { web: Url::parse(WEB).expect("web address"), allowed: service_host };
    s.open(client, &appletv_login::login_dir(), m, &mut appletv_login::refresh_once).map_err(|e| for_user(e, GENERAL))
}

// ---------------------------------------------------------------- tracks and keys

/// 1 Widevine key of the playlists. No `Debug`.
#[derive(Clone)]
struct LicenseKey {
    /// The `data:` URI as it is in the playlist.
    uri: String,
    pssh: Vec<u8>,
}

/// The keys of a media playlist, each once. A Widevine key without a `pssh` box is an error.
fn playlist_keys(p: &hls::MediaPlaylist) -> Result<Vec<LicenseKey>> {
    let mut out: Vec<LicenseKey> = Vec::new();
    for k in hls::widevine_keys(p) {
        let uri = k.uri.clone().unwrap_or_default();
        let pssh = uri_pssh(&uri).ok_or_else(|| anyhow!("a Widevine key URI has no pssh box"))?;
        if !out.iter().any(|o| o.pssh == pssh) {
            out.push(LicenseKey { uri, pssh });
        }
    }
    Ok(out)
}

/// The `pssh` box in a base64 `data:` URI. The media type can have other parameters than
/// `base64`, in any order (APPLETV-OBS4 section 2.3), so only the box itself is checked.
fn uri_pssh(uri: &str) -> Option<Vec<u8>> {
    let (_, data) = uri.strip_prefix("data:")?.rsplit_once(',')?;
    let b = B64.decode(data.trim()).ok()?;
    (b.get(4..8) == Some(b"pssh") && b.get(12..28) == Some(&WIDEVINE_ID)).then_some(b)
}

/// The key id in a `pssh` box of `uri_pssh`: field 2 of the Widevine data (16 bytes). `None`: the
/// data has another form.
fn pssh_key_id(pssh: &[u8]) -> Option<&[u8]> {
    let mut d = pssh.get(32..)?;
    // Field 1 (algorithm) can come first: a varint of 1 byte.
    if let [0x08, _, rest @ ..] = d {
        d = rest;
    }
    d.strip_prefix(&[0x12, 16])?.get(..16)
}

/// True when every one of `wanted` is usable. A key without a known id counts only in the number
/// of usable keys.
fn all_usable(wanted: &[LicenseKey], keys: &[(Vec<u8>, u32)]) -> bool {
    let usable: Vec<&[u8]> = keys.iter().filter(|(_, st)| *st == cdm::KEY_USABLE).map(|(id, _)| &id[..]).collect();
    usable.len() >= wanted.len() && wanted.iter().filter_map(|k| pssh_key_id(&k.pssh)).all(|id| usable.contains(&id))
}

/// The chosen tracks and the keys they need.
struct Tracks {
    video: String,
    video_pssh: Vec<u8>,
    audio: Vec<AudioSource>,
    /// The keys of the video, then those of the first audio track.
    keys: Vec<LicenseKey>,
    /// Index in `keys` of the audio key, the one that is released.
    audio_key: Option<usize>,
}

impl Tracks {
    fn new(o: &hls::OpenedMaster) -> Result<Tracks> {
        let mut keys = playlist_keys(&o.video)?;
        let video_pssh = keys.iter().flat_map(|k| k.pssh.clone()).collect();
        let first = playlist_keys(o.audio.first().ok_or_else(|| shown(NO_QUALITY))?)?;
        for k in &first {
            if !keys.iter().any(|x| x.pssh == k.pssh) {
                keys.push(k.clone());
            }
        }
        if keys.is_empty() {
            return Err(shown(NO_ENCRYPTION));
        }
        let audio_key = first.first().and_then(|k| keys.iter().position(|x| x.pssh == k.pssh));
        let mut audio = Vec::new();
        for (r, p) in o.title.selection.audio.iter().zip(&o.audio) {
            // A track with a key of its own could not play: no license is asked for it.
            let licensed = playlist_keys(p)?.iter().all(|k| keys.iter().any(|x| x.pssh == k.pssh));
            let Some(url) = r.uri.clone().filter(|_| licensed) else { continue };
            let lang = r.lang.clone().unwrap_or_else(|| r.name.clone());
            let name = if r.name.is_empty() { lang.clone() } else { r.name.clone() };
            audio.push(AudioSource { lang, name, track: Track { url, sidx: None } });
        }
        Ok(Tracks { video: o.title.selection.video.uri.clone(), video_pssh, audio, keys, audio_key })
    }
}

// ---------------------------------------------------------------- license

/// The CDM calls of the license steps. `Cdm`, or a fake one in the tests.
trait Sessions {
    type Id;
    fn certificate(&mut self, cert: &[u8]) -> Result<()>;
    /// A new session: its id and the license challenge.
    fn open(&mut self, pssh: &[u8]) -> Result<(Self::Id, Vec<u8>)>;
    fn update(&mut self, id: &Self::Id, license: &[u8]) -> Result<()>;
    /// The key ids and statuses of all sessions.
    fn keys(&self) -> Vec<(Vec<u8>, u32)>;
    fn close(&mut self, id: &Self::Id) -> Result<()>;
    fn close_all(&mut self) -> Result<usize>;
}

impl Sessions for Cdm {
    type Id = cdm::SessionId;
    fn certificate(&mut self, cert: &[u8]) -> Result<()> {
        self.set_server_certificate(cert)
    }
    fn open(&mut self, pssh: &[u8]) -> Result<(Self::Id, Vec<u8>)> {
        self.open_session(pssh)
    }
    fn update(&mut self, id: &Self::Id, license: &[u8]) -> Result<()> {
        self.update_session(id, license)
    }
    fn keys(&self) -> Vec<(Vec<u8>, u32)> {
        Cdm::keys(self)
    }
    fn close(&mut self, id: &Self::Id) -> Result<()> {
        self.close_session_id(id)
    }
    fn close_all(&mut self) -> Result<usize> {
        Cdm::close_all(self)
    }
}

/// The license of an Apple TV title for the engine. No `Debug`: it has the tokens.
struct AppleLicense {
    agent: ureq::Agent,
    certificate: Url,
    key_server: Url,
    headers: HeaderList,
    adam_id: Value,
    svc_id: Value,
    is_external: Value,
    keys: Vec<LicenseKey>,
    audio_key: Option<usize>,
    /// Number of the last `fpsRequest` (`streaming-keys[].id`).
    requests: u64,
    /// A `start` was sent, so the service can have given a license.
    requested: bool,
    /// The end steps ran.
    ended: bool,
    /// The playlist texts for the engine, until the end steps.
    kept: Option<hls::KeptTexts>,
    #[cfg(test)]
    lines: Vec<String>,
}

impl AppleLicense {
    fn new(a: &Assets, mut headers: HeaderList, keys: &[LicenseKey], audio_key: Option<usize>, kept: hls::KeptTexts) -> AppleLicense {
        headers.push(("x-apple-renewal", "true".into()));
        headers.push(("content-type", "application/json".into()));
        AppleLicense {
            agent: agent(LICENSE_TIMEOUT).build(),
            certificate: a.certificate.clone(),
            key_server: a.key_server.clone(),
            headers,
            adam_id: a.adam_id.clone(),
            svc_id: a.svc_id.clone(),
            is_external: a.is_external.clone(),
            keys: keys.to_vec(),
            audio_key,
            requests: 0,
            requested: false,
            ended: false,
            kept: Some(kept),
            #[cfg(test)]
            lines: Vec::new(),
        }
    }

    fn log(&mut self, line: String) {
        eprintln!("{line}");
        #[cfg(test)]
        self.lines.push(line);
    }

    /// 1 `fpsRequest` for key `k`: the license of a `start`, empty for a `stop`. An error unless
    /// every `status` is 0.
    fn request(&mut self, k: usize, action: &str, challenge: &[u8]) -> Result<Vec<u8>> {
        self.requests += 1;
        let id = self.requests;
        let body = json!({"streaming-request": {"version": 1, "streaming-keys": [{
            "id": id,
            "lease-action": action,
            "challenge": B64.encode(challenge),
            "uri": self.keys[k].uri,
            "key-system": KEY_SYSTEM,
            "adamId": self.adam_id,
            "svcId": self.svc_id,
            "isExternal": self.is_external,
        }]}});
        let refused = |code: String| match action {
            "stop" => shown(format!("停止時服務沒有確認釋放播放授權（{code}）")),
            _ => shown(format!("服務沒有發出播放授權（{code}），已停止播放。")),
        };
        let a = send(&self.agent, &self.key_server, &self.headers, Some(&serde_json::to_vec(&body)?))?;
        if a.status != 200 {
            self.log(format!("[appletv] fpsRequest {action}: HTTP {}", a.status));
            return Err(refused(format!("HTTP {}", a.status)));
        }
        let v: Value = serde_json::from_slice(&a.body).map_err(|_| anyhow!("fpsRequest {action}: answer is not JSON"))?;
        let answers = v.pointer("/streaming-response/streaming-keys").and_then(Value::as_array).filter(|l| !l.is_empty());
        let answers = answers.ok_or_else(|| anyhow!("fpsRequest {action}: answer without streaming-keys"))?;
        for s in answers {
            let status = s.get("status").and_then(Value::as_i64).ok_or_else(|| anyhow!("fpsRequest {action}: answer without a status"))?;
            if status != 0 {
                self.log(format!("[appletv] fpsRequest {action}: status={status}"));
                return Err(refused(format!("代碼 {status}")));
            }
        }
        if action != "start" {
            return Ok(Vec::new());
        }
        let own = answers.iter().find(|s| s.get("id").and_then(Value::as_u64) == Some(id));
        let license = own.and_then(|s| s.get("license")).and_then(Value::as_str).and_then(|l| B64.decode(l).ok()).filter(|l| !l.is_empty());
        license.ok_or_else(|| anyhow!("fpsRequest {action}: answer without a license"))
    }

    /// Ask for the license of every key, then install them (REQ-ATV-023, 027). After an error
    /// the end steps run here: the engine does not release a license it did not get.
    fn start<S: Sessions>(&mut self, c: &mut S) -> Result<()> {
        let r = self.try_start(c);
        if r.is_err() {
            self.end(c);
        }
        r.map_err(|e| for_user(e, LICENSE_GENERAL))
    }

    fn try_start<S: Sessions>(&mut self, c: &mut S) -> Result<()> {
        let general = without_tokens(self.headers.clone()).into_iter().filter(|(k, _)| !matches!(*k, "x-apple-renewal" | "content-type")).collect();
        c.certificate(&ok_body(send(&self.agent, &self.certificate, &general, None)?, "widevineCert")?)?;
        let mut got = Vec::new();
        for k in 0..self.keys.len() {
            let (id, challenge) = c.open(&self.keys[k].pssh)?;
            // Before the first request, not after its answer: `tools/nflease.py` uses this line too.
            if !std::mem::replace(&mut self.requested, true) {
                self.log("[appletv] license requested".into());
            }
            let license = self.request(k, "start", &challenge)?;
            got.push((id, license));
        }
        for (id, license) in &got {
            c.update(id, license)?;
        }
        let bytes = got.iter().map(|(_, l)| l.len()).sum();
        self.log(format!("[appletv] license {bytes} bytes"));
        let keys = c.keys();
        cdm::usable(&keys, bytes)?;
        if !all_usable(&self.keys, &keys) {
            return Err(shown(LICENSE_PARTIAL));
        }
        Ok(())
    }

    /// The end steps, 1 time (REQ-ATV-025): `stop` for the audio key when any `start` was sent,
    /// then all sessions are closed. True when the service confirmed the release.
    fn end<S: Sessions>(&mut self, c: &mut S) -> bool {
        if std::mem::replace(&mut self.ended, true) {
            return true;
        }
        let released = match self.audio_key.filter(|_| self.requested) {
            Some(k) => self.stop(c, k).map_err(|e| self.log(format!("[appletv] release: {}", redact_queries(&format!("{e:#}"))))).is_ok(),
            None => false,
        };
        if released {
            self.log("[appletv] license released".into());
        }
        let n = c.close_all().unwrap_or_else(|e| {
            eprintln!("[appletv] close the sessions: {e:#}");
            0
        });
        if !released {
            self.log(format!("[appletv] sessions closed n={n}"));
        }
        self.kept = None;
        released
    }

    /// The `stop` request with the challenge of a session of its own, as the web client's request
    /// has a full challenge (APPLETV-OBS4 section 3).
    fn stop<S: Sessions>(&mut self, c: &mut S, k: usize) -> Result<()> {
        let (id, challenge) = c.open(&self.keys[k].pssh)?;
        let r = self.request(k, "stop", &challenge);
        // Closed here, so that `n` counts only the sessions of the playback.
        if let Err(e) = c.close(&id) {
            eprintln!("[appletv] close the release session: {e:#}");
        }
        r.map(|_| ())
    }
}

impl LicenseProvider for AppleLicense {
    /// `_pssh` is the one of the video; the sessions use the keys of this provider.
    fn license(&mut self, c: &mut Cdm, _pssh: &[u8]) -> Result<()> {
        self.start(c)
    }

    /// Without the CDM there is no challenge, so nothing is sent. The engine uses `release_with`.
    fn release(&mut self) -> bool {
        self.log("[appletv] sessions closed n=0".into());
        false
    }

    fn release_with(&mut self, c: &mut Cdm) -> bool {
        self.end(c)
    }
}

#[cfg(test)]
mod tests;
