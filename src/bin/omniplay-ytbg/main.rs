//! omniplay-ytbg: YouTube PO token helper (Y-BGPROTO, REQ-YT-021, 026, 027, lead decision 72 L2 option A).
//!
//! Loads the real YouTube page in WebKitGTK and asks the page's own `WebPoClient` for a PO token.
//! - stdin: 1 JSON line `{"cookies":[...], "content_bindings":["<video id>", ...]}`.
//! - stdout: 1 JSON line `{"po_tokens":[{"content_binding":..., "po_token":...}, ...],
//!   "ttl_s":..., "innertube_context":{...}, "user_agent":"...", "player_js_url":"/s/player/..."}`
//!   or `{"error":"<kind>"}`. Nothing else is written to stdout.
//! - `--client-info`: loads `www.youtube.com` once, no stdin, no cookie. Prints one line
//!   `{"user_agent":"...","client_version":"...","visitor_data":"..."}` (the page's `ytcfg`
//!   `INNERTUBE_CONTEXT_CLIENT_VERSION` and `VISITOR_DATA`; a key is left out when the page has
//!   none; the visitor data is never logged) or
//!   `{"error":"<kind>"}` (Y-CLIENT-INFO, REQ-YT-020).
//! - `--user-agent`: prints the engine's default User-Agent and exits. It reads no stdin, makes
//!   no network request, reads no cookie and writes no file (REQ-YT-047).
//!
//! Engine settings: media and MediaSource off, media needs a user gesture, ephemeral
//! website data, the engine's own User-Agent (not changed), all permission requests denied.
//! No browser-environment emulation is injected; the page's BotGuard code runs unchanged.
//! The view is never added to a window, so nothing appears on any display.
//! stderr logs carry cookie names and count, token length and `ttl_s`, never values.

use std::cell::Cell;
use std::io::{BufRead, Read};
use std::rc::Rc;

use javascriptcore::ValueExt;
use serde_json::{Value, json};
use webkit2gtk::glib;
use webkit2gtk::glib::prelude::ToVariant;
use webkit2gtk::{
    CookieManagerExt, LoadEvent, NetworkError, PermissionRequestExt, Settings, SettingsExt, WebContext, WebView, WebViewExt,
    WebsiteDataManager, WebsiteDataManagerExt,
};

const DEFAULT_URL: &str = "https://www.youtube.com";
/// The helper stops itself before the player's 30 s limit.
const SELF_LIMIT_S: u32 = 25;
/// `mws` does not report a lifetime. 6 h is the token cache time of bgutil-ytdlp-pot-provider
/// (research-free 2.3); the real value is measured in T3. Tokens are minted per playback anyway.
const TTL_S: u64 = 21600;
const MAX_INPUT: u64 = 1 << 20;
/// After "Load request cancelled" the helper waits this long for the next load of the same view.
const CANCEL_WAIT_S: u32 = 10;

/// The page's WebPoClient object is a property of `window` named `PO_PREFIX` + 22 characters.
/// Observed on the live page 2026-12-25; when YouTube renames it, change this constant.
const PO_PREFIX: &str = "havuokmhhs-";

/// Async function body: the page's `INNERTUBE_CONTEXT_CLIENT_VERSION` or an empty string.
const CLIENT_VERSION_JS: &str = r#"
try {
  const get = (k) => {
    const v = window.ytcfg && typeof ytcfg.get === 'function' ? ytcfg.get(k) : '';
    return typeof v === 'string' ? v : '';
  };
  return JSON.stringify({ version: get('INNERTUBE_CONTEXT_CLIENT_VERSION'), visitor: get('VISITOR_DATA') });
} catch (e) { return JSON.stringify({ version: '', visitor: '' }); }
"#;

/// How often `--client-info` looks for `ytcfg` after the page is committed.
const POLL_MS: u64 = 100;

/// Async function body: `"1"` when the page has `INNERTUBE_CONTEXT` and the client version that
/// [`CLIENT_VERSION_JS`] reports, else `""`.
const CLIENT_READY_JS: &str = r#"
try {
  const cfg = window.ytcfg;
  if (!cfg || typeof cfg.get !== 'function') return '';
  const v = cfg.get('INNERTUBE_CONTEXT_CLIENT_VERSION');
  return cfg.get('INNERTUBE_CONTEXT') && typeof v === 'string' && v !== '' ? '1' : '';
} catch (e) { return ''; }
"#;

/// JS function declaration: returns `{ wpc, candidates }`. Only names starting with `prefix` are
/// read (other getters are not touched). `candidates` is the count of such names, never the names.
const FIND_WPC_JS: &str = r#"
function findWpc(w, prefix) {
  let candidates = 0;
  let names = [];
  try { names = Object.getOwnPropertyNames(w); } catch (e) { return { wpc: null, candidates }; }
  for (const n of names) {
    if (typeof n !== 'string' || !n.startsWith(prefix)) continue;
    candidates++;
    try {
      const o = w[n];
      if (o && o.bevasrs && typeof o.bevasrs.wpc === 'function') return { wpc: o.bevasrs.wpc, candidates };
    } catch (e) {}
  }
  return { wpc: null, candidates };
}
"#;

/// Runs in the page's main world. Reads `ytcfg` INNERTUBE_CONTEXT and calls the page's own
/// WebPoClient (same object path as yt-dlp-getpot-wpc). `bindings` is passed as an argument
/// (a JSON string, GVariant type `s`; WebKit rejects array types), not spliced into the source.
/// Returns a JSON string.
const MINT_JS: &str = r#"
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const top = window.top;
let ctx = null;
for (let i = 0; i < 10 && !ctx; i++) {
  ctx = top.ytcfg && typeof top.ytcfg.get === 'function' ? top.ytcfg.get('INNERTUBE_CONTEXT') : null;
  if (!ctx) await sleep(1000);
}
if (!ctx || typeof ctx !== 'object') return JSON.stringify({ error: 'ytcfg_unavailable' });
let wpc = null;
let candidates = 0;
for (let i = 0; i < 10 && !wpc; i++) {
  const r = findWpc(top, prefix);
  wpc = r.wpc;
  candidates = r.candidates;
  if (!wpc) await sleep(1000);
}
if (!wpc) return JSON.stringify({ error: 'web_po_client_unavailable', candidates });
let client = null;
for (let i = 0; i < 10 && !client; i++) {
  try {
    client = await wpc();
  } catch (e) {
    if (!String(e).includes('SDF:notready')) return JSON.stringify({ error: 'mint_failed', stage: 'wpc' });
    await sleep(1000);
  }
}
if (!client) return JSON.stringify({ error: 'web_po_client_not_ready' });
const tokens = [];
const ids = JSON.parse(bindings);
if (!Array.isArray(ids) || !ids.every((x) => typeof x === 'string')) return JSON.stringify({ error: 'bad_bindings' });
for (const id of ids) {
  let token = null;
  for (let i = 0; i < 10 && token === null; i++) {
    try {
      token = await client.mws({ c: id, mc: false, me: false });
    } catch (e) {
      if (!String(e).includes('SDF:notready')) return JSON.stringify({ error: 'mint_failed', stage: 'mws' });
      await sleep(1000);
    }
  }
  if (typeof token !== 'string' || token === '') return JSON.stringify({ error: 'mint_failed', stage: 'mws' });
  tokens.push({ content_binding: id, po_token: token });
}
const js = top.ytcfg.get('PLAYER_JS_URL');
if (typeof js !== 'string' || js === '') return JSON.stringify({ error: 'player_js_url_unavailable' });
return JSON.stringify({ po_tokens: tokens, innertube_context: ctx, player_js_url: js });
"#;

struct CookieIn {
    name: String,
    value: String,
    domain: String,
    path: String,
    secure: bool,
    http_only: bool,
    expires: Option<i64>,
}

struct Input {
    cookies: Vec<CookieIn>,
    content_bindings: Vec<String>,
}

fn log(line: &str) {
    eprintln!("[ytbg] {line}");
}

fn parse_input(line: &str) -> Option<Input> {
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    let mut bindings = Vec::new();
    for b in v.get("content_bindings")?.as_array()? {
        let b = b.as_str()?;
        if b.is_empty() || b.len() > 256 || b.chars().any(char::is_control) {
            return None;
        }
        bindings.push(b.to_string());
    }
    if bindings.is_empty() || bindings.len() > 32 {
        return None;
    }
    let mut cookies = Vec::new();
    for c in v.get("cookies")?.as_array()? {
        let s = |k: &str| c.get(k).and_then(Value::as_str).map(str::to_string);
        let b = |k: &str| c.get(k).and_then(Value::as_bool).unwrap_or(false);
        let name = s("name").filter(|n| !n.is_empty())?;
        cookies.push(CookieIn {
            name,
            value: s("value")?,
            domain: s("domain").filter(|d| !d.is_empty())?,
            path: s("path").unwrap_or_else(|| "/".into()),
            secure: b("secure"),
            http_only: b("http_only"),
            expires: match c.get("expires") {
                None | Some(Value::Null) => None,
                Some(e) => Some(e.as_i64()?),
            },
        });
    }
    Some(Input { cookies, content_bindings: bindings })
}

fn now_s() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn soup_cookie(c: &CookieIn) -> soup::Cookie {
    // max_age -1 is a session cookie.
    let max_age = match c.expires {
        Some(e) => (e - now_s()).clamp(0, i32::MAX as i64) as i32,
        None => -1,
    };
    let mut sc = soup::Cookie::new(&c.name, &c.value, &c.domain, &c.path, max_age);
    sc.set_secure(c.secure);
    sc.set_http_only(c.http_only);
    sc
}

/// Writes the single stdout line once and quits the main loop.
struct Done {
    written: Cell<bool>,
    ok: Cell<bool>,
}

impl Done {
    fn finish(&self, out: Value) {
        if self.written.replace(true) {
            return;
        }
        self.ok.set(out.get("error").is_none());
        println!("{out}");
        gtk::main_quit();
    }

    fn error(&self, kind: &str) {
        log(&format!("error: {kind}"));
        self.finish(json!({ "error": kind }));
    }
}

/// What to do after a load event.
#[derive(Debug, PartialEq, Eq)]
enum Step {
    /// Keep waiting for the next event.
    Wait,
    /// The page is loaded.
    Ready,
    /// Stop with `load_failed`.
    Fail,
}

/// Follows the loads of one view. A load that ends in "Load request cancelled" is not the end:
/// when the page redirects itself, the new navigation cancels the old one. Then the helper waits
/// for the next load to commit and finish (with a time limit). Any other error ends the run.
#[derive(Default)]
struct LoadTracker {
    waiting: bool,
    committed: bool,
}

impl LoadTracker {
    fn failed(&mut self, cancelled: bool) -> Step {
        if cancelled {
            self.waiting = true;
            self.committed = false;
            Step::Wait
        } else {
            Step::Fail
        }
    }

    fn committed(&mut self) {
        if self.waiting {
            self.committed = true;
        }
    }

    /// A `Finished` before the next load commits belongs to the cancelled load.
    fn finished(&mut self) -> Step {
        if self.waiting && !self.committed {
            return Step::Wait;
        }
        self.waiting = false;
        Step::Ready
    }

    fn timeout(&self) -> Step {
        if self.waiting { Step::Fail } else { Step::Wait }
    }
}

/// Connects the load signals of `view`. `on_ready` runs once, when the page has loaded.
fn watch_load(view: &WebView, done: &Rc<Done>, on_ready: impl Fn(&WebView) + 'static) {
    let tracker = Rc::new(std::cell::RefCell::new(LoadTracker::default()));
    let dead = Rc::new(Cell::new(false));
    {
        let (done, tracker, dead) = (done.clone(), tracker.clone(), dead.clone());
        view.connect_load_failed(move |_, _, _, err| {
            let cancelled = err.matches(NetworkError::Cancelled);
            let was_waiting = tracker.borrow().waiting;
            match tracker.borrow_mut().failed(cancelled) {
                Step::Wait => {
                    log(&format!("load cancelled; waiting up to {CANCEL_WAIT_S} s for the next load"));
                    if !was_waiting {
                        let (done, tracker, dead) = (done.clone(), tracker.clone(), dead.clone());
                        glib::timeout_add_seconds_local(CANCEL_WAIT_S, move || {
                            if !dead.get() && tracker.borrow().timeout() == Step::Fail {
                                dead.set(true);
                                log("no next load after cancel");
                                done.error("load_failed");
                            }
                            glib::ControlFlow::Break
                        });
                    }
                }
                _ => {
                    dead.set(true);
                    log(&format!("load failed: {err}"));
                    done.error("load_failed");
                }
            }
            true
        });
    }
    let started = Cell::new(false);
    view.connect_load_changed(move |view, ev| {
        if dead.get() {
            return;
        }
        match ev {
            LoadEvent::Committed => tracker.borrow_mut().committed(),
            LoadEvent::Finished => {
                let was_waiting = tracker.borrow().waiting;
                if tracker.borrow_mut().finished() == Step::Ready && !started.replace(true) {
                    if was_waiting {
                        log("next load finished after cancel");
                    }
                    on_ready(view);
                }
            }
            _ => {}
        }
    });
}

/// Reads the values and writes the reply line (once, see [`Done`]).
fn read_client_info(view: &WebView, done: &Rc<Done>, user_agent: &str) {
    let (done, user_agent) = (done.clone(), user_agent.to_string());
    run_script(view, CLIENT_VERSION_JS, &[], move |res| match res {
        Ok(v) => on_client_info(&done, &v.to_str(), &user_agent),
        Err(e) => {
            log(&format!("script error: {e}"));
            done.error("js_error");
        }
    });
}

/// From the first commit on, checks every [`POLL_MS`] whether `ytcfg` is there and then calls
/// `on_ready` once, without waiting for the end of the page load. A failed check (the page is
/// being replaced) is tried again. The polling stops when the reply line is written.
fn poll_after_commit(view: &WebView, done: &Rc<Done>, on_ready: impl Fn(&WebView) + 'static) {
    let started = Cell::new(false);
    let done = done.clone();
    let on_ready = Rc::new(on_ready);
    view.connect_load_changed(move |view, ev| {
        if ev != LoadEvent::Committed || started.replace(true) {
            return;
        }
        let (view, done, on_ready) = (view.clone(), done.clone(), on_ready.clone());
        let (busy, found) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
        glib::timeout_add_local(std::time::Duration::from_millis(POLL_MS), move || {
            if done.written.get() || found.get() {
                return glib::ControlFlow::Break;
            }
            if !busy.replace(true) {
                let (view2, busy, found, on_ready) = (view.clone(), busy.clone(), found.clone(), on_ready.clone());
                run_script(&view, CLIENT_READY_JS, &[], move |res| {
                    busy.set(false);
                    if res.is_ok_and(|v| v.to_str() == "1") && !found.replace(true) {
                        on_ready(&view2);
                    }
                });
            }
            glib::ControlFlow::Continue
        });
    });
}

/// `--client-info`: load the page once and print the User-Agent and `clientVersion`.
fn run_client_info() -> ! {
    if gtk::init().is_err() {
        log("error: gtk_init_failed");
        println!("{}", json!({ "error": "gtk_init_failed" }));
        std::process::exit(1);
    }
    let done = Rc::new(Done { written: Cell::new(false), ok: Cell::new(false) });
    let data = WebsiteDataManager::new_ephemeral();
    let context = WebContext::with_website_data_manager(&data);
    let settings = Settings::new();
    settings.set_enable_media(false);
    settings.set_enable_mediasource(false);
    settings.set_media_playback_requires_user_gesture(true);
    let view = WebView::builder().web_context(&context).settings(&settings).build();
    let user_agent = settings.user_agent().map(|u| u.to_string()).unwrap_or_default();
    log(&format!("client-info: ephemeral={} user_agent len={}", data.is_ephemeral(), user_agent.len()));
    view.connect_permission_request(|_, req| {
        req.deny();
        true
    });
    {
        let done = done.clone();
        let (early, ua) = (done.clone(), user_agent.clone());
        poll_after_commit(&view, &done, move |view| {
            log("ytcfg ready after commit");
            read_client_info(view, &early, &ua);
        });
        // A page whose `ytcfg` never gets both values: read what it has when the load ends.
        watch_load(&view, &done.clone(), move |view| {
            log("page loaded; reading ytcfg");
            read_client_info(view, &done, &user_agent);
        });
    }
    {
        let done = done.clone();
        glib::timeout_add_seconds_local(SELF_LIMIT_S, move || {
            done.error("timeout");
            glib::ControlFlow::Break
        });
    }
    log(&format!("loading {DEFAULT_URL}"));
    view.load_uri(DEFAULT_URL);
    gtk::main();
    drop(view);
    std::process::exit(if done.ok.get() { 0 } else { 1 });
}

/// The reply of [`CLIENT_VERSION_JS`] is a JSON text with `version` and `visitor`, each a value or
/// an empty string. The values are logged as length (and, for the version, prefix) only.
fn on_client_info(done: &Done, reply: &str, user_agent: &str) {
    let v: serde_json::Value = serde_json::from_str(reply).unwrap_or_default();
    let field = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let (version, visitor) = (field("version"), field("visitor"));
    let version = version.as_str();
    if user_agent.is_empty() {
        return done.error("user_agent_unavailable");
    }
    let mut out = json!({ "user_agent": user_agent });
    if !version.is_empty() {
        out["client_version"] = json!(version);
    }
    if !visitor.is_empty() {
        out["visitor_data"] = json!(visitor);
    }
    log(&format!("client_info: visitor_data len={}", visitor.len()));
    log(&format!("client_info: client_version len={} prefix={:?}", version.len(), version.chars().take(3).collect::<String>()));
    done.finish(out);
}

fn usage() -> ! {
    eprintln!("usage: omniplay-ytbg [--url <start URL, for tests>] < input.json\n       omniplay-ytbg --user-agent\n       omniplay-ytbg --client-info");
    std::process::exit(2);
}

/// `--user-agent`: the engine's default User-Agent on one line, then exit. Only a settings
/// object is created: no view, no network, no stdin, no file.
fn print_user_agent() -> ! {
    // The settings type needs the GTK type system; this opens no window and no connection
    // to the network.
    if gtk::init().is_err() {
        log("error: gtk_init_failed");
        std::process::exit(1);
    }
    match Settings::new().user_agent() {
        Some(ua) if !ua.is_empty() => {
            println!("{ua}");
            std::process::exit(0);
        }
        _ => {
            log("error: user_agent_unavailable");
            std::process::exit(1);
        }
    }
}

fn main() {
    let mut url = DEFAULT_URL.to_string();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--url" => url = args.next().unwrap_or_else(|| usage()),
            "--client-info" if std::env::args().len() == 2 => run_client_info(),
            "--user-agent" if std::env::args().len() == 2 => print_user_agent(),
            _ => usage(),
        }
    }

    let mut line = String::new();
    let read = std::io::BufReader::new(std::io::stdin().take(MAX_INPUT)).read_line(&mut line);
    let input = match read.ok().and_then(|_| parse_input(&line)) {
        Some(i) => i,
        None => {
            log("error: bad_input");
            println!("{}", json!({ "error": "bad_input" }));
            std::process::exit(1);
        }
    };
    line.clear();
    let names: Vec<&str> = input.cookies.iter().map(|c| c.name.as_str()).collect();
    log(&format!("cookies n={} names={names:?}", input.cookies.len()));

    if gtk::init().is_err() {
        log("error: gtk_init_failed");
        println!("{}", json!({ "error": "gtk_init_failed" }));
        std::process::exit(1);
    }

    let done = Rc::new(Done { written: Cell::new(false), ok: Cell::new(false) });

    let data = WebsiteDataManager::new_ephemeral();
    let context = WebContext::with_website_data_manager(&data);
    let settings = Settings::new();
    settings.set_enable_media(false);
    settings.set_enable_mediasource(false);
    settings.set_media_playback_requires_user_gesture(true);
    let view = WebView::builder().web_context(&context).settings(&settings).build();
    let user_agent = settings.user_agent().map(|u| u.to_string()).unwrap_or_default();
    log(&format!("ephemeral={} user_agent=engine default len={}", data.is_ephemeral(), user_agent.len()));

    view.connect_permission_request(|_, req| {
        req.deny();
        true
    });

    {
        let done = done.clone();
        let bindings = Value::from(input.content_bindings.clone()).to_string();
        let user_agent = user_agent.clone();
        watch_load(&view, &done.clone(), move |view| {
            log("page loaded; asking WebPoClient");
            let done = done.clone();
            let user_agent = user_agent.clone();
            run_script(
                view,
                &format!("{FIND_WPC_JS}{MINT_JS}"),
                &[("bindings", &bindings), ("prefix", PO_PREFIX)],
                move |res| match res {
                    Ok(v) => on_result(&done, &v.to_str(), &user_agent),
                    Err(e) => {
                        log(&format!("script error: {e}"));
                        done.error("js_error");
                    }
                },
            );
        });
    }

    // The view is never put in a shown window. A GtkOffscreenWindow aborts on Wayland
    // (GDK cannot create a GL context for it), so no window is used at all.

    {
        let done = done.clone();
        glib::timeout_add_seconds_local(SELF_LIMIT_S, move || {
            done.error("timeout");
            glib::ControlFlow::Break
        });
    }

    // Cookies go into the ephemeral store first; the page loads after the last one is set.
    let cookies = data.cookie_manager();
    let pending = Rc::new(Cell::new(input.cookies.len()));
    // `view` stays owned here until exit; the closure holds its own reference.
    let loader = view.clone();
    let start_load = move || {
        log(&format!("loading {url}"));
        loader.load_uri(&url);
    };
    match (cookies, input.cookies.is_empty()) {
        (_, true) => start_load(),
        (None, false) => {
            // gtk::main_quit only works inside the loop, so report from the first iteration.
            let done = done.clone();
            glib::idle_add_local_once(move || done.error("cookie_store_unavailable"));
        }
        (Some(cm), false) => {
            let start_load = Rc::new(start_load);
            for c in &input.cookies {
                let mut sc = soup_cookie(c);
                let pending = pending.clone();
                let done = done.clone();
                let start_load = start_load.clone();
                let name = c.name.clone();
                cm.add_cookie(&mut sc, None::<&gtk::gio::Cancellable>, move |r| {
                    if r.is_err() {
                        log(&format!("cookie {name} rejected"));
                        done.error("cookie_rejected");
                        return;
                    }
                    pending.set(pending.get() - 1);
                    if pending.get() == 0 {
                        start_load();
                    }
                });
            }
        }
    }
    drop(input);

    gtk::main();
    drop(view);
    // Exit without tearing down WebKit; its subprocesses exit when this process ends.
    std::process::exit(if done.ok.get() { 0 } else { 1 });
}

/// Calls `source` as an async function body with string arguments. Every argument must be a
/// string or number: WebKit rejects array GVariant types ("Invalid parameter bindings").
fn run_script(view: &WebView, source: &str, params: &[(&str, &str)], cb: impl FnOnce(Result<javascriptcore::Value, glib::Error>) + 'static) {
    let args = glib::VariantDict::new(None);
    for (k, v) in params {
        args.insert_value(k, &v.to_variant());
    }
    view.call_async_javascript_function(source, Some(&args.end()), None, None, None::<&gtk::gio::Cancellable>, cb);
}

fn on_result(done: &Done, s: &str, user_agent: &str) {
    let v: Value = match serde_json::from_str(s) {
        Ok(v) => v,
        Err(_) => return done.error("js_bad_result"),
    };
    if let Some(kind) = v.get("error").and_then(Value::as_str) {
        if let Some(stage) = v.get("stage").and_then(Value::as_str) {
            log(&format!("{kind}: stage={stage}"));
        }
        if let Some(n) = v.get("candidates").and_then(Value::as_u64) {
            log(&format!("{kind}: candidates={n}"));
        }
        return done.error(kind);
    }
    let tokens = v.get("po_tokens").and_then(Value::as_array);
    let ctx = v.get("innertube_context").filter(|c| c.is_object());
    let js = v.get("player_js_url").and_then(Value::as_str).unwrap_or("");
    match (tokens, ctx) {
        (Some(tokens), Some(ctx)) if !tokens.is_empty() && !user_agent.is_empty() && !js.is_empty() => {
            let lens: Vec<usize> = tokens.iter().map(|t| t.get("po_token").and_then(Value::as_str).map_or(0, str::len)).collect();
            log(&format!("po_tokens n={} lens={lens:?} ttl_s={TTL_S}", tokens.len()));
            done.finish(json!({ "po_tokens": tokens, "ttl_s": TTL_S, "innertube_context": ctx, "user_agent": user_agent, "player_js_url": js }));
        }
        _ => done.error("js_bad_result"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_tracker_cancel_then_finish_is_ready() {
        let mut t = LoadTracker::default();
        // A plain load.
        assert_eq!(t.finished(), Step::Ready);
        // Cancelled, the old load's Finished comes first, then the new load commits and finishes.
        let mut t = LoadTracker::default();
        assert_eq!(t.failed(true), Step::Wait);
        assert_eq!(t.finished(), Step::Wait);
        t.committed();
        assert_eq!(t.finished(), Step::Ready);
        assert_eq!(t.timeout(), Step::Wait, "nothing left to time out");
    }

    #[test]
    fn load_tracker_cancel_then_timeout_or_other_error_fails() {
        let mut t = LoadTracker::default();
        assert_eq!(t.failed(true), Step::Wait);
        assert_eq!(t.timeout(), Step::Fail);
        // Another cancel while waiting keeps waiting and forgets the old commit.
        t.committed();
        assert_eq!(t.failed(true), Step::Wait);
        assert_eq!(t.finished(), Step::Wait);
        // Any other error, also after a cancel.
        assert_eq!(t.failed(false), Step::Fail);
        assert_eq!(LoadTracker::default().failed(false), Step::Fail);
    }

    /// Loads about:blank (no network), runs `source` with `params`, returns the JS number result.
    fn run_blank(source: &str, params: &[(&str, &str)]) -> Result<i32, String> {
        let source = source.to_string();
        let params: Vec<(String, String)> = params.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        gtk::init().unwrap();
        let data = WebsiteDataManager::new_ephemeral();
        let context = WebContext::with_website_data_manager(&data);
        let view = WebView::builder().web_context(&context).build();
        let out = Rc::new(std::cell::RefCell::new(Err("timeout".to_string())));
        let o = out.clone();
        view.connect_load_changed(move |view, ev| {
            if ev != LoadEvent::Finished {
                return;
            }
            let o = o.clone();
            let p: Vec<(&str, &str)> = params.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            run_script(view, &source, &p, move |r| {
                *o.borrow_mut() = r.map(|v| v.to_int32()).map_err(|e| e.to_string());
                gtk::main_quit();
            });
        });
        view.load_uri("about:blank");
        glib::timeout_add_seconds_local(20, || {
            gtk::main_quit();
            glib::ControlFlow::Break
        });
        gtk::main();
        out.replace(Ok(0))
    }

    /// Needs WebKitGTK and a display (run under tools/headless.sh). One test fn: GTK is
    /// initialised once per process and must stay on one thread.
    #[test]
    #[ignore]
    fn webkit_script_args_and_find_wpc() {
        // A string binding (JSON) reaches the script; no "Invalid parameter bindings".
        assert_eq!(run_blank("return JSON.parse(bindings).length;", &[("bindings", "[\"a\",\"b\",\"c\"]")]), Ok(3));

        // findWpc stops at the first match (1 candidate seen, wpc() == 1) and ignores other-name.
        let src = format!(
            "{FIND_WPC_JS}
            window['{PO_PREFIX}AAAAAAAAAAAAAAAAAAAAAA'] = {{ bevasrs: {{ wpc: () => 1 }} }};
            window['{PO_PREFIX}0x'] = {{ nothing: 1 }};
            window['other-name'] = {{ bevasrs: {{ wpc: () => 3 }} }};
            const r = findWpc(window, prefix);
            return r.candidates * 100 + (r.wpc ? r.wpc() : 0);"
        );
        assert_eq!(run_blank(&src, &[("prefix", PO_PREFIX)]), Ok(101));
        // Only the object without bevasrs: not found, count still reported.
        let src = format!(
            "{FIND_WPC_JS}
            window['{PO_PREFIX}0x'] = {{ nothing: 1 }};
            const r = findWpc(window, prefix);
            return r.candidates * 100 + (r.wpc ? 1 : 0);"
        );
        assert_eq!(run_blank(&src, &[("prefix", PO_PREFIX)]), Ok(100));
    }
}
