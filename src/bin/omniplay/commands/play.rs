//! play <url|id>: play a Netflix or Disney+ title in the window (G7-PLAY, D1-PLAY).
//! The argument picks the service (REQ-CLI-051, `parse_target`): a Netflix `/watch/<id>` or
//! `/title/<id>` URL, or a number (a Netflix id); a Disney+ URL (`/browse/entity-<id>`,
//! `/play/<id>`) or id (`entity-<id>` or the bare UUID). A URL is split per RFC 3986 and its
//! host picks the service (DEF-PLAY-URL). Anything else: 1 line on stderr,
//! exit code 2.
//!
//! Disney+ (`run_disney`, `disney_play`): login data and endpoints -> ad plan check ->
//! playback URL -> HLS playlists -> `Engine::start` with `DisneyLicense`; progress reports from
//! the playback screen through `Link::observer`. Errors before the window print a Chinese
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
//! Exit code: 0 after playback, 1 on an error, 2 for a URL or id of no known service,
//! 130 after Ctrl-C or SIGTERM.

use anyhow::{anyhow, bail, Result};
use omniplay::engine::{Engine, Options, Stopper};
use omniplay::msl::{self, Cookies, Msl, Site};
use omniplay::playreport::{Link, PlayReport, Title};
use omniplay::ui::{self, Restart, Retry, Session, SubSource, SubSrc};
use omniplay::{disney_play, netflix, nfsource, testcontent};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Subtitle language at start when OMNIPLAY_SUB_LANG is not set.
const DEFAULT_SUB_LANG: &str = "zh-Hant";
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
}

/// Service and title id of a `play` argument: a number (a Netflix id); a Disney+ id
/// (`disney_play::parse_id`); or an `http`/`https` URL, split per RFC 3986 by the `url` crate
/// (no `<scheme>://` at the start: `https://` is put in front). A URL with userinfo (`user@`) is
/// refused. The host (lowercase) picks the service: netflix.com or a subdomain, with
/// `/watch/<id>` or `/title/<id>` in the path; disneyplus.com or a subdomain
/// (`disney_play::parse_url` of scheme, host and path only). The error is the one line for the
/// user, without the userinfo, query and fragment of the argument (`shown_arg`). All steps use
/// the argument as the `url` crate reads it (`url_clean`).
fn parse_target(arg: &str) -> Result<Target, String> {
    let arg = url_clean(arg);
    let arg = arg.as_str();
    let unknown = || {
        let shown = shown_arg(arg);
        format!("無法播放：不認得的網址或 id：{shown}。可用：Netflix 的 /watch/<id> 或 /title/<id> 網址或數字 id；Disney+ 的 /browse/entity-<id> 或 /play/<id> 網址，或 entity-<id>。")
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
    Err(unknown())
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
    let opacity = omniplay::subs_render::bg_opacity(opacity);
    signal::install();
    match target {
        None => run_fake(opacity),
        Some(Target::Netflix(id)) => run_netflix(id, opacity),
        Some(Target::Disney(t)) => run_disney(t, opacity),
    }
}

fn run_disney(t: disney_play::TitleRef, opacity: u8) -> Result<()> {
    eprintln!("[play] service=disney title {} ({})", t.id(), t.kind());
    let net: Arc<dyn disney_play::Net> = Arc::new(disney_play::UreqNet::new());
    let account = disney_play::Account::connect(net, &omniplay::disney_auth::login_file())
        .map_err(|e| user_error(e, "無法連線到服務。請檢查網路後重新播放。"))?;
    let account = Arc::new(account);
    exit_if_interrupted();
    let since = Instant::now();
    // The same steps again after a retry: a new playback session id and progress reports.
    let open = Arc::new(move |account: &Arc<disney_play::Account>| -> Result<(nfsource::Source, ui::Config, PlayReport)> {
        let o = disney_play::open(account, &t).map_err(disney_error)?;
        let cfg = disney_config(t.id(), o.subs, audio_names(&o.source), opacity);
        let p = o.progress.clone();
        let report = PlayReport::new(Link::observer(Arc::new(move |s| p.observe(s))), Title::default());
        Ok((o.source, cfg, report))
    });
    let (source, cfg, report) = open(&account)?;
    exit_if_interrupted();
    let current = Current::default();
    let cur = current.clone();
    let restart: Restart = Arc::new(move |cancelled| {
        let (source, cfg, report) = open(&account).map_err(|e| e.to_string())?;
        if cancelled.load(Ordering::SeqCst) {
            return Err("cancelled".into());
        }
        start(source, cfg, report, &cur).map_err(|e| e.to_string())
    });
    play(0, source, cfg, report, since, restart, current)
}

/// A `disney_play` error before the window: a `PlayError` or a message of the playlist check
/// as it is (written for the user); anything else is logged, and the user gets a general message.
fn disney_error(e: anyhow::Error) -> anyhow::Error {
    if let Some(p) = e.downcast_ref::<disney_play::PlayError>() {
        eprintln!("[play] {p:?}");
        return anyhow!("{p}");
    }
    let msg = format!("{e:#}");
    if msg.starts_with("這部片") {
        return anyhow!("{msg}");
    }
    user_error(e, "無法開始播放。請檢查網路後重新播放。")
}

/// Playback screen settings of a Disney+ title. The HLS subtitle playlists are read in the
/// ui's background thread, as `test-hls`.
fn disney_config(id: &str, subs: Vec<(String, bool, String)>, audio: Vec<String>, opacity: u8) -> ui::Config {
    let list = move || -> Vec<SubSource> {
        let agent = testcontent::agent();
        let mut out = Vec::new();
        for (lang, forced, url) in subs {
            match omniplay::hls::subtitle_segments(&agent, &url) {
                Ok(segs) => out.push(SubSource { lang, forced, src: SubSrc::Segments(segs) }),
                Err(e) => eprintln!("[play] warning: subtitle playlist {lang} not read ({})", omniplay::seek_index::redact_queries(&format!("{e:#}"))),
            }
        }
        out
    };
    ui::Config {
        title: format!("omniplay play {id}"),
        // `disney_play::open` reads no title name, season or episode (REQ-UX-020: none shown).
        bar_title: ui::BarTitle::default(),
        subs: Vec::new(),
        subs_later: Some(Box::new(list)),
        sub_lang: env_sub_lang(),
        audio,
        sub_bg_opacity: opacity,
        test_content: false,
        exit_on_error: false,
        episodes: None,
    }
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
    let (source, title, ids) = netflix::open_title(msl.clone(), id).map_err(|e| user_error(e.detail, e.message))?;
    exit_if_interrupted();
    let cfg = ui_config(&title, audio_names(&source), opacity);
    // No catalog here: no bookmark (start at 0), no track id or request id (B4-WIRE).
    let new_report = move |msl: Arc<Msl>, ids| PlayReport::new(Link::netflix(msl, ids, ui_version.clone()), Title { video_id: id, ..Title::default() });
    let report = new_report(msl.clone(), ids);
    let current = Current::default();
    let cur = current.clone();
    // The same steps again after E123, on the program's one Msl (no second handshake).
    let restart: Restart = Arc::new(move |cancelled| {
        let (source, title, ids) = netflix::open_title(msl.clone(), id).map_err(|e| user_error(e.detail, e.message).to_string())?;
        if cancelled.load(Ordering::SeqCst) {
            return Err("cancelled".into());
        }
        let cfg = ui_config(&title, audio_names(&source), opacity);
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
        (source, fake_config("omniplay play --fake".into(), audio, opacity))
    };
    let since = Instant::now();
    let (source, cfg) = open();
    let new_report = || PlayReport::new(Link::fake(), Title::default());
    let current = Current::default();
    let cur = current.clone();
    let restart: Restart = Arc::new(move |_| {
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
        report.finish();
        user_error(e, "無法開始下載影片。請檢查網路後重新播放。")
    })?;
    *current.lock().unwrap_or_else(|e| e.into_inner()) = Some(report.clone());
    Ok(Session { engine, view, cfg, report: Some(report) })
}

/// Engine and playback screen. The license is requested on the engine's CDM thread and
/// released by `Engine::finish` on every path: window closed, `Q`, error screen closed,
/// Ctrl-C / SIGTERM, retry after E123 (the old engine is finished before the new one starts,
/// G7-RETRY). At the end of the title the last frame stays until the window closes.
/// `since`: when the start of the first attempt began (the retry gap counts from it).
/// Progress reports: each attempt's `PlayReport` is finished once, in `finish`, before
/// `Engine::finish` (so `stop` goes out before the license release, waiting at most 3 s).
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
            r.finish();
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
        };
        ui::run_retry(first, since, r)
    };
    drop(busy);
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

/// Subtitle language at start: OMNIPLAY_SUB_LANG, else `DEFAULT_SUB_LANG`.
fn env_sub_lang() -> String {
    omniplay::userenv::var(omniplay::userenv::SUB_LANG).unwrap_or_else(|| DEFAULT_SUB_LANG.into())
}

/// Playback screen settings of a Netflix title (`omniplay play`, `omniplay browse`).
/// `audio`: the audio track names of the engine source. `opacity`: subtitle box opacity.
/// No bar title: the manifest has no name (`browse` sets it from the catalog).
pub fn ui_config(title: &nfsource::NfTitle, audio: Vec<String>, opacity: u8) -> ui::Config {
    let subs = title.texts.iter().map(|t| SubSource { lang: t.lang.clone(), forced: t.forced, src: SubSrc::Url(t.url.clone()) }).collect();
    ui::Config {
        title: format!("omniplay play {}", title.movie_id),
        bar_title: ui::BarTitle::default(),
        subs,
        subs_later: None,
        sub_lang: env_sub_lang(),
        audio,
        sub_bg_opacity: opacity,
        test_content: false,
        exit_on_error: false,
        episodes: None,
    }
}

/// Playback screen settings of the Sintel test content (`play --fake`, `browse --fake`): the
/// subtitle tracks of the Sintel manifest, read in the ui's background thread. Bar title
/// `Sintel` (`browse` sets the fake catalog's names instead).
pub fn fake_config(title: String, audio: Vec<String>, opacity: u8) -> ui::Config {
    let list = || match testcontent::text_tracks() {
        Ok(t) => t.into_iter().map(|t| SubSource { lang: t.lang, forced: t.forced, src: SubSrc::Url(t.url) }).collect(),
        Err(e) => {
            eprintln!("[play] warning: cannot read the Sintel manifest ({e:#}); no subtitles");
            Vec::new()
        }
    };
    ui::Config { title, bar_title: ui::BarTitle::movie("Sintel"), subs: Vec::new(), subs_later: Some(Box::new(list)), sub_lang: env_sub_lang(), audio, sub_bg_opacity: opacity, test_content: true, exit_on_error: false, episodes: None }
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
                Action::Exit => unsafe { libc::_exit(INTERRUPTED_EXIT) },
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
