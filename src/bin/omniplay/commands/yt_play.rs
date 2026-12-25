//! yt-play <video id> [secs] [--max-height <px>]: play a YouTube video (Y-PLAY, Y-PLAY-WIRE).
//!
//! `youtube_play::open`: helper, `player` request, format choice, `n` transform, then the SABR
//! connection (`youtube_media`) as the engine `Source`, in the playback window. Playback
//! statistics follow the engine's real position and state (`StatsReporter`). A video with
//! `adPlacements` stops before any SABR request (REQ-YT-028). No cookie, token or full URL
//! goes to the log. `[secs]` ends the playback after that many seconds. `--max-height` limits
//! the video height (default 1080).
//! Errors print one line on stderr and exit 1; a bad command line exits 2.
use anyhow::{Result, bail};
use omniplay::engine::{Engine, Options};
use omniplay::playreport::{Link, PlayReport, Title};
use omniplay::ui::{self, Retry, Session};
use omniplay::youtube_login;
use omniplay::youtube_play::{self, Config, UreqHttp};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The wall-clock deadline of `[secs]` is this much later than `secs`: the engine's own limit
/// counts time of the picture and ends a normal run first (start-up takes a few seconds).
const DEADLINE_GRACE: Duration = Duration::from_secs(3);

/// Call `stop` after `after` of wall-clock time. A paused engine does not reach its own
/// limit, so this ends the run (DEF-YT-SEEK-SABR). The thread ends with the process.
fn spawn_deadline(after: Duration, stop: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        std::thread::sleep(after);
        stop();
    });
}

const USAGE: &str = "usage: omniplay yt-play <video id> [secs] [--max-height <px>]";

/// Parsed command line.
#[derive(Debug, PartialEq, Eq)]
struct Args {
    id: String,
    secs: Option<u64>,
    max_height: Option<u32>,
}

fn parse(args: &[String]) -> Result<Args> {
    let mut id = None;
    let mut secs = None;
    let mut max_height = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--max-height" {
            let v = it.next().and_then(|v| v.parse::<u32>().ok()).filter(|v| *v > 0);
            match v {
                Some(v) => max_height = Some(v),
                None => bail!("--max-height needs a number of pixels\n{USAGE}"),
            }
        } else if a.starts_with('-') {
            bail!("unknown option: {a}\n{USAGE}");
        } else if id.is_none() {
            id = Some(a.clone());
        } else if secs.is_none() {
            secs = Some(a.parse::<u64>().map_err(|_| anyhow::anyhow!("secs is not a number: {a}\n{USAGE}"))?);
        } else {
            bail!("too many arguments\n{USAGE}");
        }
    }
    match id {
        Some(id) => Ok(Args { id, secs, max_height }),
        None => bail!("{USAGE}"),
    }
}

pub fn run(args: &[String]) -> Result<()> {
    let a = match parse(args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let http = Arc::new(UreqHttp::new());
    let cfg = Config {
        bg: omniplay::youtube_bg::Config::default(),
        http: &*http,
        cookies_file: youtube_login::cookies_file(),
        cache_dir: youtube_play::default_cache_dir(),
        max_height: a.max_height,
        log: youtube_play::log_stderr,
    };
    let opened = match youtube_play::open(&cfg, &a.id, http.clone()) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let (v, au) = (&opened.video, &opened.audio);
    eprintln!("[yt-play] video itag={} height={} codec={} audio itag={} codec={}", v.itag, v.height, v.codec, au.itag, au.codec);
    let reporter = opened.reporter.clone();
    let obs = reporter.clone();
    let report = PlayReport::new(Link::observer(Arc::new(move |s| obs.observe(s))), Title::default());
    let no_audio = omniplay::userenv::flag(omniplay::userenv::NO_AUDIO);
    let limit_secs = a.secs.map_or(f64::INFINITY, |s| s as f64);
    let (engine, view) = match Engine::start(Options { limit_secs, no_audio, inject_decode_err: Vec::new(), content: opened.source }) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{}", omniplay::engine::start_error_text(&e, "無法開始下載影片。請檢查網路後重新播放。"));
            std::process::exit(1);
        }
    };
    if let Some(secs) = a.secs {
        let stopper = engine.stopper();
        spawn_deadline(Duration::from_secs(secs) + DEADLINE_GRACE, move || {
            eprintln!("[yt-play] {secs} s deadline: stop");
            stopper.stop();
        });
    }
    let cfg = ui::Config {
        title: "omniplay yt-play".into(),
        bar_title: ui::BarTitle::movie("YouTube"),
        subs: Vec::new(),
        subs_later: None,
        sub_lang: String::new(),
        audio: Vec::new(),
        sub_bg_opacity: omniplay::subs_render::bg_opacity(None),
        test_content: false,
        exit_on_error: true,
        episodes: None,
        intro: None,
        recap: None,
    };
    let last_error: Arc<Mutex<Option<String>>> = Arc::default();
    let le = last_error.clone();
    let finish = Arc::new(move |engine: Engine, via: &str| {
        let report = engine.finish();
        print!("{report}");
        eprintln!("[yt-play] engine finished via={via}");
        *le.lock().unwrap_or_else(|e| e.into_inner()) = report.error.clone();
    });
    let retry = Retry {
        id: 0,
        // No retry: a failed play shows its message and the window closes.
        restart: Arc::new(|_| Err("not supported".into())),
        finish,
        set_stopper: Box::new(|_| {}),
        interrupted: || false,
        failed: Box::new(|_| {}),
    };
    let res = ui::run_retry(Session { engine, view, cfg, report: Some(report) }, Instant::now(), retry);
    reporter.finish();
    res?;
    if let Some(e) = last_error.lock().unwrap_or_else(|e| e.into_inner()).take() {
        bail!("playback stopped: {e}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn deadline_fires_without_the_engine() {
        let (tx, rx) = std::sync::mpsc::channel();
        let t = Instant::now();
        spawn_deadline(Duration::from_millis(100), move || tx.send(()).unwrap());
        rx.recv_timeout(Duration::from_secs(5)).expect("the deadline fires");
        assert!(t.elapsed() >= Duration::from_millis(100));
    }

    #[test]
    fn parses_id_secs_and_max_height() {
        assert_eq!(parse(&v(&["abc"])).unwrap(), Args { id: "abc".into(), secs: None, max_height: None });
        assert_eq!(
            parse(&v(&["abc", "60", "--max-height", "720"])).unwrap(),
            Args { id: "abc".into(), secs: Some(60), max_height: Some(720) }
        );
        assert_eq!(parse(&v(&["--max-height", "480", "abc"])).unwrap().max_height, Some(480));
        for bad in [&[][..], &["a", "x"], &["a", "1", "2"], &["a", "--max-height"], &["a", "--max-height", "0"], &["a", "--nope"]] {
            assert!(parse(&v(bad)).is_err(), "{bad:?}");
        }
    }
}
