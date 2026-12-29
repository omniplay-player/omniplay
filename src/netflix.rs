//! Netflix web client: login (`nfview login netflix`), manifest and license through MSL,
//! the engine's license provider (`NetflixLicense`), and `nfpoc probe`.

use crate::cdm::{self, Cdm};
use crate::login_browser::{self, Cdp, GET_COOKIES};
use crate::msl::{self, Cookies, Msl, Site};
use crate::nfsource;
use anyhow::{anyhow, bail, Context, Result};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

// Netflix Widevine service certificate (privacy mode), from plugin.video.netflix.
const SERVICE_CERT: &str = concat!(
    "Cr0CCAMSEOVEukALwQ8307Y2+LVP+0MYh/HPkwUijgIwggEKAoIBAQDm875btoWUbGqQD8eA",
    "GuBlGY+Pxo8YF1LQR+Ex0pDONMet8EHslcZRBKNQ/09RZFTP0vrYimyYiBmk9GG+S0wB3CRI",
    "TgweNE15cD33MQYyS3zpBd4z+sCJam2+jj1ZA4uijE2dxGC+gRBRnw9WoPyw7D8RuhGSJ95O",
    "Etzg3Ho+mEsxuE5xg9LM4+Zuro/9msz2bFgJUjQUVHo5j+k4qLWu4ObugFmc9DLIAohL58UR",
    "5k0XnvizulOHbMMxdzna9lwTw/4SALadEV/CZXBmswUtBgATDKNqjXwokohncpdsWSauH6vf",
    "S6FXwizQoZJ9TdjSGC60rUB2t+aYDm74cIuxAgMBAAE6EHRlc3QubmV0ZmxpeC5jb20SgAOE",
    "0y8yWw2Win6M2/bw7+aqVuQPwzS/YG5ySYvwCGQd0Dltr3hpik98WijUODUr6PxMn1ZYXOLo",
    "3eED6xYGM7Riza8XskRdCfF8xjj7L7/THPbixyn4mULsttSmWFhexzXnSeKqQHuoKmerqu0n",
    "u39iW3pcxDV/K7E6aaSr5ID0SCi7KRcL9BCUCz1g9c43sNj46BhMCWJSm0mx1XFDcoKZWhpj",
    "5FAgU4Q4e6f+S8eX39nf6D6SJRb4ap7Znzn7preIvmS93xWjm75I6UBVQGo6pn4qWNCgLYlG",
    "GCQCUm5tg566j+/g5jvYZkTJvbiZFwtjMW5njbSRwB3W4CrKoyxw4qsJNSaZRTKAvSjTKdqV",
    "DXV/U5HK7SaBA6iJ981/aforXbd2vZlRXO/2S+Maa2mHULzsD+S5l4/YGpSt7PnkCe25F+nA",
    "ovtl/ogZgjMeEdFyd/9YMYjOS4krYmwp3yJ7m9ZzYCQ6I8RQN4x/yLlHG5RH/+WNLNUs6JAZ",
    "0fFdCmw="
);
// Fixed pre-init PSSH (KID 0000000003d267490000000000000000) used before the manifest.
const PREINIT_PSSH: &str = "AAAANHBzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAABQIARIQAAAAAAPSZ0kAAAAAAAAAAA==";

// ---------------------------------------------------------------- the login

/// Page of the dedicated login browser (REQ-MSV-081).
pub const LOGIN_URL: &str = "https://www.netflix.com/login";
/// Page the background update loads (REQ-MSV-084).
const REFRESH_URL: &str = "https://www.netflix.com/browse";
/// The only URL `Network.getCookies` is asked about.
const COOKIE_URL: &str = "https://www.netflix.com/";
/// Domain of the cookie check (`login_browser::Guarded`).
const COOKIE_DOMAIN: &str = "netflix.com";
/// Time between two cookie checks (REQ-MSV-081).
pub const LOGIN_POLL: Duration = Duration::from_secs(2);
/// How long the user has to log in (REQ-MSV-081).
pub const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);
/// Time limit of the background update (REQ-MSV-084).
pub const REFRESH_TIMEOUT: Duration = Duration::from_secs(30);
/// The page needs this long to renew its cookies before the background update reads them.
/// A command that starts before a time limit may finish this much after it.
const CALL_SLACK: Duration = Duration::from_secs(10);
const REFRESH_SETTLE: Duration = Duration::from_secs(3);
/// The command of the paste login, named when the browser login does not finish.
pub const PASTE_COMMAND: &str = "omniplay login netflix --paste";
/// The CDP methods this program sends to the login browser.
pub const LOGIN_METHODS: &[&str] = &["Target.createTarget", "Target.attachToTarget", "Target.closeTarget", "Browser.close"];

/// Time source of the login poll. Tests give a fake that moves with the fake browser.
pub trait Clock {
    fn elapsed(&self) -> Duration;
    fn pause(&mut self, d: Duration);
}

/// The wall clock.
pub struct RealClock(std::time::Instant);

impl RealClock {
    pub fn new() -> RealClock {
        RealClock(std::time::Instant::now())
    }
}

impl Default for RealClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for RealClock {
    fn elapsed(&self) -> Duration {
        self.0.elapsed()
    }
    fn pause(&mut self, d: Duration) {
        std::thread::sleep(d);
    }
}

/// Log line of a step. Names and `ok` only: never a cookie, a token or a URL query.
fn step_line(what: &str, name: &str, ok: bool) -> String {
    format!("[netflix] {what} step={name} ok={}", u8::from(ok))
}

/// The login cookies of a `Network.getCookies` answer: `NetflixId`, `SecureNetflixId` and the
/// optional `nfvdid`. None until both session cookies are there (as `Cookies::load` needs).
fn login_cookies(answer: &Value) -> Option<Cookie3> {
    let list = answer.get("cookies")?.as_array()?;
    let get = |name: &str| {
        list.iter()
            .filter(|c| c.get("name").and_then(Value::as_str) == Some(name))
            .filter(|c| c.get("domain").and_then(Value::as_str).is_some_and(|d| d.trim_start_matches('.').ends_with(COOKIE_DOMAIN)))
            .filter_map(|c| c.get("value").and_then(Value::as_str))
            .find(|v| !v.is_empty())
            .map(str::to_string)
    };
    Some((get("NetflixId")?, get("SecureNetflixId")?, get("nfvdid")))
}

/// The text of the cookie file (the same for the paste login and the browser login).
fn cookie_file_text(netflix_id: &str, secure: &str, nfvdid: Option<&str>) -> String {
    let mut v = json!({"NetflixId": netflix_id.trim(), "SecureNetflixId": secure.trim()});
    if let Some(c) = nfvdid.map(str::trim).filter(|c| !c.is_empty()) {
        v["nfvdid"] = json!(c);
    }
    v.to_string()
}

/// The lock of the cookie file (`msl::lock_login_file`), so a login and a cookie rotation do not
/// write at the same time. Makes the directory for the first login.
fn lock_cookie_file(path: &Path) -> Result<std::fs::File> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    msl::lock_login_file(path).context("lock the Netflix login data file")
}

/// Who writes the cookie file.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Writer {
    /// The user logs in: a file that is not there is made.
    Login,
    /// The background update: a file that is gone under the lock (a logout) is not made again.
    Refresh,
}

/// The background update found no cookie file: the user logged out.
#[derive(Debug)]
struct LoggedOut;

impl std::fmt::Display for LoggedOut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("logged out")
    }
}

impl std::error::Error for LoggedOut {}

/// `LoggedOut` when the cookie file is not there. Call it with the lock held.
fn still_logged_in(path: &Path) -> Result<()> {
    if path.exists() {
        Ok(())
    } else {
        Err(LoggedOut.into())
    }
}

/// Write the cookie file. Returns true when the content changed.
fn write_cookie_file(path: &PathBuf, text: &str, writer: Writer) -> Result<bool> {
    let _lock = lock_cookie_file(path)?;
    if writer == Writer::Refresh {
        still_logged_in(path)?;
    }
    let same = std::fs::read_to_string(path).is_ok_and(|old| old == text);
    if !same {
        msl::write_private(path, text.as_bytes())?;
    }
    Ok(!same)
}

/// One CDP command and its answer. Events and answers of other commands are dropped.
fn call(cdp: &mut dyn Cdp, clock: &dyn Clock, limit: Duration, next_id: &mut u64, method: &str, params: Value, session: Option<&str>) -> Result<Value> {
    *next_id += 1;
    let id = *next_id;
    let mut msg = json!({"id": id, "method": method, "params": params});
    if let Some(s) = session {
        msg["sessionId"] = json!(s);
    }
    cdp.send(&msg)?;
    loop {
        let left = limit.checked_sub(clock.elapsed()).filter(|l| !l.is_zero()).ok_or_else(|| anyhow!("{method}: timeout"))?;
        match cdp.recv(left.min(Duration::from_secs(1)))? {
            Some(m) if m.get("id").and_then(Value::as_u64) == Some(id) => {
                if m.get("error").is_some() {
                    bail!("{method}: refused");
                }
                return Ok(m.get("result").cloned().unwrap_or(Value::Null));
            }
            _ => {}
        }
    }
}

/// A tab on `url` and a CDP session on it.
struct Tab<'a> {
    cdp: &'a mut dyn Cdp,
    session: String,
    ids: u64,
}

impl Tab<'_> {
    fn open<'a>(cdp: &'a mut dyn Cdp, clock: &dyn Clock, limit: Duration, url: &str) -> Result<Tab<'a>> {
        let mut ids = 0;
        let t = call(cdp, clock, limit, &mut ids, "Target.createTarget", json!({"url": url}), None)?;
        let target = t.get("targetId").and_then(Value::as_str).ok_or_else(|| anyhow!("no targetId"))?.to_string();
        let s = call(cdp, clock, limit, &mut ids, "Target.attachToTarget", json!({"targetId": target, "flatten": true}), None)?;
        let session = s.get("sessionId").and_then(Value::as_str).ok_or_else(|| anyhow!("no sessionId"))?.to_string();
        Ok(Tab { cdp, session, ids })
    }

    /// The login cookies now (names only are tested; values go to the caller).
    fn cookies(&mut self, clock: &dyn Clock, limit: Duration) -> Result<Option<Cookie3>> {
        let a = call(self.cdp, clock, limit, &mut self.ids, GET_COOKIES, json!({"urls": [COOKIE_URL]}), Some(&self.session))?;
        Ok(login_cookies(&a))
    }
}

/// `NetflixId`, `SecureNetflixId` and the optional `nfvdid`.
pub type Cookie3 = (String, String, Option<String>);

/// How the browser login ended.
#[derive(Debug, PartialEq, Eq)]
pub enum BrowserLogin {
    /// The login cookies are in the cookie file; the browser is closed.
    Saved,
    /// No login in `LOGIN_TIMEOUT`; the browser is closed.
    Timeout,
}

/// REQ-MSV-081: open the login page, check the cookies every `LOGIN_POLL`, write the cookie file
/// when both session cookies are there, then close the browser. `save` gets the file text.
pub fn browser_login(cdp: &mut dyn Cdp, clock: &mut dyn Clock, verify: &dyn Fn(&Cookie3) -> bool, save: &dyn Fn(&str) -> Result<bool>, log: &dyn Fn(&str)) -> Result<BrowserLogin> {
    let r = browser_login_inner(cdp, clock, verify, save, log);
    cdp.finish();
    r
}

fn browser_login_inner(cdp: &mut dyn Cdp, clock: &mut dyn Clock, verify: &dyn Fn(&Cookie3) -> bool, save: &dyn Fn(&str) -> Result<bool>, log: &dyn Fn(&str)) -> Result<BrowserLogin> {
    let mut tab = match Tab::open(cdp, clock, LOGIN_TIMEOUT + CALL_SLACK, LOGIN_URL) {
        Ok(t) => {
            log(&step_line("login", "open", true));
            t
        }
        Err(e) => {
            log(&step_line("login", "open", false));
            return Err(e);
        }
    };
    let mut hinted = false;
    let mut refused: Option<Cookie3> = None;
    loop {
        if let Some((a, b, c)) = tab.cookies(clock, LOGIN_TIMEOUT + CALL_SLACK)? {
            // Cookies that were there before the login (an old profile, a visitor) do not count:
            // the website must accept them (`Site::fetch`) before the browser closes.
            // The same refused cookies are not sent to the website again: only a change is
            // checked again (at most one `Site::fetch` per new value).
            let now = (a.clone(), b.clone(), c.clone());
            if refused.as_ref() == Some(&now) || !verify(&now) {
                refused = Some(now);
                if !hinted {
                    hinted = true;
                    log(&step_line("login", "verify", false));
                    eprintln!("Netflix 還沒有登入。請在瀏覽器視窗內登入。");
                }
                if clock.elapsed() >= LOGIN_TIMEOUT {
                    log(&step_line("login", "wait", false));
                    return Ok(BrowserLogin::Timeout);
                }
                clock.pause(LOGIN_POLL);
                continue;
            }
            let r = save(&cookie_file_text(&a, &b, c.as_deref()));
            log(&step_line("login", "save", r.is_ok()));
            r?;
            return Ok(BrowserLogin::Saved);
        }
        if clock.elapsed() >= LOGIN_TIMEOUT {
            log(&step_line("login", "wait", false));
            return Ok(BrowserLogin::Timeout);
        }
        clock.pause(LOGIN_POLL);
    }
}

/// REQ-MSV-084: load the service page in the headless browser, read the login cookies, write the
/// cookie file when they changed. True: the cookie file has both session cookies now. At most
/// `REFRESH_TIMEOUT`. The browser is closed.
pub fn refresh_with(cdp: &mut dyn Cdp, clock: &mut dyn Clock, save: &dyn Fn(&str) -> Result<bool>, log: &dyn Fn(&str)) -> bool {
    let r = (|| -> Result<bool> {
        let mut tab = Tab::open(cdp, clock, REFRESH_TIMEOUT, REFRESH_URL)?;
        log(&step_line("refresh", "open", true));
        clock.pause(REFRESH_SETTLE);
        let Some((a, b, c)) = tab.cookies(clock, REFRESH_TIMEOUT)? else { return Ok(false) };
        let changed = save(&cookie_file_text(&a, &b, c.as_deref()))?;
        log(&format!("[netflix] refresh step=save ok=1 changed={}", u8::from(changed)));
        Ok(true)
    })();
    cdp.finish();
    r.unwrap_or_else(|e| {
        log(&refresh_failed_line(&e, "cookies"));
        false
    })
}

/// The log line of a failed background update: a logout, or the step `name`. No error text.
fn refresh_failed_line(e: &anyhow::Error, name: &str) -> String {
    if e.is::<LoggedOut>() {
        "[netflix] refresh skipped: logged out".into()
    } else {
        step_line("refresh", name, false)
    }
}

/// The background update of the cookie file `path`. The browser opens (`open`) only when the file
/// is there; the file is not made again after a logout.
fn refresh_file(path: &PathBuf, open: impl FnOnce() -> Result<Box<dyn Cdp>>, clock: &mut dyn Clock, log: &dyn Fn(&str)) -> bool {
    let ready = || -> Result<()> {
        let _lock = lock_cookie_file(path)?;
        still_logged_in(path)
    };
    // The lock is free again while the browser runs: a logout does not wait for it.
    match ready().and_then(|()| open()) {
        Ok(mut cdp) => refresh_with(cdp.as_mut(), clock, &|t| write_cookie_file(path, t, Writer::Refresh), log),
        Err(e) => {
            log(&refresh_failed_line(&e, "launch"));
            false
        }
    }
}

/// Set after the first background update of this run; cleared by a re-login (REQ-MSV-084).
static REFRESH_TRIED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A re-login happened: the next expiry may be updated in the background again.
pub fn reset_refresh() {
    REFRESH_TRIED.store(false, std::sync::atomic::Ordering::SeqCst);
}

/// Mark the background update as tried (for the test of the reset).
pub fn mark_refresh_tried() {
    REFRESH_TRIED.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// True after a background update was tried and no re-login came since.
pub fn refresh_tried() -> bool {
    REFRESH_TRIED.load(std::sync::atomic::Ordering::SeqCst)
}

/// Run `refresh` unless an update was tried already (`tried`). The first call sets `tried`.
pub fn once(tried: &std::sync::atomic::AtomicBool, refresh: impl FnOnce() -> bool) -> bool {
    !tried.swap(true, std::sync::atomic::Ordering::SeqCst) && refresh()
}

/// The request `first` failed. When `expired` says so, try `refresh` once; when it worked, send
/// the request again with `again` (REQ-MSV-084 (2)). Any other result stays.
pub fn retry_after_refresh<T, E>(first: Result<T, E>, expired: impl Fn(&E) -> bool, refresh: impl FnOnce() -> bool, again: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    match first {
        Err(e) if expired(&e) => {
            if refresh() {
                again()
            } else {
                Err(e)
            }
        }
        r => r,
    }
}

/// The background update with the dedicated profile and `--headless=new`, once per run
/// (`REFRESH_TRIED`). On success the shared session cookies of `cookies` are the new ones.
pub fn background_refresh(cookies: &Cookies) -> bool {
    once(&REFRESH_TRIED, || {
        let log = |l: &str| eprintln!("{l}");
        let open = || -> Result<Box<dyn Cdp>> {
            let bin = login_browser::find_browser()?;
            let c = login_browser::launch(&bin, &login_browser::profile_dir("netflix"), true)?;
            Ok(Box::new(login_browser::Guarded::new(c, LOGIN_METHODS, Some(COOKIE_DOMAIN))))
        };
        let ok = refresh_file(&msl::config_dir().join("cookies.json"), open, &mut RealClock::new(), &log);
        match (ok, Cookies::load()) {
            (true, Ok(c)) => {
                cookies.set_session(Some(c.netflix_id()), Some(c.secure_netflix_id()));
                true
            }
            _ => false,
        }
    })
}

/// `omniplay login netflix`: the dedicated browser (REQ-MSV-081). No browser: the paste login.
pub fn login() -> Result<()> {
    eprintln!("omniplay 會開一個專用瀏覽器視窗。請在視窗內登入。");
    let log = |l: &str| eprintln!("{l}");
    let open = || -> Result<Box<dyn Cdp>> {
        let bin = login_browser::find_browser()?;
        let c = login_browser::launch(&bin, &login_browser::profile_dir("netflix"), false)?;
        Ok(Box::new(login_browser::Guarded::new(c, LOGIN_METHODS, Some(COOKIE_DOMAIN))))
    };
    let path = msl::config_dir().join("cookies.json");
    login_with(open, login_paste, &mut RealClock::new(), &site_accepts, &|t| write_cookie_file(&path, t, Writer::Login), &log)?;
    verify()
}

/// The flow of `login` with a given browser, paste login, clock and cookie file.
pub fn login_with(open: impl FnOnce() -> Result<Box<dyn Cdp>>, paste: impl FnOnce() -> Result<()>, clock: &mut dyn Clock, verify: &dyn Fn(&Cookie3) -> bool, save: &dyn Fn(&str) -> Result<bool>, log: &dyn Fn(&str)) -> Result<()> {
    let mut cdp = match open() {
        Ok(c) => c,
        Err(e) => {
            log("[netflix] login fallback=no-browser");
            eprintln!("{} {e:#}", login_browser::NO_BROWSER);
            return paste();
        }
    };
    match browser_login(cdp.as_mut(), clock, verify, save, log)? {
        BrowserLogin::Saved => Ok(()),
        BrowserLogin::Timeout => bail!("5 分鐘內沒有登入，瀏覽器已關閉。備用的指令：{PASTE_COMMAND}"),
    }
}

/// True unless the website says these cookies are not a login (`SiteError::NotLoggedIn`). Another
/// error (the network) is not a verdict on the login, so it counts as accepted.
fn site_accepts(c: &Cookie3) -> bool {
    let cookies = Cookies::new(c.0.clone(), c.1.clone(), c.2.clone());
    !matches!(Site::fetch(&cookies).err().and_then(|e| e.downcast_ref::<msl::SiteError>().map(|s| matches!(s, msl::SiteError::NotLoggedIn(_)))), Some(true))
}

/// Check the saved cookies against the website (no MSL yet).
fn verify() -> Result<()> {
    let site = Site::fetch(&Cookies::load()?)?;
    eprintln!("OK: cookies accepted by netflix.com (ESN prefix {}).", site.esn.split('-').take(2).collect::<Vec<_>>().join("-"));
    Ok(())
}

/// `omniplay login netflix --paste`: the values are pasted from the browser (REQ-CLI-052).
pub fn login_paste() -> Result<()> {
    eprintln!("Paste cookie values from Chrome (DevTools > Application > Cookies > https://www.netflix.com).");
    let cookies = msl::config_dir().join("cookies.json");
    eprintln!("Input is hidden. Values are stored only in {} (mode 600).", cookies.display());
    let a = rpassword::prompt_password("NetflixId: ")?;
    let b = rpassword::prompt_password("SecureNetflixId: ")?;
    let c = rpassword::prompt_password("nfvdid (optional, Enter to skip): ")?;
    if a.trim().is_empty() || b.trim().is_empty() {
        bail!("NetflixId and SecureNetflixId are required");
    }
    {
        let _lock = lock_cookie_file(&cookies)?;
        msl::write_private(&cookies, cookie_file_text(&a, &b, Some(&c)).as_bytes())?;
    }
    verify()
}

/// Title id from a number or a `/watch/<id>` URL.
pub fn parse_id(arg: &str) -> Result<u64> {
    if let Some(c) = regex::Regex::new(r"/watch/(\d+)").unwrap().captures(arg) {
        return Ok(c[1].parse()?);
    }
    let digits: String = arg
        .rsplit(['/', '='])
        .find(|s| !s.is_empty() && s.chars().next().unwrap().is_ascii_digit())
        .unwrap_or(arg)
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().with_context(|| format!("no numeric title id in {arg:?}"))
}

/// Pick the streams for `probe` from the parsed manifest (`nfsource`): the video URL, and the
/// two stderr lines qa compares: `video ... | audio ...` and `subtitles <lang>: found|not available`.
fn prepare(m: &Value, max_h: Option<u32>, want: &str) -> Result<(String, [String; 2])> {
    let t = nfsource::from_manifest(m, max_h)?;
    let (v, a) = (&t.video, &t.audio[t.default_audio]);
    let l1 = format!(
        "video {} {}x{} {} kbps | audio {} {} {} kbps",
        v.stream.profile, v.width, v.height, v.stream.bitrate_kbps, a.lang, a.stream.profile, a.stream.bitrate_kbps
    );
    // Subtitles: WebVTT (not encrypted), first non-forced track in the wanted language.
    let subs = t.texts.iter().any(|x| !x.forced && x.lang == want);
    let l2 = format!("subtitles {want}: {}", if subs { "found" } else { "not available" });
    Ok((v.stream.url.clone(), [l1, l2]))
}

/// URL of the highest-resolution H.264 video (at most NFPLAY_MAX_HEIGHT). Prints the chosen
/// video and native audio, and whether subtitles in NFPLAY_SUB_LANG (default zh-Hant) exist.
fn pick_streams(m: &Value) -> Result<String> {
    let max_h = std::env::var("NFPLAY_MAX_HEIGHT").ok().and_then(|v| v.parse().ok());
    let want = std::env::var("NFPLAY_SUB_LANG").unwrap_or_else(|_| "zh-Hant".into());
    let (video, lines) = prepare(m, max_h, &want)?;
    for l in lines {
        eprintln!("{l}");
    }
    Ok(video)
}

struct Release {
    href: String,
    sid: String,
}

/// Result of `negotiate`. `xid` is set even when the license has no release link
/// (B4 playback events use it).
struct Negotiated {
    manifest: Value,
    release: Option<Release>,
    xid: String,
}

/// An error for the log, URL queries cut (`seek_index::redact_queries`, G7-PLAY review N3).
fn log_err(e: &anyhow::Error) -> String {
    crate::seek_index::redact_queries(&format!("{e:#}"))
}

/// Log the result of a release. `after_error`: sent on an error path (G7-NET3).
fn report_release(res: Result<()>, after_error: bool) {
    match (res, after_error) {
        (Ok(()), false) => eprintln!("license released"),
        (Err(e), false) => eprintln!("license release failed: {}", log_err(&e)),
        (Ok(()), true) => eprintln!("license released after error"),
        (Err(e), true) => eprintln!("license release after error failed: {}", log_err(&e)),
    }
}

/// A license the server has issued, from `msl.license` until it is handed on (`keep`) or
/// released (`release`). Dropped in any other way (an error path), it sends the release.
/// Each way takes the link out first, so one license is released at most once (E123).
struct PendingRelease<F: Fn(&Release) -> Result<()>> {
    link: Option<Release>,
    send: F,
}

impl<F: Fn(&Release) -> Result<()>> PendingRelease<F> {
    fn new(link: Option<Release>, send: F) -> Self {
        PendingRelease { link, send }
    }

    /// Hand the license on; the caller releases it after playback.
    fn keep(mut self) -> Option<Release> {
        self.link.take()
    }

    /// Release now. `None`: the license has no release link.
    fn release(mut self) -> Option<Result<()>> {
        let r = self.link.take()?;
        Some((self.send)(&r))
    }
}

impl<F: Fn(&Release) -> Result<()>> Drop for PendingRelease<F> {
    fn drop(&mut self) {
        if let Some(r) = self.link.take() {
            report_release((self.send)(&r), true);
        }
    }
}

/// The network and CDM steps of the license exchange, replaceable in tests.
trait LicenseSteps {
    /// License request. The first try (`retry` false) uses the manifest's session and
    /// challenge; the retry asks for a new challenge with the title PSSH.
    fn request(&mut self, retry: bool) -> Result<(Vec<u8>, Option<Release>)>;
    /// Apply the license to the CDM; returns the number of usable keys.
    fn update(&mut self, lic: &[u8]) -> Result<usize>;
}

/// License retry policy. When the first license has no usable key, it is released (when it
/// has a link) before the retry, so it does not hold a stream slot (E123). Every license
/// the server issued and that is not returned is released before the error is (G7-NET3):
/// `update` failed, or no usable key after the retry. A failed request has no license and
/// no release.
fn license_flow(s: &mut impl LicenseSteps, release: impl Fn(&Release) -> Result<()>) -> Result<Option<Release>> {
    match s.request(false) {
        Ok((lic, link)) => {
            let first = PendingRelease::new(link, &release);
            match s.update(&lic) {
                Ok(n) if n > 0 => {
                    eprintln!("license ok: {n} usable key(s)");
                    return Ok(first.keep());
                }
                Ok(_) => match first.release() {
                    Some(Ok(())) => eprintln!("first license had no usable key; released before retry"),
                    Some(Err(e)) => eprintln!("release before retry failed: {}", log_err(&e)),
                    None => eprintln!("first license had no usable key and no release link"),
                },
                Err(e) => {
                    eprintln!("license with pre-init session failed ({})", log_err(&e));
                    drop(first);
                }
            }
        }
        Err(e) => eprintln!("license with pre-init session failed ({})", log_err(&e)),
    }
    eprintln!("retrying with title PSSH");
    let (lic, link) = s.request(true).context("license request")?;
    let second = PendingRelease::new(link, &release);
    let n = s.update(&lic)?;
    if n == 0 {
        bail!("license applied but no usable keys");
    }
    eprintln!("license ok: {n} usable key(s)");
    Ok(second.keep())
}

/// `LicenseSteps` with the real CDM and MSL.
struct CdmLicense<'a> {
    c: &'a mut Cdm,
    msl: &'a Msl,
    manifest: &'a Value,
    href: &'a str,
    challenge: &'a [u8],
    sid: &'a str,
    xid: &'a str,
}

impl LicenseSteps for CdmLicense<'_> {
    fn request(&mut self, retry: bool) -> Result<(Vec<u8>, Option<Release>)> {
        let (ch, sid) = if retry {
            let pssh = B64.decode(self.manifest["video_tracks"][0]["drmHeader"]["bytes"].as_str().ok_or_else(|| anyhow!("no drmHeader"))?)?;
            let ch = self.c.license_challenge(&pssh)?;
            (ch, self.c.session_id().unwrap_or("session").to_string())
        } else {
            (self.challenge.to_vec(), self.sid.to_string())
        };
        let (lic, href) = self.msl.license(self.href, &ch, &sid, self.xid)?;
        Ok((lic, href.map(|href| Release { href, sid })))
    }

    fn update(&mut self, lic: &[u8]) -> Result<usize> {
        self.c.update(lic)?;
        let keys = self.c.keys();
        let n = keys.iter().filter(|(_, s)| *s == cdm::KEY_USABLE).count();
        if n > 0 {
            for (k, st) in keys { eprintln!("  key {} status {st}", k.iter().map(|b| format!("{b:02x}")).collect::<String>()); }
            for t in self.manifest["video_tracks"].as_array().into_iter().flatten() {
                eprintln!("  video drmHeader keyId {}", t["drmHeader"]["keyId"].as_str().and_then(|k| B64.decode(k).ok()).map(|k| k.iter().map(|b| format!("{b:02x}")).collect::<String>()).unwrap_or_default());
            }
        }
        Ok(n)
    }
}

/// Runs on the CDM thread: challenge -> manifest -> license.
fn negotiate(c: &mut Cdm, msl: &Msl, id: u64) -> Result<Negotiated> {
    c.set_server_certificate(&B64.decode(SERVICE_CERT)?)?;
    let challenge = c.license_challenge(&B64.decode(PREINIT_PSSH)?)?;
    let sid = c.session_id().unwrap_or("session").to_string();
    let xid = msl::new_xid();
    let manifest = msl.manifest(id, &challenge, &sid, &xid).context("manifest request")?;
    eprintln!("manifest ok: movieId {} duration {} ms", manifest["movieId"], manifest["duration"]);
    let href = manifest["links"]["license"]["href"].as_str().ok_or_else(|| anyhow!("no license href"))?.to_string();
    let mut steps = CdmLicense { c, msl, manifest: &manifest, href: &href, challenge: &challenge, sid: &sid, xid: &xid };
    let release = license_flow(&mut steps, |r| msl.release(&r.href, &r.sid, &xid))?;
    Ok(Negotiated { manifest, release, xid })
}

/// Debug: manifest only (no license, no stream slot), then print the box layout
/// of the chosen video stream's first fragment.
pub fn probe(arg: &str, cdm_path: &str, storage: std::path::PathBuf) -> Result<()> {
    let id = parse_id(arg)?;
    let msl = Msl::handshake(Cookies::load()?, msl::shared(Site::fetch(&Cookies::load()?)?))?;
    let manifest = fetch_manifest(std::sync::Arc::new(msl), id, cdm_path, storage)?;
    eprintln!("movieId {} duration {}", manifest["movieId"], manifest["duration"]);
    let video = pick_streams(&manifest)?;
    let mut buf = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(ureq::get(&video).call()?.into_reader(), 4 << 20), &mut buf)?;
    crate::mp4::dump(&buf, 0, buf.len(), 0);
    Ok(())
}

/// Manifest only (no license, no stream slot), from a CDM that lives only for this request.
/// The CDM is created and destroyed on its own thread, which has ended when this returns:
/// a CDM destroyed while `exit()` runs the library's static destructors crashes (DEF-EXIT-SEGV).
pub fn fetch_manifest(msl: std::sync::Arc<Msl>, id: u64, cdm_path: &str, storage: std::path::PathBuf) -> Result<Value> {
    let cdm_path = cdm_path.to_string();
    std::thread::spawn(move || {
        let mut c = Cdm::load(&cdm_path, &storage)?;
        c.set_server_certificate(&B64.decode(SERVICE_CERT)?)?;
        let ch = c.license_challenge(&B64.decode(PREINIT_PSSH)?)?;
        let sid = c.session_id().unwrap_or("session").to_string();
        msl.manifest(id, &ch, &sid, &msl::new_xid())
    })
    .join()
    .map_err(|_| anyhow!("CDM thread panicked"))?
}

/// The trailer manifest (UX-TRAILER-BTN, lead decision 127) from a CDM that lives only for the
/// challenge, as `fetch_manifest`: no license request, the CDM (and its session) is closed when
/// this returns. `main_id`: the title of the details page.
pub fn fetch_trailer_manifest(msl: std::sync::Arc<Msl>, trailer_id: u64, main_id: u64) -> Result<Value> {
    let storage = crate::storage_dir();
    std::thread::spawn(move || {
        let mut c = Cdm::load(crate::DEFAULT_CDM, &storage)?;
        c.set_server_certificate(&B64.decode(SERVICE_CERT)?)?;
        let ch = c.license_challenge(&B64.decode(PREINIT_PSSH)?)?;
        msl.trailer_manifest(trailer_id, main_id, &ch)
    })
    .join()
    .map_err(|_| anyhow!("CDM thread panicked"))?
}

/// Highest video resolution asked for by `open_title`.
pub const MAX_HEIGHT: u32 = 1080;

/// An `open_title` step failed: the detail for the log, the message for the user.
#[derive(Debug)]
pub struct OpenError {
    pub detail: anyhow::Error,
    pub message: &'static str,
    /// The service wants a new login (`msl::is_reauth`): `message` is `LOGIN_EXPIRED`.
    pub expired: bool,
}

/// The service refused the login of a site or handshake request: `msl::is_reauth`, the website
/// says "not logged in", or HTTP 401 or 403. Not a network error, a timeout or HTTP 5xx.
pub fn is_login_refused(e: &anyhow::Error) -> bool {
    if msl::is_reauth(e) {
        return true;
    }
    // The status is only in the text: `Site::fetch_as` and `msl::http_post`.
    let refused = |m: &str| regex::Regex::new(r"^(site request: \S+: status code (401|403)\b|handshake request: HTTP (401|403):)").unwrap().is_match(m);
    match e.downcast_ref::<msl::SiteError>() {
        Some(msl::SiteError::NotLoggedIn(_)) => true,
        Some(msl::SiteError::Other(m)) => refused(m),
        Some(msl::SiteError::Network(_)) => false,
        None => refused(&e.to_string()),
    }
}

/// Message for the user when the Netflix login is no longer valid.
pub const LOGIN_EXPIRED: &str = "登入已失效。請執行 omniplay login netflix 重新登入。";

/// The error of the manifest request.
fn manifest_error(detail: anyhow::Error) -> OpenError {
    let expired = msl::is_reauth(&detail);
    OpenError { detail, expired, message: if expired { LOGIN_EXPIRED } else { "無法取得影片資訊。請確認影片 id 正確，並檢查網路後重新播放。" } }
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message)
    }
}

impl std::error::Error for OpenError {}

/// What `open_title` returns: the source, the parsed title, the progress report ids and the intro
/// `(start, end)` in seconds of the manifest (`intro_range`, UX-SKIP-NF), and the recap range
/// (`recap_range`, UX-SKIP-RECAP-NF).
pub type OpenedTitle = (nfsource::Source, nfsource::NfTitle, EventIds, Option<(u32, u32)>, Option<(u32, u32)>);

/// Open a title for the engine (G7-PLAY, B3-PLAY): manifest (from a CDM used only for that
/// request) -> `nfsource::from_manifest` (H.264 up to `MAX_HEIGHT`) -> `Source::from_title` with
/// `NetflixLicense`. No license is asked for here: the engine's CDM asks for it.
/// `nfview play` and `nfview browse` share one `Msl` per program (no second handshake).
/// The third value carries what the B4 progress reports need (B4-WIRE).
pub fn open_title(msl: std::sync::Arc<Msl>, id: u64) -> std::result::Result<OpenedTitle, OpenError> {
    let m = fetch_manifest(msl.clone(), id, crate::DEFAULT_CDM, crate::storage_dir())
        .map_err(manifest_error)?;
    eprintln!("manifest ok: movieId {} duration {} ms", m["movieId"], m["duration"]);
    for line in crate::nf_manifest_shape::shape_lines(&m) {
        eprintln!("{line}");
    }
    let intro = intro_range(&m);
    match intro {
        Some((s, e)) => eprintln!("[nfmanifest] intro start={s} end={e}"),
        None => eprintln!("[nfmanifest] intro none"),
    }
    let recap = recap_range(&m);
    match recap {
        Some((s, e)) => eprintln!("[nfmanifest] recap start={s} end={e}"),
        None => eprintln!("[nfmanifest] recap none"),
    }
    let title = nfsource::from_manifest(&m, Some(MAX_HEIGHT))
        .map_err(|detail| OpenError { detail, expired: false, message: "這部影片沒有可以播放的串流（需要 H.264 影片與 AAC 音訊）。" })?;
    let (v, a) = (&title.video, &title.audio[title.default_audio]);
    eprintln!(
        "video {} {}x{} {} kbps | audio {} {} {} kbps | {} audio tracks, {} subtitle tracks",
        v.stream.profile,
        v.width,
        v.height,
        v.stream.bitrate_kbps,
        a.lang,
        a.stream.profile,
        a.stream.bitrate_kbps,
        title.audio.len(),
        title.texts.len()
    );
    let mut license = NetflixLicense::new(msl, id);
    license.expiry = nfsource::expiration_s(&m);
    let ids = EventIds { live: license.live.clone(), streams: event_streams(&m, &title) };
    let source = nfsource::Source::from_title(&title, title_pssh(&m), Box::new(license));
    Ok((source, title, ids, intro, recap))
}

/// The intro of a manifest (UX-SKIP-NF): the first `timecodeAnnotations[]` entry whose `type` is
/// `skip_credits`, as whole seconds `(start, end)`: start rounded up, end rounded down. None: no
/// such entry, a field missing or of the wrong type, or end <= start. Nothing else is read.
pub fn intro_range(m: &Value) -> Option<(u32, u32)> {
    annotation_range(m, "skip_credits")
}

/// The recap of a manifest (UX-SKIP-RECAP-NF, REQ-UX-037): as `intro_range`, for the first
/// `timecodeAnnotations[]` entry whose `type` is `recap`.
pub fn recap_range(m: &Value) -> Option<(u32, u32)> {
    annotation_range(m, "recap")
}

fn annotation_range(m: &Value, kind: &str) -> Option<(u32, u32)> {
    let e = m["timecodeAnnotations"].as_array()?.iter().find(|a| a["type"].as_str() == Some(kind))?;
    let ms = |k: &str| e[k].as_f64().filter(|v| v.is_finite() && *v >= 0.0 && *v / 1000.0 < f64::from(u32::MAX));
    let start = (ms("startOffsetMs")? / 1000.0).ceil() as u32;
    let end = (ms("endOffsetMs")? / 1000.0).floor() as u32;
    (end > start).then_some((start, end))
}

/// The ids of one playback that only the license step knows (B4-WIRE). Never logged.
#[derive(Clone)]
pub struct LiveIds {
    /// xid of the manifest and license requests on the engine's CDM.
    pub xid: String,
    /// That manifest's `links.events.href`.
    pub events_href: String,
}

/// Set by `NetflixLicense::license` once the license is in; `None` before, or when the
/// manifest has no events link.
pub type LiveSlot = std::sync::Arc<std::sync::Mutex<Option<LiveIds>>>;

/// What the progress reports (`playreport`) need from an opened title.
pub struct EventIds {
    pub live: LiveSlot,
    /// Track and downloadable ids, one entry per engine audio track (`View::audio_track`
    /// index: the default track first, as `Source::from_title`).
    pub streams: Vec<crate::events::Streams>,
}

/// An id field of the manifest as a string (`downloadable_id` can be a number or a string).
fn id_str(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// `new_track_id` of the track, and `downloadable_id` of its stream whose first URL is `url`.
fn track_ids(tracks: &Value, url: &str) -> (Option<String>, Option<String>) {
    for t in tracks.as_array().into_iter().flatten() {
        for s in t["streams"].as_array().into_iter().flatten() {
            if s["urls"][0]["url"].as_str() == Some(url) {
                return (id_str(&t["new_track_id"]), id_str(&s["downloadable_id"]));
            }
        }
    }
    (None, None)
}

/// `events::Streams` of the chosen streams (B0 3.3), found by stream URL in the manifest the
/// title was parsed from. Engine audio order: the default track first, then the others.
pub(crate) fn event_streams(m: &Value, t: &nfsource::NfTitle) -> Vec<crate::events::Streams> {
    let (video_track_id, video_downloadable_id) = track_ids(&m["video_tracks"], &t.video.stream.url);
    let text_track_id = m["timedtexttracks"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|x| x["isNoneTrack"].as_bool() == Some(true))
        .and_then(|x| id_str(&x["new_track_id"]));
    let mut order: Vec<usize> = (0..t.audio.len()).collect();
    if t.default_audio < order.len() {
        order.remove(t.default_audio);
        order.insert(0, t.default_audio);
    }
    order
        .into_iter()
        .map(|i| {
            let (audio_track_id, audio_downloadable_id) = track_ids(&m["audio_tracks"], &t.audio[i].stream.url);
            crate::events::Streams {
                video_track_id: video_track_id.clone(),
                video_downloadable_id: video_downloadable_id.clone(),
                audio_track_id,
                audio_downloadable_id,
                text_track_id: text_track_id.clone(),
            }
        })
        .collect()
}

/// The title PSSH of a manifest (`video_tracks[0].drmHeader.bytes`), empty when missing.
pub fn title_pssh(m: &Value) -> Vec<u8> {
    m["video_tracks"][0]["drmHeader"]["bytes"].as_str().and_then(|b| B64.decode(b).ok()).unwrap_or_default()
}

// ---- engine license provider (G7-PLAY) --------------------------------------

/// Sends a release request.
type SendRelease = Box<dyn Fn(&Release) -> Result<()> + Send>;

/// A license handed on by `license_flow`, released once: by `release`, or on drop.
struct Held {
    link: Option<Release>,
    send: SendRelease,
}

impl Held {
    /// False: the release request failed. True: released, or no link left (tried before).
    fn release(&mut self) -> bool {
        let Some(r) = self.link.take() else { return true };
        let res = (self.send)(&r);
        let ok = res.is_ok();
        report_release(res, false);
        ok
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.release();
    }
}

/// `nfsource::LicenseProvider` for a Netflix title. `license` runs these steps on the
/// engine's CDM: service certificate, pre-init challenge, manifest,
/// `license_flow` (retry, release of unused licenses). The `pssh` argument is not used:
/// the retry takes the PSSH of that manifest.
/// `release` sends the release once and prints `license released`. Dropped
/// with a license still held, it releases too.
pub struct NetflixLicense {
    msl: std::sync::Arc<Msl>,
    id: u64,
    held: Option<Held>,
    /// xid and events link of the licensed manifest, for the progress reports (B4-WIRE).
    live: LiveSlot,
    /// The earlier `expiration` of the manifests (`open_title`'s, whose stream URLs the engine
    /// plays, and the licensed one), Unix seconds (DEF-PAUSE-EXPIRE).
    expiry: Option<f64>,
}

impl NetflixLicense {
    pub fn new(msl: std::sync::Arc<Msl>, id: u64) -> Self {
        NetflixLicense { msl, id, held: None, live: LiveSlot::default(), expiry: None }
    }
}

impl nfsource::LicenseProvider for NetflixLicense {
    fn license(&mut self, c: &mut Cdm, _pssh: &[u8]) -> Result<()> {
        let n = negotiate(c, &self.msl, self.id).map_err(license_error)?;
        self.expiry = earlier(self.expiry, nfsource::expiration_s(&n.manifest));
        eprintln!("{}", expiry_line(self.expiry, c.expiry(), unix_now()));
        let href = n.manifest["links"]["events"]["href"].as_str().filter(|h| !h.is_empty());
        if href.is_none() {
            eprintln!("manifest has no events link: no progress reports");
        }
        *self.live.lock().unwrap_or_else(|e| e.into_inner()) = href.map(|h| LiveIds { xid: n.xid.clone(), events_href: h.to_string() });
        if let Some(r) = n.release {
            let (msl, xid) = (self.msl.clone(), n.xid);
            self.held = Some(Held { link: Some(r), send: Box::new(move |r| msl.release(&r.href, &r.sid, &xid)) });
        } else {
            eprintln!("license has no release link");
        }
        Ok(())
    }

    fn release(&mut self) -> bool {
        self.held.as_mut().is_none_or(Held::release)
    }

    fn manifest_expiry(&self) -> Option<f64> {
        self.expiry
    }
}

/// The earlier of 2 optional times.
fn earlier(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// Now in Unix seconds.
pub fn unix_now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

/// `[netflix] expiry manifest_s=<s|none> license_s=<s|none>`: the seconds left at `now` (Unix
/// seconds), never the times themselves (DEF-PAUSE-EXPIRE 4).
fn expiry_line(manifest: Option<f64>, license: Option<f64>, now: f64) -> String {
    let left = |t: Option<f64>| t.map_or("none".to_string(), |t| format!("{}", (t - now).round() as i64));
    format!("[netflix] expiry manifest_s={} license_s={}", left(manifest), left(license))
}

/// E123: the account's concurrent stream limit (`CONCURRENT_STREAM_QUOTA_EXCEEDED_FAULT`).
fn is_e123(full: &str) -> bool {
    full.contains("CONCURRENT_STREAM_QUOTA_EXCEEDED") || full.contains("E123")
}

/// Message for the user when the manifest or license request on the engine's CDM failed.
/// The full error goes to the log only: the screen shows no server text (REQ-PLAY-084).
fn license_error(e: anyhow::Error) -> anyhow::Error {
    let full = format!("{e:#}");
    eprintln!("[netflix] license failed: {}", crate::seek_index::redact_queries(&full));
    anyhow!(if msl::is_reauth(&e) { LOGIN_EXPIRED } else { license_message(&full) })
}

/// Message on the playback screen for E123. The screen shows the retry button only with it
/// (G7-RETRY): see `is_e123_message`.
pub const E123_MESSAGE: &str = "同時播放的名額已滿（E123），無法播放。請停止其他裝置上的播放，再按「重試」。名額可能要幾分鐘才會釋放。仍然顯示這則訊息時，請再按一次「重試」。";

/// The message shown on the playback screen (`View::error`) is the E123 one.
pub fn is_e123_message(shown: &str) -> bool {
    shown == E123_MESSAGE
}

/// The error of a playback (`View::error`) is the expired login (`license_error`,
/// DEF-NF-MIDPLAY-RELOGIN).
pub fn is_login_expired_message(shown: &str) -> bool {
    shown == LOGIN_EXPIRED
}

fn license_message(full: &str) -> &'static str {
    if is_e123(full) {
        E123_MESSAGE
    } else if full.contains("timed out") {
        "取得播放授權逾時，無法播放。請檢查網路連線，關閉視窗後重新播放。"
    } else {
        "無法取得播放授權，無法播放。請確認已登入（omniplay login netflix）並檢查網路，關閉視窗後重新播放。"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intro_from_skip_credits_rounds_inward() {
        let m = serde_json::json!({"timecodeAnnotations": [
            {"type": "recap", "startOffsetMs": 1000, "endOffsetMs": 9000},
            {"type": "skip_credits", "startOffsetMs": 5001, "endOffsetMs": 61999},
            {"type": "skip_credits", "startOffsetMs": 1000, "endOffsetMs": 2000},
        ]});
        assert_eq!(intro_range(&m), Some((6, 61)));
        let exact = serde_json::json!({"timecodeAnnotations": [{"type": "skip_credits", "startOffsetMs": 5000, "endOffsetMs": 61000}]});
        assert_eq!(intro_range(&exact), Some((5, 61)));
    }

    #[test]
    fn recap_from_recap_rounds_inward_and_takes_the_first() {
        let m = serde_json::json!({"timecodeAnnotations": [
            {"type": "skip_credits", "startOffsetMs": 100000, "endOffsetMs": 160000},
            {"type": "recap", "startOffsetMs": 5001, "endOffsetMs": 34999},
            {"type": "recap", "startOffsetMs": 1000, "endOffsetMs": 2000},
        ]});
        assert_eq!(recap_range(&m), Some((6, 34)));
        assert_eq!(intro_range(&m), Some((100, 160)));
        let exact = serde_json::json!({"timecodeAnnotations": [{"type": "recap", "startOffsetMs": 5000, "endOffsetMs": 35000}]});
        assert_eq!(recap_range(&exact), Some((5, 35)));
    }

    #[test]
    fn no_recap_without_recap_or_with_bad_fields() {
        let none = [
            serde_json::json!({}),
            serde_json::json!({"timecodeAnnotations": []}),
            serde_json::json!({"timecodeAnnotations": [{"type": "start", "startOffsetMs": 0, "endOffsetMs": 5000}, {"type": "ending", "startOffsetMs": 1, "endOffsetMs": 9000}, {"type": "skip_credits", "startOffsetMs": 1, "endOffsetMs": 9000}]}),
            serde_json::json!({"timecodeAnnotations": [{"type": "recap", "startOffsetMs": 10000, "endOffsetMs": 10000}]}),
            serde_json::json!({"timecodeAnnotations": [{"type": "recap", "startOffsetMs": 1500, "endOffsetMs": 2400}]}),
            serde_json::json!({"timecodeAnnotations": [{"type": "recap", "startOffsetMs": 9000, "endOffsetMs": 1000}]}),
            serde_json::json!({"timecodeAnnotations": [{"type": "recap", "startOffsetMs": 1000}]}),
            serde_json::json!({"timecodeAnnotations": [{"type": "recap", "startOffsetMs": "1000", "endOffsetMs": 5000}]}),
            serde_json::json!({"timecodeAnnotations": [{"type": "recap", "startOffsetMs": -1000, "endOffsetMs": 5000}]}),
            // the first `recap` is bad: no fallback to a later one
            serde_json::json!({"timecodeAnnotations": [{"type": "recap", "startOffsetMs": 9000, "endOffsetMs": 1000}, {"type": "recap", "startOffsetMs": 1000, "endOffsetMs": 9000}]}),
        ];
        for m in &none {
            assert_eq!(recap_range(m), None, "{m}");
        }
    }

    #[test]
    fn no_intro_without_skip_credits_or_with_bad_fields() {
        let none = [
            serde_json::json!({}),
            serde_json::json!({"timecodeAnnotations": "x"}),
            serde_json::json!({"timecodeAnnotations": []}),
            serde_json::json!({"timecodeAnnotations": [{"type": "start", "startOffsetMs": 0, "endOffsetMs": 5000}, {"type": "ending", "startOffsetMs": 1, "endOffsetMs": 9000}, {"type": "recap", "startOffsetMs": 1, "endOffsetMs": 9000}]}),
            // end <= start (also after rounding: 1500 -> 2, 2400 -> 2)
            serde_json::json!({"timecodeAnnotations": [{"type": "skip_credits", "startOffsetMs": 10000, "endOffsetMs": 10000}]}),
            serde_json::json!({"timecodeAnnotations": [{"type": "skip_credits", "startOffsetMs": 1500, "endOffsetMs": 2400}]}),
            serde_json::json!({"timecodeAnnotations": [{"type": "skip_credits", "startOffsetMs": 9000, "endOffsetMs": 1000}]}),
            // missing or wrong type
            serde_json::json!({"timecodeAnnotations": [{"type": "skip_credits", "startOffsetMs": 1000}]}),
            serde_json::json!({"timecodeAnnotations": [{"type": "skip_credits", "endOffsetMs": 1000}]}),
            serde_json::json!({"timecodeAnnotations": [{"type": "skip_credits", "startOffsetMs": "1000", "endOffsetMs": 5000}]}),
            serde_json::json!({"timecodeAnnotations": [{"type": "skip_credits", "startOffsetMs": -1000, "endOffsetMs": 5000}]}),
            serde_json::json!({"timecodeAnnotations": [{"type": 7, "startOffsetMs": 1000, "endOffsetMs": 5000}]}),
            serde_json::json!({"timecodeAnnotations": [3, null]}),
        ];
        for m in &none {
            assert_eq!(intro_range(m), None, "{m}");
        }
    }

    #[test]
    fn expiry_line_has_seconds_left_only() {
        let now = 1_900_000_000.0;
        assert_eq!(expiry_line(Some(now + 36_000.4), Some(now + 28_800.0), now), "[netflix] expiry manifest_s=36000 license_s=28800");
        assert_eq!(expiry_line(None, None, now), "[netflix] expiry manifest_s=none license_s=none");
        assert_eq!(expiry_line(Some(now - 5.0), None, now), "[netflix] expiry manifest_s=-5 license_s=none");
        assert_eq!(earlier(Some(5.0), Some(3.0)), Some(3.0));
        assert_eq!(earlier(None, Some(3.0)), Some(3.0));
        assert_eq!(earlier(Some(5.0), None), Some(5.0));
        assert_eq!(earlier(None, None), None);
    }

    #[test]
    fn held_license_is_released_once() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let n = std::sync::Arc::new(AtomicUsize::new(0));
        let counter = |ok: bool| {
            let n = n.clone();
            Box::new(move |_: &Release| {
                n.fetch_add(1, Ordering::SeqCst);
                if ok { Ok(()) } else { Err(anyhow!("HTTP 500")) }
            })
        };
        let mut h = Held { link: rel("/r"), send: counter(true) };
        assert!(h.release());
        assert!(h.release(), "released before: nothing to send");
        drop(h);
        assert_eq!(n.load(Ordering::SeqCst), 1);
        // A failed release request returns false (DEF-RELEASE-LOG).
        let mut h = Held { link: rel("/r"), send: counter(false) };
        assert!(!h.release());
        drop(h);
        assert_eq!(n.load(Ordering::SeqCst), 2);
        // Never released by hand: the drop releases it, once, also when the release fails.
        drop(Held { link: rel("/r"), send: counter(false) });
        assert_eq!(n.load(Ordering::SeqCst), 3);
        // No release link: nothing is sent.
        drop(Held { link: None, send: counter(true) });
        assert_eq!(n.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn event_streams_follow_engine_audio_order() {
        let mut m = nfsource::fake::manifest();
        m["video_tracks"][0]["new_track_id"] = json!("V1");
        for (i, s) in m["video_tracks"][0]["streams"].as_array_mut().unwrap().iter_mut().enumerate() {
            s["downloadable_id"] = json!(100 + i);
        }
        for (i, t) in m["audio_tracks"].as_array_mut().unwrap().iter_mut().enumerate() {
            t["new_track_id"] = json!(format!("A{i}"));
            for (j, s) in t["streams"].as_array_mut().unwrap().iter_mut().enumerate() {
                s["downloadable_id"] = json!(format!("d{i}{j}"));
            }
        }
        m["timedtexttracks"][0]["new_track_id"] = json!("T0");
        let t = nfsource::from_manifest(&m, Some(MAX_HEIGHT)).unwrap();
        let s = event_streams(&m, &t);
        assert_eq!(s.len(), t.audio.len());
        // 1080p stream (index 2). Audio: "fr" (track 2, the default: first usable, REQ-PLAY-065)
        // and "en [Original]" (track 3, heaac-2hq stream 1) are usable; the default comes first.
        assert_eq!(s[0].video_track_id.as_deref(), Some("V1"));
        assert_eq!(s[0].video_downloadable_id.as_deref(), Some("102"));
        assert_eq!((s[0].audio_track_id.as_deref(), s[0].audio_downloadable_id.as_deref()), (Some("A2"), Some("d20")));
        assert_eq!((s[1].audio_track_id.as_deref(), s[1].audio_downloadable_id.as_deref()), (Some("A3"), Some("d31")));
        assert!(s.iter().all(|x| x.text_track_id.as_deref() == Some("T0")));
        // Without ids in the manifest: every field is None, no panic.
        let m = nfsource::fake::manifest();
        let s = event_streams(&m, &nfsource::from_manifest(&m, Some(MAX_HEIGHT)).unwrap());
        assert!(s.iter().all(|x| *x == crate::events::Streams::default()));
    }

    /// DEF-NF-205000: an MSL "log in again" is an expired login, for the manifest and the
    /// license; other errors keep their messages.
    #[test]
    fn reauth_is_an_expired_login() {
        let reauth = || anyhow::Error::from(msl::MslError::Reauth { internal: Some(205000), msg: "m".into() }).context("manifest request");
        let other = || anyhow::Error::from(msl::MslError::Other("m".into()));
        let e = manifest_error(reauth());
        assert_eq!((e.expired, e.message), (true, LOGIN_EXPIRED));
        assert_eq!(LOGIN_EXPIRED, format!("登入已失效。請執行 {} 重新登入。", crate::browse_relogin::login_command(crate::service::ServiceId::Netflix)));
        let e = manifest_error(other());
        assert!(!e.expired && e.message.starts_with("無法取得影片資訊。"));
        assert_eq!(license_error(reauth()).to_string(), LOGIN_EXPIRED);
        assert_eq!(license_error(other()).to_string(), license_message("m"));
        // DEF-NF-MIDPLAY-RELOGIN: `browse` knows it by the text the engine shows.
        assert!(is_login_expired_message(&format!("{:#}", license_error(reauth().context("license request")))));
        assert!(!is_login_expired_message(&license_error(other()).to_string()) && !is_login_expired_message(E123_MESSAGE));
    }

    /// DEF-NF-205064: `errorcode` 7 with `internalcode` 205064 is not an expired login for the
    /// manifest, the license and the handshake; 205000 still is.
    #[test]
    fn internalcode_205064_is_not_an_expired_login() {
        let error = |internal: u64, what: &'static str| msl::test_error(serde_json::json!({"errorcode": 7, "internalcode": internal, "errormsg": "m"})).context(what);
        let e = manifest_error(error(205064, "manifest request"));
        assert!(!e.expired && e.message.starts_with("無法取得影片資訊。"), "{}", e.message);
        assert!(!is_login_expired_message(&license_error(error(205064, "license request")).to_string()));
        assert!(!is_login_refused(&error(205064, "MSL handshake")));
        assert!(manifest_error(error(205000, "manifest request")).expired);
        assert!(is_login_expired_message(&license_error(error(205000, "license request")).to_string()));
        assert!(is_login_refused(&error(205000, "MSL handshake")));
    }

    /// DEF-NF-MIDPLAY-RELOGIN (lead): only a refused login, by the errors `Site::fetch_from` gives
    /// for a local server, and the handshake text.
    #[test]
    fn login_refused_is_not_a_network_error() {
        use std::io::{Read, Write};
        for (status, want) in [(Some(401), true), (Some(403), true), (Some(404), false), (Some(500), false), (Some(503), false), (None, false)] {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/browse", l.local_addr().unwrap());
            let server = std::thread::spawn(move || {
                let (mut s, _) = l.accept().unwrap();
                let _ = s.read(&mut [0; 4096]);
                // None: the connection closes without an answer.
                if let Some(n) = status {
                    let _ = write!(s, "HTTP/1.1 {n} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                }
            });
            let e = Site::fetch_from(&ureq::agent(), &url, &Cookies::new("a".into(), "b".into(), None)).err().unwrap();
            server.join().unwrap();
            assert_eq!(is_login_refused(&e.into()), want, "{status:?}");
        }
        assert!(is_login_refused(&msl::SiteError::NotLoggedIn("x".into()).into()));
        assert!(is_login_refused(&anyhow::Error::from(msl::MslError::Reauth { internal: None, msg: "m".into() }).context("MSL handshake")));
        for (m, want) in [("handshake request: HTTP 401: x", true), ("handshake request: HTTP 403: ", true), ("handshake request: HTTP 500: HTTP 401: x", false), ("handshake request timed out: io", false)] {
            assert_eq!(is_login_refused(&anyhow!(m)), want, "{m}");
        }
    }

    #[test]
    fn license_messages() {
        let e123 = r#"license request: Netflix error: {"code":"CONCURRENT_STREAM_QUOTA_EXCEEDED_FAULT","displayCode":"E123"}"#;
        assert!(license_message(e123).contains("E123"));
        assert!(is_e123_message(license_message(e123)));
        // DEF-E123-MSG: the action points to the retry button, no service name, and
        // docs/usage.md quotes the message verbatim.
        assert!(E123_MESSAGE.contains("再按「重試」") && !E123_MESSAGE.contains("Netflix"));
        assert!(include_str!("../docs/usage.md").contains(E123_MESSAGE));
        assert!(!is_e123_message(license_message("license request timed out: io")));
        assert!(!is_e123_message(license_message("x")));
        assert!(license_message("license request timed out: io").contains("逾時"));
        assert!(license_message("manifest request: HTTP 401").contains("無法取得播放授權"));
        for m in [license_message(e123), license_message("timed out"), license_message("x")] {
            assert!(!m.contains("Netflix error") && !m.contains("http"), "{m}");
        }
    }

    /// `pick_streams` as of main 958706d (before G7-NET), with the two stderr lines
    /// returned instead of printed and the env vars passed in.
    fn old_pick_streams(m: &Value, max_h: u64, want: &str) -> Result<(String, [String; 2])> {
        let vt = m["video_tracks"].get(0).ok_or_else(|| anyhow!("no video_tracks"))?;
        let drm = vt["hasDrmStreams"].as_bool().unwrap_or(true);
        let video = vt["streams"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|s| s["isDrm"].as_bool().unwrap_or(drm) == drm)
            .filter(|s| s["content_profile"].as_str().is_some_and(|p| p.contains("h264")))
            .filter(|s| s["res_h"].as_u64().unwrap_or(0) <= max_h)
            .max_by_key(|s| (s["res_h"].as_u64().unwrap_or(0), s["bitrate"].as_u64().unwrap_or(0)))
            .ok_or_else(|| anyhow!("no H.264 video stream"))?;
        let audio_tracks = m["audio_tracks"].as_array().ok_or_else(|| anyhow!("no audio_tracks"))?;
        let at = audio_tracks
            .iter()
            .find(|t| t["isNative"].as_bool() == Some(true) && t["trackType"].as_str() != Some("ASSISTIVE"))
            .or_else(|| audio_tracks.first())
            .ok_or_else(|| anyhow!("no audio track"))?;
        let audio = at["streams"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|s| s["content_profile"].as_str().is_some_and(|p| p.starts_with("heaac")))
            .max_by_key(|s| s["bitrate"].as_u64().unwrap_or(0))
            .ok_or_else(|| anyhow!("no heaac audio stream"))?;
        let url = |s: &Value| s["urls"][0]["url"].as_str().map(str::to_string).ok_or_else(|| anyhow!("stream without url"));
        let l1 = format!(
            "video {} {}x{} {} kbps | audio {} {} {} kbps",
            video["content_profile"].as_str().unwrap_or("?"),
            video["res_w"], video["res_h"], video["bitrate"],
            at["language"].as_str().unwrap_or("?"),
            audio["content_profile"].as_str().unwrap_or("?"),
            audio["bitrate"]
        );
        let subs = m["timedtexttracks"].as_array().into_iter().flatten()
            .filter(|t| t["isNoneTrack"].as_bool() != Some(true) && t["isForcedNarrative"].as_bool() != Some(true))
            .find(|t| t["language"].as_str() == Some(want))
            .and_then(|t| t["ttDownloadables"]["webvtt-lssdh-ios8"]["urls"][0]["url"].as_str())
            .map(str::to_string);
        let l2 = format!("subtitles {want}: {}", if subs.is_some() { "found" } else { "not available" });
        Ok((url(video)?, [l1, l2]))
    }

    fn rel(href: &str) -> Option<Release> {
        Some(Release { href: href.into(), sid: "s1".into() })
    }

    /// One scripted license try: (request result, `update` result).
    type Try = (Result<Option<Release>>, Result<usize>);

    /// `LicenseSteps` that plays back scripted tries.
    struct Fake {
        tries: std::collections::VecDeque<Try>,
        update: Option<Result<usize>>,
        retries: u32,
    }

    impl LicenseSteps for Fake {
        fn request(&mut self, retry: bool) -> Result<(Vec<u8>, Option<Release>)> {
            self.retries += u32::from(retry);
            let (req, upd) = self.tries.pop_front().expect("unexpected license request");
            self.update = Some(upd);
            req.map(|link| (vec![], link))
        }
        fn update(&mut self, _: &[u8]) -> Result<usize> {
            self.update.take().expect("update without request")
        }
    }

    /// Runs `license_flow`; returns (result href, released hrefs, retry calls).
    fn run_flow(tries: Vec<Try>, release_ok: bool) -> (Result<Option<String>>, Vec<String>, u32) {
        let released = std::cell::RefCell::new(Vec::new());
        let mut s = Fake { tries: tries.into(), update: None, retries: 0 };
        let r = license_flow(&mut s, |r| {
            released.borrow_mut().push(r.href.clone());
            if release_ok { Ok(()) } else { Err(anyhow!("HTTP 500")) }
        });
        assert!(s.tries.is_empty(), "scripted tries left over");
        (r.map(|r| r.map(|r| r.href)), released.into_inner(), s.retries)
    }

    /// G7-NET2 helper: first try as given, the retry gets "/release2" with 1 usable key.
    fn flow(first: Result<(Option<Release>, usize)>, release_ok: bool) -> (Vec<String>, u32, Option<String>) {
        let first: Try = match first {
            Ok((r, n)) => (Ok(r), Ok(n)),
            Err(e) => (Err(e), Ok(0)),
        };
        let mut tries = vec![first];
        if !matches!(tries[0], (Ok(_), Ok(n)) if n > 0) {
            tries.push((Ok(rel("/release2")), Ok(1)));
        }
        let (r, released, retries) = run_flow(tries, release_ok);
        (released, retries, r.unwrap())
    }

    #[test]
    fn first_license_without_key_is_released_before_retry() {
        // Usable key: no release, no retry.
        assert_eq!(flow(Ok((rel("/release1"), 2)), true), (vec![], 0, Some("/release1".into())));
        // No usable key: release the first, then retry.
        assert_eq!(flow(Ok((rel("/release1"), 0)), true), (vec!["/release1".into()], 1, Some("/release2".into())));
        // Release fails: still retry.
        assert_eq!(flow(Ok((rel("/release1"), 0)), false), (vec!["/release1".into()], 1, Some("/release2".into())));
        // No release link: nothing to release, retry.
        assert_eq!(flow(Ok((None, 0)), true), (vec![], 1, Some("/release2".into())));
        // First request failed (no license): no release, retry.
        assert_eq!(flow(Err(anyhow!("license request: HTTP 400")), true), (vec![], 1, Some("/release2".into())));
    }

    #[test]
    fn retry_error_is_returned() {
        // Second license issued but no usable key: error, and that license is released once.
        let (r, released, retries) = run_flow(vec![(Ok(rel("/release1")), Ok(0)), (Ok(rel("/release2")), Ok(0))], true);
        assert!(r.is_err());
        assert_eq!((released, retries), (vec!["/release1".into(), "/release2".into()], 1));
    }

    #[test]
    fn first_update_failed_is_released_once() {
        let (r, released, retries) =
            run_flow(vec![(Ok(rel("/release1")), Err(anyhow!("update failed"))), (Ok(rel("/release2")), Ok(1))], true);
        assert_eq!((r.unwrap(), released, retries), (Some("/release2".into()), vec!["/release1".into()], 1));
        // Release fails: logged, still retried, not sent again.
        let (r, released, _) =
            run_flow(vec![(Ok(rel("/release1")), Err(anyhow!("update failed"))), (Ok(rel("/release2")), Ok(1))], false);
        assert_eq!((r.unwrap(), released), (Some("/release2".into()), vec!["/release1".into()]));
    }

    #[test]
    fn second_update_failed_is_released_once() {
        let (r, released, _) = run_flow(vec![(Err(anyhow!("HTTP 400")), Ok(0)), (Ok(rel("/release2")), Err(anyhow!("update failed")))], true);
        assert!(r.is_err());
        assert_eq!(released, vec!["/release2".to_string()]);
    }

    #[test]
    fn second_license_without_key_is_released_once() {
        let (r, released, _) = run_flow(vec![(Err(anyhow!("HTTP 400")), Ok(0)), (Ok(rel("/release2")), Ok(0))], true);
        assert_eq!(r.unwrap_err().to_string(), "license applied but no usable keys");
        assert_eq!(released, vec!["/release2".to_string()]);
    }

    #[test]
    fn failed_license_request_is_not_released() {
        let (r, released, retries) = run_flow(vec![(Err(anyhow!("HTTP 400")), Ok(0)), (Err(anyhow!("HTTP 400")), Ok(0))], true);
        assert!(r.is_err());
        assert_eq!((released, retries), (vec![], 1));
        // The retry's PSSH or challenge failed before any request: nothing to release either.
        let (r, released, _) = run_flow(vec![(Ok(None), Ok(0)), (Err(anyhow!("no drmHeader")), Ok(0))], true);
        assert!(r.is_err());
        assert!(released.is_empty());
    }

    #[test]
    fn pick_streams_regression() {
        let mut m = nfsource::fake::manifest();
        // fr (the first usable track) native too: the old rule (first isNative) and the new
        // one (first usable, REQ-PLAY-065) pick the same track.
        m["audio_tracks"][2]["isNative"] = json!(true);
        for (max_h, want) in [(None, "zh-Hant"), (Some(720), "zh-Hant"), (Some(540), "de"), (None, "fr")] {
            let old = old_pick_streams(&m, max_h.map_or(u64::MAX, u64::from), want).unwrap();
            let new = prepare(&m, max_h, want).unwrap();
            eprintln!("{max_h:?} {want}: {} / {}", new.1[0], new.1[1]);
            assert_eq!(new, old, "max_h {max_h:?} want {want}");
        }
    }
}

/// REQ-MSV-081, 083, 084: fake `Cdp`, fake clock, temporary cookie file.
#[cfg(test)]
mod login_tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;
    use std::rc::Rc;

    const FAKE_A: &str = "fake-netflix-id-AAA";
    const FAKE_B: &str = "fake-secure-id-BBB";

    /// Fake time; `FakeCdp::recv` moves it by the wait it was given when it has no message.
    #[derive(Clone, Default)]
    struct Time(Rc<Cell<Duration>>);

    impl Clock for Time {
        fn elapsed(&self) -> Duration {
            self.0.get()
        }
        fn pause(&mut self, d: Duration) {
            self.0.set(self.0.get() + d);
        }
    }

    /// Cookies appear at `at`: `getCookies` before it answers an empty list.
    struct FakeCdp {
        time: Time,
        at: Option<Duration>,
        /// From this time the cookies have new values (the user logged in).
        new_at: Option<Duration>,
        sent: Rc<RefCell<Vec<Value>>>,
        queue: VecDeque<Value>,
        closed: Rc<Cell<Option<Duration>>>,
    }

    impl Cdp for FakeCdp {
        fn send(&mut self, msg: &Value) -> Result<()> {
            self.sent.borrow_mut().push(msg.clone());
            let id = msg["id"].clone();
            let result = match msg["method"].as_str().unwrap() {
                "Target.createTarget" => json!({"targetId": "T1"}),
                "Target.attachToTarget" => json!({"sessionId": "S1"}),
                GET_COOKIES => {
                    assert_eq!(msg["sessionId"], "S1");
                    if self.at.is_some_and(|t| self.time.elapsed() >= t) {
                        json!({"cookies": [
                            {"name": "NetflixId", "value": if self.new_at.is_some_and(|t| self.time.elapsed() >= t) { "fake-new-id" } else { FAKE_A }, "domain": ".netflix.com"},
                            {"name": "SecureNetflixId", "value": FAKE_B, "domain": ".netflix.com"},
                            {"name": "other", "value": "x", "domain": ".example.com"}]})
                    } else {
                        json!({"cookies": [{"name": "other", "value": "x", "domain": ".netflix.com"}]})
                    }
                }
                m => panic!("unexpected {m}"),
            };
            self.queue.push_back(json!({"id": id, "result": result}));
            Ok(())
        }
        fn recv(&mut self, wait: Duration) -> Result<Option<Value>> {
            if let Some(m) = self.queue.pop_front() {
                return Ok(Some(m));
            }
            self.time.pause(wait);
            Ok(None)
        }
        fn finish(&mut self) {
            self.closed.set(Some(self.time.elapsed()));
        }
    }

    #[allow(clippy::type_complexity)]
    fn fake(at: Option<u64>) -> (FakeCdp, Time, Rc<Cell<Option<Duration>>>, Rc<RefCell<Vec<Value>>>) {
        let time = Time::default();
        let closed = Rc::new(Cell::new(None));
        let sent = Rc::new(RefCell::new(vec![]));
        (FakeCdp { time: time.clone(), at: at.map(Duration::from_secs), new_at: None, sent: sent.clone(), queue: VecDeque::new(), closed: closed.clone() }, time, closed, sent)
    }

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("omniplay-nflogin-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d.join("cookies.json")
    }

    /// The text the paste login writes for the same values.
    fn pasted() -> String {
        cookie_file_text(FAKE_A, FAKE_B, None)
    }

    #[test]
    fn login_at_6s_writes_same_file_and_closes() {
        let (mut cdp, mut time, closed, _) = fake(Some(6));
        let path = tmp("ok");
        let logs = RefCell::new(String::new());
        let r = browser_login(&mut cdp, &mut time, &|_| true, &|t| write_cookie_file(&path, t, Writer::Login), &|l| logs.borrow_mut().push_str(l)).unwrap();
        assert_eq!(r, BrowserLogin::Saved);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), pasted());
        let c = closed.get().expect("browser closed");
        assert!(c >= Duration::from_secs(6) && c <= Duration::from_secs(11), "{c:?}");
        // The log has steps only.
        assert!(!logs.borrow().contains(FAKE_A) && !logs.borrow().contains(FAKE_B));
        assert!(logs.borrow().contains("step=save ok=1"));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn no_login_in_5_minutes_times_out_and_names_paste_command() {
        let (cdp, time, closed, sent) = fake(None);
        let path = tmp("timeout");
        let mut cdp = cdp;
        let mut time = time;
        let r = browser_login(&mut cdp, &mut time, &|_| true, &|t| write_cookie_file(&path, t, Writer::Login), &|_| {}).unwrap();
        assert_eq!(r, BrowserLogin::Timeout);
        assert!(closed.get().is_some());
        assert!(!path.exists());
        // One check every 2 s.
        let n = sent.borrow().iter().filter(|m| m["method"] == GET_COOKIES).count();
        assert!((149..=152).contains(&n), "{n}");
        // `login_with` turns the timeout into the exit-1 error with the backup command.
        let (cdp, mut time, _, _) = fake(None);
        let e = login_with(|| Ok(Box::new(cdp) as Box<dyn Cdp>), || panic!("no paste"), &mut time, &|_| true, &|_| Ok(true), &|_| {}).unwrap_err();
        assert!(e.to_string().contains(PASTE_COMMAND));
    }

    #[test]
    fn no_browser_uses_the_paste_login() {
        let (mut time, pasted_called) = (Time::default(), Cell::new(false));
        let logs = RefCell::new(String::new());
        login_with(|| Err(anyhow!(login_browser::NO_BROWSER)), || { pasted_called.set(true); Ok(()) }, &mut time, &|_| true, &|_| panic!("no save"), &|l| logs.borrow_mut().push_str(l)).unwrap();
        assert!(pasted_called.get());
        assert!(logs.borrow().contains("fallback=no-browser"));
    }

    /// Cookies that were there before the login (a failed verify) are not a login: no file, the
    /// browser stays open; once the website accepts them the login is saved.
    #[test]
    fn old_cookies_do_not_finish_the_login() {
        let (mut cdp, mut time, closed, _) = fake(Some(0));
        cdp.new_at = Some(Duration::from_secs(20));
        let path = tmp("old");
        let seen = Cell::new(0);
        // The old cookies are refused; they stay the same for 20 s but are checked once. The new
        // value after the login is checked and accepted.
        let r = browser_login(&mut cdp, &mut time, &|c| { seen.set(seen.get() + 1); c.0 == "fake-new-id" }, &|t| write_cookie_file(&path, t, Writer::Login), &|_| {}).unwrap();
        assert_eq!(r, BrowserLogin::Saved);
        assert_eq!(seen.get(), 2, "old cookies once, new cookies once");
        assert!(closed.get().unwrap() >= Duration::from_secs(20));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
        // Never accepted: no file, and the end is the timeout (the browser closes then only).
        let (mut cdp, mut time, closed, _) = fake(Some(0));
        let path = tmp("old2");
        let checks = Cell::new(0);
        let r = browser_login(&mut cdp, &mut time, &|_| { checks.set(checks.get() + 1); false }, &|t| write_cookie_file(&path, t, Writer::Login), &|_| {}).unwrap();
        assert_eq!(r, BrowserLogin::Timeout);
        assert_eq!(checks.get(), 1, "the same cookies are sent to the website once in 5 minutes");
        assert!(!path.exists());
        assert!(closed.get().unwrap() >= LOGIN_TIMEOUT);
    }

    #[test]
    fn only_the_service_domain_counts() {
        let a = json!({"cookies": [{"name": "NetflixId", "value": "v", "domain": ".evil.com"}, {"name": "SecureNetflixId", "value": "w", "domain": ".netflix.com"}]});
        assert!(login_cookies(&a).is_none());
        // One of the two is not enough.
        let b = json!({"cookies": [{"name": "NetflixId", "value": "v", "domain": ".netflix.com"}]});
        assert!(login_cookies(&b).is_none());
    }

    #[test]
    fn profile_is_under_netflix_browser() {
        assert!(login_browser::profile_dir("netflix").ends_with("netflix/browser"));
    }

    /// REQ-MSV-084 (1), (2): a headless refresh writes the file and reports success.
    #[test]
    fn refresh_reads_cookies_and_writes_file() {
        let (mut cdp, mut time, closed, sent) = fake(Some(0));
        let path = tmp("refresh");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{}").unwrap();
        assert!(refresh_with(&mut cdp, &mut time, &|t| write_cookie_file(&path, t, Writer::Refresh), &|_| {}));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), pasted());
        assert!(closed.get().is_some());
        let create = sent.borrow().iter().find(|m| m["method"] == "Target.createTarget").cloned().unwrap();
        assert_eq!(create["params"]["url"], REFRESH_URL);
        // Unchanged cookies: the file is not written again.
        let before = std::fs::metadata(&path).unwrap().modified().unwrap();
        let (mut cdp, mut time, _, _) = fake(Some(0));
        assert!(refresh_with(&mut cdp, &mut time, &|t| write_cookie_file(&path, t, Writer::Refresh), &|_| {}));
        assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), before);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// A logout after the cookies are read and before the save: the file is not made again.
    /// A login by the user makes it.
    #[test]
    fn refresh_after_a_logout_does_not_make_the_file_again() {
        /// Removes the cookie file (the logout) when the browser gives the cookies.
        struct Logout(FakeCdp, PathBuf);
        impl Cdp for Logout {
            fn send(&mut self, msg: &Value) -> Result<()> {
                self.0.send(msg)?;
                if msg["method"] == GET_COOKIES {
                    std::fs::remove_file(&self.1)?;
                }
                Ok(())
            }
            fn recv(&mut self, wait: Duration) -> Result<Option<Value>> {
                self.0.recv(wait)
            }
            fn finish(&mut self) {
                self.0.finish();
            }
        }
        let (cdp, mut time, closed, _) = fake(Some(0));
        let path = tmp("refresh-logout");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{}").unwrap();
        let logs = RefCell::new(vec![]);
        let cdp = Logout(cdp, path.clone());
        assert!(!refresh_file(&path, || Ok(Box::new(cdp)), &mut time, &|l| logs.borrow_mut().push(l.to_string())));
        assert!(!path.exists());
        assert!(closed.get().is_some(), "browser closed");
        assert_eq!(*logs.borrow(), ["[netflix] refresh step=open ok=1", "[netflix] refresh skipped: logged out"]);
        // The user logs in: the file is made.
        assert!(write_cookie_file(&path, &pasted(), Writer::Login).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), pasted());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// Logged out before the background update starts: no browser.
    #[test]
    fn refresh_without_the_file_opens_no_browser() {
        let path = tmp("refresh-no-file");
        let logs = RefCell::new(vec![]);
        assert!(!refresh_file(&path, || panic!("no browser"), &mut Time::default(), &|l| logs.borrow_mut().push(l.to_string())));
        assert!(!path.exists());
        assert_eq!(*logs.borrow(), ["[netflix] refresh skipped: logged out"]);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// REQ-MSV-084 (3): no login cookie, or a broken browser: failure, file untouched.
    #[test]
    fn refresh_fails_without_cookies_or_within_30s() {
        let (mut cdp, mut time, closed, _) = fake(None);
        let path = tmp("refresh-fail");
        assert!(!refresh_with(&mut cdp, &mut time, &|t| write_cookie_file(&path, t, Writer::Refresh), &|_| {}));
        assert!(!path.exists() && closed.get().is_some());
        // The limit: a browser that never answers fails after 30 s of fake time.
        struct Silent(Time);
        impl Cdp for Silent {
            fn send(&mut self, _: &Value) -> Result<()> {
                Ok(())
            }
            fn recv(&mut self, w: Duration) -> Result<Option<Value>> {
                self.0.pause(w);
                Ok(None)
            }
        }
        let mut time = Time::default();
        let mut s = Silent(time.clone());
        assert!(!refresh_with(&mut s, &mut time, &|_| panic!("no save"), &|_| {}));
        assert!(time.elapsed() <= REFRESH_TIMEOUT + Duration::from_secs(1), "{:?}", time.elapsed());
    }

    /// REQ-MSV-084 (2), (3), (4): one update per expiry; success sends the request again.
    #[test]
    fn one_refresh_per_expiry_then_retry() {
        let tried = std::sync::atomic::AtomicBool::new(false);
        let runs = Cell::new(0);
        let go = |works: bool| {
            let first: Result<u8, &str> = Err("expired");
            retry_after_refresh(first, |e| *e == "expired", || once(&tried, || { runs.set(runs.get() + 1); works }), || Ok(7))
        };
        assert_eq!(go(false), Err("expired"));
        assert_eq!(runs.get(), 1);
        // Failed once: no second browser until the user logs in again.
        assert_eq!(go(true), Err("expired"));
        assert_eq!(runs.get(), 1);
        // A new run (or a re-login) clears it.
        tried.store(false, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(go(true), Ok(7));
        assert_eq!(runs.get(), 2);
        // Another error or a good answer: no refresh.
        let r: Result<u8, &str> = retry_after_refresh(Ok(1), |_| true, || panic!("no refresh"), || Ok(2));
        assert_eq!(r, Ok(1));
        let r: Result<u8, &str> = retry_after_refresh(Err("net"), |e| *e == "expired", || panic!("no refresh"), || Ok(2));
        assert_eq!(r, Err("net"));
    }

    /// A login waits for the lock of a cookie rotation, then writes the whole file.
    #[test]
    fn write_cookie_file_waits_for_the_lock() {
        let dir = std::env::temp_dir().join(format!("omniplay-nf-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cookies.json");
        std::fs::write(&path, "{}").unwrap();
        let lock = msl::lock_login_file(&path).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let p = path.clone();
        let login = std::thread::spawn(move || {
            tx.send(()).unwrap();
            let r = write_cookie_file(&p, &cookie_file_text("fake-id", "fake-secure", None), Writer::Login).unwrap();
            tx.send(()).unwrap();
            r
        });
        rx.recv().unwrap();
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "waits while the lock is held");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
        drop(lock);
        assert!(login.join().unwrap());
        let v: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(v, json!({"NetflixId": "fake-id", "SecureNetflixId": "fake-secure"}));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn headless_args_for_the_refresh() {
        let a = login_browser::browser_args(std::path::Path::new("/p"), true);
        assert!(a.contains(&"--headless=new".to_string()));
        assert!(!login_browser::browser_args(std::path::Path::new("/p"), false).contains(&"--headless=new".to_string()));
    }
}
