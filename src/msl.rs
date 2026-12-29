//! Netflix MSL client (non-Android path). See docs/player/msl.md.
//! Session keys and cookies are kept in ~/.config/omniplay/netflix (mode 600), never logged.

use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use anyhow::{anyhow, bail, Context, Result};
use base64::engine::general_purpose::{STANDARD as B64, URL_SAFE_NO_PAD as B64URL};
use base64::Engine;
use hmac::{Hmac, Mac};
use rand::{Rng, RngCore};
use regex::Regex;
use rsa::{pkcs8::EncodePublicKey, Oaep, RsaPrivateKey};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock, RwLockReadGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(not(windows))]
pub const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/108.0.0.0 Safari/537.36";
/// The Windows build says what it is: Edge on Windows (REQ-XPL-025, lead decision 171).
#[cfg(windows)]
pub const UA: &str = WINDOWS_UA;

/// The values of the Windows player (path B, PlayReady), as measured by T3-P (#463) and
/// accepted by the server. Changing one of them is a new license attempt that the lead
/// decides (REQ-XPL-034).
pub const WINDOWS_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36 Edg/159.0.0.0";
/// The first 2 parts of the ESN the site gives this client.
pub const WINDOWS_ESN_PREFIX: &str = "NFCDIE-03-";
pub const WINDOWS_PROFILES: [&str; 5] = ["heaac-2-dash", "heaac-2hq-dash", "playready-h264hpl30-dash", "playready-h264hpl31-dash", "webvtt-lssdh-ios8"];
/// The `profiles` of the manifest request (also the trailer manifest, `trailer::manifest_body`).
pub const MANIFEST_PROFILES: [&str; 19] = [
    "heaac-2-dash", "heaac-2hq-dash", "BIF240", "BIF320",
    "playready-h264mpl30-dash", "playready-h264mpl31-dash", "playready-h264mpl40-dash",
    "playready-h264hpl22-dash", "playready-h264hpl30-dash", "playready-h264hpl31-dash", "playready-h264hpl40-dash",
    "h264mpl30-dash-playready-prk-qc", "h264mpl31-dash-playready-prk-qc", "h264mpl40-dash-playready-prk-qc",
    "webvtt-lssdh-ios8",
    "vp9-profile0-L21-dash-cenc", "vp9-profile0-L30-dash-cenc", "vp9-profile0-L31-dash-cenc", "vp9-profile0-L40-dash-cenc",
];

/// What the requests say about the client (REQ-XPL-025). `Msl::handshake` uses
/// [`Client::current`]. The Windows PlayReady probe (REQ-XPL-033) fills it from its
/// config file.
#[derive(Clone, Debug, PartialEq)]
pub struct Client {
    pub user_agent: String,
    /// `browsername` of the MSL query string.
    pub browser_name: String,
    pub drm_type: String,
    pub drm_version: u32,
    pub profiles: Vec<String>,
}

impl Client {
    /// Edge on Windows with PlayReady ([`WINDOWS_UA`]).
    pub fn windows_edge() -> Client {
        Client {
            user_agent: WINDOWS_UA.into(),
            browser_name: "edgeoss".into(),
            drm_type: "playready".into(),
            drm_version: 30,
            profiles: WINDOWS_PROFILES.map(String::from).to_vec(),
        }
    }

    /// The client of this build.
    pub fn current() -> Client {
        if cfg!(windows) { Client::windows_edge() } else { Client::linux() }
    }

    pub fn linux() -> Client {
        Client {
            user_agent: UA.into(),
            browser_name: "chrome".into(),
            drm_type: "widevine".into(),
            drm_version: 25,
            profiles: MANIFEST_PROFILES.iter().map(|p| p.to_string()).collect(),
        }
    }
}

/// The trailer manifest (lead decision 127): plain JSON, no MSL.
const EP_TRAILER_MANIFEST: &str = "https://www.netflix.com/playapi/cadmium/manifest/1";
const EP_MANIFEST: &str = "https://www.netflix.com/msl/playapi/cadmium/licensedmanifest/1";
pub const BROWSE_URL: &str = "https://www.netflix.com/browse";
const EP_LICENSE: &str = "https://www.netflix.com/nq/msl_v1/cadmium/pbo_licenses/%5E1.0.0/router";
/// Playback events (B4, B0 `docs/catalog/api.md` 3.1).
const EP_EVENTS: &str = "https://www.netflix.com/msl/playapi/cadmium/event/1";
/// HTTP timeouts for the site and MSL requests. Writes use the read timeout.
pub const HTTP_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
pub const HTTP_READ_TIMEOUT: Duration = Duration::from_secs(20);

pub(crate) fn http_agent(read: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(HTTP_CONNECT_TIMEOUT).timeout_read(read).timeout_write(read).build()
}

pub(crate) fn is_timeout(e: &(dyn std::error::Error + 'static)) -> bool {
    let mut cur = Some(e);
    while let Some(e) = cur {
        if let Some(io) = e.downcast_ref::<std::io::Error>()
            && matches!(io.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock)
        {
            return true;
        }
        cur = e.source();
    }
    false
}

/// Name the request (`what`) in transport and body-read errors, and say when it timed out.
fn net_err(what: &str, e: impl std::error::Error + Send + Sync + 'static) -> anyhow::Error {
    if is_timeout(&e) {
        anyhow!("{what} request timed out: {e}")
    } else {
        anyhow!("{what} request failed: {e}")
    }
}

/// `$XDG_CONFIG_HOME/omniplay/netflix`; the first call may move the old directory (see `migrate`).
pub fn config_dir() -> PathBuf {
    crate::migrate::paths().netflix.clone()
}

pub fn write_private(path: &PathBuf, data: &[u8]) -> Result<()> {
    std::fs::create_dir_all(path.parent().unwrap())?;
    let mut f = crate::fsperm::open(std::fs::OpenOptions::new().write(true).create(true).truncate(true), 0o600).open(path)?;
    std::io::Write::write_all(&mut f, data)?;
    Ok(())
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

/// The login cookies. Clones share the session cookies (`NetflixId`, `SecureNetflixId`): a
/// profile switch replaces them (`set_session`) and the catalog, the `Msl` and every later
/// request use the new values. A reply that replaces them does the same (`rotate`).
#[derive(Clone)]
pub struct Cookies {
    session: Arc<RwLock<Session>>,
    /// Held while the memory and then the file change, so both end with the same values.
    saving: Arc<Mutex<()>>,
    /// The login data file that `rotate` writes. Only `load` sets it: other cookies (tests, a
    /// login that is not saved yet) are never written.
    file: Option<PathBuf>,
    pub nfvdid: Option<String>,
}

struct Session {
    netflix_id: String,
    secure_netflix_id: String,
    /// Every `NetflixId` of this login and profile: the first one and its rotations.
    /// `replace` starts a new list, so a late reply to a request of the session before a
    /// profile switch does not bring that session back.
    issued: Vec<String>,
    /// The 2 values this program last read from or wrote to the login data file. Other values
    /// in the file are of another program or a new login: they are not overwritten.
    known: (String, String),
}

impl Session {
    fn replace(&mut self, netflix_id: Option<String>, secure_netflix_id: Option<String>) {
        if let Some(v) = netflix_id {
            self.netflix_id = v;
        }
        if let Some(v) = secure_netflix_id {
            self.secure_netflix_id = v;
        }
        self.issued = vec![self.netflix_id.clone()];
    }
}

impl Cookies {
    pub fn new(netflix_id: String, secure_netflix_id: String, nfvdid: Option<String>) -> Self {
        let known = (netflix_id.clone(), secure_netflix_id.clone());
        let session = Session { issued: vec![netflix_id.clone()], known, netflix_id, secure_netflix_id };
        Cookies { session: Arc::new(RwLock::new(session)), saving: Arc::default(), file: None, nfvdid }
    }
    pub fn load() -> Result<Self> {
        Self::load_from(config_dir().join("cookies.json"))
    }
    fn load_from(p: PathBuf) -> Result<Self> {
        let v: Value = serde_json::from_slice(&std::fs::read(&p).with_context(|| format!("read {} (run `omniplay login netflix`)", p.display()))?)?;
        let g = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        let c = Cookies::new(
            g("NetflixId").ok_or_else(|| anyhow!("NetflixId missing"))?,
            g("SecureNetflixId").ok_or_else(|| anyhow!("SecureNetflixId missing"))?,
            g("nfvdid"),
        );
        Ok(Cookies { file: Some(p), ..c })
    }
    fn session(&self) -> (String, String) {
        let g = self.session.read().unwrap_or_else(|e| e.into_inner());
        (g.netflix_id.clone(), g.secure_netflix_id.clone())
    }
    /// The `NetflixId` value. Never log it.
    pub fn netflix_id(&self) -> String {
        self.session().0
    }
    /// The `SecureNetflixId` value. Never log it.
    pub fn secure_netflix_id(&self) -> String {
        self.session().1
    }
    /// Replace the session cookies of this value and all its clones with the values that the
    /// login data file has now. `None`: keep that one.
    pub fn set_session(&self, netflix_id: Option<String>, secure_netflix_id: Option<String>) {
        let _saving = self.saving.lock().unwrap_or_else(|e| e.into_inner());
        let mut g = self.session.write().unwrap_or_else(|e| e.into_inner());
        g.replace(netflix_id, secure_netflix_id);
        g.known = (g.netflix_id.clone(), g.secure_netflix_id.clone());
    }
    /// Save the session cookies in memory to `file` (`save_session_cookies`). The caller holds
    /// `saving`.
    fn save(&self, file: &Path) -> std::result::Result<bool, &'static str> {
        let new = self.session();
        let known = self.session.read().unwrap_or_else(|e| e.into_inner()).known.clone();
        let r = save_session_cookies(file, (&known.0, &known.1), (&new.0, &new.1));
        if r.is_ok() {
            self.session.write().unwrap_or_else(|e| e.into_inner()).known = new;
        }
        r
    }
    /// A profile switch: replace the session cookies of this value and all its clones, then
    /// save them to `file` (None: memory only). `None` value: keep that one.
    pub fn replace_session(&self, file: Option<&Path>, netflix_id: Option<String>, secure_netflix_id: Option<String>) -> std::result::Result<bool, &'static str> {
        let _saving = self.saving.lock().unwrap_or_else(|e| e.into_inner());
        self.session.write().unwrap_or_else(|e| e.into_inner()).replace(netflix_id, secure_netflix_id);
        file.map_or(Ok(false), |f| self.save(f))
    }
    /// Take the new session cookies of a reply (its `Set-Cookie` values) to a request with the
    /// `Cookie` header `sent`: first in memory (all clones), then in the login data file. The
    /// reply is dropped when `sent` is of the session before a profile switch. Returns the log
    /// line, names only; None: nothing changed.
    fn rotate(&self, sent: &str, set_cookie: &[&str]) -> Option<String> {
        let (nid, snid) = session_set_cookies(set_cookie);
        if nid.is_none() && snid.is_none() {
            return None;
        }
        let sent = sent.split(';').find_map(|c| c.trim().strip_prefix("NetflixId="))?;
        let _saving = self.saving.lock().unwrap_or_else(|e| e.into_inner());
        let mut changed = false;
        {
            let mut g = self.session.write().unwrap_or_else(|e| e.into_inner());
            if !g.issued.iter().any(|v| v == sent) {
                return None;
            }
            if let Some(v) = nid.as_ref().filter(|v| **v != g.netflix_id) {
                g.netflix_id = v.clone();
                g.issued.push(v.clone());
                changed = true;
            }
            if let Some(v) = snid.as_ref().filter(|v| **v != g.secure_netflix_id) {
                g.secure_netflix_id = v.clone();
                changed = true;
            }
        }
        let saved = self.file.as_deref().is_some_and(|f| self.save(f) == Ok(true));
        if !changed && !saved {
            return None;
        }
        let names: Vec<&str> = [("NetflixId", &nid), ("SecureNetflixId", &snid)].into_iter().filter(|(_, v)| v.is_some()).map(|(n, _)| n).collect();
        Some(format!("[netflix] cookie rotated names={} saved={}", names.join(","), u8::from(saved)))
    }
    /// `Cookie` header value. Never log it.
    pub fn header(&self) -> String {
        let (a, b) = self.session();
        let mut s = format!("NetflixId={a}; SecureNetflixId={b}");
        if let Some(n) = &self.nfvdid {
            s += &format!("; nfvdid={n}");
        }
        s
    }
}

/// The new `NetflixId` and `SecureNetflixId` values of `Set-Cookie` header values (the last one
/// of each name). Other cookies are ignored; an empty value or a removal (`is_removal`) is not a
/// new value.
pub fn session_set_cookies<S: AsRef<str>>(set_cookie: &[S]) -> (Option<String>, Option<String>) {
    let (mut a, mut b) = (None, None);
    for h in set_cookie {
        let Some((name, rest)) = h.as_ref().split_once('=') else { continue };
        let (value, attributes) = rest.split_once(';').unwrap_or((rest, ""));
        let value = value.trim();
        if value.is_empty() || is_removal(attributes, now()) {
            continue;
        }
        match name.trim() {
            "NetflixId" => a = Some(value.to_string()),
            "SecureNetflixId" => b = Some(value.to_string()),
            _ => {}
        }
    }
    (a, b)
}

/// The `Set-Cookie` attributes remove the cookie: `Max-Age` of 0 or less, or `Expires` not after
/// `now` (Unix seconds). An attribute that cannot be read is ignored, as a browser does.
fn is_removal(attributes: &str, now: u64) -> bool {
    attributes.split(';').filter_map(|a| a.split_once('=')).any(|(k, v)| {
        let v = v.trim();
        match k.trim().to_ascii_lowercase().as_str() {
            "max-age" => v.parse::<i64>().is_ok_and(|s| s <= 0),
            "expires" => cookie_date(v).is_some_and(|t| t <= now as i64),
            _ => false,
        }
    })
}

/// Unix seconds of a cookie date: `Wed, 01 Jan 2031 00:00:00 GMT`, also with `-` in the date and
/// a 2-digit year (RFC 6265 section 5.1.1).
fn cookie_date(s: &str) -> Option<i64> {
    let parts: Vec<&str> = s.split([' ', ',', '-']).filter(|p| !p.is_empty()).collect();
    let [_, day, month, year, time, ..] = parts[..] else { return None };
    let day: i64 = day.parse().ok().filter(|d| (1..=31).contains(d))?;
    let months = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let month = months.iter().position(|m| month.eq_ignore_ascii_case(m))? as i64 + 1;
    let year = match year.parse::<i64>().ok().filter(|y| (0..=9999).contains(y))? {
        y @ 0..=69 => y + 2000,
        y @ 70..=99 => y + 1900,
        y => y,
    };
    let hms: Vec<i64> = time.split(':').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let [h, m, sec] = hms[..] else { return None };
    // Days since 1970-01-01, with years that start in March (the leap day is the last day).
    let y = if month <= 2 { year - 1 } else { year };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * ((month + 9) % 12) + 2) / 5 + day - 1 - 719_468;
    Some(days * 86_400 + h * 3600 + m * 60 + sec)
}

/// The lock file of a login data file has the name of that file and this suffix.
pub const LOCK_SUFFIX: &str = ".lock";

/// Lock the login data file `path` for a write: an exclusive lock of `<path>.lock` (mode 600),
/// until the returned file is dropped. The directory must exist.
pub fn lock_login_file(path: &Path) -> std::io::Result<std::fs::File> {
    let mut lock = path.as_os_str().to_owned();
    lock.push(LOCK_SUFFIX);
    let lock = crate::fsperm::open(std::fs::OpenOptions::new().write(true).create(true).truncate(false), 0o600).open(lock)?;
    lock.lock()?;
    Ok(lock)
}

/// Write the session cookies `new` (`NetflixId`, `SecureNetflixId`) into the login data file
/// `path`: the other fields stay as they are, mode 600, a temporary file in the same directory,
/// then rename. `lock_login_file` holds from the read to the rename. The file is written only
/// when it still has `known`, the values this program knows: other values are of another program
/// or a new login. A file that is gone under the lock (a logout) is not made again: `read`.
/// `Ok(false)`: the file has `new` already and is not written. `Err` is the kind
/// of the failure (`read`, `lock`, `parse`, `changed`, `write`, `rename`), never a path or a value.
pub fn save_session_cookies(path: &Path, known: (&str, &str), new: (&str, &str)) -> std::result::Result<bool, &'static str> {
    // No login data file (logged out): no lock file is made.
    if !path.exists() {
        return Err("read");
    }
    let _lock = lock_login_file(path).map_err(|_| "lock")?;
    let bytes = std::fs::read(path).map_err(|_| "read")?;
    let mut v: Value = serde_json::from_slice(&bytes).map_err(|_| "parse")?;
    let obj = v.as_object_mut().ok_or("parse")?;
    let has = |k: &str| obj.get(k).and_then(Value::as_str);
    let now = (has("NetflixId"), has("SecureNetflixId"));
    if now == (Some(new.0), Some(new.1)) {
        return Ok(false);
    }
    if now != (Some(known.0), Some(known.1)) {
        return Err("changed");
    }
    obj.insert("NetflixId".into(), Value::String(new.0.into()));
    obj.insert("SecureNetflixId".into(), Value::String(new.1.into()));
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".tmp{}", std::process::id()));
    let tmp = PathBuf::from(tmp);
    let written = (|| -> std::io::Result<()> {
        let mut f = crate::fsperm::open(std::fs::OpenOptions::new().write(true).create(true).truncate(true), 0o600).open(&tmp)?;
        crate::fsperm::set_file(&f, 0o600)?;
        std::io::Write::write_all(&mut f, v.to_string().as_bytes())?;
        f.sync_all()
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
        return Err("write");
    }
    // An own write: the watch of the re-login screen does not take it for a new login.
    crate::disney_auth::rename_own(&tmp, path).map_err(|_| {
        let _ = std::fs::remove_file(&tmp);
        "rename"
    })?;
    Ok(true)
}

/// Values scraped from netflix.com/browse reactContext.
pub struct Site {
    pub esn: String,
    pub build_identifier: String,
    pub locale: String,
    pub ui_version: String,
    pub browser_version: String,
    pub os_name: String,
    pub os_version: String,
    pub client_version: String,
    /// `authURL`: session credential sent with every shakti request. Never log it.
    pub auth_url: String,
    /// shakti API prefix (`memberapi`); the catalog endpoint is `<api_url>/pathEvaluator`.
    pub api_url: String,
    /// Current profile guid (`x-netflix.request.client.user.guid`).
    pub profile_guid: String,
    pub ads_plan: bool,
    /// Shape of `authURL` and `memberapi` when either is unusable, e.g.
    /// `authURL=missing memberapi=object[path,protocol]`. Names, JSON types, lengths and object
    /// keys (sorted) only, never values. Empty when both fields are usable.
    pub catalog_diag: String,
    /// The Pinot home sections of the GraphQL cache in this page (TD-NF-HOME-PINOT), kept in
    /// memory only, never written or logged. The catalog takes it for its first home, so that home
    /// needs no second `/browse` read. None: not read or already taken.
    pub pinot: Option<std::result::Result<crate::catalog_pinot::PinotPage, crate::catalog_pinot::PinotError>>,
}

/// `Site::fetch` failure. The catalog maps `Network` and `NotLoggedIn` to its own errors.
#[derive(Debug)]
pub enum SiteError {
    Network(String),
    NotLoggedIn(String),
    Other(String),
}

impl std::fmt::Display for SiteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SiteError::Network(m) | SiteError::NotLoggedIn(m) | SiteError::Other(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for SiteError {}

fn unescape_js(s: &str) -> String {
    // reactContext is a JS literal: \xNN escapes are not valid JSON; turn them into \u00NN.
    let re = Regex::new(r"\\x([0-9A-Fa-f]{2})").unwrap();
    re.replace_all(s, "\\u00$1").into_owned()
}

/// The JS string literal (`"..."` or `'...'`) at the start of `s`: its value and the byte length
/// of the literal. Escapes are those of JSON, plus `\'` and `\xNN` (as `unescape_js`, but only
/// where the backslash starts an escape). None: `s` does not start with a quote, the literal has
/// no end, or an escape or character is not valid (DEF-NF-PINOT-GATE, lead decision 120).
pub(crate) fn js_string_literal(s: &str) -> Option<(String, usize)> {
    let quote = s.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    // The literal as a JSON string, then decoded by serde_json.
    let mut json = String::from('"');
    let mut chars = s.char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => match chars.next()?.1 {
                '\'' => json.push('\''),
                'x' => {
                    json.push_str("\\u00");
                    for _ in 0..2 {
                        json.push(chars.next().map(|(_, h)| h).filter(char::is_ascii_hexdigit)?);
                    }
                }
                e => {
                    json.push('\\');
                    json.push(e);
                }
            },
            c if c == quote => {
                json.push('"');
                return serde_json::from_str::<String>(&json).ok().map(|v| (v, i + 1));
            }
            '"' => json.push_str("\\\""),
            c => json.push(c),
        }
    }
    None
}

/// The `netflix.reactContext` object of a `/browse` page. None: the page has none (not logged in).
pub(crate) fn react_context(html: &str) -> Option<std::result::Result<Value, serde_json::Error>> {
    react_context_span(html).map(|r| serde_json::from_str(&unescape_js(&html[r])))
}

/// Byte range in `html` of the text that `react_context` parses: the first
/// `netflix.reactContext = ...;</script>` only (DEF-NF-PINOT-GATE diagnosis).
pub(crate) fn react_context_span(html: &str) -> Option<std::ops::Range<usize>> {
    let re = Regex::new(r"(?s)netflix\.reactContext\s*=\s*(.*?);\s*</script>").unwrap();
    re.captures(html).and_then(|m| m.get(1)).map(|g| g.range())
}

fn jget<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('/').try_fold(v, |v, k| v.get(k))
}

impl Site {
    pub fn fetch(c: &Cookies) -> Result<Site> {
        Ok(Self::fetch_from(&http_agent(HTTP_READ_TIMEOUT), BROWSE_URL, c)?)
    }

    /// GET `url` (the `/browse` page) and parse its reactContext.
    pub fn fetch_from(agent: &ureq::Agent, url: &str, c: &Cookies) -> std::result::Result<Site, SiteError> {
        Self::fetch_as(agent, url, c, UA)
    }

    /// `fetch_from` with another client's User-Agent.
    pub fn fetch_as(agent: &ureq::Agent, url: &str, c: &Cookies, user_agent: &str) -> std::result::Result<Site, SiteError> {
        let sent = c.header();
        let resp = agent.get(url).set("User-Agent", user_agent).set("Cookie", &sent).call();
        take_set_cookies("site", url, c, &sent, &resp);
        let resp = resp.map_err(|e| match e {
            ureq::Error::Status(..) => SiteError::Other(format!("site request: {e}")),
            e => SiteError::Network(net_err("site", e).to_string()),
        })?;
        let final_url = resp.get_url().to_string();
        let html = resp.into_string().map_err(|e| SiteError::Network(net_err("site", e).to_string()))?;
        Self::parse(&html, &final_url)
    }

    /// Parse the reactContext of a `/browse` page. `final_url` only names the page in errors.
    pub fn parse(html: &str, final_url: &str) -> std::result::Result<Site, SiteError> {
        let other = SiteError::Other;
        let Some(ctx) = react_context(html) else {
            return Err(SiteError::NotLoggedIn(format!(
                "reactContext not found (final URL {final_url}); cookies likely invalid or expired"
            )));
        };
        let ctx: Value = ctx.map_err(|e| other(format!("parse reactContext: {e}")))?;
        let models = ctx.get("models").ok_or_else(|| other("no models".into()))?;
        let s = |p: &str| jget(models, p).and_then(Value::as_str).map(str::to_string);
        if let Some(st) = s("userInfo/data/membershipStatus")
            && st != "CURRENT_MEMBER"
        {
            return Err(SiteError::NotLoggedIn(format!("membershipStatus = {st}")));
        }
        let core = s("playerModel/data/config/core/assets/core").unwrap_or_default();
        let client_version = Regex::new(r"-([0-9.]+)\.js")
            .unwrap()
            .captures(&core)
            .map(|c| c[1].to_string())
            .unwrap_or_else(|| "6.0049.787.911".into());
        let bi = "playerModel/data/config/core/initParams/browserInfo";
        let auth_v = jget(models, "userInfo/data/authURL");
        let api_v = jget(models, "services/data/memberapi");
        let auth_url = auth_v.and_then(Value::as_str).unwrap_or_default().to_string();
        let api_url = api_v.map(memberapi_url).unwrap_or_default();
        let catalog_diag = if auth_url.is_empty() || api_url.is_empty() {
            format!("authURL={} memberapi={}", json_shape(auth_v), json_shape(api_v))
        } else {
            String::new()
        };
        Ok(Site {
            esn: s("esnAccessor/data/esn").ok_or_else(|| other("no esn in reactContext".into()))?,
            build_identifier: s("serverDefs/data/BUILD_IDENTIFIER").unwrap_or_default(),
            locale: jget(models, "geo/data/preferredLocale/id").and_then(Value::as_str).unwrap_or("en-US").into(),
            ui_version: s("playerModel/data/config/ui/initParams/uiVersion").unwrap_or_default(),
            browser_version: s(&format!("{bi}/version")).unwrap_or_default(),
            os_name: s(&format!("{bi}/os/name")).unwrap_or_default(),
            os_version: s(&format!("{bi}/os/version")).unwrap_or_default(),
            client_version,
            auth_url,
            api_url,
            profile_guid: s("userInfo/data/userGuid").unwrap_or_default(),
            ads_plan: jget(models, "truths/data/isAdsPlan").and_then(Value::as_bool).unwrap_or(false),
            catalog_diag,
            pinot: Some(crate::catalog_pinot::from_page(html, &ctx, std::time::Instant::now())),
        })
    }
}

/// `memberapi` is a URL or path string, or an object `{protocol, hostname, path: [..]}`.
/// Returns an absolute URL without a trailing slash, or "" when unusable.
fn memberapi_url(v: &Value) -> String {
    if let Some(u) = v.as_str() {
        return absolute_url(u);
    }
    let host = v.get("hostname").and_then(Value::as_str).unwrap_or_default();
    let path = v.get("path").and_then(|p| p.get(0)).and_then(Value::as_str).unwrap_or_default();
    if host.is_empty() || path.is_empty() {
        return String::new();
    }
    let proto = v.get("protocol").and_then(Value::as_str).unwrap_or("https");
    format!("{proto}://{host}{path}").trim_end_matches('/').to_string()
}

/// JSON type of `v` with a length or the key names, never the value itself.
fn json_shape(v: Option<&Value>) -> String {
    match v {
        None => "missing".into(),
        Some(Value::Null) => "null".into(),
        Some(Value::Bool(_)) => "bool".into(),
        Some(Value::Number(_)) => "number".into(),
        Some(Value::String(s)) => format!("string({})", s.len()),
        Some(Value::Array(a)) => format!("array({})", a.len()),
        Some(Value::Object(o)) => format!("object[{}]", o.keys().cloned().collect::<Vec<_>>().join(",")),
    }
}

/// `memberapi` may be a path on www.netflix.com: make it absolute, without a trailing slash.
fn absolute_url(u: &str) -> String {
    let u = u.trim_end_matches('/');
    if u.starts_with('/') { format!("https://www.netflix.com{u}") } else { u.to_string() }
}

type Aes128CbcEnc = cbc::Encryptor<aes::Aes128>;
type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;

pub struct Msl {
    esn: String,
    enc_key: Vec<u8>,
    sign_key: Vec<u8>,
    mastertoken: Value,
    mt_seq: u64,
    cookies: Cookies,
    /// Shared with `catalog::Catalog`, which replaces it after re-reading `/browse`.
    site: Arc<RwLock<Site>>,
    agent: ureq::Agent,
    client: Client,
    /// `keep_license_error_body`.
    full_license_error: bool,
}

/// The characters of a reply body that an HTTP error keeps.
const ERROR_BODY_MAX: usize = 300;

fn concat_json(body: &str) -> Result<Vec<Value>> {
    serde_json::Deserializer::from_str(body)
        .into_iter::<Value>()
        .collect::<std::result::Result<Vec<_>, _>>()
        .context("parse MSL response")
}

/// `errordata` of an MSL reply. Both kinds keep only the `errormsg` of the reply.
#[derive(Debug, Clone, PartialEq)]
pub enum MslError {
    /// The user must log in again: `internalcode` 205000, or `errorcode` 7 without an
    /// `internalcode` (DEF-NF-205000). `errorcode` 7 with another one is `Other` (DEF-NF-205064).
    Reauth { internal: Option<u64>, msg: String },
    Other(String),
}

impl std::fmt::Display for MslError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MslError::Reauth { msg, .. } | MslError::Other(msg) => write!(f, "MSL error: {msg}"),
        }
    }
}

impl std::error::Error for MslError {}

/// MSL error code `USERDATA_REAUTH`.
const ERRORCODE_REAUTH: u64 = 7;
/// The `internalcode` of "User must login again."
const INTERNALCODE_REAUTH: u64 = 205000;

/// `e` is, or was caused by, [`MslError::Reauth`].
pub fn is_reauth(e: &anyhow::Error) -> bool {
    matches!(e.downcast_ref::<MslError>(), Some(MslError::Reauth { .. }))
}

/// The error of a reply with `errordata` (base64 of a JSON object), and its log line: the 2 codes.
fn msl_error(errordata: &str) -> (MslError, String) {
    let v: Value = B64.decode(errordata).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let (code, internal) = (v["errorcode"].as_u64(), v["internalcode"].as_u64());
    let msg = v["errormsg"].as_str().unwrap_or("no errormsg").to_string();
    let n = |c: Option<u64>| c.map_or("none".to_string(), |c| c.to_string());
    let line = format!("[msl] error errorcode={} internalcode={}", n(code), n(internal));
    let e = if internal == Some(INTERNALCODE_REAUTH) || (code == Some(ERRORCODE_REAUTH) && internal.is_none()) { MslError::Reauth { internal, msg } } else { MslError::Other(msg) };
    (e, line)
}

/// The error of a reply with these `errordata`, for the tests of other modules.
#[cfg(test)]
pub(crate) fn test_error(errordata: Value) -> anyhow::Error {
    msl_error(&B64.encode(errordata.to_string())).0.into()
}

/// The error of the first object of a reply when it has `errordata`; the codes go to the log.
fn check_errordata(first: &Value) -> std::result::Result<(), MslError> {
    let Some(d) = first.get("errordata").and_then(Value::as_str) else { return Ok(()) };
    let (e, line) = msl_error(d);
    eprintln!("{line}");
    Err(e)
}

/// The `[netflix] set-cookie` line of the `Set-Cookie` header values `headers` of a `req` request
/// (`site`, `shakti` or `msl`): the sorted cookie names, never a value or an attribute. None: no
/// cookie, or `seen` has this line (one line per kind of request and set of names).
fn set_cookie_line(seen: &Mutex<BTreeSet<String>>, req: &str, headers: &[&str]) -> Option<String> {
    let names: BTreeSet<&str> = headers.iter().filter_map(|h| h.split_once('=')).map(|(n, _)| n.trim()).filter(|n| !n.is_empty() && !n.contains([';', ',', ' '])).collect();
    if names.is_empty() {
        return None;
    }
    let line = format!("[netflix] set-cookie req={req} names={}", names.into_iter().collect::<Vec<_>>().join(","));
    seen.lock().unwrap_or_else(|e| e.into_inner()).insert(line.clone()).then_some(line)
}

/// Log which cookies the service replaces in the reply of a `req` request to `url`
/// (`set_cookie_line`), and use the new session cookies (`Cookies::rotate`). `sent` is the
/// `Cookie` header of the request.
pub(crate) fn take_set_cookies(req: &str, url: &str, cookies: &Cookies, sent: &str, resp: &std::result::Result<ureq::Response, ureq::Error>) {
    static SEEN: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
    let (Ok(resp) | Err(ureq::Error::Status(_, resp))) = resp else { return };
    let set = resp.all("set-cookie");
    if let Some(l) = set_cookie_line(&SEEN, req, &set) {
        eprintln!("{l}");
    }
    // A redirect to another page (`/browse` to `/login`): its cookies are of a visitor.
    if same_page(url, resp.get_url())
        && let Some(l) = cookies.rotate(sent, &set)
    {
        eprintln!("{l}");
    }
}

/// The last path segments are equal: `/browse` and `/tw/browse` are the same page.
fn same_page(a: &str, b: &str) -> bool {
    fn last(u: &str) -> Option<&str> {
        u.split(['?', '#']).next()?.trim_end_matches('/').rsplit('/').next()
    }
    last(a) == last(b)
}

fn msg_id() -> u64 {
    rand::thread_rng().gen_range(0..(1u64 << 52))
}

/// POST one MSL message. `what` (handshake, manifest, license, release) names the request in errors.
/// An HTTP 4xx/5xx error keeps `body_max` characters of the reply, not redacted.
fn http_post(agent: &ureq::Agent, what: &str, url: &str, body: &str, c: &Cookies, user_agent: &str, body_max: usize) -> Result<String> {
    // Test-only fault injection (`NFVIEW_INJECT_NET_ERR=..:msl`, REQ-PLAY-092): every MSL
    // request (handshake, manifest, license, release) fails like a network error, before sending.
    crate::netinject::check(crate::netinject::Scope::Msl).map_err(|e| anyhow!("{what} request failed: {e}"))?;
    let sent = c.header();
    let resp = agent
        .post(url)
        .set("User-Agent", user_agent)
        .set("Content-Type", "text/plain")
        .set("Accept", "*/*")
        .set("Cookie", &sent)
        .send_string(body);
    take_set_cookies("msl", url, c, &sent, &resp);
    match resp {
        Ok(r) => r.into_string().map_err(|e| net_err(what, e)),
        Err(ureq::Error::Status(code, r)) => bail!("{what} request: HTTP {code}: {}", r.into_string().unwrap_or_default().chars().take(body_max).collect::<String>()),
        Err(e) => Err(net_err(what, e)),
    }
}

impl Msl {
    /// Fresh handshake: new RSA keypair, NONE entity auth with a new ESN.
    pub fn handshake(cookies: Cookies, site: Arc<RwLock<Site>>) -> Result<Msl> {
        // Windows: only with the ESN prefix that was measured with these values (REQ-XPL-025).
        if cfg!(windows) && !has_esn_prefix(&read_site(&site).esn, WINDOWS_ESN_PREFIX) {
            bail!("the site's ESN prefix is not {WINDOWS_ESN_PREFIX}");
        }
        Self::handshake_as(cookies, site, Client::current())
    }

    /// `handshake` as `client`; every later request of this `Msl` says the same.
    pub fn handshake_as(cookies: Cookies, site: Arc<RwLock<Site>>, client: Client) -> Result<Msl> {
        let (site_esn, locale) = {
            let s = read_site(&site);
            (s.esn.clone(), s.locale.clone())
        };
        // ESN: keep the site prefix (first 2 dash parts), random 30-char tail.
        let parts: Vec<&str> = site_esn.split('-').collect();
        let prefix = if parts.len() >= 2 { format!("{}-{}-", parts[0], parts[1]) } else { site_esn.clone() };
        const AL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
        let mut rng = rand::thread_rng();
        let tail: String = (0..30).map(|_| AL[rng.gen_range(0..AL.len())] as char).collect();
        let esn = format!("{prefix}{tail}");

        let key = RsaPrivateKey::new(&mut rng, 2048)?;
        let spki = key.to_public_key().to_public_key_der()?;
        let mid = msg_id();
        let headerdata = json!({
            "messageid": mid,
            "renewable": true,
            "capabilities": {"languages": [locale], "compressionalgos": []},
            "keyrequestdata": [{
                "scheme": "ASYMMETRIC_WRAPPED",
                "keydata": {"publickey": B64.encode(spki.as_bytes()), "mechanism": "JWK_RSA", "keypairid": "rsaKeypairId"}
            }]
        });
        let header = json!({
            "entityauthdata": {"authdata": {"identity": esn}, "scheme": "NONE"},
            "headerdata": B64.encode(headerdata.to_string()),
            "signature": ""
        });
        let payload = json!({
            "payload": B64.encode(json!({"messageid": mid, "data": "", "sequencenumber": 1, "endofmsg": true}).to_string()),
            "signature": ""
        });
        let body = format!("{header}{payload}");
        let agent = http_agent(HTTP_READ_TIMEOUT);
        let resp = http_post(&agent, "handshake", EP_MANIFEST, &body, &cookies, &client.user_agent, ERROR_BODY_MAX)?;
        let objs = concat_json(&resp)?;
        let first = objs.first().ok_or_else(|| anyhow!("empty handshake response"))?;
        check_errordata(first).context("MSL handshake")?;
        let hd: Value = serde_json::from_slice(&B64.decode(first["headerdata"].as_str().ok_or_else(|| anyhow!("no headerdata"))?)?)?;
        let kr = &hd["keyresponsedata"];
        let unwrap = |field: &str| -> Result<Vec<u8>> {
            let ct = B64.decode(kr["keydata"][field].as_str().ok_or_else(|| anyhow!("no {field}"))?)?;
            let jwk: Value = serde_json::from_slice(&key.decrypt(Oaep::new::<sha1::Sha1>(), &ct)?)?;
            let k = jwk["k"].as_str().ok_or_else(|| anyhow!("jwk without k"))?.trim_end_matches('=');
            Ok(B64URL.decode(k)?)
        };
        let enc_key = unwrap("encryptionkey")?;
        let sign_key = unwrap("hmackey")?;
        let mastertoken = kr["mastertoken"].clone();
        let td: Value = serde_json::from_slice(&B64.decode(mastertoken["tokendata"].as_str().unwrap_or_default())?)?;
        let mt_seq = td["sequencenumber"].as_u64().unwrap_or(0);
        Ok(Msl { esn, enc_key, sign_key, mastertoken, mt_seq, cookies, site, agent, client, full_license_error: false })
    }

    /// Read lock on the shared site values. Do not hold it across a network request.
    fn site(&self) -> RwLockReadGuard<'_, Site> {
        read_site(&self.site)
    }

    fn envelope(&self, plain: &[u8]) -> String {
        let mut iv = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut iv);
        let ct = Aes128CbcEnc::new_from_slices(&self.enc_key, &iv).unwrap().encrypt_padded_vec_mut::<Pkcs7>(plain);
        json!({
            "ciphertext": B64.encode(ct),
            "keyid": format!("{}_{}", self.esn, self.mt_seq),
            "sha256": "AA==",
            "iv": B64.encode(iv)
        })
        .to_string()
    }

    fn sign(&self, s: &str) -> String {
        let mut m = Hmac::<sha2::Sha256>::new_from_slice(&self.sign_key).unwrap();
        m.update(s.as_bytes());
        B64.encode(m.finalize().into_bytes())
    }

    fn open(&self, env_b64: &str) -> Result<Value> {
        let env: Value = serde_json::from_slice(&B64.decode(env_b64)?)?;
        let iv = B64.decode(env["iv"].as_str().unwrap_or_default())?;
        let ct = B64.decode(env["ciphertext"].as_str().unwrap_or_default())?;
        let pt = Aes128CbcDec::new_from_slices(&self.enc_key, &iv)
            .map_err(|e| anyhow!("{e}"))?
            .decrypt_padded_vec_mut::<Pkcs7>(&ct)
            .map_err(|e| anyhow!("MSL decrypt: {e}"))?;
        Ok(serde_json::from_slice(&pt)?)
    }

    fn query(&self, req_name: &str) -> String {
        let enc = |s: &str| s.replace('/', "%2F");
        let site = self.site();
        format!(
            "?reqAttempt=1&reqName={}&clienttype=akira&uiversion={}&browsername={}&browserversion={}&osname={}&osversion={}",
            enc(req_name),
            site.build_identifier,
            self.client.browser_name,
            site.browser_version.to_lowercase(),
            site.os_name.to_lowercase(),
            site.os_version
        )
    }

    /// Send one MSL request; returns the decoded `result` value.
    /// `what` names the request in HTTP errors (manifest, license, release).
    fn request(&self, what: &str, endpoint: &str, req_name: &str, url: &str, params: Value, echo: &str) -> Result<Value> {
        let mid = msg_id();
        let locale = self.site().locale.clone();
        let data = json!({
            "version": 2,
            "url": url,
            "id": (SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() / 10) as u64,
            "languages": [locale],
            "params": params,
            "echo": echo
        });
        let hd = json!({
            "messageid": mid,
            "renewable": true,
            "capabilities": {"languages": [locale], "compressionalgos": []},
            "sender": self.esn,
            "userauthdata": {
                "scheme": "NETFLIXID",
                "authdata": {"netflixid": self.cookies.netflix_id(), "securenetflixid": self.cookies.secure_netflix_id()}
            }
        });
        let henv = self.envelope(hd.to_string().as_bytes());
        let header = json!({"headerdata": B64.encode(&henv), "signature": self.sign(&henv), "mastertoken": self.mastertoken});
        let penv = self.envelope(
            json!({"messageid": mid, "data": B64.encode(data.to_string()), "sequencenumber": 1, "endofmsg": true})
                .to_string()
                .as_bytes(),
        );
        let payload = json!({"payload": B64.encode(&penv), "signature": self.sign(&penv)});
        let body = format!("{header}{payload}");
        let body_max = if what == "license" && self.full_license_error { usize::MAX } else { ERROR_BODY_MAX };
        let resp = http_post(&self.agent, what, &format!("{endpoint}{}", self.query(req_name)), &body, &self.cookies, &self.client.user_agent, body_max)?;
        let objs = concat_json(&resp)?;
        let first = objs.first().ok_or_else(|| anyhow!("empty MSL response"))?;
        check_errordata(first)?;
        let mut out = Vec::new();
        for o in objs.iter().filter(|o| o.get("payload").is_some()) {
            let p = self.open(o["payload"].as_str().unwrap())?;
            let mut d = B64.decode(p["data"].as_str().unwrap_or_default())?;
            if p.get("compressionalgo").and_then(Value::as_str) == Some("GZIP") {
                let mut z = Vec::new();
                flate2::read::GzDecoder::new(&d[..]).read_to_end(&mut z)?;
                d = z;
            }
            out.extend_from_slice(&d);
        }
        let v: Value = serde_json::from_slice(&out).context("parse MSL payload")?;
        if let Some(e) = v.get("error") {
            bail!("Netflix error: {e}");
        }
        let result = v.get("result").cloned().ok_or_else(|| anyhow!("no result: {}", v.to_string().chars().take(300).collect::<String>()))?;
        if let Some(e) = result.get(0).and_then(|r| r.get("error")) {
            bail!("Netflix error: {e}");
        }
        Ok(result)
    }

    /// The `params` of the manifest request without its license parts (`challenge`,
    /// `challenges`, `licenseType`): shared with the trailer manifest (`trailer::manifest_body`).
    fn base_params(&self, viewable_id: u64) -> Value {
        let profiles = &self.client.profiles;
        let s = self.site();
        json!({
            "type": "standard",
            "manifestVersion": "v2",
            "viewableId": viewable_id,
            "profiles": profiles,
            "flavor": "PRE_FETCH",
            "drmType": self.client.drm_type,
            "drmVersion": self.client.drm_version,
            "usePsshBox": true,
            "isBranching": false,
            "useHttpsStreams": true,
            "supportsUnequalizedDownloadables": true,
            "imageSubtitleHeight": 1080,
            "uiVersion": s.ui_version,
            "uiPlatform": "SHAKTI",
            "clientVersion": s.client_version,
            "platform": s.browser_version,
            "osVersion": s.os_version,
            "osName": s.os_name,
            "supportsPreReleasePin": true,
            "supportsWatermark": true,
            "showAllSubDubTracks": false,
            "videoOutputInfo": [{"type": "DigitalVideoOutputDescriptor", "outputType": "unknown", "supportedHdcpVersions": [], "isHdcpEngaged": false}],
            "titleSpecificData": {viewable_id.to_string(): {"unletterboxed": true}},
            "preferAssistiveAudio": false,
            "isUIAutoPlay": false,
            "isNonMember": false,
            "desiredVmaf": "plus_lts",
            "desiredSegmentVmaf": "plus_lts",
            "requestSegmentVmaf": false,
            "supportsPartialHydration": false,
            "contentPlaygraph": ["start"],
            "supportsAdBreakHydration": true,
            "liveMetadataFormat": "INDEXED_SEGMENT_TEMPLATE",
            "useBetterTextUrls": true,
            "profileGroups": [{"name": "default", "profiles": profiles}]
        })
    }

    pub fn manifest(&self, viewable_id: u64, challenge: &[u8], session_id: &str, xid: &str) -> Result<Value> {
        let ch = B64.encode(challenge);
        let mut params = self.base_params(viewable_id);
        params["challenge"] = json!(ch);
        params["challenges"] = json!({"default": [{"drmSessionId": session_id, "clientTime": now(), "challengeBase64": ch, "xid": xid}]});
        params["licenseType"] = json!("standard");
        self.request("manifest", EP_MANIFEST, "prefetch/licensedManifest", "licensedManifest", params, "")
    }

    /// The manifest request without a challenge (REQ-XPL-033): the PlayReady init data is only
    /// known from the streams of the manifest, and the probe asks for 1 license afterwards.
    pub fn manifest_unchallenged(&self, viewable_id: u64) -> Result<Value> {
        let mut params = self.base_params(viewable_id);
        params["licenseType"] = json!("standard");
        self.request("manifest", EP_MANIFEST, "prefetch/licensedManifest", "licensedManifest", params, "")
    }

    /// The trailer manifest (UX-TRAILER-BTN, lead decision 127): the web client's plain JSON
    /// `POST /playapi/cadmium/manifest/1` (no MSL, no `licensed`). Body and query string:
    /// `trailer::manifest_body`, `trailer::query`. Returns the `result` of the reply. The
    /// challenge is not logged; an error names the status and the reply's top keys only.
    pub fn trailer_manifest(&self, trailer_id: u64, main_id: u64, challenge: &[u8]) -> Result<Value> {
        let (locale, q) = {
            let s = self.site();
            (s.locale.clone(), crate::trailer::query(main_id, &s.build_identifier, &s.browser_version, &s.os_name, &s.os_version))
        };
        let id = (SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() / 10) as u64;
        let body = crate::trailer::manifest_body(&self.base_params(trailer_id), trailer_id, &locale, id, &B64.encode(challenge));
        let agent = http_agent(HTTP_READ_TIMEOUT);
        let resp = match http_post(&agent, "trailer manifest", &format!("{EP_TRAILER_MANIFEST}{q}"), &body.to_string(), &self.cookies, &self.client.user_agent, ERROR_BODY_MAX) {
            Ok(r) => r,
            // The status only: the reply body is not logged.
            Err(e) => bail!("{}", e.to_string().split(':').take(2).collect::<Vec<_>>().join(":")),
        };
        crate::trailer::read_reply(&resp)
    }

    /// Returns (license bytes, releaseLicense href).
    pub fn license(&self, href: &str, challenge: &[u8], session_id: &str, xid: &str) -> Result<(Vec<u8>, Option<String>)> {
        let s = self.site();
        let params = json!([{
            "drmSessionId": session_id,
            "clientTime": now(),
            "challengeBase64": B64.encode(challenge),
            "xid": xid,
            "clientVersion": s.client_version,
            "platform": s.browser_version,
            "osVersion": s.os_version,
            "osName": s.os_name
        }]);
        drop(s);
        let r = self.request("license", EP_LICENSE, "license", href, params, "drmSessionId")?;
        let lic = r[0]["licenseResponseBase64"].as_str().ok_or_else(|| anyhow!("no licenseResponseBase64"))?;
        let rel = r[0]["links"]["releaseLicense"]["href"].as_str().map(str::to_string);
        Ok((B64.decode(lic)?, rel))
    }

    /// Send one playback event (B4): `kind` is start, keepAlive, engage or stop; `href` is the
    /// manifest `links.events.href`; `params` come from `events::Reporter` (they carry the xid).
    /// Same envelope, signature and query string as the manifest request.
    pub fn event(&self, kind: &str, href: &str, params: Value) -> Result<()> {
        self.event_to(EP_EVENTS, kind, href, params)
    }

    fn event_to(&self, endpoint: &str, kind: &str, href: &str, params: Value) -> Result<()> {
        self.request("event", endpoint, &format!("events/{kind}"), href, params, "").map(|_| ())
    }

    /// Every later request of this `Msl` ends within `total` (connect to the last byte).
    pub fn limit_requests(&mut self, total: Duration) {
        self.agent = ureq::AgentBuilder::new().timeout(total).build();
    }

    /// For the Windows probe, which gets 1 license request: an HTTP error of `license` keeps
    /// the whole reply body. It is not cut here, so that the caller redacts before it cuts
    /// (`nfprobe` then keeps 2000 characters). Other requests are not changed.
    pub fn keep_license_error_body(&mut self) {
        self.full_license_error = true;
    }

    /// Release the license so the account's concurrent-stream slot is freed.
    pub fn release(&self, href: &str, session_id: &str, xid: &str) -> Result<()> {
        let params = json!([{"url": href, "params": {"drmSessionId": session_id, "xid": xid}, "echo": "drmSessionId"}]);
        self.request("release", EP_LICENSE, "release/license", "/bundle", params, "").map(|_| ())
    }
}

/// The first 2 parts of `esn` (with their `-`) are `prefix`.
pub fn has_esn_prefix(esn: &str, prefix: &str) -> bool {
    esn.split('-').take(2).flat_map(|p| [p, "-"]).collect::<String>() == prefix
}

/// Wrap a fetched `Site` for sharing between `Msl` and `catalog::Catalog`.
pub fn shared(site: Site) -> Arc<RwLock<Site>> {
    Arc::new(RwLock::new(site))
}

/// Read lock that survives a panic in another holder (the values stay usable).
pub fn read_site(site: &RwLock<Site>) -> RwLockReadGuard<'_, Site> {
    site.read().unwrap_or_else(|e| e.into_inner())
}

pub fn new_xid() -> String {
    let ns = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos().to_string();
    ns[..18.min(ns.len())].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// REQ-XPL-034 (7): the values of #463, nothing more.
    #[test]
    fn windows_client_values() {
        let c = Client::windows_edge();
        assert_eq!((c.drm_type.as_str(), c.drm_version, c.browser_name.as_str()), ("playready", 30, "edgeoss"));
        assert_eq!(c.profiles, ["heaac-2-dash", "heaac-2hq-dash", "playready-h264hpl30-dash", "playready-h264hpl31-dash", "webvtt-lssdh-ios8"]);
        assert!(c.user_agent.contains("(Windows NT 10.0; Win64; x64)") && c.user_agent.ends_with("Edg/159.0.0.0"));
        assert!(!c.user_agent.contains("Linux"));
        assert_eq!(Client::current(), if cfg!(windows) { c } else { Client::linux() });
        assert_eq!(UA, Client::current().user_agent);
        assert!(has_esn_prefix("NFCDIE-03-ABC", WINDOWS_ESN_PREFIX));
        assert!(!has_esn_prefix("NFCDCH-02-ABC", WINDOWS_ESN_PREFIX));
        assert!(!has_esn_prefix("NFCDIE-031-ABC", WINDOWS_ESN_PREFIX));
    }

    #[test]
    fn cookies_clones_share_the_session() {
        let a = Cookies::new("n1".into(), "s1".into(), Some("v".into()));
        let b = a.clone();
        a.set_session(Some("n2".into()), None);
        assert_eq!(b.header(), "NetflixId=n2; SecureNetflixId=s1; nfvdid=v");
        b.set_session(None, Some("s2".into()));
        assert_eq!((a.netflix_id(), a.secure_netflix_id()), ("n2".into(), "s2".into()));
    }

    #[test]
    fn set_cookie_values() {
        let h = ["NetflixId=a%3D1; Path=/; Secure", "x=y", "SecureNetflixId=b; HttpOnly", "NetflixId=c; Path=/", "SecureNetflixId=; Max-Age=0", "junk"];
        assert_eq!(session_set_cookies(&h), (Some("c".into()), Some("b".into())));
        assert_eq!(session_set_cookies(&["nfvdid=1", "NetflixIdX=2"]), (None, None));
        assert_eq!(session_set_cookies::<&str>(&[]), (None, None));
        // Removals are not new values.
        for gone in ["Max-Age=0", "max-age=-1", "Expires=Thu, 01 Jan 1970 00:00:00 GMT", "Path=/; expires=Thu, 01-Jan-1970 00:00:10 GMT"] {
            assert_eq!(session_set_cookies(&[format!("NetflixId=x; {gone}")]), (None, None), "{gone}");
        }
        for kept in ["Max-Age=60", "Expires=Fri, 01 Jan 9999 00:00:00 GMT", "Expires=soon", "Secure"] {
            assert_eq!(session_set_cookies(&[format!("NetflixId=x; {kept}")]), (Some("x".into()), None), "{kept}");
        }
    }

    #[test]
    fn cookie_date_values() {
        assert_eq!(cookie_date("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
        assert_eq!(cookie_date("Sun, 06 Nov 1994 08:49:37 GMT"), Some(784_111_777));
        assert_eq!(cookie_date("Sun, 06-Nov-94 08:49:37 GMT"), Some(784_111_777));
        assert_eq!(cookie_date("Thu, 29 Feb 2024 12:00:00 GMT"), Some(1_709_208_000));
        for bad in ["", "soon", "Thu, 01 Foo 1970 00:00:00 GMT", "Thu, 01 Jan 1970 00:00 GMT", "Thu, 99 Jan 1970 00:00:00 GMT"] {
            assert_eq!(cookie_date(bad), None, "{bad}");
        }
    }

    const OLD_FILE: &str = r#"{"NetflixId":"FAKE-OLD-1","SecureNetflixId":"FAKE-OLD-2","nfvdid":"FAKE-KEEP","extra":[1,2]}"#;

    /// A temporary login data file with fake cookies, and the cookies loaded from it.
    fn rotate_setup(name: &str) -> (PathBuf, PathBuf, Cookies) {
        let dir = std::env::temp_dir().join(format!("omniplay-rotate-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("cookies.json");
        std::fs::write(&file, OLD_FILE).unwrap();
        let c = Cookies::load_from(file.clone()).unwrap();
        (dir, file, c)
    }

    fn file_json(file: &Path) -> Value {
        serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
    }

    /// A local server that gives these replies (after `HTTP/1.1 `), one per connection.
    fn replies(list: Vec<String>) -> (String, std::thread::JoinHandle<()>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let h = std::thread::spawn(move || {
            for r in list {
                let (mut s, _) = l.accept().unwrap();
                // Read the whole request: the headers, then `Content-Length` bytes.
                let mut req = Vec::new();
                let mut buf = [0; 4096];
                loop {
                    let n = s.read(&mut buf).unwrap();
                    req.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&req).to_ascii_lowercase();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                    let len = head.lines().find_map(|l| l.strip_prefix("content-length:")).map_or(0, |v| v.trim().parse().unwrap());
                    if n == 0 || body.len() >= len {
                        break;
                    }
                }
                std::io::Write::write_all(&mut s, format!("HTTP/1.1 {r}").as_bytes()).unwrap();
            }
        });
        (base, h)
    }

    const NEW_COOKIES: &str = "Set-Cookie: NetflixId=FAKE-NEW-1; Domain=.netflix.com; Path=/; Max-Age=3600; HttpOnly\r\nSet-Cookie: SecureNetflixId=FAKE-NEW-2; Path=/; Secure\r\nSet-Cookie: gsid=FAKE-OTHER; Path=/\r\nSet-Cookie: nfvdid=FAKE-OTHER; Path=/\r\n";
    const END: &str = "Content-Length: 2\r\nConnection: close\r\n\r\nok";

    #[test]
    fn msl_reply_rotates_memory_and_file() {
        let (dir, file, c) = rotate_setup("msl");
        let clone = c.clone();
        let (base, server) = replies(vec![format!("200 OK\r\n{NEW_COOKIES}{END}")]);
        assert_eq!(http_post(&http_agent(Duration::from_secs(5)), "license", &format!("{base}/license"), "{}", &c, UA, 100).unwrap(), "ok");
        server.join().unwrap();
        assert_eq!(clone.header(), "NetflixId=FAKE-NEW-1; SecureNetflixId=FAKE-NEW-2; nfvdid=FAKE-KEEP");
        assert_eq!(file_json(&file), json!({"NetflixId":"FAKE-NEW-1","SecureNetflixId":"FAKE-NEW-2","nfvdid":"FAKE-KEEP","extra":[1,2]}));
        let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        assert_eq!(names, ["cookies.json", "cookies.json.lock"], "no temporary file");
        #[cfg(unix)]
        for n in names {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(dir.join(&n)).unwrap().permissions().mode() & 0o777, 0o600, "{n}");
        }
        // A write of this program is no new login.
        assert!(!crate::disney_auth::external_change(&file, None).1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn browse_page_rotates_but_a_redirect_to_login_does_not() {
        let (dir, file, c) = rotate_setup("site");
        let (base, server) = replies(vec![
            "302 Found\r\nLocation: /login\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
            format!("200 OK\r\n{NEW_COOKIES}{END}"),
            format!("200 OK\r\n{NEW_COOKIES}{END}"),
        ]);
        let agent = http_agent(Duration::from_secs(5));
        let url = format!("{base}/browse");
        assert!(matches!(Site::fetch_from(&agent, &url, &c), Err(SiteError::NotLoggedIn(_))));
        assert_eq!(c.netflix_id(), "FAKE-OLD-1");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), OLD_FILE);
        assert!(Site::fetch_from(&agent, &url, &c).is_err());
        server.join().unwrap();
        assert_eq!(c.netflix_id(), "FAKE-NEW-1");
        assert_eq!(file_json(&file)["SecureNetflixId"], "FAKE-NEW-2");
        assert!(same_page("https://h/browse", "https://h/tw/browse?x=/login"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn removal_same_value_and_other_names_do_not_write() {
        let (dir, file, c) = rotate_setup("same");
        let before = std::fs::metadata(&file).unwrap().modified().unwrap();
        let sent = c.header();
        for set in [
            vec!["NetflixId=x; Max-Age=0", "SecureNetflixId=y; Expires=Thu, 01 Jan 1970 00:00:00 GMT"],
            vec!["NetflixId=FAKE-OLD-1; Path=/", "SecureNetflixId=FAKE-OLD-2"],
            vec!["gsid=x", "nfvdid=y", "profilesNewSession=0"],
        ] {
            assert_eq!(c.rotate(&sent, &set), None, "{set:?}");
        }
        assert_eq!(c.header(), sent);
        assert_eq!(std::fs::metadata(&file).unwrap().modified().unwrap(), before);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), OLD_FILE);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_writers_leave_a_whole_file() {
        let (dir, file, _) = rotate_setup("race");
        let saved = std::sync::atomic::AtomicUsize::new(0);
        // Separate loads, as 2 programs: they share only the file and its lock. Both load before
        // a thread starts, so both know the values of the file.
        let writers = ["A", "B"].map(|w| (w, Cookies::load_from(file.clone()).unwrap()));
        std::thread::scope(|s| {
            for (w, c) in writers {
                let saved = &saved;
                s.spawn(move || {
                    for i in 0..50 {
                        let (a, b) = (format!("NetflixId=FAKE-{w}-{i}"), format!("SecureNetflixId=FAKE-{w}-{i}"));
                        let line = c.rotate(&c.header(), &[&a, &b]).unwrap();
                        saved.fetch_add(usize::from(line.ends_with("saved=1")), std::sync::atomic::Ordering::SeqCst);
                    }
                });
            }
        });
        // The first writer keeps the file; the other one sees values it does not know.
        assert_eq!(saved.into_inner(), 50);
        let v = file_json(&file);
        assert_eq!(v["NetflixId"], v["SecureNetflixId"], "both of the same writer");
        assert!(["FAKE-A-49", "FAKE-B-49"].contains(&v["NetflixId"].as_str().unwrap()));
        assert_eq!((&v["nfvdid"], &v["extra"]), (&json!("FAKE-KEEP"), &json!([1, 2])));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Another program wrote the file (a new login): a rotation stays in memory only, until the
    /// values of the file are loaded.
    #[test]
    fn a_file_with_other_values_is_not_overwritten() {
        const LOGIN: &str = r#"{"NetflixId":"FAKE-LOGIN-1","SecureNetflixId":"FAKE-LOGIN-2"}"#;
        let (dir, file, c) = rotate_setup("other");
        std::fs::write(&file, LOGIN).unwrap();
        let before = std::fs::metadata(&file).unwrap().modified().unwrap();
        for id in ["FAKE-NEW-1", "FAKE-NEW-2"] {
            let line = c.rotate(&c.header(), &[&format!("NetflixId={id}")]);
            assert_eq!(line.as_deref(), Some("[netflix] cookie rotated names=NetflixId saved=0"));
            assert_eq!(c.netflix_id(), id);
        }
        assert_eq!(c.replace_session(Some(&file), Some("FAKE-P2".into()), None), Err("changed"));
        assert_eq!(std::fs::metadata(&file).unwrap().modified().unwrap(), before);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), LOGIN);
        // The values of the file are taken (background update): saved again.
        c.set_session(Some("FAKE-LOGIN-1".into()), Some("FAKE-LOGIN-2".into()));
        assert!(c.rotate(&c.header(), &["NetflixId=FAKE-NEW-3"]).unwrap().ends_with("saved=1"));
        assert_eq!(file_json(&file), json!({"NetflixId":"FAKE-NEW-3","SecureNetflixId":"FAKE-LOGIN-2"}));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rotate_log_has_names_only() {
        let (dir, file, c) = rotate_setup("log");
        let a = c.rotate(&c.header(), &["SecureNetflixId=FAKE-NEW-2; Path=/; Secure"]).unwrap();
        assert_eq!(a, "[netflix] cookie rotated names=SecureNetflixId saved=1");
        // Logged out: the new value stays in memory and no file is made.
        std::fs::remove_file(&file).unwrap();
        let b = c.rotate(&c.header(), &["NetflixId=FAKE-NEW-1; Path=/"]).unwrap();
        assert_eq!(b, "[netflix] cookie rotated names=NetflixId saved=0");
        assert_eq!(c.netflix_id(), "FAKE-NEW-1");
        assert!(!file.exists());
        assert!(!a.contains("FAKE") && !b.contains("FAKE"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A logout has the lock: a rotation waits for it, then finds no file and does not make it again.
    #[test]
    fn a_rotation_after_a_logout_does_not_make_the_file_again() {
        const LINE: &str = "[netflix] cookie rotated names=NetflixId saved=0";
        let (dir, file, c) = rotate_setup("logout");
        let lock = lock_login_file(&file).unwrap();
        std::thread::scope(|s| {
            let t = s.spawn(|| c.rotate(&c.header(), &["NetflixId=FAKE-NEW-1"]));
            std::thread::sleep(Duration::from_millis(200));
            assert!(!t.is_finished(), "the rotation waits for the lock");
            std::fs::remove_file(&file).unwrap();
            drop(lock);
            assert_eq!(t.join().unwrap().as_deref(), Some(LINE));
        });
        assert!(!file.exists());
        // The file is gone before the rotation starts.
        assert_eq!(c.rotate(&c.header(), &["NetflixId=FAKE-NEW-2"]).as_deref(), Some(LINE));
        let names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["cookies.json.lock"], "no login data file and no temporary file");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A reply to a request from before a profile switch does not bring the old profile back; a
    /// reply to a request from before a rotation counts.
    #[test]
    fn late_reply_after_a_switch_is_dropped() {
        let (dir, file, c) = rotate_setup("switch");
        let before = c.header();
        assert!(c.rotate(&before, &["NetflixId=FAKE-R1"]).is_some());
        assert!(c.rotate(&before, &["NetflixId=FAKE-R2"]).is_some());
        assert_eq!(c.replace_session(Some(&file), Some("FAKE-P2".into()), None), Ok(true));
        assert_eq!(c.rotate(&before, &["NetflixId=FAKE-R3"]), None);
        assert_eq!(c.netflix_id(), "FAKE-P2");
        assert_eq!(file_json(&file)["NetflixId"], "FAKE-P2");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_session_cookies_keeps_fields_and_reports_kinds() {
        let dir = std::env::temp_dir().join(format!("omniplay-msl-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("cookies.json");
        let (old, new) = (("o1", "o2"), ("o1", "n2"));
        assert_eq!(save_session_cookies(&f, old, new), Err("read"));
        std::fs::write(&f, "not json").unwrap();
        assert_eq!(save_session_cookies(&f, old, new), Err("parse"));
        std::fs::write(&f, "[1]").unwrap();
        assert_eq!(save_session_cookies(&f, old, new), Err("parse"));
        std::fs::write(&f, r#"{"NetflixId":"o1","SecureNetflixId":"o2","nfvdid":"k"}"#).unwrap();
        assert_eq!(save_session_cookies(&f, ("o1", "x"), new), Err("changed"));
        assert_eq!(save_session_cookies(&f, old, new), Ok(true));
        assert_eq!(save_session_cookies(&f, old, new), Ok(false));
        let v: Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
        assert_eq!(v, json!({"NetflixId":"o1","SecureNetflixId":"n2","nfvdid":"k"}));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "the file and its lock");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A local server that accepts the connection and never answers.
    #[test]
    fn http_post_read_timeout_names_request() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let hold = std::thread::spawn(move || {
            let (s, _) = l.accept().unwrap();
            std::thread::sleep(Duration::from_secs(4));
            drop(s);
        });
        let c = Cookies::new("x".into(), "y".into(), None);
        let t0 = std::time::Instant::now();
        let r = http_post(&http_agent(Duration::from_secs(1)), "manifest", &format!("http://{addr}/msl"), "{}", &c, UA, ERROR_BODY_MAX);
        let dt = t0.elapsed();
        let e = format!("{:#}", r.unwrap_err());
        eprintln!("elapsed {dt:?}: {e}");
        assert!(dt >= Duration::from_millis(500) && dt <= Duration::from_millis(1500), "elapsed {dt:?}");
        assert!(e.contains("manifest request timed out"), "{e}");
        hold.join().unwrap();
    }

    fn fake_browse(models: Value) -> String {
        // reactContext is a JS literal: also check the \xNN unescape.
        let ctx = json!({ "models": models }).to_string().replace("example.invalid", "example\\x2Einvalid");
        format!("<html><script>netflix.reactContext = {ctx};</script></html>")
    }

    #[test]
    fn site_parse_catalog_fields() {
        let html = fake_browse(json!({
            "userInfo": {"data": {"membershipStatus": "CURRENT_MEMBER", "authURL": "AUTH-1", "userGuid": "GUID-1"}},
            "services": {"data": {"memberapi": "https://example.invalid/nq/website/memberapi/v1/"}},
            "esnAccessor": {"data": {"esn": "NFCDCH-02-ABC"}},
            "serverDefs": {"data": {"BUILD_IDENTIFIER": "vabc"}},
            "truths": {"data": {"isAdsPlan": true}},
        }));
        let s = Site::parse(&html, "https://example.invalid/browse").unwrap();
        assert_eq!(s.auth_url, "AUTH-1");
        assert_eq!(s.api_url, "https://example.invalid/nq/website/memberapi/v1");
        assert_eq!(s.catalog_diag, "");
        assert_eq!(s.profile_guid, "GUID-1");
        assert!(s.ads_plan);
        assert_eq!((s.esn.as_str(), s.build_identifier.as_str()), ("NFCDCH-02-ABC", "vabc"));
        // Relative memberapi, missing optional fields.
        let html = fake_browse(json!({
            "services": {"data": {"memberapi": "/nq/website/memberapi/v2"}},
            "esnAccessor": {"data": {"esn": "E"}},
        }));
        let s = Site::parse(&html, "u").unwrap();
        assert_eq!(s.api_url, "https://www.netflix.com/nq/website/memberapi/v2");
        assert_eq!((s.auth_url.as_str(), s.profile_guid.as_str(), s.ads_plan), ("", "", false));
        // Not logged in.
        assert!(matches!(Site::parse("<html>login</html>", "u"), Err(SiteError::NotLoggedIn(_))));
        let html = fake_browse(json!({"userInfo": {"data": {"membershipStatus": "ANONYMOUS"}}}));
        assert!(matches!(Site::parse(&html, "u"), Err(SiteError::NotLoggedIn(_))));
    }

    #[test]
    fn site_parse_memberapi_object() {
        let html = fake_browse(json!({
            "userInfo": {"data": {"authURL": "AUTH-1"}},
            "services": {"data": {"memberapi": {
                "protocol": "https", "hostname": "example.invalid", "path": ["/nq/website/memberapi/release"]}}},
            "esnAccessor": {"data": {"esn": "E"}},
        }));
        let s = Site::parse(&html, "u").unwrap();
        assert_eq!(s.api_url, "https://example.invalid/nq/website/memberapi/release");
        assert_eq!(s.catalog_diag, "");
    }

    #[test]
    fn site_parse_memberapi_object_without_hostname() {
        let html = fake_browse(json!({
            "userInfo": {"data": {"authURL": "AUTH-1"}},
            "services": {"data": {"memberapi": {"protocol": "https", "path": ["/nq/website/memberapi/release"]}}},
            "esnAccessor": {"data": {"esn": "E"}},
        }));
        let s = Site::parse(&html, "u").unwrap();
        assert_eq!(s.api_url, "");
        assert!(s.catalog_diag.contains("memberapi=object[path,protocol]"), "{}", s.catalog_diag);
        assert!(s.catalog_diag.contains("authURL=string(6)"), "{}", s.catalog_diag);
    }

    #[test]
    fn site_parse_diag_without_values() {
        let html = fake_browse(json!({
            "services": {"data": {"memberapi": "https://example.invalid/nq/website/memberapi/v1"}},
            "esnAccessor": {"data": {"esn": "E"}},
        }));
        let s = Site::parse(&html, "u").unwrap();
        assert_eq!(s.catalog_diag, "authURL=missing memberapi=string(47)");
        // Values never appear, only shapes.
        let html = fake_browse(json!({
            "userInfo": {"data": {"authURL": "AUTH-1"}},
            "services": {"data": {"memberapi": ""}},
            "esnAccessor": {"data": {"esn": "E"}},
        }));
        let s = Site::parse(&html, "u").unwrap();
        assert_eq!(s.catalog_diag, "authURL=string(6) memberapi=string(0)");
        assert!(!s.catalog_diag.contains("AUTH-1"));
    }

    #[test]
    fn msl_reads_replaced_site() {
        let html = fake_browse(json!({"esnAccessor": {"data": {"esn": "E"}}, "serverDefs": {"data": {"BUILD_IDENTIFIER": "v1"}}}));
        let shared = shared(Site::parse(&html, "u").unwrap());
        let m = Msl {
            esn: "E".into(),
            enc_key: vec![0; 16],
            sign_key: vec![0; 32],
            mastertoken: Value::Null,
            mt_seq: 0,
            cookies: Cookies::new("x".into(), "y".into(), None),
            site: shared.clone(),
            agent: http_agent(HTTP_READ_TIMEOUT),
            client: Client::linux(),
            full_license_error: false,
        };
        assert!(m.query("manifest").contains("&uiversion=v1&"), "{}", m.query("manifest"));
        // What catalog::Catalog does after a 404: replace the shared Site under the write lock.
        let html = fake_browse(json!({"esnAccessor": {"data": {"esn": "E"}}, "serverDefs": {"data": {"BUILD_IDENTIFIER": "v2"}}}));
        *shared.write().unwrap() = Site::parse(&html, "u").unwrap();
        assert!(m.query("manifest").contains("&uiversion=v2&"), "{}", m.query("manifest"));
    }

    fn fake_msl(site: Arc<RwLock<Site>>) -> Msl {
        Msl {
            esn: "E".into(),
            enc_key: vec![0; 16],
            sign_key: vec![0; 32],
            mastertoken: Value::Null,
            mt_seq: 0,
            cookies: Cookies::new("x".into(), "y".into(), None),
            site,
            agent: http_agent(Duration::from_secs(5)),
            client: Client::linux(),
            full_license_error: false,
        }
    }

    /// The error of 1 request that a local server answers with HTTP 400 and `reply`. Asserts
    /// that no second request follows.
    fn http_400(m: &Msl, what: &str, reply: &str) -> String {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let ep = format!("http://{}/msl", l.local_addr().unwrap());
        let reply = format!("HTTP/1.1 400 Bad Request\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len());
        let srv = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            // Read the whole request before the answer: an early close resets the connection.
            let mut got = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = s.read(&mut buf).unwrap();
                got.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&got);
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let len: usize = head.to_ascii_lowercase().split("content-length:").nth(1).unwrap().lines().next().unwrap().trim().parse().unwrap();
                    if body.len() >= len || n == 0 {
                        break;
                    }
                }
                assert!(n > 0, "request cut short");
            }
            s.write_all(reply.as_bytes()).unwrap();
            l
        });
        let e = m.request(what, &ep, "license", "/x", json!([]), "").unwrap_err();
        let l = srv.join().unwrap();
        l.set_nonblocking(true).unwrap();
        assert!(l.accept().is_err(), "{what} was sent twice");
        format!("{e:#}")
    }

    /// DEF-NF-205000: `errordata` with only `errorcode` 7, or `internalcode` 205000, is `Reauth`,
    /// also under a context; the message and the log line have nothing else of the reply.
    #[test]
    fn errordata_is_classified() {
        let html = fake_browse(json!({"esnAccessor": {"data": {"esn": "E"}}}));
        let m = fake_msl(shared(Site::parse(&html, "u").unwrap()));
        let ask = |data: Value| {
            let body = json!({"errordata": B64.encode(data.to_string())}).to_string();
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let ep = format!("http://{}/msl", l.local_addr().unwrap());
            let srv = std::thread::spawn(move || answer_one(l, &body));
            let e = m.request("manifest", &ep, "manifest", "/x", json!([]), "").unwrap_err().context("manifest request");
            srv.join().unwrap();
            e
        };
        let e = ask(json!({"internalcode": 205000, "errorcode": 7, "errormsg": "User must login again.", "messageid": 4242}));
        assert_eq!(e.downcast_ref::<MslError>(), Some(&MslError::Reauth { internal: Some(205000), msg: "User must login again.".into() }));
        assert!(is_reauth(&e));
        assert_eq!(format!("{e:#}"), "manifest request: MSL error: User must login again.");
        assert!(is_reauth(&ask(json!({"errorcode": 7}))) && is_reauth(&ask(json!({"internalcode": 205000}))));
        let e = ask(json!({"errorcode": 5, "internalcode": 1, "errormsg": "x"}));
        assert_eq!(e.downcast_ref::<MslError>(), Some(&MslError::Other("x".into())));
        assert!(!is_reauth(&e));
        let line = |v: Value| msl_error(&B64.encode(v.to_string())).1;
        assert_eq!(line(json!({"errorcode": 7, "internalcode": 205000, "errormsg": "m"})), "[msl] error errorcode=7 internalcode=205000");
        assert_eq!(line(json!({})), "[msl] error errorcode=none internalcode=none");
        assert_eq!(msl_error("%%").0, MslError::Other("no errormsg".into()));
    }

    /// DEF-NF-205064: `errorcode` 7 with an `internalcode` other than 205000 is not a re-login.
    #[test]
    fn errorcode_7_with_another_internalcode_is_not_reauth() {
        let data = json!({"errorcode": 7, "internalcode": 205064, "errormsg": "x"});
        let e = test_error(data.clone());
        assert_eq!(e.downcast_ref::<MslError>(), Some(&MslError::Other("x".into())));
        assert!(!is_reauth(&e));
        assert_eq!(msl_error(&B64.encode(data.to_string())).1, "[msl] error errorcode=7 internalcode=205064");
        // 205000 is a re-login with any `errorcode`.
        assert!(is_reauth(&test_error(json!({"errorcode": 5, "internalcode": 205000}))));
    }

    /// DEF-NF-205000: names only, sorted; one line per kind of request and set of names.
    #[test]
    fn set_cookie_log_has_names_only() {
        let seen = Mutex::default();
        let r: ureq::Response = "HTTP/1.1 200 OK\r\nSet-Cookie: SecureNetflixId=fakeval1; Path=/; Secure\r\nSet-Cookie: NetflixId=fakeval2=x; HttpOnly\r\n\r\n".parse().unwrap();
        let h = r.all("set-cookie");
        assert_eq!(set_cookie_line(&seen, "msl", &h).as_deref(), Some("[netflix] set-cookie req=msl names=NetflixId,SecureNetflixId"));
        assert_eq!(set_cookie_line(&seen, "msl", &h), None);
        assert_eq!(set_cookie_line(&seen, "shakti", &h).as_deref(), Some("[netflix] set-cookie req=shakti names=NetflixId,SecureNetflixId"));
        assert_eq!(set_cookie_line(&seen, "msl", &h[1..]).as_deref(), Some("[netflix] set-cookie req=msl names=NetflixId"));
        assert_eq!(set_cookie_line(&seen, "site", &[]), None);
        assert_eq!(set_cookie_line(&seen, "site", &["fakeval3", "a b; c=fakeval4"]), None, "no name");
    }

    #[test]
    fn only_the_probe_license_error_keeps_the_whole_body() {
        let html = fake_browse(json!({"esnAccessor": {"data": {"esn": "E"}}}));
        let mut m = fake_msl(shared(Site::parse(&html, "u").unwrap()));
        let reply = "r".repeat(5000);
        let cut = |what: &str| format!("{what} request: HTTP 400: {}", "r".repeat(300));
        for what in ["manifest", "license", "release", "event"] {
            assert_eq!(http_400(&m, what, &reply), cut(what));
        }
        m.keep_license_error_body();
        assert_eq!(http_400(&m, "license", &reply), format!("license request: HTTP 400: {reply}"));
        for what in ["manifest", "release", "event"] {
            assert_eq!(http_400(&m, what, &reply), cut(what));
        }
    }

    /// One HTTP request on a local server: returns (request line, body). Answers `{}`.
    fn capture_one(l: std::net::TcpListener) -> (String, String) {
        answer_one(l, "{}")
    }

    /// As `capture_one`, with the answer `reply`.
    fn answer_one(l: std::net::TcpListener, reply: &str) -> (String, String) {
        use std::io::{BufRead, BufReader, Write};
        let (s, _) = l.accept().unwrap();
        let mut r = BufReader::new(s.try_clone().unwrap());
        let mut line = String::new();
        r.read_line(&mut line).unwrap();
        let mut len = 0usize;
        loop {
            let mut h = String::new();
            r.read_line(&mut h).unwrap();
            if h.trim().is_empty() {
                break;
            }
            if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                len = v.trim().parse().unwrap();
            }
        }
        let mut body = vec![0u8; len];
        std::io::Read::read_exact(&mut r, &mut body).unwrap();
        let mut s = s;
        s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len()).as_bytes()).unwrap();
        (line, String::from_utf8(body).unwrap())
    }

    #[test]
    fn event_request_fields() {
        let html = fake_browse(json!({"esnAccessor": {"data": {"esn": "E"}}, "serverDefs": {"data": {"BUILD_IDENTIFIER": "v1"}}}));
        let m = fake_msl(shared(Site::parse(&html, "u").unwrap()));
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let ep = format!("http://{}/msl/playapi/cadmium/event/1", l.local_addr().unwrap());
        let srv = std::thread::spawn(move || capture_one(l));
        let href = "/events?position=0000&action=start";
        // The `{}` answer has no payload: the call fails after the request was sent.
        let r = m.event_to(&ep, "keepAlive", href, json!({"event": "keepAlive", "xid": "123456789012345678"}));
        assert!(r.is_err());
        let (line, body) = srv.join().unwrap();
        assert!(line.starts_with("POST /msl/playapi/cadmium/event/1?reqAttempt=1&reqName=events%2FkeepAlive&clienttype=akira&uiversion=v1&"), "{line}");
        let objs = concat_json(&body).unwrap();
        assert_eq!(objs.len(), 2);
        assert!(objs[0]["mastertoken"].is_null() && objs[0]["headerdata"].is_string());
        let p = m.open(objs[1]["payload"].as_str().unwrap()).unwrap();
        let data: Value = serde_json::from_slice(&B64.decode(p["data"].as_str().unwrap()).unwrap()).unwrap();
        assert_eq!(data["url"], href);
        assert_eq!(data["params"]["xid"], "123456789012345678");
        assert_eq!(data["params"]["event"], "keepAlive");
        assert_eq!(data["echo"], "");
        assert_eq!(EP_EVENTS, "https://www.netflix.com/msl/playapi/cadmium/event/1");
    }

    #[test]
    fn production_timeouts() {
        assert_eq!(HTTP_CONNECT_TIMEOUT, Duration::from_secs(10));
        assert_eq!(HTTP_READ_TIMEOUT, Duration::from_secs(20));
    }
}
