//! YouTube PO token helper client: runs `omniplay-ytbg` (WebKitGTK) once per playback
//! and reads back the PO tokens, their lifetime, INNERTUBE_CONTEXT and the engine's
//! User-Agent (Y-BGPROTO, Y-PLAY, REQ-YT-020, 021, 026, 027, 047).
//!
//! Protocol (lead decision for Y-BGPROTO, extended by Y-PLAY):
//! - stdin: 1 JSON line `{"cookies":[...], "content_bindings":["<video id>", ...]}`.
//!   Cookies never go into argv or the environment. The helper only gets cookies and video ids.
//! - stdout: 1 JSON line with exactly `po_tokens` (one `{"content_binding","po_token"}` per id,
//!   in the order of the request), `ttl_s`, `innertube_context`, `user_agent`, `player_js_url`,
//!   or `{"error":"<kind>"}`.
//! - `--user-agent`: no stdin, no network. Prints the engine's default User-Agent as one line of
//!   plain text and exits (REQ-YT-047). See [`user_agent`].
//! - `--client-info`: no stdin, no cookie. Loads `www.youtube.com` once and prints one JSON
//!   line `{"user_agent":"...","client_version":"..."}` (`client_version` from the page's
//!   `ytcfg` `INNERTUBE_CONTEXT_CLIENT_VERSION`; absent when the page has none), or
//!   `{"error":"<kind>"}` (Y-CLIENT-INFO, REQ-YT-020). See [`client_info`].
//!
//! The player never links WebKit: the engine lives only in the helper process.
//! Logs carry cookie names and count, token length and `ttl_s`, never values.

#[cfg(unix)]
use std::io::{BufRead, BufReader, Read, Write};
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
#[cfg(unix)]
use std::process::{Child, Command, Stdio};
#[cfg(unix)]
use std::sync::mpsc;
use std::time::Duration;
#[cfg(unix)]
use std::time::Instant;

#[cfg(unix)]
use serde_json::{Map, json};
use serde_json::Value;

/// Name of the helper executable (installed next to `omniplay`).
pub const HELPER_NAME: &str = "omniplay-ytbg";
/// Whole-run limit for the helper (lead decision 6).
pub const TIMEOUT: Duration = Duration::from_secs(30);
/// Time between SIGTERM and SIGKILL when the helper overruns.
pub const KILL_GRACE: Duration = Duration::from_secs(5);
/// Largest stdout line accepted from the helper.
#[cfg(unix)]
const MAX_OUTPUT: u64 = 1 << 20;
/// Longest helper stderr line forwarded to the log; the rest of the line is dropped.
#[cfg(unix)]
const MAX_LOG_LINE: usize = 4096;

/// One browser cookie handed to the engine's ephemeral cookie store.
#[derive(Clone, PartialEq, Eq)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    pub secure: bool,
    pub http_only: bool,
    /// Unix time in seconds; `None` is a session cookie.
    pub expires: Option<i64>,
}

/// `Debug` shows the name only: the value never reaches a log.
impl std::fmt::Debug for Cookie {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Cookie {{ name: {:?}, value: <{} bytes> }}", self.name, self.value.len())
    }
}

impl Cookie {
    #[cfg(unix)]
    fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("name".into(), json!(self.name));
        m.insert("value".into(), json!(self.value));
        m.insert("domain".into(), json!(self.domain));
        m.insert("path".into(), json!(self.path));
        m.insert("secure".into(), json!(self.secure));
        m.insert("http_only".into(), json!(self.http_only));
        if let Some(e) = self.expires {
            m.insert("expires".into(), json!(e));
        }
        Value::Object(m)
    }
}

/// The PO token minted for one video id.
#[derive(Clone, PartialEq, Eq)]
pub struct BindingToken {
    pub content_binding: String,
    pub po_token: String,
}

/// `Debug` shows the length only: the token value never reaches a log.
impl std::fmt::Debug for BindingToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "BindingToken {{ content_binding: {:?}, po_token: <{} bytes> }}", self.content_binding, self.po_token.len())
    }
}

/// What the helper hands back (REQ-YT-027): exactly these 5 items.
#[derive(Clone, PartialEq)]
pub struct PoTokens {
    pub tokens: Vec<BindingToken>,
    pub ttl_s: u64,
    pub innertube_context: Value,
    /// The engine's real User-Agent: every YouTube request uses it (REQ-YT-020).
    pub user_agent: String,
    /// `PLAYER_JS_URL` of the page the engine loaded: a path like `/s/player/<8 hex>/…/base.js`.
    /// It is a path, not a secret. The player downloads `base.js` from it.
    pub player_js_url: String,
}

/// True for `/s/player/<8 hex>/<path of letters, digits, _ . - />` without `..`.
pub fn valid_player_js_path(p: &str) -> bool {
    static RE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^/s/player/[0-9a-f]{8}/[A-Za-z0-9_./-]+$").unwrap());
    p.len() <= 256 && RE.is_match(p) && !p.contains("..")
}

/// `Debug` shows lengths only: the tokens and the `visitorData` in the context never reach a log.
impl std::fmt::Debug for PoTokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let visitor = self.innertube_context.pointer("/client/visitorData").and_then(Value::as_str).map_or(0, str::len);
        write!(
            f,
            "PoTokens {{ tokens: {:?}, ttl_s: {}, innertube_context: <{} bytes, visitorData {visitor} bytes>, user_agent: <{} bytes>, player_js_url: {:?} }}",
            self.tokens,
            self.ttl_s,
            self.innertube_context.to_string().len(),
            self.user_agent.len(),
            self.player_js_url
        )
    }
}

impl PoTokens {
    /// The 8-hex player version in `player_js_url`.
    pub fn player_id(&self) -> &str {
        self.player_js_url.get(10..18).unwrap_or("")
    }

    /// The token minted for `id`.
    pub fn token_for(&self, id: &str) -> Option<&str> {
        self.tokens.iter().find(|t| t.content_binding == id).map(|t| t.po_token.as_str())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// The helper could not be started.
    Spawn(String),
    /// The helper reported `{"error":"<kind>"}`.
    Helper(String),
    /// The stdout line was missing, not JSON, or had other fields.
    BadOutput,
    /// The helper did not answer within the time limit; it was terminated.
    Timeout,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Spawn(e) => write!(f, "cannot start {HELPER_NAME}: {e}"),
            Error::Helper(k) => write!(f, "{HELPER_NAME} error: {k}"),
            Error::BadOutput => write!(f, "{HELPER_NAME} output is not valid"),
            Error::Timeout => write!(f, "{HELPER_NAME} did not finish in time"),
        }
    }
}

impl std::error::Error for Error {}

/// How to run the helper. `Config::default()` is the production setting.
pub struct Config {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub timeout: Duration,
    pub kill_grace: Duration,
    pub log: fn(&str),
}

fn log_stderr(line: &str) {
    eprintln!("[youtube_bg] {line}");
}

/// `omniplay-ytbg` in the directory of the running executable.
pub fn helper_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(HELPER_NAME)))
        .unwrap_or_else(|| PathBuf::from(HELPER_NAME))
}

impl Default for Config {
    fn default() -> Self {
        Config { program: helper_path(), args: Vec::new(), timeout: TIMEOUT, kill_grace: KILL_GRACE, log: log_stderr }
    }
}

/// Runs the helper once and returns the PO tokens for the video ids `ids`.
pub fn fetch(cookies: &[Cookie], ids: &[&str]) -> Result<PoTokens, Error> {
    fetch_with(&Config::default(), cookies, ids)
}

/// Runs the helper once: cookies and video ids go in through stdin.
pub fn fetch_with(cfg: &Config, cookies: &[Cookie], ids: &[&str]) -> Result<PoTokens, Error> {
    let log = cfg.log;
    let names: Vec<&str> = cookies.iter().map(|c| c.name.as_str()).collect();
    log(&format!("start {}: cookies n={} names={names:?} ids n={}", cfg.program.display(), cookies.len(), ids.len()));
    let line = run_helper(cfg, Some(input_line(cookies, ids)))?;
    let res = parse_output(&line, ids);
    match &res {
        Ok(t) => log(&format!(
            "po_tokens n={} lens={:?} ttl_s={} user_agent len={} player_js_url={}",
            t.tokens.len(),
            t.tokens.iter().map(|t| t.po_token.len()).collect::<Vec<_>>(),
            t.ttl_s,
            t.user_agent.len(),
            t.player_js_url
        )),
        Err(e) => log(&format!("{e}")),
    }
    res
}

/// The engine's default User-Agent, from `omniplay-ytbg --user-agent` (REQ-YT-047). The mode
/// makes no network request, reads no cookie and writes no file.
pub fn user_agent() -> Result<String, Error> {
    user_agent_with(&Config::default())
}

/// [`user_agent`] with an explicit helper. `cfg.args` gets `--user-agent` added.
pub fn user_agent_with(cfg: &Config) -> Result<String, Error> {
    let mut c = Config { program: cfg.program.clone(), args: cfg.args.clone(), ..*cfg };
    c.args.push("--user-agent".into());
    c.log_start();
    let line = run_helper(&c, None)?;
    let ua = line.trim();
    if ua.is_empty() || ua.chars().any(char::is_control) {
        return Err(Error::BadOutput);
    }
    (c.log)(&format!("user_agent len={}", ua.len()));
    Ok(ua.to_string())
}

/// What `--client-info` reads from the web page: the engine's User-Agent and the page's
/// `clientVersion`. `client_version` is `None` when the page did not carry one.
#[derive(Clone, PartialEq, Eq)]
pub struct ClientInfo {
    pub user_agent: String,
    pub client_version: Option<String>,
    /// The page's `visitorData` (ytcfg `VISITOR_DATA`). In memory only: never written to a file or a log.
    pub visitor_data: Option<String>,
}

/// `Debug` shows lengths only.
impl std::fmt::Debug for ClientInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ClientInfo {{ user_agent: <{} bytes>, client_version: {:?}, visitor_data: {:?} }}",
            self.user_agent.len(),
            self.client_version.as_ref().map(String::len),
            self.visitor_data.as_ref().map(String::len)
        )
    }
}

/// The page identity, from `omniplay-ytbg --client-info`. The helper loads the page once and
/// reads no stdin and no cookie.
pub fn client_info() -> Result<ClientInfo, Error> {
    client_info_with(&Config::default())
}

/// [`client_info`] with an explicit helper. `cfg.args` gets `--client-info` added.
pub fn client_info_with(cfg: &Config) -> Result<ClientInfo, Error> {
    let mut c = Config { program: cfg.program.clone(), args: cfg.args.clone(), ..*cfg };
    c.args.push("--client-info".into());
    c.log_start();
    let (line, success) = run_helper_status(&c, None)?;
    let info = parse_client_info(&line)?;
    if !success {
        return Err(Error::BadOutput);
    }
    (c.log)(&format!(
        "client_info user_agent len={} client_version len={:?} visitor_data len={:?} prefix={:?}",
        info.user_agent.len(),
        info.client_version.as_ref().map(String::len),
        info.visitor_data.as_ref().map(String::len),
        info.client_version.as_ref().map(|v| v.chars().take(3).collect::<String>())
    ));
    Ok(info)
}

/// Parses the `--client-info` line: only `user_agent`, `client_version` and `visitor_data`, or only `error`.
pub fn parse_client_info(line: &str) -> Result<ClientInfo, Error> {
    let v: Value = serde_json::from_str(line.trim()).map_err(|_| Error::BadOutput)?;
    let obj = v.as_object().ok_or(Error::BadOutput)?;
    if let Some(kind) = obj.get("error") {
        let kind = kind.as_str().ok_or(Error::BadOutput)?;
        if obj.len() != 1 {
            return Err(Error::BadOutput);
        }
        return Err(Error::Helper(kind.to_string()));
    }
    if obj.keys().any(|k| k != "user_agent" && k != "client_version" && k != "visitor_data") {
        return Err(Error::BadOutput);
    }
    let clean = |s: &str| !s.is_empty() && !s.chars().any(char::is_control);
    let user_agent = obj.get("user_agent").and_then(Value::as_str).filter(|s| clean(s)).ok_or(Error::BadOutput)?;
    let optional = |key: &str| match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s.is_empty() => Ok(None),
        Some(Value::String(s)) if clean(s) => Ok(Some(s.clone())),
        Some(_) => Err(Error::BadOutput),
    };
    let client_version = optional("client_version")?;
    let visitor_data = optional("visitor_data")?;
    Ok(ClientInfo { user_agent: user_agent.to_string(), client_version, visitor_data })
}

impl Config {
    fn log_start(&self) {
        (self.log)(&format!("start {} {}", self.program.display(), self.args.last().map(String::as_str).unwrap_or("")));
    }
}

/// stdin line of the helper.
#[cfg(unix)]
fn input_line(cookies: &[Cookie], ids: &[&str]) -> String {
    let input = json!({
        "cookies": cookies.iter().map(Cookie::to_json).collect::<Vec<_>>(),
        "content_bindings": ids,
    });
    let mut line = input.to_string();
    line.push('\n');
    line
}

#[cfg(not(unix))]
fn input_line(_cookies: &[Cookie], _ids: &[&str]) -> String {
    String::new()
}

/// Starts the helper, writes `stdin_line` (none: closes stdin at once), and returns the first
/// stdout line. The helper is stopped at the time limit.
fn run_helper(cfg: &Config, stdin_line: Option<String>) -> Result<String, Error> {
    run_helper_status(cfg, stdin_line).map(|(line, _)| line)
}

/// [`run_helper`] and whether the helper exited with code 0.
#[cfg(unix)]
fn run_helper_status(cfg: &Config, stdin_line: Option<String>) -> Result<(String, bool), Error> {
    let log = cfg.log;
    let start = Instant::now();
    let mut child = Command::new(&cfg.program)
        .args(&cfg.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // Own process group: a timeout also stops the engine's child processes.
        .process_group(0)
        .spawn()
        .map_err(|e| Error::Spawn(e.to_string()))?;

    if let Some(mut stdin) = child.stdin.take()
        && let Some(line) = stdin_line
    {
        // A helper that exits early closes the pipe; its stdout still decides the result.
        if let Err(e) = stdin.write_all(line.as_bytes()) {
            log(&format!("write stdin: {}", e.kind()));
        }
    }

    // Reader threads are not joined: engine subprocesses can keep the pipes open.
    let (tx, rx) = mpsc::channel();
    if let Some(out) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut line = String::new();
            let ok = BufReader::new(out.take(MAX_OUTPUT)).read_line(&mut line).is_ok();
            let _ = tx.send(if ok { line } else { String::new() });
        });
    }
    if let Some(err) = child.stderr.take() {
        std::thread::spawn(move || {
            forward_lines(BufReader::new(err), MAX_LOG_LINE, |line| log(&format!("helper: {line}")));
        });
    }

    let deadline = start + cfg.timeout;
    let line = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())).ok();
    let exited = wait_until(&mut child, deadline);
    if !exited {
        log(&format!("helper did not exit within {} s; SIGTERM", cfg.timeout.as_secs()));
        terminate(&mut child, cfg.kill_grace, log);
    } else {
        // The helper is gone; stop engine subprocesses left in its group.
        signal_group(&child, libc::SIGTERM);
    }
    log(&format!("helper ended after {} ms", start.elapsed().as_millis()));
    let success = exited && child.try_wait().ok().flatten().is_some_and(|s| s.success());
    line.map(|l| (l, success)).ok_or(Error::Timeout)
}

/// Windows: build only (PUB-REPO). The helper is not started.
#[cfg(not(unix))]
fn run_helper_status(_cfg: &Config, _stdin_line: Option<String>) -> Result<(String, bool), Error> {
    Err(Error::Spawn("此平台不支援".into()))
}

/// Calls `f` for each line of `r`, keeping at most `max` bytes per line in memory.
/// Longer lines are cut at `max` bytes; the rest up to the newline is skipped.
#[cfg(unix)]
fn forward_lines(mut r: impl BufRead, max: usize, mut f: impl FnMut(&str)) {
    let mut line: Vec<u8> = Vec::new();
    loop {
        let (used, end) = match r.fill_buf() {
            Ok([]) | Err(_) => break,
            Ok(buf) => {
                let nl = buf.iter().position(|&b| b == b'\n');
                let part = &buf[..nl.unwrap_or(buf.len())];
                let room = max.saturating_sub(line.len());
                line.extend_from_slice(&part[..part.len().min(room)]);
                (nl.map_or(buf.len(), |i| i + 1), nl.is_some())
            }
        };
        r.consume(used);
        if end {
            f(&String::from_utf8_lossy(&line));
            line.clear();
        }
    }
    if !line.is_empty() {
        f(&String::from_utf8_lossy(&line));
    }
}

/// Polls until the child exits or `deadline` passes. Returns true if it exited.
#[cfg(unix)]
fn wait_until(child: &mut Child, deadline: Instant) -> bool {
    loop {
        if let Ok(Some(_)) = child.try_wait() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(unix)]
fn signal_group(child: &Child, sig: libc::c_int) {
    // process_group(0) makes the helper's pid its group id.
    let pgid = child.id() as libc::pid_t;
    // SAFETY: kill(2) with a negative pid signals that process group only.
    unsafe {
        libc::kill(-pgid, sig);
    }
}

#[cfg(unix)]
fn terminate(child: &mut Child, grace: Duration, log: fn(&str)) {
    signal_group(child, libc::SIGTERM);
    if !wait_until(child, Instant::now() + grace) {
        log(&format!("helper still running {} s after SIGTERM; SIGKILL", grace.as_secs()));
        signal_group(child, libc::SIGKILL);
        let _ = child.wait();
    }
}

/// Parses the helper's stdout line. Only the 5 result fields, or only `error`, are accepted.
/// `ids` are the ids of the request: there must be one token for each, in the same order.
pub fn parse_output(line: &str, ids: &[&str]) -> Result<PoTokens, Error> {
    let v: Value = serde_json::from_str(line.trim()).map_err(|_| Error::BadOutput)?;
    let obj = v.as_object().ok_or(Error::BadOutput)?;
    if let Some(kind) = obj.get("error") {
        let kind = kind.as_str().ok_or(Error::BadOutput)?;
        if obj.len() != 1 {
            return Err(Error::BadOutput);
        }
        return Err(Error::Helper(kind.to_string()));
    }
    if obj.len() != 5 {
        return Err(Error::BadOutput);
    }
    let list = obj.get("po_tokens").and_then(Value::as_array).ok_or(Error::BadOutput)?;
    if list.len() != ids.len() {
        return Err(Error::BadOutput);
    }
    let mut tokens = Vec::with_capacity(list.len());
    for (item, id) in list.iter().zip(ids) {
        let o = item.as_object().filter(|o| o.len() == 2).ok_or(Error::BadOutput)?;
        let binding = o.get("content_binding").and_then(Value::as_str).filter(|b| b == id).ok_or(Error::BadOutput)?;
        let token = o.get("po_token").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or(Error::BadOutput)?;
        tokens.push(BindingToken { content_binding: binding.to_string(), po_token: token.to_string() });
    }
    let ttl_s = obj.get("ttl_s").and_then(Value::as_u64).ok_or(Error::BadOutput)?;
    let ctx = obj.get("innertube_context").filter(|c| c.is_object()).ok_or(Error::BadOutput)?;
    let ua = obj
        .get("user_agent")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
        .ok_or(Error::BadOutput)?;
    let js = obj.get("player_js_url").and_then(Value::as_str).filter(|p| valid_player_js_path(p)).ok_or(Error::BadOutput)?;
    Ok(PoTokens { tokens, ttl_s, innertube_context: ctx.clone(), user_agent: ua.to_string(), player_js_url: js.to_string() })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::Mutex;

    #[test]
    fn po_tokens_debug_shows_lengths_only() {
        let t = PoTokens {
            tokens: vec![BindingToken { content_binding: "dQw4w9WgXcQ".into(), po_token: "FAKEtokenVALUE-debug-1".into() }],
            ttl_s: 60,
            innertube_context: serde_json::json!({"client": {"clientName": "WEB", "visitorData": "FAKEvisitorVALUE-debug-2"}}),
            user_agent: "FAKE-UA-debug-3".into(),
            player_js_url: "/s/player/6a2b8527/player_ias.vflset/en_US/base.js".into(),
        };
        let text = format!("{t:?}");
        for secret in ["FAKEtokenVALUE-debug-1", "FAKEvisitorVALUE-debug-2", "FAKE-UA-debug-3"] {
            assert!(!text.contains(secret), "{secret} in {text}");
        }
        assert!(text.contains("<22 bytes>") && text.contains("visitorData 24 bytes"), "{text}");
    }

    const FAKE_COOKIE_VALUE: &str = "FAKEcookieVALUE-bgproto-7f3a";
    const FAKE_COOKIE_VALUE_2: &str = "FAKEsecondCOOKIE-bgproto-91c2";
    // Must match tests/fixtures/youtube/bgproto_ok.json.
    const FAKE_TOKEN: &str = "FAKEpoTOKEN-bgproto-MnAbCdEfGhIjKlMnOpQrStUvWxYz0123456789";

    const FAKE_UA: &str = "FakeEngine/1.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/60.5 Safari/605.1.15";

    static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

    fn capture(line: &str) {
        LOG.lock().unwrap().push(line.to_string());
    }

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/youtube")
    }

    fn cookies() -> Vec<Cookie> {
        vec![
            Cookie {
                name: "FAKE_SID".into(),
                value: FAKE_COOKIE_VALUE.into(),
                domain: ".youtube.com".into(),
                path: "/".into(),
                secure: true,
                http_only: true,
                expires: Some(2_000_000_000),
            },
            Cookie {
                name: "FAKE_PREF".into(),
                value: FAKE_COOKIE_VALUE_2.into(),
                domain: ".youtube.com".into(),
                path: "/".into(),
                secure: false,
                http_only: false,
                expires: None,
            },
        ]
    }

    /// Runs tests/fixtures/youtube/bgproto_fake_helper.sh in `mode`; it records argv, env and stdin in `rec`.
    fn cfg(mode: &str, rec: &Path, timeout: Duration, grace: Duration) -> Config {
        Config {
            program: PathBuf::from("/bin/sh"),
            args: vec![
                fixtures().join("bgproto_fake_helper.sh").to_string_lossy().into_owned(),
                mode.into(),
                rec.to_string_lossy().into_owned(),
                fixtures().to_string_lossy().into_owned(),
            ],
            timeout,
            kill_grace: grace,
            log: capture,
        }
    }

    fn rec_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("omniplay-bgproto-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn assert_no_secret_in_log() {
        let log = LOG.lock().unwrap();
        let hits = log
            .iter()
            .filter(|l| l.contains(FAKE_COOKIE_VALUE) || l.contains(FAKE_COOKIE_VALUE_2) || l.contains(FAKE_TOKEN))
            .count();
        assert_eq!(hits, 0, "secret values found in log");
    }

    fn group_gone(pid: i32) -> bool {
        // SAFETY: signal 0 only checks whether the process group exists.
        let r = unsafe { libc::kill(-pid, 0) };
        r == -1 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
    }

    #[test]
    fn youtube_bg_ok_reads_three_items() {
        let rec = rec_dir("ok");
        let t = fetch_with(&cfg("ok", &rec, TIMEOUT, KILL_GRACE), &cookies(), &["dQw4w9WgXcQ"]).unwrap();
        let fake: Value =
            serde_json::from_str(&std::fs::read_to_string(fixtures().join("bgproto_ok.json")).unwrap()).unwrap();
        assert_eq!(t.token_for("dQw4w9WgXcQ"), Some(FAKE_TOKEN));
        assert_eq!(t.token_for("other"), None);
        assert_eq!(t.user_agent, FAKE_UA);
        assert_eq!(t.ttl_s, 21600);
        assert_eq!(t.innertube_context, fake["innertube_context"]);
        assert_eq!(t.innertube_context["client"]["clientName"], "WEB");

        // Cookies and the binding reach the helper through stdin only.
        let stdin: Value = serde_json::from_str(&std::fs::read_to_string(rec.join("stdin")).unwrap()).unwrap();
        assert_eq!(stdin["content_bindings"], serde_json::json!(["dQw4w9WgXcQ"]));
        // The helper gets cookies and video ids only.
        assert_eq!(stdin.as_object().unwrap().len(), 2);
        assert_eq!(stdin["cookies"][0]["value"], FAKE_COOKIE_VALUE);
        assert_eq!(stdin["cookies"][1]["name"], "FAKE_PREF");
        assert!(stdin["cookies"][1].get("expires").is_none());
        let argv = std::fs::read_to_string(rec.join("argv")).unwrap();
        let env = std::fs::read(rec.join("env")).unwrap();
        let env = String::from_utf8_lossy(&env);
        for v in [FAKE_COOKIE_VALUE, FAKE_COOKIE_VALUE_2] {
            assert!(!argv.contains(v), "cookie value in argv");
            assert!(!env.contains(v), "cookie value in environment");
        }
        assert!(argv.contains("ok"), "argv record is empty");
        assert!(env.contains("PATH="), "env record is empty");
        let _ = std::fs::remove_dir_all(&rec);

        assert_no_secret_in_log();
        let log = LOG.lock().unwrap();
        assert!(log.iter().any(|l| l.contains("cookies n=2") && l.contains("FAKE_SID") && l.contains("FAKE_PREF")));
        assert!(log.iter().any(|l| l.contains(&format!("lens=[{}] ttl_s=21600", FAKE_TOKEN.len()))));
    }

    #[test]
    fn youtube_bg_helper_error() {
        let rec = rec_dir("error");
        let r = fetch_with(&cfg("error", &rec, TIMEOUT, KILL_GRACE), &cookies(), &["dQw4w9WgXcQ"]);
        assert_eq!(r, Err(Error::Helper("web_po_client_unavailable".into())));
        let _ = std::fs::remove_dir_all(&rec);
        assert_no_secret_in_log();
    }

    #[test]
    fn youtube_bg_bad_json() {
        let rec = rec_dir("badjson");
        let r = fetch_with(&cfg("badjson", &rec, TIMEOUT, KILL_GRACE), &cookies(), &["dQw4w9WgXcQ"]);
        assert_eq!(r, Err(Error::BadOutput));
        let _ = std::fs::remove_dir_all(&rec);
        assert_no_secret_in_log();
    }

    #[test]
    fn youtube_bg_no_output() {
        let rec = rec_dir("silent");
        let r = fetch_with(&cfg("silent", &rec, TIMEOUT, KILL_GRACE), &cookies(), &["dQw4w9WgXcQ"]);
        assert_eq!(r, Err(Error::BadOutput));
        let _ = std::fs::remove_dir_all(&rec);
    }

    /// Production limits: a helper that never answers is stopped within 35 s.
    #[test]
    fn youtube_bg_timeout_ends_within_35s() {
        let rec = rec_dir("hang");
        let start = Instant::now();
        let r = fetch_with(&cfg("hang", &rec, TIMEOUT, KILL_GRACE), &cookies(), &["dQw4w9WgXcQ"]);
        let took = start.elapsed();
        assert_eq!(r, Err(Error::Timeout));
        assert!(took < Duration::from_secs(35), "took {took:?}");
        let pid: i32 = std::fs::read_to_string(rec.join("pid")).unwrap().trim().parse().unwrap();
        assert!(group_gone(pid), "helper process group still exists");
        let _ = std::fs::remove_dir_all(&rec);
        assert_no_secret_in_log();
    }

    /// A helper that ignores SIGTERM gets SIGKILL after the grace time.
    #[test]
    fn youtube_bg_timeout_sigkill() {
        let rec = rec_dir("hang_ignore_term");
        let start = Instant::now();
        let r = fetch_with(
            &cfg("hang_ignore_term", &rec, Duration::from_secs(2), Duration::from_secs(1)),
            &cookies(),
            &["dQw4w9WgXcQ"],
        );
        let took = start.elapsed();
        assert_eq!(r, Err(Error::Timeout));
        assert!(took < Duration::from_secs(6), "took {took:?}");
        let pid: i32 = std::fs::read_to_string(rec.join("pid")).unwrap().trim().parse().unwrap();
        assert!(group_gone(pid), "helper process group still exists");
        let _ = std::fs::remove_dir_all(&rec);
        assert!(LOG.lock().unwrap().iter().any(|l| l.contains("SIGKILL")));
    }

    #[test]
    fn youtube_bg_spawn_failure() {
        let c = Config { program: PathBuf::from("/nonexistent/omniplay-ytbg"), log: capture, ..Config::default() };
        assert!(matches!(fetch_with(&c, &[], &["x"]), Err(Error::Spawn(_))));
    }

    #[test]
    fn youtube_bg_stderr_lines_capped() {
        let long = "x".repeat(10_000);
        let input = format!("short\n{long}\nafter\ntail");
        let mut got = Vec::new();
        forward_lines(std::io::BufReader::with_capacity(64, input.as_bytes()), MAX_LOG_LINE, |l| {
            got.push(l.to_string())
        });
        assert_eq!(got.len(), 4);
        assert_eq!(got[0], "short");
        assert_eq!(got[1].len(), MAX_LOG_LINE);
        assert_eq!(got[2], "after");
        assert_eq!(got[3], "tail");
    }

    #[test]
    fn youtube_bg_parse_output_rules() {
        let ctx = r#"{"client":{"clientName":"WEB"}}"#;
        let ok = |toks: &str, extra: &str| {
            format!(r#"{{"po_tokens":{toks},"ttl_s":10,"innertube_context":{ctx},"user_agent":"UA/1","player_js_url":"/s/player/6a2b8527/player_ias.vflset/en_US/base.js"{extra}}}"#)
        };
        let one = r#"[{"content_binding":"a","po_token":"t"}]"#;
        let r = parse_output(&ok(one, ""), &["a"]).unwrap();
        assert_eq!(r.token_for("a"), Some("t"));
        assert_eq!(r.user_agent, "UA/1");
        assert_eq!(r.player_id(), "6a2b8527");
        // The path must be a player path: no other host, query or `..`.
        for bad in ["https://evil/s/player/6a2b8527/base.js", "/s/player/6a2b8527/../x", "/x/base.js", "/s/player/6a2b8527/b.js?x=1", ""] {
            assert!(!valid_player_js_path(bad), "{bad}");
        }
        let with_bad = ok(one, "").replace("/s/player/6a2b8527/player_ias.vflset/en_US/base.js", "https://evil/base.js");
        assert_eq!(parse_output(&with_bad, &["a"]), Err(Error::BadOutput));
        let without = ok(one, "").replace(r#","player_js_url":"/s/player/6a2b8527/player_ias.vflset/en_US/base.js""#, "");
        assert_eq!(parse_output(&without, &["a"]), Err(Error::BadOutput));
        // Extra field: only the 5 items are allowed.
        assert_eq!(parse_output(&ok(one, r#","x":1"#), &["a"]), Err(Error::BadOutput));
        // One token for each id, in order, with the same id.
        assert_eq!(parse_output(&ok(one, ""), &["a", "b"]), Err(Error::BadOutput));
        assert_eq!(parse_output(&ok(one, ""), &["b"]), Err(Error::BadOutput));
        assert_eq!(parse_output(&ok("[]", ""), &["a"]), Err(Error::BadOutput));
        assert_eq!(parse_output(&ok(r#"[{"content_binding":"a","po_token":""}]"#, ""), &["a"]), Err(Error::BadOutput));
        assert_eq!(parse_output(&ok(r#"[{"content_binding":"a","po_token":"t","x":1}]"#, ""), &["a"]), Err(Error::BadOutput));
        // The old single-token format is not accepted.
        assert_eq!(
            parse_output(&format!(r#"{{"po_token":"t","ttl_s":10,"innertube_context":{ctx}}}"#), &["a"]),
            Err(Error::BadOutput)
        );
        assert_eq!(
            parse_output(&format!(r#"{{"po_tokens":{one},"ttl_s":-1,"innertube_context":{ctx},"user_agent":"u","player_js_url":"/s/player/6a2b8527/b/base.js"}}"#), &["a"]),
            Err(Error::BadOutput)
        );
        assert_eq!(
            parse_output(&format!(r#"{{"po_tokens":{one},"ttl_s":1,"innertube_context":{ctx},"user_agent":"","player_js_url":"/s/player/6a2b8527/b/base.js"}}"#), &["a"]),
            Err(Error::BadOutput)
        );
        assert_eq!(
            parse_output(&format!(r#"{{"po_tokens":{one},"ttl_s":1,"innertube_context":"x","user_agent":"u","player_js_url":"/s/player/6a2b8527/b/base.js"}}"#), &["a"]),
            Err(Error::BadOutput)
        );
        assert_eq!(parse_output(r#"{"error":"timeout","x":1}"#, &["a"]), Err(Error::BadOutput));
        assert_eq!(parse_output(r#"{"error":"load_failed"}"#, &["a"]), Err(Error::Helper("load_failed".into())));
        assert_eq!(parse_output("", &["a"]), Err(Error::BadOutput));
        assert_eq!(parse_output("[1]", &["a"]), Err(Error::BadOutput));
    }

    #[test]
    fn youtube_bg_user_agent_mode() {
        let rec = rec_dir("ua");
        let c = cfg("ok", &rec, TIMEOUT, KILL_GRACE);
        assert_eq!(user_agent_with(&c).unwrap(), FAKE_UA);
        // Only the mode flag was added; no stdin line was sent and no cookie exists in this call.
        let argv = std::fs::read_to_string(rec.join("argv")).unwrap();
        assert!(argv.lines().any(|l| l == "--user-agent"));
        assert!(!rec.join("stdin").exists());
        // An empty answer or a failing helper is an error.
        assert_eq!(user_agent_with(&cfg("silent", &rec, TIMEOUT, KILL_GRACE)), Err(Error::BadOutput));
        assert_eq!(user_agent_with(&cfg("error", &rec, TIMEOUT, KILL_GRACE)), Err(Error::BadOutput));
        let c = Config { program: PathBuf::from("/nonexistent/omniplay-ytbg"), log: capture, ..Config::default() };
        assert!(matches!(user_agent_with(&c), Err(Error::Spawn(_))));
        let _ = std::fs::remove_dir_all(&rec);
    }

    #[test]
    fn youtube_bg_client_info_mode() {
        let sh = |script: &str| Config {
            program: PathBuf::from("/bin/sh"),
            args: vec!["-c".into(), script.into(), "fake".into()],
            timeout: TIMEOUT,
            kill_grace: KILL_GRACE,
            log: capture,
        };
        let rec = rec_dir("ci");
        let script = format!(
            "[ \"$1\" = --client-info ] || exit 9; printf '%s\\n' \"$@\" > '{rec}/argv'; echo '{{\"user_agent\":\"{FAKE_UA}\",\"client_version\":\"2.20260101.00.00\",\"visitor_data\":\"FAKEvisitorCI-1\"}}'",
            rec = rec.display()
        );
        let info = client_info_with(&sh(&script)).unwrap();
        assert_eq!(info.user_agent, FAKE_UA);
        assert_eq!(info.client_version.as_deref(), Some("2.20260101.00.00"));
        assert_eq!(info.visitor_data.as_deref(), Some("FAKEvisitorCI-1"));
        assert!(!format!("{info:?}").contains("FAKEvisitorCI"), "Debug hides visitor_data");
        let argv = std::fs::read_to_string(rec.join("argv")).unwrap();
        assert_eq!(argv.trim(), "--client-info", "only the mode flag, no cookie or other argument");
        assert!(!format!("{info:?}").contains("2.2026"), "Debug shows lengths only");
        let _ = std::fs::remove_dir_all(&rec);
        // No clientVersion: the info still comes back, with None.
        let no_cv = format!("echo '{{\"user_agent\":\"{FAKE_UA}\"}}'");
        let info = client_info_with(&sh(&no_cv)).unwrap();
        assert_eq!((info.client_version, info.visitor_data), (None, None));
        // Parser rules.
        for bad in ["", "[1]", "{}", r#"{"user_agent":""}"#, r#"{"user_agent":"u","x":1}"#, r#"{"user_agent":"u","client_version":3}"#, r#"{"user_agent":"u","visitor_data":3}"#, r#"{"user_agent":"u\n","client_version":"1"}"#] {
            assert_eq!(parse_client_info(bad), Err(Error::BadOutput), "{bad}");
        }
        assert_eq!(parse_client_info(r#"{"error":"load_failed"}"#), Err(Error::Helper("load_failed".into())));
        assert_eq!(parse_client_info(r#"{"user_agent":"u","client_version":""}"#).unwrap().client_version, None);
        let c = Config { program: PathBuf::from("/nonexistent/omniplay-ytbg"), log: capture, ..Config::default() };
        assert!(matches!(client_info_with(&c), Err(Error::Spawn(_))));
    }

    #[test]
    fn youtube_bg_debug_hides_values() {
        let c = cookies();
        let d = format!("{:?}", c[0]);
        assert!(d.contains("FAKE_SID") && !d.contains(FAKE_COOKIE_VALUE));
        let t = BindingToken { content_binding: "id".into(), po_token: FAKE_TOKEN.into() };
        assert!(!format!("{t:?}").contains(FAKE_TOKEN));
    }
}
