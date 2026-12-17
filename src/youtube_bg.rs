//! YouTube PO token helper client: runs `omniplay-ytbg` (WebKitGTK) once per playback
//! and reads back the PO token, its lifetime and INNERTUBE_CONTEXT (Y-BGPROTO, REQ-YT-021, 026, 027).
//!
//! Protocol (lead decision for Y-BGPROTO):
//! - stdin: 1 JSON line `{"cookies":[...], "content_binding":"<video id>"}`.
//!   Cookies never go into argv or the environment.
//! - stdout: 1 JSON line with exactly `po_token`, `ttl_s`, `innertube_context`,
//!   or `{"error":"<kind>"}`.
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
#[derive(Clone, Debug, PartialEq, Eq)]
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

/// What the helper hands back (REQ-YT-027): exactly these 3 items.
#[derive(Clone, Debug, PartialEq)]
pub struct PoToken {
    pub po_token: String,
    pub ttl_s: u64,
    pub innertube_context: Value,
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

/// Runs the helper once and returns the PO token for `content_binding` (the video id).
pub fn fetch(cookies: &[Cookie], content_binding: &str) -> Result<PoToken, Error> {
    fetch_with(&Config::default(), cookies, content_binding)
}

#[cfg(unix)]
pub fn fetch_with(cfg: &Config, cookies: &[Cookie], content_binding: &str) -> Result<PoToken, Error> {
    let log = cfg.log;
    let names: Vec<&str> = cookies.iter().map(|c| c.name.as_str()).collect();
    log(&format!("start {}: cookies n={} names={names:?}", cfg.program.display(), cookies.len()));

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

    let input = json!({
        "cookies": cookies.iter().map(Cookie::to_json).collect::<Vec<_>>(),
        "content_binding": content_binding,
    });
    if let Some(mut stdin) = child.stdin.take() {
        let mut line = input.to_string();
        line.push('\n');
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

    let line = match line {
        Some(l) => l,
        None => return Err(Error::Timeout),
    };
    let res = parse_output(&line);
    match &res {
        Ok(t) => log(&format!("po_token len={} ttl_s={}", t.po_token.len(), t.ttl_s)),
        Err(e) => log(&format!("{e}")),
    }
    res
}

/// Windows: build only (PUB-REPO). The helper is not started.
#[cfg(not(unix))]
pub fn fetch_with(_cfg: &Config, _cookies: &[Cookie], _content_binding: &str) -> Result<PoToken, Error> {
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

/// Parses the helper's stdout line. Only the 3 result fields, or only `error`, are accepted.
pub fn parse_output(line: &str) -> Result<PoToken, Error> {
    let v: Value = serde_json::from_str(line.trim()).map_err(|_| Error::BadOutput)?;
    let obj = v.as_object().ok_or(Error::BadOutput)?;
    if let Some(kind) = obj.get("error") {
        let kind = kind.as_str().ok_or(Error::BadOutput)?;
        if obj.len() != 1 {
            return Err(Error::BadOutput);
        }
        return Err(Error::Helper(kind.to_string()));
    }
    if obj.len() != 3 {
        return Err(Error::BadOutput);
    }
    let po_token = obj.get("po_token").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or(Error::BadOutput)?;
    let ttl_s = obj.get("ttl_s").and_then(Value::as_u64).ok_or(Error::BadOutput)?;
    let ctx = obj.get("innertube_context").filter(|c| c.is_object()).ok_or(Error::BadOutput)?;
    Ok(PoToken { po_token: po_token.to_string(), ttl_s, innertube_context: ctx.clone() })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::Mutex;

    const FAKE_COOKIE_VALUE: &str = "FAKEcookieVALUE-bgproto-7f3a";
    const FAKE_COOKIE_VALUE_2: &str = "FAKEsecondCOOKIE-bgproto-91c2";
    // Must match tests/fixtures/youtube/bgproto_ok.json.
    const FAKE_TOKEN: &str = "FAKEpoTOKEN-bgproto-MnAbCdEfGhIjKlMnOpQrStUvWxYz0123456789";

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
        let t = fetch_with(&cfg("ok", &rec, TIMEOUT, KILL_GRACE), &cookies(), "dQw4w9WgXcQ").unwrap();
        let fake: Value =
            serde_json::from_str(&std::fs::read_to_string(fixtures().join("bgproto_ok.json")).unwrap()).unwrap();
        assert_eq!(t.po_token, FAKE_TOKEN);
        assert_eq!(t.ttl_s, 21600);
        assert_eq!(t.innertube_context, fake["innertube_context"]);
        assert_eq!(t.innertube_context["client"]["clientName"], "WEB");

        // Cookies and the binding reach the helper through stdin only.
        let stdin: Value = serde_json::from_str(&std::fs::read_to_string(rec.join("stdin")).unwrap()).unwrap();
        assert_eq!(stdin["content_binding"], "dQw4w9WgXcQ");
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
        assert!(log.iter().any(|l| l.contains(&format!("po_token len={} ttl_s=21600", FAKE_TOKEN.len()))));
    }

    #[test]
    fn youtube_bg_helper_error() {
        let rec = rec_dir("error");
        let r = fetch_with(&cfg("error", &rec, TIMEOUT, KILL_GRACE), &cookies(), "dQw4w9WgXcQ");
        assert_eq!(r, Err(Error::Helper("web_po_client_unavailable".into())));
        let _ = std::fs::remove_dir_all(&rec);
        assert_no_secret_in_log();
    }

    #[test]
    fn youtube_bg_bad_json() {
        let rec = rec_dir("badjson");
        let r = fetch_with(&cfg("badjson", &rec, TIMEOUT, KILL_GRACE), &cookies(), "dQw4w9WgXcQ");
        assert_eq!(r, Err(Error::BadOutput));
        let _ = std::fs::remove_dir_all(&rec);
        assert_no_secret_in_log();
    }

    #[test]
    fn youtube_bg_no_output() {
        let rec = rec_dir("silent");
        let r = fetch_with(&cfg("silent", &rec, TIMEOUT, KILL_GRACE), &cookies(), "dQw4w9WgXcQ");
        assert_eq!(r, Err(Error::BadOutput));
        let _ = std::fs::remove_dir_all(&rec);
    }

    /// Production limits: a helper that never answers is stopped within 35 s.
    #[test]
    fn youtube_bg_timeout_ends_within_35s() {
        let rec = rec_dir("hang");
        let start = Instant::now();
        let r = fetch_with(&cfg("hang", &rec, TIMEOUT, KILL_GRACE), &cookies(), "dQw4w9WgXcQ");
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
            "dQw4w9WgXcQ",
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
        assert!(matches!(fetch_with(&c, &[], "x"), Err(Error::Spawn(_))));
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
        assert!(parse_output(&format!(r#"{{"po_token":"t","ttl_s":10,"innertube_context":{ctx}}}"#)).is_ok());
        // Extra field: only the 3 items are allowed.
        assert_eq!(
            parse_output(&format!(r#"{{"po_token":"t","ttl_s":10,"innertube_context":{ctx},"x":1}}"#)),
            Err(Error::BadOutput)
        );
        assert_eq!(parse_output(r#"{"po_token":"t","ttl_s":10}"#), Err(Error::BadOutput));
        assert_eq!(parse_output(r#"{"po_token":"","ttl_s":10,"innertube_context":{}}"#), Err(Error::BadOutput));
        assert_eq!(parse_output(r#"{"po_token":"t","ttl_s":-1,"innertube_context":{}}"#), Err(Error::BadOutput));
        assert_eq!(parse_output(r#"{"po_token":"t","ttl_s":1,"innertube_context":"x"}"#), Err(Error::BadOutput));
        assert_eq!(parse_output(r#"{"error":"timeout","x":1}"#), Err(Error::BadOutput));
        assert_eq!(parse_output(r#"{"error":"load_failed"}"#), Err(Error::Helper("load_failed".into())));
        assert_eq!(parse_output(""), Err(Error::BadOutput));
        assert_eq!(parse_output("[1]"), Err(Error::BadOutput));
    }
}
