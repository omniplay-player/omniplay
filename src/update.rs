//! Windows self-update (X1-WIN-AUTOUPDATE, REQ-XPL-037, REQ-XPL-038, REQ-XPL-039).
//!
//! `browse` asks GitHub for the latest release at most once in 24 hours, in a background thread.
//! A newer release shows one line on the browse screen. Only a key press downloads it. The
//! download is checked against `SHA256SUMS` of the same release, and replaces the running file
//! when the browse screen is shown (`platform::windows::selfupdate`).
//!
//! Limit: `SHA256SUMS` and the exe come from the same release. The check finds a damaged
//! download. It does not find a release that was changed on purpose. Signature checks are not
//! part of this version.
//!
//! Linux does not check: `Updater::start` gives an updater that does nothing. The rest of this
//! file is portable, so its unit tests run on Linux. Requests go only to the GitHub API URL and
//! the release file URLs (`url_allowed`), with no token and no data of the user.

use crate::platform::windows::selfupdate;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// The only API URL (REQ-XPL-037).
pub const API_URL: &str = "https://api.github.com/repos/omniplay-player/omniplay/releases/latest";
/// The release files are under this URL.
pub const ASSET_PREFIX: &str = "https://github.com/omniplay-player/omniplay/releases/download/";
/// `settings.json` fields.
pub const CHECK: &str = "update_check";
pub const CHECKED_AT: &str = "update_checked_at";
/// At most one check in this time.
pub const INTERVAL_SECS: i64 = 24 * 60 * 60;
/// Largest download (exe).
const MAX_BYTES: u64 = 400 * 1024 * 1024;

pub fn user_agent() -> String {
    format!("omniplay/{}", env!("CARGO_PKG_VERSION"))
}

/// A release that is newer than the running program.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub exe_name: String,
    pub exe_url: String,
    pub sums_url: String,
}

/// How the program gets a URL. Tests give files instead of the network.
pub trait Net: Send + Sync {
    fn get(&self, url: &str) -> Result<Vec<u8>, String>;
}

/// Only the GitHub API and the release files.
pub fn url_allowed(url: &str) -> bool {
    url == API_URL || url.starts_with(ASSET_PREFIX)
}

/// The real network: ureq, no token, User-Agent `omniplay/<version>`.
pub struct HttpNet {
    agent: ureq::Agent,
    allow: fn(&str) -> bool,
}

impl HttpNet {
    pub fn new() -> HttpNet {
        HttpNet::with_rule(url_allowed)
    }

    fn with_rule(allow: fn(&str) -> bool) -> HttpNet {
        let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(10)).timeout_read(Duration::from_secs(30)).redirects(0).user_agent(&user_agent()).build();
        HttpNet { agent, allow }
    }
}

impl Default for HttpNet {
    fn default() -> Self {
        HttpNet::new()
    }
}

impl Net for HttpNet {
    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        if !(self.allow)(url) {
            return Err("url not allowed".to_string());
        }
        // Redirects by hand: only to https (GitHub sends release files to its CDN). No http, no
        // fall back from https to http. The agent follows none.
        let mut cur = url.to_string();
        let mut r = None;
        for _ in 0..5 {
            let resp = self.agent.get(&cur).call().map_err(|e| match e {
                ureq::Error::Status(c, _) => format!("http {c}"),
                ureq::Error::Transport(_) => "transport".to_string(),
            })?;
            if !(300..400).contains(&resp.status()) {
                r = Some(resp);
                break;
            }
            let next = resp.header("location").map(str::to_string).ok_or_else(|| "redirect".to_string())?;
            if !next.starts_with("https://") {
                return Err("redirect not https".to_string());
            }
            cur = next;
        }
        let r = r.ok_or_else(|| "too many redirects".to_string())?;
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut std::io::Read::take(r.into_reader(), MAX_BYTES + 1), &mut out).map_err(|_| "read".to_string())?;
        if out.len() as u64 > MAX_BYTES {
            return Err("too large".to_string());
        }
        Ok(out)
    }
}

/// `1.2.3` or `v1.2.3-rc.1`: numbers and whether it is a pre-release.
fn parse_version(s: &str) -> Option<([u64; 3], bool)> {
    let s = s.trim().trim_start_matches('v');
    let (core, pre) = match s.split_once('-') {
        Some((c, _)) => (c, true),
        None => (s, false),
    };
    let mut it = core.split('.');
    let mut n = [0u64; 3];
    for slot in &mut n {
        *slot = it.next()?.parse().ok()?;
    }
    it.next().is_none().then_some((n, pre))
}

/// `latest` is a final release (no `-rc`) and higher than `current` (REQ-XPL-037 (1)).
pub fn is_newer(current: &str, latest: &str) -> bool {
    match (parse_version(current), parse_version(latest)) {
        // `X.Y.0-dev` (main) is older than the final `X.Y.0`.
        (Some((c, c_pre)), Some((l, false))) => l > c || (l == c && c_pre),
        _ => false,
    }
}

/// The last check was more than 24 hours ago, or never (REQ-XPL-037 (2)).
pub fn check_due(last: Option<i64>, now: i64) -> bool {
    match last {
        Some(t) => now.saturating_sub(t) >= INTERVAL_SECS || t > now,
        None => true,
    }
}

pub fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// The release of the answer of the API, when it is final and has the two files.
fn parse_release(body: &[u8]) -> Option<(String, Option<Release>)> {
    let v: Value = serde_json::from_slice(body).ok()?;
    let tag = v.get("tag_name")?.as_str()?;
    let version = tag.trim_start_matches('v').to_string();
    let exe_name = format!("omniplay-windows-{version}.exe");
    let url_of = |name: &str| -> Option<String> {
        v.get("assets")?.as_array()?.iter().find(|a| a.get("name").and_then(Value::as_str) == Some(name)).and_then(|a| a.get("browser_download_url")?.as_str()).map(str::to_string)
    };
    let rel = (|| Some(Release { exe_url: url_of(&exe_name)?, sums_url: url_of("SHA256SUMS")?, exe_name, version: version.clone() }))();
    Some((version, rel))
}

/// One check (REQ-XPL-037). No request when the switch is off or the last check is younger
/// than 24 hours. The time of the check is saved, also after a failure. A failure prints one
/// line and gives None. Some: a newer release.
pub fn check(net: &dyn Net, settings_path: &Path, current: &str, now: i64) -> Option<Release> {
    let s = crate::settings::Settings::load(settings_path).unwrap_or_default();
    if !s.bool(CHECK).unwrap_or(true) {
        return None;
    }
    let last = s.int(CHECKED_AT).ok().flatten();
    if !check_due(last, now) {
        return None;
    }
    let found = net.get(API_URL).ok().and_then(|b| parse_release(&b));
    // The file may have changed while the request ran: read it again, set only our field. A file
    // that is not readable as settings is not overwritten.
    if let Ok(mut fresh) = crate::settings::Settings::load(settings_path) {
        fresh.set_int(CHECKED_AT, now);
        let _ = fresh.save(settings_path);
    }
    let Some((latest, rel)) = found else {
        eprintln!("[update] check failed");
        return None;
    };
    let newer = is_newer(current, &latest);
    eprintln!("[update] check current={current} latest={latest} newer={newer}");
    if newer {
        match rel {
            Some(r) => Some(r),
            None => {
                eprintln!("[update] check failed");
                None
            }
        }
    } else {
        None
    }
}

/// The hash of `name` in the text of `SHA256SUMS` (`<hex>  <name>` or `<hex> *<name>`).
fn sums_entry(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (h, n) = l.trim().split_once(char::is_whitespace)?;
        (n.trim().trim_start_matches('*') == name).then(|| h.to_ascii_lowercase())
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Download the two files into `dir` and check the exe against `SHA256SUMS` (REQ-XPL-038).
/// Ok: the path of the exe. Not equal, or no line for the exe: both files are deleted, Err.
/// Prints `[update] download ok=<true|false>`.
pub fn download(net: &dyn Net, rel: &Release, dir: &Path) -> Result<PathBuf, String> {
    let r = download_inner(net, rel, dir);
    eprintln!("[update] download ok={}", r.is_ok());
    r
}

fn download_inner(net: &dyn Net, rel: &Release, dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|_| "no folder".to_string())?;
    let (exe, sums) = (dir.join(&rel.exe_name), dir.join("SHA256SUMS"));
    let fail = |e: &str| {
        let _ = std::fs::remove_file(&exe);
        let _ = std::fs::remove_file(&sums);
        Err(e.to_string())
    };
    let sums_body = match net.get(&rel.sums_url) {
        Ok(b) => b,
        Err(e) => return fail(&e),
    };
    let exe_body = match net.get(&rel.exe_url) {
        Ok(b) => b,
        Err(e) => return fail(&e),
    };
    if std::fs::write(&sums, &sums_body).and_then(|_| std::fs::write(&exe, &exe_body)).is_err() {
        return fail("write");
    }
    let want = sums_entry(&String::from_utf8_lossy(&sums_body), &rel.exe_name);
    let got = hex(&Sha256::digest(&exe_body));
    match want {
        Some(w) if w == got => Ok(exe),
        Some(_) => fail("hash differs"),
        None => fail("no hash line"),
    }
}

enum Msg {
    Checked(Option<Release>),
    Downloaded(Result<PathBuf, String>),
}

/// What the browse screen shows.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Nothing to show (also: this platform does not check).
    Idle,
    Available(Release),
    Downloading(Release),
    /// Downloaded and checked: waits for the browse screen to replace the file.
    Ready(Release, PathBuf),
    Replaced(String),
    /// A text for the screen.
    Failed(String),
}

/// The state of the update for the browse screen. Threads send their results; `tick` takes them.
pub struct Updater {
    state: State,
    rx: Receiver<Msg>,
    tx: Sender<Msg>,
    net: Arc<dyn Net>,
    wake: Arc<dyn Fn() + Send + Sync>,
    settings_path: PathBuf,
    dir: PathBuf,
    current: String,
    active: bool,
}

impl Updater {
    /// Windows, not fake data mode: delete a `.old` file of an earlier update, then check in a
    /// thread. Elsewhere: an updater that does nothing (REQ-XPL-037 (6)).
    pub fn start(wake: Arc<dyn Fn() + Send + Sync>) -> Updater {
        let active = cfg!(windows) && !crate::userenv::fake_mode();
        let u = Updater::with(Arc::new(HttpNet::new()), wake, crate::settings::file(), crate::userenv::state_dirs().data.join("update"), active);
        if active {
            if let Ok(exe) = std::env::current_exe() {
                selfupdate::cleanup_old(&exe);
            }
            u.spawn_check();
        }
        u
    }

    /// An updater that does nothing (tests of other screens).
    pub fn inert() -> Updater {
        Updater::with(Arc::new(HttpNet::new()), Arc::new(|| {}), PathBuf::new(), PathBuf::new(), false)
    }

    fn with(net: Arc<dyn Net>, wake: Arc<dyn Fn() + Send + Sync>, settings_path: PathBuf, dir: PathBuf, active: bool) -> Updater {
        let (tx, rx) = channel();
        Updater { state: State::Idle, rx, tx, net, wake, settings_path, dir, current: env!("CARGO_PKG_VERSION").to_string(), active }
    }

    fn spawn_check(&self) {
        let (net, tx, wake, path, cur) = (self.net.clone(), self.tx.clone(), self.wake.clone(), self.settings_path.clone(), self.current.clone());
        std::thread::spawn(move || {
            let r = check(net.as_ref(), &path, &cur, now_secs());
            let _ = tx.send(Msg::Checked(r));
            wake();
        });
    }

    /// The user pressed the key: download the available release in a thread.
    pub fn request_download(&mut self) {
        let State::Available(rel) = &self.state else { return };
        let rel = rel.clone();
        self.state = State::Downloading(rel.clone());
        let (net, tx, wake, dir) = (self.net.clone(), self.tx.clone(), self.wake.clone(), self.dir.clone());
        std::thread::spawn(move || {
            let r = download(net.as_ref(), &rel, &dir);
            let _ = tx.send(Msg::Downloaded(r));
            wake();
        });
    }

    /// Switch of the settings (`update_check`): saved. On again: the next start checks (the
    /// time of the last check is not touched).
    pub fn set_enabled(&self, on: bool) -> bool {
        let mut s = crate::settings::Settings::load(&self.settings_path).unwrap_or_default();
        s.set_bool(CHECK, on);
        s.save(&self.settings_path).is_ok()
    }

    pub fn enabled(&self) -> bool {
        crate::settings::Settings::load(&self.settings_path).ok().and_then(|s| s.bool(CHECK)).unwrap_or(true)
    }

    /// Take the results of the threads. A downloaded file is put in place only when `playing`
    /// is false (REQ-XPL-039 (3)); `replace` does it. True when the state changed.
    pub fn tick(&mut self, playing: bool, replace: &dyn Fn(&Path) -> Result<(), String>) -> bool {
        let before = self.state.clone();
        while let Ok(m) = self.rx.try_recv() {
            match (m, &self.state) {
                (Msg::Checked(Some(r)), State::Idle) => self.state = State::Available(r),
                (Msg::Downloaded(Ok(p)), State::Downloading(r)) => self.state = State::Ready(r.clone(), p),
                (Msg::Downloaded(Err(_)), State::Downloading(_)) => self.state = State::Failed("更新失敗：下載的檔案沒有通過檢查，沒有更新。".to_string()),
                _ => {}
            }
        }
        if let State::Ready(r, p) = &self.state
            && !playing
        {
            let res = replace(p);
            eprintln!("[update] replace ok={}", res.is_ok());
            self.state = match res {
                Ok(()) => State::Replaced(r.version.clone()),
                Err(e) => State::Failed(e),
            };
        }
        self.state != before
    }

    /// The replace function of this program: the running exe.
    pub fn replace_self(new: &Path) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|_| selfupdate::MANUAL_HELP.to_string())?;
        selfupdate::replace(&exe, new)
    }

    pub fn active(&self) -> bool {
        self.active
    }

    /// The line of the browse screen (REQ-XPL-038): none while nothing is new.
    pub fn line(&self) -> Option<String> {
        match &self.state {
            State::Idle => None,
            State::Available(r) => Some(format!("有新版 {}　按 U 下載更新", r.version)),
            State::Downloading(r) => Some(format!("正在下載新版 {}…", r.version)),
            State::Ready(r, _) => Some(format!("新版 {} 已下載，回到選片畫面後更新", r.version)),
            State::Replaced(v) => Some(format!("已更新到 {v}，請重新啟動 omniplay")),
            State::Failed(t) => Some(t.clone()),
        }
    }

    #[cfg(test)]
    fn set_state(&mut self, s: State) {
        self.state = s;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[test]
    fn versions() {
        assert!(is_newer("0.19.0", "0.20.0"));
        assert!(is_newer("0.20.0", "0.20.1"));
        assert!(!is_newer("0.20.0", "0.21.0-rc.1"), "rc is not new");
        assert!(!is_newer("0.20.0", "v0.20.0"), "same version");
        assert!(!is_newer("0.21.0", "0.20.0"));
        assert!(is_newer("0.9.0", "v0.10.0"), "numbers, not text");
        assert!(is_newer("0.20.0-dev", "0.20.0"), "dev build is older than its final");
        assert!(!is_newer("0.20.0", "0.20.0"));
        assert!(!is_newer("0.20.0", "garbage"));
    }

    #[test]
    fn throttle() {
        let now = 1_000_000;
        assert!(check_due(None, now));
        assert!(!check_due(Some(now - 3600), now));
        assert!(!check_due(Some(now - INTERVAL_SECS + 1), now));
        assert!(check_due(Some(now - INTERVAL_SECS), now));
    }

    /// Files by URL; counts and records the requests.
    struct FakeNet {
        files: HashMap<String, Vec<u8>>,
        seen: Mutex<Vec<String>>,
    }

    impl FakeNet {
        fn new(files: &[(&str, &[u8])]) -> FakeNet {
            FakeNet { files: files.iter().map(|(u, b)| (u.to_string(), b.to_vec())).collect(), seen: Mutex::new(Vec::new()) }
        }
        fn requests(&self) -> usize {
            self.seen.lock().unwrap().len()
        }
    }

    impl Net for FakeNet {
        fn get(&self, url: &str) -> Result<Vec<u8>, String> {
            self.seen.lock().unwrap().push(url.to_string());
            self.files.get(url).cloned().ok_or_else(|| "404".to_string())
        }
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const VER: &str = "9.9.9";

    fn url(name: &str) -> String {
        format!("{ASSET_PREFIX}v{VER}/{name}")
    }

    fn release_json() -> Vec<u8> {
        let exe = format!("omniplay-windows-{VER}.exe");
        serde_json::json!({
            "tag_name": format!("v{VER}"),
            "assets": [
                {"name": exe, "browser_download_url": url(&exe)},
                {"name": "SHA256SUMS", "browser_download_url": url("SHA256SUMS")},
            ]
        })
        .to_string()
        .into_bytes()
    }

    /// A fake release: the JSON, the exe `body` and `SHA256SUMS` with `sum_of` as the content hashed.
    fn fake(body: &[u8], sum_of: &[u8]) -> FakeNet {
        let exe = format!("omniplay-windows-{VER}.exe");
        let sums = format!("{}  {exe}\n{}  other.zip\n", hex(&Sha256::digest(sum_of)), "0".repeat(64));
        let (eu, su) = (url(&exe), url("SHA256SUMS"));
        FakeNet::new(&[(API_URL, &release_json()), (eu.as_str(), body), (su.as_str(), sums.as_bytes())])
    }

    fn rel() -> Release {
        let exe = format!("omniplay-windows-{VER}.exe");
        Release { version: VER.to_string(), exe_url: url(&exe), exe_name: exe, sums_url: url("SHA256SUMS") }
    }

    #[test]
    fn check_sends_no_request_when_off_or_young() {
        let d = dir("check-off");
        let sp = d.join("settings.json");
        let net = fake(b"x", b"x");
        // Off.
        let mut s = crate::settings::Settings::default();
        s.set_bool(CHECK, false);
        s.save(&sp).unwrap();
        assert_eq!(check(&net, &sp, "0.1.0", 5_000_000), None);
        assert_eq!(net.requests(), 0);
        // On, checked one hour ago.
        let mut s = crate::settings::Settings::default();
        s.set_int(CHECKED_AT, 5_000_000 - 3600);
        s.save(&sp).unwrap();
        assert_eq!(check(&net, &sp, "0.1.0", 5_000_000), None);
        assert_eq!(net.requests(), 0);
        // On, checked 25 hours ago: one request, and the time is saved.
        let mut s = crate::settings::Settings::default();
        s.set_int(CHECKED_AT, 5_000_000 - 25 * 3600);
        s.save(&sp).unwrap();
        assert_eq!(check(&net, &sp, "0.1.0", 5_000_000), Some(rel()));
        assert_eq!(net.requests(), 1);
        assert_eq!(crate::settings::Settings::load(&sp).unwrap().int(CHECKED_AT), Ok(Some(5_000_000)));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn check_failure_gives_none_and_is_throttled() {
        let d = dir("check-fail");
        let sp = d.join("settings.json");
        let net = FakeNet::new(&[]);
        assert_eq!(check(&net, &sp, "0.1.0", 5_000_000), None);
        assert_eq!(net.requests(), 1);
        // The failed check counts: the next call within 24 hours sends nothing.
        assert_eq!(check(&net, &sp, "0.1.0", 5_000_100), None);
        assert_eq!(net.requests(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn no_new_version_gives_none() {
        let d = dir("check-same");
        let sp = d.join("settings.json");
        let net = fake(b"x", b"x");
        assert_eq!(check(&net, &sp, VER, 5_000_000), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn allowed_urls_only() {
        assert!(url_allowed(API_URL));
        assert!(url_allowed(&url("SHA256SUMS")));
        assert!(!url_allowed("https://example.com/omniplay.exe"));
        assert!(!url_allowed("https://api.github.com/user"));
        assert!(!url_allowed("http://github.com/omniplay-player/omniplay/releases/download/x"));
        assert_eq!(HttpNet::new().get("https://example.com/").err().as_deref(), Some("url not allowed"));
    }

    /// REQ-XPL-037 (5): the User-Agent is `omniplay/<version>`; no token, cookie or other header
    /// of the user. A local server stands in for GitHub (the rule is relaxed for the test only).
    #[test]
    fn request_headers() {
        use std::io::{BufRead, BufReader, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let h = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let mut r = BufReader::new(c.try_clone().unwrap());
            let mut head = String::new();
            loop {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                head.push_str(&line);
            }
            c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok").unwrap();
            head
        });
        let net = HttpNet::with_rule(|_| true);
        assert_eq!(net.get(&format!("http://127.0.0.1:{port}/x")).unwrap(), b"ok");
        let head = h.join().unwrap().to_ascii_lowercase();
        assert!(head.contains(&format!("user-agent: omniplay/{}", env!("CARGO_PKG_VERSION"))), "{head}");
        for bad in ["authorization", "cookie", "x-"] {
            assert!(!head.contains(bad), "{bad} in {head}");
        }
    }

    #[test]
    fn download_keeps_file_when_hash_matches() {
        let d = dir("dl-ok");
        let net = fake(b"new exe", b"new exe");
        let p = download(&net, &rel(), &d).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"new exe");
        assert!(d.join("SHA256SUMS").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn download_deletes_files_when_hash_differs() {
        let d = dir("dl-bad");
        let net = fake(b"new exe", b"other content");
        assert!(download(&net, &rel(), &d).is_err());
        assert!(!d.join(format!("omniplay-windows-{VER}.exe")).exists());
        assert!(!d.join("SHA256SUMS").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn download_fails_without_line_for_exe() {
        let d = dir("dl-noline");
        let exe = format!("omniplay-windows-{VER}.exe");
        let (eu, su) = (url(&exe), url("SHA256SUMS"));
        let sums = format!("{}  something-else.exe\n", "a".repeat(64));
        let net = FakeNet::new(&[(eu.as_str(), b"x"), (su.as_str(), sums.as_bytes())]);
        assert!(download(&net, &rel(), &d).is_err());
        assert!(!d.join(&exe).exists());
        assert!(!d.join("SHA256SUMS").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// REQ-XPL-038 (3) and REQ-XPL-039 (1): the whole flow on local files, no network: check,
    /// download, compare, rename; then the next start deletes `.old`. Then the same with a
    /// wrong hash: no exe in the download folder. The CI windows job runs this test by name.
    #[test]
    fn fake_release_flow() {
        let d = dir("flow");
        let (sp, dl, app) = (d.join("settings.json"), d.join("update"), d.join("app"));
        std::fs::create_dir_all(&app).unwrap();
        let exe = app.join("omniplay.exe");
        std::fs::write(&exe, b"old exe").unwrap();

        let net = fake(b"new exe", b"new exe");
        let rel = check(&net, &sp, "0.1.0", now_secs()).expect("newer release");
        assert_eq!(rel.version, VER);
        let got = download(&net, &rel, &dl).unwrap();
        selfupdate::replace(&exe, &got).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new exe");
        assert_eq!(std::fs::read(selfupdate::old_path(&exe)).unwrap(), b"old exe");
        // The next start.
        assert!(selfupdate::cleanup_old(&exe));
        assert!(!selfupdate::old_path(&exe).exists());

        // Wrong hash: nothing is left in the download folder, the exe is not touched.
        let dl2 = d.join("update2");
        let bad = fake(b"new exe", b"tampered");
        assert!(download(&bad, &rel, &dl2).is_err());
        let left: Vec<_> = std::fs::read_dir(&dl2).map(|r| r.flatten().map(|e| e.file_name()).collect()).unwrap_or_default();
        assert!(left.is_empty(), "left: {left:?}");
        assert_eq!(std::fs::read(&exe).unwrap(), b"new exe");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// REQ-XPL-039 (3): a finished download is not put in place while playing.
    #[test]
    fn replace_waits_for_the_browse_screen() {
        let d = dir("wait");
        let mut u = Updater::with(Arc::new(FakeNet::new(&[])), Arc::new(|| {}), d.join("s.json"), d.join("u"), true);
        u.set_state(State::Ready(rel(), d.join("new.exe")));
        let calls = Mutex::new(0);
        let rep = |_: &Path| {
            *calls.lock().unwrap() += 1;
            Ok(())
        };
        assert!(!u.tick(true, &rep), "playing: no change");
        assert_eq!(*calls.lock().unwrap(), 0);
        assert!(matches!(u.state, State::Ready(..)));
        assert!(u.tick(false, &rep), "browse screen: replaced");
        assert_eq!(*calls.lock().unwrap(), 1);
        assert_eq!(u.state, State::Replaced(VER.to_string()));
        assert!(u.line().unwrap().contains("重新啟動"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn replace_failure_shows_manual_help() {
        let d = dir("manual");
        let mut u = Updater::with(Arc::new(FakeNet::new(&[])), Arc::new(|| {}), d.join("s.json"), d.join("u"), true);
        u.set_state(State::Ready(rel(), d.join("new.exe")));
        u.tick(false, &|_| Err(selfupdate::MANUAL_HELP.to_string()));
        assert_eq!(u.line().as_deref(), Some(selfupdate::MANUAL_HELP));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn no_line_without_new_version() {
        let d = dir("noline");
        let u = Updater::with(Arc::new(FakeNet::new(&[])), Arc::new(|| {}), d.join("s.json"), d.join("u"), true);
        assert_eq!(u.line(), None);
        let _ = std::fs::remove_dir_all(&d);
    }
}
