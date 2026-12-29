//! The opener of YouTube for the browse window (Y-UI-WATCH-PLAY).
//!
//! `opener` gives `browse::Opener`: on the start worker it calls `youtube_play::open` (the
//! player request, the format choice, the `n` transform, the SABR connection) with the same
//! settings as `omniplay yt-play`, and returns the engine source, the screen settings of the
//! player and the statistics link. The progress reports of YouTube are `StatsReporter`: the
//! observer link feeds them, and the end of the playback ends them (`browse::PlayEnd`; the last
//! ones go out in the background, `youtube_play::wait_sent` waits for them). The
//! pre-roll ads play first, each in an engine of its own (`browse::AdPlan`); an ad item that
//! cannot be played stops before any SABR request (REQ-YT-028, `youtube_play::Error::Ads`). At a
//! mid-roll break the video's engine stops, the ads play the same way, and a new engine goes on with
//! the video from there (`browse::AtBreak`, Y-ADS-MIDROLL-BROWSE). Nothing goes
//! to the log except the existing `youtube_play` lines: no cookie, token or URL.
use crate::browse::{AdPlan, AtBreak, Break, Opened, Opener, PlanStage, PlayEnd, StageSource};
use crate::nfsource::{LicenseProvider, Source};
use crate::playreport::{Link, Snapshot};
use crate::service::ServiceId;
use crate::ui;
use crate::youtube_ads::AdRun;
use crate::youtube_media::SabrMedia;
use crate::youtube_play::{self, AdStage, Config, Http, Midroll, Midrolls, Selected, StatsReporter, UreqHttp};
use crate::youtube_subs::Captions;
use anyhow::anyhow;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The `ui::Config::subs_later` type.
type SubsLater = Box<dyn FnOnce() -> Vec<ui::SubSource> + Send>;

/// The bar title when the title of the video is not known. The browse window sets the title of the
/// card in its place (`browse::App::play_bar`).
pub const BAR_TITLE: &str = "YouTube";

/// The resume second of the video the browse window starts next (`browse::start_work` sets it
/// before it calls the opener, which takes it). One start at a time.
static START: std::sync::Mutex<Option<(String, u32)>> = std::sync::Mutex::new(None);

/// `id` starts at `secs` (a resumed video).
pub fn set_start(id: &str, secs: u32) {
    *START.lock().unwrap_or_else(|e| e.into_inner()) = (secs > 0).then(|| (id.to_string(), secs));
}

/// The opener for `Options::youtube_opener`. `key.id` is the video id.
pub fn opener() -> Opener {
    Arc::new(|key| {
        let http = Arc::new(UreqHttp::new());
        let cfg = Config {
            bg: crate::youtube_bg::Config::default(),
            http: &*http,
            cookies_file: crate::youtube_login::cookies_file(),
            cache_dir: youtube_play::default_cache_dir(),
            max_height: None,
            ads: youtube_play::ads_enabled(),
            log: youtube_play::log_stderr,
        };
        // The error text is the message for the user (`youtube_play::Error` Display). The type stays:
        // `browse::StartError` reads it.
        let opened = youtube_play::open_sized(&cfg, &key.id, http.clone(), Some(window_viewport()))?;
        if let Some((_, secs)) = START.lock().unwrap_or_else(|e| e.into_inner()).take().filter(|(id, _)| *id == key.id) {
            opened.reporter.set_start(f64::from(secs));
        }
        if let Some(m) = &opened.midrolls {
            m.enable();
        }
        let video = Arc::new(Video {
            midrolls: opened.midrolls.map(|m| m as Arc<dyn Breaks>),
            reporter: opened.reporter,
            media: opened.media,
            qualities: opened.qualities,
            captions: opened.captions,
            settings: crate::settings::file(),
            http,
            runs: Mutex::default(),
        });
        video.open(opened.source, opened.stages, opened.run)
    })
}

/// The mid-roll breaks of the video: [`Midrolls`], or the ones of a test.
trait Breaks: Send + Sync {
    /// `Midrolls::due`.
    fn due(&self, paused: bool) -> Option<Midroll>;
    /// `Midrolls::resume`.
    fn resume(&self, pos_ms: i64, resume_us: i64) -> Result<Source, youtube_play::Error>;
}

impl Breaks for Midrolls {
    fn due(&self, paused: bool) -> Option<Midroll> {
        Midrolls::due(self, paused)
    }

    fn resume(&self, pos_ms: i64, resume_us: i64) -> Result<Source, youtube_play::Error> {
        Midrolls::resume(self, pos_ms, resume_us)
    }
}

/// What the stages of one play share.
struct Video {
    midrolls: Option<Arc<dyn Breaks>>,
    reporter: Arc<StatsReporter>,
    media: Arc<SabrMedia>,
    qualities: Vec<Selected>,
    captions: Captions,
    /// The settings file with the user's subtitle choice (`ui::SubMemory`).
    settings: PathBuf,
    http: Arc<dyn Http + Send + Sync>,
    /// The ads that played or play, before the video and at its breaks.
    runs: Mutex<Vec<Arc<AdRun>>>,
}

impl Video {
    /// The play: the pre-roll ads `ads` of `run`, then the video `source`, each in an engine of its
    /// own, as in `omniplay yt-play` (Y-ADS-PLAY-2B).
    fn open(self: &Arc<Self>, source: Source, ads: Vec<AdStage>, run: Option<Arc<AdRun>>) -> anyhow::Result<Opened> {
        let me = self.clone();
        let end = PlayEnd::new(move || me.finish());
        let mut rest = VecDeque::new();
        if let Some(run) = &run {
            rest.extend(self.ad_stages(ads, run));
        }
        rest.push_back(self.stage(Box::new(move || Ok(source)), None));
        let PlanStage { source, ad, cfg, link, quality, at_break, .. } = rest.pop_front().expect("the video is a stage");
        let source = source().map_err(|e| anyhow!(e))?;
        Ok(Opened { source, cfg, link, audio_source: None, quality, ads: Some(AdPlan { run, first: ad, at_break, rest, end }) })
    }

    /// A stage for each ad of 1 break.
    fn ad_stages(&self, ads: Vec<AdStage>, run: &Arc<AdRun>) -> Vec<PlanStage> {
        self.runs.lock().unwrap_or_else(|e| e.into_inner()).push(run.clone());
        let stage = |a: AdStage| {
            let r = run.clone();
            PlanStage {
                source: Box::new(move || Ok(a.source)),
                ad: Some((a.n, a.m)),
                start_us: None,
                cfg: config(None),
                link: Link::observer(Arc::new(move |s| r.observe(&s))),
                quality: None,
                at_break: None,
            }
        };
        ads.into_iter().map(stage).collect()
    }

    /// A stage of the video, up to its next mid-roll break or its end. The statistics follow the
    /// video only.
    fn stage(self: &Arc<Self>, source: StageSource, start_us: Option<i64>) -> PlanStage {
        let at_break = AtBreak::default();
        let (me, b) = (self.clone(), at_break.clone());
        let stopped: Arc<AtomicBool> = Arc::default();
        let (video, at, st) = (self.clone(), at_break.clone(), stopped.clone());
        let source = move || {
            let s = source()?;
            Ok(Source { license: Box::new(EngineEnd { inner: s.license, video, at_break: at, stopped: st }), ..s })
        };
        let subs = crate::youtube_subs::subs_later(Some(self.captions.clone()), self.http.clone());
        PlanStage {
            source: Box::new(source),
            ad: None,
            start_us,
            cfg: config(Some(subs)).with_memory(ui::SubMemory { service: ServiceId::YouTube, file: self.settings.clone() }),
            link: Link::observer(Arc::new(move |s| {
                // After an error the player still has its keys: nothing is played, nothing is sent.
                if !stopped.load(Ordering::SeqCst) {
                    me.observe(&b, s);
                }
            })),
            quality: Some(quality_hook(self.media.clone(), self.qualities.clone())),
            at_break: Some(at_break),
        }
    }

    /// The player state of one pass of the video.
    fn observe(self: &Arc<Self>, b: &AtBreak, s: Snapshot) {
        if b.is_over() {
            return;
        }
        match self.midrolls.as_ref().and_then(|m| m.due(s.paused)) {
            Some(m) => b.set(self.at_break(m)),
            None => self.reporter.observe(s),
        }
    }

    /// The ads of the break `m`, then the video from there with the same tracks.
    fn at_break(self: &Arc<Self>, m: Midroll) -> Break {
        let Midroll { pos_ms, resume_us, stages, run } = m;
        let mut stages = VecDeque::from(self.ad_stages(stages, &run));
        // Before the ads: a stop during them is no stop of the video (no last `watchtime`).
        self.reporter.resume_at(resume_us as f64 / 1e6);
        let me = self.clone();
        // Runs when the ads are over: only then the break counts as played.
        let source = move || {
            let breaks = me.midrolls.as_ref().ok_or("no mid-roll break")?;
            breaks.resume(pos_ms, resume_us).map_err(|e| e.to_string())
        };
        stages.push_back(self.stage(Box::new(source), Some(resume_us)));
        Break { run, stages, resume_s: resume_us as f64 / 1e6 }
    }

    /// The play is over: the last statistics and ad reports go out, the connection closes. This
    /// runs on the UI thread and does not wait for the reports: `youtube_play::wait_sent` does.
    fn finish(&self) {
        self.reporter.close();
        let reporter = self.reporter.clone();
        youtube_play::wait_later(move |left| reporter.finish_within(left));
        for run in std::mem::take(&mut *self.runs.lock().unwrap_or_else(|e| e.into_inner())) {
            youtube_play::wait_later(move |left| run.finish_within(left));
        }
        self.media.close_all();
    }
}

/// The license of a stage of the video. The engine drops it when it stops, also on an error while
/// the player still shows: the statistics of the video end there. Not at a mid-roll break: the
/// video goes on after the ads.
struct EngineEnd {
    inner: Box<dyn LicenseProvider>,
    video: Arc<Video>,
    at_break: AtBreak,
    stopped: Arc<AtomicBool>,
}

impl LicenseProvider for EngineEnd {
    fn license(&mut self, cdm: &mut crate::cdm::Cdm, pssh: &[u8]) -> anyhow::Result<()> {
        self.inner.license(cdm, pssh)
    }
    fn release(&mut self) -> bool {
        self.inner.release()
    }
    fn clear_manifest(&self) -> bool {
        self.inner.clear_manifest()
    }
    fn manifest_expiry(&self) -> Option<f64> {
        self.inner.manifest_expiry()
    }
}

impl Drop for EngineEnd {
    fn drop(&mut self) {
        if !self.at_break.is_over() {
            self.stopped.store(true, Ordering::SeqCst);
            self.video.reporter.close();
        }
    }
}

/// The window size in logical pixels until the player tells the real one (Y-ADS-REQ2).
/// `youtube_play::open_sized` gets it, so request #1, sent when the engine loads a track, has it.
fn window_viewport() -> (i32, i32) {
    let [w, h] = crate::theme::window_size();
    (w.round() as i32, h.round() as i32)
}

/// The quality menu of a video: the heights (high to low) with their itags, and the call that
/// sets the format of the SABR connection (`youtube_play::set_quality`). `ui::Player::pick_quality`
/// then loads the video track again from the position (Y-QUALITY-MENU, REQ-YT-091).
fn quality_hook(media: Arc<SabrMedia>, qualities: Vec<Selected>) -> ui::QualityHook {
    let choices = qualities.iter().map(|q| (q.height, q.itag)).collect();
    let m = media.clone();
    ui::QualityHook { choices, set: Box::new(move |itag| youtube_play::set_quality(&media, &qualities, itag)), viewport: Some(Box::new(move |w, h| m.set_viewport(w, h))) }
}

/// The screen settings of the player, as `yt-play` (no episodes).
fn config(subs_later: Option<SubsLater>) -> ui::Config {
    ui::Config {
        title: "omniplay browse youtube".into(),
        bar_title: ui::BarTitle::movie(BAR_TITLE),
        subs: Vec::new(),
        subs_later,
        sub_lang: crate::ui::sub_lang(),
        sub_memory: None,
        audio: Vec::new(),
        sub_bg_opacity: crate::subs_render::bg_opacity(None),
        test_content: false,
        exit_on_error: false,
        episodes: None,
        intro: None,
        recap: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playreport::PlayReport;
    use std::time::{Duration, Instant};

    /// The end of a play, then `wait_sent`. One test at a time: the list of ended plays is one for
    /// the program.
    fn end_and_wait(plan: AdPlan) {
        let _g = youtube_play::WAIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        drop(plan);
        youtube_play::wait_sent();
    }

    fn sel(itag: u32, height: u32) -> Selected {
        Selected { itag, mime_type: "video/mp4".into(), codec: "avc1.640028".into(), height, bitrate: 1, last_modified: Some(7), xtags: None }
    }

    /// Y-QUALITY-MENU: a pick through the hook sets the new itag on the video stream; the
    /// automatic choice goes back to the first one; an itag that is not offered changes nothing.
    #[test]
    fn quality_hook_sets_the_itag_of_the_video_stream() {
        use crate::youtube_media::{SabrConfig, SabrMedia};
        use crate::youtube_sabr::FormatId;
        let fid = |i: i32| FormatId { itag: Some(i), last_modified: Some(7), xtags: None };
        let cfg = SabrConfig {
            url: "http://127.0.0.1:9/".into(),
            ustreamer_config: vec![1],
            po_token: None,
            playback_cookie: None,
            client: Default::default(),
            video: fid(137),
            audio: fid(140),
            headers: Vec::new(),
            video_id: None,
            ads: Vec::new(),
            extra: Default::default(),
        };
        let media = Arc::new(SabrMedia::start(cfg).unwrap());
        let hook = quality_hook(media.clone(), vec![sel(137, 1080), sel(136, 720), sel(18, 360)]);
        assert_eq!(hook.choices, [(1080, 137), (720, 136), (360, 18)]);
        assert!((hook.set)(Some(136)));
        assert_eq!(media.video_itag(), Some(136));
        assert!(!(hook.set)(Some(999)));
        assert_eq!(media.video_itag(), Some(136));
        assert!((hook.set)(None));
        assert_eq!(media.video_itag(), Some(137));
        media.close_all();
    }

    /// Y-ADS-REQ2: the hook gives the window size to the connection; the next request has it as f18, f19.
    #[test]
    fn viewport_hook_sets_the_size_of_the_next_request() {
        use crate::youtube_media::{SabrConfig, SabrMedia};
        use crate::youtube_sabr::FormatId;
        let fid = |i: i32| FormatId { itag: Some(i), last_modified: Some(7), xtags: None };
        let cfg = SabrConfig { url: "http://127.0.0.1:9/".into(), ustreamer_config: vec![1], po_token: None, playback_cookie: None, client: Default::default(), video: fid(137), audio: fid(140), headers: Vec::new(), video_id: None, ads: Vec::new(), extra: Default::default() };
        let media = Arc::new(SabrMedia::start(cfg).unwrap());
        let hook = quality_hook(media.clone(), vec![sel(137, 1080)]);
        (hook.viewport.as_ref().unwrap())(1000, 600);
        assert_eq!(media.viewport_for_test(), Some((1000, 600)));
        media.close_all();
    }

    /// Notes the URLs.
    #[derive(Default)]
    struct Urls(Mutex<Vec<String>>);
    impl Http for Urls {
        fn request(&self, _: &str, url: &str, _: &[(String, String)], _: Option<&str>) -> Result<String, youtube_play::Error> {
            self.0.lock().unwrap().push(url.to_string());
            Ok(String::new())
        }
    }
    impl Urls {
        fn count(&self, part: &str) -> usize {
            self.0.lock().unwrap().iter().filter(|u| u.contains(part)).count()
        }
    }

    /// Breaks that are due when a test says so.
    #[derive(Default)]
    struct FakeBreaks {
        due: Mutex<Option<Midroll>>,
        resumed: Mutex<Vec<(i64, i64)>>,
    }
    impl Breaks for FakeBreaks {
        fn due(&self, _: bool) -> Option<Midroll> {
            self.due.lock().unwrap().take()
        }
        fn resume(&self, pos_ms: i64, resume_us: i64) -> Result<Source, youtube_play::Error> {
            self.resumed.lock().unwrap().push((pos_ms, resume_us));
            Ok(source("video again"))
        }
    }

    fn source(name: &str) -> Source {
        let license = Box::new(crate::trailer::TrailerLicense { clear_manifest: true, inner: None });
        Source { name: name.into(), license, ..crate::testcontent::sintel().source() }
    }

    fn client() -> youtube_play::Client {
        youtube_play::Client::new("UA", &[], &serde_json::json!({"client": {"clientName": "WEB", "clientVersion": "2.0"}})).unwrap()
    }

    /// The ads `names` as 1 break: their stages and run. Each has a `closePings` URL.
    fn ads<H: Http + Send + Sync + 'static>(names: &[&str], http: &Arc<H>) -> (Vec<AdStage>, Arc<AdRun>) {
        use crate::youtube_ads::{Ad, PingSender, PingUrl, Pings};
        let ad = |id: &&str| {
            let url = PingUrl { url: format!("https://www.youtube.com/close-{id}"), offset_ms: None };
            Ad { video_id: id.to_string(), length_ms: Some(10_000), skip_ms: Some(5000), pings: Pings([("closePings".to_string(), vec![url])].into()), stream: None }
        };
        let run = AdRun::new(names.iter().map(ad).collect(), "N", PingSender::start(http.clone(), client(), |_| {}), |_| {});
        let stages = names.iter().enumerate().map(|(i, n)| AdStage { source: source(n), n: i + 1, m: names.len() }).collect();
        (stages, Arc::new(run))
    }

    fn video<H: Http + Send + Sync + 'static>(breaks: Arc<FakeBreaks>, http: &Arc<H>) -> Arc<Video> {
        use crate::youtube_media::SabrConfig;
        use crate::youtube_sabr::FormatId;
        let fid = |i: i32| FormatId { itag: Some(i), last_modified: Some(7), xtags: None };
        let cfg = SabrConfig { url: "http://127.0.0.1:9/".into(), ustreamer_config: vec![1], po_token: None, playback_cookie: None, client: Default::default(), video: fid(137), audio: fid(140), headers: Vec::new(), video_id: None, ads: Vec::new(), extra: Default::default() };
        let stats = youtube_play::Stats::new(youtube_play::Tracking { playback_url: None, watchtime_url: Some("https://www.youtube.com/api/stats/watchtime?ns=yt".into()) });
        Arc::new(Video {
            midrolls: Some(breaks),
            reporter: StatsReporter::start(stats, 120.0, http.clone(), client(), |_| {}),
            media: Arc::new(SabrMedia::start(cfg).unwrap()),
            qualities: vec![sel(137, 1080), sel(136, 720)],
            captions: Captions { tracks: Vec::new(), po_token: String::new(), client: client() },
            // Not there: no saved subtitle choice.
            settings: std::env::temp_dir().join(format!("youtube-open-none-{}/settings.json", std::process::id())),
            http: http.clone(),
            runs: Mutex::default(),
        })
    }

    /// The report of a stage, as its player has it.
    fn report(link: Link) -> PlayReport {
        PlayReport::new(link, Default::default())
    }

    /// A player pass at `pos` seconds.
    fn pass(report: &PlayReport, pos: f64) {
        report.tick(Snapshot { position_s: Some(pos), ..Default::default() });
    }

    /// `n/m name` of an ad, `name start_us` of the video.
    fn name(p: PlanStage) -> String {
        let s = (p.source)().unwrap().name;
        match p.ad {
            Some((n, m)) => format!("{n}/{m} {s}"),
            None => format!("{s} {:?}", p.start_us),
        }
    }

    /// REQ-PLAY-125 (g): the video starts with the saved choice and saves a new one, the ads do not.
    #[test]
    fn the_video_remembers_the_subtitle_choice_and_its_ads_do_not() {
        let dir = std::env::temp_dir().join(format!("youtube-open-subs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("settings.json");
        std::fs::write(&file, r#"{"sub_pref_youtube":"ko","sub_pref_netflix":"en"}"#).unwrap();
        let http = Arc::new(Urls::default());
        let mut v = video(Arc::new(FakeBreaks::default()), &http);
        Arc::get_mut(&mut v).unwrap().settings = file.clone();
        let (stages, run) = ads(&["pre"], &http);
        let mut o = v.open(source("video"), stages, Some(run)).unwrap();
        assert!(o.cfg.sub_memory.is_none());
        let mut plan = o.ads.take().unwrap();
        let cfg = plan.rest.pop_front().unwrap().cfg;
        assert_eq!(cfg.sub_lang, "ko");
        let m = cfg.sub_memory.unwrap();
        assert_eq!((m.service, m.file), (ServiceId::YouTube, file));
        end_and_wait(plan);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// REQ-YT-083: with and without a pre-roll ad, the ads of the break are next, then the video from
    /// there, with the same title, quality choices and subtitles hook. The break counts as played
    /// only when the video starts again.
    #[test]
    fn a_break_gives_its_ads_and_then_the_video_from_there() {
        for pre in [&[][..], &["pre"][..]] {
            let (http, breaks) = (Arc::new(Urls::default()), Arc::new(FakeBreaks::default()));
            let v = video(breaks.clone(), &http);
            let (stages, run) = ads(pre, &http);
            let mut o = v.open(source("video"), stages, (!pre.is_empty()).then_some(run)).unwrap();
            let mut plan = o.ads.take().unwrap();
            let (link, at_break) = if pre.is_empty() {
                assert_eq!((o.source.name.as_str(), plan.first, plan.rest.len()), ("video", None, 0));
                (o.link, plan.at_break.take().unwrap())
            } else {
                assert_eq!((o.source.name.as_str(), plan.first, plan.rest.len()), ("pre", Some((1, 1)), 1));
                assert!(o.quality.is_none() && plan.at_break.is_none());
                let p = plan.rest.pop_front().unwrap();
                assert_eq!((p.ad, p.start_us), (None, None));
                (p.link, p.at_break.unwrap())
            };
            let link = report(link);
            pass(&link, 29.0);
            assert!(!at_break.is_over() && at_break.take().is_none());
            let (stages, run) = ads(&["ad1", "ad2"], &http);
            *breaks.due.lock().unwrap() = Some(Midroll { pos_ms: 30_000, resume_us: 30_000_000, stages, run });
            pass(&link, 30.0);
            assert!(at_break.is_over());
            let mut b = at_break.take().unwrap();
            assert_eq!((b.resume_s, b.stages.len()), (30.0, 3));
            let again = b.stages.pop_back().unwrap();
            assert_eq!(b.stages.into_iter().map(name).collect::<Vec<_>>(), ["1/2 ad1", "2/2 ad2"]);
            assert!(breaks.resumed.lock().unwrap().is_empty(), "the ads play first");
            assert_eq!(again.cfg.bar_title, o.cfg.bar_title);
            assert!(again.cfg.subs_later.is_some() && again.at_break.is_some());
            assert_eq!(again.quality.as_ref().unwrap().choices, [(1080, 137), (720, 136)]);
            assert_eq!(name(again), "video again Some(30000000)");
            assert_eq!(*breaks.resumed.lock().unwrap(), [(30_000, 30_000_000)]);
        }
    }

    /// REQ-YT-029: the video at a break is not over, and the ads are not the video: no `watchtime`
    /// more, also not when the user leaves in the ad. That sends its `closePings`.
    #[test]
    fn no_statistics_of_the_video_from_the_break_on() {
        let (http, breaks) = (Arc::new(Urls::default()), Arc::new(FakeBreaks::default()));
        let v = video(breaks.clone(), &http);
        let mut o = v.open(source("video"), Vec::new(), None).unwrap();
        let mut plan = o.ads.take().unwrap();
        let link = report(o.link);
        pass(&link, 0.0);
        pass(&link, 5.0);
        let (stages, run) = ads(&["ad1"], &http);
        *breaks.due.lock().unwrap() = Some(Midroll { pos_ms: 30_000, resume_us: 30_000_000, stages, run });
        for at in [30.0, 30.1, 50.0] {
            pass(&link, at);
        }
        let mut b = plan.at_break.take().unwrap().take().unwrap();
        let ad = report(b.stages.pop_front().unwrap().link);
        for at in [0.0, 4.0, 9.0] {
            pass(&ad, at);
        }
        b.run.close();
        assert!(v.media.ad_adder().add(&[]).is_some(), "the connection stays for the ads");
        end_and_wait(plan);
        assert_eq!((http.count("/watchtime"), http.count("/close-ad1")), (1, 1), "{:?}", http.0.lock().unwrap());
        assert!(v.media.ad_adder().add(&[]).is_none(), "closed at the end of the play");
    }

    /// REQ-YT-029: the engine of the video stops on an error (it drops its license), the error screen
    /// shows: the last `watchtime` goes out then; a pause and a seek there send no more, and no break
    /// starts.
    #[test]
    fn no_statistics_after_the_engine_of_the_video_failed() {
        let (http, breaks) = (Arc::new(Urls::default()), Arc::new(FakeBreaks::default()));
        let mut o = video(breaks.clone(), &http).open(source("video"), Vec::new(), None).unwrap();
        let plan = o.ads.take().unwrap();
        let link = report(o.link);
        pass(&link, 0.0);
        pass(&link, 5.0);
        assert!(o.source.license.clear_manifest(), "the clear path stays");
        drop(o.source);
        let (stages, run) = ads(&["ad1"], &http);
        *breaks.due.lock().unwrap() = Some(Midroll { pos_ms: 30_000, resume_us: 30_000_000, stages, run });
        for (paused, seeks, at) in [(true, 0, 5.0), (false, 1, 60.0)] {
            link.tick(Snapshot { position_s: Some(at), paused, seeks, ..Default::default() });
        }
        assert!(!plan.at_break.as_ref().unwrap().is_over());
        end_and_wait(plan);
        assert_eq!(http.count("/watchtime"), 2, "at 5 s, and the stop there");
        assert_eq!(http.count("cmt=5.000"), 2);
    }

    /// The engine of the video that stops at a break does not end the statistics: they go on after the ads.
    #[test]
    fn the_statistics_go_on_after_the_break() {
        let (http, breaks) = (Arc::new(Urls::default()), Arc::new(FakeBreaks::default()));
        let mut o = video(breaks.clone(), &http).open(source("video"), Vec::new(), None).unwrap();
        let mut plan = o.ads.take().unwrap();
        let link = report(o.link);
        pass(&link, 0.0);
        pass(&link, 5.0);
        let (stages, run) = ads(&["ad1"], &http);
        *breaks.due.lock().unwrap() = Some(Midroll { pos_ms: 30_000, resume_us: 30_000_000, stages, run });
        pass(&link, 30.0);
        drop(o.source);
        let again = plan.at_break.take().unwrap().take().unwrap().stages.pop_back().unwrap();
        let src = (again.source)().unwrap();
        let link = report(again.link);
        pass(&link, 30.0);
        pass(&link, 45.0);
        drop(src);
        end_and_wait(plan);
        assert_eq!(http.count("/watchtime"), 4, "at 5, 30 and 45 s, and the stop there");
    }

    /// Answers a URL with `slow` in it only when the test does not hold `gate`; the others at once.
    /// It notes a URL with its answer.
    struct Slow {
        slow: &'static str,
        gate: Mutex<()>,
        sent: Urls,
    }
    impl Http for Slow {
        fn request(&self, m: &str, url: &str, h: &[(String, String)], b: Option<&str>) -> Result<String, youtube_play::Error> {
            if url.contains(self.slow) {
                drop(self.gate.lock());
            }
            self.sent.request(m, url, h, b)
        }
    }

    /// The end of the play is on the UI thread: it does not wait for the statistics or the ad
    /// reports. `wait_sent` waits for both.
    #[test]
    fn the_end_of_the_play_does_not_wait_for_the_reports() {
        let _g = youtube_play::WAIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for slow in ["/watchtime", "/close-ad1"] {
            let http = Arc::new(Slow { slow, gate: Mutex::default(), sent: Urls::default() });
            let held = http.gate.lock().unwrap();
            let v = video(Arc::default(), &http);
            let mut o = v.open(source("video"), Vec::new(), None).unwrap();
            let link = report(o.link);
            pass(&link, 1.0);
            let (stages, run) = ads(&["ad1"], &http);
            v.ad_stages(stages, &run);
            run.observe(&Snapshot { position_s: Some(1.0), ..Default::default() });
            run.close();
            let t = Instant::now();
            drop(o.source);
            drop(o.ads.take());
            let took = t.elapsed();
            assert!(took < Duration::from_millis(100), "{slow}: {took:?}");
            assert_eq!(http.sent.count(slow), 0);
            drop(held);
            youtube_play::wait_sent();
            assert_eq!((http.sent.count("/watchtime"), http.sent.count("/close-ad1")), (1, 1), "{slow}");
        }
    }

    /// `wait_sent` waits `FINISH_WAIT` for the statistics and 3 ad breaks together, not for each.
    #[test]
    fn the_reports_of_an_ended_play_have_one_time_limit() {
        let _g = youtube_play::WAIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let http = Arc::new(Slow { slow: "https://", gate: Mutex::default(), sent: Urls::default() });
        let held = http.gate.lock().unwrap();
        let v = video(Arc::default(), &http);
        let mut o = v.open(source("video"), Vec::new(), None).unwrap();
        pass(&report(o.link), 1.0);
        for _ in 0..3 {
            let (stages, run) = ads(&["ad1"], &http);
            v.ad_stages(stages, &run);
            run.observe(&Snapshot { position_s: Some(1.0), ..Default::default() });
            run.close();
        }
        drop(o.source);
        drop(o.ads.take());
        let t = Instant::now();
        youtube_play::wait_sent();
        let took = t.elapsed();
        let max = youtube_play::FINISH_WAIT;
        assert!(took >= max && took < max + Duration::from_millis(500), "{took:?}");
        assert!(http.sent.0.lock().unwrap().is_empty(), "a report was sent");
        drop(held);
    }

    #[test]
    fn bar_title_is_youtube() {
        assert_eq!(config(None).bar_title, ui::BarTitle::movie("YouTube"));
    }
}
