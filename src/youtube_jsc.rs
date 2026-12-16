//! YouTube `base.js` solver: runs the extracted `n` and signature functions in a
//! sandboxed `rquickjs` engine (Y-JSC, REQ-YT-001..004).
//!
//! - The engine is a bare QuickJS runtime and context. QuickJS-libc (`std`, `os`)
//!   is not compiled in, no module loader is set, and no host function is
//!   registered, so the scripts have no file, network, process or timer access
//!   (REQ-YT-001).
//! - `base.js` is never executed as a whole. A small tokenizer finds the
//!   top-level declarations (also inside the player IIFE), locates the `n` and
//!   signature functions, and copies only those declarations and the ones they
//!   reference into the sandbox (REQ-YT-002).
//! - Every evaluation runs with a 2 s time limit (interrupt handler), a
//!   64 MiB memory limit and a 256 KiB JavaScript stack limit (REQ-YT-003).
//!   Deep recursion or nesting stops with a `RangeError` or `SyntaxError`
//!   before the native thread stack runs out. After a time or memory limit
//!   error the engine is rebuilt, so the same [`Solver`] keeps working.
//! - Every failure is a [`ProtocolChanged`] error. The log line and the error
//!   name the step and the cause. For a script exception they keep only the
//!   standard error name (for example `TypeError`), never its message, so
//!   neither `base.js` source nor the `n` and `s` values reach the log.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::rc::Rc;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use regex::Regex;
use rquickjs::context::intrinsic;
use rquickjs::{Context, Ctx, Function, Object, Runtime};

/// Time limit for one evaluation (REQ-YT-003).
pub const TIME_LIMIT: Duration = Duration::from_secs(2);
/// Memory limit of the sandbox runtime (REQ-YT-003).
pub const MEMORY_LIMIT: usize = 64 << 20;
/// Global name that holds the `{n, sig}` entry points inside the sandbox.
const ENTRY_GLOBAL: &str = "__omniplay_jsc";
/// JavaScript stack limit of the sandbox runtime. QuickJS measures it from the
/// stack position of each call, so a caller needs this much free native stack
/// plus a margin (tests run on a 2 MiB thread).
pub const STACK_LIMIT: usize = 256 << 10;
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

/// Step of the solver that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Tokenizing `base.js` and finding the functions.
    Extract,
    /// Loading the extracted declarations into the sandbox.
    Load,
    /// Calling the `n` function.
    N,
    /// Calling the signature function.
    Sig,
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Step::Extract => "extract",
            Step::Load => "load",
            Step::N => "n",
            Step::Sig => "sig",
        })
    }
}

/// Why the step failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    /// `base.js` does not have the expected structure.
    Extract(String),
    /// The script threw an exception or returned a wrong value. Holds only a
    /// fixed text: the standard error name or a short description written by
    /// this module, never the exception message.
    Exception(String),
    /// The evaluation ran longer than [`TIME_LIMIT`].
    TimeLimit,
    /// The runtime used more than [`MEMORY_LIMIT`].
    MemoryLimit,
}

impl fmt::Display for Cause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cause::Extract(m) => write!(f, "extraction failed: {m}"),
            Cause::Exception(m) => write!(f, "script error: {m}"),
            Cause::TimeLimit => write!(f, "time limit {} s exceeded", TIME_LIMIT.as_secs()),
            Cause::MemoryLimit => write!(f, "memory limit {} MiB exceeded", MEMORY_LIMIT >> 20),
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
    program: String,
    engine: RefCell<Engine>,
}

impl Solver {
    /// Extracts the `n` and signature functions and their dependencies from
    /// `src` and loads only them into a new sandbox (REQ-YT-002).
    pub fn from_base_js(src: &str) -> Result<Solver> {
        let program =
            extract(src).map_err(|m| ProtocolChanged::new(Step::Extract, Cause::Extract(m)))?;
        let engine = Engine::new(&program)?;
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
                if matches!(cause, Cause::TimeLimit | Cause::MemoryLimit) {
                    // The program loaded once already, so a rebuild only fails
                    // if the host itself is out of memory.
                    if let Ok(engine) = Engine::new(&self.program) {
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

/// One sandboxed QuickJS runtime with the extracted program loaded.
struct Engine {
    rt: Runtime,
    ctx: Context,
    deadline: Rc<Cell<Option<Instant>>>,
}

impl Engine {
    fn new(program: &str) -> Result<Engine> {
        let fail = |m: &str| ProtocolChanged::new(Step::Load, Cause::Exception(m.into()));
        let rt = Runtime::new().map_err(|_| fail("cannot create runtime"))?;
        rt.set_memory_limit(MEMORY_LIMIT);
        rt.set_max_stack_size(STACK_LIMIT);
        let deadline: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));
        let d = deadline.clone();
        rt.set_interrupt_handler(Some(Box::new(move || {
            d.get().is_some_and(|t| Instant::now() >= t)
        })));
        // Language intrinsics only, no Performance. Promise stays: without it
        // a dynamic `import()` leaves objects behind and QuickJS aborts when
        // the runtime is freed. Pending jobs are drained after each run.
        type Intrinsics = (
            intrinsic::Promise,
            intrinsic::Date,
            intrinsic::Eval,
            intrinsic::RegExpCompiler,
            intrinsic::RegExp,
            intrinsic::Json,
            intrinsic::MapSet,
        );
        let ctx = Context::custom::<Intrinsics>(&rt).map_err(|_| fail("cannot create context"))?;
        let engine = Engine { rt, ctx, deadline };
        engine
            .run(|ctx| ctx.eval::<(), _>(program))
            .map_err(|cause| ProtocolChanged::new(Step::Load, cause))?;
        Ok(engine)
    }

    /// Runs `f` with the time limit armed and classifies any failure.
    fn run<T>(
        &self,
        f: impl for<'js> FnOnce(&Ctx<'js>) -> rquickjs::Result<T>,
    ) -> std::result::Result<T, Cause> {
        let limit_at = Instant::now() + TIME_LIMIT;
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
            return Err(Cause::TimeLimit);
        }
        res.map_err(|failure| {
            if Instant::now() >= limit_at {
                Cause::TimeLimit
            } else if failure == Failure::OutOfMemory
                || self.rt.memory_usage().malloc_size as usize >= MEMORY_LIMIT
            {
                Cause::MemoryLimit
            } else {
                match failure {
                    Failure::Script(name) => Cause::Exception(name.to_string()),
                    Failure::OutOfMemory => Cause::MemoryLimit,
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

// ---------------------------------------------------------------------------
// Extraction
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Ident,
    Punct,
    Str,
    Template,
    Regex,
    Num,
}

#[derive(Debug, Clone, Copy)]
struct Tok {
    kind: Kind,
    start: usize,
    end: usize,
}

/// Multi-character punctuators, longest first.
const PUNCTS: &[&str] = &[
    ">>>=", "...", "===", "!==", "**=", "<<=", ">>=", ">>>", "&&=", "||=", "??=", "=>", "==", "!=",
    "<=", ">=", "&&", "||", "??", "?.", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=",
    "**", "<<", ">>",
];

/// Keywords after which a `/` starts a regular expression.
const REGEX_AFTER_KW: &[&str] = &[
    "return",
    "typeof",
    "instanceof",
    "in",
    "of",
    "new",
    "delete",
    "void",
    "throw",
    "case",
    "do",
    "else",
    "yield",
    "await",
];

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b == b'$' || b >= 0x80 || b == b'\\'
}

fn is_ident_char(b: u8) -> bool {
    is_ident_start(b) || b.is_ascii_digit()
}

/// Splits JavaScript source into tokens. Comments and whitespace are dropped.
/// Template literal parts become `Template` tokens; the `${ }` delimiters are
/// not emitted, so braces stay balanced.
fn tokenize(src: &str) -> std::result::Result<Vec<Tok>, String> {
    let b = src.as_bytes();
    let n = b.len();
    let mut toks: Vec<Tok> = Vec::new();
    // Brace depth at each open `${`, innermost last.
    let mut tpl_stack: Vec<usize> = Vec::new();
    let mut braces = 0usize;
    let mut i = 0usize;

    // Scans template text from `i` (after "`" or "}") to the closing "`" or "${".
    let scan_template = |mut i: usize| -> std::result::Result<(usize, bool), String> {
        while i < n {
            match b[i] {
                b'\\' => i += 2,
                b'`' => return Ok((i + 1, false)),
                b'$' if i + 1 < n && b[i + 1] == b'{' => return Ok((i + 2, true)),
                _ => i += 1,
            }
        }
        Err("unterminated template literal".into())
    };

    while i < n {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c == b'/' && i + 1 < n && b[i + 1] == b'/' {
            while i < n && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c == b'/' && i + 1 < n && b[i + 1] == b'*' {
            match src[i + 2..].find("*/") {
                Some(p) => i = i + 2 + p + 2,
                None => return Err("unterminated comment".into()),
            }
            continue;
        }
        let start = i;
        if is_ident_start(c) {
            while i < n && is_ident_char(b[i]) {
                i += 1;
            }
            toks.push(Tok {
                kind: Kind::Ident,
                start,
                end: i,
            });
            continue;
        }
        if c.is_ascii_digit() || (c == b'.' && i + 1 < n && b[i + 1].is_ascii_digit()) {
            while i < n && (b[i].is_ascii_alphanumeric() || b[i] == b'.' || b[i] == b'_') {
                i += 1;
            }
            toks.push(Tok {
                kind: Kind::Num,
                start,
                end: i,
            });
            continue;
        }
        if c == b'"' || c == b'\'' {
            i += 1;
            while i < n && b[i] != c {
                if b[i] == b'\\' {
                    i += 1;
                } else if b[i] == b'\n' {
                    return Err("unterminated string".into());
                }
                i += 1;
            }
            if i >= n {
                return Err("unterminated string".into());
            }
            i += 1;
            toks.push(Tok {
                kind: Kind::Str,
                start,
                end: i,
            });
            continue;
        }
        if c == b'`' {
            let (end, open) = scan_template(i + 1)?;
            if open {
                tpl_stack.push(braces);
            }
            i = end;
            toks.push(Tok {
                kind: Kind::Template,
                start,
                end: i,
            });
            continue;
        }
        if c == b'}' && tpl_stack.last() == Some(&braces) {
            tpl_stack.pop();
            let (end, open) = scan_template(i + 1)?;
            if open {
                tpl_stack.push(braces);
            }
            i = end;
            toks.push(Tok {
                kind: Kind::Template,
                start,
                end: i,
            });
            continue;
        }
        if c == b'/' && regex_allowed(src, toks.last()) {
            i += 1;
            let mut class = false;
            loop {
                if i >= n || b[i] == b'\n' {
                    return Err("unterminated regular expression".into());
                }
                match b[i] {
                    b'\\' => i += 1,
                    b'[' => class = true,
                    b']' => class = false,
                    b'/' if !class => break,
                    _ => {}
                }
                i += 1;
            }
            i += 1;
            while i < n && is_ident_char(b[i]) {
                i += 1;
            }
            toks.push(Tok {
                kind: Kind::Regex,
                start,
                end: i,
            });
            continue;
        }
        let len = PUNCTS
            .iter()
            .find(|p| src[i..].starts_with(**p))
            .map_or(1, |p| p.len());
        match c {
            b'{' => braces += 1,
            b'}' => braces = braces.saturating_sub(1),
            _ => {}
        }
        i += len;
        toks.push(Tok {
            kind: Kind::Punct,
            start,
            end: i,
        });
    }
    if !tpl_stack.is_empty() {
        return Err("unterminated template literal".into());
    }
    Ok(toks)
}

fn regex_allowed(src: &str, prev: Option<&Tok>) -> bool {
    match prev {
        None => true,
        Some(t) => match t.kind {
            Kind::Punct => !matches!(&src[t.start..t.end], ")" | "]" | "}"),
            Kind::Ident => REGEX_AFTER_KW.contains(&&src[t.start..t.end]),
            _ => false,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeclKind {
    /// `var|let|const name = init` declarator, or `name = init` statement.
    Var,
    /// `function name(...) {...}` declaration.
    Func,
}

/// One top-level declaration: tokens `first..last` (inclusive).
#[derive(Debug, Clone, Copy)]
struct Decl {
    kind: DeclKind,
    first: usize,
    last: usize,
}

struct Parsed<'a> {
    src: &'a str,
    toks: Vec<Tok>,
    decls: HashMap<&'a str, Vec<Decl>>,
}

impl<'a> Parsed<'a> {
    fn text(&self, i: usize) -> &'a str {
        let t = self.toks[i];
        &self.src[t.start..t.end]
    }

    fn is(&self, i: usize, s: &str) -> bool {
        i < self.toks.len()
            && self.text(i) == s
            && matches!(self.toks[i].kind, Kind::Punct | Kind::Ident)
    }

    fn kind_is(&self, i: usize, k: Kind) -> bool {
        self.toks.get(i).is_some_and(|t| t.kind == k)
    }

    fn is_open(&self, i: usize) -> bool {
        self.toks[i].kind == Kind::Punct && matches!(self.text(i), "(" | "[" | "{")
    }

    fn is_close(&self, i: usize) -> bool {
        self.toks[i].kind == Kind::Punct && matches!(self.text(i), ")" | "]" | "}")
    }

    /// Index of the bracket that closes the one at `open`.
    fn matching(&self, open: usize) -> Option<usize> {
        let mut depth = 0usize;
        for i in open..self.toks.len() {
            if self.is_open(i) {
                depth += 1;
            } else if self.is_close(i) {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
        }
        None
    }

    /// End (exclusive) of an initializer that starts at `i`: the first `,` or
    /// `;` at depth 0, or the bracket that closes the enclosing scope.
    fn expr_end(&self, mut i: usize, end: usize) -> usize {
        let mut depth = 0usize;
        while i < end {
            if self.is_open(i) {
                depth += 1;
            } else if self.is_close(i) {
                if depth == 0 {
                    break;
                }
                depth -= 1;
            } else if depth == 0 && (self.is(i, ",") || self.is(i, ";")) {
                break;
            }
            i += 1;
        }
        i
    }

    fn at_statement_start(&self, i: usize) -> bool {
        i == 0
            || matches!(self.text(i - 1), ";" | "{" | "}" | ",")
                && self.toks[i - 1].kind == Kind::Punct
    }

    fn add(&mut self, name_tok: usize, d: Decl) {
        let name = self.text(name_tok);
        self.decls.entry(name).or_default().push(d);
    }

    /// Records the declarations in tokens `start..end` (one function body or
    /// the file). Bodies of `(function(...){...})` at this level are scanned
    /// too, because the player code sits in such an IIFE.
    fn scan_scope(&mut self, start: usize, end: usize) {
        let mut i = start;
        let mut depth = 0usize;
        while i < end {
            if depth == 0 {
                let t = self.text(i);
                let ident = self.toks[i].kind == Kind::Ident;
                if ident && matches!(t, "var" | "let" | "const") {
                    i = self.scan_var(i + 1, end);
                    continue;
                }
                if ident
                    && t == "function"
                    && self.at_statement_start(i)
                    && self.kind_is(i + 1, Kind::Ident)
                    && let Some((_, close)) = self.func_body(i + 2)
                {
                    self.add(
                        i + 1,
                        Decl {
                            kind: DeclKind::Func,
                            first: i,
                            last: close,
                        },
                    );
                    i = close + 1;
                    continue;
                }
                if ident && !is_keyword(t) && self.at_statement_start(i) && self.is(i + 1, "=") {
                    let e = self.expr_end(i + 2, end);
                    if e > i + 2 {
                        self.add(
                            i,
                            Decl {
                                kind: DeclKind::Var,
                                first: i,
                                last: e - 1,
                            },
                        );
                    }
                    i = e;
                    continue;
                }
                if self.is(i, "(") && self.is(i + 1, "function") {
                    let name_skip = usize::from(self.kind_is(i + 2, Kind::Ident));
                    if let Some((open, close)) = self.func_body(i + 2 + name_skip) {
                        self.scan_scope(open + 1, close);
                        // The `(` stays open; its `)` closes it below.
                        depth += 1;
                        i = close + 1;
                        continue;
                    }
                }
            }
            if self.is_open(i) {
                depth += 1;
            } else if self.is_close(i) {
                if depth == 0 {
                    return;
                }
                depth -= 1;
            }
            i += 1;
        }
    }

    /// Parses `name = init, name2, ...` after `var`. Returns the next index.
    fn scan_var(&mut self, mut i: usize, end: usize) -> usize {
        loop {
            if i >= end || self.toks[i].kind != Kind::Ident {
                // Destructuring or broken input: skip the statement.
                let e = self.expr_end(i, end);
                return if e < end && self.is(e, ";") { e + 1 } else { e };
            }
            let name = i;
            let last = if self.is(i + 1, "=") {
                self.expr_end(i + 2, end) - 1
            } else {
                i
            };
            self.add(
                name,
                Decl {
                    kind: DeclKind::Var,
                    first: name,
                    last,
                },
            );
            i = last + 1;
            if i < end && self.is(i, ",") {
                i += 1;
                continue;
            }
            if i < end && self.is(i, ";") {
                i += 1;
            }
            return i;
        }
    }

    /// For tokens `( params ) { body }` starting at `paren`, returns the
    /// indexes of the body `{` and `}`.
    fn func_body(&self, paren: usize) -> Option<(usize, usize)> {
        if !self.is(paren, "(") {
            return None;
        }
        let close = self.matching(paren)?;
        let open = close + 1;
        if !self.is(open, "{") {
            return None;
        }
        Some((open, self.matching(open)?))
    }

    /// Parameter names and body range of a declaration whose value is a
    /// plain function.
    fn func_of(&self, d: &Decl) -> Option<(Vec<&'a str>, usize, usize)> {
        let kw = match d.kind {
            DeclKind::Func => d.first,
            DeclKind::Var if self.is(d.first + 1, "=") && self.is(d.first + 2, "function") => {
                d.first + 2
            }
            DeclKind::Var => return None,
        };
        let paren = if self.kind_is(kw + 1, Kind::Ident) {
            kw + 2
        } else {
            kw + 1
        };
        let (open, close) = self.func_body(paren)?;
        let params = (paren + 1..open - 1)
            .filter(|&i| self.toks[i].kind == Kind::Ident)
            .map(|i| self.text(i))
            .collect();
        Some((params, open + 1, close))
    }

    /// True if tokens from `i` are exactly `seq` (string tokens compared with
    /// their quotes stripped and prefixed by `"`).
    fn seq_at(&self, i: usize, seq: &[&str]) -> bool {
        seq.iter().enumerate().all(|(k, want)| {
            let j = i + k;
            j < self.toks.len()
                && match self.toks[j].kind {
                    Kind::Str => want
                        .strip_prefix('"')
                        .is_some_and(|w| str_value(self.text(j)) == w),
                    _ => self.text(j) == *want,
                }
        })
    }

    /// Classic signature function: `function(a){a=a.split("");...;return a.join("")}`.
    fn find_sig_by_shape(&self) -> Option<&'a str> {
        let mut found: Vec<(&'a str, usize)> = Vec::new();
        for (name, list) in &self.decls {
            for d in list {
                let Some((params, b0, b1)) = self.func_of(d) else {
                    continue;
                };
                let [p] = params[..] else { continue };
                let head = [p, "=", p, ".", "split", "(", "\"", ")"];
                let tail = ["return", p, ".", "join", "(", "\"", ")"];
                if self.seq_at(b0, &head) && (b0..b1).any(|i| self.seq_at(i, &tail)) {
                    found.push((name, d.first));
                }
            }
        }
        found.sort_by_key(|f| f.1);
        found.first().map(|f| f.0)
    }

    /// `n` function by its error-marker strings.
    fn find_n_by_marker(&self) -> Option<&'a str> {
        let mut found: Vec<(&'a str, usize)> = Vec::new();
        for (name, list) in &self.decls {
            for d in list {
                let Some((params, b0, b1)) = self.func_of(d) else {
                    continue;
                };
                if params.len() != 1 {
                    continue;
                }
                let marked = (b0..b1).any(|i| {
                    self.toks[i].kind == Kind::Str && {
                        let v = str_value(self.text(i));
                        v.starts_with("enhanced_except_") || v.contains("_w8_")
                    }
                });
                if marked {
                    found.push((name, d.first));
                }
            }
        }
        found.sort_by_key(|f| f.1);
        found.first().map(|f| f.0)
    }

    /// Declarations reachable from `roots`, in source order, as program text.
    fn closure(&self, roots: &[&'a str]) -> String {
        let mut seen: HashSet<&'a str> = HashSet::new();
        let mut queue: Vec<&'a str> = roots.to_vec();
        let mut picked: Vec<Decl> = Vec::new();
        while let Some(name) = queue.pop() {
            if !seen.insert(name) {
                continue;
            }
            let Some(list) = self.decls.get(name) else {
                continue;
            };
            for d in list {
                picked.push(*d);
                for i in d.first..=d.last {
                    let after_dot = i > 0 && matches!(self.text(i - 1), "." | "?.");
                    if self.toks[i].kind == Kind::Ident && !after_dot {
                        let id = self.text(i);
                        if !seen.contains(id) && self.decls.contains_key(id) {
                            queue.push(id);
                        }
                    }
                }
            }
        }
        picked.sort_by_key(|d| d.first);
        picked.dedup_by_key(|d| d.first);
        let mut out = String::new();
        for d in picked {
            let text = &self.src[self.toks[d.first].start..self.toks[d.last].end];
            match d.kind {
                DeclKind::Func => out.push_str(text),
                DeclKind::Var => {
                    out.push_str("var ");
                    out.push_str(text);
                    out.push(';');
                }
            }
            out.push('\n');
        }
        out
    }
}

fn is_keyword(s: &str) -> bool {
    matches!(
        s,
        "var"
            | "let"
            | "const"
            | "function"
            | "return"
            | "if"
            | "else"
            | "for"
            | "while"
            | "do"
            | "switch"
            | "case"
            | "break"
            | "continue"
            | "new"
            | "delete"
            | "typeof"
            | "void"
            | "throw"
            | "try"
            | "catch"
            | "finally"
            | "this"
            | "in"
            | "of"
            | "instanceof"
            | "class"
            | "yield"
            | "await"
            | "with"
            | "default"
            | "null"
            | "true"
            | "false"
            | "undefined"
    )
}

/// Value of a simple string literal token (escapes are kept as written).
fn str_value(tok: &str) -> &str {
    &tok[1..tok.len() - 1]
}

static N_CALL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"\.get\("n"\)\)&&\(([A-Za-z0-9_$]+)=([A-Za-z0-9_$]+)(?:\[(\d+)\])?\(([A-Za-z0-9_$]+)\)"#,
    )
    .unwrap()
});
static SIG_CALL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"([A-Za-z0-9_$]+)&&\(([A-Za-z0-9_$]+)=([A-Za-z0-9_$]{2,})\(decodeURIComponent\(([A-Za-z0-9_$]+)\)\)"#)
        .unwrap()
});

/// Builds the sandbox program: the needed declarations wrapped in a function
/// scope, plus the `n` and `sig` entry points.
fn extract(src: &str) -> std::result::Result<String, String> {
    let toks = tokenize(src)?;
    let len = toks.len();
    let mut p = Parsed {
        src,
        toks,
        decls: HashMap::new(),
    };
    p.scan_scope(0, len);
    if p.decls.is_empty() {
        return Err("no top-level declarations".into());
    }

    // `n`: the call site `(b=a.get("n"))&&(b=NAME[IDX](b)`, else the marker strings.
    let (n_root, n_entry) = match N_CALL.captures(src) {
        Some(c) if c[1] == c[4] => {
            let name = c.get(2).unwrap().as_str();
            let entry = match c.get(3) {
                Some(idx) => format!("{name}[{}]", idx.as_str()),
                None => name.to_string(),
            };
            (name, entry)
        }
        _ => {
            let name = p.find_n_by_marker().ok_or("n function not found")?;
            (name, name.to_string())
        }
    };
    // Signature: the split/join shape, else the decodeURIComponent call site.
    let sig_root = match p.find_sig_by_shape() {
        Some(name) => name,
        None => SIG_CALL
            .captures_iter(src)
            .find(|c| c[1] == c[2] && c[2] == c[4])
            .map(|c| c.get(3).unwrap().as_str())
            .ok_or("signature function not found")?,
    };
    for root in [n_root, sig_root] {
        if !p.decls.contains_key(root) {
            return Err("referenced function has no declaration".into());
        }
    }

    let body = p.closure(&[n_root, sig_root]);
    Ok(format!(
        "(function(){{\n{body}globalThis.{ENTRY_GLOBAL}={{n:function(x){{return ({n_entry})(x)}},sig:function(x){{return ({sig_root})(x)}}}};\n}})();\n"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    const FIXTURE_A: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/youtube/synthetic_a_base.js"
    ));
    const FIXTURE_B: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/youtube/synthetic_b_base.js"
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
        for g in [
            "require",
            "std",
            "os",
            "fetch",
            "XMLHttpRequest",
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

    /// REQ-YT-002, fixture A: IIFE, `n` is an array member, helper object.
    #[test]
    fn fixture_a_runs_only_extracted_functions() {
        let s = Solver::from_base_js(FIXTURE_A).unwrap();
        assert_eq!(s.n("ab{c").unwrap(), "Z3cba");
        assert_eq!(s.n("}{").unwrap(), "brace");
        assert_eq!(s.sig("abcdefghij").unwrap(), "cgfeahbd");
        for flag in ["__fx_top_ran", "__fx_iife_ran", "__fx_unrelated_ran"] {
            assert!(flag_unset(&s, flag), "{flag} is set");
        }
    }

    /// REQ-YT-002, fixture B: no IIFE, function declarations, `n` through an
    /// alias, signature found from its `decodeURIComponent` call site.
    #[test]
    fn fixture_b_runs_only_extracted_functions() {
        let s = Solver::from_base_js(FIXTURE_B).unwrap();
        assert_eq!(s.n("abc").unwrap(), "Aabcx");
        assert_eq!(s.sig("abcdef").unwrap(), "CDEFAB");
        for flag in ["__fx_top_ran", "__fx_b_ran", "__fx_player_ran"] {
            assert!(flag_unset(&s, flag), "{flag} is set");
        }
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
                cause: Cause::TimeLimit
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
                cause: Cause::MemoryLimit
            }
        );
        assert!(e.to_string().contains("memory limit"));
        let e = s.n("alloc").unwrap_err();
        assert_eq!(e.cause, Cause::MemoryLimit);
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
        assert_eq!(Solver::signature_timestamp(FIXTURE_B), Some(19876));
        assert_eq!(Solver::signature_timestamp("var a={sts:12}"), None);
    }

    #[test]
    fn failures_are_protocol_changed() {
        let e = Solver::from_base_js("var a=1;b=2;").err().unwrap();
        assert_eq!(e.step, Step::Extract);
        assert!(matches!(e.cause, Cause::Extract(_)));
        let e = Solver::from_base_js("var a=\"unterminated").err().unwrap();
        assert_eq!(e.step, Step::Extract);

        // Throws at call time.
        let src = r#"var N=function(a){throw new TypeError("bad n")};
            var S=function(a){a=a.split("");return a.join("")};
            function p(a,b){(b=a.get("n"))&&(b=N(b))}"#;
        let s = Solver::from_base_js(src).unwrap();
        let e = s.n("x").unwrap_err();
        assert_eq!(e.step, Step::N);
        assert_eq!(e.cause, Cause::Exception("TypeError".into()));
        assert_eq!(s.sig("xy").unwrap(), "xy");

        // A dependency that is missing fails at call time.
        let src = r#"var N=function(a){return Missing(a)};
            var S=function(a){a=a.split("");return a.join("")};
            function p(a,b){(b=a.get("n"))&&(b=N(b))}"#;
        let e = Solver::from_base_js(src).unwrap().n("x").unwrap_err();
        assert!(
            matches!(e.cause, Cause::Exception(ref m) if m.starts_with("ReferenceError")),
            "{e}"
        );

        // Error marker from the n function.
        let src = r#"var N=function(a){return "enhanced_except_x"+a};
            var S=function(a){a=a.split("");return a.join("")};"#;
        let e = Solver::from_base_js(src).unwrap().n("x").unwrap_err();
        assert_eq!(e.step, Step::N);
        assert_eq!(ProtocolChanged::USER_MESSAGE, "服務協定改變");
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

    /// R2: the error text keeps only the error name, not the message that
    /// contains the input value.
    #[test]
    fn error_text_does_not_contain_input() {
        let src = r#"var N=function(a){throw new Error("bad n "+a)};
            var S=function(a){a=a.split("");JSON.parse(a.join(""));return a.join("")};
            function p(a,b){(b=a.get("n"))&&(b=N(b))}"#;
        let s = Solver::from_base_js(src).unwrap();
        let secret = "Qx7secretInput";
        let e = s.n(secret).unwrap_err();
        assert_eq!(e.cause, Cause::Exception("Error".into()));
        let e2 = s.sig(&format!("{{{secret}")).unwrap_err();
        assert_eq!(e2.cause, Cause::Exception("SyntaxError".into()));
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
        assert_eq!(e.cause, Cause::TimeLimit);
        let e = s
            .eval_for_test(r#"function r(){Promise.resolve().then(r)}r();"ok""#)
            .unwrap_err();
        assert_eq!(e.cause, Cause::TimeLimit);
        assert!(flag_unset(&s, "r"));
        assert_eq!(s.n("ab{c").unwrap(), "Z3cba");
        assert_eq!(s.sig("abcdefghij").unwrap(), "cgfeahbd");
    }

    /// Truncated or broken input returns an error and never panics.
    #[test]
    fn extract_survives_truncated_input() {
        for src in [FIXTURE_A, FIXTURE_B, FIXTURE_LIMITS] {
            for k in (0..src.len()).filter(|k| src.is_char_boundary(*k)) {
                let _ = extract(&src[..k]);
            }
        }
    }

    #[test]
    fn tokenizer_handles_regex_template_and_comments() {
        let src = "var a=/[}{]\\//g,b=`x${ {k:1}.k }y`,c=10/2/1;/* } */// }\nvar d='}';";
        let toks = tokenize(src).unwrap();
        let kinds: Vec<Kind> = toks.iter().map(|t| t.kind).collect();
        assert!(kinds.contains(&Kind::Regex));
        assert_eq!(kinds.iter().filter(|k| **k == Kind::Template).count(), 2);
        let len = toks.len();
        let mut p = Parsed {
            src,
            toks,
            decls: HashMap::new(),
        };
        p.scan_scope(0, len);
        let mut names: Vec<&str> = p.decls.keys().copied().collect();
        names.sort();
        assert_eq!(names, ["a", "b", "c", "d"]);
    }
}
