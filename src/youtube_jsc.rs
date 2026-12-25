//! YouTube `base.js` solver. The parent side: it starts the sandboxed child
//! process `omniplay jsc-worker` (`youtube_jsc_worker`) and talks to it over
//! stdin and stdout (Y-JSC-ISOLATE, decision 201; Y-JSC-EJS, decision 200;
//! REQ-YT-001..004).
//!
//! - The whole player script and the vendored `yt-dlp/ejs` solver
//!   (`vendor/yt-dlp-ejs/`, Unlicense, with MIT and ISC parts) run in a bare
//!   QuickJS engine inside the child. QuickJS-libc is not compiled in, no module
//!   loader is set and no host function is registered. On Linux the child also
//!   enters an operating system sandbox before it reads its first input line
//!   (`platform::linux_sandbox`: no files, no network, no new processes). A bug
//!   in the engine reaches the child only, not the player, the cookies or the
//!   login data (REQ-YT-001).
//! - The child starts with an empty environment, cwd `/` and pipes for stdin,
//!   stdout and stderr. One child serves one [`Solver`]; dropping the `Solver`
//!   ends the child. A child that dies is not restarted.
//! - Step 1, preprocessing (`prep`): the solver reads the `base.js` text and
//!   returns a program that holds the `n` and signature entry points. Limits
//!   inside the engine: 30 s and 512 MiB. The parent waits at most 35 s. The
//!   result is cached by this side, in the user cache directory, keyed by the
//!   SHA-256 of `base.js` and the solver version, never in the repo
//!   (REQ-YT-004). The child reads and writes no file.
//! - Step 2, loading (`load`): the program runs in a fresh engine (top-level
//!   code of `base.js`) under the same limits.
//! - Step 3, calls (`call`): every `n` or signature call runs with a 2 s and
//!   64 MiB limit in the engine (REQ-YT-003). The parent waits at most 3 s. After
//!   a limit error the child rebuilds its engine, so the same [`Solver`] keeps
//!   working.
//! - A reply line is at most 8 MiB. The parent ends the child when a reply is
//!   late, too long, or the child exits. All failures are a [`ProtocolChanged`]
//!   error. The log line names the step and the cause. For a script exception it
//!   keeps only the standard error name, never the message, so neither `base.js`
//!   source nor the `n` and `s` values reach the log. The child's stderr is read
//!   up to 4 KiB and only logged when the child dies.

use std::fmt;
use std::io::{BufRead, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Version of the vendored solver (`vendor/yt-dlp-ejs/VERSION`). Part of the
/// cache file name, so a new solver never reads an old result.
pub const SOLVER_VERSION: &str = "0.9.0";

/// Time limit for one `n` or signature call (REQ-YT-003).
pub const TIME_LIMIT: Duration = Duration::from_secs(2);
/// Memory limit for one `n` or signature call (REQ-YT-003).
pub const MEMORY_LIMIT: usize = 64 << 20;
/// Time limit for preprocessing and loading (REQ-YT-003).
pub const PREP_TIME_LIMIT: Duration = Duration::from_secs(30);
/// Memory limit for preprocessing and loading (REQ-YT-003).
pub const PREP_MEMORY_LIMIT: usize = 512 << 20;
/// The parent waits this much longer than the engine limit for preprocessing
/// and loading (35 s in all), and 1 s for a call (3 s in all).
const PREP_WAIT_EXTRA: Duration = Duration::from_secs(5);
const CALL_WAIT: Duration = Duration::from_secs(3);
/// Longest line in either direction (request or reply).
pub(crate) const MAX_LINE: usize = 8 << 20;
/// The parent keeps this much of the child's stderr.
const STDERR_KEEP: usize = 4 << 10;
/// Global name that holds the `{n, sig}` entry points inside the sandbox.
pub(crate) const ENTRY_GLOBAL: &str = "__omniplay_jsc";
/// Global name that carries the program text into the sandbox.
pub(crate) const INPUT_GLOBAL: &str = "__omniplay_input";
/// JavaScript stack limit of the sandbox runtime for calls. QuickJS measures
/// it from the stack position of each call, so a caller needs this much free
/// native stack plus a margin (tests run on a 2 MiB thread).
pub const STACK_LIMIT: usize = 256 << 10;
/// JavaScript stack limit while preprocessing. The parser of the solver
/// recurses deeply on a 1 MiB script. Preprocessing runs on its own thread
/// of the child with [`PREP_THREAD_STACK`].
pub(crate) const PREP_STACK_LIMIT: usize = 32 << 20;
pub(crate) const PREP_THREAD_STACK: usize = 64 << 20;
/// Error names copied into [`Cause::Exception`]. Any other name (a script can
/// set `name` itself) becomes `Error`.
pub(crate) const ERROR_NAMES: &[&str] = &[
    "Error",
    "EvalError",
    "RangeError",
    "ReferenceError",
    "SyntaxError",
    "TypeError",
    "URIError",
    "InternalError",
    "AggregateError",
];

/// Limits of one engine.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Limits {
    pub time: Duration,
    pub memory: usize,
    pub stack: usize,
}

pub(crate) const PREP_LIMITS: Limits = Limits {
    time: PREP_TIME_LIMIT,
    memory: PREP_MEMORY_LIMIT,
    stack: PREP_STACK_LIMIT,
};
pub(crate) const CALL_LIMITS: Limits = Limits {
    time: TIME_LIMIT,
    memory: MEMORY_LIMIT,
    stack: STACK_LIMIT,
};

/// Step of the solver that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Running the vendored solver over `base.js`.
    Preprocess,
    /// Running the preprocessed program (the top-level code of `base.js`).
    Load,
    /// Calling the `n` function.
    N,
    /// Calling the signature function.
    Sig,
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Step::Preprocess => "preprocess",
            Step::Load => "load",
            Step::N => "n",
            Step::Sig => "sig",
        })
    }
}

/// Why the step failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    /// The script threw an exception or returned a wrong value. Holds only a
    /// fixed text: the standard error name or a short description written by
    /// this module, never the exception message.
    Exception(String),
    /// The evaluation ran longer than the given limit.
    TimeLimit(Duration),
    /// The runtime used more than the given limit.
    MemoryLimit(usize),
    /// The child process failed: no reply in time, a reply that is too long, an
    /// unexpected exit, a sandbox step that failed, or no child. Holds only
    /// fixed text and the tail of the child's stderr (error names and steps).
    Worker(String),
}

impl fmt::Display for Cause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cause::Exception(m) => write!(f, "script error: {m}"),
            Cause::TimeLimit(d) if d.as_millis() % 1000 == 0 => {
                write!(f, "time limit {} s exceeded", d.as_secs())
            }
            Cause::TimeLimit(d) => write!(f, "time limit {} ms exceeded", d.as_millis()),
            Cause::MemoryLimit(m) => write!(f, "memory limit {} MiB exceeded", m >> 20),
            Cause::Worker(m) => write!(f, "worker process failed: {m}"),
        }
    }
}

/// The only error of this module: the service changed its player script, so
/// the caller shows [`ProtocolChanged::USER_MESSAGE`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtocolChanged {
    pub step: Step,
    pub cause: Cause,
}

impl ProtocolChanged {
    /// Text for the user (REQ-YT-003).
    pub const USER_MESSAGE: &'static str = "服務協定改變";

    fn new(step: Step, cause: Cause) -> Self {
        let e = ProtocolChanged { step, cause };
        eprintln!("youtube_jsc: {e}");
        e
    }
}

impl fmt::Display for ProtocolChanged {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "player script protocol changed at step {}: {}",
            self.step, self.cause
        )
    }
}

impl std::error::Error for ProtocolChanged {}

pub type Result<T> = std::result::Result<T, ProtocolChanged>;

/// How the parent starts and waits for the child.
struct Config {
    /// Builds the command of a new child (without the pipes).
    command: Box<dyn Fn() -> Command>,
    /// Extra wait for preprocessing and loading, on top of the engine limit.
    prep_extra: Duration,
    /// Total wait for one call.
    call_wait: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            #[cfg(not(test))]
            command: Box::new(worker_command),
            #[cfg(test)]
            command: Box::new(|| test_support::command("real")),
            prep_extra: PREP_WAIT_EXTRA,
            call_wait: CALL_WAIT,
        }
    }
}

/// `omniplay jsc-worker` with an empty environment and cwd `/`.
#[cfg(not(test))]
fn worker_command() -> Command {
    let exe = std::env::current_exe().unwrap_or_else(|_| "omniplay".into());
    let mut c = Command::new(exe);
    c.arg("jsc-worker").env_clear().current_dir("/");
    c
}

/// A reply from the reader thread of the child's stdout.
enum Reply {
    Line(Vec<u8>),
    /// A line over [`MAX_LINE`].
    TooLong,
    /// End of file: the child closed stdout or exited.
    Eof,
}

/// One child process and its pipes. Each pipe has its own thread, so the parent
/// never blocks on a child that does not read or does not write.
struct Worker {
    child: Child,
    requests: Option<Sender<Vec<u8>>>,
    replies: Receiver<Reply>,
    stderr: Arc<Mutex<Vec<u8>>>,
    dead: Arc<AtomicBool>,
    started: std::time::Instant,
    exit_logged: bool,
}

/// One log line of the worker lifecycle: pid, exit code, run time. Never
/// holds `base.js` text or a value of `n` or signature (REQ-YT-002).
fn log_line(line: String) {
    eprintln!("{line}");
    #[cfg(test)]
    tests::LOG.with(|l| l.borrow_mut().push(line));
}

impl Worker {
    fn spawn(cfg: &Config) -> std::result::Result<Worker, Cause> {
        let mut cmd = (cfg.command)();
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = cmd
            .spawn()
            .map_err(|e| Cause::Worker(format!("cannot start ({:?})", e.kind())))?;
        let fail = || Cause::Worker("no pipe".into());
        let (mut stdin, stdout, mut stderr) = match (child.stdin.take(), child.stdout.take(), child.stderr.take()) {
            (Some(i), Some(o), Some(e)) => (i, o, e),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(fail());
            }
        };
        let (req_tx, req_rx) = mpsc::channel::<Vec<u8>>();
        std::thread::spawn(move || {
            for line in req_rx {
                if stdin.write_all(&line).and_then(|_| stdin.flush()).is_err() {
                    break;
                }
            }
        });
        let (rep_tx, rep_rx) = mpsc::channel::<Reply>();
        std::thread::spawn(move || {
            let mut r = std::io::BufReader::new(stdout);
            loop {
                let mut buf = Vec::new();
                let n = (&mut r).take(MAX_LINE as u64 + 1).read_until(b'\n', &mut buf);
                let msg = match n {
                    Ok(0) | Err(_) => Reply::Eof,
                    Ok(_) if buf.last() != Some(&b'\n') && buf.len() > MAX_LINE => Reply::TooLong,
                    // The child ended in the middle of a line.
                    Ok(_) if buf.last() != Some(&b'\n') => Reply::Eof,
                    // The test program prints its own text before the worker runs
                    // ("test ... " stands in front of the first reply).
                    #[cfg(test)]
                    Ok(_) if !buf.contains(&b'{') => continue,
                    #[cfg(test)]
                    Ok(_) => Reply::Line(buf.split_off(buf.iter().position(|&c| c == b'{').unwrap())),
                    #[cfg(not(test))]
                    Ok(_) => Reply::Line(buf),
                };
                let last = !matches!(msg, Reply::Line(_));
                if rep_tx.send(msg).is_err() || last {
                    break;
                }
            }
        });
        let tail = Arc::new(Mutex::new(Vec::new()));
        let t = tail.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 512];
            while let Ok(n) = stderr.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                if let Ok(mut b) = t.lock() {
                    let room = STDERR_KEEP.saturating_sub(b.len());
                    b.extend_from_slice(&chunk[..n.min(room)]);
                }
            }
        });
        log_line(format!("youtube_jsc: worker started, pid {}", child.id()));
        Ok(Worker {
            child,
            requests: Some(req_tx),
            replies: rep_rx,
            stderr: tail,
            dead: Arc::new(AtomicBool::new(false)),
            started: std::time::Instant::now(),
            exit_logged: false,
        })
    }

    fn is_dead(&self) -> bool {
        self.dead.load(Ordering::Relaxed)
    }

    /// Ends the child. The state stays: later requests fail at once.
    fn kill(&mut self) {
        self.dead.store(true, Ordering::Relaxed);
        self.requests = None;
        let _ = self.child.kill();
        let status = self.child.wait().ok();
        if !self.exit_logged {
            self.exit_logged = true;
            let code = match status.and_then(|s| s.code()) {
                Some(c) => c.to_string(),
                None => "none".to_string(),
            };
            log_line(format!(
                "youtube_jsc: worker ended, pid {}, exit code {code}, ran {} ms",
                self.child.id(),
                self.started.elapsed().as_millis()
            ));
        }
    }

    /// The tail of the child's stderr: printable ASCII only, at most 200 bytes.
    fn stderr_text(&self) -> String {
        let b = self.stderr.lock().map(|b| b.clone()).unwrap_or_default();
        let s: String = b
            .iter()
            .map(|&c| if (0x20..0x7f).contains(&c) { c as char } else { ' ' })
            .collect();
        let s = s.trim();
        let start = s.len().saturating_sub(200);
        s[start..].to_string()
    }

    /// A worker failure: ends the child and names the reason.
    fn fail(&mut self, why: &str) -> Cause {
        self.kill();
        let e = self.stderr_text();
        Cause::Worker(if e.is_empty() { why.to_string() } else { format!("{why} ({e})") })
    }

    /// Sends one request and waits at most `wait` for the reply.
    fn exec(&mut self, req: Value, wait: Duration) -> std::result::Result<String, Cause> {
        if self.is_dead() {
            return Err(Cause::Worker("no child process".into()));
        }
        let mut line = req.to_string().into_bytes();
        line.push(b'\n');
        if line.len() > MAX_LINE {
            return Err(Cause::Worker("request longer than 8 MiB".into()));
        }
        if self.requests.as_ref().is_none_or(|tx| tx.send(line).is_err()) {
            return Err(self.fail("cannot send request"));
        }
        let line = match self.replies.recv_timeout(wait) {
            Ok(Reply::Line(l)) => l,
            Ok(Reply::TooLong) => return Err(self.fail("reply longer than 8 MiB")),
            Ok(Reply::Eof) | Err(RecvTimeoutError::Disconnected) => {
                // Let the child finish dying so the exit status is known.
                let status = self.child.wait().ok().and_then(|s| s.code());
                let why = match status {
                    Some(c) => format!("exited unexpectedly, code {c}"),
                    None => "exited unexpectedly, no exit code".to_string(),
                };
                return Err(self.fail(&why));
            }
            Err(RecvTimeoutError::Timeout) => {
                return Err(self.fail(&format!("no reply within {} s", wait.as_secs().max(1))));
            }
        };
        let Ok(v) = serde_json::from_slice::<Value>(&line) else {
            return Err(self.fail("reply is not JSON"));
        };
        if let Some(s) = v.get("ok").and_then(Value::as_str) {
            return Ok(s.to_string());
        }
        match v.get("err").and_then(cause_of) {
            Some(c) => Err(c),
            None => Err(self.fail("bad reply")),
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.kill();
    }
}

/// Reads the failure of a reply. Free text is cut to a short, plain form.
fn cause_of(e: &Value) -> Option<Cause> {
    Some(match e.get("t")?.as_str()? {
        "exc" => {
            let m: String = e
                .get("m")?
                .as_str()?
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == ' ' || *c == '_' || *c == '-')
                .take(48)
                .collect();
            Cause::Exception(m)
        }
        "time" => Cause::TimeLimit(Duration::from_millis(e.get("ms")?.as_u64()?)),
        "mem" => Cause::MemoryLimit(e.get("b")?.as_u64()? as usize),
        _ => return None,
    })
}

fn limits_json(l: Limits) -> Value {
    json!({"time_ms": l.time.as_millis() as u64, "mem": l.memory as u64, "stack": l.stack as u64})
}

fn with_limits(mut req: Value, l: Limits) -> Value {
    if let (Some(o), Some(lim)) = (req.as_object_mut(), limits_json(l).as_object()) {
        o.extend(lim.clone());
    }
    req
}

/// Runs the `n` and signature functions of one `base.js` in a child process.
pub struct Solver {
    worker: std::cell::RefCell<Worker>,
    call_wait: Duration,
}

impl Solver {
    /// Preprocesses `src` in the sandbox and loads the result (no cache).
    pub fn from_base_js(src: &str) -> Result<Solver> {
        Self::build(src, None, PREP_LIMITS)
    }

    /// Like [`Solver::from_base_js`], with the preprocessing result cached in
    /// `cache_dir`. The same `base.js` is not preprocessed twice. A cache entry
    /// that cannot be read or loaded is preprocessed again once (REQ-YT-004).
    pub fn from_base_js_cached(src: &str, cache_dir: &Path) -> Result<Solver> {
        Self::build(src, Some(cache_dir), PREP_LIMITS)
    }

    fn build(src: &str, cache_dir: Option<&Path>, prep: Limits) -> Result<Solver> {
        Self::build_with(src, cache_dir, prep, &Config::default())
    }

    fn build_with(src: &str, cache_dir: Option<&Path>, prep: Limits, cfg: &Config) -> Result<Solver> {
        let wait = prep.time + cfg.prep_extra;
        let start = |step| Worker::spawn(cfg).map_err(|c| ProtocolChanged::new(step, c));
        let mut worker = start(Step::Preprocess)?;
        let file = cache_dir.map(|d| d.join(cache_file_name(src)));
        if let Some(file) = &file
            && let Ok(program) = std::fs::read_to_string(file)
        {
            let req = with_limits(json!({"cmd": "load", "program": program}), prep);
            match worker.exec(req, wait) {
                Ok(_) => return Ok(Solver::new(worker, cfg)),
                Err(_) => {
                    eprintln!("youtube_jsc: cache entry unusable, preprocessing again");
                    if worker.is_dead() {
                        worker = start(Step::Preprocess)?;
                    }
                }
            }
        }
        let req = with_limits(json!({"cmd": "prep", "src": src}), prep);
        let program = worker
            .exec(req, wait)
            .map_err(|c| ProtocolChanged::new(Step::Preprocess, c))?;
        let req = with_limits(json!({"cmd": "load", "program": program}), prep);
        worker
            .exec(req, wait)
            .map_err(|c| ProtocolChanged::new(Step::Load, c))?;
        if let Some(file) = &file
            && let Err(e) = write_cache(file, &program)
        {
            // A cache failure does not stop playback.
            eprintln!("youtube_jsc: cache not written: {:?}", e.kind());
        }
        Ok(Solver::new(worker, cfg))
    }

    fn new(worker: Worker, cfg: &Config) -> Solver {
        Solver {
            worker: std::cell::RefCell::new(worker),
            call_wait: cfg.call_wait,
        }
    }

    /// Transforms the `n` URL parameter.
    pub fn n(&self, n: &str) -> Result<String> {
        let out = self.call(Step::N, "n", n)?;
        if out.starts_with("enhanced_except_") {
            return Err(ProtocolChanged::new(
                Step::N,
                Cause::Exception("n function returned its error marker".into()),
            ));
        }
        Ok(out)
    }

    /// Transforms the `s` value of a `signatureCipher`.
    pub fn sig(&self, s: &str) -> Result<String> {
        self.call(Step::Sig, "sig", s)
    }

    /// Reads `signatureTimestamp` from `base.js` without executing it.
    pub fn signature_timestamp(src: &str) -> Option<u32> {
        static RE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?:signatureTimestamp|sts)\s*:\s*([0-9]{5})").unwrap());
        RE.captures(src)?.get(1)?.as_str().parse().ok()
    }

    /// Bytes the engine in the child holds now (for the log and tests); 0 when unknown.
    pub fn memory_usage(&self) -> usize {
        let wait = self.call_wait;
        self.worker
            .borrow_mut()
            .exec(json!({"cmd": "mem"}), wait)
            .ok()
            .and_then(|t| t.parse().ok())
            .unwrap_or(0)
    }

    fn call(&self, step: Step, entry: &str, input: &str) -> Result<String> {
        let req = json!({"cmd": "call", "entry": entry, "input": input});
        let out = self
            .worker
            .borrow_mut()
            .exec(req, self.call_wait)
            .map_err(|c| ProtocolChanged::new(step, c))?;
        // The child may be under the control of an attacker: the parent does not
        // trust its output. The log names the reason, never the value.
        match check_result(&out) {
            Ok(()) => Ok(out),
            Err(why) => {
                self.worker.borrow_mut().kill();
                Err(ProtocolChanged::new(step, Cause::Worker(why.into())))
            }
        }
    }

    /// Test hook: evaluates arbitrary code in the child's engine with the same limits.
    #[cfg(test)]
    fn eval_for_test(&self, code: &str) -> Result<String> {
        let req = json!({"cmd": "eval", "code": code});
        self.worker
            .borrow_mut()
            .exec(req, self.call_wait)
            .map_err(|c| ProtocolChanged::new(Step::Load, c))
    }
}

/// Longest `n` or signature result the parent accepts.
const MAX_RESULT: usize = 1024;

/// A result is 1 to 1024 bytes of letters, digits, `-`, `_`, `=` and `.`.
fn check_result(out: &str) -> std::result::Result<(), &'static str> {
    if out.is_empty() || out.len() > MAX_RESULT {
        return Err("result length not allowed");
    }
    if !out.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'=' | b'.')) {
        return Err("result has characters that are not allowed");
    }
    Ok(())
}

/// Cache file name: solver version and the SHA-256 of `base.js`. The hash
/// stands for the player version and variant, which are not in the text.
fn cache_file_name(src: &str) -> String {
    let digest = Sha256::digest(src.as_bytes());
    let hex: String = digest.iter().take(16).map(|b| format!("{b:02x}")).collect();
    format!("ejs-{SOLVER_VERSION}-{hex}.js")
}

/// Writes through a temporary file, so a reader never sees half a program.
fn write_cache(file: &Path, program: &str) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&tmp, program)?;
    std::fs::rename(&tmp, file).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Test programs: the test binary doubles as the child (see `tests::worker_entry`).
#[cfg(test)]
pub(crate) mod test_support {
    use std::process::Command;
    pub const ENV: &str = "OMNIPLAY_JSC_TEST_WORKER";
    /// The test program with an empty environment, set to run only
    /// `youtube_jsc::tests::worker_entry` in the given mode (`real`, or a fake).
    pub fn command(mode: &str) -> Command {
        let mut c = Command::new(std::env::current_exe().unwrap());
        c.args(["--exact", "youtube_jsc::tests::worker_entry", "--nocapture", "--test-threads=1"]);
        c.env_clear().env(ENV, mode).current_dir("/");
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::youtube_jsc_worker::{SOLVER_CORE, SOLVER_LIB};
    use std::net::TcpListener;
    use std::time::Instant;

    thread_local! {
        pub(super) static LOG: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// The log has one start line and one end line (pid, exit code, time) per
    /// worker, and no `base.js` text.
    #[test]
    fn worker_start_and_end_are_logged_without_source_text() {
        LOG.with(|l| l.borrow_mut().clear());
        let src = "var SECRET_BASE_JS_MARK=1;";
        let _ = Solver::build_with(src, None, PREP_LIMITS, &fake("exit", 500, 500));
        let log = LOG.with(|l| l.borrow().clone());
        let start: Vec<_> = log.iter().filter(|l| l.contains("worker started, pid ")).collect();
        let end: Vec<_> = log.iter().filter(|l| l.contains("worker ended, pid ")).collect();
        assert_eq!((start.len(), end.len()), (1, 1), "{log:?}");
        assert!(end[0].contains("exit code 3") && end[0].contains(" ms"), "{log:?}");
        assert!(!log.iter().any(|l| l.contains("SECRET_BASE_JS_MARK")), "{log:?}");
    }

    /// The test program as the child process (`test_support::command`). Does
    /// nothing in a normal test run. With the variable set it is the worker
    /// (`real`) or one of the fake workers of the parent tests.
    #[test]
    fn worker_entry() {
        let Ok(mode) = std::env::var(test_support::ENV) else {
            return;
        };
        let say = |s: &str| {
            let mut o = std::io::stdout().lock();
            let _ = o.write_all(s.as_bytes());
            let _ = o.flush();
        };
        match mode.as_str() {
            "real" => std::process::exit(crate::youtube_jsc_worker::run()),
            // Reads nothing, answers nothing.
            "silent" => std::thread::sleep(Duration::from_secs(60)),
            // One reply line of 9 MiB.
            "big" => {
                say(&format!("{{\"ok\":\"{}\"}}\n", "x".repeat(9 << 20)));
                std::thread::sleep(Duration::from_secs(60));
            }
            // Ends at once.
            "exit" => {
                eprintln!("fake worker: sandbox step failed: landlock");
                std::process::exit(3);
            }
            // Answers every request with a value that is not allowed as a result.
            "bad-value" => {
                let mut l = String::new();
                while std::io::stdin().read_line(&mut l).unwrap() > 0 {
                    l.clear();
                    say("{\"ok\":\"a&b=c\"}\n");
                }
            }
            // Answers `load`, then no more.
            "stall-call" => {
                let mut l = String::new();
                std::io::stdin().read_line(&mut l).unwrap();
                say("{\"ok\":\"\"}\n");
                std::thread::sleep(Duration::from_secs(60));
            }
            m => panic!("unknown mode {m}"),
        }
    }

    fn fake(mode: &'static str, prep_extra_ms: u64, call_wait_ms: u64) -> Config {
        Config {
            command: Box::new(move || test_support::command(mode)),
            prep_extra: Duration::from_millis(prep_extra_ms),
            call_wait: Duration::from_millis(call_wait_ms),
        }
    }

    /// Decision 201 section 4 item 3: a worker that does not answer, answers
    /// with 9 MiB in one line, or exits. Each ends in `ProtocolChanged` within
    /// the time limit, and the cause names the reason.
    #[test]
    fn worker_failures_are_protocol_changed_in_time() {
        let small = Limits { time: Duration::from_secs(1), ..PREP_LIMITS };
        for (mode, want) in [
            ("silent", "no reply within"),
            ("big", "reply longer than 8 MiB"),
            ("exit", "exited unexpectedly, code 3"),
        ] {
            let t = Instant::now();
            let e = Solver::build_with("var a=1;", None, small, &fake(mode, 500, 500))
                .err()
                .unwrap_or_else(|| panic!("{mode} gave a solver"));
            eprintln!("{mode}: {e} after {} ms", t.elapsed().as_millis());
            assert_eq!(e.step, Step::Preprocess, "{mode}");
            assert!(matches!(&e.cause, Cause::Worker(m) if m.contains(want)), "{mode}: {e}");
            assert!(t.elapsed() < Duration::from_secs(4), "{mode}: {:?}", t.elapsed());
            assert!(e.to_string().contains("worker process failed"));
        }
        // The stderr of a dead worker is in the cause (4 KiB at most).
        let e = Solver::build_with("x", None, small, &fake("exit", 500, 500)).err().unwrap();
        assert!(e.to_string().contains("sandbox step failed: landlock"), "{e}");
    }

    /// A worker that stops answering during a call: `ProtocolChanged` at the
    /// call time limit, and the dead worker is not restarted.
    #[test]
    fn stalled_call_ends_the_worker_and_is_not_restarted() {
        let cfg = fake("stall-call", 500, 400);
        let small = Limits { time: Duration::from_secs(1), ..PREP_LIMITS };
        // Preprocessing needs an answer too: use a cached program so only `load` runs.
        let dir = temp_cache("stall");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(cache_file_name("src")), "program").unwrap();
        let s = Solver::build_with("src", Some(&dir), small, &cfg).unwrap();
        let t = Instant::now();
        let e = s.n("abc").unwrap_err();
        assert!(matches!(&e.cause, Cause::Worker(m) if m.contains("no reply within")), "{e}");
        assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
        let e = s.sig("abc").unwrap_err();
        assert_eq!(e.cause, Cause::Worker("no child process".into()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The parent does not trust the result of the worker (lead, PR 753): a
    /// value outside the allowed set is `ProtocolChanged`, and the log has no value.
    #[test]
    fn result_with_forbidden_characters_is_protocol_changed() {
        let dir = temp_cache("badvalue");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(cache_file_name("src")), "program").unwrap();
        let s = Solver::build_with("src", Some(&dir), PREP_LIMITS, &fake("bad-value", 500, 2000)).unwrap();
        let e = s.n("abc").unwrap_err();
        assert_eq!(e.step, Step::N);
        assert!(matches!(&e.cause, Cause::Worker(m) if m.contains("characters")), "{e}");
        assert!(!format!("{e} {e:?}").contains("a&b=c"));
        // The worker is ended; the signature call fails too.
        assert_eq!(s.sig("abc").unwrap_err().cause, Cause::Worker("no child process".into()));
        std::fs::remove_dir_all(&dir).unwrap();
        for ok in ["a", "Ab-_=.9", &"x".repeat(1024)] {
            assert!(check_result(ok).is_ok(), "{ok}");
        }
        for bad in ["", "a&b=c", "a b", "a/b", "a:b", &"x".repeat(1025)] {
            assert!(check_result(bad).is_err(), "{bad}");
        }
    }

    /// The reply of a worker is cut to plain text before it is logged.
    #[test]
    fn worker_text_is_cut_to_plain_words() {
        let v: Value = json!({"t": "exc", "m": "Type\nError: secret=\"abc\" ".to_string() + &"x".repeat(100)});
        match cause_of(&v).unwrap() {
            Cause::Exception(m) => {
                assert!(m.len() <= 48 && !m.contains('"') && !m.contains(':') && !m.contains('\n'), "{m}");
            }
            c => panic!("{c:?}"),
        }
        assert!(cause_of(&json!({"t": "other"})).is_none());
    }

    const FIXTURE_A: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/youtube/synthetic_a_base.js"
    ));
    const FIXTURE_LIMITS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/youtube/synthetic_limits_base.js"
    ));

    fn flag_unset(s: &Solver, flag: &str) -> bool {
        s.eval_for_test(&format!("typeof globalThis.{flag}"))
            .unwrap()
            == "undefined"
    }

    /// REQ-YT-001: no file, network or process access inside the sandbox.
    #[test]
    fn sandbox_has_no_file_network_or_process_access() {
        let s = Solver::from_base_js(FIXTURE_A).unwrap();
        let dir = std::env::temp_dir().join(format!("youtube_jsc_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("written");
        let touched = dir.join("touched");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let file_s = file.display().to_string();
        let touched_s = touched.display().to_string();

        let attempts = [
            // files
            format!(r#"require("fs").writeFileSync("{file_s}","x")"#),
            format!(r#"std.open("{file_s}","w").puts("x")"#),
            r#"std.loadFile("/etc/hostname")"#.to_string(),
            // network
            format!(r#"fetch("{url}")"#),
            format!(r#"var x=new XMLHttpRequest();x.open("GET","{url}");x.send()"#),
            format!(
                r#"new WebSocket("ws://{}")"#,
                listener.local_addr().unwrap()
            ),
            // processes
            format!(r#"os.exec(["touch","{touched_s}"])"#),
            format!(r#"require("child_process").execSync("touch {touched_s}")"#),
            r#"process.exit(1)"#.to_string(),
            format!(r#"Deno.run({{cmd:["touch","{touched_s}"]}})"#),
            // modules and timers
            r#"import("fs").then(function(){globalThis.__imported=1})"#.to_string(),
            r#"import fs from "fs""#.to_string(),
            r#"setTimeout(function(){},0)"#.to_string(),
        ];
        for code in &attempts {
            let r = s.eval_for_test(code);
            // `import()` returns a promise; its rejection is checked below.
            if !code.starts_with("import(") {
                assert!(r.is_err(), "sandbox ran {code:?}: {r:?}");
            }
        }
        let r = s
            .eval_for_test(r#"var st="pending";import("fs").then(function(){st="loaded"},function(e){st="rejected"});st"#)
            .unwrap();
        assert_eq!(r, "pending");
        assert_eq!(s.eval_for_test("st").unwrap(), "rejected");
        assert!(flag_unset(&s, "__imported"));
        // The solver sets an empty XMLHttpRequest placeholder; it is no function.
        assert_eq!(s.eval_for_test("typeof XMLHttpRequest").unwrap(), "object");
        for g in [
            "require",
            "std",
            "os",
            "fetch",
            "WebSocket",
            "process",
            "Deno",
            "Bun",
            "setTimeout",
        ] {
            assert!(flag_unset(&s, g), "global {g} exists");
        }
        assert!(!file.exists());
        assert!(!touched.exists());
        assert_eq!(
            listener.accept().map_err(|e| e.kind()).err(),
            Some(std::io::ErrorKind::WouldBlock)
        );
        std::fs::remove_dir_all(&dir).unwrap();
        // The solver still works after the failed attempts.
        assert_eq!(s.n("ab{c").unwrap(), "Z3cba");
    }

    /// REQ-YT-002, fixture A: the whole `base.js` runs. Every string comes from
    /// one global table read with an index computed at run time (XOR), so the
    /// result is right only if the top-level code ran in the sandbox.
    #[test]
    fn fixture_a_runs_the_whole_player_script() {
        let s = Solver::from_base_js(FIXTURE_A).unwrap();
        assert_eq!(s.n("ab{c").unwrap(), "Z3cba");
        assert_eq!(s.n("}{").unwrap(), "brace");
        assert_eq!(s.sig("abcdefghij").unwrap(), "cgfeahbd");
        // The placeholders are empty and not connected to anything.
        for g in ["window", "document", "navigator", "location"] {
            assert_eq!(s.eval_for_test(&format!("typeof {g}")).unwrap(), "object", "{g}");
        }
        assert_eq!(
            s.eval_for_test("Object.keys(document).length+Object.keys(navigator).length")
                .unwrap(),
            "0"
        );
    }

    /// The vendored solver is the version in the cache file name.
    #[test]
    fn vendored_solver_version_matches() {
        let v = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/vendor/yt-dlp-ejs/VERSION"
        ));
        assert_eq!(v.trim(), SOLVER_VERSION);
        assert!(SOLVER_LIB.contains("SPDX-License-Identifier: Unlicense"));
        assert!(SOLVER_CORE.contains("SPDX-License-Identifier: Unlicense"));
    }

    /// REQ-YT-003: infinite loop stops at the time limit.
    #[test]
    fn time_limit_stops_infinite_loop_and_solver_recovers() {
        let s = Solver::from_base_js(FIXTURE_LIMITS).unwrap();
        let t = Instant::now();
        let e = s.n("loop").unwrap_err();
        let took = t.elapsed();
        eprintln!("time limit stop after {} ms", took.as_millis());
        assert_eq!(
            e,
            ProtocolChanged {
                step: Step::N,
                cause: Cause::TimeLimit(TIME_LIMIT)
            }
        );
        assert!(
            took >= TIME_LIMIT && took < TIME_LIMIT + Duration::from_millis(500),
            "{took:?}"
        );
        assert!(e.to_string().contains("time limit"));
        // Same solver, then a new solver.
        assert_eq!(s.n("abc").unwrap(), "abc-");
        assert_eq!(s.sig("abc").unwrap(), "cba");
        assert_eq!(
            Solver::from_base_js(FIXTURE_LIMITS)
                .unwrap()
                .n("abc")
                .unwrap(),
            "abc-"
        );
    }

    /// REQ-YT-003: large allocation stops at the memory limit.
    #[test]
    fn memory_limit_stops_allocation_and_solver_recovers() {
        let s = Solver::from_base_js(FIXTURE_LIMITS).unwrap();
        let t = Instant::now();
        let e = s.sig("alloc").unwrap_err();
        eprintln!("memory limit stop after {} ms", t.elapsed().as_millis());
        assert_eq!(
            e,
            ProtocolChanged {
                step: Step::Sig,
                cause: Cause::MemoryLimit(MEMORY_LIMIT)
            }
        );
        assert!(e.to_string().contains("memory limit"));
        let e = s.n("alloc").unwrap_err();
        assert_eq!(e.cause, Cause::MemoryLimit(MEMORY_LIMIT));
        assert_eq!(s.sig("abc").unwrap(), "cba");
        assert_eq!(s.n("abc").unwrap(), "abc-");
        assert_eq!(
            Solver::from_base_js(FIXTURE_LIMITS)
                .unwrap()
                .sig("abc")
                .unwrap(),
            "cba"
        );
    }

    #[test]
    fn signature_timestamp_is_read_without_running() {
        assert_eq!(Solver::signature_timestamp(FIXTURE_A), Some(20114));
        assert_eq!(Solver::signature_timestamp("var a={sts:12}"), None);
    }

    /// Builds a `base.js` of the shape the solver looks for, with the given
    /// bodies for the `n` and signature functions.
    fn player(n_body: &str, sig_body: &str) -> String {
        format!(
            r#"var _fx_player={{}};
(function(g){{
var window=this;
var Nn=function(a){{{n_body}}};
var Qs=function(a){{{sig_body}}};
var Uq=function(h){{this.h=h;this.q={{}}}};
Uq.prototype.set=function(k,v){{this.q[k]=v}};
Uq.prototype.get=function(k){{return this.q[k]}};
Uq.prototype.run=function(){{var n=this.q.n,s=this.q.s;
if(n!==undefined)this.q.n=Nn(n);
if(s!==undefined)this.q.s=encodeURIComponent(Qs(decodeURIComponent(s)))}};
Uq.prototype.mark=function(a,b){{this.f=a+b}};
var Mk=function(a,b,c){{var u=new Uq(a);if(c!==undefined)u.set(b,c);u.mark("alr","yes");return u}};
}})(_fx_player);"#
        )
    }

    #[test]
    fn failures_are_protocol_changed() {
        // Not a player script, and not a script at all.
        let e = Solver::from_base_js("var a=1;b=2;").err().unwrap();
        assert_eq!(e.step, Step::Preprocess);
        let e = Solver::from_base_js("var a=\"unterminated").err().unwrap();
        assert_eq!(e.step, Step::Preprocess);
        assert_eq!(ProtocolChanged::USER_MESSAGE, "服務協定改變");

        // The function throws at call time. The solver wraps the errors of
        // its candidates in one thrown text, so only a fixed text is kept.
        let src = player(r#"throw new TypeError("bad n")"#, "return a");
        let s = Solver::from_base_js(&src).unwrap();
        let e = s.n("x").unwrap_err();
        assert_eq!(e.step, Step::N);
        assert!(matches!(e.cause, Cause::Exception(_)), "{e}");
        assert_eq!(s.sig("xy").unwrap(), "xy");

        // A dependency that is missing fails at call time.
        let src = player("return Missing(a)", "return a");
        let e = Solver::from_base_js(&src).unwrap().n("x").unwrap_err();
        assert!(matches!(e.cause, Cause::Exception(_)), "{e}");

        // Error marker from the n function.
        let src = player(r#"return "enhanced_except_x"+a"#, "return a");
        let e = Solver::from_base_js(&src).unwrap().n("x").unwrap_err();
        assert_eq!(e.step, Step::N);
    }

    /// REQ-YT-003: the preprocessing limits. Test limits are smaller than the
    /// real ones so the tests stay short; the real values are checked too.
    #[test]
    fn preprocessing_limits_stop_loop_and_allocation() {
        assert_eq!(PREP_TIME_LIMIT, Duration::from_secs(30));
        assert_eq!(PREP_MEMORY_LIMIT, 512 << 20);
        let small = Limits {
            time: Duration::from_secs(1),
            memory: 96 << 20,
            stack: PREP_STACK_LIMIT,
        };
        let looping = FIXTURE_A.replacen(
            "var _fx_player={};",
            "var _fx_player=(function(){for(;;){}})();",
            1,
        );
        let t = Instant::now();
        let e = Solver::build(&looping, None, small).err().unwrap();
        assert_eq!(
            e,
            ProtocolChanged {
                step: Step::Preprocess,
                cause: Cause::TimeLimit(small.time)
            }
        );
        assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
        let greedy = FIXTURE_A.replacen(
            "var _fx_player={};",
            "var _fx_player=(function(){var k=[];for(;;)k.push(new Array(100000).fill(0))})();",
            1,
        );
        let e = Solver::build(&greedy, None, small).err().unwrap();
        assert_eq!(
            e,
            ProtocolChanged {
                step: Step::Preprocess,
                cause: Cause::MemoryLimit(small.memory)
            }
        );
        assert!(e.to_string().contains("memory limit 96 MiB"));
        assert!(ProtocolChanged {
            step: Step::Preprocess,
            cause: Cause::TimeLimit(PREP_TIME_LIMIT)
        }
        .to_string()
        .contains("time limit 30 s"));
        // The loading step has the same limits as the preprocessing.
        let load_fail = |program: &str| {
            let mut w = Worker::spawn(&Config::default()).unwrap();
            let req = with_limits(json!({"cmd": "load", "program": program}), small);
            w.exec(req, small.time + Duration::from_secs(5)).unwrap_err()
        };
        assert_eq!(load_fail("for(;;){}"), Cause::TimeLimit(small.time));
        assert_eq!(
            load_fail("var k=[];for(;;)k.push(new Array(100000).fill(0))"),
            Cause::MemoryLimit(small.memory)
        );
        // A good player still loads afterwards.
        assert_eq!(
            Solver::build(FIXTURE_A, None, small)
                .unwrap()
                .n("abc")
                .unwrap(),
            "Z3cba"
        );
    }

    fn temp_cache(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("youtube_jsc_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// REQ-YT-004: the preprocessing result is cached outside the repo, once
    /// per `base.js`, and a bad cache entry is preprocessed again.
    #[test]
    fn preprocessing_result_is_cached_and_bad_entry_is_redone() {
        let dir = temp_cache("cache");
        let file = dir.join(cache_file_name(FIXTURE_A));
        assert!(cache_file_name(FIXTURE_A).starts_with("ejs-0.9.0-"));
        assert_ne!(cache_file_name(FIXTURE_A), cache_file_name(FIXTURE_LIMITS));
        let s = Solver::from_base_js_cached(FIXTURE_A, &dir).unwrap();
        assert_eq!(s.n("ab{c").unwrap(), "Z3cba");
        assert!(file.exists());
        // The entry holds the preprocessed program, not the original text.
        let cached = std::fs::read_to_string(&file).unwrap();
        assert!(!cached.contains("Synthetic test fixture"));
        // A hit does not preprocess: a marker program proves the entry is used.
        std::fs::write(
            &file,
            r#"_result.n=function(x){return "cached-"+x};_result.sig=function(x){return x}"#,
        )
        .unwrap();
        let s = Solver::from_base_js_cached(FIXTURE_A, &dir).unwrap();
        assert_eq!(s.n("a").unwrap(), "cached-a");
        // Broken entries are preprocessed again, once, and replaced.
        for bad in ["}{ not javascript", "", "throw 1", "_result.n=1"] {
            std::fs::write(&file, bad).unwrap();
            let s = Solver::from_base_js_cached(FIXTURE_A, &dir).unwrap();
            assert_eq!(s.n("ab{c").unwrap(), "Z3cba", "{bad:?}");
            assert_ne!(std::fs::read_to_string(&file).unwrap(), bad);
        }
        // The entry path is a directory: the read fails, the write fails, and
        // the solver still works.
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        assert_eq!(
            Solver::from_base_js_cached(FIXTURE_A, &dir)
                .unwrap()
                .sig("abcdefghij")
                .unwrap(),
            "cgfeahbd"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The program text does not stay in a global of the sandbox.
    #[test]
    fn program_text_is_not_left_in_the_sandbox() {
        let s = Solver::from_base_js(FIXTURE_A).unwrap();
        assert!(flag_unset(&s, INPUT_GLOBAL));
    }

    /// Runs `f` on a thread with a 2 MiB native stack.
    fn on_small_stack(f: impl FnOnce() + Send + 'static) {
        std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn(f)
            .unwrap()
            .join()
            .unwrap();
    }

    /// R1: deep recursion and nesting stop at the stack limit with an
    /// exception; the process does not crash and the solver keeps working.
    #[test]
    fn stack_limit_stops_deep_recursion() {
        on_small_stack(|| {
            let s = Solver::from_base_js(FIXTURE_A).unwrap();
            let deep = [
                ("recursion", "(function f(n){return f(n+1)+1})(0)"),
                (
                    "nested parens",
                    r#"eval("(".repeat(200000)+"1"+")".repeat(200000))"#,
                ),
                (
                    "JSON.parse",
                    r#"JSON.parse("[".repeat(200000)+"]".repeat(200000))"#,
                ),
            ];
            for (what, code) in deep {
                let e = s.eval_for_test(code).unwrap_err();
                eprintln!("{what}: {e}");
                assert!(
                    matches!(e.cause, Cause::Exception(ref n) if n == "RangeError" || n == "SyntaxError" || n == "InternalError"),
                    "{what}: {e}"
                );
                assert_eq!(s.n("ab{c").unwrap(), "Z3cba");
                assert_eq!(s.sig("abcdefghij").unwrap(), "cgfeahbd");
            }
        });
    }

    /// R2: the error text keeps only fixed words, not the message that
    /// contains the input value.
    #[test]
    fn error_text_does_not_contain_input() {
        let src = player(
            r#"throw new Error("bad n "+a)"#,
            r#"JSON.parse(a);return a"#,
        );
        let s = Solver::from_base_js(&src).unwrap();
        let secret = "Qx7secretInput";
        let e = s.n(secret).unwrap_err();
        let e2 = s.sig(&format!("{{{secret}")).unwrap_err();
        // A script-chosen error name is not copied either.
        let e3 = s
            .eval_for_test(&format!(
                r#"var e=new Error("m");e.name="{secret}";throw e"#
            ))
            .unwrap_err();
        assert_eq!(e3.cause, Cause::Exception("Error".into()));
        for e in [e, e2, e3] {
            let text = format!("{e} {e:?}");
            assert!(!text.contains(secret), "{text}");
        }
    }

    /// S1: promise jobs still running at the deadline give a time limit error
    /// and a rebuilt engine.
    #[test]
    fn pending_jobs_at_deadline_are_time_limit() {
        let s = Solver::from_base_js(FIXTURE_A).unwrap();
        let e = s
            .eval_for_test(r#"Promise.resolve().then(function(){for(;;){}});"ok""#)
            .unwrap_err();
        assert_eq!(e.cause, Cause::TimeLimit(TIME_LIMIT));
        let e = s
            .eval_for_test(r#"function r(){Promise.resolve().then(r)}r();"ok""#)
            .unwrap_err();
        assert_eq!(e.cause, Cause::TimeLimit(TIME_LIMIT));
        assert!(flag_unset(&s, "r"));
        assert_eq!(s.n("ab{c").unwrap(), "Z3cba");
        assert_eq!(s.sig("abcdefghij").unwrap(), "cgfeahbd");
    }

    /// Decision 201 section 4 item 5: with a cache hit, the time from starting
    /// the child to the first `n` result. Reads a real `base.js` named by
    /// `OMNIPLAY_TEST_BASE_JS` (not in the repo). Prints no source or value.
    #[test]
    #[ignore]
    fn real_base_js_cache_hit_to_first_n() {
        let path = std::env::var("OMNIPLAY_TEST_BASE_JS").expect("OMNIPLAY_TEST_BASE_JS");
        let src = std::fs::read_to_string(path).unwrap();
        let dir = temp_cache("real_hit");
        let t = Instant::now();
        let first = Solver::from_base_js_cached(&src, &dir).unwrap();
        println!("miss: preprocess + load: {} ms", t.elapsed().as_millis());
        let want = first.n("abcdefghijklmnop").unwrap();
        drop(first);
        let program = std::fs::read_to_string(dir.join(cache_file_name(&src))).unwrap();
        for _ in 0..3 {
            let t = Instant::now();
            let _e = crate::youtube_jsc_worker::engine_loaded_for_test(&program);
            println!("in-process engine load (no child, no sandbox): {} ms", t.elapsed().as_millis());
            let t = Instant::now();
            let mut w = Worker::spawn(&Config::default()).unwrap();
            let _ = w.exec(json!({"cmd": "mem"}), Duration::from_secs(5));
            let up = t.elapsed();
            let req = with_limits(json!({"cmd": "load", "program": program}), PREP_LIMITS);
            w.exec(req, Duration::from_secs(35)).unwrap();
            println!("child start {} ms, load {} ms (program {} KiB)", up.as_millis(), (t.elapsed() - up).as_millis(), program.len() >> 10);
        }
        for i in 0..5 {
            let t = Instant::now();
            let s = Solver::from_base_js_cached(&src, &dir).unwrap();
            let load = t.elapsed();
            let got = s.n("abcdefghijklmnop").unwrap();
            println!("hit {i}: spawn + load {} ms, first n at {} ms", load.as_millis(), t.elapsed().as_millis());
            assert_eq!(got, want);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
