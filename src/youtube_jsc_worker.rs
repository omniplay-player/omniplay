//! Child process of the YouTube solver (Y-JSC-ISOLATE, decision 201): the
//! `rquickjs` engine and the vendored `yt-dlp/ejs` solver run here, never in the
//! player process (REQ-YT-001). The hidden command `omniplay jsc-worker` runs
//! [`run`]. The parent side is `crate::youtube_jsc`.
//!
//! - On Linux [`run`] enters the sandbox (`platform::linux_sandbox`) before it
//!   reads the first input line. A failed sandbox step ends the process with
//!   exit code 1; there is no path that goes on without the sandbox.
//! - Transport: one JSON object per line on stdin and stdout, at most 8 MiB per
//!   line. The worker reads no file and writes only to stdout and stderr.
//!   Requests: `prep` (`base.js` text in, preprocessed program out), `load`
//!   (program in, engine ready), `call` (entry name and argument in, result
//!   out). Replies: `{"ok": "<text>"}` or `{"err": {...}}`.
//! - An error reply holds the step cause only: a standard error name or a fixed
//!   text, a time limit or a memory limit. It never holds script text, `n` or
//!   signature values.

use std::cell::Cell;
use std::io::{BufRead, Read, Write};
use std::rc::Rc;
use std::time::{Duration, Instant};

use rquickjs::context::intrinsic;
use rquickjs::{Context, Ctx, Function, Object, Runtime};
use serde_json::{Value, json};

use crate::youtube_jsc::{
    Cause, ERROR_NAMES, ENTRY_GLOBAL, INPUT_GLOBAL, Limits, MAX_LINE, PREP_THREAD_STACK,
};

/// Vendored solver bundle: `meriyah` and `astring`, and the solver itself.
pub(crate) const SOLVER_LIB: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/vendor/yt-dlp-ejs/yt.solver.lib.min.js"
));
pub(crate) const SOLVER_CORE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/vendor/yt-dlp-ejs/yt.solver.core.min.js"
));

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
        engine.set_limits(crate::youtube_jsc::CALL_LIMITS);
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


/// Loaded program and its engine.
struct State {
    program: String,
    load: Limits,
    engine: Engine,
}

/// Wire form of a failure (no script text).
fn cause_json(c: &Cause) -> Value {
    match c {
        Cause::Exception(m) => json!({"t": "exc", "m": m}),
        Cause::TimeLimit(d) => json!({"t": "time", "ms": d.as_millis() as u64}),
        Cause::MemoryLimit(b) => json!({"t": "mem", "b": *b as u64}),
        Cause::Worker(m) => json!({"t": "exc", "m": m}),
    }
}

fn limits_of(req: &Value) -> Option<Limits> {
    Some(Limits {
        time: Duration::from_millis(req.get("time_ms")?.as_u64()?),
        memory: req.get("mem")?.as_u64()? as usize,
        stack: req.get("stack")?.as_u64()? as usize,
    })
}

/// Rebuilds the engine after a limit error, so the next call starts clean.
fn finish(state: &mut State, res: Result<String, Cause>) -> Result<String, Cause> {
    if matches!(res, Err(Cause::TimeLimit(_) | Cause::MemoryLimit(_)))
        && let Ok(engine) = Engine::loaded(&state.program, state.load)
    {
        state.engine = engine;
    }
    res
}

fn handle(req: &Value, state: &mut Option<State>) -> Result<String, Cause> {
    let bad = |m: &str| Cause::Exception(m.into());
    let cmd = req.get("cmd").and_then(Value::as_str).ok_or_else(|| bad("bad request"))?;
    match cmd {
        "prep" => {
            let src = req.get("src").and_then(Value::as_str).ok_or_else(|| bad("bad request"))?;
            let limits = limits_of(req).ok_or_else(|| bad("bad request"))?;
            preprocess(src, limits)
        }
        "load" => {
            let program = req.get("program").and_then(Value::as_str).ok_or_else(|| bad("bad request"))?;
            let limits = limits_of(req).ok_or_else(|| bad("bad request"))?;
            // The program runs on this thread: small JavaScript stack.
            let load = Limits { stack: crate::youtube_jsc::STACK_LIMIT, ..limits };
            *state = None;
            let engine = Engine::loaded(program, load)?;
            *state = Some(State { program: program.to_string(), load, engine });
            Ok(String::new())
        }
        "call" => {
            let entry = req.get("entry").and_then(Value::as_str).ok_or_else(|| bad("bad request"))?;
            let input = req.get("input").and_then(Value::as_str).ok_or_else(|| bad("bad request"))?;
            if !matches!(entry, "n" | "sig") {
                return Err(bad("bad request"));
            }
            let st = state.as_mut().ok_or_else(|| bad("not loaded"))?;
            let res = st.engine.run(|ctx| {
                let jsc: Object = ctx.globals().get(ENTRY_GLOBAL)?;
                let f: Function = jsc.get(entry)?;
                f.call::<_, String>((input,))
            });
            finish(st, res)
        }
        "mem" => {
            let st = state.as_ref().ok_or_else(|| bad("not loaded"))?;
            Ok(st.engine.rt.memory_usage().malloc_size.to_string())
        }
        #[cfg(test)]
        "eval" => {
            let code = req.get("code").and_then(Value::as_str).ok_or_else(|| bad("bad request"))?;
            let st = state.as_mut().ok_or_else(|| bad("not loaded"))?;
            let res = st
                .engine
                .run(|ctx| ctx.eval::<rquickjs::Coerced<String>, _>(code).map(|c| c.0));
            finish(st, res)
        }
        _ => Err(bad("bad request")),
    }
}

/// Main loop of the worker: sandbox first, then the request loop until stdin
/// closes. Returns the exit code.
pub fn run() -> i32 {
    #[cfg(target_os = "linux")]
    if let Err(step) = crate::platform::linux_sandbox::enter() {
        eprintln!("jsc-worker: sandbox step failed: {step}");
        return 1;
    }
    serve(&mut std::io::stdin().lock(), &mut std::io::stdout().lock())
}

fn serve(input: &mut impl BufRead, out: &mut impl Write) -> i32 {
    let mut state: Option<State> = None;
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match input.by_ref().take(MAX_LINE as u64 + 1).read_until(b'\n', &mut buf) {
            Ok(0) => return 0,
            Ok(_) if buf.last() != Some(&b'\n') => {
                eprintln!("jsc-worker: request line too long or cut");
                return 1;
            }
            Ok(_) => {}
            Err(_) => return 1,
        }
        let reply = match serde_json::from_slice::<Value>(&buf) {
            Ok(req) => match handle(&req, &mut state) {
                Ok(text) => json!({"ok": text}),
                Err(c) => json!({"err": cause_json(&c)}),
            },
            Err(_) => json!({"err": {"t": "exc", "m": "bad request"}}),
        };
        let mut line = reply.to_string();
        line.push('\n');
        if out.write_all(line.as_bytes()).and_then(|_| out.flush()).is_err() {
            return 1;
        }
    }
}

/// Test hook for the load time: the engine alone, in this process.
#[cfg(test)]
pub(crate) fn engine_loaded_for_test(program: &str) -> bool {
    Engine::loaded(program, Limits { stack: crate::youtube_jsc::STACK_LIMIT, ..crate::youtube_jsc::PREP_LIMITS }).is_ok()
}
