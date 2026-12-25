//! Shared login browser module (TD-LOGIN-BROWSER, lead decision 208, REQ-MSV-080).
//!
//! A dedicated browser profile for the service logins. The user logs in at the service's own
//! page; the browser handles reCAPTCHA and the passkey. This module has the parts every service
//! login shares:
//! - `find_browser`: Linux `google-chrome-stable`, `google-chrome`, `chromium`; Windows Edge.
//! - `browser_args`, `launch`: `--user-data-dir=<config>/omniplay/<service>/browser` (mode 700),
//!   `--no-first-run`, `--disable-extensions`. Linux: `--remote-debugging-pipe`. Windows:
//!   `--remote-debugging-port=0` and the port from `DevToolsActivePort`, `127.0.0.1` only.
//!   No `--user-agent`: the User-Agent is the browser's own value.
//! - `wait_unlocked`: one browser per profile; waits up to `LOCK_WAIT` for the profile lock.
//! - `Guarded`: a `Cdp` wrapper with a method allow list. `Network.getCookies` is allowed only
//!   with `urls` that all belong to the service's domain.
//!
//! Only a browser this program started is used. Nothing here connects to a fixed debugging port.
//! Nothing here logs a cookie, a token or a URL query.

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long `wait_unlocked` waits for a browser that is already open on the profile.
pub const LOCK_WAIT: Duration = Duration::from_secs(30);
/// The one method this module adds to a service's allow list.
pub const GET_COOKIES: &str = "Network.getCookies";
/// Error text when no candidate browser exists.
pub const NO_BROWSER: &str = "找不到瀏覽器";

/// Messages of this size or more are not read from the browser.
#[cfg(unix)]
const MAX_MESSAGE: usize = 16 << 20;

/// A CDP connection: JSON messages out and in.
pub trait Cdp {
    fn send(&mut self, msg: &Value) -> Result<()>;
    /// The next message, or `None` after `wait` without one. `Err`: the connection is gone.
    fn recv(&mut self, wait: Duration) -> Result<Option<Value>>;
    /// End of use. A browser this program started is closed (`Browser.close`); a browser the user
    /// started (`--cdp`) stays.
    fn finish(&mut self) {}
}


/// Existing Chrome (`--cdp <host:port>`): the browser WebSocket of `/json/version`.
pub struct WsCdp {
    ws: tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
}

impl WsCdp {
    pub fn connect(addr: &str) -> Result<WsCdp> {
        if addr.is_empty() || addr.contains(['/', '?', '#', '@', ' ']) {
            bail!("--cdp needs host:port");
        }
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(5)).build();
        let body = agent.get(&format!("http://{addr}/json/version")).call().context("CDP /json/version")?.into_string().context("CDP /json/version body")?;
        let v: Value = serde_json::from_str(&body).context("CDP /json/version body")?;
        let ws = v.get("webSocketDebuggerUrl").and_then(Value::as_str).ok_or_else(|| anyhow!("CDP: no webSocketDebuggerUrl"))?;
        let (ws, _) = tungstenite::connect(ws).context("CDP WebSocket")?;
        Ok(WsCdp { ws })
    }

    fn timeout(&mut self, d: Option<Duration>) {
        if let tungstenite::stream::MaybeTlsStream::Plain(s) = self.ws.get_mut() {
            let _ = s.set_read_timeout(d);
        }
    }
}

impl Cdp for WsCdp {
    fn send(&mut self, msg: &Value) -> Result<()> {
        self.timeout(Some(Duration::from_secs(5)));
        self.ws.send(tungstenite::Message::text(msg.to_string()))?;
        Ok(())
    }
    fn recv(&mut self, wait: Duration) -> Result<Option<Value>> {
        // A read timeout of 0 means "no timeout" for a socket: use at least 1 ms.
        self.timeout(Some(wait.max(Duration::from_millis(1))));
        loop {
            match self.ws.read() {
                Ok(tungstenite::Message::Text(t)) => return Ok(serde_json::from_str(t.as_str()).ok()),
                Ok(tungstenite::Message::Close(_)) => bail!("CDP closed"),
                Ok(_) => {}
                Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => return Ok(None),
                Err(e) => return Err(e.into()),
            }
        }
    }
    fn finish(&mut self) {
        let _ = self.ws.close(None);
    }
}

/// The system Chrome or Chromium with `--remote-debugging-pipe` (fd 3 to the browser, fd 4 from
/// it, messages end with NUL). Unix only.
#[cfg(unix)]
pub struct PipeCdp {
    to: std::fs::File,
    from: std::fs::File,
    buf: Vec<u8>,
    child: Option<std::process::Child>,
}

#[cfg(unix)]
impl PipeCdp {
    /// Over 2 files (a test uses plain pipes; `launch` the browser's).
    pub fn from_files(to: std::fs::File, from: std::fs::File, child: Option<std::process::Child>) -> PipeCdp {
        PipeCdp { to, from, buf: Vec::new(), child }
    }

    /// Start `bin` with the login profile directory `profile`. fd 3 and fd 4 are the pipe ends.
    pub fn launch(bin: &Path, profile: &Path, headless: bool) -> Result<PipeCdp> {
        use std::os::fd::{FromRawFd, OwnedFd};
        use std::os::unix::process::CommandExt;
        let mut a = [0i32; 2];
        let mut b = [0i32; 2];
        // SAFETY: `pipe2` fills 2 descriptors; each is wrapped at once.
        let (cmd_r, cmd_w, res_r, res_w) = unsafe {
            if libc::pipe2(a.as_mut_ptr(), libc::O_CLOEXEC) != 0 || libc::pipe2(b.as_mut_ptr(), libc::O_CLOEXEC) != 0 {
                bail!("pipe failed");
            }
            (OwnedFd::from_raw_fd(a[0]), OwnedFd::from_raw_fd(a[1]), OwnedFd::from_raw_fd(b[0]), OwnedFd::from_raw_fd(b[1]))
        };
        create_profile(profile)?;
        // Keep the 4 ends above fd 4 so the dup2 calls cannot clobber one another.
        let high = |fd: OwnedFd| -> Result<OwnedFd> {
            let raw = std::os::fd::AsRawFd::as_raw_fd(&fd);
            if raw > 4 {
                return Ok(fd);
            }
            // SAFETY: `fcntl` on a valid descriptor.
            let n = unsafe { libc::fcntl(raw, libc::F_DUPFD_CLOEXEC, 10) };
            if n < 0 {
                bail!("fcntl failed");
            }
            // SAFETY: `n` is a new descriptor we own.
            Ok(unsafe { OwnedFd::from_raw_fd(n) })
        };
        let (cmd_r, res_w) = (high(cmd_r)?, high(res_w)?);
        let (r, w) = (std::os::fd::AsRawFd::as_raw_fd(&cmd_r), std::os::fd::AsRawFd::as_raw_fd(&res_w));
        let mut cmd = std::process::Command::new(bin);
        cmd.args(browser_args(profile, headless))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        // SAFETY: only `dup2` runs between fork and exec. Both sources are above fd 4, so the
        // 2 calls cannot clobber one another.
        unsafe {
            cmd.pre_exec(move || {
                if libc::dup2(r, 3) < 0 || libc::dup2(w, 4) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = cmd.spawn().context("start the browser")?;
        drop((cmd_r, res_w));
        Ok(PipeCdp::from_files(std::fs::File::from(cmd_w), std::fs::File::from(res_r), Some(child)))
    }

    fn take_message(&mut self) -> Option<Value> {
        let i = self.buf.iter().position(|&c| c == 0)?;
        let raw: Vec<u8> = self.buf.drain(..=i).collect();
        Some(serde_json::from_slice(&raw[..raw.len() - 1]).unwrap_or(Value::Null))
    }
}

#[cfg(unix)]
impl Cdp for PipeCdp {
    fn send(&mut self, msg: &Value) -> Result<()> {
        use std::io::Write;
        let mut b = msg.to_string().into_bytes();
        b.push(0);
        self.to.write_all(&b)?;
        Ok(())
    }
    fn recv(&mut self, wait: Duration) -> Result<Option<Value>> {
        use std::io::Read;
        use std::os::fd::AsRawFd;
        let end = Instant::now() + wait;
        loop {
            if let Some(m) = self.take_message() {
                if m.is_null() {
                    continue;
                }
                return Ok(Some(m));
            }
            if self.buf.len() > MAX_MESSAGE {
                bail!("CDP message too large");
            }
            let left = end.saturating_duration_since(Instant::now());
            let mut p = libc::pollfd { fd: self.from.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            // SAFETY: one valid `pollfd`.
            let n = unsafe { libc::poll(&mut p, 1, left.as_millis().min(i32::MAX as u128) as i32) };
            if n < 0 {
                if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                bail!("poll failed");
            }
            if n == 0 {
                return Ok(None);
            }
            let mut chunk = [0u8; 8192];
            let got = self.from.read(&mut chunk)?;
            if got == 0 {
                bail!("the browser closed the pipe");
            }
            self.buf.extend_from_slice(&chunk[..got]);
        }
    }
    fn finish(&mut self) {
        let _ = self.send(&json!({"id": 1_000_000, "method": "Browser.close"}));
        if let Some(mut c) = self.child.take() {
            let end = Instant::now() + Duration::from_secs(5);
            while Instant::now() < end {
                if matches!(c.try_wait(), Ok(Some(_))) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

#[cfg(unix)]
impl Drop for PipeCdp {
    fn drop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

// ---------------------------------------------------------------- the login


// ---------------------------------------------------------------- method allow list

/// `Ok` only for a method in `allowed`, or `Network.getCookies` whose `urls` all belong to
/// `domain` (the service's domain, e.g. `disneyplus.com`). The error text names no value.
pub fn check_method(allowed: &[&str], domain: Option<&str>, method: &str, params: &Value) -> Result<()> {
    if allowed.contains(&method) {
        return Ok(());
    }
    if method != GET_COOKIES {
        bail!("CDP method not allowed: {method}");
    }
    let domain = domain.filter(|d| !d.is_empty()).ok_or_else(|| anyhow!("{GET_COOKIES}: no service domain"))?;
    let urls = params.get("urls").and_then(Value::as_array).filter(|u| !u.is_empty()).ok_or_else(|| anyhow!("{GET_COOKIES}: needs urls"))?;
    for u in urls {
        let host = u.as_str().and_then(|s| url::Url::parse(s).ok()).filter(|u| u.scheme() == "https").and_then(|u| u.host_str().map(str::to_ascii_lowercase));
        let ok = host.is_some_and(|h| h == domain || h.strip_suffix(domain).is_some_and(|p| p.ends_with('.')));
        if !ok {
            bail!("{GET_COOKIES}: url is not of the service domain");
        }
    }
    Ok(())
}

impl Cdp for Box<dyn Cdp> {
    fn send(&mut self, msg: &Value) -> Result<()> {
        (**self).send(msg)
    }
    fn recv(&mut self, wait: Duration) -> Result<Option<Value>> {
        (**self).recv(wait)
    }
    fn finish(&mut self) {
        (**self).finish()
    }
}

/// A `Cdp` that sends only what `check_method` accepts. A refused message is not sent.
pub struct Guarded<C: Cdp> {
    inner: C,
    allowed: &'static [&'static str],
    domain: Option<String>,
}

impl<C: Cdp> Guarded<C> {
    pub fn new(inner: C, allowed: &'static [&'static str], domain: Option<&str>) -> Guarded<C> {
        Guarded { inner, allowed, domain: domain.map(str::to_string) }
    }
}

impl<C: Cdp> Cdp for Guarded<C> {
    fn send(&mut self, msg: &Value) -> Result<()> {
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        check_method(self.allowed, self.domain.as_deref(), method, msg.get("params").unwrap_or(&Value::Null))?;
        self.inner.send(msg)
    }
    fn recv(&mut self, wait: Duration) -> Result<Option<Value>> {
        self.inner.recv(wait)
    }
    fn finish(&mut self) {
        self.inner.finish()
    }
}

// ---------------------------------------------------------------- browser and profile

/// The browser candidates of this OS, in order.
#[cfg(not(windows))]
const CANDIDATES: &[&str] = &["google-chrome-stable", "google-chrome", "chromium"];

/// First candidate found in the directories of `path` (a `PATH` value).
#[cfg(not(windows))]
pub fn find_browser_in(path: &std::ffi::OsStr, names: &[&str]) -> Result<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    for n in names {
        let hit = std::env::split_paths(path).map(|d| d.join(n)).find(|p| p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0));
        if let Some(p) = hit {
            return Ok(p);
        }
    }
    bail!(NO_BROWSER)
}

/// The browser to start: `google-chrome-stable`, `google-chrome`, `chromium` in `PATH`.
#[cfg(not(windows))]
pub fn find_browser() -> Result<PathBuf> {
    find_browser_in(&std::env::var_os("PATH").unwrap_or_default(), CANDIDATES)
}

/// The browser to start: Edge in its standard install directories.
#[cfg(windows)]
pub fn find_browser() -> Result<PathBuf> {
    let rel = Path::new("Microsoft").join("Edge").join("Application").join("msedge.exe");
    ["ProgramFiles(x86)", "ProgramFiles"].iter().filter_map(|v| std::env::var_os(v)).map(|b| PathBuf::from(b).join(&rel)).find(|p| p.is_file()).ok_or_else(|| anyhow!(NO_BROWSER))
}

/// The login profile directory of a service: `<config>/omniplay/<service>/browser`.
pub fn profile_dir(service: &str) -> PathBuf {
    crate::platform::config_home().join("omniplay").join(service).join("browser")
}

/// Create the profile directory with mode 700 (Unix).
pub fn create_profile(profile: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(profile).context("login profile directory")?;
        std::fs::set_permissions(profile, std::fs::Permissions::from_mode(0o700)).context("login profile directory mode")?;
    }
    #[cfg(not(unix))]
    std::fs::create_dir_all(profile).context("login profile directory")?;
    Ok(())
}

/// Arguments for the browser. `headless`: the background update, no window.
pub fn browser_args(profile: &Path, headless: bool) -> Vec<String> {
    let mut a = vec![format!("--user-data-dir={}", profile.display()), "--no-first-run".to_string(), "--disable-extensions".to_string()];
    a.push(if cfg!(windows) { "--remote-debugging-port=0" } else { "--remote-debugging-pipe" }.to_string());
    a.push(if headless { "--headless=new" } else { "--new-window" }.to_string());
    a
}

/// True while a browser holds the profile.
/// Unix: `SingletonLock` is a symlink to `<host>-<pid>`. It is stale (a crashed browser left it)
/// when the host is this host and the pid is gone. Windows: a running browser keeps `lockfile`
/// open, so a `lockfile` that can be removed is stale.
pub fn is_locked(profile: &Path) -> bool {
    #[cfg(unix)]
    {
        let lock = profile.join("SingletonLock");
        match std::fs::read_link(&lock) {
            Ok(target) => !stale_singleton(&target.to_string_lossy()),
            // Not a symlink (or not readable): locked when the entry exists.
            Err(_) => lock.symlink_metadata().is_ok(),
        }
    }
    #[cfg(not(unix))]
    {
        let lock = profile.join("lockfile");
        lock.symlink_metadata().is_ok() && std::fs::remove_file(&lock).is_err()
    }
}

/// `target` is `<host>-<pid>` of this host and `pid` does not exist.
#[cfg(unix)]
fn stale_singleton(target: &str) -> bool {
    let Some((host, pid)) = target.rsplit_once('-') else { return false };
    let Ok(pid) = pid.parse::<i32>() else { return false };
    if pid <= 0 || host != this_host() {
        return false;
    }
    // SAFETY: signal 0 only checks that the process exists.
    let r = unsafe { libc::kill(pid, 0) };
    r != 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
}

#[cfg(unix)]
fn this_host() -> String {
    let mut b = [0u8; 256];
    // SAFETY: `gethostname` writes at most `b.len()` bytes.
    if unsafe { libc::gethostname(b.as_mut_ptr().cast(), b.len()) } != 0 {
        return String::new();
    }
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..n]).into_owned()
}

/// Wait until no browser holds the profile. Error after `max`; no second browser is started.
/// After 1 s of waiting, tell the user once (stderr, no value of the profile).
pub fn wait_unlocked(profile: &Path, max: Duration, poll: Duration) -> Result<()> {
    let start = Instant::now();
    let mut told = false;
    while is_locked(profile) {
        let waited = start.elapsed();
        if waited >= max {
            bail!("the login browser profile is in use by another browser");
        }
        if !told && waited >= Duration::from_secs(1) {
            told = true;
            eprintln!("這個服務的登入瀏覽器已經開著，等它關閉");
            eprintln!("[login] browser step=wait-lock");
        }
        std::thread::sleep(poll);
    }
    Ok(())
}

/// Start the browser on the service's profile and connect. Unix: pipe. Other: debugging port 0.
pub fn launch(bin: &Path, profile: &Path, headless: bool) -> Result<Box<dyn Cdp>> {
    create_profile(profile)?;
    wait_unlocked(profile, LOCK_WAIT, Duration::from_millis(250))?;
    #[cfg(unix)]
    {
        PipeCdp::launch(bin, profile, headless).map(|c| Box::new(c) as Box<dyn Cdp>)
    }
    #[cfg(not(unix))]
    {
        PortCdp::launch(bin, profile, headless).map(|c| Box::new(c) as Box<dyn Cdp>)
    }
}

/// A browser started with `--remote-debugging-port=0`: the port is in `DevToolsActivePort`.
/// Only `127.0.0.1`.
pub struct PortCdp {
    ws: WsCdp,
    child: Option<std::process::Child>,
}

impl PortCdp {
    pub fn launch(bin: &Path, profile: &Path, headless: bool) -> Result<PortCdp> {
        let port_file = profile.join("DevToolsActivePort");
        let _ = std::fs::remove_file(&port_file);
        let mut child = std::process::Command::new(bin)
            .args(browser_args(profile, headless))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .context("start the browser")?;
        let end = Instant::now() + Duration::from_secs(20);
        let port = loop {
            if let Some(p) = std::fs::read_to_string(&port_file).ok().and_then(|t| t.lines().next().and_then(|l| l.trim().parse::<u16>().ok())).filter(|p| *p != 0) {
                break p;
            }
            if Instant::now() >= end || matches!(child.try_wait(), Ok(Some(_))) {
                let _ = child.kill();
                let _ = child.wait();
                bail!("the browser gave no debugging port");
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        match WsCdp::connect(&format!("127.0.0.1:{port}")) {
            Ok(ws) => Ok(PortCdp { ws, child: Some(child) }),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                Err(e)
            }
        }
    }
}

impl Cdp for PortCdp {
    fn send(&mut self, msg: &Value) -> Result<()> {
        self.ws.send(msg)
    }
    fn recv(&mut self, wait: Duration) -> Result<Option<Value>> {
        self.ws.recv(wait)
    }
    fn finish(&mut self) {
        let _ = self.ws.send(&json!({"id": 1_000_000, "method": "Browser.close"}));
        self.ws.finish();
        if let Some(mut c) = self.child.take() {
            let end = Instant::now() + Duration::from_secs(5);
            while Instant::now() < end {
                if matches!(c.try_wait(), Ok(Some(_))) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Drop for PortCdp {
    fn drop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    const ALLOWED: &[&str] = &["Target.createTarget", "Browser.close"];

    struct Fake(Rc<RefCell<Vec<Value>>>);
    impl Cdp for Fake {
        fn send(&mut self, msg: &Value) -> Result<()> {
            self.0.borrow_mut().push(msg.clone());
            Ok(())
        }
        fn recv(&mut self, _: Duration) -> Result<Option<Value>> {
            Ok(None)
        }
    }

    fn guarded(domain: Option<&str>) -> (Guarded<Fake>, Rc<RefCell<Vec<Value>>>) {
        let sent = Rc::new(RefCell::new(vec![]));
        (Guarded::new(Fake(sent.clone()), ALLOWED, domain), sent)
    }

    fn call(g: &mut Guarded<Fake>, method: &str, params: Value) -> Result<()> {
        g.send(&json!({"id": 1, "method": method, "params": params}))
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("login-browser-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// 1: a method outside the allow list is an error and is not sent.
    #[test]
    fn other_methods_refused() {
        let (mut g, sent) = guarded(Some("example.test"));
        assert!(call(&mut g, "Target.createTarget", json!({})).is_ok());
        for m in ["Runtime.evaluate", "Storage.getCookies", "Network.getAllCookies", "DOM.getDocument", ""] {
            assert!(call(&mut g, m, json!({})).is_err(), "{m}");
        }
        assert_eq!(sent.borrow().len(), 1);
    }

    /// 2: `Network.getCookies` needs `urls` of the service's domain.
    #[test]
    fn get_cookies_needs_service_urls() {
        let (mut g, sent) = guarded(Some("example.test"));
        assert!(call(&mut g, GET_COOKIES, json!({})).is_err());
        assert!(call(&mut g, GET_COOKIES, json!({"urls": []})).is_err());
        assert!(call(&mut g, GET_COOKIES, json!({"urls": ["https://other.test/"]})).is_err());
        assert!(call(&mut g, GET_COOKIES, json!({"urls": ["https://example.test/", "https://other.test/"]})).is_err());
        assert!(call(&mut g, GET_COOKIES, json!({"urls": ["https://notexample.test/"]})).is_err());
        assert!(call(&mut g, GET_COOKIES, json!({"urls": ["https://evil-example.test/"]})).is_err());
        assert!(call(&mut g, GET_COOKIES, json!({"urls": ["https://example.test.evil.test/"]})).is_err());
        assert!(call(&mut g, GET_COOKIES, json!({"urls": ["https://evil.test/example.test"]})).is_err());
        assert!(call(&mut g, GET_COOKIES, json!({"urls": ["http://example.test/"]})).is_err());
        assert!(sent.borrow().is_empty());
        assert!(call(&mut g, GET_COOKIES, json!({"urls": ["https://example.test/", "https://www.example.test/a"]})).is_ok());
        assert_eq!(sent.borrow().len(), 1);
        let (mut g, _) = guarded(None);
        assert!(call(&mut g, GET_COOKIES, json!({"urls": ["https://example.test/"]})).is_err());
    }

    /// 3: the profile directory is mode 700 under a temporary HOME.
    #[cfg(unix)]
    #[test]
    fn profile_mode_700() {
        use std::os::unix::fs::PermissionsExt;
        let home = temp("mode");
        let p = home.join(".config").join("omniplay").join("svc").join("browser");
        create_profile(&p).unwrap();
        assert_eq!(p.metadata().unwrap().permissions().mode() & 0o777, 0o700);
        create_profile(&p).unwrap();
        let _ = std::fs::remove_dir_all(&home);
    }

    /// 4: arguments.
    #[test]
    fn args() {
        let p = Path::new("/p/browser");
        for headless in [false, true] {
            let a = browser_args(p, headless);
            assert!(a.contains(&"--user-data-dir=/p/browser".to_string()));
            assert!(a.contains(&"--no-first-run".to_string()));
            assert!(a.contains(&"--disable-extensions".to_string()));
            assert!(!a.iter().any(|x| x.contains("user-agent") || x.contains("9222") || x.contains("9223")));
            assert_eq!(a.contains(&"--headless=new".to_string()), headless);
            #[cfg(not(windows))]
            {
                assert!(a.contains(&"--remote-debugging-pipe".to_string()));
                assert!(!a.iter().any(|x| x.starts_with("--remote-debugging-port")));
            }
            #[cfg(windows)]
            assert!(a.contains(&"--remote-debugging-port=0".to_string()));
        }
    }

    /// Make the profile look locked by a browser.
    fn lock(d: &Path, unix_target: &str) {
        #[cfg(unix)]
        std::os::unix::fs::symlink(unix_target, d.join("SingletonLock")).unwrap();
        #[cfg(not(unix))]
        {
            let _ = unix_target;
            // A held `lockfile`: keep it open (no delete share) in the test thread is not portable;
            // an existing file that cannot be removed is the Windows case. Not tested here.
        }
    }

    fn unlock(d: &Path) {
        #[cfg(unix)]
        std::fs::remove_file(d.join("SingletonLock")).unwrap();
        #[cfg(not(unix))]
        let _ = d;
    }

    /// 5: a lock of a live browser makes `wait_unlocked` wait, then fail; removing it ends the wait.
    #[cfg(unix)]
    #[test]
    fn lock_wait() {
        let d = temp("lock");
        wait_unlocked(&d, Duration::from_millis(50), Duration::from_millis(5)).unwrap();
        // This process is alive: a valid lock.
        lock(&d, &format!("{}-{}", this_host(), std::process::id()));
        assert!(is_locked(&d));
        let t = Instant::now();
        assert!(wait_unlocked(&d, Duration::from_millis(100), Duration::from_millis(10)).is_err());
        assert!(t.elapsed() >= Duration::from_millis(100));
        let d2 = d.clone();
        let h = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            unlock(&d2);
        });
        wait_unlocked(&d, Duration::from_secs(5), Duration::from_millis(10)).unwrap();
        h.join().unwrap();
        assert_eq!(LOCK_WAIT, Duration::from_secs(30));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A lock left by a crashed browser (this host, pid gone) does not make anyone wait.
    #[cfg(unix)]
    #[test]
    fn stale_lock_does_not_wait() {
        let d = temp("stale");
        // pid 2^22 + 1 is above the Linux default pid_max range of a live process here.
        let mut dead = 4_194_305i32;
        // SAFETY: signal 0 only checks that the process exists.
        while unsafe { libc::kill(dead, 0) } == 0 {
            dead += 1;
        }
        lock(&d, &format!("{}-{dead}", this_host()));
        assert!(!is_locked(&d));
        let t = Instant::now();
        wait_unlocked(&d, Duration::from_secs(5), Duration::from_millis(10)).unwrap();
        assert!(t.elapsed() < Duration::from_secs(1));
        // Another host cannot be checked: still locked.
        unlock(&d);
        lock(&d, &format!("{}-other-1", this_host()));
        assert!(is_locked(&d));
        unlock(&d);
        lock(&d, "some-other-host-1");
        assert!(is_locked(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Windows: a `lockfile` that cannot be removed means a running browser; a free one is stale.
    #[cfg(windows)]
    #[test]
    fn lockfile_stale_when_removable() {
        let d = temp("winlock");
        std::fs::write(d.join("lockfile"), b"").unwrap();
        assert!(!is_locked(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 6: no candidate in `PATH`: "找不到瀏覽器". With one, the first in order is found.
    #[cfg(not(windows))]
    #[test]
    fn find_browser_order() {
        use std::os::unix::fs::PermissionsExt;
        let d = temp("find");
        let path = std::ffi::OsString::from(d.as_os_str());
        let e = find_browser_in(&path, CANDIDATES).unwrap_err();
        assert_eq!(e.to_string(), NO_BROWSER);
        for n in ["chromium", "google-chrome"] {
            let f = d.join(n);
            std::fs::write(&f, b"").unwrap();
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert_eq!(find_browser_in(&path, CANDIDATES).unwrap(), d.join("google-chrome"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn profile_dir_under_service() {
        let p = profile_dir("svc");
        assert!(p.ends_with(Path::new("omniplay").join("svc").join("browser")));
    }
}
