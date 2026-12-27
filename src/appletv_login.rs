//! Apple TV login with the dedicated browser profile (APPLETV-LOGIN, REQ-ATV-001, 002, 004, lead decision 208).
//!
//! The user logs in at the service's own page in a browser on the profile
//! `<config>/omniplay/appletv/browser`. This module only reads cookies of `https://tv.apple.com/`
//! over CDP and keeps the names of `COOKIE_NAMES`; every other cookie is dropped. The login data
//! is `$XDG_CONFIG_HOME/omniplay/appletv/cookies.json` (directory 700, file 600, written to a
//! temporary file and renamed). Only step names and the count of names are printed.
//! No paste login: without a browser the login fails.
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use crate::appletv_auth::{account_region, Client};
use crate::disney_auth::Secret;
use crate::login_browser::{self, Cdp, Guarded, GET_COOKIES, NO_BROWSER};
use crate::youtube_login::{Clock, SysClock, LOGIN_TIMEOUT, REFRESH_TIMEOUT};

const FILE: &str = "cookies.json";
/// The page of the login. The sign-in button is on it; it has no address of its own.
const HOME_URL: &str = "https://tv.apple.com/";
const DOMAIN: &str = "tv.apple.com";
/// The cookie that exists only after a login; its value is the user token.
const LOGIN_COOKIE: &str = "media-user-token";
/// The account cookie that the page can set some seconds after the login (DEF-ATV-NOUSER).
const USER_COOKIE: &str = "pldfltcid";
/// The only cookies that are kept (REQ-ATV-002, APPLETV-OBS4 section 1.2).
pub const COOKIE_NAMES: &[&str] = &[LOGIN_COOKIE, "mut-refresh", "pltvcid", "pldfltcid", "itua", "itspod", "vrep", "cmrc_shld_mk_ck", "geo"];
/// CDP methods of this login. `Network.getCookies` is added by `login_browser::check_method`.
const ALLOWED_METHODS: &[&str] = &["Target.createTarget", "Target.attachToTarget", "Browser.close"];
const POLL: Duration = Duration::from_secs(2);
/// The background update reads the cookies after the page had this time to load.
const PAGE_LOAD: Duration = Duration::from_secs(5);
const ANSWER_WAIT: Duration = Duration::from_secs(10);
/// How long the login of the user waits for `USER_COOKIE` after it is accepted, on top of `LOGIN_TIMEOUT`.
const USER_WAIT: Duration = Duration::from_secs(20);
/// Shown on stdout before that wait.
const USER_WAIT_TEXT: &str = "登入完成，正在讀取帳號資料，最多 20 秒，請不要關閉視窗。";
/// Text of `--check` without login data.
pub const NOT_LOGGED_IN: &str = "[appletv] not logged in";
/// Log line of a background update that ended after a logout.
const REFRESH_SKIPPED: &str = "[appletv] refresh skipped: logged out";

/// `launch(headless)`: a browser on the login profile. `Ok(None)`: no browser is installed.
type Launch<'a> = dyn FnMut(bool) -> Result<Option<Box<dyn Cdp>>> + 'a;
/// `then(cdp, clock, id, session, accepted)`: runs after the accepted login, before the browser is closed.
type Then<'a, T> = &'a dyn Fn(&mut dyn Cdp, &dyn Clock, &mut u64, &str, Cookies) -> T;

/// `$XDG_CONFIG_HOME/omniplay/appletv`.
pub fn login_dir() -> PathBuf {
    crate::userenv::state_dirs().config.join("appletv")
}

/// The login data: allowed cookie names with their values. `Debug` shows only the count.
#[derive(Clone, PartialEq, Eq)]
pub struct Cookies(BTreeMap<String, String>);

impl std::fmt::Debug for Cookies {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Cookies({} names)", self.0.len())
    }
}

impl Cookies {
    /// Keeps the allowed names. `None` without the login cookie. A value that cannot be a header
    /// value is dropped.
    fn from_pairs<'a>(pairs: impl Iterator<Item = (&'a str, &'a str)>) -> Option<Cookies> {
        let m: BTreeMap<String, String> = pairs
            .filter(|(n, v)| COOKIE_NAMES.contains(n) && !v.is_empty() && v.bytes().all(|b| (0x20..=0x7e).contains(&b)))
            .map(|(n, v)| (n.to_string(), v.to_string()))
            .collect();
        m.contains_key(LOGIN_COOKIE).then_some(Cookies(m))
    }

    /// The user token (REQ-ATV-003 (a)).
    pub fn user_token(&self) -> Secret {
        Secret::new(self.0[LOGIN_COOKIE].clone())
    }

    /// The value of an allowed cookie.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    /// For the log: is `USER_COOKIE` there.
    fn user(&self) -> &'static str {
        if self.get(USER_COOKIE).is_some() { "yes" } else { "no" }
    }

    /// How many names there are.
    pub fn count(&self) -> usize {
        self.0.len()
    }
}

/// The login data in `dir`. `None`: no file, not readable, or no login cookie in it.
pub fn load(dir: &Path) -> Option<Cookies> {
    let m: BTreeMap<String, String> = serde_json::from_slice(&std::fs::read(dir.join(FILE)).ok()?).ok()?;
    Cookies::from_pairs(m.iter().map(|(n, v)| (n.as_str(), v.as_str())))
}

fn lock(dir: &Path) -> Result<std::fs::File> {
    crate::msl::lock_login_file(&dir.join(FILE)).context("lock the Apple TV login data")
}

/// The login of the user: makes the file when it is not there.
fn save(dir: &Path, c: &Cookies) -> Result<()> {
    crate::fsperm::dir(std::fs::DirBuilder::new().recursive(true), 0o700).create(dir).context("create the Apple TV login directory")?;
    crate::fsperm::set(dir, 0o700)?;
    let _lock = lock(dir)?;
    write_file(dir, c)
}

/// The background update: a file that is gone under the lock (a logout, `browse_accounts::logout`)
/// is not made again. `Ok(false)`: logged out, nothing is written.
fn save_update(dir: &Path, c: &Cookies) -> Result<bool> {
    let file = dir.join(FILE);
    // Already logged out: no lock file is made.
    if !file.exists() {
        return Ok(false);
    }
    let _lock = lock(dir)?;
    if !file.exists() {
        return Ok(false);
    }
    write_file(dir, c)?;
    Ok(true)
}

/// Call it with the lock held. `rename_own`: the browse window does not take a background update
/// for a new login.
fn write_file(dir: &Path, c: &Cookies) -> Result<()> {
    let tmp = dir.join(format!(".{FILE}.tmp"));
    let _ = std::fs::remove_file(&tmp);
    let r = write_tmp(&tmp, c).and_then(|()| crate::disney_auth::rename_own(&tmp, &dir.join(FILE)).context("write the Apple TV login data"));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

fn write_tmp(tmp: &Path, c: &Cookies) -> Result<()> {
    let mut f = crate::fsperm::open(std::fs::OpenOptions::new().write(true).create_new(true), 0o600).open(tmp).context("write the Apple TV login data")?;
    std::io::Write::write_all(&mut f, &serde_json::to_vec(&c.0)?)?;
    f.sync_all()?;
    Ok(())
}

// ---------------------------------------------------------------- the browser

fn step(name: &str, ok: bool) {
    eprintln!("[login] appletv step={name} ok={ok}");
}

fn call(cdp: &mut dyn Cdp, id: &mut u64, session: Option<&str>, method: &str, params: Value) -> Result<Value> {
    *id += 1;
    let mut m = json!({"id": *id, "method": method, "params": params});
    if let Some(s) = session {
        m["sessionId"] = json!(s);
    }
    cdp.send(&m)?;
    loop {
        match cdp.recv(ANSWER_WAIT)? {
            Some(r) if r.get("id").and_then(Value::as_u64) == Some(*id) => {
                if r.get("error").is_some() {
                    bail!("CDP {method} failed");
                }
                return Ok(r.get("result").cloned().unwrap_or(Value::Null));
            }
            Some(_) => {}
            None => bail!("CDP {method}: no answer"),
        }
    }
}

fn open_session(cdp: &mut dyn Cdp, id: &mut u64) -> Result<String> {
    let r = call(cdp, id, None, "Target.createTarget", json!({"url": HOME_URL}))?;
    let target = r.get("targetId").and_then(Value::as_str).ok_or_else(|| anyhow!("CDP: no targetId"))?.to_string();
    let r = call(cdp, id, None, "Target.attachToTarget", json!({"targetId": target, "flatten": true}))?;
    r.get("sessionId").and_then(Value::as_str).map(str::to_string).ok_or_else(|| anyhow!("CDP: no sessionId"))
}

/// The allowed cookies of the page. `None` without a login.
fn read_cookies(cdp: &mut dyn Cdp, id: &mut u64, session: &str) -> Result<Option<Cookies>> {
    let r = call(cdp, id, Some(session), GET_COOKIES, json!({"urls": [HOME_URL]}))?;
    let mut list = r.get("cookies").and_then(Value::as_array).cloned().unwrap_or_default();
    // `itspod` can be there for `.apple.com` and `.tv.apple.com`: the longer domain comes last
    // and is the one that is kept.
    list.sort_by_key(|c| c.get("domain").and_then(Value::as_str).map_or(0, str::len));
    Ok(Cookies::from_pairs(list.iter().filter_map(|c| Some((c.get("name")?.as_str()?, c.get("value")?.as_str()?)))))
}

/// Open the page and read the cookies every 2 s until `accept` takes the login. The caller
/// writes the login data. `Ok(None)`: no accepted login within `timeout`. The browser is closed on every path.
/// `accept` is asked 1 time per user token. The result is the one of `then`.
fn wait_login<T>(cdp: &mut dyn Cdp, clock: &dyn Clock, timeout: Duration, first: Duration, accept: &dyn Fn(&Cookies) -> bool, then: Then<T>) -> Result<Option<T>> {
    let r = wait_inner(cdp, clock, timeout, first, accept, then);
    step("cookie", matches!(r, Ok(Some(_))));
    cdp.finish();
    r
}

fn wait_inner<T>(cdp: &mut dyn Cdp, clock: &dyn Clock, timeout: Duration, first: Duration, accept: &dyn Fn(&Cookies) -> bool, then: Then<T>) -> Result<Option<T>> {
    let start = clock.now();
    let mut id = 0;
    let session = open_session(cdp, &mut id);
    step("open", session.is_ok());
    let session = session?;
    clock.sleep(first);
    let mut refused: Option<String> = None;
    loop {
        if let Some(c) = read_cookies(cdp, &mut id, &session)?.filter(|c| refused.as_deref() != c.get(LOGIN_COOKIE)) {
            if accept(&c) {
                return Ok(Some(then(cdp, clock, &mut id, &session, c)));
            }
            refused = c.get(LOGIN_COOKIE).map(str::to_string);
        }
        if clock.now().saturating_sub(start) >= timeout {
            return Ok(None);
        }
        clock.sleep(POLL);
    }
}

/// Read the cookies again until `USER_COOKIE` is there, at most `USER_WAIT`. Gives the login data
/// and the second after the accepted login at which the cookie was read. Only a read with the
/// accepted user token counts. Without the cookie, or when the browser is gone, the accepted
/// login data stays: the login is complete without it.
fn wait_user(cdp: &mut dyn Cdp, clock: &dyn Clock, id: &mut u64, session: &str, c: Cookies) -> (Cookies, Option<u64>) {
    if c.get(USER_COOKIE).is_some() {
        return (c, Some(0));
    }
    println!("{USER_WAIT_TEXT}");
    let start = clock.now();
    let waited = || clock.now().saturating_sub(start);
    while waited() < USER_WAIT {
        clock.sleep(POLL);
        let Ok(new) = read_cookies(cdp, id, session) else { break };
        if let Some(new) = new.filter(|n| n.get(LOGIN_COOKIE) == c.get(LOGIN_COOKIE) && n.get(USER_COOKIE).is_some()) {
            return (new, Some(waited().as_secs()));
        }
    }
    (c, None)
}

fn launch_real(headless: bool) -> Result<Option<Box<dyn Cdp>>> {
    let Ok(bin) = login_browser::find_browser() else { return Ok(None) };
    let c = login_browser::launch(&bin, &login_browser::profile_dir("appletv"), headless)?;
    Ok(Some(guard(c)))
}

fn guard(c: Box<dyn Cdp>) -> Box<dyn Cdp> {
    Box::new(Guarded::new(c, ALLOWED_METHODS, Some(DOMAIN)))
}

// ---------------------------------------------------------------- login

/// `omniplay login appletv` (REQ-ATV-001). The error text is for the user.
pub fn login() -> Result<()> {
    let client = Client::production();
    let line = login_with(&mut launch_real, &login_dir(), &SysClock::new(), &|c| still_valid(&client, c))?;
    eprintln!("{line}");
    Ok(())
}

/// False when the service refuses the login (HTTP 401). The profile keeps an expired cookie:
/// without this question a new login would end at once with the expired one. Any other failure
/// does not stop the login.
fn still_valid(client: &Client, c: &Cookies) -> bool {
    let Ok((status, _)) = client.account(&c.user_token()) else { return true };
    eprintln!("[appletv] login check status={}", status.map_or("none".to_string(), |s| s.to_string()));
    let ok = status != Some(401);
    if !ok {
        eprintln!("這個設定檔的 Apple TV 登入已失效。請在視窗內登出，再登入 1 次。");
    }
    ok
}

/// Gives the log line of the login.
fn login_with(launch: &mut Launch, dir: &Path, clock: &dyn Clock, accept: &dyn Fn(&Cookies) -> bool) -> Result<String> {
    let Some(mut cdp) = launch(false)? else { bail!(NO_BROWSER) };
    println!("omniplay 會開一個專用瀏覽器視窗。請在視窗內按網頁的登入按鈕，再登入。");
    let Some((c, after)) = wait_login(&mut cdp, clock, LOGIN_TIMEOUT, Duration::ZERO, accept, &wait_user)? else {
        bail!("5 分鐘內沒有登入，瀏覽器已關閉。請再執行 omniplay login appletv");
    };
    save(dir, &c)?;
    let after = after.map_or("none".to_string(), |s| s.to_string());
    Ok(format!("[appletv] login ok names={} user={} user_after_s={after}", c.count(), c.user()))
}

// ---------------------------------------------------------------- background update

/// Background update (REQ-ATV-004, REQ-MSV-084): 1 headless browser on the login profile, limit
/// 30 s, 1 try per login.
struct Refresher {
    /// SHA-256 of the user token of the login that had its try: the refused one, then the one the
    /// update wrote. Another token in the login data is a new login of the user, which has its own
    /// try. The token itself is not kept.
    tried: Option<[u8; 32]>,
}

fn token_hash(c: &Cookies) -> [u8; 32] {
    Sha256::digest(c.0[LOGIN_COOKIE].as_bytes()).into()
}

impl Refresher {
    /// A user token other than the one in the login data. The old one was refused, so the update
    /// waits for the page to renew it.
    fn refresh(&mut self, launch: &mut Launch, dir: &Path, clock: &dyn Clock, log: &dyn Fn(&str)) -> Result<Secret> {
        let Some(old) = load(dir) else { bail!("Apple TV: no login data") };
        if self.tried == Some(token_hash(&old)) {
            bail!("Apple TV: the background update was already tried");
        }
        self.tried = Some(token_hash(&old));
        let Some(mut cdp) = launch(true)? else { bail!(NO_BROWSER) };
        let new = wait_login(&mut cdp, clock, REFRESH_TIMEOUT, PAGE_LOAD, &|c| c.get(LOGIN_COOKIE) != old.get(LOGIN_COOKIE), &|_, _, _, _, c| c)?;
        let Some(new) = new else { bail!("Apple TV: the background update found no new login") };
        if !save_update(dir, &new)? {
            log(REFRESH_SKIPPED);
            bail!("Apple TV: logged out");
        }
        self.tried = Some(token_hash(&new));
        Ok(new.user_token())
    }
}

/// The background update of this process: at most 1 per login (shared by the login check and playback).
/// Gives the new user token.
pub fn refresh_once() -> Result<Secret> {
    static SHARED: Mutex<Refresher> = Mutex::new(Refresher { tried: None });
    SHARED.lock().unwrap_or_else(|e| e.into_inner()).refresh(&mut launch_real, &login_dir(), &SysClock::new(), &|l| eprintln!("{l}"))
}

// ---------------------------------------------------------------- check

/// `omniplay login appletv --check`: the line for stdout. No window, no playback.
pub fn check() -> Result<String> {
    check_with(&login_dir(), &Client::production(), &mut refresh_once)
}

fn check_with(dir: &Path, client: &Client, refresh: &mut dyn FnMut() -> Result<Secret>) -> Result<String> {
    let c = load(dir).ok_or_else(|| anyhow!(NOT_LOGGED_IN))?;
    let r = account_region(client, &c.user_token(), refresh)?;
    // The update can change the names.
    let c = load(dir).unwrap_or(c);
    Ok(format!("[appletv] login ok names={} user={} region={} web token ok=1", c.count(), c.user(), r.storefront))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appletv_auth::testutil::{account_tw, header, jwt, Server, NOW};
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;
    use std::rc::Rc;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("omniplay-atvlogin-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d.join("omniplay/appletv")
    }

    fn cleanup(d: &Path) {
        std::fs::remove_dir_all(d.parent().and_then(Path::parent).unwrap()).unwrap();
    }

    /// APPLETV-DETAIL: the own write is no replaced login; the one of another program is.
    #[test]
    fn save_is_an_own_write() {
        let (d, external) = (tmpdir("ownwrite"), crate::disney_auth::external_change);
        let file = d.join(FILE);
        let cookies = |v: &str| Cookies::from_pairs([(LOGIN_COOKIE, v)].into_iter()).unwrap();
        save(&d, &cookies("one")).unwrap();
        let set = |f: &Path, secs| std::fs::OpenOptions::new().write(true).open(f).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_secs(secs)).unwrap();
        set(&file, 100);
        let (old, _) = external(&file, None);
        save(&d, &cookies("two")).unwrap();
        let (own, changed) = external(&file, old);
        assert!(own != old && !changed);
        let other = d.join("other");
        std::fs::write(&other, "{}").unwrap();
        set(&other, 50);
        std::fs::rename(&other, &file).unwrap();
        assert!(external(&file, own).1);
        cleanup(&d);
    }

    #[derive(Clone, Default)]
    struct FakeClock(Rc<Cell<u64>>);
    impl Clock for FakeClock {
        fn now(&self) -> Duration {
            Duration::from_secs(self.0.get())
        }
        fn sleep(&self, d: Duration) {
            self.0.set(self.0.get() + d.as_secs());
        }
    }

    /// The user token over time: `(from second, value)`.
    type Tokens = Vec<(u64, &'static str)>;

    /// A browser with 8 allowed cookies, 3 others, and the login cookie of `tokens`.
    #[derive(Clone, Default)]
    struct Rig {
        clock: FakeClock,
        sent: Rc<RefCell<Vec<Value>>>,
        closed_at: Rc<Cell<Option<u64>>>,
        launches: Rc<RefCell<Vec<bool>>>,
        tokens: Tokens,
        /// `USER_COOKIE` is there from this second.
        user_from: u64,
        /// The browser is gone from this second.
        gone_from: Option<u64>,
    }

    struct FakeCdp(Rig, VecDeque<Value>);
    impl Cdp for FakeCdp {
        fn send(&mut self, m: &Value) -> Result<()> {
            let now = self.0.clock.0.get();
            if self.0.gone_from.is_some_and(|t| now >= t) {
                bail!("CDP: the browser is gone");
            }
            self.0.sent.borrow_mut().push(m.clone());
            let result = match m["method"].as_str().unwrap() {
                "Target.createTarget" => json!({"targetId": "T1"}),
                "Target.attachToTarget" => json!({"sessionId": "S1"}),
                GET_COOKIES => {
                    let one = |n: &str, v: &str, d: &str| json!({"name": n, "value": v, "domain": d});
                    let mut c: Vec<Value> = COOKIE_NAMES[1..].iter().filter(|n| **n != USER_COOKIE || now >= self.0.user_from).map(|n| one(n, &format!("val-{n}"), ".tv.apple.com")).collect();
                    c.push(one("itspod", "val-parent", ".apple.com"));
                    c.extend(["myacinfo", "dslang", "other"].map(|n| one(n, "val-account-wide", ".apple.com")));
                    if let Some((_, v)) = self.0.tokens.iter().rev().find(|(t, _)| now >= *t) {
                        c.push(one(LOGIN_COOKIE, v, ".tv.apple.com"));
                    }
                    json!({"cookies": c})
                }
                m => panic!("unexpected method {m}"),
            };
            self.1.push_back(json!({"method": "Target.event"}));
            self.1.push_back(json!({"id": m["id"], "result": result}));
            Ok(())
        }
        fn recv(&mut self, _: Duration) -> Result<Option<Value>> {
            Ok(self.1.pop_front())
        }
        fn finish(&mut self) {
            self.0.closed_at.set(Some(self.0.clock.0.get()));
        }
    }

    impl Rig {
        fn new(tokens: Tokens) -> Rig {
            Rig { tokens, ..Rig::default() }
        }
        /// The fake browser behind the real method allow list.
        fn launcher(&self) -> impl FnMut(bool) -> Result<Option<Box<dyn Cdp>>> + '_ {
            |h| {
                self.launches.borrow_mut().push(h);
                Ok(Some(guard(Box::new(FakeCdp(self.clone(), VecDeque::new())))))
            }
        }
    }

    /// The names in `dir`, sorted.
    fn files(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        v.sort();
        v
    }

    fn login_data(dir: &Path, token: &str) {
        save(dir, &Cookies::from_pairs([(LOGIN_COOKIE, token), ("geo", "TW")].into_iter()).unwrap()).unwrap();
    }

    /// REQ-ATV-001 (2), (4), REQ-ATV-002: the login at 6 s, 9 names in the file.
    #[test]
    fn login_writes_only_the_allowed_names() {
        let (r, d) = (Rig::new(vec![(6, "tok-a")]), tmpdir("ok"));
        login_with(&mut r.launcher(), &d, &r.clock, &|_| true).unwrap();
        assert_eq!(r.closed_at.get(), Some(6));
        assert_eq!(*r.launches.borrow(), [false]);
        let m: BTreeMap<String, String> = serde_json::from_slice(&std::fs::read(d.join(FILE)).unwrap()).unwrap();
        let mut want: Vec<&str> = COOKIE_NAMES.to_vec();
        want.sort();
        assert_eq!(m.keys().map(String::as_str).collect::<Vec<_>>(), want);
        assert_eq!((m[LOGIN_COOKIE].as_str(), m["itspod"].as_str()), ("tok-a", "val-itspod"));
        for s in r.sent.borrow().iter().filter(|s| s["method"] == GET_COOKIES) {
            assert_eq!(s["params"], json!({"urls": ["https://tv.apple.com/"]}));
            assert_eq!(s["sessionId"], "S1");
        }
        assert_eq!(r.sent.borrow()[0]["params"]["url"], "https://tv.apple.com/");
        // No temporary file is left: the login data and its lock file.
        assert_eq!(files(&d), [FILE, "cookies.json.lock"]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!((mode(&d), mode(&d.join(FILE))), (0o700, 0o600));
        }
        assert_eq!(format!("{:?}", load(&d).unwrap()), "Cookies(9 names)");
        cleanup(&d);
    }

    /// A login with the rig: the log line and the login data that is saved.
    fn user_login(tag: &str, r: &Rig) -> (String, Cookies) {
        let d = tmpdir(tag);
        let line = login_with(&mut r.launcher(), &d, &r.clock, &|_| true).unwrap();
        let c = load(&d).unwrap();
        cleanup(&d);
        (line, c)
    }

    fn reads(r: &Rig) -> usize {
        r.sent.borrow().iter().filter(|s| s["method"] == GET_COOKIES).count()
    }

    /// DEF-ATV-NOUSER (1): the account cookie is there at once, no more reads.
    #[test]
    fn user_cookie_in_the_first_read() {
        let r = Rig::new(vec![(0, "tok-a")]);
        let (line, c) = user_login("user0", &r);
        assert_eq!(line, "[appletv] login ok names=9 user=yes user_after_s=0");
        assert_eq!(c.get(USER_COOKIE), Some("val-pldfltcid"));
        assert_eq!((reads(&r), r.closed_at.get()), (1, Some(0)));
    }

    /// DEF-ATV-NOUSER (2): it comes with the third read; the browser is open until then.
    #[test]
    fn user_cookie_in_the_third_read() {
        let r = Rig { user_from: 4, ..Rig::new(vec![(0, "tok-a")]) };
        let (line, c) = user_login("user4", &r);
        assert_eq!(line, "[appletv] login ok names=9 user=yes user_after_s=4");
        assert_eq!(c.get(USER_COOKIE), Some("val-pldfltcid"));
        assert_eq!((reads(&r), r.closed_at.get()), (3, Some(4)));
    }

    /// DEF-ATV-NOUSER (3): it never comes. The 20 s are on top of `LOGIN_TIMEOUT`.
    #[test]
    fn no_user_cookie_is_still_a_login() {
        for from in [0, 300] {
            let r = Rig { user_from: u64::MAX, ..Rig::new(vec![(from, "tok-a")]) };
            let (line, c) = user_login("usernone", &r);
            assert_eq!(line, "[appletv] login ok names=8 user=no user_after_s=none");
            assert_eq!((c.get(LOGIN_COOKIE), c.get(USER_COOKIE)), (Some("tok-a"), None));
            assert_eq!(r.closed_at.get(), Some(from + 20));
        }
    }

    /// DEF-ATV-NOUSER (4): cookies of another user token are not taken, and `accept` is not asked again.
    #[test]
    fn user_cookie_of_another_token_is_not_taken() {
        let (r, d) = (Rig { user_from: 4, ..Rig::new(vec![(0, "tok-a"), (4, "tok-b")]) }, tmpdir("userother"));
        let asked = Cell::new(0);
        let accept = |_: &Cookies| {
            asked.set(asked.get() + 1);
            true
        };
        let line = login_with(&mut r.launcher(), &d, &r.clock, &accept).unwrap();
        assert_eq!(line, "[appletv] login ok names=8 user=no user_after_s=none");
        let c = load(&d).unwrap();
        assert_eq!((c.get(LOGIN_COOKIE), c.get(USER_COOKIE)), (Some("tok-a"), None));
        assert_eq!(asked.get(), 1);
        cleanup(&d);
    }

    /// The user closes the window during the wait: the accepted login is saved.
    #[test]
    fn closed_window_during_the_user_wait_keeps_the_login() {
        let r = Rig { user_from: u64::MAX, gone_from: Some(4), ..Rig::new(vec![(0, "tok-a")]) };
        let (line, c) = user_login("usergone", &r);
        assert_eq!(line, "[appletv] login ok names=8 user=no user_after_s=none");
        assert_eq!(c.get(LOGIN_COOKIE), Some("tok-a"));
        assert_eq!(r.closed_at.get(), Some(4));
    }

    /// The background update does not wait for the account cookie.
    #[test]
    fn update_does_not_wait_for_the_user_cookie() {
        let (r, d) = (Rig { user_from: u64::MAX, ..Rig::new(vec![(0, "tok-new")]) }, tmpdir("userupdate"));
        login_data(&d, "tok-old");
        Refresher { tried: None }.refresh(&mut r.launcher(), &d, &r.clock, &|_| {}).unwrap();
        assert_eq!((reads(&r), r.closed_at.get()), (1, Some(PAGE_LOAD.as_secs())));
        cleanup(&d);
    }

    /// DEF-ATV-NOUSER (5): `--check` shows if the account cookie is in the login data.
    #[test]
    fn check_shows_the_user_cookie() {
        let (s, d) = (Server::service(|_| account_tw()), tmpdir("usercheck"));
        for (extra, want) in [("geo", "no"), (USER_COOKIE, "yes")] {
            save(&d, &Cookies::from_pairs([(LOGIN_COOKIE, "tok-a"), (extra, "val-x")].into_iter()).unwrap()).unwrap();
            let line = check_with(&d, &s.client(), &mut || panic!("no refresh")).unwrap();
            assert_eq!(line, format!("[appletv] login ok names=2 user={want} region=tw web token ok=1"));
        }
        cleanup(&d);
    }

    /// DEF-ATV-NOUSER (6): no cookie value in the log lines and the error texts.
    #[test]
    fn login_texts_have_no_cookie_value() {
        let d = tmpdir("uservalues");
        let mut texts = vec![USER_WAIT_TEXT.to_string()];
        for (user_from, gone_from, ok) in [(0, None, true), (4, None, true), (u64::MAX, None, true), (0, Some(0), true), (0, None, false)] {
            let r = Rig { user_from, gone_from, ..Rig::new(vec![(0, "tok-a")]) };
            texts.push(login_with(&mut r.launcher(), &d, &r.clock, &|_| ok).unwrap_or_else(|e| format!("{e:#}")));
        }
        let s = Server::service(|_| account_tw());
        texts.push(check_with(&d, &s.client(), &mut || panic!("no refresh")).unwrap());
        for t in &texts {
            assert!(!t.contains("tok-") && !t.contains("val-"), "{t}");
        }
        cleanup(&d);
    }

    #[test]
    fn profile_is_appletv_browser() {
        assert!(login_browser::profile_dir("appletv").ends_with("omniplay/appletv/browser"));
    }

    /// REQ-ATV-001 (3).
    #[test]
    fn no_login_in_5_minutes() {
        let (r, d) = (Rig::new(vec![]), tmpdir("timeout"));
        assert!(login_with(&mut r.launcher(), &d, &r.clock, &|_| true).unwrap_err().to_string().contains("5 分鐘"));
        assert_eq!(r.closed_at.get(), Some(300));
        assert!(!d.exists());
    }

    #[test]
    fn no_browser_is_an_error() {
        let d = tmpdir("nobrowser");
        let e = login_with(&mut |_| Ok(None), &d, &FakeClock::default(), &|_| true).unwrap_err();
        assert_eq!(e.to_string(), NO_BROWSER);
    }

    /// The profile still has an expired login: the window stays until there is a new one.
    #[test]
    fn expired_cookie_of_the_profile_is_not_a_login() {
        let s = Server::service(|h| if header(h, "media-user-token") == Some("tok-new") { account_tw() } else { (401, String::new()) });
        let c = s.client();
        let (r, d) = (Rig::new(vec![(0, "tok-old"), (20, "tok-new")]), tmpdir("stale"));
        login_with(&mut r.launcher(), &d, &r.clock, &|k| still_valid(&c, k)).unwrap();
        assert_eq!(load(&d).unwrap().get(LOGIN_COOKIE), Some("tok-new"));
        // The refused token is asked about 1 time.
        assert_eq!(s.requests("me/account").len(), 2);
        cleanup(&d);
    }

    /// Only a refused login stops the login; a server problem does not.
    #[test]
    fn other_account_errors_do_not_block_the_login() {
        let s = Server::service(|_| (500, String::new()));
        assert!(still_valid(&s.client(), &Cookies::from_pairs([(LOGIN_COOKIE, "t")].into_iter()).unwrap()));
    }

    #[test]
    fn other_cdp_methods_are_refused() {
        let mut c = guard(Box::new(FakeCdp(Rig::default(), VecDeque::new())));
        for m in ["Runtime.evaluate", "DOM.getDocument", "Storage.getCookies", "Network.getAllCookies", "Input.dispatchMouseEvent"] {
            assert!(c.send(&json!({"id": 1, "method": m, "params": {}})).is_err(), "{m}");
        }
        assert!(c.send(&json!({"id": 1, "method": GET_COOKIES, "params": {"urls": ["https://apple.com/"]}})).is_err());
    }

    #[test]
    fn bad_login_data_is_no_login() {
        let d = tmpdir("bad");
        assert!(load(&d).is_none());
        std::fs::create_dir_all(&d).unwrap();
        for text in ["", "{}", "[1]", r#"{"geo":"TW"}"#, "{\"media-user-token\":\"a\\nb\"}"] {
            std::fs::write(d.join(FILE), text).unwrap();
            assert!(load(&d).is_none(), "{text}");
        }
        cleanup(&d);
    }

    /// REQ-ATV-004 (1): 401, 1 headless browser, new login data, the request again.
    #[test]
    fn expired_login_is_updated_in_the_background() {
        let s = Server::service(|h| if header(h, "media-user-token") == Some("tok-new") { account_tw() } else { (401, String::new()) });
        let (r, d) = (Rig::new(vec![(0, "tok-old"), (9, "tok-new")]), tmpdir("refresh"));
        login_data(&d, "tok-old");
        let mut f = Refresher { tried: None };
        let line = check_with(&d, &s.client(), &mut || f.refresh(&mut r.launcher(), &d, &r.clock, &|_| {})).unwrap();
        assert_eq!(line, "[appletv] login ok names=9 user=yes region=tw web token ok=1");
        assert_eq!(*r.launches.borrow(), [true]);
        assert!(login_browser::browser_args(Path::new("p"), true).contains(&"--headless=new".to_string()));
        assert_eq!(load(&d).unwrap().get(LOGIN_COOKIE), Some("tok-new"));
        assert_eq!(s.requests("me/account").len(), 2);
        cleanup(&d);
    }

    /// REQ-ATV-004 (2): the update fails after 30 s, the message is 1 line, no second browser.
    #[test]
    fn failed_update_is_not_tried_again() {
        let s = Server::service(|_| (401, String::new()));
        let (r, d) = (Rig::new(vec![(0, "tok-old")]), tmpdir("refreshfail"));
        login_data(&d, "tok-old");
        let mut f = Refresher { tried: None };
        for _ in 0..2 {
            let e = check_with(&d, &s.client(), &mut || f.refresh(&mut r.launcher(), &d, &r.clock, &|_| {})).unwrap_err();
            assert_eq!(format!("{e:#}"), "Apple TV 登入已失效，請執行 omniplay login appletv");
        }
        assert_eq!(r.launches.borrow().len(), 1);
        assert!((30..=32).contains(&r.closed_at.get().unwrap()));
        assert_eq!(load(&d).unwrap().get(LOGIN_COOKIE), Some("tok-old"));
        cleanup(&d);
    }

    /// A logout after the cookies are read and before the save: the file is not made again. A
    /// login of the user makes it.
    #[test]
    fn update_after_a_logout_does_not_make_the_file_again() {
        /// The user logs out when the browser closes, which is before the save.
        struct Logout(FakeCdp, PathBuf);
        impl Cdp for Logout {
            fn send(&mut self, m: &Value) -> Result<()> {
                self.0.send(m)
            }
            fn recv(&mut self, w: Duration) -> Result<Option<Value>> {
                self.0.recv(w)
            }
            fn finish(&mut self) {
                self.0.finish();
                let dirs = crate::browse_accounts::Dirs::under(&self.1);
                crate::browse_accounts::logout(&dirs, crate::service::ServiceId::AppleTv, &|_| {}, Duration::ZERO, &|| {}).unwrap();
            }
        }
        let (r, d) = (Rig::new(vec![(0, "tok-new")]), tmpdir("logout"));
        login_data(&d, "tok-old");
        std::fs::create_dir_all(d.join("browser")).unwrap();
        let logs = RefCell::new(vec![]);
        let base = d.parent().unwrap().to_path_buf();
        let mut launch = |_| Ok(Some(Box::new(Logout(FakeCdp(r.clone(), VecDeque::new()), base.clone())) as Box<dyn Cdp>));
        let e = Refresher { tried: None }.refresh(&mut launch, &d, &r.clock, &|l| logs.borrow_mut().push(l.to_string())).unwrap_err();
        assert_eq!(e.to_string(), "Apple TV: logged out");
        assert_eq!(*logs.borrow(), ["[appletv] refresh skipped: logged out"]);
        assert_eq!(files(&d), ["cookies.json.lock"]);
        login_with(&mut r.launcher(), &d, &r.clock, &|_| true).unwrap();
        assert_eq!(load(&d).unwrap().get(LOGIN_COOKIE), Some("tok-new"));
        cleanup(&d);
    }

    /// A logout holds the lock: the save of the update waits for it, then writes nothing.
    #[test]
    fn update_waits_for_the_lock_of_a_logout() {
        let d = tmpdir("updatelock");
        login_data(&d, "tok-old");
        let new = Cookies::from_pairs([(LOGIN_COOKIE, "tok-new")].into_iter()).unwrap();
        let held = lock(&d).unwrap();
        std::thread::scope(|s| {
            let t = s.spawn(|| save_update(&d, &new).unwrap());
            std::thread::sleep(Duration::from_millis(200));
            assert!(!t.is_finished(), "the update waits for the lock");
            std::fs::remove_file(d.join(FILE)).unwrap();
            drop(held);
            assert!(!t.join().unwrap());
        });
        assert_eq!(files(&d), ["cookies.json.lock"]);
        cleanup(&d);
    }

    /// 1 try per login: a login of the user after a failed update has its own try, and the login
    /// data that an update wrote has none.
    #[test]
    fn a_new_login_can_be_updated_again() {
        let (r, d) = (Rig::new(vec![(0, "tok-1")]), tmpdir("again"));
        let mut f = Refresher { tried: None };
        let mut refresh = |r: &Rig| f.refresh(&mut r.launcher(), &d, &r.clock, &|_| {});
        login_data(&d, "tok-1");
        assert!(refresh(&r).is_err());
        assert!(refresh(&r).is_err());
        assert_eq!(r.launches.borrow().len(), 1, "the same login: no second browser");
        let r = Rig::new(vec![(0, "tok-3")]);
        login_with(&mut Rig::new(vec![(0, "tok-2")]).launcher(), &d, &r.clock, &|_| true).unwrap();
        assert_eq!(refresh(&r).unwrap().expose(), "tok-3");
        assert_eq!(load(&d).unwrap().get(LOGIN_COOKIE), Some("tok-3"));
        assert!(refresh(&r).is_err());
        assert_eq!(*r.launches.borrow(), [true], "the update is no new login");
        cleanup(&d);
    }

    /// Only the time of the file changes (`touch`): the same login, no second browser. Without a
    /// readable file there is no update.
    #[test]
    fn a_new_file_time_is_no_new_login() {
        let (r, d) = (Rig::new(vec![(0, "tok-1")]), tmpdir("touch"));
        let mut f = Refresher { tried: None };
        let mut refresh = || f.refresh(&mut r.launcher(), &d, &r.clock, &|_| {}).unwrap_err().to_string();
        login_data(&d, "tok-1");
        assert!(refresh().contains("no new login"));
        let file = std::fs::OpenOptions::new().write(true).open(d.join(FILE)).unwrap();
        file.set_modified(std::time::SystemTime::now() + Duration::from_secs(100)).unwrap();
        assert!(refresh().contains("already tried"));
        std::fs::write(d.join(FILE), "not json").unwrap();
        assert!(refresh().contains("no login data"));
        std::fs::remove_file(d.join(FILE)).unwrap();
        assert!(refresh().contains("no login data"));
        assert_eq!(r.launches.borrow().len(), 1);
        cleanup(&d);
    }

    #[test]
    fn check_without_login_data() {
        let (s, d) = (Server::service(|_| account_tw()), tmpdir("check0"));
        let e = check_with(&d, &s.client(), &mut || panic!("no refresh")).unwrap_err();
        assert_eq!(e.to_string(), NOT_LOGGED_IN);
        assert!(s.seen.lock().unwrap().is_empty());
    }

    /// REQ-ATV-003 (3), (4): the web token is in no file, and the output has no value.
    #[test]
    fn web_token_is_in_no_file_and_no_output() {
        let (s, d) = (Server::service(|_| account_tw()), tmpdir("nofile"));
        login_data(&d, "tok-secret");
        let line = check_with(&d, &s.client(), &mut || panic!("no refresh")).unwrap();
        let token = jwt(NOW + 100);
        assert!(!line.contains(&token) && !line.contains("tok-secret"));
        assert_eq!(files(&d), [FILE, "cookies.json.lock"]);
        for f in files(&d) {
            assert!(!std::fs::read_to_string(d.join(f)).unwrap().contains(&token));
        }
        cleanup(&d);
    }
}
