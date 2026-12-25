//! The opener of YouTube for the browse window (Y-UI-WATCH-PLAY).
//!
//! `opener` gives `browse::Opener`: on the start worker it calls `youtube_play::open` (the
//! player request, the format choice, the `n` transform, the SABR connection) with the same
//! settings as `omniplay yt-play`, and returns the engine source, the screen settings of the
//! player and the statistics link. The progress reports of YouTube are `StatsReporter`: the
//! observer link feeds them, and the end of the playback finishes them (`FinishOnDrop`). An ad
//! video stops before any SABR request (REQ-YT-028, `youtube_play::Error::Ads`). Nothing goes
//! to the log except the existing `youtube_play` lines: no cookie, token or URL.
use crate::browse::{Opened, Opener};
use crate::nfsource::{LicenseProvider, Source};
use crate::playreport::{Link, Snapshot};
use crate::ui;
use crate::youtube_play::{self, Config, UreqHttp};
use anyhow::anyhow;
use std::sync::Arc;

/// The `ui::Config::subs_later` type.
type SubsLater = Box<dyn FnOnce() -> Vec<ui::SubSource> + Send>;

/// The bar title when the video has no title of its own.
pub const BAR_TITLE: &str = "YouTube";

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
            // The ad stages are started by the command yt-play only (Y-ADS-PLAY 2a): the browse window
            // does not start them, so a video with ads stops here as before (REQ-YT-028).
            ads: false,
            log: youtube_play::log_stderr,
        };
        // The error text is the message for the user (`youtube_play::Error` Display).
        let opened = youtube_play::open(&cfg, &key.id, http.clone()).map_err(|e| anyhow!("{e}"))?;
        let (obs, fin) = (opened.reporter.clone(), opened.reporter.clone());
        let subs = crate::youtube_subs::subs_later(Some(opened.captions), http.clone());
        Ok(build(opened.source, None, Some(subs), Arc::new(move |s| obs.observe(s)), Box::new(move || fin.finish())))
    })
}

/// The `Opened` of one video. `finish` runs once when the source is dropped: the end of the
/// playback, or a start that failed after the open.
fn build(source: Source, title: Option<&str>, subs: Option<SubsLater>, observe: Arc<dyn Fn(Snapshot) + Send + Sync>, finish: Box<dyn FnOnce() + Send>) -> Opened {
    let source = Source { license: Box::new(FinishOnDrop { inner: source.license, finish: Some(finish) }), ..source };
    Opened { source, cfg: config(title, subs), link: Link::observer(observe), audio_source: None }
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

    fn source() -> Source {
        let t = crate::testcontent::sintel().source();
        Source { license: Box::new(Plain), ..t }
    }

    #[test]
    fn finish_runs_once_when_the_source_is_dropped() {
        let n = Arc::new(AtomicU32::new(0));
        let c = n.clone();
        let o = build(source(), None, None, Arc::new(|_| {}), Box::new(move || {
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
