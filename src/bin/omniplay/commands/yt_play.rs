//! yt-play <video id> [secs] [--max-height <px>]: play a YouTube video (Y-PLAY, Y-PLAY-WIRE).
//!
//! `youtube_play::open`: helper, `player` request, format choice, `n` transform, then the SABR
//! connection (`youtube_media`) as the engine `Source`, in the playback window. Playback
//! statistics follow the engine's real position and state (`StatsReporter`). A video with
//! an ad item that cannot be played stops before any SABR request (REQ-YT-028); the pre-roll ads
//! play first, each in an engine of its own (Y-ADS-PLAY). At a mid-roll break with ads the video's
//! engine stops, the ads play the same way, and a new engine goes on with the video from the
//! break (Y-ADS-MIDROLL). No cookie, token or full URL
//! goes to the log. `[secs]` ends the playback after that many seconds of the video (without the ads). `--max-height` limits
//! the video height (default 1080).
//! Errors print one line on stderr and exit 1; a bad command line exits 2.
use anyhow::{Result, bail};
use omniplay::engine::{Engine, Options};
use omniplay::playreport::{Link, PlayReport, Title};
use omniplay::service::ServiceId;
use omniplay::ui::{self, Retry, Session};
use omniplay::youtube_login;
use omniplay::youtube_subs;
use omniplay::nfsource::Source;
use omniplay::youtube_ads::{AdRun, Phase, AD_FAILED_MSG};
use omniplay::youtube_play::{self, AdStage, Config, Midroll, Midrolls, UreqHttp};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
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

/// The message of a failed stage: an ad stage shows `ui::ad_error_text`, never the network hint
/// (decision 226). The real reason goes to the log.
fn stage_error(is_ad: bool, text: String) -> String {
    if !is_ad {
        return text;
    }
    eprintln!("[yt-play] ad stage error: {text}");
    ui::ad_error_text(&text).into()
}

/// What stopped the engine of a stage. For an ad a network error counts too (lead decision 240):
/// the watchdog may not have seen it yet. The video pauses on one, and `paused` tells it.
fn stage_failure(is_ad: bool, fatal: Option<String>, net: Option<String>) -> Option<String> {
    fatal.or(net.filter(|_| is_ad))
}

/// The `ui::Config::subs_later` of a video stage.
type SubsLater = Box<dyn FnOnce() -> Vec<ui::SubSource> + Send>;

/// One stage of the playback.
enum Stage {
    /// An ad, with the ad break it belongs to.
    Ad(AdStage, Arc<AdRun>),
    Video(Source),
    /// The video after the ads of the break at `pos_ms`, from `resume_us` on.
    Resume { pos_ms: i64, resume_us: i64 },
}

/// The mid-roll breaks as the stages use them: [`Midrolls`], or the breaks of a test.
trait Breaks: Send + Sync {
    /// `Midrolls::due`.
    fn due(&self, paused: bool) -> Option<Midroll>;
    /// `Midrolls::resume`.
    fn resume(&self, pos_ms: i64, resume_us: i64) -> std::result::Result<Source, youtube_play::Error>;
}

impl Breaks for Midrolls {
    fn due(&self, paused: bool) -> Option<Midroll> {
        Midrolls::due(self, paused)
    }

    fn resume(&self, pos_ms: i64, resume_us: i64) -> std::result::Result<Source, youtube_play::Error> {
        Midrolls::resume(self, pos_ms, resume_us)
    }
}

/// The stages of one run and what they share. `start_next` starts the engine of the next stage;
/// `stage_over` runs when an engine is finished (the ad reports follow it).
struct StageCtx {
    queue: Mutex<VecDeque<Stage>>,
    /// The ad breaks played so far; the last one is the one of the ad that plays.
    runs: Mutex<Vec<Arc<AdRun>>>,
    midrolls: Option<Arc<dyn Breaks>>,
    reporter: Arc<omniplay::youtube_play::StatsReporter>,
    /// What is left of `[secs]` when the next engine of the video starts.
    left: Mutex<Option<Duration>>,
    /// When the engine of the video started.
    video_since: Mutex<Option<Instant>>,
    paused: Arc<Mutex<Option<String>>>,
    /// Counts the started stages: the watchdog of an older stage ends when it changes.
    generation: Arc<AtomicUsize>,
    /// An ad stage failed, with its message: the whole play stops, no later stage starts.
    ad_failed: Arc<OnceLock<&'static str>>,
    /// The engine that runs (or ran last) plays an ad.
    in_ad: AtomicBool,
    /// When the last stage's engine was finished (for the gap between 2 stages, in the log).
    t_end: Mutex<Option<Instant>>,
    /// The subtitle tracks of the video and the `Http` they are downloaded with (REQ-YT-210 (d)):
    /// each video stage gets its own list, the ads none.
    captions: Mutex<Option<(youtube_subs::Captions, Arc<dyn youtube_play::Http + Send + Sync>)>>,
}

fn stage_config(subs_later: Option<SubsLater>) -> ui::Config {
    ui::Config {
        title: "omniplay yt-play".into(),
        bar_title: ui::BarTitle::movie("YouTube"),
        subs: Vec::new(),
        subs_later,
        sub_lang: ui::sub_lang(),
        sub_memory: None,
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
    fn new(reporter: Arc<omniplay::youtube_play::StatsReporter>, midrolls: Option<Arc<dyn Breaks>>, secs: Option<u64>) -> StageCtx {
        StageCtx {
            queue: Mutex::default(),
            runs: Mutex::default(),
            midrolls,
            reporter,
            left: Mutex::new(secs.map(Duration::from_secs)),
            video_since: Mutex::default(),
            paused: Arc::default(),
            generation: Arc::default(),
            ad_failed: Arc::default(),
            in_ad: AtomicBool::new(false),
            t_end: Mutex::default(),
            captions: Mutex::default(),
        }
    }

    /// The subtitle list of a video stage (REQ-YT-210 (d)): the tracks of the video, as the browse
    /// window gives them. None: no captions (no PO token), or an ad stage.
    fn video_subs(&self) -> Option<SubsLater> {
        let c = self.captions.lock().unwrap_or_else(|e| e.into_inner());
        c.as_ref().map(|(c, http)| youtube_subs::subs_later(Some(c.clone()), http.clone()))
    }

    /// The ads of one break, then `video`.
    fn enqueue(&self, ads: Vec<AdStage>, run: Option<Arc<AdRun>>, video: Stage) {
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(run) = run {
            q.extend(ads.into_iter().map(|a| Stage::Ad(a, run.clone())));
        }
        q.push_back(video);
    }

    /// The video is at a mid-roll break: the ads are next, then the video from there.
    fn at_break(&self, m: Midroll) {
        let since = self.video_since.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let (Some(t), Some(left)) = (since, self.left.lock().unwrap_or_else(|e| e.into_inner()).as_mut()) {
            *left = left.saturating_sub(t.elapsed());
        }
        self.enqueue(m.stages, Some(m.run), Stage::Resume { pos_ms: m.pos_ms, resume_us: m.resume_us });
    }

    /// The link of a video stage: the statistics follow the engine until the video is at a break;
    /// then `over` ends the stage.
    fn video_link(self: &Arc<Self>, over: Arc<AtomicBool>) -> Link {
        let me = self.clone();
        Link::observer(Arc::new(move |s| {
            if over.load(Ordering::SeqCst) {
                return;
            }
            if let Some(m) = me.midrolls.as_ref().and_then(|x| x.due(s.paused)) {
                me.at_break(m);
                over.store(true, Ordering::SeqCst);
                return;
            }
            me.reporter.observe(s);
        }))
    }

    /// The next stage. After a skip the ads that are left do not play (REQ-YT-081): the video is next.
    fn next_queued(&self) -> std::result::Result<Stage, String> {
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            match q.pop_front().ok_or("no stage left")? {
                Stage::Ad(a, run) if run.phase() != Phase::Ad => a.close(),
                s => return Ok(s),
            }
        }
    }

    /// The video after the ads of the break at `pos_ms`; its statistics go on from `resume_us`.
    fn resumed(&self, pos_ms: i64, resume_us: i64) -> std::result::Result<Source, String> {
        let m = self.midrolls.as_ref().ok_or("no mid-roll break")?;
        self.reporter.resume_at(resume_us as f64 / 1e6);
        m.resume(pos_ms, resume_us).map_err(|e| e.to_string())
    }

    fn start_next(self: &Arc<Self>) -> std::result::Result<Session, String> {
        if let Some(msg) = self.ad_failed.get() {
            return Err(msg.to_string());
        }
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let stage = self.next_queued()?;
        let t0 = Instant::now();
        let (stage, resume_us) = match stage {
            Stage::Resume { pos_ms, resume_us } => {
                (Stage::Video(self.resumed(pos_ms, resume_us)?), Some(resume_us))
            }
            s => (s, None),
        };
        let left = *self.left.lock().unwrap_or_else(|e| e.into_inner());
        let (source, link, limit_secs, ad_stage, name, ad_run, stage_over) = match stage {
            Stage::Ad(a, run) => {
                {
                    let mut runs = self.runs.lock().unwrap_or_else(|e| e.into_inner());
                    if runs.last().is_none_or(|r| !Arc::ptr_eq(r, &run)) {
                        runs.push(run.clone());
                    }
                }
                let obs = run.clone();
                let link = Link::observer(Arc::new(move |s| obs.observe(&s)));
                self.in_ad.store(true, Ordering::SeqCst);
                (a.source, link, f64::INFINITY, Some((a.n, a.m)), format!("ad {}/{}", a.n, a.m), Some(run), None)
            }
            Stage::Video(src) => {
                self.in_ad.store(false, Ordering::SeqCst);
                let over: Arc<AtomicBool> = Arc::default();
                (src, self.video_link(over.clone()), left.map_or(f64::INFINITY, |s| s.as_secs_f64()), None, "video".to_string(), None, Some(over))
            }
            Stage::Resume { .. } => unreachable!("replaced by a video stage above"),
        };
        let no_audio = omniplay::userenv::flag(omniplay::userenv::NO_AUDIO);
        let (engine, mut view) = Engine::start(Options { limit_secs, no_audio, inject_decode_err: Vec::new(), content: source })
            .map_err(|e| stage_error(ad_stage.is_some(), omniplay::engine::start_error_text(&e, "無法開始下載影片。請檢查網路後重新播放。")))?;
        let gap = self.t_end.lock().unwrap_or_else(|e| e.into_inner()).map(|t| t.elapsed().as_millis());
        eprintln!("[yt-play] stage {name} engine started in {} ms, {} ms after the last stage's engine finished", t0.elapsed().as_millis(), gap.map_or("-".into(), |g| g.to_string()));
        if let Some(us) = resume_us {
            view.seek(us as f64 / 1e6);
        }
        if ad_stage.is_none() {
            *self.video_since.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        }
        if ad_stage.is_none()
            && let Some(left) = left
        {
            let (stopper, paused, gen_now) = (engine.stopper(), self.paused.clone(), self.generation.clone());
            spawn_deadline(left, move || {
                // The video stopped for the ads of a break: its next engine has its own deadline.
                if gen_now.load(Ordering::SeqCst) != generation {
                    return;
                }
                eprintln!("[yt-play] {:.0} s deadline: stop", left.as_secs_f64());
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
                        let msg = *failed.get_or_init(|| AD_FAILED_MSG);
                        at_deadline(Some(msg.into()), &paused, || stopper.stop());
                    },
                );
            });
        }
        let report = PlayReport::new(link, Title::default());
        let cfg = if ad_stage.is_none() { stage_config(self.video_subs()).remembering(ServiceId::YouTube) } else { stage_config(None) };
        Ok(Session { engine, view, cfg, report: Some(report), ad_stage, ad_run, stage_over, speeds: &omniplay::atempo::SPEEDS_YOUTUBE })
    }

    /// An engine was finished. `via` is `stage` after an ad that played to its end; `error` is
    /// what stopped the engine (`stage_failure`). An ad that ended sends `completePings`, one that failed
    /// `errorPings` (the whole play stops, REQ-YT-084), one that was left `closePings`.
    fn stage_over(&self, via: &str, error: Option<&str>) {
        *self.t_end.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        if !self.in_ad.load(Ordering::SeqCst) {
            return;
        }
        if let Some(e) = error {
            // Also when the ad was at its end or was skipped: no other stage follows.
            self.ad_failed.get_or_init(|| ui::ad_error_text(e));
        }
        let Some(run) = self.runs.lock().unwrap_or_else(|e| e.into_inner()).last().cloned() else { return };
        if run.phase() != Phase::Ad {
            return;
        }
        match via {
            _ if self.ad_failed.get().is_some() => run.fail(),
            "stage" => {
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

/// The stderr line and the exit code when the video cannot be opened. There is no second try.
fn open_failed(e: &youtube_play::Error) -> (String, i32) {
    (e.to_string(), 1)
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
            let (msg, code) = open_failed(&e);
            eprintln!("{msg}");
            std::process::exit(code);
        }
    };
    let (v, au) = (&opened.video, &opened.audio);
    eprintln!("[yt-play] video itag={} height={} codec={} audio itag={} codec={}", v.itag, v.height, v.codec, au.itag, au.codec);
    let reporter = opened.reporter.clone();
    // The stages in order: the pre-roll ads, then the video. Each is
    // its own engine (Y-ADS-PLAY). The deadline `[secs]` counts from the start of the video.
    if let Some(m) = &opened.midrolls {
        m.enable();
    }
    let stages = Arc::new(StageCtx::new(reporter.clone(), opened.midrolls.clone().map(|m| m as Arc<dyn Breaks>), a.secs));
    *stages.captions.lock().unwrap_or_else(|e| e.into_inner()) = Some((opened.captions.clone(), http.clone() as Arc<dyn youtube_play::Http + Send + Sync>));
    stages.enqueue(opened.stages, opened.run, Stage::Video(opened.source));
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
        let net = engine.stopper().net_error();
        let report = engine.finish();
        print!("{report}");
        eprintln!("[yt-play] engine finished via={via}");
        let is_ad = st.in_ad.load(Ordering::SeqCst);
        let error = stage_failure(is_ad, report.error, net);
        st.stage_over(via, error.as_deref());
        *le.lock().unwrap_or_else(|e| e.into_inner()) = error.map(|e| stage_error(is_ad, e));
    });
    let (next, le) = (stages.clone(), last_error.clone());
    let retry = Retry {
        id: 0,
        // No retry: a failed play shows its message and the window closes.
        restart: Arc::new(|_| Err("not supported".into())),
        finish,
        set_stopper: Box::new(|_| {}),
        interrupted: || false,
        // The next stage did not start, as at a mid-roll break that stops the play: exit code 1.
        failed: Box::new(move |m| *le.lock().unwrap_or_else(|e| e.into_inner()) = Some(m.to_string())),
        next_stage: Some(Arc::new(move |_| next.start_next())),
    };
    let res = ui::run_retry(first, Instant::now(), retry);
    reporter.finish();
    for run in stages.runs.lock().unwrap_or_else(|e| e.into_inner()).iter() {
        run.finish();
    }
    opened.media.close_all();
    res?;
    let (e, p) = (last_error.lock().unwrap_or_else(|e| e.into_inner()).take(), stages.paused.lock().unwrap_or_else(|e| e.into_inner()).take());
    run_result(e, p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use omniplay::nfsource::{SegmentProvider, Track};
    use omniplay::youtube_ads::{AdBreak, BreakVerdict, MidrollGate};
    use std::sync::atomic::AtomicI64;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    /// REQ-YT-194 (b).
    #[test]
    fn a_members_only_video_prints_its_message_and_exits_1() {
        assert_eq!(open_failed(&youtube_play::Error::MembersOnly), ("這是頻道會員專屬的影片，加入會員後才能看。".to_string(), 1));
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
        assert_eq!(stage_error(true, hint.into()), AD_FAILED_MSG);
        assert_eq!(stage_error(true, youtube_play::ADS_MSG.into()), youtube_play::ADS_MSG, "an ad that cannot be played");
        assert_eq!(stage_error(false, hint.into()), hint);
    }

    #[test]
    fn the_ad_watchdog_ends_with_its_stage() {
        let n = std::cell::Cell::new(0);
        watch_ad_stage(Duration::from_millis(1), || None, || { n.set(n.get() + 1); n.get() < 4 }, |_| panic!("no error"));
        assert_eq!(n.get(), 4);
    }

    struct NoLicense;
    impl omniplay::nfsource::LicenseProvider for NoLicense {
        fn license(&mut self, _: &mut omniplay::cdm::Cdm, _: &[u8]) -> Result<()> {
            Ok(())
        }
        fn release(&mut self) -> bool {
            true
        }
    }

    struct NoHttp;
    impl youtube_play::Http for NoHttp {
        fn request(&self, _: &str, _: &str, _: &[(String, String)], _: Option<&str>) -> std::result::Result<String, youtube_play::Error> {
            Ok(String::new())
        }
    }

    fn source(name: &str) -> Source {
        let track = || omniplay::nfsource::Track { url: String::new(), sidx: None };
        let audio = vec![omniplay::nfsource::AudioSource { lang: "und".into(), name: "audio".into(), track: track() }];
        Source { name: name.into(), video: track(), video_alternates: Vec::new(), audio, pssh: Vec::new(), license: Box::new(NoLicense) }
    }

    /// A break at 30 s with 2 ads, the first one with a skip time of 5 s.
    fn midroll(client: &youtube_play::Client) -> Midroll {
        let ad = |id: &str| omniplay::youtube_ads::Ad { video_id: id.into(), length_ms: Some(10_000), skip_ms: Some(5000), pings: Default::default(), stream: None };
        let sender = omniplay::youtube_ads::PingSender::start(Arc::new(NoHttp), client.clone(), |_| {});
        let run = Arc::new(AdRun::new(vec![ad("ad1"), ad("ad2")], "N", sender, |_| {}));
        let stages = (1..=2).map(|n| AdStage { source: source(&format!("ad{n}")), n, m: 2 }).collect();
        Midroll { pos_ms: 30_000, resume_us: 30_000_000, stages, run }
    }

    fn ctx(secs: Option<u64>) -> (Arc<StageCtx>, youtube_play::Client) {
        let client = youtube_play::Client::new("UA", &[], &serde_json::json!({"client": {"clientName": "WEB", "clientVersion": "2.0"}})).unwrap();
        let stats = youtube_play::Stats::new(youtube_play::Tracking { playback_url: None, watchtime_url: None });
        let reporter = youtube_play::StatsReporter::start(stats, 120.0, Arc::new(NoHttp), client.clone(), |_| {});
        (Arc::new(StageCtx::new(reporter, None, secs)), client)
    }

    fn names(c: &StageCtx) -> Vec<String> {
        std::iter::from_fn(|| c.next_queued().ok())
            .map(|s| match s {
                Stage::Ad(a, _) => a.source.name,
                Stage::Video(s) => s.name,
                Stage::Resume { pos_ms, resume_us } => format!("resume {pos_ms} {resume_us}"),
            })
            .collect()
    }

    /// Y-ADS-MIDROLL: at the break the ads are next, then the video from there; the time the video
    /// played is taken from `[secs]`, the time of the ads is not.
    #[test]
    fn a_midroll_break_queues_its_ads_and_then_the_video() {
        let (c, client) = ctx(Some(60));
        c.enqueue(Vec::new(), None, Stage::Video(source("video")));
        assert_eq!(names(&c), ["video"]);
        *c.video_since.lock().unwrap() = Some(Instant::now() - Duration::from_secs(20));
        c.at_break(midroll(&client));
        let left = c.left.lock().unwrap().unwrap().as_secs_f64();
        assert!((39.0..=40.0).contains(&left), "{left}");
        assert!(c.video_since.lock().unwrap().is_none());
        assert_eq!(names(&c), ["ad1", "ad2", "resume 30000 30000000"]);
    }

    /// REQ-YT-081: after a skip in ad 1 the video is next.
    #[test]
    fn a_skip_in_a_midroll_ad_goes_to_the_video() {
        let (c, client) = ctx(None);
        let m = midroll(&client);
        let run = m.run.clone();
        c.at_break(m);
        assert!(matches!(c.next_queued(), Ok(Stage::Ad(a, _)) if a.n == 1));
        let at = |s| omniplay::playreport::Snapshot { position_s: Some(s), paused: false, ended: false, audio_track: 0, seeks: 0 };
        run.observe(&at(0.0));
        run.observe(&at(5.0));
        assert!(run.skip());
        assert_eq!(names(&c), ["resume 30000 30000000"]);
    }

    /// Fragments of 2 s; notes the ones it gave.
    #[derive(Default)]
    struct TwoS(Mutex<Vec<usize>>);
    impl omniplay::nfsource::SegmentProvider for TwoS {
        fn service(&self) -> &'static str {
            "test"
        }
        fn load(&self) -> Result<(Vec<u8>, omniplay::seek_index::SegIndex)> {
            let fragments = (0..60).map(|i| omniplay::seek_index::Fragment { start: i * 2, dur: 2, offset: 0, size: 1 }).collect();
            Ok((Vec::new(), omniplay::seek_index::SegIndex { timescale: 1, fragments }))
        }
        fn begin(&self, _: Option<i64>) {}
        fn position(&self, _: i64) {}
        fn segment(&self, i: usize) -> Result<Option<Arc<[u8]>>> {
            self.0.lock().unwrap().push(i);
            Ok(Some(Arc::from([0u8])))
        }
        fn close(&self) {}
    }

    /// The breaks of a video of 120 s over the real gate, without a connection.
    struct GateBreaks {
        gate: Arc<MidrollGate>,
        tracks: [Track; 2],
        ready: Mutex<Option<Midroll>>,
    }
    impl GateBreaks {
        fn source(&self, wrap: impl Fn(&Track) -> Option<Track>) -> Source {
            let mut s = source("video");
            s.video = wrap(&self.tracks[0]).unwrap();
            s.audio[0].track = wrap(&self.tracks[1]).unwrap();
            s
        }
    }
    impl Breaks for GateBreaks {
        fn due(&self, paused: bool) -> Option<Midroll> {
            let (pos_ms, resume_us) = self.gate.reached(paused)?;
            if self.gate.stops_at(pos_ms) {
                let ready = self.ready.lock().unwrap().take()?;
                return Some(Midroll { pos_ms, resume_us, stages: Vec::new(), ..ready });
            }
            Some(Midroll { pos_ms, resume_us, ..self.ready.lock().unwrap().take()? })
        }
        fn resume(&self, pos_ms: i64, resume_us: i64) -> std::result::Result<Source, youtube_play::Error> {
            if self.gate.stops_at(pos_ms) {
                return Err(youtube_play::Error::Midroll);
            }
            self.gate.played(pos_ms);
            Ok(self.source(|t| self.gate.wrap_from(t, Some(resume_us))))
        }
    }

    /// The tracks of `src` as an engine starts them, and its clock.
    fn start_tracks(src: &Source) -> ([Arc<dyn SegmentProvider>; 2], Arc<AtomicI64>) {
        let clock = Arc::new(AtomicI64::new(omniplay::nfsource::CLOCK_UNSET));
        let tracks = [&src.video, &src.audio[0].track].map(|t| omniplay::nfsource::provider_of(&t.url).unwrap());
        for t in &tracks {
            t.load().unwrap();
            t.set_clock(clock.clone());
            t.begin(None);
        }
        (tracks, clock)
    }

    /// REQ-YT-083 (8): the video plays to 20 s, the user seeks to 50 s over the break at 30 s. Ad 1 and
    /// ad 2 play, then the video goes on at 50 s, not at 30 s. The stages run as in `run`, over the
    /// real gate, with a clock in place of the engine.
    #[test]
    fn a_seek_over_the_break_plays_its_ads_and_goes_on_where_the_user_went() {
        let (c, client) = ctx(None);
        let asked: Arc<Mutex<Vec<i64>>> = Arc::default();
        let a = asked.clone();
        let at = AdBreak { index: 1, pos_ms: 30_000, token: "T".into() };
        let gate = Arc::new(MidrollGate::new(&[at], Box::new(move |b, _| {
            a.lock().unwrap().push(b.pos_ms);
            BreakVerdict::Ads(Vec::new())
        })));
        gate.set_receiver(Box::new(|_, _| true));
        let given = [Arc::new(TwoS::default()), Arc::new(TwoS::default())];
        let tracks = given.clone().map(|g| Track { url: omniplay::nfsource::register_provider(g), sidx: None });
        let breaks = Arc::new(GateBreaks { gate: gate.clone(), tracks, ready: Mutex::new(Some(midroll(&client))) });
        let video = breaks.source(|t| gate.wrap(t));
        let c = Arc::new(StageCtx { midrolls: Some(breaks), ..Arc::into_inner(c).unwrap() });
        c.enqueue(Vec::new(), None, Stage::Video(video));
        let snap = |s: f64, seeks: u64| omniplay::playreport::Snapshot { position_s: Some(s), paused: false, ended: false, audio_track: 0, seeks };

        // The video to 20 s, then the seek.
        let Ok(Stage::Video(src)) = c.next_queued() else { panic!("the video is first") };
        let over: Arc<AtomicBool> = Arc::default();
        let report = PlayReport::new(c.video_link(over.clone()), Title::default());
        let (tracks, clock) = start_tracks(&src);
        for n in 0..=10usize {
            clock.store(n as i64 * 2_000_000, Ordering::SeqCst);
            assert!(tracks.iter().all(|t| t.segment(n).unwrap().is_some()));
            report.tick(snap(n as f64 * 2.0, 0));
        }
        assert!(!over.load(Ordering::SeqCst));
        tracks.iter().for_each(|t| t.begin(Some(50_000_000)));
        let waiting = tracks.clone().map(|t| std::thread::spawn(move || t.segment(25)));
        let t0 = Instant::now();
        while !over.load(Ordering::SeqCst) {
            assert!(t0.elapsed() < Duration::from_secs(10), "the stage of the video does not end");
            report.tick(snap(50.0, 1));
            std::thread::sleep(Duration::from_millis(5));
        }
        tracks.iter().for_each(|t| t.close());
        assert!(waiting.into_iter().all(|h| h.join().unwrap().unwrap().is_none()));
        c.stage_over("stage", None);

        // The ads, whole. The video gets nothing before their end.
        for n in 1..=2 {
            let Ok(Stage::Ad(a, run)) = c.next_queued() else { panic!("ad {n} is next") };
            assert_eq!(a.n, n);
            c.runs.lock().unwrap().push(run.clone());
            c.in_ad.store(true, Ordering::SeqCst);
            run.observe(&snap(0.0, 0));
            run.observe(&snap(10.0, 0));
            c.stage_over("stage", None);
        }
        c.in_ad.store(false, Ordering::SeqCst);
        for g in &given {
            assert_eq!(*g.0.lock().unwrap(), (0..=10).collect::<Vec<_>>());
        }

        // The video from 50 s, with the source `start_next` gives to its engine.
        let Ok(Stage::Resume { pos_ms, resume_us }) = c.next_queued() else { panic!("the video goes on") };
        assert_eq!((pos_ms, resume_us), (30_000, 50_000_000));
        let (tracks, _) = start_tracks(&c.resumed(pos_ms, resume_us).unwrap());
        tracks.iter().for_each(|t| t.begin(Some(resume_us)));
        assert!((25..30).all(|n| tracks.iter().all(|t| t.segment(n).unwrap().is_some())));
        for g in &given {
            assert_eq!(g.0.lock().unwrap()[11..], [25, 26, 27, 28, 29], "not from 30 s");
        }
        assert!(c.next_queued().is_err(), "nothing after the video");
        assert_eq!(*asked.lock().unwrap(), [30_000]);
        tracks.iter().for_each(|t| t.close());
    }

    /// Decision 242: the engine has the fragments up to 40 s when a break at 30 s is added whose answer
    /// is a stop. The stage of the video ends at 30 s, no stage follows, and the message is `MIDROLL_MSG`.
    #[test]
    fn an_added_break_that_stops_ends_the_play_at_its_position() {
        let (c, client) = ctx(None);
        let gate = Arc::new(MidrollGate::new(&[], Box::new(|_, _| BreakVerdict::Stop)));
        gate.set_receiver(Box::new(|_, _| true));
        let tracks = [(); 2].map(|_| Track { url: omniplay::nfsource::register_provider(Arc::new(TwoS::default())), sidx: None });
        let breaks = Arc::new(GateBreaks { gate: gate.clone(), tracks, ready: Mutex::new(Some(midroll(&client))) });
        let video = breaks.source(|t| gate.wrap(t));
        let c = Arc::new(StageCtx { midrolls: Some(breaks), ..Arc::into_inner(c).unwrap() });
        c.enqueue(Vec::new(), None, Stage::Video(video));
        let Ok(Stage::Video(src)) = c.next_queued() else { panic!("the video is first") };
        let over: Arc<AtomicBool> = Arc::default();
        let report = PlayReport::new(c.video_link(over.clone()), Title::default());
        let (tracks, clock) = start_tracks(&src);
        let to = |s: f64| {
            clock.store((s * 1e6) as i64, Ordering::SeqCst);
            report.tick(omniplay::playreport::Snapshot { position_s: Some(s), paused: false, ended: false, audio_track: 0, seeks: 0 });
            over.load(Ordering::SeqCst)
        };
        assert!(!to(28.0));
        assert!((0..20).all(|n| tracks.iter().all(|t| t.segment(n).unwrap().is_some())));
        gate.add(&[AdBreak { index: 1, pos_ms: 30_000, token: "T".into() }]);
        let t0 = Instant::now();
        while !gate.stops_at(30_000) {
            assert!(t0.elapsed() < Duration::from_secs(30), "the break is not asked for");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!to(29.958), "one frame before the break");
        assert!(to(30.0));
        tracks.iter().for_each(|t| t.close());
        c.stage_over("stage", None);
        assert_eq!(c.start_next().err().as_deref(), Some(omniplay::youtube_ads::MIDROLL_MSG));
        assert!(c.next_queued().is_err() && c.runs.lock().unwrap().is_empty(), "no ad, no video");
    }

    /// REQ-YT-084: an ad of a break that fails ends the whole play, the video does not go on.
    #[test]
    fn a_failed_midroll_ad_ends_the_play() {
        let (c, client) = ctx(None);
        let m = midroll(&client);
        c.runs.lock().unwrap().push(m.run.clone());
        c.at_break(m);
        assert!(matches!(c.next_queued(), Ok(Stage::Ad(..))));
        c.in_ad.store(true, Ordering::SeqCst);
        c.stage_over("stage", Some("broken"));
        assert_eq!(c.start_next().err().as_deref(), Some(AD_FAILED_MSG));
    }

    /// Lead decision 240: an ad before the video or of a break fails (decode, or segments that the
    /// watchdog has not seen missing yet), also when a skip came first: no next stage, `AD_FAILED_MSG`.
    #[test]
    fn no_stage_follows_an_ad_that_failed() {
        assert_eq!(stage_failure(false, None, Some("net".into())), None, "the video pauses");
        for (fatal, net) in [(Some("decode".to_string()), None), (None, Some("net".to_string()))] {
            for (preroll, skipped) in [(true, false), (true, true), (false, false), (false, true)] {
                let (c, client) = ctx(None);
                let m = midroll(&client);
                let run = m.run.clone();
                if preroll {
                    c.enqueue(m.stages, Some(m.run), Stage::Video(source("video")));
                } else {
                    c.at_break(m);
                }
                assert!(matches!(c.next_queued(), Ok(Stage::Ad(..))));
                c.runs.lock().unwrap().push(run.clone());
                c.in_ad.store(true, Ordering::SeqCst);
                for s in [0.0, 5.0] {
                    run.observe(&omniplay::playreport::Snapshot { position_s: Some(s), paused: false, ended: false, audio_track: 0, seeks: 0 });
                }
                if skipped {
                    assert!(run.skip());
                }
                let error = stage_failure(true, fatal.clone(), net.clone());
                c.stage_over("stage", error.as_deref());
                assert_eq!(c.start_next().err().as_deref(), Some(AD_FAILED_MSG), "preroll={preroll} skipped={skipped}");
                assert_eq!(names(&c).last().map(String::as_str), Some(if preroll { "video" } else { "resume 30000 30000000" }), "the video did not start");
            }
        }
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
