//! Apple TV web token, request headers and the account region (APPLETV-LOGIN, REQ-ATV-003, 010, 011).
//!
//! - Web token: the JWT the service's web page gives every visitor. It is read from the page's
//!   own `/assets/*.js` without a cookie, kept in the memory of this process only, and read again
//!   after its `exp`. No fallback value. The log has only `[appletv] web token ok=<0|1>`.
//! - `Headers`: the header sets of the requests. None has a `Cookie` header.
//! - Account region: `meta.subscription.storefront` of `me/account`. No default region.
//!
//! No error text and no log line has a token, its length or its `exp`.
use anyhow::Result;
use base64::Engine;
use serde_json::Value;
use std::collections::VecDeque;
use std::io::Read;
use std::sync::Mutex;
use std::time::Duration;
use url::Url;

use crate::disney_auth::{Secret, USER_AGENT};

const WEB: &str = "https://tv.apple.com/";
const ORIGIN: &str = "https://tv.apple.com";
const ACCOUNT: &str = "https://amp-api.music.apple.com/v1/me/account?meta=subscription";
/// The JS file that has the web token (APPLETV-OBS4 section 1.3): `<prefix><hash>.js`.
const TOKEN_CHUNK: &str = "CommerceModalContainer~";
/// Limits of one web token search.
const MAX_JS: usize = 30;
const MAX_BODY: u64 = 8 << 20;

/// Why an Apple TV request did not work. The texts have no token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthError {
    /// The web page has no usable token.
    WebToken,
    /// `me/account` answered HTTP 401 (REQ-ATV-004).
    LoginExpired,
    /// `me/account` gave no region. The HTTP status when it was not 200.
    NoRegion(Option<u16>),
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuthError::WebToken => f.write_str("無法取得服務網頁的 token"),
            AuthError::LoginExpired => f.write_str("Apple TV 登入已失效，請執行 omniplay login appletv"),
            AuthError::NoRegion(None) => f.write_str("讀不到帳號的地區"),
            AuthError::NoRegion(Some(s)) => write!(f, "讀不到帳號的地區（HTTP {s}）"),
        }
    }
}

impl std::error::Error for AuthError {}

/// The region of the account. Both values are the same region.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    /// Lower case, e.g. `tw`.
    pub storefront: String,
    /// Upper case, the `cc` query parameter of the main playlist, e.g. `TW`.
    pub cc: String,
}

/// The 2 tokens of a request (REQ-ATV-003). No `Debug`: the values are secret.
pub struct Headers {
    web: Secret,
    user: Secret,
}

impl Headers {
    /// `me/account`: the names of APPLETV-OBS6 section 2.2. `priority` and `accept-encoding` are
    /// left to the HTTP library.
    pub fn account(&self) -> Vec<(&'static str, String)> {
        let mut h = self.media();
        h.push(("sec-ch-ua", sec_ch_ua()));
        let fixed = [("origin", ORIGIN), ("accept-language", "en-US"), ("sec-fetch-dest", "empty"), ("sec-fetch-mode", "cors"), ("sec-fetch-site", "cross-site")];
        h.extend(fixed.map(|(k, v)| (k, v.to_string())));
        h
    }

    /// The main playlist.
    pub fn media(&self) -> Vec<(&'static str, String)> {
        self.with("media-user-token")
    }

    /// `fpsRequest`.
    pub fn license(&self) -> Vec<(&'static str, String)> {
        self.with("x-apple-music-user-token")
    }

    fn with(&self, user_header: &'static str) -> Vec<(&'static str, String)> {
        let mut h = vec![("authorization", format!("Bearer {}", self.web.expose())), (user_header, self.user.expose().to_string())];
        h.extend(browser_headers());
        h.push(("referer", WEB.to_string()));
        h
    }
}

/// The browser's general headers (names from APPLETV-OBS2). Linux Chrome in both values.
fn browser_headers() -> Vec<(&'static str, String)> {
    vec![
        ("accept", "*/*".to_string()),
        ("user-agent", USER_AGENT.to_string()),
        ("sec-ch-ua-mobile", "?0".to_string()),
        ("sec-ch-ua-platform", "\"Linux\"".to_string()),
    ]
}

/// The major version of Chrome in a User-Agent.
fn chrome_major(ua: &str) -> &str {
    ua.split("Chrome/").nth(1).and_then(|v| v.split('.').next()).unwrap_or("")
}

/// `sec-ch-ua` with the version of `USER_AGENT` (REQ-XPL-025: the real browser family).
fn sec_ch_ua() -> String {
    let v = chrome_major(USER_AGENT);
    format!("\"Chromium\";v=\"{v}\", \"Google Chrome\";v=\"{v}\"")
}

/// HTTP client of the service. The web token lives in this value, not in a file.
pub struct Client {
    web: Url,
    account: String,
    agent: ureq::Agent,
    token: Mutex<Option<(String, u64)>>,
    now: fn() -> u64,
}

impl Client {
    pub fn production() -> Client {
        Client::new(WEB, ACCOUNT, unix_now)
    }

    fn new(web: &str, account: &str, now: fn() -> u64) -> Client {
        // No redirect: ureq would send `media-user-token` on to the new host.
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(20)).redirects(0).build();
        Client { web: Url::parse(web).expect("web address"), account: account.to_string(), agent, token: Mutex::new(None), now }
    }

    /// The headers for the account's `media-user-token`. Gets the web token when needed.
    pub fn headers(&self, user_token: &Secret) -> Result<Headers, AuthError> {
        Ok(Headers { web: Secret::new(self.web_token()?), user: Secret::new(user_token.expose().to_string()) })
    }

    /// The web token: from memory while `exp` is in the future, else from the web page.
    fn web_token(&self) -> Result<String, AuthError> {
        let mut kept = self.token.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((t, _)) = kept.as_ref().filter(|(_, exp)| *exp > (self.now)()) {
            return Ok(t.clone());
        }
        *kept = self.fetch_token();
        eprintln!("[appletv] web token ok={}", u8::from(kept.is_some()));
        kept.as_ref().map(|(t, _)| t.clone()).ok_or(AuthError::WebToken)
    }

    /// The page, then its `/assets/*.js` in order, then the token chunks those files name.
    fn fetch_token(&self) -> Option<(String, u64)> {
        let html = self.get_text(&self.web)?;
        let mut first: VecDeque<Url> = VecDeque::new();
        for u in script_urls(&html, &self.web) {
            if !first.contains(&u) {
                first.push_back(u);
            }
        }
        let mut seen: Vec<Url> = first.iter().cloned().collect();
        let mut second: VecDeque<Url> = VecDeque::new();
        let mut gets = 0;
        // `second` grows only from files of the first layer.
        while gets < MAX_JS {
            let (url, layer1) = match first.pop_front() {
                Some(u) => (u, true),
                None => (second.pop_front()?, false),
            };
            gets += 1;
            let Some(js) = self.get_text(&url) else { continue };
            if let Some(t) = find_jwt(&js, (self.now)()) {
                return Some(t);
            }
            if layer1 {
                for u in chunk_names(&js).iter().filter_map(|n| self.web.join(&format!("/assets/{n}")).ok()) {
                    if !seen.contains(&u) {
                        seen.push(u.clone());
                        second.push_back(u);
                    }
                }
            }
        }
        None
    }

    /// GET without a cookie or a token. `None`: not HTTP 200, too large or no answer.
    fn get_text(&self, url: &Url) -> Option<String> {
        let mut req = self.agent.get(url.as_str());
        for (k, v) in browser_headers() {
            req = req.set(k, &v);
        }
        let r = req.call().ok().filter(|r| r.status() == 200)?;
        let mut b = Vec::new();
        r.into_reader().take(MAX_BODY + 1).read_to_end(&mut b).ok()?;
        (b.len() as u64 <= MAX_BODY).then(|| String::from_utf8_lossy(&b).into_owned())
    }

    /// One `me/account` request: the HTTP status (`None`: no answer) and the region of a 200.
    pub fn account(&self, user_token: &Secret) -> Result<(Option<u16>, Option<Region>), AuthError> {
        let mut req = self.agent.get(&self.account);
        for (k, v) in self.headers(user_token)?.account() {
            req = req.set(k, &v);
        }
        match req.call() {
            Ok(r) if r.status() == 200 => {
                let v: Option<Value> = serde_json::from_reader(r.into_reader().take(MAX_BODY)).ok();
                Ok((Some(200), v.as_ref().and_then(region_of)))
            }
            Ok(r) => Ok((Some(r.status()), None)),
            Err(ureq::Error::Status(s, _)) => Ok((Some(s), None)),
            // The transport error is dropped: its text can quote a header.
            Err(ureq::Error::Transport(_)) => Ok((None, None)),
        }
    }

    /// The region from 1 request. HTTP 401 is `LoginExpired`; no background update here.
    pub fn region_once(&self, user_token: &Secret) -> Result<Region, AuthError> {
        match self.account(user_token)? {
            (_, Some(r)) => Ok(r),
            (Some(401), _) => Err(AuthError::LoginExpired),
            (status, _) => Err(AuthError::NoRegion(status.filter(|s| *s != 200))),
        }
    }

    /// Tests: a client for a local server.
    #[cfg(test)]
    pub(crate) fn for_test(base: &str, now: fn() -> u64) -> Client {
        Client::new(&format!("{base}/"), &format!("{base}/v1/me/account?meta=subscription"), now)
    }
}

/// The region of the account (REQ-ATV-010). HTTP 401: `refresh` gives a new `media-user-token`
/// and the request is sent 1 more time (REQ-ATV-004). A failed refresh or a second 401 is
/// `LoginExpired`.
pub fn account_region(client: &Client, user_token: &Secret, refresh: &mut dyn FnMut() -> Result<Secret>) -> Result<Region, AuthError> {
    match client.region_once(user_token) {
        Err(AuthError::LoginExpired) => {
            let fresh = refresh().map_err(|_| AuthError::LoginExpired)?;
            client.region_once(&fresh)
        }
        r => r,
    }
}

fn region_of(v: &Value) -> Option<Region> {
    let s = v.pointer("/meta/subscription/storefront")?.as_str()?;
    (s.len() == 2 && s.bytes().all(|b| b.is_ascii_alphabetic())).then(|| Region { storefront: s.to_ascii_lowercase(), cc: s.to_ascii_uppercase() })
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The same-origin `/assets/*.js` of `<script src>` and `<link rel=modulepreload href>`, in order.
fn script_urls(html: &str, base: &Url) -> Vec<Url> {
    let mut out = Vec::new();
    for part in html.split('<').skip(1) {
        let tag = part.split('>').next().unwrap_or("");
        let link = match tag.split(|c: char| c.is_ascii_whitespace()).next() {
            Some("script") => attr(tag, "src"),
            Some("link") if attr(tag, "rel") == Some("modulepreload") => attr(tag, "href"),
            _ => None,
        };
        let Some(u) = link.and_then(|l| base.join(l).ok()) else { continue };
        if u.origin() == base.origin() && u.path().starts_with("/assets/") && u.path().ends_with(".js") {
            out.push(u);
        }
    }
    out
}

/// The value of attribute `name` in the text of one tag.
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag;
    while let Some(i) = rest.find(name) {
        let after = &rest[i + name.len()..];
        let starts = rest[..i].ends_with(|c: char| c.is_ascii_whitespace());
        if let Some(v) = after.trim_start().strip_prefix('=').filter(|_| starts) {
            let v = v.trim_start();
            return match v.chars().next() {
                Some(q @ ('"' | '\'')) => v[1..].split(q).next(),
                _ => v.split(|c: char| c.is_ascii_whitespace()).next(),
            };
        }
        rest = after;
    }
    None
}

/// File names `CommerceModalContainer~<hash>.js` in a JS text.
fn chunk_names(js: &str) -> Vec<String> {
    js.match_indices(TOKEN_CHUNK)
        .filter_map(|(i, _)| {
            let tail = &js[i + TOKEN_CHUNK.len()..];
            let end = tail.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))).unwrap_or(tail.len());
            let name = &tail[..end];
            name.ends_with(".js").then(|| format!("{TOKEN_CHUNK}{name}"))
        })
        .collect()
}

/// The first JWT in `js` with a `kid` in its header and an `exp` after `now`; and that `exp`.
fn find_jwt(js: &str, now: u64) -> Option<(String, u64)> {
    js.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
        .filter(|w| w.starts_with("eyJ"))
        .find_map(|w| {
            let p: Vec<&str> = w.split('.').collect();
            let [head, body, sig] = p[..] else { return None };
            let json = |s: &str| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(s).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
            json(head)?.get("kid")?;
            let exp = json(body)?.get("exp")?.as_u64()?;
            (!sig.is_empty() && exp > now).then(|| (w.to_string(), exp))
        })
}

/// Helpers for the tests of this module and of `appletv_login`: a local HTTP server and JWTs
/// made here. No real token.
#[cfg(test)]
pub(crate) mod testutil {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::sync::Arc;

    pub const NOW: u64 = 1_000_000;
    pub fn now() -> u64 {
        NOW
    }

    pub fn jwt(exp: u64) -> String {
        let e = |s: String| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(s);
        format!("{}.{}.{}", e(r#"{"alg":"none","kid":"TESTKID"}"#.into()), e(format!(r#"{{"iss":"test","exp":{exp}}}"#)), e("fake-signature".into()))
    }

    type Answer = dyn Fn(&str, &str) -> (u16, String) + Send + Sync;

    /// A server on 127.0.0.1. `answer(path, whole request head)` gives status and body.
    pub struct Server {
        pub base: String,
        pub seen: Arc<Mutex<Vec<String>>>,
    }

    impl Server {
        pub fn new(answer: impl Fn(&str, &str) -> (u16, String) + Send + Sync + 'static) -> Server {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let base = format!("http://{}", l.local_addr().unwrap());
            let seen = Arc::new(Mutex::new(Vec::new()));
            let (log, answer): (_, Arc<Answer>) = (seen.clone(), Arc::new(answer));
            std::thread::spawn(move || {
                for s in l.incoming() {
                    let Ok(mut s) = s else { return };
                    let mut head = String::new();
                    let mut r = BufReader::new(s.try_clone().unwrap());
                    while r.read_line(&mut head).is_ok_and(|n| n > 2) {}
                    let path = head.split(' ').nth(1).unwrap_or("").to_string();
                    log.lock().unwrap().push(head.clone());
                    let (status, body) = answer(&path, &head);
                    let extra = if status == 302 { format!("Location: {body}\r\n") } else { String::new() };
                    let _ = write!(s, "HTTP/1.1 {status} X\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                }
            });
            Server { base, seen }
        }

        /// The page, 2 JS files (the JWT is in the second), and `account` for `me/account`.
        pub fn service(account: impl Fn(&str) -> (u16, String) + Send + Sync + 'static) -> Server {
            Server::new(move |path, head| match path {
                "/" => (200, PAGE.into()),
                "/assets/a.js" => (200, "let a=1;".into()),
                "/assets/b.js" => (200, format!("const t=\"{}\";", jwt(NOW + 100))),
                p if p.starts_with("/v1/me/account?") => account(head),
                _ => (404, String::new()),
            })
        }

        pub fn client(&self) -> Client {
            Client::for_test(&self.base, now)
        }

        pub fn requests(&self, part: &str) -> Vec<String> {
            self.seen.lock().unwrap().iter().filter(|h| h.lines().next().unwrap_or("").contains(part)).cloned().collect()
        }
    }

    pub const PAGE: &str = r#"<html><script type="module" crossorigin src="/assets/a.js"></script><link rel="modulepreload" crossorigin href="/assets/b.js"></html>"#;

    pub fn account_tw() -> (u16, String) {
        (200, r#"{"meta":{"subscription":{"storefront":"tw"}}}"#.into())
    }

    pub fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
        head.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::testutil::*;
    use super::*;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    use std::sync::Arc;

    const USER: &str = "fake-user-token-1";

    fn user() -> Secret {
        Secret::new(USER)
    }

    fn no_refresh() -> Result<Secret> {
        panic!("no refresh expected")
    }

    /// REQ-ATV-003 (5): the JWT in the second JS file; no request has a cookie or a token.
    #[test]
    fn token_in_second_js_and_kept_in_memory() {
        let s = Server::service(|_| account_tw());
        let c = s.client();
        assert!(c.web_token().unwrap() == jwt(NOW + 100));
        assert!(c.web_token().unwrap() == jwt(NOW + 100));
        let seen = s.seen.lock().unwrap();
        assert_eq!(seen.len(), 3);
        for h in seen.iter() {
            for n in ["cookie", "authorization", "media-user-token"] {
                assert!(header(h, n).is_none(), "{n}");
            }
            assert!(header(h, "user-agent").unwrap().contains("Linux"));
            assert_eq!(header(h, "sec-ch-ua-platform"), Some("\"Linux\""));
        }
    }

    #[test]
    fn token_in_second_layer_chunk() {
        let s = Server::new(|p, _| match p {
            "/" => (200, PAGE.into()),
            "/assets/a.js" => (200, r#"import("./CommerceModalContainer~x.js")"#.into()),
            "/assets/b.js" => (200, r#"d=["assets/CommerceModalContainer~x.js","assets/CommerceModalContainer~x.css"]"#.into()),
            "/assets/CommerceModalContainer~x.js" => (200, format!("k='{}'", jwt(NOW + 5))),
            _ => (404, String::new()),
        });
        assert!(s.client().web_token().unwrap() == jwt(NOW + 5));
        assert_eq!(s.requests("CommerceModalContainer").len(), 1);
    }

    #[test]
    fn no_token_or_expired_token_is_an_error() {
        for js in ["let a=1;".to_string(), format!("t=\"{}\"", jwt(NOW)), format!("t=\"{}\"", jwt(NOW - 1))] {
            let s = Server::new(move |p, _| if p == "/" { (200, PAGE.into()) } else { (200, js.clone()) });
            let e = s.client().web_token().unwrap_err();
            assert_eq!(e.to_string(), "無法取得服務網頁的 token");
        }
    }

    #[test]
    fn at_most_30_js_files() {
        let page: String = (0..40).map(|i| format!("<script src=\"/assets/{i}.js\"></script>")).collect();
        let s = Server::new(move |p, _| (200, if p == "/" { page.clone() } else { String::new() }));
        assert!(s.client().web_token().is_err());
        assert_eq!(s.requests("/assets/").len(), MAX_JS);
    }

    #[test]
    fn js_over_the_size_limit_is_not_used() {
        let s = Server::new(|p, _| match p {
            "/" => (200, r#"<script src="/assets/a.js">"#.into()),
            _ => (200, format!("\"{}\"{}", jwt(NOW + 1), " ".repeat(MAX_BODY as usize))),
        });
        assert!(s.client().web_token().is_err());
    }

    #[test]
    fn token_is_read_again_after_exp() {
        static T: AtomicU64 = AtomicU64::new(NOW);
        let s = Server::new(|p, _| if p == "/" { (200, PAGE.into()) } else { (200, format!("\"{}\"", jwt(T.load(Ordering::SeqCst) + 10))) });
        let c = Client::for_test(&s.base, || T.load(Ordering::SeqCst));
        assert!(c.web_token().unwrap() == jwt(NOW + 10));
        T.store(NOW + 10, Ordering::SeqCst);
        assert!(c.web_token().unwrap() == jwt(NOW + 20));
        assert_eq!(s.requests("GET / ").len(), 2);
    }

    #[test]
    fn only_same_origin_assets() {
        let base = Url::parse("https://svc.test/").unwrap();
        let html = r#"<script src="https://other.test/assets/a.js"></script><script src='/assets/b.js'></script>
            <script>var x=1</script><script data-src="/assets/no.js"></script><script src="/lib/c.js"></script>
            <link rel=modulepreload href=/assets/d.js><link rel="stylesheet" href="/assets/e.js"><link rel="modulepreload" href="/assets/f.css">"#;
        let got: Vec<String> = script_urls(html, &base).iter().map(|u| u.to_string()).collect();
        assert_eq!(got, ["https://svc.test/assets/b.js", "https://svc.test/assets/d.js"]);
    }

    #[test]
    fn jwt_needs_kid_exp_and_3_parts() {
        let e = |s: &str| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(s);
        let (h, b) = (e(r#"{"kid":"K"}"#), e(r#"{"exp":2000000}"#));
        assert!(find_jwt(&format!("'{h}.{b}.s'"), NOW).is_some());
        for bad in [format!("{h}.{b}"), format!("{h}.{b}."), format!("{h}.{b}.s.t"), format!("{}.{b}.s", e(r#"{"alg":"x"}"#)), format!("{h}.{}.s", e(r#"{"iss":"x"}"#)), "eyJ.eyJ.x".into()] {
            assert!(find_jwt(&bad, NOW).is_none());
        }
    }

    /// REQ-ATV-003 (1), (2): both header sets; no cookie.
    #[test]
    fn header_sets() {
        let s = Server::service(|_| account_tw());
        let h = s.client().headers(&user()).unwrap();
        for (set, name, other) in [(h.media(), "media-user-token", "x-apple-music-user-token"), (h.license(), "x-apple-music-user-token", "media-user-token")] {
            let get = |n: &str| set.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|(_, v)| v.as_str());
            assert!(get("authorization") == Some(format!("Bearer {}", jwt(NOW + 100)).as_str()));
            assert!(get(name) == Some(USER));
            assert!(get(other).is_none() && get("cookie").is_none());
        }
    }

    /// REQ-ATV-010: `tw` gives `cc=TW`.
    #[test]
    fn region_from_account() {
        let s = Server::service(|_| account_tw());
        let r = account_region(&s.client(), &user(), &mut no_refresh).unwrap();
        assert_eq!((r.storefront.as_str(), r.cc.as_str()), ("tw", "TW"));
        let q = s.requests("me/account");
        assert_eq!(q.len(), 1);
        assert!(header(&q[0], "media-user-token") == Some(USER));
        assert!(header(&q[0], "authorization").is_some() && header(&q[0], "cookie").is_none());
        // The names of APPLETV-OBS6, and only those (`host` and `connection` are HTTP/1.1 itself).
        const OBS6: &[&str] = &[
            "accept", "accept-encoding", "accept-language", "authorization", "media-user-token", "origin", "referer", "sec-ch-ua", "sec-ch-ua-mobile", "sec-ch-ua-platform",
            "sec-fetch-dest", "sec-fetch-mode", "sec-fetch-site", "user-agent",
        ];
        let mut names: Vec<String> = q[0].lines().skip(1).filter_map(|l| l.split_once(':')).map(|(k, _)| k.to_ascii_lowercase()).filter(|k| k != "host" && k != "connection").collect();
        names.sort();
        assert_eq!(names, OBS6);
        for (k, v) in [
            ("origin", "https://tv.apple.com"),
            ("referer", "https://tv.apple.com/"),
            ("sec-ch-ua-mobile", "?0"),
            ("sec-ch-ua-platform", "\"Linux\""),
            ("sec-fetch-dest", "empty"),
            ("sec-fetch-mode", "cors"),
            ("sec-fetch-site", "cross-site"),
        ] {
            assert_eq!(header(&q[0], k), Some(v), "{k}");
        }
        let major = chrome_major(header(&q[0], "user-agent").unwrap());
        assert!(major.parse::<u32>().is_ok());
        assert_eq!(header(&q[0], "sec-ch-ua").unwrap().matches(&format!("v=\"{major}\"")).count(), 2);
    }

    /// REQ-ATV-011 (a): no region is an error, never a default. Only 401 asks for a refresh.
    #[test]
    fn no_region_is_an_error() {
        for (status, body) in [(200, "{}"), (200, "not json"), (200, r#"{"meta":{"subscription":{"storefront":""}}}"#), (403, ""), (500, "")] {
            let s = Server::service(move |_| (status, body.into()));
            let e = account_region(&s.client(), &user(), &mut no_refresh).unwrap_err();
            assert!(matches!(e, AuthError::NoRegion(_)));
            let text = e.to_string();
            assert!(text.starts_with("讀不到帳號的地區") && !text.contains("US"));
        }
    }

    /// A redirect does not take the tokens to another address.
    #[test]
    fn redirect_is_not_followed() {
        let s = Server::service(|_| (302, "/elsewhere".into()));
        assert_eq!(s.client().region_once(&user()), Err(AuthError::NoRegion(Some(302))));
        assert!(s.requests("/elsewhere").is_empty());
    }

    /// REQ-ATV-004: 401, 1 refresh, the request again with the new token.
    #[test]
    fn expired_login_refreshes_once() {
        let s = Server::service(|h| if header(h, "media-user-token") == Some("fresh") { account_tw() } else { (401, String::new()) });
        let n = AtomicUsize::new(0);
        let r = account_region(&s.client(), &user(), &mut || {
            n.fetch_add(1, Ordering::SeqCst);
            Ok(Secret::new("fresh"))
        });
        assert_eq!(r.unwrap().storefront, "tw");
        assert_eq!((n.load(Ordering::SeqCst), s.requests("me/account").len()), (1, 2));
    }

    #[test]
    fn failed_refresh_or_second_401_is_expired() {
        let s = Server::service(|_| (401, String::new()));
        let e = account_region(&s.client(), &user(), &mut || anyhow::bail!("x")).unwrap_err();
        assert_eq!(e.to_string(), "Apple TV 登入已失效，請執行 omniplay login appletv");
        assert_eq!(s.requests("me/account").len(), 1);
        let calls = Arc::new(AtomicUsize::new(0));
        let c2 = calls.clone();
        let e = account_region(&s.client(), &user(), &mut || {
            c2.fetch_add(1, Ordering::SeqCst);
            Ok(Secret::new("fresh"))
        });
        assert_eq!(e, Err(AuthError::LoginExpired));
        assert_eq!((calls.load(Ordering::SeqCst), s.requests("me/account").len()), (1, 3));
    }
}
