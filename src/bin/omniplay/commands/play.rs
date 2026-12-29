//! play <url|id>: play a Netflix or Disney+ title in the window (G7-PLAY, D1-PLAY).
//! The argument picks the service (REQ-CLI-051, `parse_target`): a Netflix `/watch/<id>` or
//! `/title/<id>` URL, or a number (a Netflix id); a Disney+ URL (`/browse/entity-<id>`,
//! `/play/<id>`) or id (`entity-<id>` or the bare UUID). A URL is split per RFC 3986 and its
//! host picks the service (DEF-PLAY-URL). Anything else: 1 line on stderr,
//! exit code 2.
//! Apple TV: only a movie URL (`tv.apple.com/<region>/movie/<name>/umc.cmc.<id>`, REQ-ATV-020),
//! `run_appletv`, `appletv_play::open`. No subtitles.
//!
//! Disney+ (`run_disney`, `disney_open`, shared with `browse`): login data and endpoints -> ad
//! plan check -> playback URL -> HLS playlists -> `Engine::start` with `DisneyLicense`; progress
//! reports from the playback screen through `Link::observer`. Errors before the window print a Chinese
//! message; license errors show on the playback screen. NFVIEW_FAKE_LICENSE_ERR=disney:<kind>
//! (see `disney_play::fake_license_error`).
//!
//! Steps: cookies (`msl::Cookies::load`; the program reads them and never prints them) ->
//! netflix.com -> MSL handshake -> manifest (from a CDM used only for that request) ->
//! `nfsource::from_manifest` (H.264 up to 1080p) -> `Engine::start` with `NetflixLicense`
//! (manifest and license again on the engine's own CDM) -> `ui` playback screen.
//! Errors before the window print a Chinese message (detail on the line before it).
//! Errors after it (license, E123, decode, network) show on the playback screen.
//! E123 has a retry button (G7-RETRY): the engine is finished, then the title is opened and a
//! new engine started in the same window ("準備播放…", `Esc` cancels), 10 s apart at least.
//! `--fake` plays the public Sintel test content (no Netflix request) with the Sintel subtitle
//! tracks; with NFVIEW_FAKE_E123=<n> its first n license requests fail with E123 (test of the retry).
//! `--sub-bg-opacity <0-100>`: subtitle box opacity in percent (default OMNIPLAY_SUB_BG_OPACITY, else 0).
//! Env: OMNIPLAY_SUB_LANG (default zh-Hant), OMNIPLAY_SUB_BG_OPACITY, OMNIPLAY_NO_AUDIO=1,
//! NFVIEW_UI_SCRIPT (see `ui::parse_script`; `shot=` only with `--fake`),
//! NFVIEW_INJECT_NET_ERR=<start s>:<duration s>[:<scope>] (see `netinject`; `msl` makes the
//! manifest, license and release requests fail).
//! OMNIPLAY_PLAY_ONLY=<service> (set by `nflease.py run`, DEF-LEASE-SVC-GUARD): a title of
//! another service is refused before any request (`guard`); `--fake` is no service.
//! Exit code: 0 after playback, 1 on an error, 2 for a URL or id of no known service,
//! 130 after Ctrl-C or SIGTERM.

use anyhow::{anyhow, bail, Result};
use omniplay::engine::{Engine, Options, Stopper};
use omniplay::msl::{self, Cookies, Msl, Site};
use omniplay::playreport::{Link, PlayReport, Title};
use omniplay::service::ServiceId;
use super::disney_open;
use omniplay::ui::{self, Restart, Retry, Session, SubSource, SubSrc};
use omniplay::{appletv_auth, appletv_play, disney_play, events, netflix, nfsource, testcontent};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Exit code after Ctrl-C / SIGTERM (128 + SIGINT), as nfplay.
const INTERRUPTED_EXIT: i32 = 130;
const USAGE: &str = "usage: omniplay play <url|id> | omniplay play --fake; option: --sub-bg-opacity <0-100>";
/// Exit code for a URL or id of no known service (REQ-CLI-051).
const UNKNOWN_EXIT: i32 = 2;

/// The title of a `play` argument, per service.
#[derive(Debug, PartialEq)]
enum Target {
    Netflix(u64),
    Disney(disney_play::TitleRef),
    AppleTv(appletv_play::Movie),
}

/// Service and title id of a `play` argument: a number (a Netflix id); a Disney+ id
/// (`disney_play::parse_id`); or an `http`/`https` URL, split per RFC 3986 by the `url` crate
/// (no `<scheme>://` at the start: `https://` is put in front). A URL with userinfo (`user@`) is
/// refused. The host (lowercase) picks the service: netflix.com or a subdomain, with
/// `/watch/<id>` or `/title/<id>` in the path; disneyplus.com or a subdomain
/// (`disney_play::parse_url` of scheme, host and path only); tv.apple.com
/// (`appletv_play::parse_url`, movies only). The error is the one line for the
/// user, without the userinfo, query and fragment of the argument (`shown_arg`). All steps use
/// the argument as the `url` crate reads it (`url_clean`).
fn parse_target(arg: &str) -> Result<Target, String> {
    let arg = url_clean(arg);
    let arg = arg.as_str();
    let unknown = || {
        let shown = shown_arg(arg);
        format!("無法播放：不認得的網址或 id：{shown}。可用：Netflix 的 /watch/<id> 或 /title/<id> 網址或數字 id；Disney+ 的 /browse/entity-<id> 或 /play/<id> 網址，或 entity-<id>；Apple TV 的 /movie/ 網址。")
    };
    let id = |s: &str| if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) { s.parse::<u64>().ok() } else { None };
    if let Some(n) = id(arg) {
        return Ok(Target::Netflix(n));
    }
    if let Some(t) = disney_play::parse_id(arg) {
        return Ok(Target::Disney(t));
    }
    let full = if scheme_len(arg).is_some() { arg.to_string() } else { format!("https://{arg}") };
    let url = url::Url::parse(&full).map_err(|_| unknown())?;
    if !matches!(url.scheme(), "http" | "https") || !url.username().is_empty() || url.password().is_some() {
        return Err(unknown());
    }
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    let under = |domain: &str| host == domain || host.strip_suffix(domain).is_some_and(|h| h.ends_with('.'));
    if under("netflix.com") {
        return url
            .path_segments()
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .windows(2)
            .filter(|w| matches!(w[0], "watch" | "title"))
            .find_map(|w| id(w[1]))
            .map(Target::Netflix)
            .ok_or_else(unknown);
    }
    if under("disneyplus.com") {
        return disney_play::parse_url(&format!("https://{host}{}", url.path())).map(Target::Disney).ok_or_else(unknown);
    }
    match appletv_play::parse_url(&url) {
        Some(Ok(m)) => Ok(Target::AppleTv(m)),
        Some(Err(text)) => Err(format!("無法播放：{text}。")),
        None => Err(unknown()),
    }
}

/// Length of `<scheme>://` at the start of `arg` (RFC 3986: a letter, then letters, digits,
/// `+`, `-`, `.`), or None.
fn scheme_len(arg: &str) -> Option<usize> {
    let i = arg.find("://")?;
    let s = &arg.as_bytes()[..i];
    let ok = s.first().is_some_and(u8::is_ascii_alphabetic) && s.iter().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(b));
    ok.then_some(i + 3)
}

/// `arg` as the `url` crate reads it (WHATWG URL): no leading and trailing C0 control
/// characters and spaces, and no tab, CR and LF.
fn url_clean(arg: &str) -> String {
    arg.trim_matches(|c: char| c <= ' ').chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect()
}

/// `arg` for the error line: no query and fragment (from the first `?` or `#`), and nothing
/// before the last `@` but the `<scheme>://` (`<redacted>@` in its place). A string rule, so
/// the userinfo is not shown also when the URL does not parse.
fn shown_arg(arg: &str) -> String {
    let s = arg.split(['?', '#']).next().unwrap_or("");
    match s.rsplit_once('@') {
        Some((_, after)) => format!("{}<redacted>@{after}", &s[..scheme_len(s).unwrap_or(0)]),
        None => s.to_string(),
    }
}

pub fn run(args: &[String]) -> Result<()> {
    omniplay::netinject::init();
    let mut fake = false;
    let mut opacity: Option<&str> = None;
    let mut title: Option<&str> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--fake" => fake = true,
            "--sub-bg-opacity" => opacity = Some(it.next().ok_or_else(|| anyhow!("--sub-bg-opacity needs a value\n{USAGE}"))?),
            _ if a.starts_with('-') || title.is_some() => bail!("{USAGE}"),
            _ => title = Some(a),
        }
    }
    let target = match (fake, title) {
        (true, None) => None,
        (false, Some(arg)) => match parse_target(arg) {
            Ok(t) => Some(t),
            Err(msg) => {
                eprintln!("{msg}");
                std::process::exit(UNKNOWN_EXIT);
            }
        },
        _ => bail!("{USAGE}"),
    };
    if let Some(t) = &target
        && let Err(e) = guard(omniplay::playguard::from_env().as_deref(), t)
    {
        eprintln!("{}", e.log_line());
        bail!("{}", e.message());
    }
    let opacity = omniplay::subs_render::bg_opacity(opacity);
    signal::install();
    match target {
        None => run_fake(opacity),
        Some(Target::Netflix(id)) => run_netflix(id, opacity),
        Some(Target::Disney(t)) => run_disney(t, opacity),
        Some(Target::AppleTv(m)) => run_appletv(m, opacity),
    }
}

/// The play guard of `t` under `only` (`playguard::check`, DEF-LEASE-SVC-GUARD).
fn guard(only: Option<&str>, t: &Target) -> Result<(), omniplay::playguard::Refused> {
    let service = match t {
        Target::Netflix(_) => omniplay::service::ServiceId::Netflix.name(),
        Target::Disney(_) => omniplay::service::ServiceId::Disney.name(),
        Target::AppleTv(_) => omniplay::service::ServiceId::AppleTv.name(),
    };
    omniplay::playguard::check(only, service)
}

/// The parts of an opened Disney+ title for `play`. `log` gets the `[disney] audio default` line
/// (REQ-DSN-017), the same as from `browse`; a title without `audio_source` has none.
fn disney_parts(o: omniplay::browse::Opened, log: impl FnOnce(String)) -> (nfsource::Source, ui::Config, PlayReport) {
    if let Some(s) = o.audio_source {
        log(disney_play::audio_default_line(s, None, &o.source.audio));
    }
    (o.source, o.cfg, PlayReport::new(o.link, Title::default()))
}

fn run_disney(t: disney_play::TitleRef, opacity: u8) -> Result<()> {
    eprintln!("[play] service=disney title {} ({})", t.id(), t.kind());
    let net: Arc<dyn disney_play::Net> = Arc::new(disney_play::UreqNet::new());
    let account = disney_open::connect(net, &omniplay::disney_auth::login_file())?;
    exit_if_interrupted();
    let since = Instant::now();
    let playlists = disney_open::playlists();
    // The same steps again after a retry: a new playback session id and progress reports.
    let open = Arc::new(move |account: &Arc<disney_play::Account>| -> Result<(nfsource::Source, ui::Config, PlayReport)> {
        let o = disney_open::open(account, &t, opacity, &playlists)?;
        let (source, cfg, report) = disney_parts(o, |line| eprintln!("{line}"));
        Ok((source, cfg.remembering(ServiceId::Disney), report))
    });
    let (source, cfg, report) = open(&account)?;
    exit_if_interrupted();
    let current = Current::default();
    let cur = current.clone();
    let restart: Restart = Arc::new(move |cancelled| {
        // The old engine is finished: its end event goes out before the new start event.
        disney_play::wait_sent();
        let (source, cfg, report) = open(&account).map_err(|e| e.to_string())?;
        if cancelled.load(Ordering::SeqCst) {
            return Err("cancelled".into());
        }
        start(source, cfg, report, &cur).map_err(|e| e.to_string())
    });
    play(0, source, cfg, report, since, restart, current)
}

/// An Apple TV movie (REQ-ATV-020). No subtitles (REQ-ATV-029). The observer sends the
/// viewing progress (REQ-ATV-030).
fn run_appletv(m: appletv_play::Movie, opacity: u8) -> Result<()> {
    eprintln!("[play] service=appletv title {} (movie)", m.id);
    // 1 client for the retries too: it keeps the web token in memory.
    let client = Arc::new(appletv_auth::Client::production());
    let since = Instant::now();
    let open = Arc::new(move || -> Result<(nfsource::Source, ui::Config, PlayReport)> {
        let appletv_play::Opened { source, observer, .. } = appletv_play::open(&client, &m)?;
        let cfg = disney_open::config(&m.id, Vec::new(), audio_names(&source), opacity);
        Ok((source, cfg, PlayReport::new(Link::observer(observer), Title::default())))
    });
    let (source, cfg, report) = open()?;
    exit_if_interrupted();
    let current = Current::default();
    let cur = current.clone();
    let restart: Restart = Arc::new(move |cancelled| {
        let (source, cfg, report) = open().map_err(|e| e.to_string())?;
        if cancelled.load(Ordering::SeqCst) {
            return Err("cancelled".into());
        }
        start(source, cfg, report, &cur).map_err(|e| e.to_string())
    });
    play(0, source, cfg, report, since, restart, current)
}

fn run_netflix(id: u64, opacity: u8) -> Result<()> {
    let cookies = Cookies::load().map_err(|e| user_error(e, "需要登入：找不到登入資料。請先執行 omniplay login netflix，再重新播放。"))?;
    let site = Site::fetch(&cookies)
        .map_err(|e| user_error(e, "無法連線到服務，或登入已失效。請檢查網路；仍然失敗時，執行 omniplay login netflix 重新登入。"))?;
    exit_if_interrupted();
    let ui_version = site.ui_version.clone();
    eprintln!("site ok; MSL handshake...");
    let msl = Arc::new(Msl::handshake(cookies, msl::shared(site)).map_err(|e| user_error(e, "無法建立播放連線。請檢查網路後重新播放。"))?);
    eprintln!("handshake ok");
    exit_if_interrupted();
    let since = Instant::now();
    let (source, title, ids, intro, recap) = netflix::open_title(msl.clone(), id).map_err(|e| user_error(e.detail, e.message))?;
    exit_if_interrupted();
    let cfg = ui::Config { intro, recap, ..ui_config(&title, audio_names(&source), opacity) }.remembering(ServiceId::Netflix);
    // No catalog here: no bookmark (start at 0), no track id or request id (B4-WIRE).
    let new_report = move |msl: Arc<Msl>, ids| PlayReport::new(Link::netflix(msl, ids, ui_version.clone()), Title { video_id: id, ..Title::default() });
    let report = new_report(msl.clone(), ids);
    let current = Current::default();
    let cur = current.clone();
    // The same steps again after E123, on the program's one Msl (no second handshake).
    let restart: Restart = Arc::new(move |cancelled| {
        // The old engine is finished: its `stop` goes out before the new `start`.
        events::wait_sent();
        let (source, title, ids, intro, recap) = netflix::open_title(msl.clone(), id).map_err(|e| user_error(e.detail, e.message).to_string())?;
        if cancelled.load(Ordering::SeqCst) {
            return Err("cancelled".into());
        }
        let cfg = ui::Config { intro, recap, ..ui_config(&title, audio_names(&source), opacity) }.remembering(ServiceId::Netflix);
        start(source, cfg, new_report(msl.clone(), ids), &cur).map_err(|e| e.to_string())
    });
    play(title.movie_id, source, cfg, report, since, restart, current)
}

/// `--fake`: the public Sintel test content instead of a Netflix title (no Netflix request).
/// With NFVIEW_FAKE_E123=<n> its first n license requests fail with E123 (G7-RETRY tests).
fn run_fake(opacity: u8) -> Result<()> {
    let open = move || {
        let source = testcontent::sintel().source();
        let audio = audio_names(&source);
        (source, fake_config("omniplay play --fake".into(), audio, opacity).remembering(ServiceId::Netflix))
    };
    let since = Instant::now();
    let (source, cfg) = open();
    let new_report = || PlayReport::new(Link::fake(), Title::default());
    let current = Current::default();
    let cur = current.clone();
    let restart: Restart = Arc::new(move |_| {
        events::wait_sent();
        let (source, cfg) = open();
        start(source, cfg, new_report(), &cur).map_err(|e| e.to_string())
    });
    play(0, source, cfg, new_report(), since, restart, current)
}

/// Progress reports of the engine that runs (B4-WIRE). One engine at a time (G7-RETRY: the
/// old one is finished before the new one starts), so `start` sets it and the `finish`
/// closure takes it.
type Current = Arc<Mutex<Option<PlayReport>>>;

fn audio_names(source: &nfsource::Source) -> Vec<String> {
    source.audio.iter().map(|a| a.name.clone()).collect()
}

/// Start the engine (its CDM thread asks for the license). A new `report` per attempt; it
/// goes to `current` with the engine (no engine: finished here).
fn start(source: nfsource::Source, cfg: ui::Config, report: PlayReport, current: &Current) -> Result<Session> {
    let no_audio = omniplay::userenv::flag(omniplay::userenv::NO_AUDIO);
    let opts = Options { limit_secs: f64::INFINITY, no_audio, inject_decode_err: Vec::new(), content: source };
    let (engine, view) = Engine::start(opts).map_err(|e| {
        report.end();
        let text = omniplay::engine::start_error_text(&e, "無法開始下載影片。請檢查網路後重新播放。");
        user_error(e, &text)
    })?;
    *current.lock().unwrap_or_else(|e| e.into_inner()) = Some(report.clone());
    Ok(Session { engine, view, cfg, report: Some(report), ad_stage: None, ad_run: None, stage_over: None, speeds: &omniplay::atempo::SPEEDS })
}

/// Engine and playback screen. The license is requested on the engine's CDM thread and
/// released by `Engine::finish` on every path: window closed, `Q`, error screen closed,
/// Ctrl-C / SIGTERM, retry after E123 (the old engine is finished before the new one starts,
/// G7-RETRY). At the end of the title the last frame stays until the window closes.
/// `since`: when the start of the first attempt began (the retry gap counts from it).
/// Progress reports: each attempt's `PlayReport` is ended once, in `finish`, before
/// `Engine::finish`: `engage` + `stop` are queued, not waited for. `events::wait_sent` waits
/// for them (at most 3 s) before a retry starts and after the window has closed
/// (TD-NF-FINISH-WAIT).
fn play(movie_id: u64, source: nfsource::Source, cfg: ui::Config, report: PlayReport, since: Instant, restart: Restart, current: Current) -> Result<()> {
    // From the license request of the first start until every engine is finished (also while
    // a retry starts without a stopper), Ctrl-C waits for the release (DEF-BROWSE-CTRLC).
    let busy = signal::busy();
    let first = start(source, cfg, report, &current)?;
    signal::set_stopper(Some(first.engine.stopper()));
    eprintln!("playing title {movie_id}");
    // Error of the last engine finished (not of a cancelled retry start): the exit status.
    let last_error: Arc<Mutex<Option<String>>> = Arc::default();
    let le = last_error.clone();
    let lf = last_error.clone();
    let finish = Arc::new(move |engine: Engine, via: &str| {
        let t = Instant::now();
        let events = current.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(r) = events {
            r.end();
        }
        let report_ms = t.elapsed().as_millis();
        let t = Instant::now();
        // Stops the threads, releases the license (CDM thread), joins the CDM thread (DEF-EXIT-SEGV).
        let report = engine.finish();
        let release_ms = t.elapsed().as_millis();
        print!("{report}");
        eprintln!("[play] engine finished via={via} report_ms={report_ms} release_ms={release_ms}");
        if via != "cancel" {
            *le.lock().unwrap_or_else(|e| e.into_inner()) = report.error.clone();
        }
    });
    let res = if signal::interrupted() {
        // A Ctrl-C before the stopper was set: no window.
        drop(first.view);
        finish(first.engine, "interrupted");
        Ok(())
    } else {
        let r = Retry { id: movie_id, restart, finish, set_stopper: Box::new(signal::set_stopper), interrupted: signal::interrupted,
            failed: Box::new(move |m| *lf.lock().unwrap_or_else(|e| e.into_inner()) = Some(m.to_string())),
            next_stage: None,
        };
        ui::run_retry(first, since, r)
    };
    drop(busy);
    // The window has closed: the last Disney+ and Netflix end events go out now, at most 3 s
    // each (TD-DSN-PLAY-NITS, TD-NF-FINISH-WAIT). No playback ended: returns at once.
    disney_play::wait_sent();
    events::wait_sent();
    if signal::interrupted() {
        // Every engine is finished (CDM threads joined), so exit() is safe.
        eprintln!("interrupted");
        std::process::exit(INTERRUPTED_EXIT);
    }
    res?;
    if let Some(e) = last_error.lock().unwrap_or_else(|e| e.into_inner()).take() {
        bail!("playback stopped: {e}");
    }
    Ok(())
}

/// Playback screen settings of a Netflix title (`omniplay play`, `omniplay browse`).
/// `audio`: the audio track names of the engine source. `opacity`: subtitle box opacity.
/// No bar title: the manifest has no name (`browse` sets it from the catalog).
pub fn ui_config(title: &nfsource::NfTitle, audio: Vec<String>, opacity: u8) -> ui::Config {
    let subs = title.texts.iter().map(|t| SubSource { name: t.lang.clone(), kind: omniplay::player_next::SubKind::Regular, lang: t.lang.clone(), forced: t.forced, src: SubSrc::Url(t.url.clone()) }).collect();
    ui::Config {
        title: format!("omniplay play {}", title.movie_id),
        bar_title: ui::BarTitle::default(),
        subs,
        subs_later: None,
        sub_lang: ui::sub_lang(),
        sub_memory: None,
        audio,
        sub_bg_opacity: opacity,
        test_content: false,
        exit_on_error: false,
        episodes: None,
        intro: None,
        recap: None,
    }
}

/// Playback screen settings of the Sintel test content (`play --fake`, `browse --fake`): the
/// subtitle tracks of the Sintel manifest, read in the ui's background thread. Bar title
/// `Sintel` (`browse` sets the fake catalog's names instead).
pub fn fake_config(title: String, audio: Vec<String>, opacity: u8) -> ui::Config {
    let list = || match testcontent::text_tracks() {
        Ok(t) => t.into_iter().map(|t| SubSource { name: t.lang.clone(), lang: t.lang, forced: t.forced, kind: omniplay::player_next::SubKind::Regular, src: SubSrc::Url(t.url) }).collect(),
        Err(e) => {
            eprintln!("[play] warning: cannot read the Sintel manifest ({e:#}); no subtitles");
            Vec::new()
        }
    };
    ui::Config { title, bar_title: ui::BarTitle::movie("Sintel"), subs: Vec::new(), subs_later: Some(Box::new(list)), sub_lang: ui::sub_lang(), sub_memory: None, audio, sub_bg_opacity: opacity, test_content: true, exit_on_error: false, episodes: None, intro: None, recap: None }
}

/// Log the detail, return the Chinese message for the user.
pub fn user_error(e: anyhow::Error, msg: &str) -> anyhow::Error {
    eprintln!("[play] {}", omniplay::seek_index::redact_queries(&format!("{e:#}")));
    anyhow!("{msg}")
}

/// Before the engine starts no license exists, and every CDM thread has ended, so
/// exit() is safe here.
fn exit_if_interrupted() {
    if signal::interrupted() {
        eprintln!("interrupted before license");
        std::process::exit(INTERRUPTED_EXIT);
    }
}

/// Ctrl-C and SIGTERM. The first one stops playback (the window closes, the engine
/// releases the license, then the program exits with 130). The second one, during that
/// release, only prints a message; the third one exits at once (`omniplay::interrupt::on_press`).
/// Not busy at the first one (no engine, no start: before the license request), the second
/// one exits at once.
mod signal {
    use super::*;
    use omniplay::interrupt::{Action, Presses};

    static PRESSES: Presses = Presses::new();
    /// Set while `play` runs: an engine runs, starts or is finished (`busy`).
    static BUSY: AtomicBool = AtomicBool::new(false);
    /// Set while an engine runs.
    static STOPPER: Mutex<Option<Stopper>> = Mutex::new(None);

    /// The stopper of the engine that plays; None while none plays (a retry starts).
    pub fn set_stopper(s: Option<Stopper>) {
        *STOPPER.lock().unwrap_or_else(|e| e.into_inner()) = s;
    }

    /// Busy until the returned value is dropped.
    pub fn busy() -> Busy {
        BUSY.store(true, Ordering::SeqCst);
        Busy
    }

    pub struct Busy;

    impl Drop for Busy {
        fn drop(&mut self) {
            BUSY.store(false, Ordering::SeqCst);
        }
    }

    pub fn install() {
        let r = ctrlc::set_handler(|| {
            let stopper = STOPPER.lock().unwrap_or_else(|e| e.into_inner());
            let busy = BUSY.load(Ordering::SeqCst);
            match PRESSES.press(stopper.is_some() || busy) {
                // _exit skips static destructors, which would crash a CDM still in use (DEF-EXIT-SEGV).
                Action::Exit => omniplay::platform::exit_now(INTERRUPTED_EXIT),
                Action::Notify => eprintln!("[nfview] finishing license release; press Ctrl-C again to quit now"),
                Action::Stop => match &*stopper {
                    Some(s) => {
                        eprintln!("[nfview] stopping: the license is released first; press Ctrl-C twice more to quit now");
                        s.stop();
                    }
                    None if busy => eprintln!("[nfview] stopping: the start is stopped, the license is released first; press Ctrl-C twice more to quit now"),
                    None => eprintln!("[nfview] stopping; press Ctrl-C again to quit now"),
                },
            }
        });
        if let Err(e) = r {
            eprintln!("[nfview] Ctrl-C handler not installed: {e}");
        }
    }

    pub fn interrupted() -> bool {
        PRESSES.interrupted()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DEF-LEASE-SVC-GUARD: `play` of a title of another service than OMNIPLAY_PLAY_ONLY is refused.
    #[test]
    fn play_only_guard() {
        let nf = parse_target("https://www.netflix.com/watch/123").unwrap();
        let dis = parse_target("entity-00000000-0000-4000-8000-000000000001").unwrap();
        assert!(matches!(dis, Target::Disney(_)));
        // Not set: both play.
        assert_eq!(guard(None, &nf), Ok(()));
        assert_eq!(guard(None, &dis), Ok(()));
        // The leased service plays; the other one is refused.
        assert_eq!(guard(Some("disney"), &dis), Ok(()));
        assert_eq!(guard(Some("netflix"), &nf), Ok(()));
        assert_eq!(guard(Some("disney"), &nf).unwrap_err().log_line(), "[play] refused service=netflix only=disney");
        assert_eq!(guard(Some("netflix"), &dis).unwrap_err().log_line(), "[play] refused service=disney only=netflix");
        // A value of no known service: every play refused.
        assert_eq!(guard(Some("x"), &nf).unwrap_err().log_line(), "[play] refused service=netflix only=x");
        assert_eq!(guard(Some("x"), &dis).unwrap_err().log_line(), "[play] refused service=disney only=x");
    }

    /// REQ-PLAY-125 (6): a Netflix title wants `zh-Hant` when nothing is set, and its menu shows the
    /// codes, as before tracks had a name.
    #[test]
    fn netflix_subtitles_default_to_zh_hant_and_show_their_codes() {
        let text = |lang: &str, forced| nfsource::NfText { lang: lang.into(), name: format!("name of {lang}"), url: String::new(), forced };
        let stream = nfsource::NfStream { url: String::new(), profile: String::new(), bitrate_kbps: 0, sidx: None };
        let title = nfsource::NfTitle {
            movie_id: 1,
            duration_ms: 1000,
            video: nfsource::NfVideo { stream, width: 1280, height: 720, fps: (24, 1) },
            video_alternates: Vec::new(),
            video_heights: Vec::new(),
            audio: Vec::new(),
            default_audio: 0,
            default_audio_at: (0, false),
            texts: vec![text("en", false), text("zh-Hant", true), text("zh-Hant", false)],
        };
        let cfg = ui_config(&title, Vec::new(), 0);
        let menu: Vec<(&str, bool)> = cfg.subs.iter().map(|s| (s.name.as_str(), s.forced)).collect();
        assert_eq!(menu, [("en", false), ("zh-Hant", true), ("zh-Hant", false)]);
        assert_eq!(cfg.sub_lang, "zh-Hant");
        let regular: Vec<_> = cfg.subs.iter().filter(|s| !s.forced).map(|s| (s.lang.clone(), s.kind)).collect();
        assert_eq!(omniplay::player_next::pick_default(&cfg.sub_lang, &regular), (Some(1), 1));
    }

    #[test]
    fn netflix_targets() {
        for arg in ["https://www.netflix.com/watch/123", "https://www.netflix.com/title/123", "123"] {
            assert_eq!(parse_target(arg), Ok(Target::Netflix(123)), "{arg}");
        }
        for arg in ["https://www.netflix.com/tw/title/123?s=a", "www.netflix.com/watch/123#t", "http://netflix.com/watch/123/"] {
            assert_eq!(parse_target(arg), Ok(Target::Netflix(123)), "{arg}");
        }
    }

    #[test]
    fn disney_targets() {
        let id = "entity-00000000-0000-4000-8000-000000000001";
        for arg in [id, "https://www.disneyplus.com/browse/entity-00000000-0000-4000-8000-000000000001", "00000000-0000-4000-8000-000000000001"] {
            match parse_target(arg) {
                Ok(Target::Disney(t)) => assert_eq!(t, disney_play::TitleRef::Page(id.into()), "{arg}"),
                other => panic!("{arg}: {other:?}"),
            }
        }
        match parse_target("https://www.disneyplus.com/play/00000000-0000-4000-8000-000000000002") {
            Ok(Target::Disney(t)) => assert_eq!(t, disney_play::TitleRef::Deeplink("00000000-0000-4000-8000-000000000002".into())),
            other => panic!("{other:?}"),
        }
    }

    /// REQ-ATV-020: a movie URL of any region; other title pages are refused with their own text.
    #[test]
    fn appletv_targets() {
        for arg in ["https://tv.apple.com/tw/movie/a-name/umc.cmc.1abc", "tv.apple.com/us/movie/%E5%BD%B1/umc.cmc.1abc?ctx=x#y", "https://TV.APPLE.COM/tw/movie/a/umc.cmc.1abc/"] {
            match parse_target(arg) {
                Ok(Target::AppleTv(m)) => assert_eq!(m.id, "umc.cmc.1abc", "{arg}"),
                other => panic!("{arg}: {other:?}"),
            }
        }
        for kind in ["episode", "show"] {
            let e = parse_target(&format!("https://tv.apple.com/tw/{kind}/a/umc.cmc.1abc")).unwrap_err();
            assert!(e.contains("第 1 版只支援電影的網址"), "{e}");
        }
        let unknown = [
            "https://tv.apple.com/tw",
            "https://tv.apple.com/tw/movie/a/umc.cmc.",
            "https://tv.apple.com/tw/clip/a/umc.cmc.1abc",
            "https://www.apple.com/tw/movie/a/umc.cmc.1abc",
            "https://tv.apple.com.example.com/tw/movie/a/umc.cmc.1abc",
            "https://user@tv.apple.com/tw/movie/a/umc.cmc.1abc",
            "umc.cmc.1abc",
        ];
        for arg in unknown {
            assert!(parse_target(arg).unwrap_err().contains("不認得的網址"), "{arg}");
        }
    }

    /// REQ-ATV-020 (2): `OMNIPLAY_PLAY_ONLY=appletv` plays only Apple TV.
    #[test]
    fn appletv_guard() {
        let atv = parse_target("https://tv.apple.com/tw/movie/a/umc.cmc.1abc").unwrap();
        assert_eq!(guard(Some("appletv"), &atv), Ok(()));
        assert_eq!(guard(Some("netflix"), &atv).unwrap_err().log_line(), "[play] refused service=appletv only=netflix");
        assert_eq!(guard(Some("appletv"), &Target::Netflix(1)).unwrap_err().log_line(), "[play] refused service=netflix only=appletv");
    }

    #[test]
    fn unknown_targets() {
        let args = [
            "https://example.com/x",
            "abc",
            "",
            "https://example.com/watch/123",
            "https://www.netflix.com/browse",
            "https://evilnetflix.com/watch/123",
            "99999999999999999999999",
        ];
        for arg in args {
            let e = parse_target(arg).expect_err(arg);
            assert!(!e.contains('\n'), "{arg}: {e}");
        }
    }

    /// DEF-PLAY-URL: the host comes from RFC 3986 parsing; `#`, `?`, `@` before the real host
    /// do not make another host look like the service.
    #[test]
    fn host_from_url_parsing() {
        let uuid = "00000000-0000-4000-8000-000000000001";
        let refused = [
            "https://x#.netflix.com/watch/123".to_string(),
            "https://evil.com?.netflix.com/watch/1".into(),
            "https://user@evil.com/watch/1".into(),
            "https://user@www.netflix.com/watch/1".into(),
            "https://user:pw@www.netflix.com/watch/1".into(),
            "https://evil.com\\.netflix.com/watch/1".into(),
            "https://evilnetflix.com/title/1".into(),
            "ftp://www.netflix.com/watch/1".into(),
            "javascript://www.netflix.com/watch/1".into(),
            format!("https://x#.disneyplus.com/play/{uuid}"),
            format!("https://evil.com?.disneyplus.com/play/{uuid}"),
            format!("https://user@www.disneyplus.com/play/{uuid}"),
            format!("https://evildisneyplus.com/play/{uuid}"),
            format!("https://www.netflix.com/browse/entity-{uuid}"),
            "https://www.disneyplus.com/watch/123".into(),
        ];
        for arg in &refused {
            let e = parse_target(arg).expect_err(arg);
            assert!(!e.contains('\n'), "{arg}: {e}");
        }
        for arg in ["https://www.NETFLIX.com/watch/123", "HTTPS://Netflix.COM/title/123", "https://www.netflix.com:443/watch/123?x=@evil.com#y"] {
            assert_eq!(parse_target(arg), Ok(Target::Netflix(123)), "{arg}");
        }
        for arg in [format!("https://www.DisneyPlus.com/play/{uuid}"), format!("https://www.disneyplus.com/play/{uuid}?a=b#c")] {
            match parse_target(&arg) {
                Ok(Target::Disney(t)) => assert_eq!(t, disney_play::TitleRef::Deeplink(uuid.into()), "{arg}"),
                other => panic!("{arg}: {other:?}"),
            }
        }
    }

    /// DSN-AUDIO-PREF-R2: `play` logs the default audio line of an opened Disney+ title once; a
    /// title without `audio_source` (trailer) has no line.
    #[test]
    fn disney_audio_line_from_play() {
        let lines = |audio_source| {
            let mut source = testcontent::sintel().source();
            source.audio[0].lang = "cmn-TW".into();
            let cfg = omniplay::trailer::config(Vec::new(), 0, true);
            let o = omniplay::browse::Opened { source, cfg, link: Link::fake(), audio_source, quality: None, ads: None };
            let mut lines = Vec::new();
            disney_parts(o, |l| lines.push(l));
            lines
        };
        assert_eq!(lines(Some("profile")), ["[disney] audio default lang=cmn-TW source=profile"]);
        assert!(lines(None).is_empty());
    }

    /// The error line does not show the query or fragment of the argument.
    #[test]
    fn error_without_query_and_fragment() {
        let e = parse_target("https://example.com/x?token=secret#frag").expect_err("example");
        assert!(e.contains("https://example.com/x") && !e.contains("secret") && !e.contains("frag"), "{e}");
    }

    /// The error line does not show the userinfo: only scheme, host and path.
    #[test]
    fn error_without_userinfo() {
        for arg in ["https://user:pw@evil.com/x", "user:pw@evil.com/x?q=1"] {
            let e = parse_target(arg).expect_err(arg);
            assert!(e.contains("evil.com/x") && !e.contains("user") && !e.contains("pw"), "{arg}: {e}");
        }
    }

    /// DEF-PLAY-URL-WS: the argument is cleaned as the `url` crate does (leading and trailing
    /// spaces and C0 controls, tab, CR, LF), and the error line never shows the userinfo.
    #[test]
    fn cleaned_like_url_crate() {
        let refused = [
            " https://user:pw@evil.com/x",
            "\thttps://user:pw@evil.com/x",
            "https://us\ner:pw@evil.com/x",
            "https://user:pw@[bad",
            " https:\\\\user:pw@evil.com/x",
            "https:user:pw@evil.com/x",
        ];
        for arg in refused {
            let e = parse_target(arg).expect_err(arg);
            assert!(!e.contains("user") && !e.contains("pw") && !e.contains('\n'), "{arg:?}: {e}");
        }
        for arg in ["  https://www.netflix.com/watch/123  ", "\nhttps://www.netf\tlix.com/watch/1\r\n23\u{1}"] {
            assert_eq!(parse_target(arg), Ok(Target::Netflix(123)), "{arg:?}");
        }
        assert_eq!(shown_arg("https://user:pw@[bad"), "https://<redacted>@[bad");
        assert_eq!(shown_arg("https://example.com/x?a=b@c"), "https://example.com/x");
    }

    /// Only `<scheme>://` at the start counts as a scheme; `://` in the query does not.
    #[test]
    fn scheme_only_at_start() {
        assert_eq!(parse_target("www.netflix.com/watch/1?r=https://x"), Ok(Target::Netflix(1)));
        assert_eq!(scheme_len("https://x"), Some(8));
        for arg in ["www.netflix.com/watch/1?r=https://x", "1http://x", "://x", "a b://x"] {
            assert_eq!(scheme_len(arg), None, "{arg}");
        }
    }
}
