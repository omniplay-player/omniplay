//! YouTube `base.js` solver: runs the whole player script and the vendored
//! `yt-dlp/ejs` solver in a sandboxed `rquickjs` engine (Y-JSC-EJS, decision
//! 200, REQ-YT-001..004).
//!
//! - The engine is a bare QuickJS runtime and context. QuickJS-libc (`std`,
//!   `os`) is not compiled in, no module loader is set, and no host function is
//!   registered, so the scripts have no file, network, process or timer access
//!   (REQ-YT-001). `base.js` and the solver see only the placeholder objects
//!   the solver itself creates (`window`, `document`, `navigator`,
//!   `location`). They are empty and not connected to anything.
//! - Step 1, preprocessing: the vendored `yt-dlp/ejs` solver
//!   (`vendor/yt-dlp-ejs/`, Unlicense, with MIT and ISC parts) reads the
//!   `base.js` text and returns a program that holds the `n` and signature
//!   entry points. The preprocessing runs with a 30 s time limit and a
//!   512 MiB memory limit. Its result is cached in the user cache directory,
//!   keyed by the SHA-256 of `base.js` (which names the player version and
//!   variant) and the solver version, never in the repo (REQ-YT-004).
//! - Step 2, loading: the program runs in a fresh engine. It runs the top-level
//!   code of `base.js` (the string table, the helper objects), under the same
//!   limits as step 1.
//! - Step 3, calls: every `n` or signature call runs with a 2 s time limit and a
//!   64 MiB memory limit (REQ-YT-003), plus a 256 KiB JavaScript stack limit.
//!   After a time or memory limit error the engine is rebuilt, so the same
//!   [`Solver`] keeps working.
//! - Every failure is a [`ProtocolChanged`] error. The log line and the error
//!   name the step and the cause. For a script exception they keep only the
//!   standard error name (for example `TypeError`), never its message, so
//!   neither `base.js` source nor the `n` and `s` values reach the log.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::path::Path;
use std::rc::Rc;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use regex::Regex;
use rquickjs::context::intrinsic;
use rquickjs::{Context, Ctx, Function, Object, Runtime};
use sha2::{Digest, Sha256};

/// Vendored solver bundle: `meriyah` and `astring`, and the solver itself.
const SOLVER_LIB: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/vendor/yt-dlp-ejs/yt.solver.lib.min.js"
));
const SOLVER_CORE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/vendor/yt-dlp-ejs/yt.solver.core.min.js"
));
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
/// Global name that holds the `{n, sig}` entry points inside the sandbox.
const ENTRY_GLOBAL: &str = "__omniplay_jsc";
/// Global name that carries the program text into the sandbox.
const INPUT_GLOBAL: &str = "__omniplay_input";
/// JavaScript stack limit of the sandbox runtime for calls. QuickJS measures
/// it from the stack position of each call, so a caller needs this much free
/// native stack plus a margin (tests run on a 2 MiB thread).
pub const STACK_LIMIT: usize = 256 << 10;
/// JavaScript stack limit while preprocessing. The parser of the solver
/// recurses deeply on a 1 MiB script. Preprocessing runs on its own thread
/// with [`PREP_THREAD_STACK`].
const PREP_STACK_LIMIT: usize = 32 << 20;
const PREP_THREAD_STACK: usize = 64 << 20;
/// Error names copied into [`Cause::Exception`]. Any other name (a script can
/// set `name` itself) becomes `Error`.
const ERROR_NAMES: &[&str] = &[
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
struct Limits {
    time: Duration,
    memory: usize,
    stack: usize,
}

const PREP_LIMITS: Limits = Limits {
    time: PREP_TIME_LIMIT,
    memory: PREP_MEMORY_LIMIT,
    stack: PREP_STACK_LIMIT,
};
const LOAD_LIMITS: Limits = Limits {
    stack: STACK_LIMIT,
    ..PREP_LIMITS
};
const CALL_LIMITS: Limits = Limits {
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
}

impl fmt::Display for Cause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cause::Exception(m) => write!(f, "script error: {m}"),
            Cause::TimeLimit(d) => write!(f, "time limit {} s exceeded", d.as_secs()),
            Cause::MemoryLimit(m) => write!(f, "memory limit {} MiB exceeded", m >> 20),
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

/// Runs the `n` and signature functions of one `base.js`.
///
/// `Solver` is not `Send` (the QuickJS runtime and the limit state use `Rc`
/// and `RefCell`). Create it and call it on the same thread.
pub struct Solver {
    /// The preprocessed program, kept to rebuild the engine.
    program: String,
    engine: RefCell<Engine>,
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
        let file = cache_dir.map(|d| d.join(cache_file_name(src)));
        if let Some(file) = &file
            && let Ok(program) = std::fs::read_to_string(file)
        {
            match Self::load(program, prep) {
                Ok(s) => return Ok(s),
                Err(_) => eprintln!("youtube_jsc: cache entry unusable, preprocessing again"),
            }
        }
        let program = preprocess(src, prep)
            .map_err(|c| ProtocolChanged::new(Step::Preprocess, c))?;
        let solver = Self::load(program, prep)
            .map_err(|c| ProtocolChanged::new(Step::Load, c))?;
        if let Some(file) = &file
            && let Err(e) = write_cache(file, &solver.program)
        {
            // A cache failure does not stop playback.
            eprintln!("youtube_jsc: cache not written: {:?}", e.kind());
        }
        Ok(solver)
    }

    fn load(program: String, prep: Limits) -> std::result::Result<Solver, Cause> {
        // The program runs on the caller's thread: small JavaScript stack.
        let engine = Engine::loaded(&program, Limits { stack: STACK_LIMIT, ..prep })?;
        Ok(Solver {
            program,
            engine: RefCell::new(engine),
        })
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

    /// Bytes the sandbox runtime holds now (for the log and tests).
    pub fn memory_usage(&self) -> usize {
        self.engine.borrow().rt.memory_usage().malloc_size as usize
    }

    fn call(&self, step: Step, entry: &str, input: &str) -> Result<String> {
        let res = self.engine.borrow().run(|ctx| {
            let jsc: Object = ctx.globals().get(ENTRY_GLOBAL)?;
            let f: Function = jsc.get(entry)?;
            f.call::<_, String>((input,))
        });
        self.finish(step, res)
    }

    /// Converts an engine failure into the error and rebuilds the engine after
    /// a limit error, so the next call starts from a clean runtime.
    fn finish(&self, step: Step, res: std::result::Result<String, Cause>) -> Result<String> {
        match res {
            Ok(v) => Ok(v),
            Err(cause) => {
                if matches!(cause, Cause::TimeLimit(_) | Cause::MemoryLimit(_)) {
                    // The program loaded once already, so a rebuild only fails
                    // if the host itself is out of memory.
                    if let Ok(engine) = Engine::loaded(&self.program, LOAD_LIMITS) {
                        *self.engine.borrow_mut() = engine;
                    }
                }
                Err(ProtocolChanged::new(step, cause))
            }
        }
    }

    /// Test hook: evaluates arbitrary code in this sandbox with the same limits.
    #[cfg(test)]
    fn eval_for_test(&self, code: &str) -> Result<String> {
        let res = self
            .engine
            .borrow()
            .run(|ctx| ctx.eval::<rquickjs::Coerced<String>, _>(code).map(|c| c.0));
        self.finish(Step::Load, res)
    }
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

/// Language intrinsics only, no Performance. Promise stays: without it a
/// dynamic `import()` leaves objects behind and QuickJS aborts when the
/// runtime is freed. Pending jobs are drained after each run. Proxy and typed
/// arrays are there because the player and the solver may use them.
type Intrinsics = (
    intrinsic::Promise,
    intrinsic::Date,
    intrinsic::Eval,
    intrinsic::RegExpCompiler,
    intrinsic::RegExp,
    intrinsic::Json,
    intrinsic::MapSet,
    intrinsic::Proxy,
    intrinsic::TypedArrays,
);

/// Step 1: runs the vendored solver over `src` and returns the program text.
/// Runs on its own thread with a large native stack.
fn preprocess(src: &str, limits: Limits) -> std::result::Result<String, Cause> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(PREP_THREAD_STACK)
            .spawn_scoped(scope, || preprocess_here(src, limits))
            .map_err(|_| Cause::Exception("cannot start thread".into()))?
            .join()
            .unwrap_or_else(|_| Err(Cause::Exception("preprocess thread panicked".into())))
    })
}

fn preprocess_here(src: &str, limits: Limits) -> std::result::Result<String, Cause> {
    let engine = Engine::new(limits)?;
    engine.run(|ctx| {
        ctx.globals().set(INPUT_GLOBAL, src)?;
        ctx.eval::<(), _>(SOLVER_LIB)?;
        // The solver bundle asks for its libraries with `require`.
        ctx.eval::<(), _>(
            r#"function require(name){var r=(lib&&lib.lib)||lib;r=r[name];if(!r)throw new Error("missing library");return r}
            if(typeof structuredClone!=="function")globalThis.structuredClone=function(x){return JSON.parse(JSON.stringify(x))};"#,
        )?;
        ctx.eval::<(), _>(SOLVER_CORE)?;
        let out: String = ctx.eval(format!(
            r#"(function(){{var o=jsc.default({{type:"player",player:{INPUT_GLOBAL},requests:[],output_preprocessed:true}});
            if(typeof o.preprocessed_player!=="string")throw new Error("no program");return o.preprocessed_player}})()"#
        ))?;
        Ok(out)
    })
}

/// One sandboxed QuickJS runtime.
struct Engine {
    rt: Runtime,
    ctx: Context,
    deadline: Rc<Cell<Option<Instant>>>,
    limits: Cell<Limits>,
}

impl Engine {
    fn new(limits: Limits) -> std::result::Result<Engine, Cause> {
        let fail = |m: &str| Cause::Exception(m.into());
        let rt = Runtime::new().map_err(|_| fail("cannot create runtime"))?;
        rt.set_memory_limit(limits.memory);
        rt.set_max_stack_size(limits.stack);
        let deadline: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));
        let d = deadline.clone();
        rt.set_interrupt_handler(Some(Box::new(move || {
            d.get().is_some_and(|t| Instant::now() >= t)
        })));
        let ctx = Context::custom::<Intrinsics>(&rt).map_err(|_| fail("cannot create context"))?;
        Ok(Engine {
            rt,
            ctx,
            deadline,
            limits: Cell::new(limits),
        })
    }

    /// Runs the preprocessed `program` under `load` limits, then switches to
    /// the limits of a call.
    fn loaded(program: &str, load: Limits) -> std::result::Result<Engine, Cause> {
        let engine = Engine::new(load)?;
        engine.run(|ctx| {
            ctx.globals().set(INPUT_GLOBAL, program)?;
            ctx.eval::<(), _>(format!(
                r#"(function(){{var r={{n:null,sig:null}};Function("_result",{INPUT_GLOBAL})(r);
                delete globalThis.{INPUT_GLOBAL};
                if(typeof r.n!=="function"||typeof r.sig!=="function")throw new Error("no entry points");
                globalThis.{ENTRY_GLOBAL}=r}})()"#
            ))
        })?;
        engine.set_limits(CALL_LIMITS);
        Ok(engine)
    }

    fn set_limits(&self, limits: Limits) {
        self.rt.set_memory_limit(limits.memory);
        self.rt.set_max_stack_size(limits.stack);
        self.limits.set(limits);
    }

    /// Runs `f` with the time limit armed and classifies any failure.
    fn run<T>(
        &self,
        f: impl for<'js> FnOnce(&Ctx<'js>) -> rquickjs::Result<T>,
    ) -> std::result::Result<T, Cause> {
        let limits = self.limits.get();
        let limit_at = Instant::now() + limits.time;
        self.deadline.set(Some(limit_at));
        let (res, drained) = self.ctx.with(|ctx| {
            let res = match f(&ctx) {
                Ok(v) => Ok(v),
                Err(rquickjs::Error::Exception) => Err(classify_exception(&ctx)),
                Err(rquickjs::Error::Allocation) => Err(Failure::OutOfMemory),
                Err(_) => Err(Failure::Script("host conversion error")),
            };
            // Settle promise jobs (for example a rejected `import()`) under the
            // same deadline. A failed job does not change the result, but jobs
            // left at the deadline count as a time limit error.
            let drained = loop {
                match ctx.drain_jobs() {
                    Ok(()) => break true,
                    Err(_) if Instant::now() < limit_at => {}
                    Err(_) => break false,
                }
            };
            (res, drained)
        });
        self.deadline.set(None);
        if !drained {
            return Err(Cause::TimeLimit(limits.time));
        }
        res.map_err(|failure| {
            if Instant::now() >= limit_at {
                Cause::TimeLimit(limits.time)
            } else if failure == Failure::OutOfMemory
                || self.rt.memory_usage().malloc_size as usize >= limits.memory
            {
                Cause::MemoryLimit(limits.memory)
            } else {
                match failure {
                    Failure::Script(name) => Cause::Exception(name.to_string()),
                    Failure::OutOfMemory => Cause::MemoryLimit(limits.memory),
                }
            }
        })
    }
}

/// Engine failure before it becomes a [`Cause`]. Holds no script text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failure {
    /// Standard error name or a fixed description.
    Script(&'static str),
    OutOfMemory,
}

/// Takes the pending exception and keeps only its standard error name. The
/// message is read only to detect QuickJS's own "out of memory" error.
fn classify_exception(ctx: &Ctx<'_>) -> Failure {
    let v = ctx.catch();
    let Some(e) = v.as_exception() else {
        return Failure::Script(if v.is_null() || v.is_undefined() {
            "uncatchable exception"
        } else {
            "thrown value is not an Error"
        });
    };
    let name: Option<String> = e.get("name").ok();
    let name = ERROR_NAMES
        .iter()
        .find(|n| name.as_deref() == Some(**n))
        .copied()
        .unwrap_or("Error");
    if name == "InternalError" && e.message().as_deref() == Some("out of memory") {
        return Failure::OutOfMemory;
    }
    Failure::Script(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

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
        assert_eq!(s.n("abc").unwrap(), "abc!");
        assert_eq!(s.sig("abc").unwrap(), "cba");
        assert_eq!(
            Solver::from_base_js(FIXTURE_LIMITS)
                .unwrap()
                .n("abc")
                .unwrap(),
            "abc!"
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
        assert_eq!(s.n("abc").unwrap(), "abc!");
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
        let c = Solver::load("for(;;){}".into(), small).err().unwrap();
        assert_eq!(c, Cause::TimeLimit(small.time));
        let c = Solver::load(
            "var k=[];for(;;)k.push(new Array(100000).fill(0))".into(),
            small,
        )
        .err()
        .unwrap();
        assert_eq!(c, Cause::MemoryLimit(small.memory));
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
            r#"_result.n=function(x){return "cached:"+x};_result.sig=function(x){return x}"#,
        )
        .unwrap();
        let s = Solver::from_base_js_cached(FIXTURE_A, &dir).unwrap();
        assert_eq!(s.n("a").unwrap(), "cached:a");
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
}
