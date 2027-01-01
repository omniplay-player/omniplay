//! YouTube login by pasted cookie (Y-LOGIN, REQ-YT-025, lead decision 72).
//!
//! `omniplay login youtube`: one hidden line from the terminal, the browser `Cookie` request
//! header. Kept in `$XDG_CONFIG_HOME/omniplay/youtube/cookies` (directory 0700, file 0600,
//! written to a temporary file and replaced by one `rename`). Only cookie names and their count
//! are printed. The cookie is never read from a command line argument or an environment variable.
//! `omniplay logout youtube` removes the file.
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::disney_auth::{Prompt, TermPrompt};
use crate::youtube_catalog::{Catalog, Config};
use crate::login_browser::{self, Cdp, Guarded, GET_COOKIES, NO_BROWSER};

/// File name in the YouTube directory.
const COOKIES_FILE: &str = "cookies";
/// The name a usable login must have (REQ-YT-251): `SAPISIDHASH` is made from it.
const NEEDED_NAME: &str = "SAPISID";
/// Names that exist only after a login (REQ-YT-025). In the browser one of them can show up
/// before the others: the wait for the login goes on until the cookies are `usable`.
const LOGIN_NAMES: &[&str] = &["SAPISID", "__Secure-3PAPISID"];
/// Message for cookies that are no usable login: a name is missing, or the service refused them.
pub const NOT_LOGGED_IN_MSG: &str = "登入資料不完整，請重新登入";
const EMPTY_MSG: &str = "沒有輸入 cookie";

/// Hash of the cookie text whose refresh failed (REQ-YT-094). Memory only: the text itself is
/// not kept, and neither text nor hash is written or logged.
static DEAD: std::sync::Mutex<Option<u64>> = std::sync::Mutex::new(None);

fn text_hash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

/// This cookie text is dead: browse and playback use the anonymous mode until the text changes.
pub fn mark_dead(cookie_text: &str) {
    *DEAD.lock().unwrap_or_else(|e| e.into_inner()) = Some(text_hash(cookie_text));
}

/// No cookie is dead (a refresh worked).
pub fn clear_dead() {
    *DEAD.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// True when `cookie_text` is the text that was marked dead.
pub fn is_dead(cookie_text: &str) -> bool {
    *DEAD.lock().unwrap_or_else(|e| e.into_inner()) == Some(text_hash(cookie_text))
}

/// Tests that use the process-wide dead mark take this lock and call `clear_dead()` at the end.
#[cfg(test)]
pub static DEAD_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// `$XDG_CONFIG_HOME/omniplay/youtube`.
pub fn youtube_dir() -> PathBuf {
    crate::userenv::state_dirs().config.join("youtube")
}

/// `$XDG_CONFIG_HOME/omniplay/youtube/cookies`.
pub fn cookies_file() -> PathBuf {
    youtube_dir().join(COOKIES_FILE)
}

/// The cookie names of a `Cookie` header value, in order. Pairs are split at `;`.
fn names(header: &str) -> Vec<&str> {
    header.split(';').filter_map(|p| p.split_once('=')).map(|(n, _)| n.trim()).filter(|n| !n.is_empty()).collect()
}

/// True when the cookies can be a login: `SAPISID` is there (REQ-YT-251). Names only.
pub fn usable(cookie_text: &str) -> bool {
    names(cookie_text).contains(&NEEDED_NAME)
}

/// `usable` for a cookie file that is read: the missing name is logged, once per program.
pub fn usable_or_log(cookie_text: &str) -> bool {
    static LOGGED: AtomicBool = AtomicBool::new(false);
    let line = incomplete_line(cookie_text, &LOGGED);
    if let Some(l) = &line {
        eprintln!("{l}");
    }
    usable(cookie_text)
}

/// The log line of unusable cookies, the first time only. No value.
fn incomplete_line(cookie_text: &str, logged: &AtomicBool) -> Option<String> {
    (!usable(cookie_text) && !logged.swap(true, Ordering::SeqCst)).then(|| format!("[youtube] login cookies incomplete missing={NEEDED_NAME}"))
}

/// The pasted line without a leading `Cookie:` label and without surrounding spaces.
fn clean(input: &str) -> &str {
    let t = input.trim();
    match t.get(..7) {
        Some(p) if p.eq_ignore_ascii_case("cookie:") => t[7..].trim(),
        _ => t,
    }
}

/// The `Cookie` header value in `input`. An error when it cannot be a login (`usable`).
fn checked(input: &str) -> Result<&str> {
    let header = clean(input);
    if header.is_empty() {
        bail!(EMPTY_MSG);
    }
    if header.bytes().any(|b| !(0x20..=0x7e).contains(&b)) {
        bail!("cookie 有不能用的字元");
    }
    if !usable(header) {
        bail!(NOT_LOGGED_IN_MSG);
    }
    Ok(header)
}

/// Check `input` and write it to `dir/cookies`. Returns the cookie names (never a value).
/// Input without `SAPISID`: nothing is written, the old file stays.
pub fn save(dir: &Path, input: &str) -> Result<Vec<String>> {
    let header = checked(input)?;
    crate::fsperm::dir(std::fs::DirBuilder::new().recursive(true), 0o700).create(dir).context("create the YouTube login directory")?;
    crate::fsperm::set(dir, 0o700)?;
    let tmp = dir.join(format!(".{COOKIES_FILE}.tmp"));
    let _ = std::fs::remove_file(&tmp);
    let r = write_tmp(&tmp, header).and_then(|()| std::fs::rename(&tmp, dir.join(COOKIES_FILE)).context("write the YouTube cookie file"));
    if let Err(e) = r {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(names(header).into_iter().map(str::to_string).collect())
}

fn write_tmp(tmp: &Path, header: &str) -> Result<()> {
    let mut f = crate::fsperm::open(std::fs::OpenOptions::new().write(true).create_new(true), 0o600).open(tmp).context("write the YouTube cookie file")?;
    std::io::Write::write_all(&mut f, header.as_bytes())?;
    f.sync_all()?;
    Ok(())
}

/// Remove `dir/cookies`. No file: not an error. Returns true when a file was removed.
pub fn remove(dir: &Path) -> Result<bool> {
    match std::fs::remove_file(dir.join(COOKIES_FILE)) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(anyhow!(e).context("remove the YouTube cookie file")),
    }
}

/// One line on stderr: the count and the names.
fn summary(n: &[String]) -> String {
    format!("YouTube: saved {} cookies: {}", n.len(), n.join(", "))
}

/// `omniplay login youtube --paste` (REQ-YT-025): hidden input from the terminal (or stdin
/// without a terminal).
pub fn login_paste() -> Result<()> {
    paste_with(&mut TermPrompt, &youtube_dir(), &verify_real)
}

/// The service must accept the cookies before the file is written, as in the browser login.
fn paste_with(p: &mut dyn Prompt, dir: &Path, verify: &dyn Fn(&str) -> bool) -> Result<()> {
    let input = p.hidden("Cookie header (paste, no echo): ")?;
    let header = checked(input.expose())?;
    let ok = verify(header);
    step("verify", ok);
    if !ok {
        bail!(NOT_LOGGED_IN_MSG);
    }
    let n = save(dir, header)?;
    eprintln!("{}", summary(&n));
    Ok(())
}

// ---------------------------------------------------------------- dedicated browser login

/// Where the user logs in.
const LOGIN_URL: &str = "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fwww.youtube.com%2F";
/// The page the background update loads.
const HOME_URL: &str = "https://www.youtube.com/";
/// `Network.getCookies` is limited to this domain by `Guarded`.
const DOMAIN: &str = "youtube.com";
/// CDP methods of this login. `Network.getCookies` is added by `login_browser::check_method`.
pub const ALLOWED_METHODS: &[&str] = &["Target.createTarget", "Target.attachToTarget", "Target.closeTarget", "Browser.close"];
/// Time for the user to log in (REQ-MSV-081).
pub const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);
/// Time limit of the background update (REQ-MSV-084).
pub const REFRESH_TIMEOUT: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_secs(2);
const PAGE_LOAD: Duration = Duration::from_secs(5);
const ANSWER_WAIT: Duration = Duration::from_secs(10);

/// Time source, so the tests need no real waiting.
pub trait Clock {
    fn now(&self) -> Duration;
    fn sleep(&self, d: Duration);
}

/// The real clock.
pub struct SysClock(Instant);

impl SysClock {
    pub fn new() -> SysClock {
        SysClock(Instant::now())
    }
}

impl Default for SysClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SysClock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }
    fn sleep(&self, d: Duration) {
        std::thread::sleep(d)
    }
}

/// Why the browser login did not finish.
#[derive(Debug)]
pub enum BrowserFail {
    /// No login cookie within the time limit.
    Timeout,
    Other(anyhow::Error),
}

fn step(name: &str, ok: bool) {
    eprintln!("[login] youtube step={name} ok={ok}");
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

/// Open `url` in a tab and attach to it. Returns the session id.
fn open_session(cdp: &mut dyn Cdp, id: &mut u64, url: &str) -> Result<String> {
    let r = call(cdp, id, None, "Target.createTarget", json!({"url": url}))?;
    let target = r.get("targetId").and_then(Value::as_str).ok_or_else(|| anyhow!("CDP: no targetId"))?.to_string();
    let r = call(cdp, id, None, "Target.attachToTarget", json!({"targetId": target, "flatten": true}))?;
    r.get("sessionId").and_then(Value::as_str).map(str::to_string).ok_or_else(|| anyhow!("CDP: no sessionId"))
}

/// The `Cookie` header of the browser's YouTube cookies. `None` without a login cookie.
fn read_header(cdp: &mut dyn Cdp, id: &mut u64, session: &str) -> Result<Option<String>> {
    let r = call(cdp, id, Some(session), GET_COOKIES, json!({"urls": [HOME_URL]}))?;
    let list = r.get("cookies").and_then(Value::as_array).cloned().unwrap_or_default();
    let pairs: Vec<(&str, &str)> = list.iter().filter_map(|c| Some((c.get("name")?.as_str()?, c.get("value")?.as_str()?))).collect();
    if !pairs.iter().any(|(n, _)| LOGIN_NAMES.contains(n)) {
        return Ok(None);
    }
    Ok(Some(pairs.iter().map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>().join("; ")))
}

/// Poll every 2 s until a usable login shows up, then write the cookie file. `first`: wait
/// before the first read. The browser is closed (`finish`) on every path.
fn wait_login(cdp: &mut dyn Cdp, url: &str, dir: &Path, clock: &dyn Clock, timeout: Duration, first: Duration, verify: &dyn Fn(&str) -> bool) -> Result<Vec<String>, BrowserFail> {
    let r = wait_inner(cdp, url, dir, clock, timeout, first, verify);
    cdp.finish();
    r
}

fn wait_inner(cdp: &mut dyn Cdp, url: &str, dir: &Path, clock: &dyn Clock, timeout: Duration, first: Duration, verify: &dyn Fn(&str) -> bool) -> Result<Vec<String>, BrowserFail> {
    let mut id = 0;
    let start = clock.now();
    let session = open_session(cdp, &mut id, url).map_err(BrowserFail::Other);
    step("open", session.is_ok());
    let session = session?;
    if !first.is_zero() {
        clock.sleep(first);
    }
    // The header the service refused last: it is not sent again until it changes.
    let mut refused: Option<String> = None;
    // Some login names were there without `SAPISID`: the browser can still get the rest.
    let mut partial = false;
    loop {
        let header = read_header(cdp, &mut id, &session).map_err(BrowserFail::Other)?;
        partial |= header.as_deref().is_some_and(|h| !usable(h));
        let header = header.filter(|h| usable(h));
        if let Some(h) = header.filter(|h| refused.as_deref() != Some(h.as_str())) {
            // A profile that logged in before keeps its cookie after the session ended:
            // one `browse` request must say `loggedOut=false` before the file is written.
            let ok = verify(&h);
            step("verify", ok);
            if ok {
                let n = save(dir, &h).map_err(BrowserFail::Other);
                step("save", n.is_ok());
                return n;
            }
            // Only the login with a window (`first` is zero) asks for a window; the background
            // update has none and prints nothing (REQ-MSV-084).
            if first.is_zero() {
                eprintln!("請在視窗內登入或切換帳號");
            }
            refused = Some(h);
        }
        if clock.now().saturating_sub(start) >= timeout {
            step("cookie", false);
            if partial {
                eprintln!("[login] youtube step=cookie partial=1");
            }
            return Err(BrowserFail::Timeout);
        }
        clock.sleep(POLL);
    }
}

/// The paste command printed when the browser login fails (stdout).
const PASTE_HINT: &str = "5 分鐘內沒有登入。改用貼上方式：從已登入的瀏覽器複製 Cookie 標頭，執行 omniplay login youtube --paste";

/// `omniplay login youtube` (REQ-MSV-081). `launch(headless)`: `Ok(None)` = no browser.
/// No browser: the paste login. No login in `timeout`: the browser is closed, the paste command
/// goes to stdout, `Err`.
pub fn login_with(launch: &mut dyn FnMut(bool) -> Result<Option<Box<dyn Cdp>>>, paste: &mut dyn Prompt, dir: &Path, clock: &dyn Clock, timeout: Duration, verify: &dyn Fn(&str) -> bool) -> Result<()> {
    let Some(mut cdp) = launch(false)? else {
        step("browser", false);
        eprintln!("{NO_BROWSER}，改用貼上方式");
        return paste_with(paste, dir, verify);
    };
    println!("omniplay 會開一個專用瀏覽器視窗。請在視窗內登入。");
    match wait_login(&mut cdp, LOGIN_URL, dir, clock, timeout, Duration::ZERO, verify) {
        Ok(n) => {
            eprintln!("{}", summary(&n));
            Ok(())
        }
        Err(BrowserFail::Timeout) => {
            println!("{PASTE_HINT}");
            bail!("YouTube: login timed out")
        }
        Err(BrowserFail::Other(e)) => Err(e),
    }
}

/// `omniplay login youtube`.
pub fn login() -> Result<()> {
    let mut launch = |headless: bool| launch_real(headless);
    login_with(&mut launch, &mut TermPrompt, &youtube_dir(), &SysClock::new(), LOGIN_TIMEOUT, &verify_real)
}

/// One home `browse` request with `header`: true when the answer says `loggedOut=false`.
/// Any failure counts as not verified. Only the boolean is logged.
fn verify_real(header: &str) -> bool {
    let cfg = Config { cookie: Some(header.to_string()), ..Config::production() };
    let quiet: Arc<dyn Fn(&str) + Send + Sync> = Arc::new(|_| {});
    Catalog::with_log(cfg, quiet).logged_out().ok().flatten() == Some(false)
}

fn launch_real(headless: bool) -> Result<Option<Box<dyn Cdp>>> {
    let Ok(bin) = login_browser::find_browser() else { return Ok(None) };
    let c = login_browser::launch(&bin, &login_browser::profile_dir("youtube"), headless)?;
    Ok(Some(Box::new(Guarded::new(c, ALLOWED_METHODS, Some(DOMAIN)))))
}

/// True when the cookie file holds a usable login. Names only; no value is kept.
pub fn logged_in(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join(COOKIES_FILE)).is_ok_and(|s| usable(&s))
}

/// Background update (REQ-MSV-084): one headless browser on the login profile loads YouTube,
/// reads the login cookie and rewrites the cookie file. Limit 30 s. One try per `Refresher`:
/// after a failure no browser is started again.
#[derive(Default)]
pub struct Refresher {
    tried: bool,
}

impl Refresher {
    pub fn refresh(&mut self, launch: &mut dyn FnMut(bool) -> Result<Option<Box<dyn Cdp>>>, dir: &Path, clock: &dyn Clock, verify: &dyn Fn(&str) -> bool) -> Result<()> {
        // No cookie file is the anonymous mode, not an expired login (REQ-YT-094): nothing to
        // update, no browser. Only the path is looked at, and this call does not use the one try.
        if !dir.join(COOKIES_FILE).exists() {
            eprintln!("[login] youtube refresh skip=no-cookie");
            bail!("YouTube: no cookie file, no background update");
        }
        if self.tried {
            bail!("YouTube: the background update was already tried");
        }
        self.tried = true;
        let Some(mut cdp) = launch(true)? else { bail!(NO_BROWSER) };
        match wait_login(&mut cdp, HOME_URL, dir, clock, REFRESH_TIMEOUT, PAGE_LOAD, verify) {
            Ok(_) => Ok(()),
            Err(BrowserFail::Timeout) => bail!("YouTube: the background update found no login cookie"),
            Err(BrowserFail::Other(e)) => Err(e),
        }
    }

    /// `refresh` with the real browser and clock.
    pub fn refresh_real(&mut self) -> Result<()> {
        self.refresh(&mut |h| launch_real(h), &youtube_dir(), &SysClock::new(), &verify_real)
    }
}

/// The refresher of the whole program: the browse window and the player share it, so the
/// background update runs once per program (REQ-YT-094). The result is for the caller; a second
/// call fails at once.
pub fn refresh_once() -> Result<()> {
    static SHARED: std::sync::Mutex<Refresher> = std::sync::Mutex::new(Refresher { tried: false });
    SHARED.lock().unwrap_or_else(|e| e.into_inner()).refresh_real()
}

/// `omniplay logout youtube`.
pub fn logout() -> Result<()> {
    let removed = remove(&youtube_dir())?;
    eprintln!("{}", if removed { "YouTube: logged out" } else { "YouTube: no login data" });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAKE: &str = "SID=fakesidvalue123; SAPISID=fakesapisidvalue456; HSID=fakehsid789";

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("omniplay-ytlogin-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d.join("omniplay/youtube")
    }

    fn cleanup(d: &Path) {
        let _ = std::fs::remove_dir_all(d.parent().and_then(Path::parent).unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn save_is_0600_and_same_content() {
        use std::os::unix::fs::PermissionsExt;
        let d = tmpdir("save");
        let n = save(&d, FAKE).unwrap();
        let f = d.join(COOKIES_FILE);
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::metadata(&d).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), FAKE);
        assert_eq!(n, ["SID", "SAPISID", "HSID"]);
        // Output has names and the count, no value.
        let s = summary(&n);
        assert!(s.contains("3 cookies") && s.contains("SAPISID"));
        for v in ["fakesidvalue123", "fakesapisidvalue456", "fakehsid789"] {
            assert!(!s.contains(v));
        }
        // No temporary file is left.
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        cleanup(&d);
    }

    #[test]
    fn error_text_has_no_value() {
        let d = tmpdir("err");
        let e = format!("{:#}", save(&d, "SID=fakesidvalue123; HSID=x").unwrap_err());
        assert!(!e.contains("fakesidvalue123"));
        cleanup(&d);
    }

    #[test]
    fn not_logged_in_is_refused_and_nothing_is_written() {
        let d = tmpdir("refuse");
        for bad in ["SID=a; HSID=b", "", "   ", "garbage", "SAPISIDX=1"] {
            assert!(save(&d, bad).is_err(), "{bad}");
        }
        let e = save(&d, "SID=a").unwrap_err().to_string();
        assert_eq!(e, NOT_LOGGED_IN_MSG);
        assert!(!d.exists());
        cleanup(&d);
    }

    #[test]
    fn cookie_label_accepted() {
        let d = tmpdir("alt");
        save(&d, "Cookie: SAPISID=v; X=y").unwrap();
        assert_eq!(std::fs::read_to_string(d.join(COOKIES_FILE)).unwrap(), "SAPISID=v; X=y");
        cleanup(&d);
    }

    /// The 14 names of the report (`docs/triage/YT-COOKIE-PARTIAL.md`), with made-up values.
    const PARTIAL: &str = "LOGIN_INFO=fakeval; PREF=fakeval; ST-tladcw=fakeval; VISITOR_INFO1_LIVE=fakeval; VISITOR_PRIVACY_METADATA=fakeval; YSC=fakeval; __Secure-3PAPISID=fakeval; __Secure-3PSID=fakeval; __Secure-3PSIDCC=fakeval; __Secure-3PSIDTS=fakeval; __Secure-BUCKET=fakeval; __Secure-ROLLOUT_TOKEN=fakeval; __Secure-YNID=fakeval; __Secure-1PSIDTS=fakeval";

    /// REQ-YT-251 (a): the cookies are refused by name, before the service is asked.
    #[test]
    fn paste_of_partial_cookies_writes_nothing() {
        let d = tmpdir("partial");
        assert_eq!(names(PARTIAL).len(), 14);
        let e = paste_with(&mut Paste(Some(PARTIAL)), &d, &|_| panic!("no request")).unwrap_err();
        assert_eq!(format!("{e:#}"), "登入資料不完整，請重新登入");
        assert!(!d.exists());
        save(&d, "SAPISID=old").unwrap();
        assert!(paste_with(&mut Paste(Some(PARTIAL)), &d, &|_| true).is_err());
        assert_eq!(std::fs::read_to_string(d.join(COOKIES_FILE)).unwrap(), "SAPISID=old");
        cleanup(&d);
    }

    #[test]
    fn paste_refused_by_the_service_keeps_the_old_file() {
        let d = tmpdir("paste-no");
        save(&d, "SAPISID=old").unwrap();
        let e = paste_with(&mut Paste(Some(FAKE)), &d, &|_| false).unwrap_err();
        assert_eq!(format!("{e:#}"), NOT_LOGGED_IN_MSG);
        assert_eq!(std::fs::read_to_string(d.join(COOKIES_FILE)).unwrap(), "SAPISID=old");
        cleanup(&d);
    }

    /// `verify` gets the header without the label, and no file is there yet.
    #[test]
    fn paste_accepted_by_the_service_is_written() {
        let d = tmpdir("paste-ok");
        let verify = |h: &str| {
            assert_eq!(h, "SAPISID=v; X=y");
            assert!(!d.exists());
            true
        };
        paste_with(&mut Paste(Some("Cookie: SAPISID=v; X=y")), &d, &verify).unwrap();
        let f = d.join(COOKIES_FILE);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "SAPISID=v; X=y");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        }
        cleanup(&d);
    }

    /// A browser whose YouTube cookies are `PARTIAL`, and `SAPISID` too from read `full_from` on.
    #[derive(Default)]
    struct PartialCdp {
        queue: VecDeque<Value>,
        reads: usize,
        full_from: Option<usize>,
    }
    impl Cdp for PartialCdp {
        fn send(&mut self, m: &Value) -> Result<()> {
            let result = match m["method"].as_str().unwrap() {
                "Target.createTarget" => json!({"targetId": "T1"}),
                "Target.attachToTarget" => json!({"sessionId": "S1"}),
                GET_COOKIES => {
                    self.reads += 1;
                    let mut n = names(PARTIAL);
                    if self.full_from.is_some_and(|f| self.reads >= f) {
                        n.push("SAPISID");
                    }
                    json!({"cookies": n.iter().map(|n| json!({"name": n, "value": "fakeval"})).collect::<Vec<_>>()})
                }
                _ => json!({}),
            };
            self.queue.push_back(json!({"id": m["id"], "result": result}));
            Ok(())
        }
        fn recv(&mut self, _: Duration) -> Result<Option<Value>> {
            Ok(self.queue.pop_front())
        }
        fn finish(&mut self) {}
    }

    /// Cookies without `SAPISID` do not end the login: it waits until the time limit.
    #[test]
    fn browser_login_with_partial_cookies_writes_nothing() {
        let d = tmpdir("b-partial");
        let clock = FakeClock::default();
        let mut launch = |_: bool| -> Result<Option<Box<dyn Cdp>>> { Ok(Some(Box::new(PartialCdp::default()))) };
        let e = login_with(&mut launch, &mut Paste(None), &d, &clock, LOGIN_TIMEOUT, &|_| panic!("no request")).unwrap_err();
        assert!(e.to_string().contains("timed out"), "{e:#}");
        assert!(clock.0.get() >= 300);
        assert!(!d.exists());
        cleanup(&d);
    }

    /// The first 2 reads have no `SAPISID`, the third has: one `verify`, then the file.
    #[test]
    fn browser_login_waits_for_the_rest_of_the_cookies() {
        let d = tmpdir("b-late");
        let clock = FakeClock::default();
        let mut launch = |_: bool| -> Result<Option<Box<dyn Cdp>>> { Ok(Some(Box::new(PartialCdp { full_from: Some(3), ..Default::default() }))) };
        let calls = Cell::new(0);
        let verify = |h: &str| {
            calls.set(calls.get() + 1);
            usable(h)
        };
        login_with(&mut launch, &mut Paste(None), &d, &clock, LOGIN_TIMEOUT, &verify).unwrap();
        assert_eq!((calls.get(), clock.0.get()), (1, 2 * POLL.as_secs()));
        assert_eq!(std::fs::read_to_string(d.join(COOKIES_FILE)).unwrap(), format!("{PARTIAL}; SAPISID=fakeval"));
        cleanup(&d);
    }

    /// REQ-YT-251 (b), (c): an unusable file is no login, and the background update still runs,
    /// once. When it finds the same cookies, the file stays as it is.
    #[test]
    fn unusable_file_is_no_login_and_is_refreshed_once() {
        let d = tmpdir("r-partial");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(COOKIES_FILE), PARTIAL).unwrap();
        assert!(!logged_in(&d));
        let launches = Cell::new(0);
        let mut launch = |_: bool| -> Result<Option<Box<dyn Cdp>>> {
            launches.set(launches.get() + 1);
            Ok(Some(Box::new(PartialCdp::default())))
        };
        let mut f = Refresher::default();
        assert!(f.refresh(&mut launch, &d, &FakeClock::default(), &|_| true).is_err());
        assert!(f.refresh(&mut launch, &d, &FakeClock::default(), &|_| true).is_err());
        assert_eq!(launches.get(), 1);
        assert_eq!(std::fs::read_to_string(d.join(COOKIES_FILE)).unwrap(), PARTIAL);
        cleanup(&d);
    }

    #[test]
    fn incomplete_line_names_the_missing_cookie_once() {
        let logged = AtomicBool::new(false);
        assert_eq!(incomplete_line(FAKE, &logged), None);
        assert_eq!(incomplete_line(PARTIAL, &logged).as_deref(), Some("[youtube] login cookies incomplete missing=SAPISID"));
        assert_eq!(incomplete_line(PARTIAL, &logged), None);
    }

    #[test]
    fn control_characters_are_refused() {
        let d = tmpdir("ctl");
        assert!(save(&d, "SAPISID=a\nb=c").is_err());
        assert!(!d.exists());
        cleanup(&d);
    }

    #[test]
    fn failed_write_keeps_old_file_and_leaves_no_temp() {
        let d = tmpdir("fail");
        save(&d, FAKE).unwrap();
        // The target is a directory: rename of the file onto it fails.
        std::fs::remove_file(d.join(COOKIES_FILE)).unwrap();
        std::fs::create_dir(d.join(COOKIES_FILE)).unwrap();
        std::fs::write(d.join(COOKIES_FILE).join("x"), b"x").unwrap();
        assert!(save(&d, "SAPISID=new").is_err());
        let left: Vec<_> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, [std::ffi::OsString::from(COOKIES_FILE)]);
        cleanup(&d);
    }

    #[test]
    fn remove_deletes_and_missing_is_ok() {
        let d = tmpdir("rm");
        assert!(!remove(&d).unwrap());
        save(&d, FAKE).unwrap();
        assert!(remove(&d).unwrap());
        assert!(!d.join(COOKIES_FILE).exists());
        assert!(!remove(&d).unwrap());
        cleanup(&d);
    }

    // ------------------------------------------------ browser login (fake Cdp, fake clock)

    use crate::disney_auth::Secret;
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;
    use std::rc::Rc;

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

    /// Answers `getCookies` with the login cookie from second `login_at` on.
    struct FakeCdp {
        clock: FakeClock,
        login_at: Option<u64>,
        queue: VecDeque<Value>,
        log: Rc<RefCell<Vec<String>>>,
        closed_at: Rc<Cell<Option<u64>>>,
    }
    impl Cdp for FakeCdp {
        fn send(&mut self, m: &Value) -> Result<()> {
            let method = m["method"].as_str().unwrap().to_string();
            self.log.borrow_mut().push(method.clone());
            let result = match method.as_str() {
                "Target.createTarget" => json!({"targetId": "T1"}),
                "Target.attachToTarget" => json!({"sessionId": "S1"}),
                GET_COOKIES => {
                    assert_eq!(m["sessionId"], "S1");
                    let on = self.login_at.is_some_and(|t| self.clock.0.get() >= t);
                    let mut c = vec![json!({"name": "SID", "value": "fakesid"})];
                    if on {
                        c.push(json!({"name": "SAPISID", "value": "fakesapisid"}));
                    }
                    json!({"cookies": c})
                }
                _ => json!({}),
            };
            self.queue.push_back(json!({"id": m["id"], "result": result}));
            Ok(())
        }
        fn recv(&mut self, _: Duration) -> Result<Option<Value>> {
            Ok(self.queue.pop_front())
        }
        fn finish(&mut self) {
            self.closed_at.set(Some(self.clock.0.get()));
        }
    }

    struct Rig {
        clock: FakeClock,
        log: Rc<RefCell<Vec<String>>>,
        closed_at: Rc<Cell<Option<u64>>>,
        launches: Rc<RefCell<Vec<bool>>>,
    }
    impl Rig {
        fn new() -> Rig {
            Rig { clock: FakeClock::default(), log: Default::default(), closed_at: Default::default(), launches: Default::default() }
        }
        fn launcher(&self, login_at: Option<u64>, browser: bool) -> impl FnMut(bool) -> Result<Option<Box<dyn Cdp>>> + '_ {
            move |h| {
                self.launches.borrow_mut().push(h);
                if !browser {
                    return Ok(None);
                }
                Ok(Some(Box::new(FakeCdp { clock: self.clock.clone(), login_at, queue: VecDeque::new(), log: self.log.clone(), closed_at: self.closed_at.clone() })))
            }
        }
    }

    struct Paste(Option<&'static str>);
    impl Prompt for Paste {
        fn line(&mut self, _: &str) -> Result<String> {
            unreachable!()
        }
        fn hidden(&mut self, _: &str) -> Result<Secret> {
            Ok(Secret::new(self.0.take().expect("paste read once").to_string()))
        }
        fn info(&mut self, _: &str) {}
    }

    #[test]
    fn login_cookie_at_6s_writes_same_file_as_paste_and_closes() {
        let r = Rig::new();
        let d = tmpdir("b1");
        login_with(&mut r.launcher(Some(6), true), &mut Paste(None), &d, &r.clock, LOGIN_TIMEOUT, &|_| true).unwrap();
        let got = std::fs::read_to_string(d.join(COOKIES_FILE)).unwrap();
        let d2 = tmpdir("b1p");
        save(&d2, "SID=fakesid; SAPISID=fakesapisid").unwrap();
        assert_eq!(got, std::fs::read_to_string(d2.join(COOKIES_FILE)).unwrap());
        let closed = r.closed_at.get().unwrap();
        assert!((6..=11).contains(&closed), "closed at {closed}");
        assert_eq!(*r.launches.borrow(), [false]);
        cleanup(&d);
        cleanup(&d2);
    }

    #[test]
    fn no_login_in_5_minutes_closes_and_fails() {
        let r = Rig::new();
        let d = tmpdir("b2");
        let e = login_with(&mut r.launcher(None, true), &mut Paste(None), &d, &r.clock, LOGIN_TIMEOUT, &|_| true).unwrap_err();
        assert!(e.to_string().contains("timed out"));
        assert!(r.closed_at.get().unwrap() >= 300);
        assert!(!d.exists());
        assert!(PASTE_HINT.contains("omniplay login youtube --paste"));
        cleanup(&d);
    }

    #[test]
    fn no_browser_falls_back_to_paste() {
        let r = Rig::new();
        let d = tmpdir("b3");
        login_with(&mut r.launcher(None, false), &mut Paste(Some(FAKE)), &d, &r.clock, LOGIN_TIMEOUT, &|_| true).unwrap();
        assert_eq!(std::fs::read_to_string(d.join(COOKIES_FILE)).unwrap(), FAKE);
        cleanup(&d);
    }

    #[test]
    fn refresh_runs_headless_once_and_updates_file() {
        let r = Rig::new();
        let d = tmpdir("b4");
        save(&d, "SAPISID=old").unwrap();
        let mut f = Refresher::default();
        f.refresh(&mut r.launcher(Some(0), true), &d, &r.clock, &|_| true).unwrap();
        assert_eq!(std::fs::read_to_string(d.join(COOKIES_FILE)).unwrap(), "SID=fakesid; SAPISID=fakesapisid");
        assert_eq!(*r.launches.borrow(), [true]);
        assert!(r.closed_at.get().is_some());
        // A second try starts no browser.
        assert!(f.refresh(&mut r.launcher(Some(0), true), &d, &r.clock, &|_| true).is_err());
        assert_eq!(r.launches.borrow().len(), 1);
        cleanup(&d);
    }

    /// No cookie file: no browser starts, the call fails, no profile directory is made, and the
    /// one try is not used: a cookie file that comes later can still be updated.
    #[test]
    fn refresh_without_a_cookie_file_starts_no_browser() {
        let r = Rig::new();
        let d = tmpdir("b4-nocookie");
        let mut f = Refresher::default();
        assert!(f.refresh(&mut r.launcher(Some(0), true), &d, &r.clock, &|_| true).is_err());
        assert!(r.launches.borrow().is_empty());
        assert!(!d.join("browser").exists());
        save(&d, "SAPISID=old").unwrap();
        f.refresh(&mut r.launcher(Some(0), true), &d, &r.clock, &|_| true).unwrap();
        assert_eq!(*r.launches.borrow(), [true]);
        cleanup(&d);
    }

    #[test]
    fn refresh_failure_after_30s_is_an_error_and_no_retry() {
        let r = Rig::new();
        let d = tmpdir("b5");
        save(&d, "SAPISID=old").unwrap();
        let mut f = Refresher::default();
        assert!(f.refresh(&mut r.launcher(None, true), &d, &r.clock, &|_| true).is_err());
        assert!(r.clock.0.get() <= 40);
        assert_eq!(std::fs::read_to_string(d.join(COOKIES_FILE)).unwrap(), "SAPISID=old");
        assert!(f.refresh(&mut r.launcher(Some(0), true), &d, &r.clock, &|_| true).is_err());
        assert_eq!(r.launches.borrow().len(), 1);
        cleanup(&d);
    }

    #[test]
    fn logged_in_file_needs_no_browser() {
        let d = tmpdir("b6");
        assert!(!logged_in(&d));
        save(&d, FAKE).unwrap();
        assert!(logged_in(&d));
        cleanup(&d);
    }

    #[test]
    fn log_and_errors_have_no_cookie_value() {
        // The step lines carry only names and ok values.
        let r = Rig::new();
        let d = tmpdir("b7");
        login_with(&mut r.launcher(Some(0), true), &mut Paste(None), &d, &r.clock, LOGIN_TIMEOUT, &|_| true).unwrap();
        let s = summary(&["SID".to_string(), "SAPISID".to_string()]);
        assert!(!s.contains("fakesid"));
        let e = format!("{:#}", save(&d, "SID=fakesid").unwrap_err());
        assert!(!e.contains("fakesid"));
        assert!(ALLOWED_METHODS.iter().all(|m| !m.starts_with("Network.")));
        cleanup(&d);
    }

    #[test]
    fn logged_out_cookie_is_not_written_and_login_keeps_waiting() {
        let r = Rig::new();
        let d = tmpdir("v1");
        let calls = Cell::new(0);
        let verify = |_: &str| {
            calls.set(calls.get() + 1);
            false
        };
        let e = login_with(&mut r.launcher(Some(0), true), &mut Paste(None), &d, &r.clock, LOGIN_TIMEOUT, &verify).unwrap_err();
        assert!(e.to_string().contains("timed out"));
        assert!(r.clock.0.get() >= 300);
        assert!(!d.exists());
        // The same refused header is not sent again.
        assert_eq!(calls.get(), 1);
        assert!(r.closed_at.get().is_some());
        cleanup(&d);
    }

    #[test]
    fn logged_out_refresh_fails_and_keeps_the_old_file() {
        let r = Rig::new();
        let d = tmpdir("v2");
        save(&d, "SAPISID=old").unwrap();
        let mut f = Refresher::default();
        assert!(f.refresh(&mut r.launcher(Some(0), true), &d, &r.clock, &|_| false).is_err());
        assert_eq!(std::fs::read_to_string(d.join(COOKIES_FILE)).unwrap(), "SAPISID=old");
        cleanup(&d);
    }

    #[test]
    fn verified_cookie_is_written() {
        let r = Rig::new();
        let d = tmpdir("v3");
        let seen = RefCell::new(String::new());
        let verify = |h: &str| {
            *seen.borrow_mut() = h.to_string();
            true
        };
        login_with(&mut r.launcher(Some(0), true), &mut Paste(None), &d, &r.clock, LOGIN_TIMEOUT, &verify).unwrap();
        assert_eq!(*seen.borrow(), "SID=fakesid; SAPISID=fakesapisid");
        assert_eq!(std::fs::read_to_string(d.join(COOKIES_FILE)).unwrap(), *seen.borrow());
        cleanup(&d);
    }
}
