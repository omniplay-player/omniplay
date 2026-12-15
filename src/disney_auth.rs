//! Disney+ login and token refresh (D1-LOGIN, REQ-DSN-030, 031, REQ-MSV-060, 061, 064).
//!
//! Identity: the web client on Linux Chrome only (lead decision 56, REQ-MSV-064). The client id,
//! the API key and the application version come at run time from the public login page; the
//! endpoints come from the public SDK configuration file. The API key stays in memory only.
//!
//! Login (`omniplay login disney`, research 1.3):
//! 1. `registerDevice` (API key), then `exchangeDeviceGrantForAccessToken` when the response has
//!    no token: anonymous device token.
//! 2. `check` (email): the next step is `Login` (password) or `OTP` (6-digit code sent by email).
//! 3. `login`, or `requestOtp` + `authenticateWithOtp` + `loginWithActionGrant`: account token.
//! 4. The tokens go to `$XDG_CONFIG_HOME/omniplay/disney/login.json` (directory 0700, file 0600).
//!
//! Refresh (research 1.2): before the access token expires, `refreshToken` (API key) returns new
//! tokens; the login data file is overwritten each time. A refresh refused with an HTTP 4xx
//! status or a GraphQL authentication error is "login expired" (`DisneyError::LoginExpired`).
//! A 5xx status, another GraphQL error or a network failure is "service unavailable"
//! (`DisneyError::Unavailable`): the login data stays as it is (D1-PLAY, PR #152 review 2).
//!
//! Nothing here prints or logs a token, a password, a code or the API key. `Secret` hides its
//! value in `Debug`; errors carry only the operation name, an HTTP status or a service error code.

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Public login page of the web client. Its inline settings hold the SDK client id and API key.
const LOGIN_PAGE: &str = "https://www.disneyplus.com/identity/login";
/// SDK configuration host and path prefix (`docs/qa/D0.md` T1).
const CONFIG_BASE: &str = "https://client-sdk-configs.bamgrid.com/bam-sdk/v7.0";
/// Web SDK version of the login page JS (`X-BAMSDK-Version`); the config path uses `major.minor`.
const SDK_VERSION: &str = "36.0.8";
const SDK_VERSION_SHORT: &str = "36.0";
/// Web client platform: device family `browser`, device profile `linux`, runtime `chrome`.
const DEVICE_FAMILY: &str = "browser";
const DEVICE_PROFILE: &str = "linux";
const RUNTIME: &str = "chrome";
const PLATFORM: &str = "javascript/linux/chrome";
/// Real browser family and OS (REQ-XPL-025): the installed Chrome on Linux.
pub const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/156.0.0.0 Safari/537.36";
const BROWSER_VERSION: &str = "156.0.0.0";
const ORIGIN: &str = "https://www.disneyplus.com";
/// Refresh the access token this many seconds before it expires.
pub const REFRESH_MARGIN: u64 = 60;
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
        let mut body = String::new();
        resp.into_reader().take(MAX_BODY).read_to_string(&mut body).context("Disney+ response body")?;
        Ok(Resp { status, body })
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

/// Orchestration endpoints from the SDK configuration (research 1.2: never hard-coded).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoints {
    pub register: String,
    pub exchange: String,
    pub refresh: String,
    pub query: String,
}

pub fn parse_endpoints(cfg: &Value) -> Result<Endpoints> {
    let href = |name: &str| -> Result<String> {
        let p = format!("/services/orchestration/client/endpoints/{name}/href");
        let h = cfg.pointer(&p).and_then(Value::as_str).ok_or_else(|| anyhow!("Disney+ SDK config: no {name} endpoint"))?;
        if !h.starts_with("https://") {
            bail!("Disney+ SDK config: {name} endpoint is not https");
        }
        Ok(h.to_string())
    };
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

/// Read the login data file. Missing or unreadable: `LoginExpired`.
pub fn load_tokens(path: &Path) -> Result<Tokens> {
    let v: Value = std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or(DisneyError::LoginExpired)?;
    let s = |k: &str| v.get(k).and_then(Value::as_str).filter(|x| !x.is_empty()).map(Secret::new);
    match (s("accessToken"), s("refreshToken"), v.get("expiresAt").and_then(Value::as_u64)) {
        (Some(access), Some(refresh), Some(expires_at)) => Ok(Tokens { access, refresh, expires_at }),
        _ => Err(DisneyError::LoginExpired.into()),
    }
}

/// Write the login data file: directory 0700, file 0600, replaced in one rename.
pub fn save_tokens(path: &Path, t: &Tokens) -> Result<()> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
    let dir = path.parent().ok_or_else(|| anyhow!("login data path has no directory"))?;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir).context("create the Disney+ login directory")?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    let tmp = dir.join(format!(".{LOGIN_FILE}.tmp"));
    let _ = std::fs::remove_file(&tmp);
    let body = json!({
        "accessToken": t.access.expose(),
        "refreshToken": t.refresh.expose(),
        "expiresAt": t.expires_at,
    });
    {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp).context("write the Disney+ login data")?;
        std::io::Write::write_all(&mut f, body.to_string().as_bytes())?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path).context("write the Disney+ login data")?;
    Ok(())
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
}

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
        Ok(Api { http, web, ep, now })
    }

    pub fn from_parts(http: &'a dyn Http, web: WebClient, ep: Endpoints, now: fn() -> u64) -> Api<'a> {
        Api { http, web, ep, now }
    }

    fn headers(&self, bearer: &Secret) -> Vec<(String, String)> {
        [
            ("Accept", "application/json".to_string()),
            ("Content-Type", "application/json".to_string()),
            ("Authorization", format!("Bearer {}", bearer.expose())),
            ("User-Agent", USER_AGENT.to_string()),
            ("Origin", ORIGIN.to_string()),
            ("Referer", format!("{ORIGIN}/")),
            ("X-BAMSDK-Platform-Id", DEVICE_FAMILY.to_string()),
            ("X-BAMSDK-Platform", PLATFORM.to_string()),
            ("X-BAMSDK-Client-ID", self.web.client_id.clone()),
            ("X-BAMSDK-Version", SDK_VERSION.to_string()),
            ("X-Application-Version", self.web.app_version.clone()),
            ("X-DSS-Edge-Accept", "vnd.dss.edge+json; version=2".to_string()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect()
    }

    /// POST one GraphQL operation. Returns the whole response (`data`, `extensions`).
    pub fn gql(&self, url: &str, bearer: &Secret, op: &str, query: &str, variables: Value) -> Result<Value> {
        let body = json!({"query": query, "operationName": op, "variables": variables}).to_string();
        let req = Req { method: "POST", url: format!("{url}?operationName={op}"), headers: self.headers(bearer), body: Some(body) };
        let resp = self.http.send(&req)?;
        let v: Option<Value> = serde_json::from_str(&resp.body).ok();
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
        match (resp.status, v) {
            (200, Some(v)) => Ok(v),
            // A non-JSON block page (403, 429) is a bot check in front of the API.
            (403 | 429, None) => Err(DisneyError::NeedsWebLogin.into()),
            (status, _) => Err(DisneyError::Http { op: op.into(), status }.into()),
        }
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

    /// Anonymous device token: `registerDevice`, then `exchangeDeviceGrantForAccessToken` when
    /// the first response has no token.
    pub fn device_token(&self) -> Result<Secret> {
        let v = self.register_device()?;
        if let Some(t) = Tokens::from_response(&v, (self.now)()) {
            return Ok(t.access);
        }
        let grant = v
            .pointer("/data/registerDevice/grant/assertion")
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow!("Disney+ registerDevice: no device grant"))?;
        let v = self.gql(
            &self.ep.exchange,
            self.api_key(),
            "exchangeDeviceGrantForAccessToken",
            Q_EXCHANGE,
            json!({"input": {"deviceGrant": grant}}),
        )?;
        Tokens::from_response(&v, (self.now)())
            .map(|t| t.access)
            .ok_or_else(|| anyhow!("Disney+ exchangeDeviceGrantForAccessToken: no token"))
    }

    /// `check`: the next login step (`Login`, `OTP`, `Register` ...).
    pub fn check(&self, device: &Secret, email: &str) -> Result<String> {
        let v = self.gql(&self.ep.query, device, "check", Q_CHECK, json!({"email": email}))?;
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

    pub fn login_password(&self, device: &Secret, email: &str, password: &Secret) -> Result<Tokens> {
        let vars = json!({"input": {"email": email, "password": password.expose()}});
        let v = self.gql(&self.ep.query, device, "login", Q_LOGIN, vars).map_err(|e| map_code(e, "idp.error.identity.bad-credentials", DisneyError::BadCredentials))?;
        self.account_tokens(&v, "login")
    }

    pub fn request_otp(&self, device: &Secret, email: &str) -> Result<()> {
        self.gql(&self.ep.query, device, "requestOtp", Q_REQUEST_OTP, json!({"input": {"email": email, "reason": "Login"}}))?;
        Ok(())
    }

    pub fn login_otp(&self, device: &Secret, email: &str, code: &Secret) -> Result<Tokens> {
        let vars = json!({"input": {"email": email, "passcode": code.expose()}});
        let v = self
            .gql(&self.ep.query, device, "authenticateWithOtp", Q_AUTH_OTP, vars)
            .map_err(|e| map_code(e, "idp.error.otp.invalid-passcode", DisneyError::BadPasscode))?;
        let r = v.pointer("/data/authenticateWithOtp").ok_or_else(|| anyhow!("Disney+ authenticateWithOtp: no result"))?;
        // A security action (for example a forced password change) needs the web site.
        if r.get("securityAction").and_then(Value::as_str).is_some_and(|a| !a.is_empty() && a != "None") {
            return Err(DisneyError::NeedsWebLogin.into());
        }
        let grant = r.get("actionGrant").and_then(Value::as_str).ok_or_else(|| anyhow!("Disney+ authenticateWithOtp: no action grant"))?;
        let v = self.gql(&self.ep.query, device, "loginWithActionGrant", Q_LOGIN_GRANT, json!({"input": {"actionGrant": grant}}))?;
        self.account_tokens(&v, "loginWithActionGrant")
    }

    /// `refreshToken` with the API key. A refusal (`refresh_error`) is `LoginExpired`; a 5xx
    /// status, another GraphQL error or a network failure is `Unavailable`.
    pub fn refresh(&self, refresh: &Secret) -> Result<Tokens> {
        let v = self
            .gql(&self.ep.refresh, self.api_key(), "refreshToken", Q_REFRESH, json!({"input": {"refreshToken": refresh.expose()}}))
            .map_err(refresh_error)?;
        self.account_tokens(&v, "refreshToken").map_err(|_| DisneyError::LoginExpired.into())
    }

    /// Account query on the GraphQL endpoint.
    pub fn query(&self, access: &Secret, op: &str, query: &str, variables: Value) -> Result<Value> {
        self.gql(&self.ep.query, access, op, query, variables)
    }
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

/// Replace a `Service` error with `code` by `to`.
fn map_code(e: anyhow::Error, code: &str, to: DisneyError) -> anyhow::Error {
    match e.downcast_ref::<DisneyError>() {
        Some(DisneyError::Service { code: c, .. }) if c == code => to.into(),
        _ => e,
    }
}

/// The error of a failed refresh. Login expired: an HTTP 4xx status, or a GraphQL error whose
/// code is an authentication error (`is_auth_code`). A bot check stays `NeedsWebLogin`.
/// Everything else (5xx, another GraphQL error, a network failure) is `Unavailable`, and the
/// cause goes to stderr (status or code only).
fn refresh_error(e: anyhow::Error) -> anyhow::Error {
    let out = match e.downcast_ref::<DisneyError>() {
        Some(DisneyError::Http { status: 400..=499, .. }) => DisneyError::LoginExpired,
        Some(DisneyError::Service { code, .. }) if is_auth_code(code) => DisneyError::LoginExpired,
        Some(DisneyError::NeedsWebLogin) => DisneyError::NeedsWebLogin,
        _ => DisneyError::Unavailable,
    };
    if out == DisneyError::Unavailable {
        eprintln!("[disney] refresh failed, login data kept: {e:#}");
    }
    out.into()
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
}

impl<'a> Session<'a> {
    /// Read the login data file. Missing: `LoginExpired`.
    pub fn open(api: Api<'a>, path: &Path) -> Result<Session<'a>> {
        let tokens = load_tokens(path)?;
        Ok(Session { api, path: path.to_path_buf(), tokens })
    }

    /// Refresh, then overwrite the login data file with the new tokens.
    fn renew(&mut self) -> Result<()> {
        let t = self.api.refresh(&self.tokens.refresh)?;
        save_tokens(&self.path, &t)?;
        self.tokens = t;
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

/// Terminal prompt: labels and messages on stderr; hidden input through `rpassword`.
pub struct TermPrompt;

impl Prompt for TermPrompt {
    fn line(&mut self, label: &str) -> Result<String> {
        eprint!("{label}");
        let mut s = String::new();
        std::io::stdin().read_line(&mut s)?;
        Ok(s.trim().to_string())
    }
    fn hidden(&mut self, label: &str) -> Result<Secret> {
        Ok(Secret::new(rpassword::prompt_password(label)?.trim().to_string()))
    }
    fn info(&mut self, msg: &str) {
        eprintln!("{msg}");
    }
}

/// `omniplay login disney`.
pub fn login() -> Result<()> {
    let http = NetHttp::new();
    login_with(&http, &mut TermPrompt, &login_file(), unix_now)
}

/// The login flow (research 1.3) with a given transport, prompt, file and clock.
pub fn login_with(http: &dyn Http, p: &mut dyn Prompt, path: &Path, now: fn() -> u64) -> Result<()> {
    p.info("Disney+ login. Input of the password and the code is hidden.");
    let email = p.line("Email: ")?;
    if email.is_empty() || !email.contains('@') {
        bail!("Disney+: enter an email address");
    }
    let api = Api::connect_with_clock(http, now)?;
    let device = api.device_token()?;
    let tokens = match api.check(&device, &email)?.as_str() {
        "Login" => {
            let pw = p.hidden("Password: ")?;
            if pw.expose().is_empty() {
                bail!("Disney+: the password is empty");
            }
            api.login_password(&device, &email, &pw)?
        }
        "OTP" => {
            api.request_otp(&device, &email)?;
            p.info("Disney+ sent a 6-digit code to your email.");
            let code = p.hidden("Code: ")?;
            if code.expose().len() != 6 || !code.expose().bytes().all(|b| b.is_ascii_digit()) {
                bail!("Disney+: the code has 6 digits");
            }
            api.login_otp(&device, &email, &code)?
        }
        "Register" | "RegisterAccount" => return Err(DisneyError::NoAccount.into()),
        other => bail!("Disney+ check: unsupported next step {other:?}"),
    };
    save_tokens(path, &tokens)?;
    p.info(&format!("OK: logged in. Login data saved to {} (mode 600).", path.display()));
    Ok(())
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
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
    const NOW: u64 = 1_800_000_000;
    const SECRETS: &[&str] = &[API_KEY, DEV_TOKEN, ACCESS, REFRESH, ACCESS2, REFRESH2, PASSWORD, GRANT];

    fn now() -> u64 {
        NOW
    }

    fn login_page() -> String {
        format!(
            r#"<html><script id="__NEXT_DATA__">{{"x":1,"sdk":{{"clientId":"disney-svod-test","clientApiKey":"{API_KEY}","environment":"prod","application":{{"name":"D","id":"d","version":"1.1.2"}}}},"y":2}}</script>"#
        )
    }

    fn config() -> String {
        let ep = |h: &str| json!({"href": h, "method": "POST"});
        json!({"services": {"orchestration": {"client": {"endpoints": {
            "registerDevice": ep("https://api.test/graph/v1/device/graphql"),
            "exchangeDeviceGrantForAccessToken": ep("https://api.test/graph/v1/device/graphql"),
            "refreshToken": ep("https://api.test/graph/v1/device/graphql"),
            "query": ep("https://api.test/v1/public/graphql"),
        }}}}})
        .to_string()
    }

    fn token(access: &str, refresh: &str, expires: u64) -> Value {
        json!({"sdk": {"token": {"accessToken": access, "refreshToken": refresh, "expiresIn": expires, "accessTokenType": "Account"}}})
    }

    /// Recorded request (the fake keeps the values to check them, never prints them).
    struct Seen {
        url: String,
        op: String,
        auth: String,
        ua: String,
        body: String,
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

    /// `registerDevice` as the live check saw it (2026-12-15): the device token is in the
    /// response, so no `exchangeDeviceGrantForAccessToken`.
    fn device_ok() -> Vec<(&'static str, u16, Value)> {
        let grant = json!({"grantType": "device", "assertion": GRANT});
        let mut ext = token(DEV_TOKEN, "dev-refresh", 14400);
        ext["sdk"]["grant"] = json!({"device": grant});
        vec![("registerDevice", 200, json!({"data": {"registerDevice": {"grant": grant}}, "extensions": ext}))]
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
        assert_eq!(ep.register, "https://api.test/graph/v1/device/graphql");
        assert_eq!(ep.query, "https://api.test/v1/public/graphql");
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
        assert_eq!(http.ops(), ["", "", "registerDevice", "check", "login"]);
        let seen = http.seen.borrow();
        assert_eq!(seen[2].auth, format!("Bearer {API_KEY}"));
        assert_eq!(seen[3].auth, format!("Bearer {DEV_TOKEN}"));
        assert_eq!(seen[4].auth, format!("Bearer {DEV_TOKEN}"));
        assert!(seen[4].body.contains(PASSWORD));
        assert!(seen[1].url.ends_with("/disney-svod-test/browser/v36.0/linux/chrome/prod.json"));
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
        assert_eq!(seen.len(), 5);
        for r in seen.iter() {
            assert!(r.ua.contains("Linux") && r.ua.contains("Chrome"), "{}", r.ua);
            assert!(!r.ua.contains("Android"));
            assert!(!r.body.to_ascii_lowercase().contains("android"));
        }
        let dev = Api::device_input().to_string();
        assert!(dev.contains(r#""deviceFamily":"browser""#) && dev.contains(r#""operatingSystem":"Linux""#));
        std::fs::remove_dir_all(dir).unwrap();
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
        let req = Req { method: "POST", url: format!("{}?operationName=registerDevice", api.ep.register), headers: api.headers(api.api_key()), body: Some(body) };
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
