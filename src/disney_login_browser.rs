//! Disney+ browser-assisted login (`omniplay login disney`, DEF-DSN-PASSWORD-LOGIN, REQ-DSN-030,
//! lead decision 182 and its additions).
//!
//! The password login does not work: the web login needs reCAPTCHA Enterprise, and making that
//! token in a terminal program would bypass the bot check. The user logs in at a browser window
//! instead; the browser handles reCAPTCHA.
//!
//! Flow:
//! 1. `Pkce::new`: `code_verifier`, `code_challenge` (S256) and `state`, then `auth_url`.
//! 2. A browser opens the URL in a new tab over CDP (`Cdp`):
//!    - `--cdp <host:port>`: an existing Chrome (`WsCdp`, WebSocket of `/json/version`).
//!    - else: the system browser with the login profile of `login_browser` (`--remote-debugging-pipe`
//!      `PipeCdp`, Unix only).
//! 3. `wait_for_code` watches the navigation of that one tab. Only a main frame URL of
//!    `PASSKEY_PAGE` is parsed. The `code` stays in memory, the tab is closed. This page does not
//!    have the `code_verifier`, so it cannot use the `code`.
//! 4. Fallback (no browser, CDP failure, 5 minutes without a `code`): the URL is printed, and the
//!    user pastes the URL after the login at a hidden prompt (`check_pasted`).
//! 5. `disney_auth::exchange_code` trades the `code` for tokens and writes the login data file.
//!
//! CDP commands sent: `Target.setDiscoverTargets`, `Target.createTarget`, `Target.closeTarget`
//! and, for a browser this program started, `Browser.close` (`ALLOWED_METHODS`). No `Network.*`,
//! `Storage.*`, `Runtime.*` or `DOM.*`: no cookie, storage or page content is read. Events of
//! other targets are dropped.
//!
//! Nothing here prints or logs a `code`, a `code_verifier`, a token or the URL after the login.
//! Log lines: `[disney] login browser step=<open|code|token> ok=<0|1>` and, with a fallback,
//! `[disney] login browser fallback=<no-browser|cdp|timeout>`.

pub use crate::login_browser::{Cdp, WsCdp};
#[cfg(unix)]
pub use crate::login_browser::PipeCdp;
use crate::login_browser;
use crate::disney_auth::{self, Http, Prompt, Secret, AUTHORIZE_URL, CLIENT_ID, IDENTITY_REDIRECT_URI};
use anyhow::{anyhow, bail, Result};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rand::RngCore;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::{Duration, Instant};

/// The page the login ends at. Its URL has `code` and `state`.
pub const PASSKEY_PAGE_HOST: &str = "www.disneyplus.com";
pub const PASSKEY_PAGE_PATH: &str = "/identity/login/passkey";
/// How long to wait for the `code` (REQ-DSN-030 (4)).
pub const CODE_TIMEOUT: Duration = Duration::from_secs(300);
/// How long the no-window try of an interactive login may take. The background update of
/// REQ-MSV-084 (DSN-LOGIN-REFRESH) keeps 30 s.
pub const HEADLESS_TIMEOUT: Duration = Duration::from_secs(10);
/// The CDP methods this program sends (REQ-DSN-030 (3), (4)).
pub const ALLOWED_METHODS: &[&str] = &["Target.setDiscoverTargets", "Target.createTarget", "Target.closeTarget", "Browser.close"];

// ---------------------------------------------------------------- PKCE and URLs

/// The values of 1 login try. `verifier` never leaves memory except in the token request.
pub struct Pkce {
    pub verifier: Secret,
    pub challenge: String,
    pub state: String,
}

impl Pkce {
    /// 48 random bytes as `code_verifier` (base64url, no `=`), S256 challenge, 16 random bytes
    /// as hex `state`.
    pub fn new() -> Pkce {
        let mut rng = rand::thread_rng();
        let mut v = [0u8; 48];
        rng.fill_bytes(&mut v);
        let mut s = [0u8; 16];
        rng.fill_bytes(&mut s);
        Pkce::from_bytes(&v, &s)
    }

    fn from_bytes(verifier: &[u8; 48], state: &[u8; 16]) -> Pkce {
        let verifier = URL_SAFE_NO_PAD.encode(verifier);
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let state = state.iter().map(|b| format!("{b:02x}")).collect();
        Pkce { verifier: Secret::new(verifier), challenge, state }
    }

    /// The authorization URL (parameters of the web client, triage 6.1).
    pub fn auth_url(&self) -> String {
        let q = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("client_id", CLIENT_ID)
            .append_pair("redirect_uri", IDENTITY_REDIRECT_URI)
            .append_pair("response_type", "code")
            .append_pair("scope", "openid")
            .append_pair("response_mode", "query")
            .append_pair("state", &self.state)
            .append_pair("code_challenge", &self.challenge)
            .append_pair("code_challenge_method", "S256")
            .finish();
        format!("{AUTHORIZE_URL}?{q}")
    }
}

impl Default for Pkce {
    fn default() -> Self {
        Self::new()
    }
}

/// `code` and `state` of a URL on `PASSKEY_PAGE_HOST`. `Err` text names no value.
struct Redirect {
    code: Option<Secret>,
    state: Option<String>,
}

fn parse_redirect(raw: &str) -> Result<(Redirect, bool), &'static str> {
    let u = url::Url::parse(raw.trim()).map_err(|_| "網址格式不對")?;
    if u.scheme() != "https" || u.host_str() != Some(PASSKEY_PAGE_HOST) {
        return Err("網址的主機不是 www.disneyplus.com");
    }
    let on_page = u.path() == PASSKEY_PAGE_PATH;
    let get = |k: &str| u.query_pairs().find(|(n, v)| n == k && !v.is_empty()).map(|(_, v)| v.into_owned());
    Ok((Redirect { code: get("code").map(Secret::new), state: get("state") }, on_page))
}

/// The URL the user pasted (REQ-DSN-030 (5)): host `www.disneyplus.com`, a `code`, and the same
/// `state`. Otherwise nothing is sent; the message says the reason and no value.
pub fn check_pasted(raw: &str, state: &str) -> Result<Secret> {
    let (r, _) = parse_redirect(raw).map_err(|why| anyhow!("Disney+: {why}，沒有送出。"))?;
    let Some(code) = r.code else { bail!("Disney+: 網址沒有 code，沒有送出。請貼登入完成後的網址。") };
    if r.state.as_deref() != Some(state) {
        bail!("Disney+: 網址的 state 和這次登入不同，沒有送出。請重新執行 omniplay login disney。");
    }
    Ok(code)
}

// ---------------------------------------------------------------- CDP

#[derive(Debug, PartialEq, Eq)]
pub enum Wait {
    /// The tab did not open or the connection broke: paste fallback `cdp`.
    Cdp,
    /// 5 minutes (or the test's time): paste fallback `timeout`.
    Timeout,
    /// The `state` of the page is not this try's. No fallback; the login stops.
    State,
}

struct Ids(u64);

impl Ids {
    fn call(&mut self, cdp: &mut dyn Cdp, method: &str, params: Value) -> Result<u64> {
        debug_assert!(ALLOWED_METHODS.contains(&method));
        self.0 += 1;
        cdp.send(&json!({"id": self.0, "method": method, "params": params}))?;
        Ok(self.0)
    }
}

/// Wait for the answer of `id`. Events that come first are kept in `events`.
fn answer(cdp: &mut dyn Cdp, id: u64, deadline: Instant, events: &mut Vec<Value>) -> Result<Value, Wait> {
    loop {
        let left = deadline.checked_duration_since(Instant::now()).ok_or(Wait::Timeout)?;
        match cdp.recv(left).map_err(|_| Wait::Cdp)? {
            None => return Err(Wait::Timeout),
            Some(m) if m.get("id").and_then(Value::as_u64) == Some(id) => {
                return if m.get("error").is_some() { Err(Wait::Cdp) } else { Ok(m.get("result").cloned().unwrap_or(Value::Null)) };
            }
            Some(m) if m.get("method").is_some() => events.push(m),
            Some(_) => {}
        }
    }
}

/// The `code` of a navigation event of `target`, if the tab went to the passkey page.
/// `Ok(None)`: not this tab, not that page, or no `code` yet.
fn code_of(ev: &Value, target: &str, state: &str) -> Result<Option<Secret>, Wait> {
    let info = match ev.get("method").and_then(Value::as_str) {
        Some("Target.targetInfoChanged" | "Target.targetCreated") => ev.pointer("/params/targetInfo"),
        _ => None,
    };
    let Some(info) = info else { return Ok(None) };
    if info.get("targetId").and_then(Value::as_str) != Some(target) {
        return Ok(None);
    }
    let Some(raw) = info.get("url").and_then(Value::as_str) else { return Ok(None) };
    let Ok((r, on_page)) = parse_redirect(raw) else { return Ok(None) };
    if !on_page {
        return Ok(None);
    }
    let Some(code) = r.code else { return Ok(None) };
    if r.state.as_deref() != Some(state) {
        return Err(Wait::State);
    }
    Ok(Some(code))
}

/// Open `url` in a new tab and wait up to `timeout` for the tab to reach the passkey page with a
/// `code` (REQ-DSN-030 (2), (3)). `log` gets the `step=open` line. The tab is closed on a `code`,
/// on a wrong `state` and on a timeout.
pub fn wait_for_code(cdp: &mut dyn Cdp, url: &str, state: &str, timeout: Duration, log: &dyn Fn(&str)) -> Result<Secret, Wait> {
    let deadline = Instant::now() + timeout;
    let mut ids = Ids(0);
    let mut early = Vec::new();
    let opened = (|| {
        let id = ids.call(cdp, "Target.setDiscoverTargets", json!({"discover": true})).map_err(|_| Wait::Cdp)?;
        answer(cdp, id, deadline, &mut early)?;
        let id = ids.call(cdp, "Target.createTarget", json!({"url": url})).map_err(|_| Wait::Cdp)?;
        let r = answer(cdp, id, deadline, &mut early)?;
        r.get("targetId").and_then(Value::as_str).map(str::to_string).ok_or(Wait::Cdp)
    })();
    let target = match opened {
        Ok(t) => {
            log(&step("open", true));
            t
        }
        Err(w) => {
            log(&step("open", false));
            return Err(w);
        }
    };
    let close = |cdp: &mut dyn Cdp, ids: &mut Ids| {
        let _ = ids.call(cdp, "Target.closeTarget", json!({"targetId": target}));
    };
    let mut pending: std::collections::VecDeque<Value> = early.into();
    let result = loop {
        let ev = match pending.pop_front() {
            Some(e) => e,
            None => {
                let Some(left) = deadline.checked_duration_since(Instant::now()) else { break Err(Wait::Timeout) };
                match cdp.recv(left) {
                    Ok(Some(e)) => e,
                    Ok(None) => break Err(Wait::Timeout),
                    Err(_) => break Err(Wait::Cdp),
                }
            }
        };
        if ev.get("method").and_then(Value::as_str) == Some("Target.targetDestroyed") && ev.pointer("/params/targetId").and_then(Value::as_str) == Some(target.as_str()) {
            // The user closed the tab.
            break Err(Wait::Cdp);
        }
        match code_of(&ev, &target, state) {
            Ok(Some(code)) => break Ok(code),
            Ok(None) => {}
            Err(w) => break Err(w),
        }
    };
    if !matches!(result, Err(Wait::Cdp)) {
        close(cdp, &mut ids);
    }
    result
}

fn step(name: &str, ok: bool) -> String {
    format!("[disney] login browser step={name} ok={}", u8::from(ok))
}

fn fallback_line(kind: &str) -> String {
    format!("[disney] login browser fallback={kind}")
}

#[derive(Debug, PartialEq, Eq)]
pub enum Fallback {
    NoBrowser,
    Cdp,
    Timeout,
}

impl Fallback {
    fn name(&self) -> &'static str {
        match self {
            Fallback::NoBrowser => "no-browser",
            Fallback::Cdp => "cdp",
            Fallback::Timeout => "timeout",
        }
    }
}

/// Where the CDP connection comes from. The real one is `System`; tests give a fake.
pub trait Connector {
    /// `headless`: the background try without a window (only for a browser this program starts).
    fn connect(&self, cdp: Option<&str>, headless: bool) -> Result<Box<dyn Cdp>, Fallback>;
    /// The profile of the old temporary login browser, removed once the fixed one is used
    /// (decision 208). `None`: nothing to remove.
    fn old_profile(&self) -> Option<std::path::PathBuf> {
        None
    }
}

/// `--cdp` address, or the system browser.
pub struct System;

impl Connector for System {
    fn connect(&self, cdp: Option<&str>, headless: bool) -> Result<Box<dyn Cdp>, Fallback> {
        if let Some(addr) = cdp {
            return WsCdp::connect(addr).map(|c| Box::new(c) as Box<dyn Cdp>).map_err(|_| Fallback::Cdp);
        }
        launch_system(headless)
    }
    fn old_profile(&self) -> Option<std::path::PathBuf> {
        Some(crate::platform::cache_home().join("omniplay").join("login-chrome"))
    }
}

/// The fixed login profile `<config>/omniplay/disney/browser/` (mode 700, kept after the login).
fn launch_system(headless: bool) -> Result<Box<dyn Cdp>, Fallback> {
    let bin = login_browser::find_browser().map_err(|_| Fallback::NoBrowser)?;
    let profile = login_browser::profile_dir("disney");
    let c = login_browser::launch(&bin, &profile, headless).map_err(|_| Fallback::NoBrowser)?;
    Ok(Box::new(login_browser::Guarded::new(c, ALLOWED_METHODS, None)))
}

/// Remove the old temporary profile if it is there. Logs `removed old profile` (no path).
fn remove_old_profile(c: &dyn Connector, log: &dyn Fn(&str)) {
    // A relative path (no `HOME`) would point into the current directory: never remove it.
    let Some(old) = c.old_profile().filter(|p| p.is_absolute()) else { return };
    let Ok(meta) = old.symlink_metadata() else { return };
    let removed = if meta.is_dir() {
        std::fs::remove_dir_all(&old).is_ok()
    } else if meta.file_type().is_symlink() {
        std::fs::remove_file(&old).is_ok()
    } else {
        false
    };
    if removed {
        log("[disney] login browser removed old profile");
    }
}

/// 1 try: connect, wait for the `code`, end the browser. `Err(Fallback)`: no `code`.
fn attempt(c: &dyn Connector, cdp: Option<&str>, headless: bool, url: &str, state: &str, timeout: Duration, log: &dyn Fn(&str)) -> Result<Result<Secret, Wait>, Fallback> {
    let mut conn = c.connect(cdp, headless)?;
    let quiet = |_: &str| {};
    let r = wait_for_code(conn.as_mut(), url, state, timeout, if headless { &quiet } else { log });
    conn.finish();
    Ok(r)
}

/// How long the background update of REQ-MSV-084 may take.
pub const REFRESH_TIMEOUT: Duration = Duration::from_secs(30);

/// Set after the first background update of this run; cleared by a re-login (REQ-MSV-084).
static REFRESH_TRIED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A re-login happened: the next expiry may be updated in the background again.
pub fn reset_refresh() {
    REFRESH_TRIED.store(false, std::sync::atomic::Ordering::SeqCst);
}

/// The background update of an expired refresh token, once per run (REQ-MSV-084, REQ-DSN-031):
/// 1 PKCE try in the fixed profile without a window, then the token request. `true`: the login
/// file has new tokens.
pub fn background_refresh() -> bool {
    crate::netflix::once(&REFRESH_TRIED, || {
        let log = |l: &str| eprintln!("{l}");
        refresh_with(&disney_auth::NetHttp::new(), &System, &disney_auth::login_file(), disney_auth::unix_now, REFRESH_TIMEOUT, &log)
    })
}

/// The update with a given transport, connector, file, clock and timeout. Logs step names and
/// `ok` values only.
pub fn refresh_with(http: &dyn Http, c: &dyn Connector, path: &Path, now: fn() -> u64, timeout: Duration, log: &dyn Fn(&str)) -> bool {
    let pkce = Pkce::new();
    let code = match attempt(c, None, true, &pkce.auth_url(), &pkce.state, timeout, log) {
        Ok(Ok(code)) => code,
        _ => {
            log("[disney] background refresh step=code ok=0");
            return false;
        }
    };
    log("[disney] background refresh step=code ok=1");
    let ok = disney_auth::exchange_code(http, &code, &pkce.verifier, path, now).is_ok();
    log(&format!("[disney] background refresh step=token ok={}", u8::from(ok)));
    ok
}

/// `omniplay login disney [--cdp <host:port>]`.
pub fn login(cdp: Option<&str>) -> Result<()> {
    // DEF-DSN-WIN-ENTRY: before the browser. `login_with` is not gated: its tests use fakes.
    if cfg!(windows) {
        return Err(disney_auth::DisneyError::UnsupportedOs.into());
    }
    let log = |l: &str| eprintln!("{l}");
    login_with(&disney_auth::NetHttp::new(), &System, &mut disney_auth::TermPrompt, &disney_auth::login_file(), disney_auth::unix_now, cdp, CODE_TIMEOUT, &log)
}

/// The flow with a given transport, connector, prompt, file, clock and timeout.
#[allow(clippy::too_many_arguments)]
pub fn login_with(http: &dyn Http, c: &dyn Connector, p: &mut dyn Prompt, path: &Path, now: fn() -> u64, cdp: Option<&str>, timeout: Duration, log: &dyn Fn(&str)) -> Result<()> {
    let pkce = Pkce::new();
    let url = pkce.auth_url();
    remove_old_profile(c, log);
    // The web may be logged in already (the fixed profile): try without a window first.
    let mut early = None;
    if cdp.is_none() {
        p.info("正在檢查網頁的登入狀態…");
        match attempt(c, None, true, &url, &pkce.state, timeout.min(HEADLESS_TIMEOUT), log) {
            Ok(Ok(code)) => {
                log("[disney] login browser headless ok=1");
                early = Some(code);
            }
            Ok(Err(Wait::State)) => {
                log(&step("code", false));
                bail!("Disney+: 登入頁的 state 和這次登入不同，沒有送出。請重新執行 omniplay login disney。");
            }
            Ok(Err(_)) => log("[disney] login browser headless ok=0"),
            Err(Fallback::NoBrowser) => {
                log(&step("open", false));
                log(&fallback_line("no-browser"));
                early = Some(paste(p, &url, &pkce.state)?);
            }
            Err(_) => log("[disney] login browser headless ok=0"),
        }
    }
    let browsed = if let Some(code) = early {
        Ok(code)
    } else {
        match c.connect(cdp, false) {
        Err(f) => {
            log(&step("open", false));
            Err(f)
        }
        Ok(mut conn) => {
            p.info("Disney+ 登入：在開出的瀏覽器視窗登入。登入完成後，程式會自己取得結果。");
            let r = wait_for_code(conn.as_mut(), &url, &pkce.state, timeout, log);
            conn.finish();
            match r {
                Ok(code) => {
                    log(&step("code", true));
                    Ok(code)
                }
                Err(Wait::State) => {
                    log(&step("code", false));
                    bail!("Disney+: 登入頁的 state 和這次登入不同，沒有送出。請重新執行 omniplay login disney。");
                }
                Err(Wait::Timeout) => Err(Fallback::Timeout),
                Err(Wait::Cdp) => Err(Fallback::Cdp),
            }
        }
        }
    };
    let code = match browsed {
        Ok(code) => code,
        Err(f) => {
            log(&fallback_line(f.name()));
            paste(p, &url, &pkce.state)?
        }
    };
    let r = disney_auth::exchange_code(http, &code, &pkce.verifier, path, now);
    log(&step("token", r.is_ok()));
    r?;
    p.info(&format!("OK: logged in. Login data saved to {} (mode 600).", path.display()));
    Ok(())
}

/// The paste fallback (REQ-DSN-030 (4), (5)): the URL on stderr, the pasted URL at a hidden prompt.
fn paste(p: &mut dyn Prompt, url: &str, state: &str) -> Result<Secret> {
    p.info("在自己的瀏覽器開下面的網址並登入。登入後，把網址列的網址貼回這裡（輸入時不顯示字元）：");
    p.info(url);
    let pasted = p.hidden("登入後的網址: ")?;
    check_pasted(pasted.expose(), state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disney_auth::{Req, Resp};
    use std::cell::RefCell;
    use std::collections::VecDeque;

    const NOW: u64 = 1_800_000_000;
    const FAKE_CODE: &str = "FAKE-CODE-1234";
    const OTHER_TAB_CODE: &str = "FAKE-OTHER-TAB-CODE";
    const NEW_ACCESS: &str = "FAKE-BL-ACCESS";
    const NEW_REFRESH: &str = "FAKE-BL-REFRESH";

    fn now() -> u64 {
        NOW
    }

    /// A fake browser: answers the commands, then plays `after_create` as events of target `T1`
    /// (or any other target id the event itself names).
    struct FakeCdp {
        sent: Vec<Value>,
        queue: VecDeque<Value>,
        after_create: Vec<Value>,
        finished: bool,
        owned: bool,
        broken: bool,
    }

    impl FakeCdp {
        fn new(events: Vec<Value>) -> FakeCdp {
            FakeCdp { sent: vec![], queue: VecDeque::new(), after_create: events, finished: false, owned: false, broken: false }
        }
        fn methods(&self) -> Vec<String> {
            self.sent.iter().map(|m| m["method"].as_str().unwrap().to_string()).collect()
        }
    }

    impl Cdp for FakeCdp {
        fn send(&mut self, msg: &Value) -> Result<()> {
            if self.broken {
                bail!("broken");
            }
            self.sent.push(msg.clone());
            let id = msg["id"].clone();
            match msg["method"].as_str().unwrap() {
                "Target.createTarget" => {
                    self.queue.push_back(json!({"id": id, "result": {"targetId": "T1"}}));
                    self.queue.extend(self.after_create.drain(..));
                }
                _ => self.queue.push_back(json!({"id": id, "result": {}})),
            }
            Ok(())
        }
        fn recv(&mut self, wait: Duration) -> Result<Option<Value>> {
            if let Some(m) = self.queue.pop_front() {
                return Ok(Some(m));
            }
            std::thread::sleep(wait.min(Duration::from_millis(20)));
            Ok(None)
        }
        fn finish(&mut self) {
            self.finished = true;
            if self.owned {
                self.sent.push(json!({"id": 99, "method": "Browser.close"}));
            }
        }
    }

    fn nav(target: &str, url: &str) -> Value {
        json!({"method": "Target.targetInfoChanged", "params": {"targetInfo": {"targetId": target, "url": url, "type": "page"}}})
    }

    fn passkey(code: &str, state: &str) -> String {
        format!("https://www.disneyplus.com/identity/login/passkey?code={code}&state={state}")
    }

    struct Script {
        status: u16,
        body: Value,
        seen: RefCell<Vec<Req>>,
    }
    impl Http for Script {
        fn send(&self, req: &Req) -> Result<Resp> {
            self.seen.borrow_mut().push(Req { method: req.method, url: req.url.clone(), headers: req.headers.clone(), body: req.body.clone() });
            Ok(Resp { status: self.status, body: self.body.to_string() })
        }
    }
    fn ok_answer() -> Value {
        json!({"access_token": NEW_ACCESS, "refresh_token": NEW_REFRESH, "expires_in": 3600, "refresh_expires_in": 86400, "access_token_type": "Account"})
    }
    fn http(status: u16, body: Value) -> Script {
        Script { status, body, seen: RefCell::new(vec![]) }
    }

    /// Scripted terminal: the pasted URL, and all messages kept.
    struct Term {
        pasted: Option<String>,
        out: Vec<String>,
        asked: bool,
    }
    impl Term {
        fn new(pasted: Option<&str>) -> Term {
            Term { pasted: pasted.map(str::to_string), out: vec![], asked: false }
        }
    }
    impl Prompt for Term {
        fn line(&mut self, _: &str) -> Result<String> {
            panic!("no visible input")
        }
        fn hidden(&mut self, _: &str) -> Result<Secret> {
            self.asked = true;
            Ok(Secret::new(self.pasted.clone().expect("unexpected paste prompt")))
        }
        fn info(&mut self, m: &str) {
            self.out.push(m.to_string());
        }
    }

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("omniplay-dsn-browser-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// The tests need the run's `state` in the fake's events: `FakeCdp` fills `{STATE}` from the
    /// `createTarget` URL.
    fn fix_state(f: &mut FakeCdp, msg: &Value) {
        if msg["method"] == "Target.createTarget" {
            let url = msg["params"]["url"].as_str().unwrap();
            let state = url::Url::parse(url).unwrap().query_pairs().find(|(k, _)| k == "state").unwrap().1.into_owned();
            for e in f.after_create.iter_mut() {
                let s = e.to_string().replace("{STATE}", &state);
                *e = serde_json::from_str(&s).unwrap();
            }
        }
    }

    /// DEF-DSN-WIN-ENTRY: no browser, no request. `--cdp` to a closed port: without the gate the
    /// flow would not open a window either.
    #[cfg(windows)]
    #[test]
    fn windows_login_stops_at_the_entry() {
        let e = login(Some("127.0.0.1:1")).unwrap_err();
        assert_eq!(e.downcast_ref(), Some(&disney_auth::DisneyError::UnsupportedOs));
        assert_eq!(e.to_string(), "Windows 版還不支援 Disney+");
    }

    #[test]
    fn pkce_has_the_right_shape() {
        let a = Pkce::new();
        let b = Pkce::new();
        assert_eq!(a.verifier.expose().len(), 64);
        assert!(!a.verifier.expose().contains('='));
        assert_eq!(a.state.len(), 32);
        assert!(a.state.bytes().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a.state, b.state);
        assert_ne!(a.challenge, b.challenge);
        assert_eq!(a.challenge, URL_SAFE_NO_PAD.encode(Sha256::digest(a.verifier.expose().as_bytes())));
        // RFC 7636 appendix B vector.
        let v = b"\x00".repeat(48);
        let k = Pkce::from_bytes(v.as_slice().try_into().unwrap(), &[0xab; 16]);
        assert_eq!(k.state, "ab".repeat(16));
    }

    /// REQ-DSN-030 (1): the URL has the web client's values, the challenge and the state.
    #[test]
    fn auth_url_has_challenge_and_state() {
        let p = Pkce::new();
        let u = url::Url::parse(&p.auth_url()).unwrap();
        assert_eq!(u.host_str(), Some("login.disney.com"));
        assert_eq!(u.path(), "/authorize");
        let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
        assert_eq!(q["client_id"], "DTCI-DISNEYPLUS.WEB");
        assert_eq!(q["redirect_uri"], "https://login.disney.com/relay/DTCI-DISNEYPLUS.WEB/passkey");
        assert_eq!((q["response_type"].as_str(), q["scope"].as_str(), q["response_mode"].as_str(), q["code_challenge_method"].as_str()), ("code", "openid", "query", "S256"));
        assert_eq!(q["state"], p.state);
        assert_eq!(q["code_challenge"], p.challenge);
        assert!(!p.auth_url().contains(p.verifier.expose()));
    }

    fn wait(events: Vec<Value>, timeout: Duration) -> (Result<Secret, Wait>, FakeCdp, Vec<String>) {
        let mut f = FakeCdp::new(events);
        let logs = RefCell::new(vec![]);
        // Pre-create state handling: `wait_for_code` gets the state "S".
        let mut sink = Hook(&mut f);
        let r = wait_for_code(&mut sink, "https://login.disney.com/authorize?x=1", "S", timeout, &|l| logs.borrow_mut().push(l.to_string()));
        (r, f, logs.into_inner())
    }

    /// Passes through to the fake (a separate type so the borrow ends with the call).
    struct Hook<'a>(&'a mut FakeCdp);
    impl Cdp for Hook<'_> {
        fn send(&mut self, m: &Value) -> Result<()> {
            self.0.send(m)
        }
        fn recv(&mut self, w: Duration) -> Result<Option<Value>> {
            self.0.recv(w)
        }
    }

    /// REQ-DSN-030 (2): the relay page is skipped; the passkey page gives the `code`; the tab is
    /// closed; only the 3 allowed commands are sent.
    #[test]
    fn code_comes_from_the_passkey_page_only() {
        let evs = vec![
            nav("T1", "https://login.disney.com/relay/DTCI-DISNEYPLUS.WEB/passkey?code=RELAY-CODE&state=S"),
            nav("T1", "https://www.disneyplus.com/identity/login/other?code=OTHER&state=S"),
            nav("T1", &passkey(FAKE_CODE, "S")),
        ];
        let (r, f, logs) = wait(evs, Duration::from_secs(5));
        assert_eq!(r.unwrap().expose(), FAKE_CODE);
        assert_eq!(f.methods(), ["Target.setDiscoverTargets", "Target.createTarget", "Target.closeTarget"]);
        assert_eq!(f.sent[2]["params"]["targetId"], "T1");
        assert_eq!(logs, ["[disney] login browser step=open ok=1"]);
    }

    /// REQ-DSN-030 (3): another tab's navigation, with a `code`, is not used.
    #[test]
    fn other_tab_is_ignored() {
        let evs = vec![nav("T2", &passkey(OTHER_TAB_CODE, "S")), nav("T1", &passkey(FAKE_CODE, "S"))];
        let (r, ..) = wait(evs, Duration::from_secs(5));
        assert_eq!(r.unwrap().expose(), FAKE_CODE);
        let (r, f, _) = wait(vec![nav("T2", &passkey(OTHER_TAB_CODE, "S"))], Duration::from_millis(60));
        assert_eq!(r.unwrap_err(), Wait::Timeout);
        // The tab is closed on a timeout too.
        assert_eq!(f.methods().last().unwrap(), "Target.closeTarget");
    }

    #[test]
    fn wrong_state_stops_and_closes_the_tab() {
        let (r, f, _) = wait(vec![nav("T1", &passkey(FAKE_CODE, "OTHER"))], Duration::from_secs(5));
        assert_eq!(r.unwrap_err(), Wait::State);
        assert_eq!(f.methods().last().unwrap(), "Target.closeTarget");
    }

    #[test]
    fn tab_closed_by_the_user_is_a_cdp_fallback() {
        let ev = json!({"method": "Target.targetDestroyed", "params": {"targetId": "T1"}});
        let (r, ..) = wait(vec![ev], Duration::from_secs(5));
        assert_eq!(r.unwrap_err(), Wait::Cdp);
    }

    /// REQ-DSN-030 (4) of the review list: no command reads cookies, storage or page content.
    #[test]
    fn only_allowed_methods_are_sent() {
        let (_, f, _) = wait(vec![nav("T1", &passkey(FAKE_CODE, "S"))], Duration::from_secs(5));
        assert!(f.methods().iter().all(|m| ALLOWED_METHODS.contains(&m.as_str())));
        assert!(ALLOWED_METHODS.iter().all(|m| ["Target.", "Browser.close"].iter().any(|p| m.starts_with(p))));
        for bad in ["Network", "Storage", "Runtime", "DOM", "Page"] {
            assert!(!ALLOWED_METHODS.iter().any(|m| m.starts_with(bad)));
        }
    }

    // A wrapper that fills `{STATE}` so the full-flow tests know the run's state.
    struct StateFill(std::rc::Rc<RefCell<FakeCdp>>);
    impl Cdp for StateFill {
        fn send(&mut self, m: &Value) -> Result<()> {
            let mut f = self.0.borrow_mut();
            fix_state(&mut f, m);
            f.send(m)
        }
        fn recv(&mut self, w: Duration) -> Result<Option<Value>> {
            self.0.borrow_mut().recv(w)
        }
        fn finish(&mut self) {
            self.0.borrow_mut().finish()
        }
    }
    struct FillConn(std::rc::Rc<RefCell<FakeCdp>>, RefCell<Option<Option<String>>>, Option<fn() -> Fallback>);
    impl Connector for FillConn {
        fn connect(&self, cdp: Option<&str>, _headless: bool) -> Result<Box<dyn Cdp>, Fallback> {
            *self.1.borrow_mut() = Some(cdp.map(str::to_string));
            match self.2 {
                Some(f) => Err(f()),
                None => Ok(Box::new(StateFill(self.0.clone()))),
            }
        }
    }

    struct Run {
        res: Result<()>,
        logs: Vec<String>,
        term: Term,
        fake: std::rc::Rc<RefCell<FakeCdp>>,
        http: Script,
        path: std::path::PathBuf,
        asked: Option<Option<String>>,
    }

    fn full(name: &str, cdp: Option<&str>, fake: FakeCdp, fail: Option<fn() -> Fallback>, pasted: Option<&str>, h: Script, timeout: Duration) -> Run {
        let fake = std::rc::Rc::new(RefCell::new(fake));
        let conn = FillConn(fake.clone(), RefCell::new(None), fail);
        let logs = RefCell::new(Vec::new());
        let mut term = Term::new(pasted);
        let path = dir(name).join("login.json");
        let res = login_with(&h, &conn, &mut term, &path, now, cdp, timeout, &|l| logs.borrow_mut().push(l.to_string()));
        let asked = conn.1.borrow().clone();
        Run { res, logs: logs.into_inner(), term, fake, http: h, path, asked }
    }

    fn form(r: &Req) -> std::collections::HashMap<String, String> {
        url::form_urlencoded::parse(r.body.as_ref().unwrap().as_bytes()).into_owned().collect()
    }

    /// REQ-DSN-030 (2), (7): the relay page, then the passkey page. 1 token request with the
    /// grant, the `code`, the same `code_verifier`; the file has the fake token (0600, dir 0700);
    /// no `Browser.close` with `--cdp`; the logs are in order.
    #[test]
    fn full_flow_with_cdp() {
        let evs = vec![nav("T1", "https://login.disney.com/relay/DTCI-DISNEYPLUS.WEB/passkey?code=NOPE&state=x"), nav("T1", &passkey(FAKE_CODE, "{STATE}"))];
        let r = full("fullcdp", Some("127.0.0.1:9336"), FakeCdp::new(evs), None, None, http(200, ok_answer()), Duration::from_secs(5));
        r.res.as_ref().unwrap();
        assert_eq!(r.asked, Some(Some("127.0.0.1:9336".to_string())));
        assert_eq!(r.logs, ["[disney] login browser step=open ok=1", "[disney] login browser step=code ok=1", "[disney] login browser step=token ok=1"]);
        assert!(!r.fake.borrow().methods().contains(&"Browser.close".to_string()));
        assert!(!r.term.asked);
        let seen = r.http.seen.borrow();
        assert_eq!(seen.len(), 1);
        let f = form(&seen[0]);
        assert_eq!(seen[0].url, "https://login.disney.com/token");
        assert_eq!((f["grant_type"].as_str(), f["code"].as_str(), f["client_id"].as_str()), ("authorization_code", FAKE_CODE, "DTCI-DISNEYPLUS.WEB"));
        assert_eq!(f["redirect_uri"], "https://login.disney.com/relay/DTCI-DISNEYPLUS.WEB/passkey");
        // The verifier matches the challenge of the URL that was opened.
        let created = r.fake.borrow().sent.iter().find(|m| m["method"] == "Target.createTarget").unwrap()["params"]["url"].as_str().unwrap().to_string();
        let challenge = url::Url::parse(&created).unwrap().query_pairs().find(|(k, _)| k == "code_challenge").unwrap().1.into_owned();
        assert_eq!(challenge, URL_SAFE_NO_PAD.encode(Sha256::digest(f["code_verifier"].as_bytes())));
        let saved: Value = serde_json::from_slice(&std::fs::read(&r.path).unwrap()).unwrap();
        assert_eq!((saved["accessToken"].as_str(), saved["refreshToken"].as_str(), saved["source"].as_str()), (Some(NEW_ACCESS), Some(NEW_REFRESH), Some("identity")));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&r.path).unwrap().permissions().mode() & 0o777, 0o600);
            assert_eq!(std::fs::metadata(r.path.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
        }
    }

    /// A browser this program started ends after the `code`.
    #[test]
    fn own_browser_is_closed_after_the_code() {
        let mut f = FakeCdp::new(vec![nav("T1", &passkey(FAKE_CODE, "{STATE}"))]);
        f.owned = true;
        let r = full("own", None, f, None, None, http(200, ok_answer()), Duration::from_secs(5));
        r.res.as_ref().unwrap();
        assert_eq!(r.asked, Some(None));
        assert!(r.fake.borrow().finished);
        assert_eq!(r.fake.borrow().methods().last().unwrap(), "Browser.close");
    }

    /// REQ-DSN-030 (5) of the tests: no browser, no CDP, a timeout: each pastes the URL and logs
    /// its `fallback=`.
    #[test]
    fn fallbacks_paste_the_url() {
        let pasted = |s: &str| passkey(FAKE_CODE, s);
        // The state of the run is unknown to the test: read it from the printed URL.
        for (name, fail, broken, want) in [("nb", Some((|| Fallback::NoBrowser) as fn() -> Fallback), false, "no-browser"), ("cdpfail", Some((|| Fallback::Cdp) as fn() -> Fallback), false, "cdp"), ("brk", None, true, "cdp"), ("to", None, false, "timeout")] {
            let mut f = FakeCdp::new(vec![]);
            f.broken = broken;
            let fake = std::rc::Rc::new(RefCell::new(f));
            let conn = FillConn(fake.clone(), RefCell::new(None), fail);
            let logs = RefCell::new(Vec::new());
            let h = http(200, ok_answer());
            let path = dir(name).join("login.json");
            let mut term = AutoPaste { out: vec![], url: None, pasted: pasted("{S}") };
            let res = login_with(&h, &conn, &mut term, &path, now, None, Duration::from_millis(60), &|l| logs.borrow_mut().push(l.to_string()));
            res.unwrap();
            let logs = logs.into_inner();
            assert!(logs.contains(&format!("[disney] login browser fallback={want}")), "{name}: {logs:?}");
            assert_eq!(logs.last().unwrap(), "[disney] login browser step=token ok=1");
            assert_eq!(h.seen.borrow().len(), 1);
            assert!(path.exists());
        }
    }

    /// A connector that records `(cdp, headless)` of each call, makes `profile` (the fixed profile)
    /// and hands out the fakes in order. `old` is the old temporary profile.
    struct Seq {
        fakes: RefCell<VecDeque<std::rc::Rc<RefCell<FakeCdp>>>>,
        calls: RefCell<Vec<(Option<String>, bool)>>,
        profile: std::path::PathBuf,
        old: std::path::PathBuf,
    }
    impl Connector for Seq {
        fn connect(&self, cdp: Option<&str>, headless: bool) -> Result<Box<dyn Cdp>, Fallback> {
            self.calls.borrow_mut().push((cdp.map(str::to_string), headless));
            std::fs::create_dir_all(&self.profile).unwrap();
            let f = self.fakes.borrow_mut().pop_front().expect("a fake per connect");
            Ok(Box::new(StateFill(f)))
        }
        fn old_profile(&self) -> Option<std::path::PathBuf> {
            Some(self.old.clone())
        }
    }

    fn seq(name: &str, fakes: Vec<FakeCdp>) -> Seq {
        let base = dir(name);
        let old = base.join(".cache/omniplay/login-chrome");
        std::fs::create_dir_all(old.join("Default")).unwrap();
        Seq { fakes: RefCell::new(fakes.into_iter().map(|f| std::rc::Rc::new(RefCell::new(f))).collect()), calls: RefCell::new(vec![]), profile: base.join(".config/omniplay/disney/browser"), old }
    }

    fn run_seq(s: &Seq, name: &str, timeout: Duration) -> (Result<()>, Vec<String>) {
        let logs = RefCell::new(Vec::new());
        let h = http(200, ok_answer());
        let mut term = Term::new(None);
        let path = s.profile.parent().unwrap().join(format!("{name}.json"));
        let res = login_with(&h, s, &mut term, &path, now, None, timeout, &|l| logs.borrow_mut().push(l.to_string()));
        (res, logs.into_inner())
    }

    /// Decision 208: the profile is `disney/browser/`, not a temporary directory.
    #[test]
    fn profile_args_use_the_fixed_dir_and_headless() {
        let p = login_browser::profile_dir("disney");
        assert!(p.ends_with("omniplay/disney/browser"), "{p:?}");
        let a = login_browser::browser_args(&p, true);
        assert!(a.contains(&format!("--user-data-dir={}", p.display())));
        assert!(a.contains(&"--headless=new".to_string()));
        assert!(!a.contains(&"--new-window".to_string()));
    }

    /// The web is logged in: the 1st try is headless and ends the login. 1 connect, no window.
    /// The fixed profile is still there afterwards.
    #[test]
    fn logged_in_web_finishes_in_the_background() {
        let s = seq("bg", vec![FakeCdp::new(vec![nav("T1", &passkey(FAKE_CODE, "{STATE}"))])]);
        let (res, logs) = run_seq(&s, "bg", Duration::from_secs(5));
        res.unwrap();
        assert_eq!(*s.calls.borrow(), [(None, true)]);
        assert!(logs.contains(&"[disney] login browser headless ok=1".to_string()), "{logs:?}");
        assert!(s.profile.is_dir());
    }

    /// REQ-MSV-084: a `code` in the no-window try gives new tokens; 1 headless connect; the logs
    /// have step names and ok values only.
    #[test]
    fn refresh_with_code_updates_the_tokens() {
        let s = seq("rf1", vec![FakeCdp::new(vec![nav("T1", &passkey(FAKE_CODE, "{STATE}"))])]);
        let h = http(200, ok_answer());
        let logs = RefCell::new(Vec::new());
        let path = s.profile.parent().unwrap().join("rf1.json");
        assert!(refresh_with(&h, &s, &path, now, Duration::from_secs(5), &|l| logs.borrow_mut().push(l.to_string())));
        assert_eq!(*s.calls.borrow(), [(None, true)]);
        assert_eq!(h.seen.borrow().len(), 1);
        assert!(path.exists());
        let logs = logs.into_inner();
        assert_eq!(logs, ["[disney] background refresh step=code ok=1", "[disney] background refresh step=token ok=1"]);
        assert!(logs.iter().all(|l| !l.contains(FAKE_CODE) && !l.contains(NEW_ACCESS) && !l.contains(NEW_REFRESH)));
    }

    /// No `code` before the timeout: false, no token request, no window.
    #[test]
    fn refresh_without_code_fails() {
        let s = seq("rf2", vec![FakeCdp::new(vec![])]);
        let h = http(200, ok_answer());
        let logs = RefCell::new(Vec::new());
        let path = s.profile.parent().unwrap().join("rf2.json");
        assert!(!refresh_with(&h, &s, &path, now, Duration::from_millis(60), &|l| logs.borrow_mut().push(l.to_string())));
        assert_eq!(*s.calls.borrow(), [(None, true)]);
        assert!(h.seen.borrow().is_empty());
        assert!(!path.exists());
        assert_eq!(logs.into_inner(), ["[disney] background refresh step=code ok=0"]);
    }

    /// 1 try per run; a re-login (`reset_refresh`) allows 1 more.
    #[test]
    fn refresh_runs_once_until_reset() {
        let tried = std::sync::atomic::AtomicBool::new(false);
        let mut n = 0;
        assert!(!crate::netflix::once(&tried, || { n += 1; false }));
        assert!(!crate::netflix::once(&tried, || { n += 1; true }));
        assert_eq!(n, 1);
        tried.store(false, std::sync::atomic::Ordering::SeqCst);
        assert!(crate::netflix::once(&tried, || { n += 1; true }));
        assert_eq!(n, 2);
    }

    /// The web needs a login: the headless try ends without a `code`, then a window opens.
    #[test]
    fn web_login_needed_opens_a_window() {
        let s = seq("win", vec![FakeCdp::new(vec![]), FakeCdp::new(vec![nav("T1", &passkey(FAKE_CODE, "{STATE}"))])]);
        let (res, logs) = run_seq(&s, "win", Duration::from_millis(80));
        res.unwrap();
        assert_eq!(*s.calls.borrow(), [(None, true), (None, false)]);
        assert!(logs.contains(&"[disney] login browser headless ok=0".to_string()), "{logs:?}");
        assert!(s.profile.is_dir());
    }

    /// No `HOME`: the old profile path is relative. Nothing in the current directory is removed.
    #[test]
    fn relative_old_profile_is_not_removed() {
        let mut s = seq("rel", vec![FakeCdp::new(vec![nav("T1", &passkey(FAKE_CODE, "{STATE}"))])]);
        let rel = std::path::PathBuf::from(format!("omniplay-rel-old-{}", std::process::id()));
        std::fs::create_dir_all(&rel).unwrap();
        s.old = rel.clone();
        let (res, logs) = run_seq(&s, "rel", Duration::from_secs(5));
        let kept = rel.is_dir();
        let _ = std::fs::remove_dir_all(&rel);
        res.unwrap();
        assert!(kept);
        assert!(!logs.iter().any(|l| l.ends_with("removed old profile")), "{logs:?}");
    }

    /// The old profile as a symlink: only the link goes.
    #[cfg(unix)]
    #[test]
    fn symlink_old_profile_removes_only_the_link() {
        let s = seq("sym", vec![FakeCdp::new(vec![nav("T1", &passkey(FAKE_CODE, "{STATE}"))])]);
        let target = s.old.parent().unwrap().join("target-keep");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::remove_dir_all(&s.old).unwrap();
        std::os::unix::fs::symlink(&target, &s.old).unwrap();
        let (res, _) = run_seq(&s, "sym", Duration::from_secs(5));
        res.unwrap();
        assert!(s.old.symlink_metadata().is_err());
        assert!(target.is_dir());
    }

    /// The old temporary profile is removed and logged once; the fixed one stays.
    #[test]
    fn old_profile_is_removed() {
        let s = seq("old", vec![FakeCdp::new(vec![nav("T1", &passkey(FAKE_CODE, "{STATE}"))])]);
        assert!(s.old.is_dir());
        let (res, logs) = run_seq(&s, "old", Duration::from_secs(5));
        res.unwrap();
        assert!(!s.old.exists());
        assert_eq!(logs.iter().filter(|l| l.ends_with("removed old profile")).count(), 1, "{logs:?}");
        assert!(logs.iter().all(|l| !l.contains("login-chrome") && !l.contains('/')));
    }

    /// Reads the state from the printed authorization URL and pastes a URL with it.
    struct AutoPaste {
        out: Vec<String>,
        url: Option<String>,
        pasted: String,
    }
    impl Prompt for AutoPaste {
        fn line(&mut self, _: &str) -> Result<String> {
            panic!()
        }
        fn hidden(&mut self, _: &str) -> Result<Secret> {
            let u = url::Url::parse(self.url.as_ref().expect("the URL is printed first")).unwrap();
            let state = u.query_pairs().find(|(k, _)| k == "state").unwrap().1.into_owned();
            Ok(Secret::new(self.pasted.replace("{S}", &state)))
        }
        fn info(&mut self, m: &str) {
            if m.starts_with("https://login.disney.com/authorize") {
                self.url = Some(m.to_string());
            }
            self.out.push(m.to_string());
        }
    }

    /// REQ-DSN-030 (6): a pasted URL with another `state`, no `code` or another host sends nothing,
    /// fails, and leaves the file as it is.
    #[test]
    fn bad_pasted_urls_send_nothing() {
        for (i, bad) in ["https://www.disneyplus.com/identity/login/passkey?code=C&state=other", "https://www.disneyplus.com/identity/login/passkey?state={S}", "https://evil.example/identity/login/passkey?code=C&state={S}", "not a url", "http://www.disneyplus.com/identity/login/passkey?code=C&state={S}"].iter().enumerate() {
            let fake = std::rc::Rc::new(RefCell::new(FakeCdp::new(vec![])));
            let conn = FillConn(fake, RefCell::new(None), Some(|| Fallback::NoBrowser));
            let h = http(200, ok_answer());
            let path = dir(&format!("bad{i}")).join("login.json");
            let mut term = AutoPaste { out: vec![], url: None, pasted: bad.to_string() };
            let e = login_with(&h, &conn, &mut term, &path, now, None, Duration::from_millis(50), &|_| {}).unwrap_err();
            assert!(h.seen.borrow().is_empty(), "{bad}");
            assert!(!path.exists());
            let msg = format!("{e:#}");
            assert!(!msg.contains("code=C") && !msg.contains("=other"), "{msg}");
        }
    }

    /// REQ-DSN-030 (8): a failed grant leaves an existing file as it is; stderr has the HTTP status.
    #[test]
    fn failed_exchange_keeps_the_file() {
        let path = dir("fail").join("login.json");
        let old = disney_auth::Tokens { access: Secret::new("OLD-A"), refresh: Secret::new("OLD-R"), expires_at: 5 };
        disney_auth::save_tokens(&path, &old).unwrap();
        let before = std::fs::read(&path).unwrap();
        for h in [http(400, json!({"error": "invalid_grant"})), http(200, json!({"access_token": "A", "refresh_token": "R", "access_token_type": "Device"}))] {
            let fake = std::rc::Rc::new(RefCell::new(FakeCdp::new(vec![nav("T1", &passkey(FAKE_CODE, "{STATE}"))])));
            let conn = FillConn(fake, RefCell::new(None), None);
            let logs = RefCell::new(vec![]);
            let mut term = Term::new(None);
            let e = login_with(&h, &conn, &mut term, &path, now, Some("h:1"), Duration::from_secs(5), &|l| logs.borrow_mut().push(l.to_string())).unwrap_err();
            assert_eq!(std::fs::read(&path).unwrap(), before);
            assert_eq!(logs.borrow().last().unwrap(), "[disney] login browser step=token ok=0");
            let msg = format!("{e:#}");
            if h.status != 200 {
                assert!(msg.contains("HTTP 400"), "{msg}");
            }
            assert!(!msg.contains(FAKE_CODE));
        }
    }

    /// REQ-DSN-030 (9): the fake code, the fake token and the URL are in no message or log.
    #[test]
    fn no_secret_in_output() {
        let r = full("quiet", Some("h:1"), FakeCdp::new(vec![nav("T1", &passkey(FAKE_CODE, "{STATE}"))]), None, None, http(200, ok_answer()), Duration::from_secs(5));
        r.res.as_ref().unwrap();
        let all = format!("{:?}{:?}", r.logs, r.term.out);
        for s in [FAKE_CODE, NEW_ACCESS, NEW_REFRESH, "identity/login/passkey", "code_verifier"] {
            assert!(!all.contains(s), "{s}");
        }
    }

    #[test]
    fn check_pasted_accepts_the_right_url() {
        assert_eq!(check_pasted(&format!(" {} ", passkey(FAKE_CODE, "S")), "S").unwrap().expose(), FAKE_CODE);
        // Any page of the host with `code` and `state` is accepted for the paste.
        assert!(check_pasted("https://www.disneyplus.com/home?code=C&state=S", "S").is_ok());
    }

    #[cfg(unix)]
    mod pipe {
        use super::*;
        use std::os::fd::FromRawFd;

        fn pipe() -> (std::fs::File, std::fs::File) {
            let mut fds = [0i32; 2];
            assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
            unsafe { (std::fs::File::from_raw_fd(fds[0]), std::fs::File::from_raw_fd(fds[1])) }
        }

        /// NUL-terminated messages both ways; a message split over reads; a timeout gives `None`.
        #[test]
        fn framing() {
            let (cmd_r, cmd_w) = pipe();
            let (res_r, mut res_w) = pipe();
            let mut c = PipeCdp::from_files(cmd_w, res_r, None);
            c.send(&json!({"id": 1, "method": "Target.setDiscoverTargets"})).unwrap();
            let mut got = vec![0u8; 256];
            let n = std::io::Read::read(&mut &cmd_r, &mut got).unwrap();
            assert_eq!(*got[..n].last().unwrap(), 0);
            assert_eq!(serde_json::from_slice::<Value>(&got[..n - 1]).unwrap()["id"], 1);
            assert_eq!(c.recv(Duration::from_millis(20)).unwrap(), None);
            std::io::Write::write_all(&mut res_w, b"{\"id\":1,\"res").unwrap();
            assert_eq!(c.recv(Duration::from_millis(20)).unwrap(), None);
            std::io::Write::write_all(&mut res_w, b"ult\":{}}\0{\"method\":\"A.b\"}\0").unwrap();
            assert_eq!(c.recv(Duration::from_secs(1)).unwrap().unwrap()["id"], 1);
            assert_eq!(c.recv(Duration::from_secs(1)).unwrap().unwrap()["method"], "A.b");
            drop(res_w);
            assert!(c.recv(Duration::from_secs(1)).is_err());
        }

        /// `finish` sends `Browser.close`.
        #[test]
        fn finish_closes_the_browser() {
            let (cmd_r, cmd_w) = pipe();
            let (res_r, _res_w) = pipe();
            let mut c = PipeCdp::from_files(cmd_w, res_r, None);
            c.finish();
            let mut got = vec![0u8; 256];
            let n = std::io::Read::read(&mut &cmd_r, &mut got).unwrap();
            assert_eq!(serde_json::from_slice::<Value>(&got[..n - 1]).unwrap()["method"], "Browser.close");
        }
    }
}
