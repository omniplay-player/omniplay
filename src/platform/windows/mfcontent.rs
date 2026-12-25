//! What the playback of `browse` plays on Windows: the public PlayReady test content
//! (`browse --fake`, X1-WIN-PLAY-TEST) or a Netflix title (X1-windows-play, REQ-XPL-034).
//! Windows only. `mfbrowse` runs the player and the window; this file has the manifest, the
//! license, the segments and the progress reports.
//!
//! Netflix: the identity of the `Msl` is `Client::windows_edge` (lead decision 171), 1 license
//! request per key session, never a retry of it. Hard limits (REQ-XPL-032): the challenge and
//! the license are opaque bytes, never written or logged; errors go through `safe_error`.

use super::mfdash::{self, Level, Track};
use super::mfmedia::{Fakes, TEST_FAKES};
use super::mfnetflix::{avc_codec, init_data, Stream};
use super::mfplay::{Media, Player};
use super::nfprobe::{self, safe_error};
use super::nfsession::{Held, WAKE_PAUSE, WAKE_RELEASE_TRIES};
use crate::msl::{self, Msl};
use crate::playreport::{self, PlayReport, Snapshot};
use crate::seek_index;
use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use std::io::Read;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The segments of 1 track.
pub(super) trait Segments: Send + Sync {
    fn count(&self) -> usize;
    /// The segment that holds `t` seconds.
    fn at(&self, t: f64) -> usize;
    fn fetch(&self, n: usize) -> Result<Vec<u8>>;
}

/// What a key session starts with.
pub(super) struct Opened {
    pub media: Media,
    /// `None`: clear test content, no license request.
    pub pssh: Option<Vec<u8>>,
    /// Video, audio.
    pub inits: [Vec<u8>; 2],
    pub tracks: [Arc<dyn Segments>; 2],
    pub level: Level,
}

pub(super) trait Content {
    /// Everything before the key session. `None`: stopped. `at`: the position to start at.
    /// `again`: a rebuild of a lost session. `step`: the step under way, for the error text.
    fn open(&mut self, at: f64, again: bool, step: &mut &'static str, stopped: &dyn Fn() -> bool) -> Result<Option<Opened>>;
    /// The key message of the session. True: the license is in the session now; false: it
    /// comes later (`Out::License`) or nothing was sent.
    fn key_message(&mut self, player: &mut Player, msg: &[u8], kind: Option<i32>, level: Level, stopped: &dyn Fn() -> bool) -> Result<bool>;
    /// Fake subtitle and audio entries of the screen: the test content only.
    fn fakes(&self) -> Fakes {
        Fakes::default()
    }
    /// The player state, once it plays.
    fn tick(&mut self, _s: Snapshot) {}
    /// The key session is over: report the stop and release. `woke`: after a sleep.
    fn end(&mut self, _woke: bool) {}
}

// ---------------------------------------------------------------- the test content

struct DashTrack(Track, ureq::Agent);

impl Segments for DashTrack {
    fn count(&self) -> usize {
        self.0.segments.len()
    }

    fn at(&self, t: f64) -> usize {
        mfdash::segment_at(&self.0, t)
    }

    fn fetch(&self, n: usize) -> Result<Vec<u8>> {
        let s = &self.0.segments[n];
        mfdash::fetch(&self.1, &s.url).with_context(|| format!("segment {:.0} s", s.start))
    }
}

/// The public PlayReady test content, SL2000. Requests only to the Microsoft test server.
/// Test only: `NFVIEW_WIN_PLAY_FAIL=mpd|license|segment` makes that step fail without sending
/// its request. `NFVIEW_WIN_PLAY_CLEAR=1` takes the unencrypted test content
/// ([`mfdash::CLEAR_MPD_URL`]) through the same player, without a license request.
#[derive(Default)]
pub(super) struct Test;

fn injected(what: &str) -> Result<()> {
    if std::env::var("NFVIEW_WIN_PLAY_FAIL").is_ok_and(|f| f == what) {
        bail!("test failure {what}");
    }
    Ok(())
}

struct Failing(DashTrack);

impl Segments for Failing {
    fn count(&self) -> usize {
        self.0.count()
    }

    fn at(&self, t: f64) -> usize {
        self.0.at(t)
    }

    fn fetch(&self, n: usize) -> Result<Vec<u8>> {
        injected("segment")?;
        self.0.fetch(n)
    }
}

impl Content for Test {
    fn fakes(&self) -> Fakes {
        TEST_FAKES
    }

    fn open(&mut self, _at: f64, _again: bool, step: &mut &'static str, _stopped: &dyn Fn() -> bool) -> Result<Option<Opened>> {
        *step = "讀取影片清單";
        let agent = mfdash::agent();
        let clear = std::env::var("NFVIEW_WIN_PLAY_CLEAR").is_ok_and(|v| v == "1");
        let url = if clear { mfdash::CLEAR_MPD_URL } else { mfdash::MPD_URL };
        eprintln!("[mfplay] content={url}");
        injected("mpd")?;
        let mpd = String::from_utf8(mfdash::fetch(&agent, url).context("MPD")?).context("MPD text")?;
        let m = mfdash::parse_mpd(&mpd, url, mfdash::MAX_HEIGHT)?;
        let audio = m.audio.clone().ok_or_else(|| anyhow!("no audio track"))?;
        *step = "下載影片";
        let vinit = mfdash::fetch(&agent, &m.video.init).context("video init segment")?;
        let ainit = mfdash::fetch(&agent, &audio.init).context("audio init segment")?;
        let pssh = match mfdash::playready_pssh(&vinit) {
            _ if clear => {
                if mfdash::encryption_signal(&mpd, &[&vinit, &ainit]) {
                    bail!("the clear test content has an encryption signal");
                }
                None
            }
            Some(p) => Some(p),
            None if !m.video.pro.is_empty() => Some(mfdash::pssh_from_pro(&m.video.pro)),
            None => bail!("no PlayReady pssh in the init segment or the MPD"),
        };
        let media = Media { video: m.video.mime.clone(), audio: Some(audio.mime.clone()), width: m.video.width, height: m.video.height, duration: m.duration };
        let track = |t: Track| -> Arc<dyn Segments> { Arc::new(Failing(DashTrack(t, agent.clone()))) };
        Ok(Some(Opened { media, pssh, inits: [vinit, ainit], tracks: [track(m.video.clone()), track(audio)], level: Level::Sl2000 }))
    }

    fn key_message(&mut self, player: &mut Player, msg: &[u8], _kind: Option<i32>, level: Level, _stopped: &dyn Fn() -> bool) -> Result<bool> {
        injected("license")?;
        player.request_license(msg, mfdash::license_url(level))?;
        Ok(false)
    }
}

// ---------------------------------------------------------------- Netflix

/// The `Msl` of the login and the site's `uiVersion`, from the program.
pub type Login = Arc<dyn Fn() -> Result<(Arc<Msl>, String)> + Send + Sync>;

/// A rebuild after a sleep: the network may not be back for the manifest.
const OPEN_TRIES: u32 = 6;

struct NfTrack {
    stream: Stream,
    agent: ureq::Agent,
}

impl Segments for NfTrack {
    fn count(&self) -> usize {
        self.stream.index.fragments.len()
    }

    fn at(&self, t: f64) -> usize {
        self.stream.index.locate(t)
    }

    fn fetch(&self, n: usize) -> Result<Vec<u8>> {
        let mut b = Vec::new();
        seek_index::open_fragment(&self.agent, &self.stream.url, &self.stream.index, n, 0)
            .and_then(|mut r| r.read_to_end(&mut b).map_err(|e| anyhow!("{}", seek_index::read_error(&e))))
            .with_context(|| format!("fragment {n}"))?;
        Ok(b)
    }
}

/// What the license step and the reports need of the manifest.
struct Manifest {
    msl: Arc<Msl>,
    ui_version: String,
    license_href: String,
    events_href: Option<String>,
    streams: Vec<crate::events::Streams>,
    duration: f64,
}

pub(super) struct Netflix {
    login: Login,
    title: playreport::Title,
    busy: Arc<AtomicBool>,
    manifest: Option<Manifest>,
    held: Held,
    /// The license request of this key session was sent.
    requested: bool,
    /// The position to report as the start (a rebuild: where it goes on).
    start_s: u32,
}

impl Netflix {
    pub fn new(login: Login, title: playreport::Title, busy: Arc<AtomicBool>) -> Netflix {
        Netflix { login, start_s: title.start_s, title, held: Held::new(busy.clone()), busy, manifest: None, requested: false }
    }

    fn open_once(&mut self) -> Result<Opened> {
        let (msl, ui_version) = (self.login)()?;
        let m: Value = msl.manifest_unchallenged(self.title.video_id).context("manifest request")?;
        eprintln!("[mfplay] manifest ok: movieId {} duration {} ms", m["movieId"], m["duration"]);
        let license_href = m["links"]["license"]["href"].as_str().context("manifest has no license link")?.to_string();
        let t = crate::nfsource::from_manifest(&m, Some(mfdash::MAX_HEIGHT))?;
        let audio = &t.audio[t.default_audio];
        eprintln!("[mfplay] video {} {}x{} | audio {} {}", t.video.stream.profile, t.video.width, t.video.height, audio.lang, audio.stream.profile);
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(msl::HTTP_CONNECT_TIMEOUT)
            .timeout_read(msl::HTTP_READ_TIMEOUT)
            .user_agent(msl::UA)
            .build();
        let video = Stream::load(&agent, &t.video.stream.url, t.video.stream.sidx).context("video index")?;
        let audio = Stream::load(&agent, &audio.stream.url, audio.stream.sidx).context("audio index")?;
        // A title without a PlayReady pssh fails here: there is no other path.
        let pssh = init_data(&video.init, &crate::netflix::title_pssh(&m))?;
        let duration = t.duration_ms as f64 / 1000.0;
        let media = Media {
            video: format!("video/mp4; codecs=\"{}\"", avc_codec(&video.init)?),
            // The audio profiles are HE-AAC (`from_manifest` takes only those).
            audio: Some("audio/mp4; codecs=\"mp4a.40.5\"".to_string()),
            width: t.video.width,
            height: t.video.height,
            duration,
        };
        let manifest = Manifest {
            msl,
            ui_version,
            license_href,
            events_href: m["links"]["events"]["href"].as_str().map(str::to_string),
            streams: crate::netflix::event_streams(&m, &t),
            duration,
        };
        let inits = [video.init.clone(), audio.init.clone()];
        let track = |stream: Stream| -> Arc<dyn Segments> { Arc::new(NfTrack { stream, agent: agent.clone() }) };
        self.manifest = Some(manifest);
        Ok(Opened { media, pssh: Some(pssh), inits, tracks: [track(video), track(audio)], level: Level::Sl2000 })
    }
}

impl Content for Netflix {
    fn open(&mut self, at: f64, again: bool, step: &mut &'static str, stopped: &dyn Fn() -> bool) -> Result<Option<Opened>> {
        *step = "讀取影片資訊";
        self.start_s = at as u32;
        self.requested = false;
        // Only the steps before the license request are tried again.
        for n in 1.. {
            if stopped() {
                return Ok(None);
            }
            match self.open_once() {
                Ok(o) => return Ok(Some(o)),
                Err(e) if again && n < OPEN_TRIES => eprintln!("[mfplay] rebuild: {}", safe_error(&format!("{e:#}"))),
                Err(e) => return Err(e),
            }
            std::thread::sleep(WAKE_PAUSE);
        }
        unreachable!("the loop ends by return")
    }

    fn key_message(&mut self, player: &mut Player, msg: &[u8], kind: Option<i32>, level: Level, stopped: &dyn Fn() -> bool) -> Result<bool> {
        if self.requested {
            eprintln!("[mfplay] another key message: not sent (1 request only)");
            return Ok(false);
        }
        nfprobe::license_request_only(kind)?;
        // `soap`: the request inside the PlayReady envelope.
        let challenge = mfdash::license_request(msg)?.0;
        let sid = player.session_id()?;
        let m = self.manifest.as_ref().context("no manifest")?;
        let xid = msl::new_xid();
        self.held.requesting();
        // After `requesting`: a drop that did not see it has set the stop flag before.
        if stopped() {
            self.held.end();
            return Ok(false);
        }
        self.requested = true;
        eprintln!("{}", mfdash::line_len("challenge", challenge.len()));
        let (license, href) = m.msl.license(&m.license_href, &challenge, &sid, &xid).map_err(|e| {
            let e = safe_error(&format!("{e:#}"));
            eprintln!("[mfplay] license error code={e}");
            self.held.end();
            anyhow!("{e}")
        })?;
        let release = href.map(|href| {
            let (msl, sid, xid) = (m.msl.clone(), sid.clone(), xid.clone());
            Box::new(move || msl.release(&href, &sid, &xid)) as super::nfsession::Release
        });
        // Held from here: every way out releases it.
        self.held.licensed(release);
        eprintln!("{}", mfdash::line_len("license", license.len()));
        if let Err(code) = player.update(&license) {
            eprintln!("{}", mfdash::line_license_error(&code));
            bail!("code={code}");
        }
        eprintln!("{}", mfdash::line_license_ok(level));
        if let Some(events_href) = m.events_href.clone() {
            let live = Arc::new(Mutex::new(Some(crate::netflix::LiveIds { xid, events_href })));
            let ids = crate::netflix::EventIds { live, streams: m.streams.clone() };
            let link = playreport::Link::netflix(m.msl.clone(), ids, m.ui_version.clone());
            let report = PlayReport::new(link, playreport::Title { start_s: self.start_s, ..self.title.clone() });
            report.clamp_start(Some(m.duration));
            self.held.reporting(report);
        }
        Ok(true)
    }

    fn tick(&mut self, s: Snapshot) {
        self.held.tick(s);
    }

    fn end(&mut self, woke: bool) {
        if woke {
            std::thread::sleep(Duration::from_millis(500));
            self.held.end_with(WAKE_RELEASE_TRIES, WAKE_PAUSE);
        } else {
            self.held.end();
        }
        // The next key session of this playback holds its own.
        self.held = Held::new(self.busy.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// REQ-XPL-035: the fake entries are for `browse --fake`; a Netflix playback shows none.
    /// Neither content sends a request to say so.
    #[test]
    fn netflix_has_no_fake_tracks() {
        let login: Login = Arc::new(|| bail!("no login in a test"));
        let nf = Netflix::new(login, playreport::Title::default(), Arc::new(AtomicBool::new(false)));
        assert_eq!(nf.fakes(), Fakes::default());
        assert!(nf.fakes().audio.is_empty() && nf.fakes().subs.is_empty());
        assert_eq!(Test.fakes(), TEST_FAKES);
    }
}
