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
use crate::nfsource::{NfStream, NfTitle};
use crate::playreport::{self, PlayReport, Snapshot};
use crate::seek_index;
use crate::ui::{SubSource, SubSrc};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use std::io::Read;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// The segments of 1 track.
pub(super) trait Segments: Send + Sync {
    fn count(&self) -> usize;
    /// The segment that holds `t` seconds.
    fn at(&self, t: f64) -> usize;
    fn fetch(&self, n: usize) -> Result<Vec<u8>>;
    /// The init segment. An audio track that was not loaded yet loads its segment index here,
    /// with requests, so this runs on the download thread; `count` and `at` answer after it.
    fn init(&self) -> Result<Vec<u8>>;
}

/// 1 entry of the audio menu.
pub(super) struct AudioChoice {
    pub name: String,
    pub track: Arc<dyn Segments>,
}

/// What a key session starts with.
pub(super) struct Opened {
    pub media: Media,
    /// `None`: clear test content, no license request.
    pub pssh: Option<Vec<u8>>,
    /// Video, the first audio track.
    pub inits: [Vec<u8>; 2],
    pub video: Arc<dyn Segments>,
    /// The audio tracks, the default first. Never empty.
    pub audio: Vec<AudioChoice>,
    /// The subtitle tracks of the title, in manifest order; the screen reads one when it is
    /// picked. Empty for the test content ([`Content::fakes`] has its entries).
    pub subs: Vec<SubSource>,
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

/// The track, its agent and its init segment.
struct DashTrack(Track, ureq::Agent, Vec<u8>);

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

    fn init(&self) -> Result<Vec<u8>> {
        Ok(self.2.clone())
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

    fn init(&self) -> Result<Vec<u8>> {
        self.0.init()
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
        let track = |t: Track, init: &[u8]| -> Arc<dyn Segments> { Arc::new(Failing(DashTrack(t, agent.clone(), init.to_vec()))) };
        let video = track(m.video.clone(), &vinit);
        // Every fake entry is the 1 audio stream of the film.
        let sound = track(audio, &ainit);
        let audio = TEST_FAKES.audio.iter().map(|n| AudioChoice { name: n.to_string(), track: sound.clone() }).collect();
        Ok(Some(Opened { media, pssh, inits: [vinit, ainit], video, audio, subs: Vec::new(), level: Level::Sl2000 }))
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
    url: String,
    sidx: Option<(u64, u32)>,
    agent: ureq::Agent,
    /// Set by the first use: an audio track nobody chooses sends no request.
    stream: OnceLock<Stream>,
}

impl NfTrack {
    fn new(s: &NfStream, agent: ureq::Agent) -> NfTrack {
        NfTrack { url: s.url.clone(), sidx: s.sidx, agent, stream: OnceLock::new() }
    }

    fn stream(&self) -> Result<&Stream> {
        if let Some(s) = self.stream.get() {
            return Ok(s);
        }
        let s = Stream::load(&self.agent, &self.url, self.sidx).context("track index")?;
        Ok(self.stream.get_or_init(|| s))
    }
}

impl Segments for NfTrack {
    fn count(&self) -> usize {
        self.stream.get().map_or(0, |s| s.index.fragments.len())
    }

    fn at(&self, t: f64) -> usize {
        self.stream.get().map_or(0, |s| s.index.locate(t))
    }

    fn fetch(&self, n: usize) -> Result<Vec<u8>> {
        let s = self.stream()?;
        let mut b = Vec::new();
        seek_index::open_fragment(&self.agent, &s.url, &s.index, n, 0)
            .and_then(|mut r| r.read_to_end(&mut b).map_err(|e| anyhow!("{}", seek_index::read_error(&e))))
            .with_context(|| format!("fragment {n}"))?;
        Ok(b)
    }

    fn init(&self) -> Result<Vec<u8>> {
        Ok(self.stream()?.init.clone())
    }
}

/// Indexes of `t.audio` in the order of `Source::from_title` (the default first), which is the
/// order of `netflix::event_streams`.
fn audio_order(t: &NfTitle) -> Vec<usize> {
    let mut order: Vec<usize> = (0..t.audio.len()).collect();
    if t.default_audio < order.len() {
        order.remove(t.default_audio);
        order.insert(0, t.default_audio);
    }
    order
}

/// The subtitle sources of a title, as `ui_config` of the `play` command makes them.
pub(super) fn sub_sources(t: &NfTitle) -> Vec<SubSource> {
    t.texts.iter().map(|t| SubSource { name: t.lang.clone(), lang: t.lang.clone(), forced: t.forced, kind: crate::player_next::SubKind::Regular, src: SubSrc::Url(t.url.clone()) }).collect()
}

/// Parsed and listed tracks, numbers only: tells "not sent" from "not taken".
fn count_line(m: &Value, t: &NfTitle) -> String {
    let listed = |k: &str| m[k].as_array().map_or(0, Vec::len);
    format!("[mfplay] audio_tracks={}/{} texts={}/{}", t.audio.len(), listed("audio_tracks"), t.texts.len(), listed("timedtexttracks"))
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
        eprintln!("{}", count_line(&m, &t));
        let audio = &t.audio[t.default_audio];
        eprintln!("[mfplay] video {} {}x{} | audio {} {}", t.video.stream.profile, t.video.width, t.video.height, audio.lang, audio.stream.profile);
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(msl::HTTP_CONNECT_TIMEOUT)
            .timeout_read(msl::HTTP_READ_TIMEOUT)
            .user_agent(msl::UA)
            .build();
        let video = Stream::load(&agent, &t.video.stream.url, t.video.stream.sidx).context("video index")?;
        let sound = NfTrack::new(&audio.stream, agent.clone());
        let ainit = sound.init().context("audio index")?;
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
        let inits = [video.init.clone(), ainit];
        let picture = NfTrack::new(&t.video.stream, agent.clone());
        let video: Arc<dyn Segments> = Arc::new(NfTrack { stream: OnceLock::from(video), ..picture });
        // The default is loaded; the others load when they are chosen.
        let mut sound = Some(sound);
        let audio = audio_order(&t)
            .into_iter()
            .map(|i| {
                let track = sound.take().unwrap_or_else(|| NfTrack::new(&t.audio[i].stream, agent.clone()));
                AudioChoice { name: t.audio[i].name.clone(), track: Arc::new(track) }
            })
            .collect();
        self.manifest = Some(manifest);
        Ok(Opened { media, pssh: Some(pssh), inits, video, audio, subs: sub_sources(&t), level: Level::Sl2000 })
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

    /// REQ-XPL-035: the menu has the manifest's tracks, the default first, and the counts line
    /// has numbers only.
    #[test]
    fn audio_order_and_counts() {
        let m = crate::nfsource::fake::manifest();
        let mut t = crate::nfsource::from_manifest(&m, Some(mfdash::MAX_HEIGHT)).unwrap();
        let n = t.audio.len();
        assert!(n >= 2);
        assert_eq!(audio_order(&t), (0..n).collect::<Vec<_>>());
        t.default_audio = 1;
        let order = audio_order(&t);
        assert_eq!((order.len(), order[0], order[1]), (n, 1, 0));
        let listed = |k: &str| m[k].as_array().map_or(0, Vec::len);
        assert_eq!(
            count_line(&m, &t),
            format!("[mfplay] audio_tracks={n}/{} texts={}/{}", listed("audio_tracks"), t.texts.len(), listed("timedtexttracks"))
        );
    }

    /// A track nobody chose has sent no request and has no index yet.
    #[test]
    fn audio_track_loads_on_first_use() {
        let s = NfStream { url: "https://example.invalid/a".into(), profile: "heaac-2-dash".into(), bitrate_kbps: 96, sidx: None };
        let t = NfTrack::new(&s, ureq::agent());
        assert_eq!((t.count(), t.at(100.0)), (0, 0));
        assert!(t.stream.get().is_none());
    }
}
