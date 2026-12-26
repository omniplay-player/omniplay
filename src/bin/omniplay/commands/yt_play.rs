//! yt-play <video id> [secs] [--max-height <px>]: play a YouTube video (Y-PLAY, Y-PLAY-WIRE).
//!
//! `youtube_play::open`: helper, `player` request, format choice, `n` transform, then the SABR
//! connection (`youtube_media`) as the engine `Source`, in the playback window. Playback
//! statistics follow the engine's real position and state (`StatsReporter`). A video with
//! an ad item that cannot be played stops before any SABR request (REQ-YT-028); the pre-roll ads
//! play first, each in an engine of its own (Y-ADS-PLAY). No cookie, token or full URL
//! goes to the log. `[secs]` ends the playback after that many seconds. `--max-height` limits
//! the video height (default 1080).
//! Errors print one line on stderr and exit 1; a bad command line exits 2.
use anyhow::{Result, bail};
use omniplay::engine::{Engine, Options};
use omniplay::playreport::{Link, PlayReport, Title};
use omniplay::ui::{self, Retry, Session};
use omniplay::youtube_login;
use omniplay::nfsource::Source;
use omniplay::youtube_ads::{AdRun, Phase};
use omniplay::youtube_play::{self, AdStage, Config, UreqHttp};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// At the deadline: note the network error that paused the downloads (if any), then stop.
/// A paused engine does not reach its own limit, so this ends the run (DEF-YT-SEEK-SABR).
fn at_deadline(net_error: Option<String>, paused: &Mutex<Option<String>>, stop: impl FnOnce()) {
    *paused.lock().unwrap_or_else(|e| e.into_inner()) = net_error;
    stop();
}

/// Call `f` after `after` of wall-clock time. The thread ends with the process.
fn spawn_deadline(after: Duration, f: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        std::thread::sleep(after);
        f();
    });
}

/// The result of the run: a fatal engine error, or a pause by a network error at the
/// deadline, is an error (exit code 1, with the reason). A normal end is `Ok` (exit code 0).
fn run_result(last_error: Option<String>, paused: Option<String>) -> Result<()> {
    match (last_error, paused) {
        (Some(e), _) => bail!("playback stopped: {e}"),
        (None, Some(p)) => bail!("playback paused at the deadline: {p}"),
        (None, None) => Ok(()),
    }
}

/// How often the ad watchdog reads the engine's network error.
const AD_WATCH_POLL: Duration = Duration::from_millis(250);

/// Watches an ad stage (DEF-YT-ADS-SABR-CTX). The video stage has `[secs]` as its end, but an ad
/// stage has none: an engine that paused on a transport error would wait for ever. `error`
/// reads the engine's network error, `alive` is false when the stage is over. At the first
/// error `fail` runs once with the text. Returns when the stage is over or `fail` ran.
fn watch_ad_stage(poll: Duration, error: impl Fn() -> Option<String>, alive: impl Fn() -> bool, fail: impl FnOnce(String)) {
    while alive() {
        if let Some(e) = error() {
            fail(e);
            return;
        }
        std::thread::sleep(poll);
    }
}

/// The message of a failed stage: an ad stage shows `ADS_MSG`, never the network hint (decision
/// 226). The real reason goes to the log.
fn stage_error(is_ad: bool, text: String) -> String {
    if !is_ad {
        return text;
    }
    eprintln!("[yt-play] ad stage error: {text}");
    youtube_play::ADS_MSG.into()
}

/// One stage of the playback: a pre-roll ad, or the video.
enum Stage {
    Ad(AdStage),
    Video(Source),
}

/// The stages of one run and what they share. `start_next` starts the engine of the next stage;
/// `stage_over` runs when an engine is finished (the ad reports follow it).
struct StageCtx {
    queue: Mutex<VecDeque<Stage>>,
    run: Option<Arc<AdRun>>,
    reporter: Arc<omniplay::youtube_play::StatsReporter>,
    secs: Option<u64>,
    paused: Arc<Mutex<Option<String>>>,
    /// Counts the started stages: the watchdog of an older stage ends when it changes.
    generation: Arc<AtomicUsize>,
    /// An ad stage failed (transport): the whole play stops, no later stage starts.
    ad_failed: Arc<AtomicBool>,
    /// The engine that runs (or ran last) plays an ad.
    in_ad: AtomicBool,
    /// When the last stage's engine was finished (for the gap between 2 stages, in the log).
    t_end: Mutex<Option<Instant>>,
}

fn stage_config() -> ui::Config {
    ui::Config {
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
    }
}

impl StageCtx {
    /// The next stage. After a skip the ads that are left do not play (REQ-YT-081): the video is next.
    fn next_queued(&self) -> std::result::Result<Stage, String> {
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            match q.pop_front().ok_or("no stage left")? {
                Stage::Ad(_) if self.run.as_ref().is_some_and(|r| r.phase() != Phase::Ad) => {}
                s => return Ok(s),
            }
        }
    }

    fn start_next(&self) -> std::result::Result<Session, String> {
        if self.ad_failed.load(Ordering::SeqCst) {
            return Err(youtube_play::ADS_MSG.into());
        }
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let stage = self.next_queued()?;
        let t0 = Instant::now();
        let (source, link, limit_secs, ad_stage, name, ad_run) = match stage {
            Stage::Ad(a) => {
                let run = self.run.clone().ok_or("ad stage without an ad run")?;
                let link = Link::observer(Arc::new(move |s| run.observe(&s)));
                self.in_ad.store(true, Ordering::SeqCst);
                (a.source, link, f64::INFINITY, Some((a.n, a.m)), format!("ad {}/{}", a.n, a.m), self.run.clone())
            }
            Stage::Video(src) => {
                let obs = self.reporter.clone();
                self.in_ad.store(false, Ordering::SeqCst);
                (src, Link::observer(Arc::new(move |s| obs.observe(s))), self.secs.map_or(f64::INFINITY, |s| s as f64), None, "video".to_string(), None)
            }
        };
        let no_audio = omniplay::userenv::flag(omniplay::userenv::NO_AUDIO);
        let (engine, view) = Engine::start(Options { limit_secs, no_audio, inject_decode_err: Vec::new(), content: source })
            .map_err(|e| stage_error(ad_stage.is_some(), omniplay::engine::start_error_text(&e, "無法開始下載影片。請檢查網路後重新播放。")))?;
        let gap = self.t_end.lock().unwrap_or_else(|e| e.into_inner()).map(|t| t.elapsed().as_millis());
        eprintln!("[yt-play] stage {name} engine started in {} ms, {} ms after the last stage's engine finished", t0.elapsed().as_millis(), gap.map_or("-".into(), |g| g.to_string()));
        if ad_stage.is_none()
            && let Some(secs) = self.secs
        {
            let (stopper, paused) = (engine.stopper(), self.paused.clone());
            spawn_deadline(Duration::from_secs(secs), move || {
                eprintln!("[yt-play] {secs} s deadline: stop");
                at_deadline(stopper.net_error(), &paused, || stopper.stop());
            });
        }
        if ad_stage.is_some() {
            let (stopper, paused, failed, gen_now) = (engine.stopper(), self.paused.clone(), self.ad_failed.clone(), self.generation.clone());
            let (s2, name) = (stopper.clone(), name.clone());
            std::thread::spawn(move || {
                watch_ad_stage(
                    AD_WATCH_POLL,
                    || s2.net_error(),
                    || gen_now.load(Ordering::SeqCst) == generation,
                    |e| {
                        eprintln!("[yt-play] stage {name} failed: {e}: stop (REQ-YT-084)");
                        failed.store(true, Ordering::SeqCst);
                        at_deadline(Some(youtube_play::ADS_MSG.into()), &paused, || stopper.stop());
                    },
                );
            });
        }
        let report = PlayReport::new(link, Title::default());
        Ok(Session { engine, view, cfg: stage_config(), report: Some(report), ad_stage, ad_run, speeds: &omniplay::atempo::SPEEDS_YOUTUBE })
    }

    /// An engine was finished. `via` is `stage` after an ad that played to its end; `error` is
    /// the engine's fatal error. An ad that ended sends `completePings`, one that failed
    /// `errorPings` (the whole play stops, REQ-YT-084), one that was left `closePings`.
    fn stage_over(&self, via: &str, error: Option<&str>) {
        *self.t_end.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        let Some(run) = &self.run else { return };
        if !self.in_ad.load(Ordering::SeqCst) || run.phase() != Phase::Ad {
            return;
        }
        match (via, error) {
            _ if self.ad_failed.load(Ordering::SeqCst) => run.fail(),
            (_, Some(_)) => run.fail(),
            ("stage", None) => {
                run.stage_ended();
            }
            _ => run.close(),
        }
    }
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
        ads: youtube_play::ads_enabled(),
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
    let paused: Arc<Mutex<Option<String>>> = Arc::default();
    // The stages in order: the pre-roll ads, then the video. Each is
    // its own engine (Y-ADS-PLAY). The deadline `[secs]` counts from the start of the video.
    let video_source = opened.source;
    let mut queue: std::collections::VecDeque<Stage> = opened.stages.into_iter().map(Stage::Ad).collect();
    queue.push_back(Stage::Video(video_source));
    let stages = Arc::new(StageCtx { queue: Mutex::new(queue), run: opened.run.clone(), reporter: reporter.clone(), secs: a.secs, paused: paused.clone(), generation: Arc::default(), ad_failed: Arc::default(), in_ad: AtomicBool::new(false), t_end: Mutex::new(None) });
    let first = match stages.start_next() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let last_error: Arc<Mutex<Option<String>>> = Arc::default();
    let le = last_error.clone();
    let st = stages.clone();
    let finish = Arc::new(move |engine: Engine, via: &str| {
        let report = engine.finish();
        print!("{report}");
        eprintln!("[yt-play] engine finished via={via}");
        st.stage_over(via, report.error.as_deref());
        *le.lock().unwrap_or_else(|e| e.into_inner()) = report.error.clone().map(|e| stage_error(st.in_ad.load(Ordering::SeqCst), e));
    });
    let next = stages.clone();
    let retry = Retry {
        id: 0,
        // No retry: a failed play shows its message and the window closes.
        restart: Arc::new(|_| Err("not supported".into())),
        finish,
        set_stopper: Box::new(|_| {}),
        interrupted: || false,
        failed: Box::new(|_| {}),
        next_stage: Some(Arc::new(move |_| next.start_next())),
    };
    let res = ui::run_retry(first, Instant::now(), retry);
    reporter.finish();
    if let Some(run) = &opened.run {
        run.finish();
    }
    opened.media.close_all();
    res?;
    let (e, p) = (last_error.lock().unwrap_or_else(|e| e.into_inner()).take(), paused.lock().unwrap_or_else(|e| e.into_inner()).take());
    run_result(e, p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn deadline_stops_a_paused_run_with_exit_code_1_and_the_reason() {
        let paused = Arc::new(Mutex::new(None));
        let (tx, rx) = std::sync::mpsc::channel();
        let (p2, t) = (paused.clone(), Instant::now());
        // The same wiring as `run`: the timer calls `at_deadline` with the engine's net error.
        spawn_deadline(Duration::from_millis(100), move || at_deadline(Some("網路中斷".into()), &p2, || tx.send(()).unwrap()));
        rx.recv_timeout(Duration::from_secs(5)).expect("the deadline stops the run");
        assert!(t.elapsed() >= Duration::from_millis(100));
        let e = run_result(None, paused.lock().unwrap().take()).unwrap_err();
        assert!(format!("{e:#}").contains("網路中斷"), "{e:#}");
    }

    #[test]
    fn an_ad_stage_that_pauses_on_a_network_error_fails_the_play() {
        let paused = Mutex::new(None);
        let polls = std::cell::Cell::new(0);
        let stopped = std::cell::Cell::new(false);
        watch_ad_stage(
            Duration::from_millis(1),
            || {
                polls.set(polls.get() + 1);
                (polls.get() >= 3).then(|| "網路中斷".to_string())
            },
            || true,
            |e| at_deadline(Some(e), &paused, || stopped.set(true)),
        );
        assert!(stopped.get());
        let e = run_result(None, paused.lock().unwrap().take()).unwrap_err();
        assert!(format!("{e:#}").contains("網路中斷"), "{e:#}");
    }

    #[test]
    fn a_failed_ad_stage_shows_the_ad_message_and_not_the_network_hint() {
        let hint = "無法開始下載影片。請檢查網路後重新播放。";
        assert_eq!(stage_error(true, hint.into()), youtube_play::ADS_MSG);
        assert_eq!(stage_error(false, hint.into()), hint);
    }

    #[test]
    fn the_ad_watchdog_ends_with_its_stage() {
        let n = std::cell::Cell::new(0);
        watch_ad_stage(Duration::from_millis(1), || None, || { n.set(n.get() + 1); n.get() < 4 }, |_| panic!("no error"));
        assert_eq!(n.get(), 4);
    }

    #[test]
    fn deadline_in_a_normal_run_is_exit_code_0() {
        let paused = Mutex::new(Some("old".to_string()));
        at_deadline(None, &paused, || {});
        assert!(run_result(None, paused.lock().unwrap().take()).is_ok());
        // A fatal engine error still wins.
        assert!(run_result(Some("x".into()), None).is_err());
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
