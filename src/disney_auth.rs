//! Disney+ login and token refresh (D1-LOGIN, REQ-DSN-030, 031, REQ-MSV-060, 061, 064).
//!
//! Identity: the web client on Linux Chrome only (lead decision 56, REQ-MSV-064). The client id,
//! the API key and the application version come at run time from the public login page; the
//! endpoints come from the public SDK configuration file. The API key stays in memory only.
//!
//! Login (`omniplay login disney`, research 1.3):
//! 1. `registerDevice` (API key), then `exchangeDeviceGrantForAccessToken` with the device grant,
//!    as the web client does: anonymous device token.
//! 2. `check` (email): the next step is `Login` (password) or `OTP` (6-digit code sent by email).
//! 3. `login`, or `requestOtp` + `authenticateWithOtp` + `loginWithActionGrant`: account token.
//!
//! Like the web SDK (`processToken`), each response that has `extensions.sdk.token` replaces the
//! current token, and the next request uses the new one (DEF-DSN-LOGIN). The password is sent as
//! typed (no `trim`). `OMNIPLAY_DISNEY_DEBUG=1` prints 1 line per request on stderr with names and
//! statuses only (`debug_line`); the `check` line also has the service's `operations` names.
//!
//! Hidden input (DEF-DSN-LOGIN2): the password and the code are read in raw mode by `read_hidden`,
//! not `rpassword` (which drops escape sequences, Tab and control characters without a word). Only
//! printable ASCII is accepted. An escape sequence, another control character or a non-ASCII
//! character (an input method, for example) stops the login before anything is sent
//! (`DisneyError::InputRejected`); the message has no input character, count or position.
//! Ctrl-C cancels (`DisneyError::Cancelled`; the command exits with `CANCEL_EXIT`, 130). When the
//! terminal echo cannot be turned off (`tcgetattr` fails), the input is not read.
//! 4. The tokens go to `$XDG_CONFIG_HOME/omniplay/disney/login.json` (directory 0700, file 0600).
//!
//! Login from the browser (`omniplay login disney --from-browser`, D1-LOGIN-BROWSER, REQ-DSN-032,
//! lead decisions 78, 182): the user pastes the web client's MyDisney `refresh_token` at a hidden
//! prompt. The value is cleaned (`clean_refresh_token`: no spaces or paired `"` or `'` at the
//! ends; empty, JSON or a character outside the token set is refused before any request), then
//! 1 `refresh_token` grant goes to `IDENTITY_TOKEN_URL` (no `Authorization`: there is no access
//! token yet). Only an `Account` token is saved, with `"source":"identity"`. The login data file
//! changes only on success.
//!
//! An `identity` login (DEF-DSN-IDENTITY-REFRESH): the access token goes into the BAM requests as
//! it is; it is renewed at `IDENTITY_TOKEN_URL` (`Api::identity_grant`), never by BAM. HTTP 4xx
//! but 429 is "login expired"; 429, 5xx and a network failure keep the login data. Each renewal
//! prints `[disney] refresh source=identity status=<status>`. A login data file without
//! `source` is a BAM login and is renewed as below.
//!
//! Refresh of a BAM login (research 1.2): before the access token expires, `refreshToken` (API key) returns new
//! tokens; the login data file is overwritten each time. A refresh refused with an HTTP 4xx
//! status or a GraphQL authentication error is "login expired" (`DisneyError::LoginExpired`).
//! A 5xx status, another GraphQL error or a network failure is "service unavailable"
//! (`DisneyError::Unavailable`): the login data stays as it is (D1-PLAY, PR #152 review 2).
//! Each failed refresh prints 1 line on stderr (`refresh_log_line`): HTTP status, service error
//! code and kind (TD-DSN-REFRESH-LOG).
//!
//! Nothing here prints or logs a token, a password, a code or the API key. `Secret` hides its
//! value in `Debug`; errors carry only the operation name, an HTTP status or a service error code.

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Mutex;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Public login page of the web client. Its inline settings hold the SDK client id and API key.
/// The one copy: `disney_play` and `browse` use it too (M3).
pub const LOGIN_PAGE: &str = "https://www.disneyplus.com/identity/login";
/// SDK configuration host and path prefix (`docs/qa/D0.md` T1).
const CONFIG_BASE: &str = "https://client-sdk-configs.bamgrid.com/bam-sdk/v7.0";
/// Web SDK version of the login page JS (`X-BAMSDK-Version`); the config path uses `major.minor`.
pub(crate) const SDK_VERSION: &str = "36.0.8";
const SDK_VERSION_SHORT: &str = "36.0";
/// Web client platform: device family `browser`, device profile `linux`, runtime `chrome`.
pub(crate) const DEVICE_FAMILY: &str = "browser";
const DEVICE_PROFILE: &str = "linux";
const RUNTIME: &str = "chrome";
pub(crate) const PLATFORM: &str = "javascript/linux/chrome";
/// Real browser family and OS (REQ-XPL-025): the installed Chrome on Linux.
pub const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/156.0.0.0 Safari/537.36";
const BROWSER_VERSION: &str = "156.0.0.0";
const ORIGIN: &str = "https://www.disneyplus.com";
/// `X-Request-Yp-Id` (SDK config `commonHeaders`, value `{ypServiceId}`) of the login requests.
/// The login page gives no `ypServiceId`, so the web SDK uses its public default (login page
/// `_app` JS, module 7958).
pub const YP_SERVICE_ID: &str = "624b805dafc5c73635b1a216";
/// `X-Request-Yp-Id` of the requests after the login (account queries, catalog, playback,
/// license, progress): the `ypServiceId` of the home page, where the web client plays from
/// (triage DEF-DSN-MEDIA 3.2, lead decision 3 of issue #188).
pub const YP_SERVICE_ID_HOME: &str = "6930997327b53ccd97512ce3";
/// MyDisney token endpoint of the web client and its public client id
/// (triage DEF-DSN-PASSWORD-LOGIN 6.4). No client secret.
pub const IDENTITY_TOKEN_URL: &str = "https://login.disney.com/token";
const IDENTITY_CLIENT_ID: &str = "DTCI-DISNEYPLUS.WEB";
/// `source` of an `identity` login in the login data file.
const SOURCE_IDENTITY: &str = "identity";
/// Test only (qa): at most this many seconds of life for an `identity` access token when it is
/// received, so that its renewal can be seen at once.
pub const EXPIRES_IN_ENV: &str = "OMNIPLAY_DISNEY_TEST_EXPIRES_IN";
/// Environment variable of the diagnostic output (`debug_line`).
pub const DEBUG_ENV: &str = "OMNIPLAY_DISNEY_DEBUG";
/// Exit code after Ctrl-C at the hidden input.
pub const CANCEL_EXIT: i32 = 130;
/// Line before the password prompt (DEF-DSN-LOGIN2, lead decision 3).
pub const IME_HINT: &str = "輸入密碼前，請先關閉輸入法（切到英文）。";
/// `DisneyError::InputRejected` message (lead decision 4). No input character, count or position.
pub const INPUT_REJECTED_MSG: &str = "輸入中有特殊按鍵或非英數字元（可能是輸入法），已停止，沒有送出。關閉輸入法後，用打字重新輸入。";
/// Refresh the access token this many seconds before it expires.
pub const REFRESH_MARGIN: u64 = 60;
/// `tcgetattr` failed: the input is not read (PR #165 review 1).
pub const NO_ECHO_OFF_MSG: &str = "無法關閉終端機的回顯，已停止";
/// `--from-browser` messages. None has an input character.
pub const TOKEN_EMPTY_MSG: &str = "Disney+: 沒有輸入 refresh token，沒有送出。";
pub const TOKEN_JSON_MSG: &str = "Disney+: 只貼 refresh_token 的值，不要貼整個 JSON。沒有送出。";
/// A character a token does not have (TD-DSN-LOGIN-INPUT). No input character or position.
pub const TOKEN_CHARS_MSG: &str = "Disney+: 輸入中有 refresh token 不會有的字元，沒有送出。只貼 refresh_token 的值，不要包含引號或空格。";
pub const TOKEN_REFUSED_MSG: &str = "Disney+: 換新 token 失敗，登入資料沒有改變";
pub const BROWSER_NOT_LOGGED_IN_MSG: &str = "瀏覽器還沒有登入（token 不是帳號的）。在網頁版登入後，再複製 1 次 refresh_token。登入資料沒有改變。";
/// Login data file name in the Disney+ directory.
pub const LOGIN_FILE: &str = "login.json";
/// Largest response body read (the login page is about 7 MB).
const MAX_BODY: u64 = 32 << 20;

const Q_REGISTER: &str = "mutation registerDevice($input:RegisterDeviceInput!){registerDevice(registerDevice:$input){grant{grantType assertion}}}";
const Q_EXCHANGE: &str = "mutation exchangeDeviceGrantForAccessToken($input:ExchangeDeviceGrantForAccessTokenInput!){exchangeDeviceGrantForAccessToken(exchangeDeviceGrantForAccessToken:$input){accepted}}";
const Q_REFRESH: &str = "mutation refreshToken($input:RefreshTokenInput!){refreshToken(refreshToken:$input){activeSession{sessionId}}}";
const Q_CHECK: &str = "query check($email: String!) { check(email: $email) { operations nextOperation } }";
const Q_LOGIN: &str = "mutation login($input: LoginInput!) { login(login: $input) { actionGrant } }";
const Q_REQUEST_OTP: &str = "mutation requestOtp($input: RequestOtpInput!) { requestOtp(requestOtp: $input) { accepted } }";
const Q_AUTH_OTP: &str = "mutation authenticateWithOtp($input: AuthenticateWithOtpInput!) { authenticateWithOtp(authenticateWithOtp: $input) { actionGrant securityAction } }";
const Q_LOGIN_GRANT: &str = "mutation loginWithActionGrant($input: LoginWithActionGrantInput!) { loginWithActionGrant(login: $input) { actionGrant } }";
/// `switchProfile` (research 8.2, D1-PROFILE). [不確定] the web client's query text and input
/// type name (research T1, T12): the operation and variable names are those of research 8.2.
pub const Q_SWITCH_PROFILE: &str = "mutation switchProfile($input: SwitchProfileInput!) { switchProfile(switchProfile: $input) { account { activeProfile { id } } } }";
/// Service error code of a wrong profile PIN (research 8.2).
pub const PIN_INVALID: &str = "account.profile.pin.invalid";

/// A value that must not reach output: `Debug` and `Display` print `<redacted>`.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(s: impl Into<String>) -> Self {
        Secret(s.into())
    }
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("<redacted>")
    }
}

impl fmt::Display for Secret {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("<redacted>")
    }
}

/// Results the caller acts on. Messages have no token, password, code or key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisneyError {
    /// No login data, or the refresh token was refused (REQ-DSN-031, REQ-MSV-040, 041).
    LoginExpired,
    /// CAPTCHA or other human verification (lead decision for D1-LOGIN, item 5).
    NeedsWebLogin,
    /// `check` says the email has no account.
    NoAccount,
    BadCredentials,
    BadPasscode,
    /// GraphQL error code from the service.
    Service { op: String, code: String },
    /// HTTP status other than 200 with no GraphQL error.
    Http { op: String, status: u16 },
    /// The service did not answer the refresh (5xx, another GraphQL error, network failure).
    /// The login data is kept; a later try can work.
    Unavailable,
    /// Hidden input had an escape sequence, another control character or a non-ASCII character.
    /// Nothing was sent.
    InputRejected,
    /// Ctrl-C during hidden input. Nothing was sent.
    Cancelled,
    /// `--from-browser`: the refreshed token is not an `Account` token (`Device` or none).
    BrowserNotLoggedIn,
    /// `switchProfile`: the profile PIN was wrong (`PIN_INVALID`). Nothing was switched.
    WrongPin,
}

impl fmt::Display for DisneyError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            DisneyError::LoginExpired => f.write_str("登入已失效。請執行 omniplay login disney 重新登入。"),
            DisneyError::NeedsWebLogin => f.write_str("需要在網頁版登入"),
            DisneyError::NoAccount => f.write_str("Disney+: no account for this email"),
            DisneyError::BadCredentials => f.write_str("Disney+: wrong email or password"),
            DisneyError::BadPasscode => f.write_str("Disney+: wrong or expired code"),
            DisneyError::Service { op, code } => write!(f, "Disney+ {op}: error {code}"),
            DisneyError::Http { op, status } => write!(f, "Disney+ {op}: HTTP {status}"),
            DisneyError::Unavailable => f.write_str("服務暫時無法使用。請稍後再試。"),
            DisneyError::InputRejected => f.write_str(INPUT_REJECTED_MSG),
            DisneyError::Cancelled => f.write_str("已取消，沒有送出。"),
            DisneyError::BrowserNotLoggedIn => f.write_str(BROWSER_NOT_LOGGED_IN_MSG),
            DisneyError::WrongPin => f.write_str("Disney+: wrong profile PIN"),
        }
    }
}

impl std::error::Error for DisneyError {}

/// True when `e` (or its cause chain) is `DisneyError::LoginExpired`.
pub fn is_login_expired(e: &anyhow::Error) -> bool {
    e.chain().any(|c| c.downcast_ref::<DisneyError>() == Some(&DisneyError::LoginExpired))
}

// ---------------------------------------------------------------- HTTP

/// One HTTP request. No `Debug`: the headers hold the bearer value.
pub struct Req {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

impl Req {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

pub struct Resp {
    pub status: u16,
    pub body: String,
}

/// Transport. Every status comes back as a `Resp`; `Err` is a network failure only.
pub trait Http {
    fn send(&self, req: &Req) -> Result<Resp>;
    /// `send`, and whether the response has an `x-request-id` header (`None`: not known).
    fn send_traced(&self, req: &Req) -> Result<(Resp, Option<bool>)> {
        Ok((self.send(req)?, None))
    }
}

/// `ureq` transport with the player's timeouts.
pub struct NetHttp(ureq::Agent);

impl NetHttp {
    pub fn new() -> Self {
        NetHttp(crate::msl::http_agent(Duration::from_secs(30)))
    }
}

impl Default for NetHttp {
    fn default() -> Self {
        Self::new()
    }
}

impl Http for NetHttp {
    fn send(&self, req: &Req) -> Result<Resp> {
        Ok(self.send_traced(req)?.0)
    }
    fn send_traced(&self, req: &Req) -> Result<(Resp, Option<bool>)> {
        use std::io::Read;
        let mut r = self.0.request(req.method, &req.url);
        for (k, v) in &req.headers {
            r = r.set(k, v);
        }
        let res = match &req.body {
            Some(b) => r.send_string(b),
            None => r.call(),
        };
        let resp = match res {
            Ok(x) => x,
            Err(ureq::Error::Status(_, x)) => x,
            // The transport error names the host and path only (no query values, no headers).
            Err(e) => bail!("Disney+ request failed: {e}"),
        };
        let status = resp.status();
        let request_id = resp.header("x-request-id").is_some();
        let mut body = String::new();
        resp.into_reader().take(MAX_BODY).read_to_string(&mut body).context("Disney+ response body")?;
        Ok((Resp { status, body }, Some(request_id)))
    }
}

// ---------------------------------------------------------------- web client and endpoints

/// Web client values read from the public login page. `api_key` stays in memory only.
#[derive(Clone, Debug)]
pub struct WebClient {
    pub client_id: String,
    pub app_version: String,
    pub api_key: Secret,
}

/// The inline `"sdk":{...}` settings object of the login page.
pub fn parse_web_client(html: &str) -> Result<WebClient> {
    let pos = html.find(r#""sdk":{"clientId""#).ok_or_else(|| anyhow!("Disney+ login page: no SDK settings"))?;
    let obj = &html[pos + r#""sdk":"#.len()..];
    let v: Value = serde_json::Deserializer::from_str(obj)
        .into_iter::<Value>()
        .next()
        .ok_or_else(|| anyhow!("Disney+ login page: SDK settings are not JSON"))?
        .map_err(|_| anyhow!("Disney+ login page: SDK settings are not JSON"))?;
    let s = |k: &str| v.get(k).and_then(Value::as_str).filter(|x| !x.is_empty());
    let client_id = s("clientId").ok_or_else(|| anyhow!("Disney+ login page: no client id"))?;
    if !client_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        bail!("Disney+ login page: unexpected client id format");
    }
    let api_key = s("clientApiKey").ok_or_else(|| anyhow!("Disney+ login page: no API key"))?;
    let app_version = v.pointer("/application/version").and_then(Value::as_str).unwrap_or("1.0.0");
    Ok(WebClient { client_id: client_id.into(), app_version: app_version.into(), api_key: Secret::new(api_key) })
}

/// SDK configuration file of the web client (Linux Chrome).
pub fn config_url(client_id: &str) -> String {
    format!("{CONFIG_BASE}/{client_id}/{DEVICE_FAMILY}/v{SDK_VERSION_SHORT}/{DEVICE_PROFILE}/{RUNTIME}/prod.json")
}

/// One orchestration endpoint: the URL and the `headers` of the SDK configuration. Header values
/// are kept as written there (`{apiKey}` and other placeholders are filled in per request).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoint {
    pub href: String,
    pub headers: Vec<(String, String)>,
}

/// Orchestration endpoints from the SDK configuration (research 1.2: never hard-coded).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoints {
    pub register: Endpoint,
    pub exchange: Endpoint,
    pub refresh: Endpoint,
    pub query: Endpoint,
}

/// Endpoint `name` of `service` in the SDK configuration: `href` (https only) and `headers`.
pub fn endpoint(cfg: &Value, service: &str, name: &str) -> Result<Endpoint> {
    let e = cfg.pointer(&format!("/services/{service}/client/endpoints/{name}"));
    let h = e.and_then(|e| e.get("href")).and_then(Value::as_str).ok_or_else(|| anyhow!("Disney+ SDK config: no {name} endpoint"))?;
    if !h.starts_with("https://") {
        bail!("Disney+ SDK config: {name} endpoint is not https");
    }
    let headers = e
        .and_then(|e| e.get("headers"))
        .and_then(Value::as_object)
        .map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect())
        .unwrap_or_default();
    Ok(Endpoint { href: h.to_string(), headers })
}

pub fn parse_endpoints(cfg: &Value) -> Result<Endpoints> {
    let href = |name: &str| endpoint(cfg, "orchestration", name);
    Ok(Endpoints {
        register: href("registerDevice")?,
        exchange: href("exchangeDeviceGrantForAccessToken")?,
        refresh: href("refreshToken")?,
        query: href("query")?,
    })
}

// ---------------------------------------------------------------- tokens and the login data file

/// Account tokens. `expires_at` is Unix seconds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tokens {
    pub access: Secret,
    pub refresh: Secret,
    pub expires_at: u64,
}

impl Tokens {
    /// From a GraphQL response: `extensions.sdk.token` (research 1.2).
    fn from_response(v: &Value, now: u64) -> Option<Tokens> {
        let t = v.pointer("/extensions/sdk/token")?;
        let access = t.get("accessToken")?.as_str().filter(|s| !s.is_empty())?;
        let refresh = t.get("refreshToken").and_then(Value::as_str).unwrap_or("");
        let expires_in = t.get("expiresIn").and_then(Value::as_u64).unwrap_or(600);
        Some(Tokens { access: Secret::new(access), refresh: Secret::new(refresh), expires_at: now + expires_in })
    }

    fn needs_refresh(&self, now: u64) -> bool {
        now + REFRESH_MARGIN >= self.expires_at
    }
}

/// `$XDG_CONFIG_HOME/omniplay/disney/login.json`.
pub fn login_file() -> PathBuf {
    crate::userenv::disney_dir().join(LOGIN_FILE)
}

/// What an `identity` login keeps besides its `Tokens`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Identity {
    /// Unix seconds, from `refresh_expires_in`; None: not given.
    refresh_expires_at: Option<u64>,
}

/// Read the login data file. Missing or unreadable: `LoginExpired`.
pub fn load_tokens(path: &Path) -> Result<Tokens> {
    Ok(load_login(path)?.0)
}

/// `load_tokens`, and the `Identity` of an `identity` login (None: a BAM login).
fn load_login(path: &Path) -> Result<(Tokens, Option<Identity>)> {
    let v: Value = std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or(DisneyError::LoginExpired)?;
    let s = |k: &str| v.get(k).and_then(Value::as_str).filter(|x| !x.is_empty()).map(Secret::new);
    let identity = (v.get("source").and_then(Value::as_str) == Some(SOURCE_IDENTITY))
        .then(|| Identity { refresh_expires_at: v.get("refreshExpiresAt").and_then(Value::as_u64) });
    match (s("accessToken"), s("refreshToken"), v.get("expiresAt").and_then(Value::as_u64)) {
        (Some(access), Some(refresh), Some(expires_at)) => Ok((Tokens { access, refresh, expires_at }, identity)),
        _ => Err(DisneyError::LoginExpired.into()),
    }
}

/// Write the login data file of a BAM login: directory 0700, file 0600, replaced in one rename.
pub fn save_tokens(path: &Path, t: &Tokens) -> Result<()> {
    save_login(path, t, None)
}

/// `save_tokens`; with `identity`, the file says that the login is an `identity` one.
fn save_login(path: &Path, t: &Tokens, identity: Option<Identity>) -> Result<()> {
    let dir = path.parent().ok_or_else(|| anyhow!("login data path has no directory"))?;
    crate::fsperm::dir(std::fs::DirBuilder::new().recursive(true), 0o700).create(dir).context("create the Disney+ login directory")?;
    crate::fsperm::set(dir, 0o700)?;
    let tmp = dir.join(format!(".{LOGIN_FILE}.tmp"));
    let _ = std::fs::remove_file(&tmp);
    let mut body = json!({
        "accessToken": t.access.expose(),
        "refreshToken": t.refresh.expose(),
        "expiresAt": t.expires_at,
    });
    if let Some(i) = identity {
        body["source"] = json!(SOURCE_IDENTITY);
        if let Some(at) = i.refresh_expires_at {
            body["refreshExpiresAt"] = json!(at);
        }
    }
    {
        let mut f = crate::fsperm::open(std::fs::OpenOptions::new().write(true).create_new(true), 0o600).open(&tmp).context("write the Disney+ login data")?;
        std::io::Write::write_all(&mut f, body.to_string().as_bytes())?;
        f.sync_all()?;
    }
    // The rename, the read of the time and the record happen under 1 lock, so that
    // `external_change` never sees the new time before the record (DEF-TEST-RELOGIN-WATCH).
    let mut own = OWN_WRITES.lock().unwrap_or_else(|e| e.into_inner());
    std::fs::rename(&tmp, path).context("write the Disney+ login data")?;
    // Only the modification time is read, never the content (TD-DSN-TOKEN-SELFWRITE).
    if let Ok(m) = std::fs::metadata(path).and_then(|m| m.modified()) {
        own.insert(path.to_path_buf(), m);
    }
    Ok(())
}

/// The modification time of each login data file as this program wrote it last (`save_login`).
static OWN_WRITES: Mutex<BTreeMap<PathBuf, SystemTime>> = Mutex::new(BTreeMap::new());

/// The modification time that the last `save_login` of `path` left, if this program wrote the
/// file. `browse` compares it with the file's current time: an equal time is no external
/// re-login (TD-DSN-TOKEN-SELFWRITE).
pub fn own_write(path: &Path) -> Option<SystemTime> {
    OWN_WRITES.lock().unwrap_or_else(|e| e.into_inner()).get(path).copied()
}

/// The current modification time of `path`, and whether it differs from `last` by something
/// other than this program's own `save_login`. The time is read under the lock of `save_login`,
/// so a write in progress is never taken for an external one. Only the time is read.
pub fn external_change(path: &Path, last: Option<SystemTime>) -> (Option<SystemTime>, bool) {
    let own = OWN_WRITES.lock().unwrap_or_else(|e| e.into_inner());
    let now = std::fs::metadata(path).ok().and_then(|m| m.modified().ok());
    let external = now != last && !(now.is_some() && now == own.get(path).copied());
    (now, external)
}

// ---------------------------------------------------------------- MyDisney identity token

/// The answer of 1 `refresh_token` grant.
struct Grant {
    tokens: Tokens,
    identity: Identity,
}

/// 1 `refresh_token` grant at `IDENTITY_TOKEN_URL`, with the headers of the web client (triage
/// DEF-DSN-PASSWORD-LOGIN 6.4; no registered device, so no device headers). `access`: the current
/// access token (None at login). `cap`: `EXPIRES_IN_ENV`. `status` gets the HTTP status of an
/// answer. A status other than 200 is `Http`; `account_type` must accept the
/// `access_token_type` of a 200 answer; an answer without both tokens is `LoginExpired`.
#[allow(clippy::too_many_arguments)]
fn identity_grant(
    http: &dyn Http,
    refresh: &Secret,
    access: Option<&Secret>,
    now: u64,
    cap: Option<u64>,
    status: &mut Option<u16>,
    account_type: impl Fn(Option<&str>) -> Result<(), DisneyError>,
) -> Result<Grant> {
    let body = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("grant_type", "refresh_token")
        .append_pair("client_id", IDENTITY_CLIENT_ID)
        .append_pair("refresh_token", refresh.expose())
        .finish();
    let mut headers: Vec<(String, String)> = [
        ("Content-Type", "application/x-www-form-urlencoded"),
        ("Accept", "application/json"),
        ("X-Disney-Identity-Operation", "refreshToken"),
        ("User-Agent", USER_AGENT),
        ("Origin", ORIGIN),
    ]
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .to_vec();
    if let Some(a) = access {
        headers.push(("Authorization".into(), format!("Bearer {}", a.expose())));
    }
    let resp = http.send(&Req { method: "POST", url: IDENTITY_TOKEN_URL.into(), headers, body: Some(body) })?;
    *status = Some(resp.status);
    if resp.status != 200 {
        return Err(DisneyError::Http { op: "token".into(), status: resp.status }.into());
    }
    let v: Value = serde_json::from_str(&resp.body).map_err(|_| anyhow!("Disney+ token: response is not JSON"))?;
    account_type(v.get("access_token_type").and_then(Value::as_str))?;
    let token = |k: &str| v.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()).map(Secret::new);
    let (Some(access), Some(refresh)) = (token("access_token"), token("refresh_token")) else {
        return Err(DisneyError::LoginExpired.into());
    };
    let expires_in = v.get("expires_in").and_then(Value::as_u64).unwrap_or(600);
    let expires_in = cap.map_or(expires_in, |c| expires_in.min(c));
    let refresh_expires_at = v.get("refresh_expires_in").and_then(Value::as_u64).map(|s| now.saturating_add(s));
    Ok(Grant {
        tokens: Tokens { access, refresh, expires_at: now.saturating_add(expires_in) },
        identity: Identity { refresh_expires_at },
    })
}

/// The value of `EXPIRES_IN_ENV`.
fn expiry_cap() -> Option<u64> {
    std::env::var(EXPIRES_IN_ENV).ok()?.parse().ok()
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ---------------------------------------------------------------- API

/// Lower-case error codes or words that mean human verification.
fn is_human_check(code: &str) -> bool {
    let c = code.to_ascii_lowercase();
    ["captcha", "challenge", "bot-detect", "human", "arkose"].iter().any(|w| c.contains(w))
}

/// Web client API: endpoints and headers of the Linux Chrome web client.
pub struct Api<'a> {
    http: &'a dyn Http,
    web: WebClient,
    ep: Endpoints,
    now: fn() -> u64,
    /// Diagnostic output (`OMNIPLAY_DISNEY_DEBUG=1`): one `debug_line` per request.
    debug: Option<DebugOut<'a>>,
    /// Receiver of the line of a failed refresh (stderr).
    log: DebugOut<'a>,
}

/// Receiver of the diagnostic lines.
type DebugOut<'a> = Box<dyn Fn(&str) + 'a>;

impl<'a> Api<'a> {
    /// Fetch the public login page (client id, API key) and the SDK configuration (endpoints).
    pub fn connect(http: &'a dyn Http) -> Result<Api<'a>> {
        Self::connect_with_clock(http, unix_now)
    }

    pub fn connect_with_clock(http: &'a dyn Http, now: fn() -> u64) -> Result<Api<'a>> {
        let page = get(http, LOGIN_PAGE, "login page")?;
        let web = parse_web_client(&page)?;
        let cfg = get(http, &config_url(&web.client_id), "SDK config")?;
        let cfg: Value = serde_json::from_str(&cfg).map_err(|_| anyhow!("Disney+ SDK config is not JSON"))?;
        let ep = parse_endpoints(&cfg)?;
        Ok(Self::from_parts(http, web, ep, now))
    }

    pub fn from_parts(http: &'a dyn Http, web: WebClient, ep: Endpoints, now: fn() -> u64) -> Api<'a> {
        Api { http, web, ep, now, debug: None, log: Box::new(|l| eprintln!("{l}")) }.debug_from_env()
    }


    /// Print diagnostic lines to stderr when `OMNIPLAY_DISNEY_DEBUG=1`.
    fn debug_from_env(self) -> Self {
        if std::env::var(DEBUG_ENV).is_ok_and(|v| v == "1") {
            self.with_debug(|l| eprintln!("{l}"))
        } else {
            self
        }
    }

    /// Send each diagnostic line (`debug_line`) to `out`.
    pub fn with_debug(mut self, out: impl Fn(&str) + 'a) -> Self {
        self.debug = Some(Box::new(out));
        self
    }

    /// POST one GraphQL operation of the login (`YP_SERVICE_ID`). Returns the whole response
    /// (`data`, `extensions`).
    pub fn gql(&self, ep: &Endpoint, bearer: &Secret, op: &str, query: &str, variables: Value) -> Result<Value> {
        self.gql_yp(ep, bearer, op, query, variables, YP_SERVICE_ID)
    }

    /// `gql` with the `X-Request-Yp-Id` value `yp`.
    fn gql_yp(&self, ep: &Endpoint, bearer: &Secret, op: &str, query: &str, variables: Value, yp: &str) -> Result<Value> {
        let (status, v) = self.send_raw(&self.gql_req(ep, bearer, op, query, variables, yp), bearer, op)?;
        gql_answer(op, status, v)
    }

    /// `gql_yp` for the requests after the login (refresh, account queries): `send_limited`.
    fn gql_limited(&self, ep: &Endpoint, bearer: &Secret, op: &str, query: &str, variables: Value, yp: &str) -> Result<Value> {
        self.send_limited(&self.gql_req(ep, bearer, op, query, variables, yp), bearer, op)
    }

    /// One GraphQL POST of `op` to `ep`.
    fn gql_req(&self, ep: &Endpoint, bearer: &Secret, op: &str, query: &str, variables: Value, yp: &str) -> Req {
        let body = json!({"query": query, "operationName": op, "variables": variables}).to_string();
        Req { method: "POST", url: format!("{}?operationName={op}", ep.href), headers: self.gql_headers(ep, bearer, yp), body: Some(body) }
    }

    /// The headers of a GraphQL POST to `ep` (a new `X-Request-ID` each call).
    fn gql_headers(&self, ep: &Endpoint, bearer: &Secret, yp: &str) -> Vec<(String, String)> {
        request_headers(Some(&self.web), bearer.expose(), "application/json", Some("application/json"), yp, &ep.headers)
    }

    /// Send one GraphQL POST of a request after the login (refresh, account queries,
    /// `switchProfile`); returns the whole response. HTTP 429 is `DisneyError::Http { status:
    /// 429 }` whatever the body (rate limit, not a login error or a bot check; TD-DSN-PLAY-NITS,
    /// lead decision 1). Else as `gql_answer`.
    fn send_limited(&self, req: &Req, bearer: &Secret, op: &str) -> Result<Value> {
        let (status, v) = self.send_raw(req, bearer, op)?;
        limited_answer(op, status, v)
    }

    /// Send one GraphQL POST: the HTTP status and the body as JSON (None: not JSON).
    fn send_raw(&self, req: &Req, bearer: &Secret, op: &str) -> Result<(u16, Option<Value>)> {
        let (resp, request_id) = self.http.send_traced(req)?;
        let v: Option<Value> = serde_json::from_str(&resp.body).ok();
        if let Some(out) = &self.debug {
            out(&debug_line(op, resp.status, v.as_ref(), bearer, request_id));
        }
        Ok((resp.status, v))
    }

    fn api_key(&self) -> &Secret {
        &self.web.api_key
    }

    /// The `registerDevice` input of the Linux Chrome web client.
    pub fn device_input() -> Value {
        json!({"input": {
            "deviceFamily": DEVICE_FAMILY,
            "applicationRuntime": RUNTIME,
            "deviceProfile": DEVICE_PROFILE,
            "deviceLanguage": "en-US",
            "attributes": {
                "osDeviceIds": [],
                "manufacturer": "default",
                "model": null,
                "operatingSystem": "Linux",
                "operatingSystemVersion": "n/a",
                "browserName": "Chrome",
                "browserVersion": BROWSER_VERSION,
                "brand": "web",
            },
            "devicePlatformId": DEVICE_FAMILY,
        }})
    }

    /// Raw anonymous `registerDevice` response (used by `device_token` and the live check).
    pub fn register_device(&self) -> Result<Value> {
        self.gql(&self.ep.register, self.api_key(), "registerDevice", Q_REGISTER, Self::device_input())
    }

    /// Anonymous device token, as the web client gets it: `registerDevice`, then
    /// `exchangeDeviceGrantForAccessToken` with the device grant. The token of the last response
    /// that has one is used (`registerDevice` alone when it has no grant).
    pub fn device_token(&self) -> Result<Secret> {
        let v = self.register_device()?;
        let token = Tokens::from_response(&v, (self.now)()).map(|t| t.access);
        let Some(grant) = v.pointer("/data/registerDevice/grant/assertion").and_then(Value::as_str) else {
            return token.ok_or_else(|| anyhow!("Disney+ registerDevice: no device grant"));
        };
        let v = self.gql(
            &self.ep.exchange,
            self.api_key(),
            "exchangeDeviceGrantForAccessToken",
            Q_EXCHANGE,
            json!({"input": {"deviceGrant": grant}}),
        )?;
        Tokens::from_response(&v, (self.now)())
            .map(|t| t.access)
            .or(token)
            .ok_or_else(|| anyhow!("Disney+ exchangeDeviceGrantForAccessToken: no token"))
    }

    /// One login step on the query endpoint with the current token. A response with
    /// `extensions.sdk.token` replaces `token` (web SDK `processToken`).
    fn step(&self, token: &mut Secret, op: &str, query: &str, variables: Value) -> Result<Value> {
        let v = self.gql(&self.ep.query, token, op, query, variables)?;
        if let Some(t) = Tokens::from_response(&v, (self.now)()) {
            *token = t.access;
        }
        Ok(v)
    }

    /// `check`: the next login step (`Login`, `OTP`, `Register` ...).
    pub fn check(&self, token: &mut Secret, email: &str) -> Result<String> {
        let v = self.step(token, "check", Q_CHECK, json!({"email": email}))?;
        v.pointer("/data/check/nextOperation")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| anyhow!("Disney+ check: no next step"))
    }

    fn account_tokens(&self, v: &Value, op: &str) -> Result<Tokens> {
        let t = Tokens::from_response(v, (self.now)()).ok_or_else(|| anyhow!("Disney+ {op}: no token"))?;
        if t.refresh.expose().is_empty() {
            bail!("Disney+ {op}: no refresh token");
        }
        Ok(t)
    }

    pub fn login_password(&self, token: &mut Secret, email: &str, password: &Secret) -> Result<Tokens> {
        let vars = json!({"input": {"email": email, "password": password.expose()}});
        let v = self.step(token, "login", Q_LOGIN, vars).map_err(|e| map_code(e, "idp.error.identity.bad-credentials", DisneyError::BadCredentials))?;
        self.account_tokens(&v, "login")
    }

    pub fn request_otp(&self, token: &mut Secret, email: &str) -> Result<()> {
        self.step(token, "requestOtp", Q_REQUEST_OTP, json!({"input": {"email": email, "reason": "Login"}}))?;
        Ok(())
    }

    pub fn login_otp(&self, token: &mut Secret, email: &str, code: &Secret) -> Result<Tokens> {
        let vars = json!({"input": {"email": email, "passcode": code.expose()}});
        let v = self
            .step(token, "authenticateWithOtp", Q_AUTH_OTP, vars)
            .map_err(|e| map_code(e, "idp.error.otp.invalid-passcode", DisneyError::BadPasscode))?;
        let r = v.pointer("/data/authenticateWithOtp").ok_or_else(|| anyhow!("Disney+ authenticateWithOtp: no result"))?;
        // A security action (for example a forced password change) needs the web site.
        if r.get("securityAction").and_then(Value::as_str).is_some_and(|a| !a.is_empty() && a != "None") {
            return Err(DisneyError::NeedsWebLogin.into());
        }
        let grant = r.get("actionGrant").and_then(Value::as_str).ok_or_else(|| anyhow!("Disney+ authenticateWithOtp: no action grant"))?;
        let v = self.step(token, "loginWithActionGrant", Q_LOGIN_GRANT, json!({"input": {"actionGrant": grant}}))?;
        self.account_tokens(&v, "loginWithActionGrant")
    }

    /// Send the line of a failed refresh to `out` instead of stderr.
    pub fn with_log(mut self, out: impl Fn(&str) + 'a) -> Self {
        self.log = Box::new(out);
        self
    }

    /// `refreshToken` with the API key. A refusal (`refresh_error`) is `LoginExpired`; a 5xx
    /// or 429 status, another GraphQL error or a network failure is `Unavailable`. Each failure
    /// sends 1 `refresh_log_line` to `log`.
    pub fn refresh(&self, refresh: &Secret) -> Result<Tokens> {
        const OP: &str = "refreshToken";
        let vars = json!({"input": {"refreshToken": refresh.expose()}});
        let req = self.gql_req(&self.ep.refresh, self.api_key(), OP, Q_REFRESH, vars, YP_SERVICE_ID);
        let (status, v) = self.send_raw(&req, self.api_key(), OP).map_err(|e| {
            (self.log)(&refresh_log_line(None, None, RefreshFailure::Network));
            refresh_error(e)
        })?;
        // The same facts for every failure below: the status, the error code and the kind.
        let code = v.as_ref().and_then(|v| v.pointer("/errors/0/extensions/code")).cloned();
        let refused = status != 200 || v.as_ref().is_some_and(|v| v.pointer("/errors/0").is_some());
        let kind = if refused { RefreshFailure::Refused } else { RefreshFailure::Parse };
        let log = || (self.log)(&refresh_log_line(Some(status), code.as_ref(), kind));
        let v = limited_answer(OP, status, v).map_err(|e| {
            log();
            refresh_error(e)
        })?;
        self.account_tokens(&v, OP).map_err(|_| {
            log();
            DisneyError::LoginExpired.into()
        })
    }

    /// Renew the tokens of an `identity` login (`identity_grant`). HTTP 4xx but 429, a token that
    /// is not an `Account` one or an answer without tokens is `LoginExpired`; else
    /// `Unavailable`. Sends 1 line with the status (`-`: no answer) to `log`.
    fn identity_refresh(&self, tokens: &Tokens) -> Result<Grant> {
        let mut status = None;
        let account = |t: Option<&str>| match t {
            Some(t) if t != "Account" => Err(DisneyError::LoginExpired),
            _ => Ok(()),
        };
        let r = identity_grant(self.http, &tokens.refresh, Some(&tokens.access), (self.now)(), expiry_cap(), &mut status, account);
        let status = status.map_or_else(|| "-".to_string(), |s| s.to_string());
        (self.log)(&format!("[disney] refresh source=identity status={status}"));
        r.map_err(|e| match e.downcast_ref::<DisneyError>() {
            Some(DisneyError::Http { status: 429, .. }) => DisneyError::Unavailable.into(),
            Some(DisneyError::Http { status: 400..=499, .. } | DisneyError::LoginExpired) => DisneyError::LoginExpired.into(),
            _ => DisneyError::Unavailable.into(),
        })
    }

    /// Account query on the GraphQL endpoint, after the login (`YP_SERVICE_ID_HOME`). HTTP 429
    /// is `Http { status: 429 }` (`gql_limited`).
    pub fn query(&self, access: &Secret, op: &str, query: &str, variables: Value) -> Result<Value> {
        self.gql_limited(&self.ep.query, access, op, query, variables, YP_SERVICE_ID_HOME)
    }
}

/// `gql_answer`, but HTTP 429 is `Http { status: 429 }` whatever the body (`send_limited`).
fn limited_answer(op: &str, status: u16, v: Option<Value>) -> Result<Value> {
    match status {
        429 => Err(DisneyError::Http { op: op.into(), status }.into()),
        _ => gql_answer(op, status, v),
    }
}

/// Why a refresh failed (`refresh_log_line`).
#[derive(Clone, Copy)]
enum RefreshFailure {
    /// No complete response.
    Network,
    /// A GraphQL error or a status other than 200.
    Refused,
    /// Status 200 without an error, but no JSON or no usable token.
    Parse,
}

/// The line of a failed refresh: the HTTP status, the service error code (a service word only,
/// `word`) and the kind. `-`: not known. No token, email, profile name or other value.
fn refresh_log_line(status: Option<u16>, code: Option<&Value>, kind: RefreshFailure) -> String {
    let kind = match kind {
        RefreshFailure::Network => "網路",
        RefreshFailure::Refused => "服務拒絕",
        RefreshFailure::Parse => "解析",
    };
    let status = status.map_or_else(|| "-".to_string(), |s| s.to_string());
    format!("[disney] refresh failed: http={status} code={} kind={kind}", word(code))
}

/// A GraphQL answer: a GraphQL error is `Service` (a human check: `NeedsWebLogin`); else 200
/// with JSON is the answer, a non-JSON 403 or 429 is a bot check, any other status `Http`.
fn gql_answer(op: &str, status: u16, v: Option<Value>) -> Result<Value> {
    let code = v
        .as_ref()
        .and_then(|v| v.pointer("/errors/0"))
        .map(|e| e.pointer("/extensions/code").and_then(Value::as_str).unwrap_or("unknown").to_string());
    if let Some(code) = code {
        if is_human_check(&code) {
            return Err(DisneyError::NeedsWebLogin.into());
        }
        return Err(DisneyError::Service { op: op.into(), code }.into());
    }
    match (status, v) {
        (200, Some(v)) => Ok(v),
        // A non-JSON block page (403, 429) is a bot check in front of the API.
        (403 | 429, None) => Err(DisneyError::NeedsWebLogin.into()),
        (status, _) => Err(DisneyError::Http { op: op.into(), status }.into()),
    }
}

/// Headers of one request of the web client (Chrome on Linux), the one set for the login, the
/// catalog and the playback requests: the SDK `commonHeaders` (`X-BAMSDK-*`,
/// `X-Application-Version`, `X-DSS-Edge-Accept`, `X-Request-Yp-Id` = `yp`), a new `X-Request-ID`
/// (UUID v4), then the endpoint headers of the SDK configuration. An endpoint header replaces a
/// header of the same name; `{apiKey}` and `{accessToken}` become `bearer`, `{platformId}` the
/// device family, and one with another placeholder is left out. `client`: the client id and the
/// app version (None: not known, those 2 headers are left out). `bearer` goes only into
/// `Authorization` and the placeholders.
pub fn request_headers(client: Option<&WebClient>, bearer: &str, accept: &str, content_type: Option<&str>, yp: &str, endpoint: &[(String, String)]) -> Vec<(String, String)> {
    let mut h: Vec<(String, String)> = vec![("Accept".into(), accept.into())];
    if let Some(c) = content_type {
        h.push(("Content-Type".into(), c.into()));
    }
    h.extend(
        [
            ("Authorization", format!("Bearer {bearer}")),
            ("User-Agent", USER_AGENT.to_string()),
            ("Origin", ORIGIN.to_string()),
            ("Referer", format!("{ORIGIN}/")),
            ("X-BAMSDK-Platform-Id", DEVICE_FAMILY.to_string()),
            ("X-BAMSDK-Platform", PLATFORM.to_string()),
        ]
        .map(|(k, v)| (k.to_string(), v)),
    );
    if let Some(c) = client {
        h.push(("X-BAMSDK-Client-ID".into(), c.client_id.clone()));
    }
    h.push(("X-BAMSDK-Version".into(), SDK_VERSION.into()));
    if let Some(c) = client {
        h.push(("X-Application-Version".into(), c.app_version.clone()));
    }
    h.extend(
        [
            ("X-DSS-Edge-Accept", "vnd.dss.edge+json; version=2".to_string()),
            ("X-Request-ID", crate::disney_play::new_uuid()),
            ("X-Request-Yp-Id", yp.to_string()),
        ]
        .map(|(k, v)| (k.to_string(), v)),
    );
    for (k, v) in endpoint {
        let v = v.replace("{apiKey}", bearer).replace("{accessToken}", bearer).replace("{platformId}", DEVICE_FAMILY);
        if v.contains('{') {
            continue;
        }
        h.retain(|(n, _)| !n.eq_ignore_ascii_case(k));
        h.push((k.clone(), v));
    }
    h
}

fn get(http: &dyn Http, url: &str, what: &str) -> Result<String> {
    let req = Req {
        method: "GET",
        url: url.into(),
        headers: vec![("User-Agent".into(), USER_AGENT.into()), ("Accept-Language".into(), "en-US".into())],
        body: None,
    };
    let r = http.send(&req)?;
    match r.status {
        200 => Ok(r.body),
        403 | 429 => Err(DisneyError::NeedsWebLogin.into()),
        s => Err(DisneyError::Http { op: what.into(), status: s }.into()),
    }
}

/// One diagnostic line for a GraphQL response. Names and statuses only: the operation, the HTTP
/// status, the service error code, the field names of `errors[0]` and `errors[0].extensions`,
/// whether the response has `extensions.sdk.token` (with its `accessTokenType` and whether it is
/// the token that was sent), whether the response has an `x-request-id` header, and for `check`
/// the `operations` names. No email,
/// password, token, grant, API key or session value.
pub fn debug_line(op: &str, status: u16, v: Option<&Value>, sent: &Secret, request_id: Option<bool>) -> String {
    let yes_no = |b: bool| if b { "yes" } else { "no" };
    let mut line = debug_error_line(op, status, v);
    match v.and_then(|v| v.pointer("/extensions/sdk/token")) {
        Some(t) => {
            let same = t.get("accessToken").and_then(Value::as_str) == Some(sent.expose());
            line += &format!(" token=yes token_type={} token_same={}", word(t.get("accessTokenType")), yes_no(same));
        }
        None => line += " token=no",
    }
    line += &format!(" x-request-id={}", request_id.map_or("unknown", yes_no));
    if op == "check" {
        // Operation names the service defines (`Login`, `OTP` ...); each one as a service word.
        let ops = v.and_then(|v| v.pointer("/data/check/operations")).and_then(Value::as_array);
        let ops = match ops {
            Some(a) if !a.is_empty() => a.iter().map(|o| word(Some(o))).collect::<Vec<_>>().join(","),
            _ => "-".into(),
        };
        line += &format!(" operations={ops}");
    }
    line
}

/// A service word only: letters, digits and `. - _`; anything else is not printed.
fn word(x: Option<&Value>) -> String {
    match x.and_then(Value::as_str) {
        Some(s) if !s.is_empty() && s.len() <= 80 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b)) => s.to_string(),
        Some(_) => "?".into(),
        None => "-".into(),
    }
}

/// The field names of an object, comma separated; `-` for none.
fn names(x: Option<&Value>) -> String {
    match x.and_then(Value::as_object) {
        Some(m) if !m.is_empty() => m.keys().map(String::as_str).collect::<Vec<_>>().join(","),
        _ => "-".into(),
    }
}

/// The first part of `debug_line`, also the diagnostic line of a playback request
/// (`disney_play`): the operation, the HTTP status, the service error code and the field names
/// of `errors[0]` and `errors[0].extensions`. No value other than the error code.
pub fn debug_error_line(op: &str, status: u16, v: Option<&Value>) -> String {
    let err = v.and_then(|v| v.pointer("/errors/0"));
    format!(
        "[disney debug] op={op} status={status} error={} error_fields={} error_ext_fields={}",
        word(err.and_then(|e| e.pointer("/extensions/code"))),
        names(err),
        names(err.and_then(|e| e.get("extensions"))),
    )
}

/// Replace a `Service` error with `code` by `to`.
fn map_code(e: anyhow::Error, code: &str, to: DisneyError) -> anyhow::Error {
    match e.downcast_ref::<DisneyError>() {
        Some(DisneyError::Service { code: c, .. }) if c == code => to.into(),
        _ => e,
    }
}

/// The error of a failed refresh. Login expired: an HTTP 4xx status other than 429, or a
/// GraphQL error whose code is an authentication error (`is_auth_code`). A bot check stays
/// `NeedsWebLogin`. Everything else (429, 5xx, another GraphQL error, a network failure) is
/// `Unavailable`: the login data stays as it is. 429 is a rate limit (TD-DSN-PLAY-NITS, PR #155 review nit 3).
fn refresh_error(e: anyhow::Error) -> anyhow::Error {
    match e.downcast_ref::<DisneyError>() {
        Some(DisneyError::Http { status: 429, .. }) => DisneyError::Unavailable,
        Some(DisneyError::Http { status: 400..=499, .. }) => DisneyError::LoginExpired,
        Some(DisneyError::Service { code, .. }) if is_auth_code(code) => DisneyError::LoginExpired,
        Some(DisneyError::NeedsWebLogin) => DisneyError::NeedsWebLogin,
        _ => DisneyError::Unavailable,
    }
    .into()
}

/// GraphQL error codes that mean the token or the login is not valid.
fn is_auth_code(code: &str) -> bool {
    let c = code.to_ascii_lowercase();
    ["token", "auth", "unauthorized", "forbidden", "credential", "grant", "login", "session"].iter().any(|w| c.contains(w))
}

/// True for a service answer that the access token is no longer valid.
fn is_auth_failure(e: &anyhow::Error) -> bool {
    match e.downcast_ref::<DisneyError>() {
        Some(DisneyError::Http { status: 401, .. }) => true,
        Some(DisneyError::Service { code, .. }) => {
            let c = code.to_ascii_lowercase();
            c.contains("unauthorized") || c.contains("token") && (c.contains("expired") || c.contains("invalid"))
        }
        _ => false,
    }
}

// ---------------------------------------------------------------- session (REQ-DSN-031)

/// Logged-in session: the tokens from the login data file, refreshed when needed.
pub struct Session<'a> {
    api: Api<'a>,
    path: PathBuf,
    tokens: Tokens,
    /// Some: an `identity` login.
    identity: Option<Identity>,
}

impl<'a> Session<'a> {
    /// Read the login data file. Missing: `LoginExpired`.
    pub fn open(api: Api<'a>, path: &Path) -> Result<Session<'a>> {
        let (tokens, identity) = load_login(path)?;
        Ok(Session { api, path: path.to_path_buf(), tokens, identity })
    }

    /// Refresh, then overwrite the login data file with the new tokens.
    fn renew(&mut self) -> Result<()> {
        let (t, identity) = match self.identity {
            Some(_) => {
                let g = self.api.identity_refresh(&self.tokens)?;
                (g.tokens, Some(g.identity))
            }
            None => (self.api.refresh(&self.tokens.refresh)?, None),
        };
        save_login(&self.path, &t, identity)?;
        self.tokens = t;
        self.identity = identity;
        Ok(())
    }

    /// A valid access token: refreshed first when it expires within `REFRESH_MARGIN`.
    pub fn access_token(&mut self) -> Result<Secret> {
        if self.tokens.needs_refresh((self.api.now)()) {
            self.renew()?;
        }
        Ok(self.tokens.access.clone())
    }

    /// One account query. When the service refuses the access token, refresh once and send the
    /// same request again.
    pub fn query(&mut self, op: &str, query: &str, variables: Value) -> Result<Value> {
        let access = self.access_token()?;
        match self.api.query(&access, op, query, variables.clone()) {
            Err(e) if is_auth_failure(&e) => {
                self.renew()?;
                self.api.query(&self.tokens.access, op, query, variables)
            }
            r => r,
        }
    }
}

impl Session<'_> {
    /// `switchProfile` to `profile_id` (research 8.2, D1-PROFILE). With `pin`, the request has
    /// `entryPin`. The PIN is copied only into the request body (`switch_body`), and `pin` is
    /// dropped (zeroed) there; the body is zeroed when the request is dropped (`SecretReq`), after
    /// the last send. A refused access token is refreshed once and the same body sent again.
    /// On success the new profile's tokens (`extensions.sdk.token`) replace the login data file,
    /// so later catalog, playback and license requests use them. A wrong PIN is
    /// `DisneyError::WrongPin`; then, and on any other error, the login data file is unchanged.
    pub fn switch_profile(&mut self, profile_id: &str, pin: Option<crate::service::Secret>) -> Result<()> {
        const OP: &str = "switchProfile";
        let access = self.access_token()?;
        let ep = &self.api.ep.query;
        let mut req = SecretReq(Req {
            method: "POST",
            url: format!("{}?operationName={OP}", ep.href),
            headers: self.api.gql_headers(ep, &access, YP_SERVICE_ID_HOME),
            body: Some(switch_body(profile_id, pin)),
        });
        let mut r = self.api.send_limited(&req.0, &access, OP);
        if matches!(&r, Err(e) if is_auth_failure(e)) {
            self.renew()?;
            req.0.headers = self.api.gql_headers(&self.api.ep.query, &self.tokens.access, YP_SERVICE_ID_HOME);
            r = self.api.send_limited(&req.0, &self.tokens.access, OP);
        }
        drop(req);
        let v = r.map_err(|e| map_code(e, PIN_INVALID, DisneyError::WrongPin))?;
        let t = match self.identity {
            // Only the access token changes: BAM does not renew an `identity` login, so its
            // refresh token stays.
            Some(_) => {
                let t = Tokens::from_response(&v, (self.api.now)()).ok_or_else(|| anyhow!("Disney+ {OP}: no token"))?;
                Tokens { refresh: self.tokens.refresh.clone(), ..t }
            }
            None => self.api.account_tokens(&v, OP)?,
        };
        save_login(&self.path, &t, self.identity)?;
        self.tokens = t;
        Ok(())
    }
}

/// A request whose body has a secret (a profile PIN): the body bytes are zeroed on drop.
struct SecretReq(Req);

impl Drop for SecretReq {
    fn drop(&mut self) {
        if let Some(b) = self.0.body.take() {
            drop(crate::service::Secret::new(b));
        }
    }
}

/// The `switchProfile` request body. It is built in a `String` with its final capacity, so no
/// reallocation leaves a copy of the PIN in freed memory (escaping writes at most 6 bytes per
/// input byte). `pin` is dropped (zeroed) at the end. No `format!`, no `serde_json` value.
fn switch_body(profile_id: &str, pin: Option<crate::service::Secret>) -> String {
    let pin_len = pin.as_ref().map_or(0, |p| p.len());
    let mut b = String::with_capacity(switch_body_capacity(profile_id.len(), pin_len));
    b.push_str("{\"query\":");
    push_json_str(&mut b, Q_SWITCH_PROFILE);
    b.push_str(",\"operationName\":\"switchProfile\",\"variables\":{\"input\":{\"profileId\":");
    push_json_str(&mut b, profile_id);
    if let Some(p) = &pin {
        b.push_str(",\"entryPin\":");
        push_json_str(&mut b, p.expose());
    }
    b.push_str("}}}");
    b
}

/// Bytes `switch_body` can need: 6 per escaped byte, and the fixed text (under 128 bytes).
fn switch_body_capacity(id_len: usize, pin_len: usize) -> usize {
    6 * (Q_SWITCH_PROFILE.len() + id_len + pin_len) + 128
}

/// `s` as a JSON string (with the quotes), appended to `out`.
fn push_json_str(out: &mut String, s: &str) {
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

// ---------------------------------------------------------------- login (REQ-DSN-030)

/// Terminal input and messages. The real one reads the terminal; tests script it.
pub trait Prompt {
    /// Visible line (email).
    fn line(&mut self, label: &str) -> Result<String>;
    /// Hidden line (password, code).
    fn hidden(&mut self, label: &str) -> Result<Secret>;
    /// One message line on stderr.
    fn info(&mut self, msg: &str);
}

/// Terminal prompt: labels and messages on stderr; hidden input through `read_hidden` on the
/// terminal in raw mode (`tty_hidden`).
pub struct TermPrompt;

impl Prompt for TermPrompt {
    fn line(&mut self, label: &str) -> Result<String> {
        eprint!("{label}");
        let mut s = String::new();
        std::io::stdin().read_line(&mut s)?;
        Ok(s.trim().to_string())
    }
    fn hidden(&mut self, label: &str) -> Result<Secret> {
        // As typed: no `trim` (DEF-DSN-LOGIN). Only the line end is removed.
        eprint!("{label}");
        let r = tty_hidden();
        eprintln!();
        r
    }
    fn info(&mut self, msg: &str) {
        eprintln!("{msg}");
    }
}

/// `omniplay login disney`. Ctrl-C at the hidden input returns `DisneyError::Cancelled`; the
/// command exits with `CANCEL_EXIT` (130).
pub fn login() -> Result<()> {
    login_with(&NetHttp::new(), &mut TermPrompt, &login_file(), unix_now)
}

/// `omniplay login disney --from-browser` (REQ-DSN-032). Ctrl-C: as `login`.
pub fn login_from_browser() -> Result<()> {
    login_from_browser_with(&NetHttp::new(), &mut TermPrompt, &login_file(), unix_now)
}

/// True when `e` (or its cause chain) is `DisneyError::Cancelled`.
pub fn is_cancelled(e: &anyhow::Error) -> bool {
    e.chain().any(|c| c.downcast_ref::<DisneyError>() == Some(&DisneyError::Cancelled))
}

/// Read one hidden line from `r` (DEF-DSN-LOGIN2). Accepted: printable ASCII, Enter (CR or LF)
/// ends the line, Backspace (DEL or BS) removes the last character, Ctrl-U clears the line,
/// Ctrl-C returns `DisneyError::Cancelled`. End of input also ends the line.
///
/// Any other byte (ESC, another control character, a byte of a non-ASCII character) rejects the
/// line: the rest is read and dropped up to Enter or Ctrl-C, so no typed character reaches the
/// shell, then the result is `DisneyError::InputRejected`. With the kitty keyboard protocol Enter
/// and Ctrl-C can come as `ESC [ 13 u` and `ESC [ 99 ; 5 u`; these also end the dropped part.
/// No error or message has an input character, a count or a position.
pub fn read_hidden(r: &mut dyn std::io::Read) -> Result<Secret> {
    let mut line = String::new();
    let mut rejected = false;
    // After a rejected byte: the last bytes, to find a kitty-protocol Enter or Ctrl-C.
    let mut tail: Vec<u8> = Vec::new();
    let mut b = [0u8; 1];
    loop {
        if r.read(&mut b)? == 0 {
            break;
        }
        let c = b[0];
        if !rejected {
            match c {
                b'\r' | b'\n' => break,
                0x7f | 0x08 => {
                    line.pop();
                }
                0x15 => line.clear(),
                0x03 => return Err(DisneyError::Cancelled.into()),
                0x20..=0x7e => line.push(c as char),
                _ => {
                    rejected = true;
                    line.clear();
                    tail.push(c);
                }
            }
            continue;
        }
        match c {
            b'\r' | b'\n' => break,
            0x03 => return Err(DisneyError::Cancelled.into()),
            _ => {}
        }
        if tail.len() == 8 {
            tail.remove(0);
        }
        tail.push(c);
        if tail.ends_with(b"\x1b[99;5u") {
            return Err(DisneyError::Cancelled.into());
        }
        if tail.ends_with(b"\x1b[13u") || tail.ends_with(b"\x1b[13;1u") {
            break;
        }
    }
    if rejected {
        return Err(DisneyError::InputRejected.into());
    }
    Ok(Secret::new(line))
}

/// `read_hidden` on the controlling terminal in raw mode (no echo, no line editing, no signals;
/// output processing stays on). The terminal settings come back on every return, and input left
/// after a rejected or cancelled line is dropped. Without a terminal, read stdin as it is.
fn tty_hidden() -> Result<Secret> {
    let Ok(mut tty) = std::fs::File::open("/dev/tty") else {
        return read_hidden(&mut std::io::stdin().lock());
    };
    hidden_on_terminal(&mut tty)
}

/// `read_hidden` on `tty` in raw mode. When `tcgetattr` fails, stop without reading
/// (`NO_ECHO_OFF_MSG`): input with echo on would show the value (PR #165 review 1).
#[cfg(unix)]
fn hidden_on_terminal(tty: &mut std::fs::File) -> Result<Secret> {
    use std::os::fd::AsRawFd;
    let fd = tty.as_raw_fd();
    // SAFETY: `termios` is plain data; `tcgetattr` fills it for a valid open descriptor.
    let mut old: libc::termios = unsafe { std::mem::zeroed() };
    if unsafe { libc::tcgetattr(fd, &mut old) } != 0 {
        bail!(NO_ECHO_OFF_MSG);
    }
    struct Restore(i32, libc::termios);
    impl Drop for Restore {
        fn drop(&mut self) {
            // SAFETY: the descriptor is still open (the guard is dropped before the file).
            unsafe { libc::tcsetattr(self.0, libc::TCSANOW, &self.1) };
        }
    }
    let mut raw = old;
    raw.c_lflag &= !(libc::ECHO | libc::ECHONL | libc::ICANON | libc::ISIG | libc::IEXTEN);
    raw.c_iflag &= !(libc::IXON | libc::ICRNL | libc::INLCR | libc::IGNCR | libc::ISTRIP);
    raw.c_cc[libc::VMIN] = 1;
    raw.c_cc[libc::VTIME] = 0;
    // SAFETY: valid descriptor and settings.
    if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &raw) } != 0 {
        bail!("Disney+: cannot set the terminal for hidden input");
    }
    let guard = Restore(fd, old);
    let r = read_hidden(tty);
    if r.is_err() {
        // SAFETY: valid descriptor.
        unsafe { libc::tcflush(fd, libc::TCIFLUSH) };
    }
    drop(guard);
    r
}

/// Windows: build only (PUB-REPO).
#[cfg(not(unix))]
fn hidden_on_terminal(_tty: &mut std::fs::File) -> Result<Secret> {
    bail!("此平台不支援")
}

/// The login flow (research 1.3) with a given transport, prompt, file and clock.
pub fn login_with(http: &dyn Http, p: &mut dyn Prompt, path: &Path, now: fn() -> u64) -> Result<()> {
    p.info("Disney+ login. Input of the password and the code is hidden.");
    let email = p.line("Email: ")?;
    if email.is_empty() || !email.contains('@') {
        bail!("Disney+: enter an email address");
    }
    let api = Api::connect_with_clock(http, now)?;
    login_api(&api, p, &email, path)
}

/// The login flow after the email: device token, `check`, password or code, login data file.
/// One current token goes through the steps; each response with a token replaces it.
pub fn login_api(api: &Api, p: &mut dyn Prompt, email: &str, path: &Path) -> Result<()> {
    let mut token = api.device_token()?;
    let tokens = match api.check(&mut token, email)?.as_str() {
        "Login" => {
            p.info(IME_HINT);
            let pw = p.hidden("Password: ")?;
            if pw.expose().is_empty() {
                bail!("Disney+: the password is empty");
            }
            if pw.expose().trim() != pw.expose() {
                p.info("密碼前後有空白，照原樣送出。");
            }
            api.login_password(&mut token, email, &pw)?
        }
        "OTP" => {
            api.request_otp(&mut token, email)?;
            p.info("Disney+ sent a 6-digit code to your email.");
            let code = Secret::new(p.hidden("Code: ")?.expose().trim());
            if code.expose().len() != 6 || !code.expose().bytes().all(|b| b.is_ascii_digit()) {
                bail!("Disney+: the code has 6 digits");
            }
            api.login_otp(&mut token, email, &code)?
        }
        "Register" | "RegisterAccount" => return Err(DisneyError::NoAccount.into()),
        other => bail!("Disney+ check: unsupported next step {other:?}"),
    };
    save_tokens(path, &tokens)?;
    p.info(&format!("OK: logged in. Login data saved to {} (mode 600).", path.display()));
    Ok(())
}

/// `--from-browser` input: spaces and one pair of `"` or `'` at the ends removed (a value copied
/// from the Application tab or the Console can have quotes). Empty or starting with `{` (the whole
/// JSON): refused, nothing is sent (triage 8.5). Any other character outside `token_char` is
/// refused before a request too (TD-DSN-LOGIN-INPUT); the message names no character.
pub fn clean_refresh_token(input: &Secret) -> Result<Secret> {
    let mut t = input.expose().trim();
    for q in ['"', '\''] {
        if t.len() >= 2 && t.starts_with(q) && t.ends_with(q) {
            t = t[1..t.len() - 1].trim();
            break;
        }
    }
    if t.is_empty() {
        bail!(TOKEN_EMPTY_MSG);
    }
    if t.starts_with('{') {
        bail!(TOKEN_JSON_MSG);
    }
    if !t.chars().all(token_char) {
        bail!(TOKEN_CHARS_MSG);
    }
    Ok(Secret::new(t))
}

/// A character a web SDK refresh token can have. Assumed set (lead decision, TD-DSN-LOGIN-INPUT):
/// the token is JWT-like, base64url parts joined by `.`; `+`, `/`, `=` (standard base64) and `~`
/// are allowed as a margin.
fn token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+' | '/' | '=' | '~')
}

/// The `--from-browser` flow with a given transport, prompt, file and clock: hidden input,
/// `clean_refresh_token`, then 1 `identity_grant`. The login data file is written only for an
/// `Account` token. A failure keeps the cause (HTTP status).
pub fn login_from_browser_with(http: &dyn Http, p: &mut dyn Prompt, path: &Path, now: fn() -> u64) -> Result<()> {
    p.info("Disney+ login from the browser. Paste the refresh_token value. Input is hidden.");
    let refresh = clean_refresh_token(&p.hidden("Refresh token: ")?)?;
    let account = |t: Option<&str>| match t {
        Some("Account") => Ok(()),
        _ => Err(DisneyError::BrowserNotLoggedIn),
    };
    let mut status = None;
    let g = identity_grant(http, &refresh, None, now(), expiry_cap(), &mut status, account).map_err(|e| match e.downcast_ref::<DisneyError>() {
        Some(DisneyError::BrowserNotLoggedIn) => e,
        _ => e.context(TOKEN_REFUSED_MSG),
    })?;
    save_login(path, &g.tokens, Some(g.identity))?;
    p.info(&format!("OK: logged in. Login data saved to {} (mode 600).", path.display()));
    Ok(())
}

// ---------------------------------------------------------------- tests

/// DEF-DSN-IDENTITY-REFRESH: login and renewal at `IDENTITY_TOKEN_URL`. Fake answers, temporary
/// files, no network; every platform.
#[cfg(test)]
mod identity_tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;

    const OLD_ACCESS: &str = "FAKE-ID-ACCESS-1";
    const OLD_REFRESH: &str = "FAKE-ID-REFRESH-1";
    const NEW_ACCESS: &str = "FAKE-ID-ACCESS-2";
    const NEW_REFRESH: &str = "FAKE-ID-REFRESH-2";
    const NOW: u64 = 1_800_000_000;

    fn now() -> u64 {
        NOW
    }

    /// Answers in order (`None`: network failure); keeps the requests.
    #[derive(Default)]
    struct Script {
        answers: RefCell<VecDeque<Option<(u16, String)>>>,
        seen: RefCell<Vec<Req>>,
    }

    impl Script {
        fn new(answers: Vec<Option<(u16, Value)>>) -> Self {
            Script { answers: RefCell::new(answers.into_iter().map(|a| a.map(|(s, v)| (s, v.to_string()))).collect()), ..Default::default() }
        }
    }

    impl Http for Script {
        fn send(&self, req: &Req) -> Result<Resp> {
            self.seen.borrow_mut().push(Req { method: req.method, url: req.url.clone(), headers: req.headers.clone(), body: req.body.clone() });
            match self.answers.borrow_mut().pop_front().expect("unexpected request") {
                Some((status, body)) => Ok(Resp { status, body }),
                None => bail!("Disney+ request failed: connection refused"),
            }
        }
    }

    fn api<'a>(http: &'a Script, lines: &'a RefCell<Vec<String>>) -> Api<'a> {
        let ep = |href: &str| Endpoint { href: href.into(), headers: vec![] };
        let web = WebClient { client_id: "c".into(), app_version: "1".into(), api_key: Secret::new("FAKE-ID-APIKEY") };
        let endpoints = Endpoints { register: ep("https://api.test/r"), exchange: ep("https://api.test/e"), refresh: ep("https://api.test/bam-refresh"), query: ep("https://api.test/q") };
        Api::from_parts(http, web, endpoints, now).with_log(|l| lines.borrow_mut().push(l.to_string()))
    }

    fn answer(kind: &str) -> Value {
        json!({"access_token": NEW_ACCESS, "refresh_token": NEW_REFRESH, "expires_in": 3600, "refresh_expires_in": 86400, "access_token_type": kind})
    }

    /// A login data file in its own directory.
    fn file(name: &str, expires_at: u64, identity: bool) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("omniplay-disney-identity-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join(LOGIN_FILE);
        let t = Tokens { access: Secret::new(OLD_ACCESS), refresh: Secret::new(OLD_REFRESH), expires_at };
        save_login(&path, &t, identity.then_some(Identity { refresh_expires_at: Some(NOW + 100) })).unwrap();
        path
    }

    fn remove(path: &Path) {
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    fn form(req: &Req) -> Vec<(String, String)> {
        url::form_urlencoded::parse(req.body.as_deref().unwrap().as_bytes()).into_owned().collect()
    }

    fn fields(refresh: &str) -> Vec<(String, String)> {
        [("grant_type", "refresh_token"), ("client_id", "DTCI-DISNEYPLUS.WEB"), ("refresh_token", refresh)].map(|(k, v)| (k.to_string(), v.to_string())).to_vec()
    }

    #[test]
    fn renewal_request_and_new_values() {
        // 60 seconds left: renewed. 61: not.
        let path = file("renew", NOW + 61, true);
        let (http, lines) = (Script::default(), RefCell::new(vec![]));
        assert_eq!(Session::open(api(&http, &lines), &path).unwrap().access_token().unwrap().expose(), OLD_ACCESS);
        assert!(http.seen.borrow().is_empty());

        let path = file("renew", NOW + 60, true);
        let http = Script::new(vec![Some((200, answer("Account")))]);
        assert_eq!(Session::open(api(&http, &lines), &path).unwrap().access_token().unwrap().expose(), NEW_ACCESS);
        let seen = http.seen.borrow();
        assert_eq!(seen.len(), 1);
        assert_eq!((seen[0].method, seen[0].url.as_str()), ("POST", "https://login.disney.com/token"));
        assert_eq!(form(&seen[0]), fields(OLD_REFRESH));
        assert_eq!(seen[0].header("Content-Type"), Some("application/x-www-form-urlencoded"));
        assert_eq!(seen[0].header("Accept"), Some("application/json"));
        assert_eq!(seen[0].header("Authorization"), Some(format!("Bearer {OLD_ACCESS}").as_str()));
        assert_eq!(seen[0].header("X-Disney-Identity-Operation"), Some("refreshToken"));
        assert_eq!(seen[0].header("User-Agent"), Some(USER_AGENT));
        let (t, identity) = load_login(&path).unwrap();
        assert_eq!((t.access.expose(), t.refresh.expose(), t.expires_at), (NEW_ACCESS, NEW_REFRESH, NOW + 3600));
        assert_eq!(identity, Some(Identity { refresh_expires_at: Some(NOW + 86400) }));
        assert_eq!(*lines.borrow(), ["[disney] refresh source=identity status=200"]);
        remove(&path);
    }

    #[test]
    fn renewal_failures() {
        let body = || json!({"error": "invalid_grant", "error_description": OLD_REFRESH});
        let cases = [
            (Some((400, body())), DisneyError::LoginExpired, "400"),
            (Some((401, body())), DisneyError::LoginExpired, "401"),
            (Some((403, body())), DisneyError::LoginExpired, "403"),
            (Some((429, body())), DisneyError::Unavailable, "429"),
            (Some((500, body())), DisneyError::Unavailable, "500"),
            (Some((503, body())), DisneyError::Unavailable, "503"),
            (None, DisneyError::Unavailable, "-"),
            (Some((200, answer("Device"))), DisneyError::LoginExpired, "200"),
            (Some((200, json!({}))), DisneyError::LoginExpired, "200"),
        ];
        for (reply, want, status) in cases {
            let path = file("fail", NOW, true);
            let before = std::fs::read(&path).unwrap();
            let (http, lines) = (Script::new(vec![reply]), RefCell::new(vec![]));
            let e = Session::open(api(&http, &lines), &path).unwrap().access_token().unwrap_err();
            assert_eq!(e.downcast_ref::<DisneyError>(), Some(&want), "{status}");
            assert_eq!(*lines.borrow(), [format!("[disney] refresh source=identity status={status}")]);
            assert!(std::fs::read(&path).unwrap() == before, "login data file changed: {status}");
            remove(&path);
        }
    }

    /// The access token is the BAM `Authorization`; a 401 there renews at the identity endpoint.
    /// `switchProfile` changes the access token only: the identity refresh token stays.
    #[test]
    fn bam_requests_use_the_identity_token() {
        let path = file("bam", NOW + 3600, true);
        let switched = json!({"data": {}, "extensions": {"sdk": {"token": {"accessToken": "FAKE-BAM-ACCESS", "refreshToken": "FAKE-BAM-REFRESH", "expiresIn": 3600}}}});
        let http = Script::new(vec![Some((401, json!({}))), Some((200, answer("Account"))), Some((200, json!({"data": {}}))), Some((200, switched))]);
        let lines = RefCell::new(vec![]);
        let mut s = Session::open(api(&http, &lines), &path).unwrap();
        s.query("me", "q", json!({})).unwrap();
        s.switch_profile("FAKEPRF-ID", None).unwrap();
        let seen = http.seen.borrow();
        let auth: Vec<_> = seen.iter().map(|r| r.header("Authorization").unwrap().to_string()).collect();
        assert_eq!(auth, [OLD_ACCESS, OLD_ACCESS, NEW_ACCESS, NEW_ACCESS].map(|t| format!("Bearer {t}")));
        assert_eq!(seen[1].url, IDENTITY_TOKEN_URL);
        let (t, identity) = load_login(&path).unwrap();
        assert_eq!((t.access.expose(), t.refresh.expose()), ("FAKE-BAM-ACCESS", NEW_REFRESH));
        assert!(identity.is_some());
        remove(&path);
    }

    /// A login data file without `source` is renewed by BAM and stays without it.
    #[test]
    fn old_file_stays_bam() {
        let path = file("bam-file", NOW, false);
        let token = json!({"extensions": {"sdk": {"token": {"accessToken": NEW_ACCESS, "refreshToken": NEW_REFRESH, "expiresIn": 3600}}}});
        let (http, lines) = (Script::new(vec![Some((200, token))]), RefCell::new(vec![]));
        Session::open(api(&http, &lines), &path).unwrap().access_token().unwrap();
        assert!(http.seen.borrow()[0].url.starts_with("https://api.test/bam-refresh"));
        assert_eq!(load_login(&path).unwrap().1, None);
        assert!(lines.borrow().is_empty());
        remove(&path);
    }

    /// `--from-browser`: 1 request without `Authorization`; only an `Account` token is saved.
    #[test]
    fn from_browser_uses_the_identity_endpoint() {
        struct Paste;
        impl Prompt for Paste {
            fn line(&mut self, _: &str) -> Result<String> {
                unreachable!()
            }
            fn hidden(&mut self, _: &str) -> Result<Secret> {
                Ok(Secret::new(OLD_REFRESH))
            }
            fn info(&mut self, _: &str) {}
        }
        let path = std::env::temp_dir().join(format!("omniplay-disney-identity-{}-browser", std::process::id())).join(LOGIN_FILE);
        for kind in ["Device", "Account"] {
            let http = Script::new(vec![Some((200, answer(kind)))]);
            let r = login_from_browser_with(&http, &mut Paste, &path, now);
            let seen = http.seen.borrow();
            assert_eq!(seen.len(), 1);
            assert_eq!(seen[0].url, IDENTITY_TOKEN_URL);
            assert_eq!(form(&seen[0]), fields(OLD_REFRESH));
            assert_eq!(seen[0].header("Authorization"), None);
            assert_eq!(seen[0].header("X-Disney-Identity-Operation"), Some("refreshToken"));
            if kind == "Device" {
                assert_eq!(r.unwrap_err().downcast_ref::<DisneyError>(), Some(&DisneyError::BrowserNotLoggedIn));
                assert!(!path.exists());
            } else {
                r.unwrap();
            }
        }
        let (t, identity) = load_login(&path).unwrap();
        assert_eq!((t.access.expose(), t.refresh.expose(), t.expires_at), (NEW_ACCESS, NEW_REFRESH, NOW + 3600));
        assert_eq!(identity, Some(Identity { refresh_expires_at: Some(NOW + 86400) }));
        remove(&path);
    }

    /// `EXPIRES_IN_ENV` shortens the life of the access token, never lengthens it.
    #[test]
    fn test_expiry_cap() {
        for (cap, want) in [(None, 3600), (Some(90), 90), (Some(9999), 3600)] {
            let http = Script::new(vec![Some((200, answer("Account")))]);
            let g = identity_grant(&http, &Secret::new(OLD_REFRESH), None, NOW, cap, &mut None, |_| Ok(())).unwrap();
            assert_eq!(g.tokens.expires_at, NOW + want);
        }
    }
}

/// TD-DSN-REFRESH-LOG: the line of a failed refresh. No file and no network, so every platform.
#[cfg(test)]
mod refresh_log_tests {
    use super::*;
    use std::cell::RefCell;

    const API_KEY: &str = "FAKE-APIKEY-LOG";
    const SENT: &str = "FAKE-REFRESH-TOKEN-SENT";
    const GOT: &str = "FAKE-ACCESS-TOKEN-GOT";

    /// 1 scripted answer; `None` is a network failure.
    struct One(Option<(u16, String)>);

    impl Http for One {
        fn send(&self, _: &Req) -> Result<Resp> {
            match &self.0 {
                Some((status, body)) => Ok(Resp { status: *status, body: body.clone() }),
                None => bail!("Disney+ request failed: connection refused"),
            }
        }
    }

    fn now() -> u64 {
        1_800_000_000
    }

    /// Refresh against `answer`: the result and the logged lines.
    fn run(answer: Option<(u16, String)>) -> (Result<Tokens>, Vec<String>) {
        let http = One(answer);
        let ep = || Endpoint { href: "https://api.test/graph".into(), headers: vec![] };
        let web = WebClient { client_id: "c".into(), app_version: "1".into(), api_key: Secret::new(API_KEY) };
        let endpoints = Endpoints { register: ep(), exchange: ep(), refresh: ep(), query: ep() };
        let lines = RefCell::new(Vec::new());
        let r = Api::from_parts(&http, web, endpoints, now)
            .with_log(|l| lines.borrow_mut().push(l.to_string()))
            .refresh(&Secret::new(SENT));
        let lines = lines.into_inner();
        for l in &lines {
            assert!(!l.contains(SENT) && !l.contains(GOT) && !l.contains(API_KEY) && !l.contains('\n'), "{l}");
        }
        (r, lines)
    }

    fn error_body(code: &str) -> String {
        json!({"errors": [{"message": SENT, "extensions": {"code": code}}]}).to_string()
    }

    fn check(answer: Option<(u16, String)>, line: &str, want: DisneyError) {
        let (r, lines) = run(answer);
        assert_eq!(lines, [format!("[disney] refresh failed: {line}")]);
        assert_eq!(r.unwrap_err().downcast_ref::<DisneyError>(), Some(&want), "{line}");
    }

    #[test]
    fn refused_by_the_service() {
        let code = "token.service.invalid.grant";
        check(Some((200, error_body(code))), "http=200 code=token.service.invalid.grant kind=服務拒絕", DisneyError::LoginExpired);
        check(Some((400, error_body(code))), "http=400 code=token.service.invalid.grant kind=服務拒絕", DisneyError::LoginExpired);
        check(Some((401, "{}".into())), "http=401 code=- kind=服務拒絕", DisneyError::LoginExpired);
        check(Some((429, error_body("rate-limited"))), "http=429 code=rate-limited kind=服務拒絕", DisneyError::Unavailable);
        check(Some((503, "<html>".into())), "http=503 code=- kind=服務拒絕", DisneyError::Unavailable);
        check(Some((403, "<html>".into())), "http=403 code=- kind=服務拒絕", DisneyError::NeedsWebLogin);
        // A code that is not a service word is not printed.
        check(Some((400, error_body(&format!("bad {SENT}")))), "http=400 code=? kind=服務拒絕", DisneyError::LoginExpired);
    }

    #[test]
    fn network_failure() {
        check(None, "http=- code=- kind=網路", DisneyError::Unavailable);
    }

    #[test]
    fn response_not_understood() {
        check(Some((200, format!("<html>{SENT}"))), "http=200 code=- kind=解析", DisneyError::Unavailable);
        // JSON without a token, and a token without a refresh token.
        check(Some((200, "{}".into())), "http=200 code=- kind=解析", DisneyError::LoginExpired);
        let body = json!({"extensions": {"sdk": {"token": {"accessToken": GOT}}}}).to_string();
        check(Some((200, body)), "http=200 code=- kind=解析", DisneyError::LoginExpired);
    }

    #[test]
    fn success_logs_nothing() {
        let body = json!({"extensions": {"sdk": {"token": {"accessToken": GOT, "refreshToken": "FAKE-NEXT"}}}}).to_string();
        let (r, lines) = run(Some((200, body)));
        assert_eq!(r.unwrap().access.expose(), GOT);
        assert!(lines.is_empty(), "{lines:?}");
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::os::unix::fs::PermissionsExt;

    // Fake values. Tests search every output for them.
    const API_KEY: &str = "FAKE-APIKEY-7f3a";
    const DEV_TOKEN: &str = "FAKE-DEVICE-TOKEN-11";
    const ACCESS: &str = "FAKE-ACCESS-TOKEN-22";
    const REFRESH: &str = "FAKE-REFRESH-TOKEN-33";
    const ACCESS2: &str = "FAKE-ACCESS-TOKEN-44";
    const REFRESH2: &str = "FAKE-REFRESH-TOKEN-55";
    const PASSWORD: &str = "FAKE-PASSWORD-66";
    const CODE: &str = "123456";
    const GRANT: &str = "FAKE-DEVICE-GRANT-77";
    const DEV_TOKEN2: &str = "FAKE-DEVICE-TOKEN-88";
    const DEV_TOKEN3: &str = "FAKE-DEVICE-TOKEN-99";
    const EMAIL: &str = "fake-user-5d1@example.com";
    const BROWSER_REFRESH: &str = "FAKE-BROWSER-REFRESH-12";
    const NOW: u64 = 1_800_000_000;
    const SECRETS: &[&str] = &[API_KEY, DEV_TOKEN, ACCESS, REFRESH, ACCESS2, REFRESH2, PASSWORD, GRANT, DEV_TOKEN2, DEV_TOKEN3, EMAIL, BROWSER_REFRESH];

    fn now() -> u64 {
        NOW
    }

    fn login_page() -> String {
        format!(
            r#"<html><script id="__NEXT_DATA__">{{"x":1,"sdk":{{"clientId":"disney-svod-test","clientApiKey":"{API_KEY}","environment":"prod","application":{{"name":"D","id":"d","version":"1.1.2"}}}},"y":2}}</script>"#
        )
    }

    /// Endpoints with the `headers` of the real SDK configuration (2026-12-15).
    fn config() -> String {
        let ep = |h: &str, key: &str| {
            json!({"href": h, "method": "POST", "templated": false, "headers": {
                "Accept": "application/json",
                "Authorization": format!("Bearer {{{key}}}"),
                "Content-Type": "application/json",
                "X-BAMSDK-Platform-Id": "{platformId}",
            }})
        };
        let mut refresh = ep("https://api.test/graph/v1/device/graphql", "apiKey");
        refresh["headers"]["X-Disney-Identity-Operation"] = json!("refreshToken");
        json!({"services": {"orchestration": {"client": {"endpoints": {
            "registerDevice": ep("https://api.test/graph/v1/device/graphql", "apiKey"),
            "exchangeDeviceGrantForAccessToken": ep("https://api.test/graph/v1/device/graphql", "apiKey"),
            "refreshToken": refresh,
            "query": ep("https://api.test/v1/public/graphql", "accessToken"),
        }}}}})
        .to_string()
    }

    fn token(access: &str, refresh: &str, expires: u64) -> Value {
        json!({"sdk": {"token": {"accessToken": access, "refreshToken": refresh, "expiresIn": expires, "accessTokenType": "Account"}}})
    }

    fn device_tok(access: &str) -> Value {
        json!({"sdk": {"token": {"accessToken": access, "refreshToken": "dev-refresh", "expiresIn": 14400, "accessTokenType": "Device"}}})
    }

    /// Recorded request (the fake keeps the values to check them, never prints them).
    struct Seen {
        url: String,
        op: String,
        auth: String,
        ua: String,
        body: String,
        request_id: String,
        yp: String,
        identity_op: String,
        platform_id: String,
        cookie: Option<String>,
    }

    /// Fake transport: GETs answer the page and the config; POSTs answer from a script keyed by
    /// operation name, in order.
    struct Fake {
        script: RefCell<VecDeque<(&'static str, u16, String)>>,
        seen: RefCell<Vec<Seen>>,
    }

    impl Fake {
        fn new(script: Vec<(&'static str, u16, Value)>) -> Self {
            Fake {
                script: RefCell::new(script.into_iter().map(|(o, s, v)| (o, s, v.to_string())).collect()),
                seen: RefCell::new(vec![]),
            }
        }
        fn ops(&self) -> Vec<String> {
            self.seen.borrow().iter().map(|s| s.op.clone()).collect()
        }
    }

    impl Http for Fake {
        fn send(&self, req: &Req) -> Result<Resp> {
            let op = req.url.split("operationName=").nth(1).unwrap_or("").to_string();
            self.seen.borrow_mut().push(Seen {
                url: req.url.clone(),
                op: op.clone(),
                auth: req.header("Authorization").unwrap_or("").into(),
                ua: req.header("User-Agent").unwrap_or("").into(),
                body: req.body.clone().unwrap_or_default(),
                request_id: req.header("X-Request-ID").unwrap_or("").into(),
                yp: req.header("X-Request-Yp-Id").unwrap_or("").into(),
                identity_op: req.header("X-Disney-Identity-Operation").unwrap_or("").into(),
                platform_id: req.header("X-BAMSDK-Platform-Id").unwrap_or("").into(),
                cookie: req.header("Cookie").map(str::to_string),
            });
            if req.method == "GET" {
                let body = if req.url == LOGIN_PAGE { login_page() } else { config() };
                return Ok(Resp { status: 200, body });
            }
            let (want, status, body) = self.script.borrow_mut().pop_front().unwrap_or(("", 500, String::new()));
            assert_eq!(op, want, "unexpected request order");
            Ok(Resp { status, body })
        }
    }

    /// Scripted prompt: records every visible message.
    struct Script {
        email: String,
        hidden: VecDeque<String>,
        out: Vec<String>,
    }

    impl Script {
        fn new(email: &str, hidden: &[&str]) -> Self {
            Script { email: email.into(), hidden: hidden.iter().map(|s| s.to_string()).collect(), out: vec![] }
        }
    }

    impl Prompt for Script {
        fn line(&mut self, label: &str) -> Result<String> {
            self.out.push(label.into());
            Ok(self.email.clone())
        }
        fn hidden(&mut self, label: &str) -> Result<Secret> {
            self.out.push(label.into());
            Ok(Secret::new(self.hidden.pop_front().expect("no scripted input")))
        }
        fn info(&mut self, msg: &str) {
            self.out.push(msg.into());
        }
    }

    /// Prompt whose hidden input goes through `read_hidden` from scripted key bytes.
    struct Keys {
        keys: VecDeque<Vec<u8>>,
        out: Vec<String>,
    }

    impl Keys {
        fn new(keys: &[&[u8]]) -> Self {
            Keys { keys: keys.iter().map(|k| k.to_vec()).collect(), out: vec![] }
        }
    }

    impl Prompt for Keys {
        fn line(&mut self, label: &str) -> Result<String> {
            self.out.push(label.into());
            Ok(EMAIL.into())
        }
        fn hidden(&mut self, label: &str) -> Result<Secret> {
            self.out.push(label.into());
            read_hidden(&mut std::io::Cursor::new(self.keys.pop_front().expect("no scripted keys")))
        }
        fn info(&mut self, msg: &str) {
            self.out.push(msg.into());
        }
    }

    fn assert_no_secret(texts: &[String]) {
        for t in texts {
            for s in SECRETS.iter().chain([&CODE]) {
                assert!(!t.contains(s), "secret value in output: {t}");
            }
            assert!(!t.contains("eyJ") && !t.contains("Bearer "), "token-like text in output: {t}");
        }
    }

    fn tmp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("omniplay-disney-auth-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn mode(p: &Path) -> u32 {
        std::fs::metadata(p).unwrap().permissions().mode() & 0o777
    }

    /// `registerDevice` as the live check saw it (2026-12-15): a device token and a device grant.
    /// The web client then sends `exchangeDeviceGrantForAccessToken` (`docs/qa/D0.md` T1), whose
    /// token is used next.
    fn device_ok() -> Vec<(&'static str, u16, Value)> {
        let grant = json!({"grantType": "device", "assertion": GRANT});
        let mut ext = device_tok(DEV_TOKEN);
        ext["sdk"]["grant"] = json!({"device": grant});
        vec![
            ("registerDevice", 200, json!({"data": {"registerDevice": {"grant": grant}}, "extensions": ext})),
            ("exchangeDeviceGrantForAccessToken", 200, json!({"data": {"exchangeDeviceGrantForAccessToken": {"accepted": true}}, "extensions": device_tok(DEV_TOKEN2)})),
        ]
    }

    /// DEF-DSN-LOGIN 5.1: a grant in `registerDevice` -> 1 `exchangeDeviceGrantForAccessToken`
    /// with the API key; the device token is the exchange token.
    #[test]
    fn device_token_exchanges_the_grant() {
        let http = Fake::new(device_ok());
        let t = api(&http).device_token().unwrap();
        assert_eq!(t.expose(), DEV_TOKEN2);
        assert_eq!(http.ops(), ["registerDevice", "exchangeDeviceGrantForAccessToken"]);
        let seen = http.seen.borrow();
        assert_eq!(seen[1].auth, format!("Bearer {API_KEY}"));
        assert!(seen[1].body.contains(GRANT));
    }

    /// DEF-DSN-LOGIN 5.1: `check` answers with a new token -> `login` uses it.
    #[test]
    fn check_token_replaces_the_current_token() {
        let mut s = device_ok();
        s.push(("check", 200, json!({"data": {"check": {"nextOperation": "Login"}}, "extensions": device_tok(DEV_TOKEN3)})));
        s.push(("login", 200, json!({"data": {"login": {"actionGrant": "g"}}, "extensions": token(ACCESS, REFRESH, 14400)})));
        let http = Fake::new(s);
        let dir = tmp();
        login_with(&http, &mut Script::new(EMAIL, &[PASSWORD]), &dir.join(LOGIN_FILE), now).unwrap();
        let seen = http.seen.borrow();
        assert_eq!(seen[4].op, "check");
        assert_eq!(seen[4].auth, format!("Bearer {DEV_TOKEN2}"));
        assert_eq!(seen[5].op, "login");
        assert_eq!(seen[5].auth, format!("Bearer {DEV_TOKEN3}"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// DEF-DSN-LOGIN 5.1: the password goes out as typed; spaces at the ends give 1 hint line.
    #[test]
    fn password_sent_as_typed() {
        let typed = format!(" {PASSWORD}\t ");
        let mut s = device_ok();
        s.push(("check", 200, json!({"data": {"check": {"nextOperation": "Login"}}})));
        s.push(("login", 200, json!({"extensions": token(ACCESS, REFRESH, 14400)})));
        let http = Fake::new(s);
        let dir = tmp();
        let mut p = Script::new(EMAIL, &[&typed]);
        login_with(&http, &mut p, &dir.join(LOGIN_FILE), now).unwrap();
        let body: Value = serde_json::from_str(&http.seen.borrow()[5].body).unwrap();
        assert_eq!(body.pointer("/variables/input/password").and_then(Value::as_str), Some(typed.as_str()));
        assert_eq!(p.out.iter().filter(|m| m.as_str() == "密碼前後有空白，照原樣送出。").count(), 1);
        assert_no_secret(&p.out);

        // No spaces at the ends: no hint.
        let mut s = device_ok();
        s.push(("check", 200, json!({"data": {"check": {"nextOperation": "Login"}}})));
        s.push(("login", 200, json!({"extensions": token(ACCESS, REFRESH, 14400)})));
        let mut p = Script::new(EMAIL, &[PASSWORD]);
        login_with(&Fake::new(s), &mut p, &dir.join(LOGIN_FILE), now).unwrap();
        assert!(!p.out.iter().any(|m| m.contains("空白")));
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn hidden_of(keys: &[u8]) -> Result<Secret> {
        read_hidden(&mut std::io::Cursor::new(keys.to_vec()))
    }

    fn hidden_err(keys: &[u8]) -> DisneyError {
        hidden_of(keys).unwrap_err().downcast_ref::<DisneyError>().cloned().expect("DisneyError")
    }

    /// DEF-DSN-LOGIN2 1: printable ASCII, Enter, Backspace, Ctrl-U.
    #[test]
    fn hidden_input_editing() {
        assert_eq!(hidden_of(b"abc123\r").unwrap().expose(), "abc123");
        assert_eq!(hidden_of(b"abc123\n").unwrap().expose(), "abc123");
        assert_eq!(hidden_of(b" a b~!\r").unwrap().expose(), " a b~!");
        assert_eq!(hidden_of(b"abx\x7fc\r").unwrap().expose(), "abc");
        assert_eq!(hidden_of(b"abx\x08c\r").unwrap().expose(), "abc");
        assert_eq!(hidden_of(b"\x7f\x7fab\r").unwrap().expose(), "ab");
        assert_eq!(hidden_of(b"xyz\x15abc\r").unwrap().expose(), "abc");
        assert_eq!(hidden_of(b"\r").unwrap().expose(), "");
        // End of input ends the line (no terminal: piped input).
        assert_eq!(hidden_of(b"abc").unwrap().expose(), "abc");
        // Enter ends the line; later bytes stay unread.
        let mut c = std::io::Cursor::new(b"ab\rcd".to_vec());
        assert_eq!(read_hidden(&mut c).unwrap().expose(), "ab");
        assert_eq!(c.position(), 3);
    }

    /// DEF-DSN-LOGIN2 1: ESC sequences, other control characters, non-ASCII: rejected; the rest
    /// of the line is dropped up to Enter; Ctrl-C cancels.
    #[test]
    fn hidden_input_rejects_special_keys() {
        for keys in [
            b"ab\x1b[97;2ucd\r".as_slice(),
            "ab中cd\r".as_bytes(),
            b"ab\tcd\r",
            b"\x1bOA\r",
            b"ab\x04\r",
            b"ab\x00\r",
            b"ab\x1b",
        ] {
            assert_eq!(hidden_err(keys), DisneyError::InputRejected, "{keys:?}");
        }
        // The rest of the line up to Enter is read and dropped.
        let mut c = std::io::Cursor::new(b"ab\x1b[97;2ucd\rNEXT".to_vec());
        assert!(read_hidden(&mut c).is_err());
        assert_eq!(c.position(), 12);
        // Kitty keyboard protocol Enter ends the dropped part.
        let mut c = std::io::Cursor::new(b"\x1b[97;2uc\x1b[13uNEXT".to_vec());
        assert_eq!(read_hidden(&mut c).unwrap_err().downcast_ref::<DisneyError>(), Some(&DisneyError::InputRejected));
        assert_eq!(c.position(), 13);
        // Ctrl-C: cancelled, also after a rejected byte and as a kitty-protocol key.
        assert_eq!(hidden_err(b"ab\x03cd\r"), DisneyError::Cancelled);
        assert_eq!(hidden_err(b"a\tb\x03"), DisneyError::Cancelled);
        assert_eq!(hidden_err(b"ab\x1b[99;5u"), DisneyError::Cancelled);
        assert_eq!(format!("{}", DisneyError::Cancelled), "已取消，沒有送出。");
    }

    /// DEF-DSN-LOGIN2 1, 2: a rejected password stops the login before `login`; the message has
    /// no input character.
    #[test]
    fn rejected_password_sends_nothing() {
        let pw = PASSWORD.as_bytes();
        let cases: Vec<Vec<u8>> = vec![
            [pw, b"\x1b[97;2u", pw, b"\r"].concat(),
            [pw, "中".as_bytes(), pw, b"\r"].concat(),
            [pw, b"\t", pw, b"\r"].concat(),
        ];
        let dir = tmp();
        let path = dir.join(LOGIN_FILE);
        for keys in cases {
            let mut s = device_ok();
            s.push(("check", 200, json!({"data": {"check": {"operations": ["Login", "OTP"], "nextOperation": "Login"}}})));
            let http = Fake::new(s);
            let mut p = Keys::new(&[&keys]);
            let e = login_with(&http, &mut p, &path, now).unwrap_err();
            assert_eq!(e.downcast_ref::<DisneyError>(), Some(&DisneyError::InputRejected));
            assert_eq!(format!("{e:#}"), INPUT_REJECTED_MSG);
            assert_eq!(http.ops(), ["", "", "registerDevice", "exchangeDeviceGrantForAccessToken", "check"]);
            assert!(!http.seen.borrow().iter().any(|r| r.body.contains(PASSWORD)));
            assert!(!path.exists());
            let mut all = p.out.clone();
            all.push(format!("{e:#}"));
            all.push(format!("{e:?}"));
            assert_no_secret(&all);
            for t in &all {
                assert!(!t.contains("FAKE") && !t.contains("97;2u") && !t.contains('\t'), "input in output: {t}");
            }
        }

        // The code goes through the same reader.
        let mut s = device_ok();
        s.push(("check", 200, json!({"data": {"check": {"operations": ["OTP"], "nextOperation": "OTP"}}})));
        s.push(("requestOtp", 200, json!({"data": {"requestOtp": {"accepted": true}}})));
        let http = Fake::new(s);
        let e = login_with(&http, &mut Keys::new(&[b"12\x1b[97;2u3456\r"]), &path, now).unwrap_err();
        assert_eq!(e.downcast_ref::<DisneyError>(), Some(&DisneyError::InputRejected));
        assert!(!http.ops().iter().any(|o| o == "authenticateWithOtp"));

        // A typed password through the reader is sent as typed.
        let mut s = device_ok();
        s.push(("check", 200, json!({"data": {"check": {"nextOperation": "Login"}}})));
        s.push(("login", 200, json!({"extensions": token(ACCESS, REFRESH, 14400)})));
        let http = Fake::new(s);
        let keys = [b"x\x15", pw, b"z\x7f\r"].concat();
        login_with(&http, &mut Keys::new(&[&keys]), &path, now).unwrap();
        let body: Value = serde_json::from_str(&http.seen.borrow()[5].body).unwrap();
        assert_eq!(body.pointer("/variables/input/password").and_then(Value::as_str), Some(PASSWORD));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// DEF-DSN-LOGIN 5.1: every API request has a new `X-Request-ID` (UUID v4) and the
    /// `X-Request-Yp-Id`; endpoint headers of the SDK configuration are filled in.
    #[test]
    fn request_id_headers() {
        let mut s = device_ok();
        s.push(("check", 200, json!({"data": {"check": {"nextOperation": "Login"}}})));
        s.push(("login", 200, json!({"extensions": token(ACCESS, REFRESH, 14400)})));
        let http = Fake::new(s);
        let dir = tmp();
        login_with(&http, &mut Script::new(EMAIL, &[PASSWORD]), &dir.join(LOGIN_FILE), now).unwrap();
        let seen = http.seen.borrow();
        let posts: Vec<&Seen> = seen.iter().filter(|r| !r.op.is_empty()).collect();
        assert_eq!(posts.len(), 4);
        let mut ids: Vec<&str> = posts.iter().map(|r| r.request_id.as_str()).collect();
        for id in &ids {
            assert_eq!(id.len(), 36, "{id}");
            assert_eq!(&id[14..15], "4", "{id}");
        }
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 4, "X-Request-ID is new for each request");
        for r in &posts {
            assert_eq!(r.yp, YP_SERVICE_ID);
            assert_eq!(r.platform_id, "browser");
            assert_eq!(r.identity_op, "");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// DEF-DSN-LOGIN 5.1: `OMNIPLAY_DISNEY_DEBUG=1` output has names and statuses only.
    #[test]
    fn debug_output_has_no_secret() {
        let lines = RefCell::new(Vec::<String>::new());
        let mut s = device_ok();
        s.push(("check", 200, json!({"data": {"check": {"operations": ["Login", "OTP"], "nextOperation": "Login"}}, "extensions": device_tok(DEV_TOKEN3)})));
        s.push((
            "login",
            200,
            json!({"errors": [{"message": format!("bad {EMAIL}"), "extensions": {"code": "idp.error.identity.bad-credentials", "email": EMAIL}}],
                   "extensions": {"sdk": {"token": {"accessToken": DEV_TOKEN3, "accessTokenType": "Device"}, "session": {"id": API_KEY}}}}),
        ));
        let http = Fake::new(s);
        let dir = tmp();
        let a = api(&http).with_debug(|l| lines.borrow_mut().push(l.to_string()));
        let mut p = Script::new(EMAIL, &[PASSWORD]);
        let e = login_api(&a, &mut p, EMAIL, &dir.join(LOGIN_FILE)).unwrap_err();
        assert_eq!(e.downcast_ref::<DisneyError>(), Some(&DisneyError::BadCredentials));
        drop(a);
        let lines = lines.into_inner();
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert_eq!(
            lines[0],
            "[disney debug] op=registerDevice status=200 error=- error_fields=- error_ext_fields=- token=yes token_type=Device token_same=no x-request-id=unknown"
        );
        assert!(lines[2].starts_with("[disney debug] op=check status=200 error=-") && lines[2].contains("token=yes token_type=Device token_same=no"), "{}", lines[2]);
        assert!(lines[2].ends_with(" x-request-id=unknown operations=Login,OTP"), "{}", lines[2]);
        assert!(!lines[3].contains("operations="), "{}", lines[3]);
        assert_eq!(
            lines[3],
            "[disney debug] op=login status=200 error=idp.error.identity.bad-credentials error_fields=extensions,message error_ext_fields=code,email token=yes token_type=Device token_same=yes x-request-id=unknown"
        );
        let mut all = lines.clone();
        all.extend(p.out.iter().cloned());
        all.push(format!("{e:#}"));
        assert_no_secret(&all);
        // A service word with other characters is not printed.
        let v = json!({"errors": [{"extensions": {"code": format!("x {EMAIL}")}}]});
        let l = debug_line("x", 400, Some(&v), &Secret::new(ACCESS), Some(true));
        assert!(l.contains("error=? ") && l.ends_with("x-request-id=yes"), "{l}");
        assert_no_secret(&[l]);
        // `operations`: service words only; none: `-`.
        let v = json!({"data": {"check": {"operations": ["Login", EMAIL, "OTP"]}}});
        let l = debug_line("check", 200, Some(&v), &Secret::new(ACCESS), None);
        assert!(l.ends_with(" operations=Login,?,OTP"), "{l}");
        assert_no_secret(&[l]);
        let l = debug_line("check", 200, Some(&json!({})), &Secret::new(ACCESS), None);
        assert!(l.ends_with(" operations=-"), "{l}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Fallback: `registerDevice` without a token -> `exchangeDeviceGrantForAccessToken`.
    #[test]
    fn device_token_by_exchange() {
        let http = Fake::new(vec![
            ("registerDevice", 200, json!({"data": {"registerDevice": {"grant": {"grantType": "device", "assertion": GRANT}}}})),
            ("exchangeDeviceGrantForAccessToken", 200, json!({"extensions": token(DEV_TOKEN, "dev-refresh", 14400)})),
        ]);
        let t = api(&http).device_token().unwrap();
        assert_eq!(t.expose(), DEV_TOKEN);
        assert_eq!(http.ops(), ["registerDevice", "exchangeDeviceGrantForAccessToken"]);
        let seen = http.seen.borrow();
        assert_eq!(seen[1].auth, format!("Bearer {API_KEY}"));
        assert!(seen[1].body.contains(GRANT));
    }

    #[test]
    fn web_client_from_page() {
        let w = parse_web_client(&login_page()).unwrap();
        assert_eq!(w.client_id, "disney-svod-test");
        assert_eq!(w.app_version, "1.1.2");
        assert_eq!(w.api_key.expose(), API_KEY);
        assert!(!format!("{w:?}").contains(API_KEY));
        assert!(parse_web_client("<html>nothing</html>").is_err());
        let bad = login_page().replace("disney-svod-test", "../x");
        assert!(parse_web_client(&bad).is_err());
    }

    #[test]
    fn config_url_is_linux_chrome() {
        assert_eq!(
            config_url("disney-svod-3d9324fc"),
            "https://client-sdk-configs.bamgrid.com/bam-sdk/v7.0/disney-svod-3d9324fc/browser/v36.0/linux/chrome/prod.json"
        );
    }

    #[test]
    fn endpoints_from_config() {
        let ep = parse_endpoints(&serde_json::from_str(&config()).unwrap()).unwrap();
        assert_eq!(ep.register.href, "https://api.test/graph/v1/device/graphql");
        assert_eq!(ep.query.href, "https://api.test/v1/public/graphql");
        assert!(ep.refresh.headers.contains(&("X-Disney-Identity-Operation".into(), "refreshToken".into())));
        // An endpoint without `headers` is accepted.
        let bare = json!({"services": {"orchestration": {"client": {"endpoints": {
            "registerDevice": {"href": "https://a.test/x"}, "exchangeDeviceGrantForAccessToken": {"href": "https://a.test/x"},
            "refreshToken": {"href": "https://a.test/x"}, "query": {"href": "https://a.test/y"},
        }}}}});
        assert!(parse_endpoints(&bare).unwrap().query.headers.is_empty());
        assert!(parse_endpoints(&json!({})).is_err());
    }

    /// REQ-DSN-030: password flow. File content = fake tokens, 0600 in a 0700 directory.
    #[test]
    fn password_login() {
        let mut s = device_ok();
        s.push(("check", 200, json!({"data": {"check": {"operations": ["Login", "OTP"], "nextOperation": "Login"}}})));
        s.push(("login", 200, json!({"data": {"login": {"actionGrant": "g"}}, "extensions": token(ACCESS, REFRESH, 14400)})));
        let http = Fake::new(s);
        let dir = tmp();
        let path = dir.join("disney").join(LOGIN_FILE);
        let mut p = Script::new("user@example.com", &[PASSWORD]);
        login_with(&http, &mut p, &path, now).unwrap();

        let t = load_tokens(&path).unwrap();
        assert_eq!((t.access.expose(), t.refresh.expose(), t.expires_at), (ACCESS, REFRESH, NOW + 14400));
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(path.parent().unwrap()), 0o700);
        assert_eq!(http.ops(), ["", "", "registerDevice", "exchangeDeviceGrantForAccessToken", "check", "login"]);
        let seen = http.seen.borrow();
        assert_eq!(seen[2].auth, format!("Bearer {API_KEY}"));
        assert_eq!(seen[3].auth, format!("Bearer {API_KEY}"));
        assert_eq!(seen[4].auth, format!("Bearer {DEV_TOKEN2}"));
        assert_eq!(seen[5].auth, format!("Bearer {DEV_TOKEN2}"));
        assert!(seen[5].body.contains(PASSWORD));
        assert!(seen[1].url.ends_with("/disney-svod-test/browser/v36.0/linux/chrome/prod.json"));
        // DEF-DSN-LOGIN2: the input method line comes right before the password prompt.
        let i = p.out.iter().position(|m| m == "Password: ").unwrap();
        assert_eq!(p.out[i - 1], IME_HINT);
        assert_no_secret(&p.out);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// REQ-DSN-030: code flow (`OTP`).
    #[test]
    fn code_login() {
        let mut s = device_ok();
        s.push(("check", 200, json!({"data": {"check": {"operations": ["OTP"], "nextOperation": "OTP"}}})));
        s.push(("requestOtp", 200, json!({"data": {"requestOtp": {"accepted": true}}})));
        s.push(("authenticateWithOtp", 200, json!({"data": {"authenticateWithOtp": {"actionGrant": "FAKE-ACTION-GRANT", "securityAction": null}}})));
        s.push(("loginWithActionGrant", 200, json!({"data": {"loginWithActionGrant": {"actionGrant": "x"}}, "extensions": token(ACCESS, REFRESH, 3600)})));
        let http = Fake::new(s);
        let dir = tmp();
        let path = dir.join("disney").join(LOGIN_FILE);
        let mut p = Script::new("user@example.com", &[CODE]);
        login_with(&http, &mut p, &path, now).unwrap();

        let t = load_tokens(&path).unwrap();
        assert_eq!((t.access.expose(), t.refresh.expose()), (ACCESS, REFRESH));
        assert_eq!(mode(&path), 0o600);
        let seen = http.seen.borrow();
        assert!(seen.iter().any(|r| r.op == "authenticateWithOtp" && r.body.contains(CODE)));
        assert!(seen.iter().any(|r| r.op == "loginWithActionGrant" && r.body.contains("FAKE-ACTION-GRANT")));
        assert!(p.out.iter().any(|m| m.contains("6-digit code")));
        assert_no_secret(&p.out);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn wrong_password_and_no_account() {
        let mut s = device_ok();
        s.push(("check", 200, json!({"data": {"check": {"nextOperation": "Login"}}})));
        s.push(("login", 200, json!({"errors": [{"message": "bad", "extensions": {"code": "idp.error.identity.bad-credentials"}}]})));
        let http = Fake::new(s);
        let dir = tmp();
        let path = dir.join(LOGIN_FILE);
        let e = login_with(&http, &mut Script::new("a@b.c", &[PASSWORD]), &path, now).unwrap_err();
        assert_eq!(e.downcast_ref::<DisneyError>(), Some(&DisneyError::BadCredentials));
        assert!(!path.exists());
        assert_no_secret(&[format!("{e:#}"), format!("{e:?}")]);

        let mut s = device_ok();
        s.push(("check", 200, json!({"data": {"check": {"nextOperation": "Register"}}})));
        let e = login_with(&Fake::new(s), &mut Script::new("a@b.c", &[]), &path, now).unwrap_err();
        assert_eq!(e.downcast_ref::<DisneyError>(), Some(&DisneyError::NoAccount));
    }

    /// Human verification: one line "需要在網頁版登入", no retry, no file.
    #[test]
    fn captcha_needs_web() {
        let mut s = device_ok();
        s.push(("check", 200, json!({"data": {"check": {"nextOperation": "Login"}}})));
        s.push(("login", 200, json!({"errors": [{"message": "verify", "extensions": {"code": "idp.error.captcha.required"}}]})));
        let dir = tmp();
        let path = dir.join(LOGIN_FILE);
        let e = login_with(&Fake::new(s), &mut Script::new("a@b.c", &[PASSWORD]), &path, now).unwrap_err();
        assert_eq!(e.downcast_ref::<DisneyError>(), Some(&DisneyError::NeedsWebLogin));
        assert_eq!(format!("{e:#}"), "需要在網頁版登入");
        assert!(!path.exists());

        // A block page in front of the API (403, not JSON).
        let s = vec![("registerDevice", 403, Value::String("<html>".into()))];
        let http = Fake::new(s);
        http.script.borrow_mut()[0].2 = "<html>blocked</html>".into();
        let e = login_with(&http, &mut Script::new("a@b.c", &[]), &path, now).unwrap_err();
        assert_eq!(e.downcast_ref::<DisneyError>(), Some(&DisneyError::NeedsWebLogin));
    }

    fn session_file(access: &str, refresh: &str, expires_at: u64) -> (PathBuf, PathBuf) {
        let dir = tmp();
        let path = dir.join("disney").join(LOGIN_FILE);
        let t = Tokens { access: Secret::new(access), refresh: Secret::new(refresh), expires_at };
        save_tokens(&path, &t).unwrap();
        (dir, path)
    }

    fn api(http: &dyn Http) -> Api<'_> {
        let web = parse_web_client(&login_page()).unwrap();
        let ep = parse_endpoints(&serde_json::from_str(&config()).unwrap()).unwrap();
        Api::from_parts(http, web, ep, now)
    }

    /// REQ-DSN-031: expired access token -> 1 refresh, file overwritten, original request OK.
    #[test]
    fn refresh_when_expired() {
        let (dir, path) = session_file(ACCESS, REFRESH, NOW - 10);
        let http = Fake::new(vec![
            ("refreshToken", 200, json!({"data": {"refreshToken": {"activeSession": {"sessionId": "s"}}}, "extensions": token(ACCESS2, REFRESH2, 14400)})),
            ("me", 200, json!({"data": {"me": {"ok": true}}})),
        ]);
        let mut s = Session::open(api(&http), &path).unwrap();
        let v = s.query("me", "query me { me { ok } }", json!({})).unwrap();
        assert_eq!(v.pointer("/data/me/ok"), Some(&json!(true)));
        assert_eq!(http.ops(), ["refreshToken", "me"]);
        let seen = http.seen.borrow();
        assert_eq!(seen[0].auth, format!("Bearer {API_KEY}"));
        // DEF-DSN-LOGIN 5.1: the fixed header of the `refreshToken` endpoint.
        assert_eq!(seen[0].identity_op, "refreshToken");
        assert_eq!(seen[1].identity_op, "");
        assert!(seen[0].body.contains(REFRESH));
        assert_eq!(seen[1].auth, format!("Bearer {ACCESS2}"));
        let t = load_tokens(&path).unwrap();
        assert_eq!((t.access.expose(), t.refresh.expose(), t.expires_at), (ACCESS2, REFRESH2, NOW + 14400));
        assert_eq!(mode(&path), 0o600);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn no_refresh_when_valid() {
        let (dir, path) = session_file(ACCESS, REFRESH, NOW + 3600);
        let http = Fake::new(vec![("me", 200, json!({"data": {}}))]);
        let mut s = Session::open(api(&http), &path).unwrap();
        s.query("me", "q", json!({})).unwrap();
        assert_eq!(http.ops(), ["me"]);
        assert_eq!(http.seen.borrow()[0].auth, format!("Bearer {ACCESS}"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The service refuses a token that has not expired by the clock: refresh once, resend.
    #[test]
    fn refresh_on_401() {
        let (dir, path) = session_file(ACCESS, REFRESH, NOW + 3600);
        let http = Fake::new(vec![
            ("me", 401, json!({})),
            ("refreshToken", 200, json!({"extensions": token(ACCESS2, REFRESH2, 14400)})),
            ("me", 200, json!({"data": {}})),
        ]);
        let mut s = Session::open(api(&http), &path).unwrap();
        s.query("me", "q", json!({})).unwrap();
        assert_eq!(http.ops(), ["me", "refreshToken", "me"]);
        assert_eq!(load_tokens(&path).unwrap().access.expose(), ACCESS2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// REQ-DSN-031: refresh refused -> "login expired", no panic, file unchanged.
    #[test]
    fn refresh_error_is_login_expired() {
        let (dir, path) = session_file(ACCESS, REFRESH, NOW - 10);
        let http = Fake::new(vec![(
            "refreshToken",
            200,
            json!({"errors": [{"message": "x", "extensions": {"code": "refresh.token.invalid"}}]}),
        )]);
        let mut s = Session::open(api(&http), &path).unwrap();
        let e = s.query("me", "q", json!({})).unwrap_err();
        assert!(is_login_expired(&e));
        assert_eq!(format!("{e:#}"), DisneyError::LoginExpired.to_string());
        assert_eq!(load_tokens(&path).unwrap().access.expose(), ACCESS);
        assert_no_secret(&[format!("{e:#}"), format!("{e:?}")]);

        // HTTP error without GraphQL errors: also login expired.
        let http = Fake::new(vec![("refreshToken", 400, json!({}))]);
        let mut s = Session::open(api(&http), &path).unwrap();
        assert!(is_login_expired(&s.access_token().unwrap_err()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// PR #152 review 2: 5xx, a GraphQL error that is not about the login, and a network
    /// failure are "service unavailable"; the login data file stays as it was.
    #[test]
    fn refresh_unavailable_keeps_the_login() {
        struct Down;
        impl Http for Down {
            fn send(&self, _: &Req) -> Result<Resp> {
                bail!("Disney+ request failed: connection refused")
            }
        }
        let (dir, path) = session_file(ACCESS, REFRESH, NOW - 10);
        let answers = [
            (503, json!({})),
            (500, json!({"errors": [{"message": "x", "extensions": {"code": "internal-server-error"}}]})),
            // TD-DSN-PLAY-NITS: 429 is a rate limit, whatever the body.
            (429, json!({})),
            (429, Value::String("<html>".into())),
            (429, json!({"errors": [{"message": "x", "extensions": {"code": "token.rate-limited"}}]})),
        ];
        for (status, body) in answers {
            let http = Fake::new(vec![("refreshToken", status, body)]);
            let e = Session::open(api(&http), &path).unwrap().access_token().unwrap_err();
            assert_eq!(e.downcast_ref::<DisneyError>(), Some(&DisneyError::Unavailable), "{status}");
            assert!(!is_login_expired(&e));
        }
        let e = Session::open(api(&Down), &path).unwrap().access_token().unwrap_err();
        assert_eq!(e.downcast_ref::<DisneyError>(), Some(&DisneyError::Unavailable));
        assert_eq!(format!("{e:#}"), "服務暫時無法使用。請稍後再試。");
        let t = load_tokens(&path).unwrap();
        assert_eq!((t.access.expose(), t.refresh.expose()), (ACCESS, REFRESH));
        // 401 and an authentication error code: login expired.
        let http = Fake::new(vec![("refreshToken", 401, json!({}))]);
        assert!(is_login_expired(&Session::open(api(&http), &path).unwrap().access_token().unwrap_err()));
        let http = Fake::new(vec![("refreshToken", 200, json!({"errors": [{"extensions": {"code": "unauthorized-client"}}]}))]);
        assert!(is_login_expired(&Session::open(api(&http), &path).unwrap().access_token().unwrap_err()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// TD-DSN-PLAY-NITS: `switchProfile` answered 429 is "service unavailable" (`Http 429`, not
    /// `NeedsWebLogin` or login expired), whatever the body; the login data file is unchanged.
    #[test]
    fn switch_profile_429_keeps_the_login() {
        let (dir, path) = session_file(ACCESS, REFRESH, NOW + 3600);
        let before = (std::fs::read(&path).unwrap(), std::fs::metadata(&path).unwrap().modified().unwrap());
        let bodies = ["", "{}", "<html>Too Many Requests</html>", r#"{"errors":[{"message":"x","extensions":{"code":"token.rate-limited"}}]}"#];
        for body in bodies {
            let http = Fake::new(vec![]);
            http.script.borrow_mut().push_back(("switchProfile", 429, body.to_string()));
            let mut s = Session::open(api(&http), &path).unwrap();
            let e = s.switch_profile("FAKEPRF-1", None).unwrap_err();
            assert_eq!(e.downcast_ref::<DisneyError>(), Some(&DisneyError::Http { op: "switchProfile".into(), status: 429 }), "{body}");
            assert!(!is_login_expired(&e), "{body}");
            assert_eq!(http.ops(), ["switchProfile"], "{body}");
            assert_eq!(s.tokens.access.expose(), ACCESS);
        }
        let after = (std::fs::read(&path).unwrap(), std::fs::metadata(&path).unwrap().modified().unwrap());
        assert!(before == after, "login data file changed");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_file_is_login_expired() {
        let http = Fake::new(vec![]);
        let e = Session::open(api(&http), Path::new("/nonexistent/omniplay/disney/login.json")).err().unwrap();
        assert!(is_login_expired(&e));
    }

    /// REQ-MSV-064: every request says Linux Chrome; nothing says Android.
    #[test]
    fn requests_declare_linux_chrome() {
        let mut s = device_ok();
        s.push(("check", 200, json!({"data": {"check": {"nextOperation": "Login"}}})));
        s.push(("login", 200, json!({"extensions": token(ACCESS, REFRESH, 60)})));
        let http = Fake::new(s);
        let dir = tmp();
        login_with(&http, &mut Script::new("a@b.c", &[PASSWORD]), &dir.join(LOGIN_FILE), now).unwrap();
        let seen = http.seen.borrow();
        assert_eq!(seen.len(), 6);
        for r in seen.iter() {
            assert!(r.ua.contains("Linux") && r.ua.contains("Chrome"), "{}", r.ua);
            assert!(!r.ua.contains("Android"));
            assert!(!r.body.to_ascii_lowercase().contains("android"));
        }
        let dev = Api::device_input().to_string();
        assert!(dev.contains(r#""deviceFamily":"browser""#) && dev.contains(r#""operatingSystem":"Linux""#));
        std::fs::remove_dir_all(dir).unwrap();
    }

    // ------------------------------------------------ --from-browser (D1-LOGIN-BROWSER)

    /// Run the `--from-browser` flow with `input` at the hidden prompt. Returns the result, the
    /// fake transport and every visible text (prompt messages, the error in both formats).
    fn from_browser(input: &str, script: Vec<(&'static str, u16, Value)>, path: &Path) -> (Result<()>, Fake, Vec<String>) {
        let http = Fake::new(script);
        let mut p = Script::new(EMAIL, &[input]);
        let r = login_from_browser_with(&http, &mut p, path, now);
        let mut out = p.out;
        if let Err(e) = &r {
            out.push(format!("{e:#}"));
            out.push(format!("{e:?}"));
        }
        assert_no_secret(&out);
        (r, http, out)
    }

    /// A 200 answer of `IDENTITY_TOKEN_URL`.
    fn identity_ok(kind: Option<&str>) -> Value {
        let mut v = json!({"access_token": ACCESS, "refresh_token": REFRESH, "expires_in": 14400, "refresh_expires_in": 86400});
        if let Some(k) = kind {
            v["access_token_type"] = json!(k);
        }
        v
    }

    /// The `refresh_token` field of a form body.
    fn form_refresh(body: &str) -> Option<String> {
        url::form_urlencoded::parse(body.as_bytes()).find(|(k, _)| k == "refresh_token").map(|(_, v)| v.into_owned())
    }

    /// REQ-DSN-032 (1): an `Account` token is saved (file 0600, directory 0700); 1 request to
    /// the identity endpoint with the pasted value, no `Cookie`, a Linux Chrome UA.
    #[test]
    fn from_browser_saves_the_account_token() {
        let dir = tmp();
        let path = dir.join("disney").join(LOGIN_FILE);
        let (r, http, out) = from_browser(BROWSER_REFRESH, vec![("", 200, identity_ok(Some("Account")))], &path);
        r.unwrap();
        let seen = http.seen.borrow();
        assert_eq!(seen.len(), 1);
        let req = &seen[0];
        assert_eq!(req.url, IDENTITY_TOKEN_URL);
        assert_eq!(req.auth, "");
        assert_eq!(req.identity_op, "refreshToken");
        assert_eq!(form_refresh(&req.body).as_deref(), Some(BROWSER_REFRESH));
        assert_eq!(req.cookie, None);
        assert!(req.ua.contains("X11; Linux x86_64") && req.ua.contains("Chrome/") && !req.ua.contains("Android"), "{}", req.ua);
        let (t, identity) = load_login(&path).unwrap();
        assert_eq!((t.access.expose(), t.refresh.expose(), t.expires_at), (ACCESS, REFRESH, NOW + 14400));
        assert_eq!(identity, Some(Identity { refresh_expires_at: Some(NOW + 86400) }));
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(path.parent().unwrap()), 0o700);
        assert!(out.last().unwrap().starts_with("OK: logged in"));
        assert!(out.contains(&"Refresh token: ".to_string()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// REQ-DSN-032 (2): the request refused: no file, or the file as it was (content and
    /// modification time); the message has the HTTP status.
    #[test]
    fn from_browser_refresh_error_keeps_the_file() {
        let refused = |status| vec![("", status, json!({"error": "invalid_grant"}))];
        let dir = tmp();
        let path = dir.join("disney").join(LOGIN_FILE);
        let (r, _, out) = from_browser(BROWSER_REFRESH, refused(400), &path);
        assert_eq!(format!("{:#}", r.unwrap_err()), format!("{TOKEN_REFUSED_MSG}: Disney+ token: HTTP 400"));
        assert!(!path.exists() && !dir.exists());
        assert!(!out.iter().any(|m| m.starts_with("OK")));

        // An existing login stays as it was.
        let (_, path) = session_file(ACCESS, REFRESH, NOW + 3600);
        let before = (std::fs::read(&path).unwrap(), std::fs::metadata(&path).unwrap().modified().unwrap());
        std::thread::sleep(Duration::from_millis(20));
        for status in [400, 401, 429, 503] {
            let (r, _, _) = from_browser(BROWSER_REFRESH, refused(status), &path);
            let msg = format!("{:#}", r.unwrap_err());
            assert!(msg.starts_with(TOKEN_REFUSED_MSG) && msg.ends_with(&format!("HTTP {status}")), "{msg}");
            assert_eq!((std::fs::read(&path).unwrap(), std::fs::metadata(&path).unwrap().modified().unwrap()), before);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Lead decision 4: a `Device` token or no token type means the browser was not logged in:
    /// nothing saved.
    #[test]
    fn from_browser_device_token_is_not_saved() {
        let dir = tmp();
        let path = dir.join("disney").join(LOGIN_FILE);
        for kind in [Some("Device"), None] {
            let (r, _, out) = from_browser(BROWSER_REFRESH, vec![("", 200, identity_ok(kind))], &path);
            let e = r.unwrap_err();
            assert_eq!(e.downcast_ref::<DisneyError>(), Some(&DisneyError::BrowserNotLoggedIn));
            assert_eq!(format!("{e:#}"), BROWSER_NOT_LOGGED_IN_MSG);
            assert!(!path.exists());
            assert!(!out.iter().any(|m| m.starts_with("OK")));
        }
        std::fs::remove_dir_all(dir).ok();
    }

    /// Triage 8.5: empty and JSON input send nothing; spaces and paired quotes are removed.
    #[test]
    fn from_browser_input_cleaning() {
        let dir = tmp();
        let path = dir.join("disney").join(LOGIN_FILE);
        for (input, msg) in [
            ("", TOKEN_EMPTY_MSG),
            ("   \t ", TOKEN_EMPTY_MSG),
            ("\"\"", TOKEN_EMPTY_MSG),
            (&format!(r#"{{"context":{{"refreshToken":"{BROWSER_REFRESH}"}}}}"#) as &str, TOKEN_JSON_MSG),
            (&format!(r#"  "{{"refreshToken":"{BROWSER_REFRESH}"}}" "#), TOKEN_JSON_MSG),
        ] {
            let (r, http, _) = from_browser(input, vec![], &path);
            assert_eq!(format!("{:#}", r.unwrap_err()), msg);
            assert!(http.seen.borrow().is_empty(), "a request was sent");
            assert!(!path.exists());
        }
        for input in [format!("\"{BROWSER_REFRESH}\""), format!("  \"{BROWSER_REFRESH}\" \n"), format!(" {BROWSER_REFRESH} ")] {
            let (r, http, _) = from_browser(&input, vec![("", 200, identity_ok(Some("Account")))], &path);
            r.unwrap();
            assert_eq!(form_refresh(&http.seen.borrow()[0].body).as_deref(), Some(BROWSER_REFRESH));
        }
        // A quote at one end only is not a pair: kept, then refused as a character.
        for input in ["\"ab", "'ab", "ab'"] {
            assert_eq!(format!("{:#}", clean_refresh_token(&Secret::new(input)).unwrap_err()), TOKEN_CHARS_MSG);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// TD-DSN-LOGIN-INPUT: paired `'` is removed like `"`; empty after it, or a character a
    /// token does not have, is refused with no request. The message has no input character.
    #[test]
    fn clean_refresh_token_quotes_and_chars() {
        let dir = tmp();
        let path = dir.join("disney").join(LOGIN_FILE);
        for (input, msg) in [
            ("''", TOKEN_EMPTY_MSG),
            ("' '", TOKEN_EMPTY_MSG),
            ("\"''\"", TOKEN_CHARS_MSG),
            ("'abc def'", TOKEN_CHARS_MSG),
            ("abc\"def", TOKEN_CHARS_MSG),
            ("{x}", TOKEN_JSON_MSG),
            ("x{y}", TOKEN_CHARS_MSG),
            ("abc\tdef", TOKEN_CHARS_MSG),
            ("abc測試def", TOKEN_CHARS_MSG),
            ("abc\u{1b}[Adef", TOKEN_CHARS_MSG),
        ] {
            let (r, http, _) = from_browser(input, vec![], &path);
            let shown = format!("{:#}", r.unwrap_err());
            assert_eq!(shown, msg, "{input:?}");
            assert!(http.seen.borrow().is_empty(), "a request was sent for {input:?}");
            assert!(!path.exists());
            for c in ['\'', '"', '{', '}', '\t', '測', '試', '\u{1b}'] {
                assert!(!shown.contains(c), "message has {c:?}");
            }
            for w in ["abc", "def"] {
                assert!(!shown.contains(w), "message has {w:?}");
            }
        }
        for input in ["'abc.DEF_1-2'", "\"abc.DEF_1-2\"", " 'abc.DEF_1-2' \n", "abc.DEF_1-2"] {
            let (r, http, _) = from_browser(input, vec![("", 200, identity_ok(Some("Account")))], &path);
            r.unwrap();
            assert_eq!(form_refresh(&http.seen.borrow()[0].body).as_deref(), Some("abc.DEF_1-2"));
            std::fs::remove_file(&path).unwrap();
        }
        assert_eq!(clean_refresh_token(&Secret::new("aZ09._-+/=~")).unwrap().expose(), "aZ09._-+/=~");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// PR #165 review 1: `tcgetattr` fails (not a terminal): stop, nothing read.
    #[test]
    fn no_echo_control_reads_nothing() {
        use std::io::Seek;
        let dir = tmp();
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("not-a-tty");
        std::fs::write(&f, "typed\r").unwrap();
        let mut file = std::fs::File::open(&f).unwrap();
        let e = hidden_on_terminal(&mut file).unwrap_err();
        assert_eq!(format!("{e:#}"), NO_ECHO_OFF_MSG);
        assert_eq!(file.stream_position().unwrap(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// PR #165 review 2: the library returns `Cancelled` and never ends the process.
    #[test]
    fn cancel_is_an_error_not_an_exit() {
        let src = include_str!("disney_auth.rs");
        assert!(!src.contains(concat!("process::", "exit")));
        let http = Fake::new(vec![]);
        let mut p = Keys::new(&[b"abc\x03"]);
        let e = login_from_browser_with(&http, &mut p, &tmp().join(LOGIN_FILE), now).unwrap_err();
        assert!(is_cancelled(&e));
        assert!(is_cancelled(&e.context("outer")));
        assert!(http.seen.borrow().is_empty());
        assert!(!is_cancelled(&anyhow!(DisneyError::InputRejected)));
    }

    /// D1-PROFILE: the `switchProfile` body is valid JSON, has `entryPin` only with a PIN, and
    /// fits the capacity it was made with (no reallocation), also when every byte is escaped.
    #[test]
    fn switch_body_fields_and_capacity() {
        let pin = |s: &str| Some(crate::service::Secret::new(s.to_string()));
        let v: Value = serde_json::from_str(&switch_body("P-1", pin("0042"))).unwrap();
        assert_eq!(v["operationName"], "switchProfile");
        assert_eq!(v["query"], Q_SWITCH_PROFILE);
        assert_eq!(v["variables"], json!({"input": {"profileId": "P-1", "entryPin": "0042"}}));
        let v: Value = serde_json::from_str(&switch_body("P-1", None)).unwrap();
        assert_eq!(v["variables"], json!({"input": {"profileId": "P-1"}}));
        let worst = "\u{1}".repeat(40);
        for (id, p) in [("P-1", "0042"), (worst.as_str(), worst.as_str()), ("\"\\", "\"\\")] {
            let b = switch_body(id, pin(p));
            assert!(b.len() <= switch_body_capacity(id.len(), p.len()), "{}", b.len());
            let v: Value = serde_json::from_str(&b).unwrap();
            assert_eq!(v["variables"]["input"], json!({"profileId": id, "entryPin": p}));
        }
    }

    #[test]
    fn secret_hidden_in_debug() {
        let t = Tokens { access: Secret::new(ACCESS), refresh: Secret::new(REFRESH), expires_at: 1 };
        assert_no_secret(&[format!("{t:?}"), format!("{}", t.access)]);
    }

    /// Live check (lead allows anonymous `registerDevice`): 3 requests (login page, SDK config,
    /// `registerDevice`). Prints the status and the response field names only, never values.
    /// Run: `cargo test --release --lib disney_auth::tests::live_register_device -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_register_device() {
        fn names(v: &Value, prefix: &str, out: &mut Vec<String>) {
            if let Value::Object(m) = v {
                for (k, x) in m {
                    if k == "featureFlags" {
                        out.push(format!("{prefix}.{k}.<{} flags>", x.as_object().map_or(0, |o| o.len())));
                        continue;
                    }
                    let p = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
                    out.push(p.clone());
                    names(x, &p, out);
                }
            }
        }
        let http = NetHttp::new();
        let api = Api::connect(&http).unwrap();
        let body = json!({"query": Q_REGISTER, "operationName": "registerDevice", "variables": Api::device_input()}).to_string();
        let req = Req { method: "POST", url: format!("{}?operationName=registerDevice", api.ep.register.href), headers: request_headers(Some(&api.web), api.api_key().expose(), "application/json", Some("application/json"), YP_SERVICE_ID, &api.ep.register.headers), body: Some(body) };
        let r = http.send(&req).unwrap();
        eprintln!("registerDevice: HTTP {}", r.status);
        let v: Value = serde_json::from_str(&r.body).unwrap_or(Value::Null);
        let mut out = vec![];
        names(&v, "", &mut out);
        eprintln!("fields: {}", out.join(", "));
        if let Some(code) = v.pointer("/errors/0/extensions/code") {
            eprintln!("error code: {code}");
        }
    }
}
