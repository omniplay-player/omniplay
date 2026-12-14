//! play <id|url>: play a Netflix title in the window (G7-PLAY).
//!
//! Steps: cookies (`msl::Cookies::load`; the program reads them and never prints them) ->
//! netflix.com -> MSL handshake -> manifest (from a CDM used only for that request) ->
//! `nfsource::from_manifest` (H.264 up to 1080p) -> `Engine::start` with `NetflixLicense`
//! (manifest and license again on the engine's own CDM) -> `ui` playback screen.
//! Errors before the window print a Chinese message (detail on the line before it).
//! Errors after it (license, E123, decode, network) show on the playback screen.
//! Env: NFVIEW_SUB_LANG (default zh-Hant), NFVIEW_NO_AUDIO=1,
//! NFVIEW_INJECT_NET_ERR=<start s>:<duration s>[:<scope>] (see `netinject`; `msl` makes the
//! manifest, license and release requests fail).
//! Exit code: 0 after playback, 1 on an error, 130 after Ctrl-C or SIGTERM.

use anyhow::{anyhow, bail, Result};
use nfplay::engine::{Engine, Options, Stopper};
use nfplay::msl::{self, Cookies, Msl, Site};
use nfplay::playreport::{Link, PlayReport, Title};
use nfplay::ui::{self, SubSource, SubSrc};
use nfplay::{netflix, nfsource};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// Subtitle language at start when NFVIEW_SUB_LANG is not set.
const DEFAULT_SUB_LANG: &str = "zh-Hant";
/// Exit code after Ctrl-C / SIGTERM (128 + SIGINT), as nfplay.
const INTERRUPTED_EXIT: i32 = 130;

pub fn run(args: &[String]) -> Result<()> {
    let [arg] = args else { bail!("usage: nfview play <id|url>") };
    nfplay::netinject::init();
    signal::install();
    let id = netflix::parse_id(arg)?;
    let cookies = Cookies::load().map_err(|e| user_error(e, "需要登入：找不到 Netflix 登入資料。請先執行 nfplay login，再重新播放。"))?;
    let site = Site::fetch(&cookies)
        .map_err(|e| user_error(e, "無法連線到 Netflix，或登入已失效。請檢查網路；仍然失敗時，執行 nfplay login 重新登入。"))?;
    exit_if_interrupted();
    let ui_version = site.ui_version.clone();
    eprintln!("site ok; MSL handshake...");
    let msl = Arc::new(Msl::handshake(cookies, msl::shared(site)).map_err(|e| user_error(e, "無法和 Netflix 建立播放連線。請檢查網路後重新播放。"))?);
    eprintln!("handshake ok");
    exit_if_interrupted();
    let (source, title, ids) = netflix::open_title(msl.clone(), id).map_err(|e| user_error(e.detail, e.message))?;
    exit_if_interrupted();
    // No catalog here: no bookmark (start at 0), no track id or request id (B4-WIRE).
    let report = PlayReport::new(Link::netflix(msl, ids, ui_version), Title { video_id: id, ..Title::default() });
    play(source, &title, report)
}

/// Engine and playback screen. The license is requested on the engine's CDM thread and
/// released by `Engine::finish` on every path: window closed, `Q`, error screen closed,
/// Ctrl-C / SIGTERM. At the end of the title the last frame stays until the window closes.
/// Progress reports: the player ticks `report`; it is finished once, before `Engine::finish`
/// (so `stop` goes out before the license release, waiting at most 3 s), on every path.
fn play(source: nfsource::Source, title: &nfsource::NfTitle, report: PlayReport) -> Result<()> {
    let no_audio = std::env::var("NFVIEW_NO_AUDIO").is_ok_and(|v| v == "1");
    let audio = source.audio.iter().map(|a| a.name.clone()).collect();
    let opts = Options { limit_secs: f64::INFINITY, no_audio, inject_decode_err: Vec::new(), content: source };
    let (engine, view) = match Engine::start(opts) {
        Ok(ev) => ev,
        Err(e) => {
            report.finish();
            return Err(user_error(e, "無法開始下載影片。請檢查網路後重新播放。"));
        }
    };
    signal::set_stopper(engine.stopper());
    let cfg = ui_config(title, audio);
    eprintln!("playing title {}", title.movie_id);
    // A Ctrl-C before the stopper was set: no window.
    let res = if signal::interrupted() { Ok(()) } else { ui::run_reported(view, cfg, Some(report.clone())) };
    report.finish();
    // Stops the threads, releases the license (CDM thread), joins the CDM thread (DEF-EXIT-SEGV).
    let report = engine.finish();
    print!("{report}");
    if signal::interrupted() {
        // Every CDM thread has ended, so exit() is safe.
        eprintln!("interrupted");
        std::process::exit(INTERRUPTED_EXIT);
    }
    res?;
    if let Some(e) = report.error {
        bail!("playback stopped: {e}");
    }
    Ok(())
}

/// Playback screen settings of a Netflix title (`nfview play`, `nfview browse`).
/// `audio`: the audio track names of the engine source.
pub fn ui_config(title: &nfsource::NfTitle, audio: Vec<String>) -> ui::Config {
    let subs = title.texts.iter().map(|t| SubSource { lang: t.lang.clone(), forced: t.forced, src: SubSrc::Url(t.url.clone()) }).collect();
    ui::Config {
        title: format!("nfview play {}", title.movie_id),
        subs,
        subs_later: None,
        sub_lang: std::env::var("NFVIEW_SUB_LANG").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| DEFAULT_SUB_LANG.into()),
        audio,
    }
}

/// Log the detail, return the Chinese message for the user.
pub fn user_error(e: anyhow::Error, msg: &str) -> anyhow::Error {
    eprintln!("[play] {}", nfplay::seek_index::redact_queries(&format!("{e:#}")));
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
/// releases the license, then the program exits with 130); the second one exits at once.
mod signal {
    use super::*;

    static PRESSES: AtomicU32 = AtomicU32::new(0);
    /// Set once the engine runs.
    static STOPPER: Mutex<Option<Stopper>> = Mutex::new(None);

    pub fn set_stopper(s: Stopper) {
        *STOPPER.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
    }

    pub fn install() {
        let r = ctrlc::set_handler(|| {
            if PRESSES.fetch_add(1, Ordering::SeqCst) > 0 {
                // _exit skips static destructors, which would crash a CDM still in use (DEF-EXIT-SEGV).
                unsafe { libc::_exit(INTERRUPTED_EXIT) };
            }
            eprintln!("[nfview] stopping: the license is released first; press Ctrl-C again to quit now");
            if let Some(s) = &*STOPPER.lock().unwrap_or_else(|e| e.into_inner()) {
                s.stop();
            }
        });
        if let Err(e) = r {
            eprintln!("[nfview] Ctrl-C handler not installed: {e}");
        }
    }

    pub fn interrupted() -> bool {
        PRESSES.load(Ordering::SeqCst) > 0
    }
}
