//! The opener of YouTube for the browse window (Y-UI-WATCH-PLAY).
//!
//! `opener` gives `browse::Opener`: on the start worker it calls `youtube_play::open` (the
//! player request, the format choice, the `n` transform, the SABR connection) with the same
//! settings as `omniplay yt-play`, and returns the engine source, the screen settings of the
//! player and the statistics link. The progress reports of YouTube are `StatsReporter`: the
//! observer link feeds them, and the end of the playback finishes them (`FinishOnDrop`). The
//! pre-roll ads play first, each in an engine of its own (`browse::AdPlan`); an ad item that
//! cannot be played stops before any SABR request (REQ-YT-028, `youtube_play::Error::Ads`). Nothing goes
//! to the log except the existing `youtube_play` lines: no cookie, token or URL.
use crate::browse::{AdPlan, Opened, Opener, PlanStage};
use crate::nfsource::{LicenseProvider, Source};
use crate::playreport::{Link, Snapshot};
use crate::ui;
use crate::youtube_media::SabrMedia;
use crate::youtube_play::{self, Config, Selected, UreqHttp};
use anyhow::anyhow;
use std::collections::VecDeque;
use std::sync::Arc;

/// The `ui::Config::subs_later` type.
type SubsLater = Box<dyn FnOnce() -> Vec<ui::SubSource> + Send>;

/// The bar title when the video has no title of its own.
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
        // The error text is the message for the user (`youtube_play::Error` Display).
        let opened = youtube_play::open_sized(&cfg, &key.id, http.clone(), Some(window_viewport())).map_err(|e| anyhow!("{e}"))?;
        if let Some((_, secs)) = START.lock().unwrap_or_else(|e| e.into_inner()).take().filter(|(id, _)| *id == key.id) {
            opened.reporter.set_start(f64::from(secs));
        }
        let (obs, fin) = (opened.reporter.clone(), opened.reporter.clone());
        let subs = crate::youtube_subs::subs_later(Some(opened.captions), http.clone());
        let quality = quality_hook(opened.media.clone(), opened.qualities.clone());
        let obs: Arc<dyn Fn(Snapshot) + Send + Sync> = Arc::new(move |s: Snapshot| obs.observe(s));
        // A video with pre-roll ads: the ads play first, each in an engine of its own, as in
        // `omniplay yt-play` (Y-ADS-PLAY-2B). The statistics follow the video only.
        if let Some(run) = opened.run.clone().filter(|_| !opened.stages.is_empty()) {
            let mut stages = opened.stages.into_iter();
            let first = stages.next().expect("stages is not empty");
            let ad_stage = |a: youtube_play::AdStage| {
                let r = run.clone();
                PlanStage { source: a.source, ad: Some((a.n, a.m)), cfg: config(None, None), link: Link::observer(Arc::new(move |s| r.observe(&s))), quality: None }
            };
            let mut rest: VecDeque<PlanStage> = stages.map(ad_stage).collect();
            let end = run.clone();
            let video = Source { license: Box::new(FinishOnDrop { inner: opened.source.license, finish: Some(Box::new(move || {
                fin.finish();
                end.finish();
            })) }), ..opened.source };
            rest.push_back(PlanStage { source: video, ad: None, cfg: config(None, Some(subs)), link: Link::observer(obs), quality: Some(quality) });
            let n_m = (first.n, first.m);
            let first = ad_stage(first);
            return Ok(Opened { source: first.source, cfg: first.cfg, link: first.link, audio_source: None, quality: None, ads: Some(AdPlan { run, first: n_m, rest }) });
        }
        Ok(build(opened.source, None, Some(subs), Some(quality), obs, Box::new(move || fin.finish())))
    })
}

/// The window size in logical pixels until the player tells the real one (Y-ADS-REQ2): request #1
/// goes out in `youtube_play::open_sized`, before there is a player.
fn window_viewport() -> (i32, i32) {
    let [w, h] = crate::theme::window_size();
    (w.round() as i32, h.round() as i32)
}

/// The quality menu of a video: the heights (high to low) with their itags, and the call that
/// sets the format of the SABR connection (`youtube_play::set_quality`). `ui::Player::pick_quality`
/// then loads the video track again from the position (Y-QUALITY-MENU, REQ-YT-091).
fn quality_hook(media: Arc<SabrMedia>, qualities: Vec<Selected>) -> ui::QualityHook {
    let choices = qualities.iter().map(|q| (q.height, q.itag)).collect();
    let (m, (w, h)) = (media.clone(), window_viewport());
    // The window of `yt-play` has this size until the player tells the real one (Y-ADS-REQ2).
    m.set_viewport(w, h);
    ui::QualityHook { choices, set: Box::new(move |itag| youtube_play::set_quality(&media, &qualities, itag)), viewport: Some(Box::new(move |w, h| m.set_viewport(w, h))) }
}

/// The `Opened` of one video. `finish` runs once when the source is dropped: the end of the
/// playback, or a start that failed after the open.
fn build(source: Source, title: Option<&str>, subs: Option<SubsLater>, quality: Option<ui::QualityHook>, observe: Arc<dyn Fn(Snapshot) + Send + Sync>, finish: Box<dyn FnOnce() + Send>) -> Opened {
    let source = Source { license: Box::new(FinishOnDrop { inner: source.license, finish: Some(finish) }), ..source };
    Opened { source, cfg: config(title, subs), link: Link::observer(observe), audio_source: None, quality, ads: None }
}

/// The screen settings of the player, as `yt-play` (no episodes).
fn config(title: Option<&str>, subs_later: Option<SubsLater>) -> ui::Config {
    ui::Config {
        title: "omniplay browse youtube".into(),
        bar_title: ui::BarTitle::movie(title.filter(|t| !t.is_empty()).unwrap_or(BAR_TITLE)),
        subs: Vec::new(),
        subs_later,
        sub_lang: String::new(),
        audio: Vec::new(),
        sub_bg_opacity: crate::subs_render::bg_opacity(None),
        test_content: false,
        exit_on_error: false,
        episodes: None,
        intro: None,
        recap: None,
    }
}

/// The license of the source, and the end hook of the playback. The engine owns the license
/// until its threads end (`Engine::finish`), on every path: this is the existing end of a play.
struct FinishOnDrop {
    inner: Box<dyn LicenseProvider>,
    finish: Option<Box<dyn FnOnce() + Send>>,
}

impl LicenseProvider for FinishOnDrop {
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

impl Drop for FinishOnDrop {
    fn drop(&mut self) {
        if let Some(f) = self.finish.take() {
            f();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    struct Plain;
    impl LicenseProvider for Plain {
        fn license(&mut self, _: &mut crate::cdm::Cdm, _: &[u8]) -> anyhow::Result<()> {
            Ok(())
        }
        fn release(&mut self) -> bool {
            true
        }
        fn clear_manifest(&self) -> bool {
            true
        }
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
        let [w, h] = crate::theme::window_size();
        assert_eq!(media.viewport_for_test(), Some((w.round() as i32, h.round() as i32)), "the start size");
        (hook.viewport.as_ref().unwrap())(1000, 600);
        assert_eq!(media.viewport_for_test(), Some((1000, 600)));
        media.close_all();
    }

    fn source() -> Source {
        let t = crate::testcontent::sintel().source();
        Source { license: Box::new(Plain), ..t }
    }

    #[test]
    fn finish_runs_once_when_the_source_is_dropped() {
        let n = Arc::new(AtomicU32::new(0));
        let c = n.clone();
        let o = build(source(), None, None, None, Arc::new(|_| {}), Box::new(move || {
            c.fetch_add(1, Ordering::SeqCst);
        }));
        assert_eq!(n.load(Ordering::SeqCst), 0, "not before the end");
        assert!(o.source.license.clear_manifest(), "the clear path stays");
        drop(o);
        assert_eq!(n.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn bar_title_is_the_title_or_youtube() {
        assert_eq!(config(None, None).bar_title, ui::BarTitle::movie("YouTube"));
        assert_eq!(config(Some(""), None).bar_title, ui::BarTitle::movie("YouTube"));
        assert_eq!(config(Some("影片"), None).bar_title, ui::BarTitle::movie("影片"));
    }
}
