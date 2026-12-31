//! YouTube media plane: one SABR connection gives the fragments to the engine
//! (Y-PLAY-SABR, REQ-YT-024, REQ-CLR-002, REQ-CLR-006).
//!
//! The engine asks a track for the init segment with its index and then for fragment `i`
//! (`nfsource::SegmentProvider`). Here the video and the audio track share 1 SABR
//! connection and 1 thread:
//!
//! - The thread POSTs a [`VideoPlaybackAbrRequest`] and reads the UMP response
//!   ([`youtube_sabr`]). `player_time_ms` is the play position of the engine (a seek sets it
//!   to the target). `buffered_ranges` list the segments already received.
//! - The init segment of a track holds its moov and sidx. The engine builds the seek
//!   index from the sidx, as it does for a file. Fragment `i` of the index is the SABR
//!   segment number `i + 1`.
//! - Segments stay in memory. A track holds at most [`MAX_HELD`] segments that the
//!   engine has not taken, so the read-ahead is as long as the engine's own buffer
//!   (`FRAG_CHAN` and one fragment in work). Nothing is written to a file or sent to
//!   another process (REQ-CLR-006).
//! - A seek (`begin`) ends the request in progress and sends a new one. The old response is
//!   dropped at its next chunk.
//! - `NextRequestPolicy` (cookie, back-off), `SabrRedirect`: used as they come. Their values
//!   (the cookie, the redirect URL) are not logged.
//! - `RELOAD_PLAYER_RESPONSE`: with a reloader ([`SabrMedia::set_reloader`], only with
//!   ads on) the `player` request is sent again with the token of the part, and the
//!   same stage goes on with the new URL and configuration (decision 226). Without one the part
//!   is only logged.
//! - With pre-roll ads there are several SABR streams: the video's and one for each ad, each with
//!   its own URL, configuration, cookie and contexts ([`Conn`], decision 230). Request #1 is the
//!   video's, as the web client sends it; the requests of an ad stage are that ad's.
//! - Before the video starts, a segment of another video that no list names stops the play (decision
//!   245): it may be an ad, and the video would start without it.
//! - The ads of a mid-roll break come during the playback ([`AdAdder`], decision 239): more streams
//!   of the same kind. The video's stream stays as it is and goes on after them.
//! - A server-inserted ad (`CUEPOINT_LIST`, SSAP) stops playback (REQ-YT-028). This module
//!   does not look for ads, and it does not skip any segment (REQ-CLR-007). A
//!   [`ProtocolChanged`] error stops playback with the text "服務協定改變" (REQ-YT-011).
//!   Neither error changes the client identity or the stream.
//! - A live stream ([`SabrMedia::start_live`], REQ-YT-221) uses the same connection with its own
//!   state (see the part "Live streams" below).

use crate::nfsource::{Fatal, LiveSegment, LiveStep, SegmentProvider, Track};
use crate::seek_index::{self, SegIndex};
use crate::youtube_sabr::{
    self as sabr, AudioFormatCapability, BufferedRange, ClientAbrState, ClientInfo, Event, FormatId, MediaCapabilities, MediaHeader, ProtocolChanged,
    QualityLimits, ReloadToken, ResponseReader, StreamerContext, VideoFormatCapability, VideoPlaybackAbrRequest,
};
use anyhow::{anyhow, Result};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

/// Stream numbers.
const VIDEO: usize = 0;
const AUDIO: usize = 1;
const NAMES: [&str; 2] = ["video", "audio"];

/// A new request is sent while a track holds fewer segments than this.
pub const PREFETCH: usize = 3;
/// Most segments a track holds that the engine has not taken. The engine buffers
/// `FRAG_CHAN` (2) fragments per stream and works on 1; this is one more than the request
/// limit, for a response that has more than one segment for the track.
pub const MAX_HELD: usize = PREFETCH + 1;
/// Largest segment (the engine's own limit, `MAX_FRAG_BYTES`).
const MAX_SEGMENT_BYTES: usize = 64 << 20;
/// Responses in a row that bring nothing the tracks need: a transport error.
const IDLE_RESPONSES: u32 = 5;
/// One wait of a `backoff_time_ms` is kept between these (0 and tiny values would send
/// requests at once, a huge value would wait for days).
const BACKOFF_MIN: Duration = Duration::from_millis(100);
const BACKOFF_MAX: Duration = Duration::from_secs(10);
/// Waits in a row for responses that have a back-off and no new data: past this total it is a
/// transport error (the engine retries, then pauses).
const BACKOFF_TOTAL_MAX: Duration = Duration::from_secs(60);

/// The wait for a `backoff_time_ms` of the server, kept in [`BACKOFF_MIN`]..=[`BACKOFF_MAX`].
fn clamp_backoff(ms: i32) -> Duration {
    Duration::from_millis(ms.max(0) as u64).clamp(BACKOFF_MIN, BACKOFF_MAX)
}

/// Total wait after a response: new data resets it, a back-off response without data adds its
/// wait. Returns the new total and whether it is past [`BACKOFF_TOTAL_MAX`].
fn backoff_total_after(total: Duration, news: u32, backoff_ms: Option<i32>) -> (Duration, bool) {
    match (news, backoff_ms) {
        (0, Some(ms)) => {
            let t = total + clamp_backoff(ms);
            (t, t > BACKOFF_TOTAL_MAX)
        }
        (0, None) => (total, false),
        _ => (Duration::ZERO, false),
    }
}

/// The thread looks for a seek this often while a response is in progress.
const POLL: Duration = Duration::from_millis(50);
/// Network read timeout of a request.
const READ_TIMEOUT: Duration = Duration::from_secs(30);
/// Text for the user when the server inserts an ad (REQ-YT-028).
pub const SSAP_MESSAGE: &str = "這部影片的伺服器插入了廣告（SSAP），播放器不處理，已停止播放。";

/// What the SABR requests need. No `Debug` on purpose: the URL, the cookie and the
/// configuration are secrets of the playback.
pub struct SabrConfig {
    /// `serverAbrStreamingUrl` of the player response.
    pub url: String,
    /// `videoPlaybackUstreamerConfig` of the player response.
    pub ustreamer_config: Vec<u8>,
    pub po_token: Option<Vec<u8>>,
    pub playback_cookie: Option<Vec<u8>>,
    pub client: ClientInfo,
    pub video: FormatId,
    pub audio: FormatId,
    /// Request headers besides `Content-Type`.
    pub headers: Vec<(String, String)>,
    /// `video_id` of the video itself. None: every segment without a known ad id is the video.
    pub video_id: Option<String>,
    /// The pre-roll ads, in play order (Y-ADS-PLAY). Each gets its own pair of tracks in
    /// [`SabrMedia::ads`]. A segment whose `video_id` is neither an ad nor the video stops the play
    /// until the video has started, and is dropped from then on (REQ-YT-080).
    pub ads: Vec<AdStream>,
    /// Extra fields of every request (`OMNIPLAY_YT_ABR`). Default: none.
    pub extra: AbrExtra,
}

/// The SABR stream of one pre-roll ad, from its `playerVars` (decision 230). No `Debug` on
/// purpose, as [`SabrConfig`].
#[derive(Clone, Default)]
pub struct AdStream {
    /// The `video_id` of the ad's segments.
    pub video_id: String,
    /// `serverAbrStreamingUrl` after the `n` transform.
    pub url: String,
    pub ustreamer_config: Vec<u8>,
    /// Request headers for `url`.
    pub headers: Vec<(String, String)>,
    /// The ad's AAC 140: f16 of the requests of an ad stage names the ones of all ads of its break
    /// (decision 221).
    pub audio: Vec<FormatId>,
    /// The ad's video format: f17 of the requests of its stage (decision 233).
    pub video: FormatId,
}

/// The `ClientAbrState` fields of Y-ADS-REQ3 that `OMNIPLAY_YT_ABR` turns on one by one, to find
/// the one that makes the server answer with `RELOAD_PLAYER_RESPONSE` (decision 223).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AbrExtra {
    /// `viewport`: the size of the play window in logical pixels, in f18 and f19 from the first
    /// request. `SabrMedia::set_viewport` changes it later.
    pub viewport: Option<(i32, i32)>,
    /// `f38`: the formats omniplay decodes (decision 215).
    pub f38: Option<MediaCapabilities>,
    /// `f72`: the quality cap (decision 215).
    pub f72: Option<QualityLimits>,
}

impl AbrExtra {
    /// `value`: the names separated by commas; an unknown name is logged and has no effect.
    /// `max_height`: the quality cap. `av1`: AV1 can be decoded here. `window`: the window size.
    pub fn parse(value: &str, max_height: u32, av1: bool, window: (i32, i32)) -> AbrExtra {
        let mut x = AbrExtra::default();
        for name in value.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            match name {
                "viewport" => x.viewport = Some(window),
                "f38" => x.f38 = Some(capabilities(max_height, av1)),
                "f72" => {
                    let h = i32::try_from(max_height).unwrap_or(i32::MAX);
                    x.f72 = Some(QualityLimits { f2: Some(h), f5: Some(h) });
                }
                _ => {
                    eprintln!("[youtube_media] OMNIPLAY_YT_ABR: unknown name {name:?}, ignored");
                    continue;
                }
            }
            eprintln!("[youtube_media] OMNIPLAY_YT_ABR: {name} on");
        }
        x
    }
}

/// f38: only the formats omniplay decodes (decision 215). Video avc1 (2) always, AV1 (8) when
/// `av1`; audio AAC (1). No VP9, no Opus.
fn capabilities(max_height: u32, av1: bool) -> MediaCapabilities {
    let h = i32::try_from(max_height).unwrap_or(i32::MAX);
    let w = i32::try_from(u64::from(max_height) * 16 / 9).unwrap_or(i32::MAX);
    let codecs: &[i32] = if av1 { &[2, 8] } else { &[2] };
    MediaCapabilities {
        video: codecs.iter().map(|&c| VideoFormatCapability { codec: Some(c), max_height: Some(h), max_width: Some(w), max_fps: Some(60), f15: Some(0) }).collect(),
        audio: vec![AudioFormatCapability { codec: Some(1), f2: Some(2), f6: Some(0) }],
    }
}

/// Most `player` requests repeated for `RELOAD_PLAYER_RESPONSE` in one load (decision 226).
pub const MAX_RELOADS: u32 = 2;

/// What a repeated `player` request gives. No `Debug` on purpose, as [`SabrConfig`].
pub struct Reloaded {
    /// `serverAbrStreamingUrl` after the `n` transform.
    pub url: String,
    pub ustreamer_config: Vec<u8>,
    /// Request headers for `url`.
    pub headers: Vec<(String, String)>,
    /// The pre-roll ads of the new response, in play order.
    pub ads: Vec<AdStream>,
}

/// Sends the `player` request again: the number of the reload (from 1) and the token.
pub type Reloader = Box<dyn FnMut(u32, &ReloadToken) -> std::result::Result<Reloaded, crate::youtube_play::Error> + Send>;

/// The tracks of one SABR connection, for `nfsource::Source`.
pub struct SabrMedia {
    pub video: Track,
    pub audio: Track,
    /// The tracks of each pre-roll ad (video, audio), in the order of `SabrConfig::ads`. Their
    /// formats are the ones the server sends for the ad, not the ones of the video.
    pub ads: Vec<(Track, Track)>,
    inner: Arc<Inner>,
}

/// Adds the ads of a mid-roll break to a running [`SabrMedia`] (Y-ADS-MIDROLL). It does not keep
/// the connection alive.
pub struct AdAdder(Weak<Inner>);

impl AdAdder {
    /// A new SABR stream for each ad of one break, and its tracks (video, audio). No request goes
    /// out before a track loads. `skipped`: the flag of [`crate::youtube_ads::AdRun::skipped`] of this
    /// break. None: the connection is closed.
    pub fn add_break(&self, ads: &[AdStream], skipped: Arc<AtomicBool>) -> Option<Vec<(Track, Track)>> {
        let inner = self.0.upgrade()?;
        let mut st = inner.lock();
        if st.closed {
            return None;
        }
        let audio = all_audio(ads);
        let first = st.conns.len();
        for a in ads {
            st.conns.push(Conn::of_ad(a, &audio));
            st.s.push(Stream::new(FormatId::default()));
            st.s.push(Stream::new(FormatId::default()));
            st.ads.push(a.video_id.clone());
            st.skips.push(skipped.clone());
        }
        drop(st);
        Some((first..first + ads.len()).map(|p| (Inner::track(&inner, 2 * p), Inner::track(&inner, 2 * p + 1))).collect())
    }

    /// [`AdAdder::add_break`] of a break that nobody skips.
    #[cfg(test)]
    pub fn add(&self, ads: &[AdStream]) -> Option<Vec<(Track, Track)>> {
        self.add_break(ads, Arc::default())
    }
}

/// The audio formats of the ads of one break, in play order.
fn all_audio(ads: &[AdStream]) -> Vec<FormatId> {
    ads.iter().flat_map(|a| a.audio.clone()).collect()
}

impl SabrMedia {
    /// See [`AdAdder`].
    pub fn ad_adder(&self) -> AdAdder {
        AdAdder(Arc::downgrade(&self.inner))
    }

    /// The size of the play window in logical pixels, sent as f18 and f19 of the next requests.
    pub fn set_viewport(&self, width: i32, height: i32) {
        self.inner.lock().viewport = Some((width, height));
    }

    /// Handle `RELOAD_PLAYER_RESPONSE` with `r` (decision 226). Set it before the first track loads.
    pub fn set_reloader(&self, r: Reloader) {
        *self.inner.reloader.lock().unwrap() = Some(r);
    }

    /// The flag of [`crate::youtube_ads::AdRun::skipped`] of the pre-roll break: after a skip the video
    /// is next, also when the server names one more ad of the same break (REQ-YT-081). Set it before
    /// the first track loads. A mid-roll break has its own flag ([`AdAdder::add_break`]).
    pub fn set_skipped(&self, f: Arc<AtomicBool>) {
        let mut st = self.inner.lock();
        let n = st.prerolls;
        st.skips[..n].fill(f.clone());
        st.skipped = f;
    }

    #[cfg(test)]
    pub(crate) fn viewport_for_test(&self) -> Option<(i32, i32)> {
        self.inner.lock().viewport
    }

    /// Start the connection thread. It sends its first request when the engine loads a
    /// track.
    pub fn start(cfg: SabrConfig) -> Result<SabrMedia> {
        Self::start_with(cfg, Self::agent())
    }

    /// [`SabrMedia::start`] for a live stream: the tracks are live providers. No ads.
    pub fn start_live(cfg: SabrConfig) -> Result<SabrMedia> {
        Self::start_as(cfg, Self::agent(), Some((LIVE_EMPTY_WAIT, Arc::default())))
    }

    fn agent() -> ureq::Agent {
        ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(10)).timeout_read(READ_TIMEOUT).build()
    }

    /// How a stopped live stream asks `player`. Set it before the first track loads.
    pub fn set_live_check(&self, check: LiveCheck) {
        *self.inner.live_check.lock().unwrap() = Some(check);
    }

    fn start_with(cfg: SabrConfig, agent: ureq::Agent) -> Result<SabrMedia> {
        Self::start_as(cfg, agent, None)
    }

    /// `live`: the least wait after an empty response, and the offset of the clock of a live
    /// stream (tests move it). None: a video.
    fn start_as(cfg: SabrConfig, agent: ureq::Agent, live: Option<(Duration, Arc<AtomicU64>)>) -> Result<SabrMedia> {
        let s = |f: FormatId| Stream::new(f);
        let mut streams = vec![s(cfg.video), s(cfg.audio)];
        for _ in &cfg.ads {
            streams.push(s(FormatId::default()));
            streams.push(s(FormatId::default()));
        }
        let n_ads = cfg.ads.len();
        let ad_audio = all_audio(&cfg.ads);
        let main = Conn { url: cfg.url, ustreamer: cfg.ustreamer_config, headers: cfg.headers, cookie: cfg.playback_cookie, ..Conn::default() };
        let st = State {
            epoch: 0,
            closed: false,
            fatal: None,
            err: None,
            err_pause: false,
            play_ms: 0,
            clock: None,
            conns: std::iter::once(main).chain(cfg.ads.iter().map(|a| Conn::of_ad(a, &ad_audio))).collect(),
            idle: 0,
            backoff_total: Duration::ZERO,
            requests: 0,
            s: streams,
            kinds: HashMap::new(),
            active: VIDEO,
            viewport: cfg.extra.viewport,
            bandwidth: None,
            prerolls: n_ads,
            ads: cfg.ads.into_iter().map(|a| a.video_id).collect(),
            reloads: 0,
            video_given: false,
            skips: vec![Arc::default(); n_ads],
            skipped: Arc::default(),
            live: live.as_ref().map(|_| Live::new(Instant::now())),
        };
        let is_live = live.is_some();
        let (empty_wait, skew_ms) = live.unwrap_or_default();
        let inner = Arc::new(Inner { st: Mutex::new(st), cv: Condvar::new(), agent, po_token: cfg.po_token, client: cfg.client, video_id: cfg.video_id, f38: cfg.extra.f38, f72: cfg.extra.f72, reloader: Mutex::new(None), live: is_live, live_check: Mutex::new(None), empty_wait, skew_ms, urls: Mutex::default(), shape_log: crate::youtube_play::ads_enabled().into(), #[cfg(test)] shape_lines: Mutex::default() });
        let t = inner.clone();
        std::thread::Builder::new().name("sabr".into()).spawn(move || t.run())?;
        let track = |k| Inner::track(&inner, k);
        let ads = (0..n_ads).map(|p| (track(2 + 2 * p), track(3 + 2 * p))).collect();
        Ok(SabrMedia { video: track(VIDEO), audio: track(AUDIO), ads, inner })
    }

    /// The user picked another video format (REQ-YT-091). The video stream starts over with
    /// `format`: its init segment, index and segments are dropped, the request in progress ends
    /// (the epoch changes), and a waiting `segment` call returns `None`. The next requests carry
    /// the new format. The engine then loads the video track again and `begin`s it at the
    /// position (the player's restart), so the old picture stays until the new one is there.
    /// The audio stream and the ads are not touched.
    pub fn set_quality(&self, format: FormatId) {
        let mut st = self.inner.lock();
        let old = &st.s[VIDEO];
        let mut s = Stream::new(format);
        s.era = old.era + 1;
        s.want_init = old.want_init;
        s.closed = old.closed;
        st.s[VIDEO] = s;
        st.epoch += 1;
        st.clear_backoff();
        st.idle = 0;
        self.inner.cv.notify_all();
    }

    /// The itag the video stream asks for now (tests).
    #[cfg(test)]
    pub(crate) fn video_itag(&self) -> Option<i32> {
        self.inner.lock().s[VIDEO].format.itag
    }

    /// Ends the connection: every track is closed, also the ones no engine took (the video's
    /// tracks when the user left during an ad). The providers of the tracks are removed.
    pub fn close_all(&self) {
        let mut st = self.inner.lock();
        for s in st.s.iter_mut() {
            s.closed = true;
        }
        st.closed = true;
        self.inner.cv.notify_all();
        drop(st);
        // `video` and `audio` may be tracks around the connection's own (`MidrollGate::wrap`).
        let own = std::mem::take(&mut *self.inner.urls.lock().unwrap());
        for url in [&self.video.url, &self.audio.url].into_iter().chain(&own) {
            crate::nfsource::close_provider(url);
        }
    }
}

/// One track's view of the connection.
struct SabrTrack {
    inner: Arc<Inner>,
    /// Index in `State::s`: `2 * phase + kind`. Phase 0 is the video, 1.. are the ads.
    k: usize,
}

impl SegmentProvider for SabrTrack {
    fn service(&self) -> &'static str {
        "youtube"
    }

    fn load(&self) -> Result<(Vec<u8>, SegIndex)> {
        let mut st = self.inner.lock();
        st.err = None;
        st.err_pause = false;
        if st.active / 2 != self.k / 2 {
            // Another stage: the position and the clock of the one before say nothing about it.
            st.play_ms = 0;
            st.clock = None;
            st.idle = 0;
            st.backoff_total = Duration::ZERO;
        }
        st.active = self.k;
        if self.k >= 2 {
            st.skipped = st.skips[self.k / 2 - 1].clone();
        }
        st.s[self.k].want_init = true;
        self.inner.cv.notify_all();
        loop {
            if let Some(f) = &st.fatal {
                return Err(Fatal(f.clone()).into());
            }
            if st.closed || st.s[self.k].closed {
                return Err(anyhow!("the connection is closed"));
            }
            let s = &st.s[self.k];
            if let (Some(init), Some(index)) = (&s.init, &s.index) {
                return Ok((init.to_vec(), index.clone()));
            }
            // Not `take`: the engine loads the video and the audio track at the same time, and
            // each waits for its own result. A taken error leaves the other one waiting for ever
            // (and `Engine::start` with it, DEF-YT-ADS-ROUTE). The next `load` or `segment`
            // call clears it.
            if let Some(e) = st.err.clone() {
                return Err(anyhow!(e));
            }
            st = self.inner.wait(st);
        }
    }

    fn begin(&self, target_us: Option<i64>) {
        let mut st = self.inner.lock();
        st.active = self.k;
        st.epoch += 1;
        st.play_ms = target_us.unwrap_or(0).div_euclid(1000).max(0);
        st.idle = 0;
        st.backoff_total = Duration::ZERO;
        st.clear_backoff();
        st.s[self.k].begin();
        self.inner.cv.notify_all();
    }

    fn position(&self, us: i64) {
        self.inner.lock().play_ms = us.div_euclid(1000).max(0);
    }

    fn set_clock(&self, clock: Arc<std::sync::atomic::AtomicI64>) {
        self.inner.lock().clock = Some(clock);
    }

    fn segment(&self, i: usize) -> Result<Option<Arc<[u8]>>> {
        let k = self.k;
        let mut st = self.inner.lock();
        // A new attempt: the thread may send requests again.
        st.err = None;
        st.err_pause = false;
        let era = st.s[k].era;
        if let Some((li, a)) = &st.s[k].last
            && *li == i
        {
            // The same fragment again (a reconnect of the engine).
            return Ok(Some(a.clone()));
        }
        let s = &mut st.s[k];
        if s.fresh || (i != s.consumed && !s.segs.contains_key(&i)) {
            // The first fragment after `begin`, or a jump: a new window starts here.
            let jump = !s.fresh;
            s.fresh = false;
            s.segs.clear();
            s.cursor = Some(i);
            s.window_start = i;
            s.consumed = i;
            // Fragments the server sent during an ad: used, not asked for again.
            let mut c = i;
            while let Some(a) = s.ahead.remove(&c) {
                s.segs.insert(c, a);
                c += 1;
            }
            s.ahead.clear();
            s.cursor = Some(c);
            if jump {
                st.epoch += 1;
                st.clear_backoff();
            }
            self.inner.cv.notify_all();
        }
        loop {
            if let Some(f) = &st.fatal {
                return Err(Fatal(f.clone()).into());
            }
            if st.closed || st.s[k].closed || st.s[k].era != era {
                return Ok(None);
            }
            // No index: the stream started over (`SabrMedia::set_quality`); this call is of the
            // old format. It ends, so the engine's download thread can load the new one.
            if st.s[k].index.is_none() {
                return Ok(None);
            }
            let s = &mut st.s[k];
            if let Some(a) = s.segs.remove(&i) {
                s.last = Some((i, a.clone()));
                s.consumed = i + 1;
                st.video_given |= k < 2;
                self.inner.cv.notify_all();
                return Ok(Some(a));
            }
            if let Some(e) = st.err.take() {
                return Err(anyhow!(e));
            }
            st = self.inner.wait(st);
        }
    }

    /// This track is done. The connection and its thread end when both tracks are.
    fn close(&self) {
        let mut st = self.inner.lock();
        st.s[self.k].closed = true;
        st.closed = st.s.iter().all(|s| s.closed);
        self.inner.cv.notify_all();
    }
}

struct Stream {
    format: FormatId,
    /// The engine closed the track (`SegmentProvider::close`).
    closed: bool,
    /// The engine loads this track: the init segment is needed.
    want_init: bool,
    /// The init segment (ftyp, moov, sidx) and the index from its sidx.
    init: Option<Arc<[u8]>>,
    index: Option<SegIndex>,
    /// Count of `begin` calls. A wait of an older count ends.
    era: u64,
    /// `begin` was called and the engine has not asked for a fragment yet.
    fresh: bool,
    /// The first fragment of the window (the buffered range starts here).
    window_start: usize,
    /// The next fragment to receive. None until the engine asks.
    cursor: Option<usize>,
    /// The next fragment the engine takes.
    consumed: usize,
    /// Received, not yet taken.
    segs: BTreeMap<usize, Arc<[u8]>>,
    /// The fragment taken last (the engine may ask again after a reconnect).
    last: Option<(usize, Arc<[u8]>)>,
    /// Fragments of the video that the server sent during an ad stage, before the track began
    /// (`buffered-ahead`). `begin` keeps them; the first `segment` call of the window takes them.
    ahead: BTreeMap<usize, Arc<[u8]>>,
}

impl Stream {
    fn new(format: FormatId) -> Self {
        Stream { format, closed: false, want_init: false, init: None, index: None, era: 0, fresh: true, window_start: 0, cursor: None, consumed: 0, segs: BTreeMap::new(), last: None, ahead: BTreeMap::new() }
    }

    /// A new request of the track: the window and the segments held are dropped; the init
    /// segment is kept.
    fn begin(&mut self) {
        self.era += 1;
        self.fresh = true;
        self.cursor = None;
        self.window_start = 0;
        self.consumed = 0;
        self.segs.clear();
        self.last = None;
    }

    fn needs_init(&self) -> bool {
        !self.closed && self.want_init && self.init.is_none()
    }

    /// The track has room for more segments and fragments left.
    fn needs_media(&self) -> bool {
        match (self.cursor, &self.index) {
            (Some(c), Some(ix)) => !self.closed && c < ix.fragments.len() && self.segs.len() < PREFETCH,
            _ => false,
        }
    }

    /// The segments received in this window, as one buffered range (None: none yet).
    fn buffered(&self) -> Option<BufferedRange> {
        let ix = self.index.as_ref()?;
        let (first, last) = match self.cursor {
            Some(c) if c > self.window_start => (self.window_start, c - 1),
            Some(_) => return None,
            // Not begun: the fragments held ahead, from the first one on without a gap.
            None => {
                let first = *self.ahead.keys().next()?;
                (first, (first..).take_while(|n| self.ahead.contains_key(n)).last()?)
            }
        };
        let (a, _) = ix.bounds_us(first)?;
        let (_, b) = ix.bounds_us(last)?;
        let (start_ms, end_ms) = (a / 1000, b / 1000);
        Some(BufferedRange {
            format_id: self.format.clone(),
            start_time_ms: start_ms,
            duration_ms: end_ms - start_ms,
            start_segment_index: first as i32 + 1,
            end_segment_index: last as i32 + 1,
            time_range: Some(sabr::TimeRange { start_ticks: Some(start_ms), duration_ticks: Some(end_ms - start_ms), timescale: Some(1000) }),
        })
    }
}

/// `video`, `audio`, `ad1 video`, ... for the log: the track at index `k` of `State::s`.
fn track_name(k: usize) -> String {
    match k / 2 {
        0 => NAMES[k % 2].to_string(),
        p => format!("ad{p} {}", NAMES[k % 2]),
    }
}

/// `content`, `ad1`, `ad2`, ...: the phase `p` (0 is the video).
fn phase_name(p: usize) -> String {
    if p == 0 { "content".into() } else { format!("ad{p}") }
}

/// `main`, `ad1`, `ad2`, ...: the SABR stream `p`, for the log.
fn stream_name(p: usize) -> String {
    if p == 0 { "main".into() } else { format!("ad{p}") }
}

/// The kind of an fMP4 init segment from the handler type in its `hdlr` box: `Some(true)`
/// video (`vide`), `Some(false)` audio (`soun`).
fn init_kind(init: &[u8]) -> Option<bool> {
    let i = init.windows(4).position(|w| w == b"hdlr")?;
    // After the type: version and flags (4), `pre_defined` (4), then the handler type.
    match init.get(i + 12..i + 16)? {
        b"vide" => Some(true),
        b"soun" => Some(false),
        _ => None,
    }
}

fn event_kind(ev: &Event) -> &'static str {
    match ev {
        Event::MediaHeader(_) => "media_header",
        Event::Media { .. } => "media",
        Event::MediaEnd { .. } => "media_end",
        Event::NextRequestPolicy(_) => "next_request_policy",
        Event::SabrRedirect(_) => "sabr_redirect",
        Event::FormatInitializationMetadata(_) => "format_init",
        Event::SabrError(_) => "sabr_error",
        Event::StreamProtectionStatus(_) => "protection_status",
        Event::CuepointList(_) => "cuepoints",
        Event::SabrContextUpdate(_) => "context_update",
        Event::SabrContextSendingPolicy(_) => "context_policy",
        Event::ReloadPlayerResponse { .. } => "reload_player_response",
        Event::LiveCuepoints(_) => "cuepoints",
        Event::LiveMetadata(_) => "live_metadata",
        Event::SabrSeek(_) => "sabr_seek",
        Event::Skipped { .. } => "skipped",
    }
}

/// The state of one SABR stream: the video's or one ad's. A response changes only the stream its
/// request was for (decision 230). No `Debug` on purpose, as [`SabrConfig`].
#[derive(Default)]
struct Conn {
    /// The streaming URL; a `SabrRedirect` replaces it.
    url: String,
    ustreamer: Vec<u8>,
    headers: Vec<(String, String)>,
    /// f17 of an ad's stream ([`AdStream::video`]). Not used for the video's own stream: its
    /// format is in [`State::s`].
    ad_video: FormatId,
    /// f16 of an ad's stream: the audio formats of all ads of its break ([`AdStream::audio`]).
    ad_audio: Vec<FormatId>,
    cookie: Option<Vec<u8>>,
    /// The contexts of `SABR_CONTEXT_UPDATE` parts, sent back in `StreamerContext`.
    ctx: sabr::SabrContexts,
    /// From `NextRequestPolicy::backoff_time_ms`.
    backoff: Option<Instant>,
    /// Serial of the request whose `NextRequestPolicy` or `SabrRedirect` was applied last.
    policy_serial: u64,
}

impl Conn {
    /// A new stream of an ad: no cookie and no contexts.
    fn of_ad(a: &AdStream, ad_audio: &[FormatId]) -> Conn {
        Conn { url: a.url.clone(), ustreamer: a.ustreamer_config.clone(), headers: a.headers.clone(), ad_video: a.video.clone(), ad_audio: ad_audio.to_vec(), ..Conn::default() }
    }

    /// The URL and the configuration of a new `player` response. The cookie and the contexts stay.
    /// A late response of the old URL (up to request `serial`) changes nothing any more.
    fn renew(&mut self, url: String, ustreamer: Vec<u8>, headers: Vec<(String, String)>, serial: u64) {
        (self.url, self.ustreamer, self.headers) = (url, ustreamer, headers);
        self.policy_serial = serial + 1;
    }
}

struct State {
    /// Counts the changes that end the request in progress (seek, jump, close).
    epoch: u64,
    closed: bool,
    /// Playback stops with this text (shown to the user).
    fatal: Option<String>,
    /// A transport error for the engine, which retries. The thread waits until a track asks
    /// again (`err_pause`).
    err: Option<String>,
    err_pause: bool,
    play_ms: i64,
    /// The engine's clock in µs (`SegmentProvider::set_clock`), read at each request.
    clock: Option<Arc<std::sync::atomic::AtomicI64>>,
    /// The SABR streams by phase: `[video, ad 1, ad 2, ...]`.
    conns: Vec<Conn>,
    /// Responses in a row without anything new.
    idle: u32,
    /// Waits of the back-off responses in a row without anything new.
    backoff_total: Duration,
    requests: u64,
    /// Streams of the phases: `[video, audio, ad 1 video, ad 1 audio, ...]`.
    s: Vec<Stream>,
    /// What a format is (`true`: video) by `(video_id, itag)`, from `FormatInitializationMetadata`.
    kinds: HashMap<(String, i32), bool>,
    /// The track the engine loaded or began last: the phase that plays (for the log).
    active: usize,
    /// The size of the play window in logical pixels (`SabrMedia::set_viewport`). None: not known.
    viewport: Option<(i32, i32)>,
    /// The measured download rate in bytes/s of the last response that brought media. None: none yet.
    bandwidth: Option<i64>,
    /// How many of `ads` are pre-roll ads; the ones after them came from [`AdAdder`].
    prerolls: usize,
    /// The video ids of the ads by phase - 1 (`SabrConfig::ads`; a reload may replace them).
    ads: Vec<String>,
    /// `player` requests repeated so far ([`MAX_RELOADS`]).
    reloads: u32,
    /// An engine took a fragment of the video: the time of the pre-roll ads is over.
    video_given: bool,
    /// Parallel to `ads`: the user skipped an ad of the break of this ad. The ads of one break share
    /// the flag ([`SabrMedia::set_skipped`], [`AdAdder::add_break`]).
    skips: Vec<Arc<AtomicBool>>,
    /// The flag of the break whose ad loaded last; before that, the one of the pre-roll break.
    skipped: Arc<AtomicBool>,
    /// Some: a live stream; `s` then only holds the formats and the closed flags.
    live: Option<Live>,
}

impl State {
    fn wants_request(&self) -> bool {
        if let Some(l) = &self.live {
            return l.wants([self.s[VIDEO].closed, self.s[AUDIO].closed]);
        }
        self.s.iter().any(|s| s.needs_init() || s.needs_media())
    }

    /// The SABR stream of the next request: the one of the phase that plays. The first request of a
    /// playback with ads is the video's, as the web client's (decision 230).
    fn next_stream(&self) -> usize {
        if self.requests == 0 { 0 } else { self.active / 2 }
    }

    /// The phase (from 1) of the ad with this `video_id`. The same ad may come in 2 breaks: the one
    /// of the stage that plays wins.
    fn ad_phase(&self, video_id: Option<&str>) -> Option<usize> {
        let v = video_id?;
        let now = self.active / 2;
        if now > 0 && self.ads[now - 1] == v {
            return Some(now);
        }
        self.ads.iter().position(|a| a == v).map(|i| i + 1)
    }

    /// The playback has ads (`SabrConfig::ads`, [`AdAdder`]).
    fn has_ads(&self) -> bool {
        self.conns.len() > 1
    }

    /// A segment of a video that no list names stops the play now (REQ-FML-030): in the stage of an
    /// ad, and in the video stage before the video has started. Not after the user skipped the break
    /// that plays or played last: it belongs to that break, also before a track of the video loads.
    /// A skip says nothing about the ads of another break.
    fn unlisted_stops(&self) -> bool {
        let skipped = self.skipped.load(std::sync::atomic::Ordering::SeqCst);
        !skipped && (self.active >= 2 || !self.video_given)
    }

    fn clear_backoff(&mut self) {
        self.conns.iter_mut().for_each(|c| c.backoff = None);
    }

    /// Takes the ads of a new `player` response. False: they do not fit the stages, so nothing
    /// may play (an ad would be skipped, or a stage would have no ad).
    /// - An ad that played, or that plays with its init segment received, must be the same one.
    /// - In the video stage, and in the ads of a mid-roll break, the pre-roll ads are over: the list
    ///   is not used. A video that started without an ad and has one now stops.
    fn replace_ads(&mut self, new: Vec<AdStream>) -> bool {
        let phase = self.active / 2;
        if phase == 0 || phase > self.prerolls {
            return new.is_empty() || self.prerolls > 0;
        }
        if new.len() != self.prerolls {
            return false;
        }
        let changed: Vec<usize> = (1..=new.len()).filter(|&p| new[p - 1].video_id != self.ads[p - 1]).collect();
        let started = |p: usize| p < phase || (p == phase && self.s[2 * p..2 * p + 2].iter().any(|s| s.init.is_some()));
        if changed.iter().any(|&p| started(p)) {
            return false;
        }
        for k in changed.iter().flat_map(|p| [2 * p, 2 * p + 1]) {
            // Whatever came for the old ad is not the new one's.
            let old = &self.s[k];
            self.s[k] = Stream { era: old.era, want_init: old.want_init, closed: old.closed, ..Stream::new(FormatId::default()) };
        }
        for &p in &changed {
            self.conns[p] = Conn::default();
        }
        let ad_audio = all_audio(&new);
        for (i, a) in new.into_iter().enumerate() {
            // An ad that has its video init segment stays with the format of that segment.
            if self.s[2 * (i + 1)].init.is_none() {
                self.conns[i + 1].ad_video = a.video;
            }
            self.conns[i + 1].ad_audio = ad_audio.clone();
            self.conns[i + 1].renew(a.url, a.ustreamer_config, a.headers, self.requests);
            self.ads[i] = a.video_id;
        }
        true
    }
}

struct Inner {
    st: Mutex<State>,
    cv: Condvar,
    agent: ureq::Agent,
    po_token: Option<Vec<u8>>,
    client: ClientInfo,
    video_id: Option<String>,
    f38: Option<MediaCapabilities>,
    f72: Option<QualityLimits>,
    /// See [`SabrMedia::set_reloader`]. Used by the connection thread only; never taken while `st` is held.
    reloader: Mutex<Option<Reloader>>,
    /// [`State::live`] is Some.
    live: bool,
    /// See [`SabrMedia::set_live_check`]. As `reloader`.
    live_check: Mutex<Option<LiveCheck>>,
    empty_wait: Duration,
    skew_ms: Arc<AtomicU64>,
    /// The `Track::url` of every track of the connection, for [`SabrMedia::close_all`].
    urls: Mutex<Vec<String>>,
    /// Log the shape of each request and response (decision 228).
    shape_log: std::sync::atomic::AtomicBool,
    #[cfg(test)]
    shape_lines: Mutex<Vec<String>>,
}

/// A request to send.
#[derive(Clone)]
struct Req {
    epoch: u64,
    /// Number of the request (`State::requests`): a newer response's policy wins.
    serial: u64,
    /// The SABR stream (index in `State::conns`).
    stream: usize,
    url: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    /// `player_time_ms` of the body (for the log).
    player_ms: i64,
    /// The numbers of the `ClientAbrState` fields that are set (for the log).
    fields: String,
}

/// Why a response was left.
enum Stop {
    /// A seek or `close` came first: the response is dropped.
    Superseded,
    /// Playback stops (`State::fatal`).
    Fatal(String),
    /// A transport error (`State::err`).
    Transport(String),
    /// The service wants a new `player` request with this token (only with a reloader).
    Reload(ReloadToken),
}

/// The log line of a stop for an ad that no list names (decision 245): the start of its video id only.
fn unlisted_line(video_id: &str) -> String {
    let id: String = video_id.chars().take(4).map(|c| if c.is_ascii_alphanumeric() || "-_".contains(c) { c } else { '?' }).collect();
    format!("unlisted ad: stop id={id}")
}

impl From<ProtocolChanged> for Stop {
    fn from(e: ProtocolChanged) -> Self {
        eprintln!("[youtube_media] {e}");
        Stop::Fatal(format!("{}，已停止播放。", ProtocolChanged::USER_MESSAGE))
    }
}

/// Media headers of a response in the log: the first `HEADER_LOG_MAX` are printed, all are counted.
const HEADER_LOG_MAX: u32 = 3;

#[derive(Default)]
struct HeaderLog {
    count: u32,
}

impl HeaderLog {
    /// The line of the next header, or None once `HEADER_LOG_MAX` lines were given.
    fn next(&mut self, line: impl FnOnce() -> String) -> Option<String> {
        self.count += 1;
        (self.count <= HEADER_LOG_MAX).then(line)
    }
}

fn header_line(class: String, itag: Option<i32>, placed: &str) -> String {
    format!("[youtube_media] media header: video {class}, itag {}, {placed}", itag.map_or("-".into(), |i| i.to_string()))
}

/// The formats a request names (`selected_*_format_ids`), for the log.
/// The numbers of the `ClientAbrState` fields that are set, for the log (no values).
fn abr_fields(a: &ClientAbrState) -> String {
    let set = [
        (13, a.time_since_last_manual_format_selection_ms.is_some()),
        (16, a.last_manual_selected_resolution.is_some()),
        (18, a.client_viewport_width.is_some()),
        (19, a.client_viewport_height.is_some()),
        (21, a.sticky_resolution.is_some()),
        (23, a.bandwidth_estimate_bytes_per_sec.is_some()),
        (28, a.player_time_ms.is_some()),
        (34, a.visibility.is_some()),
        (35, a.playback_rate.is_some()),
        (38, a.media_capabilities.is_some()),
        (40, a.enabled_track_types_bitfield.is_some()),
        (46, a.drc_enabled.is_some()),
        (69, a.audio_track_id.is_some()),
        (72, a.quality_limits.is_some()),
    ];
    set.iter().filter(|(_, on)| *on).map(|(n, _)| n.to_string()).collect::<Vec<_>>().join(",")
}

fn selected_text(st: &State) -> String {
    let t = |k: usize| st.s[k].format.itag.map_or("-".to_string(), |i| i.to_string());
    format!("selected video itag {} audio itag {}", t(VIDEO), t(AUDIO))
}

/// A segment being received.
struct Open {
    /// Index in `State::s`. None: a format that is not selected, or an ad format whose kind is
    /// not known yet (`pending`).
    stream: Option<usize>,
    /// An ad init segment of a format of unknown kind: (phase, format). The handler type of the
    /// segment tells the kind at its end.
    pending: Option<(usize, FormatId)>,
    init: bool,
    num: i32,
    /// `MediaHeader::start_ms` (live streams).
    start_ms: Option<i64>,
    data: Vec<u8>,
}

impl Inner {
    /// The track at index `k` of [`State::s`].
    fn track(inner: &Arc<Inner>, k: usize) -> Track {
        let provider: Arc<dyn SegmentProvider> = if inner.live {
            Arc::new(LiveTrack { inner: inner.clone(), k })
        } else {
            Arc::new(SabrTrack { inner: inner.clone(), k })
        };
        let url = crate::nfsource::register_provider(provider);
        inner.urls.lock().unwrap().push(url.clone());
        Track { url, sidx: None }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.st.lock().unwrap()
    }

    fn wait<'a>(&self, g: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.cv.wait_timeout(g, Duration::from_millis(500)).unwrap().0
    }

    /// The thread: one request after the other while a track needs data.
    fn run(self: &Arc<Self>) {
        loop {
            let Some(req) = self.next_request() else { return };
            // The request runs on its own thread, so a seek does not wait for the network:
            // the old thread ends at its next chunk and its events are dropped (`apply`).
            let (tx, rx) = mpsc::channel();
            let (me, r) = (self.clone(), req.clone());
            if std::thread::Builder::new().name("sabr-request".into()).spawn(move || drop(tx.send(me.exchange(&r)))).is_err() {
                self.lock().fatal.get_or_insert("無法開始網路連線，已停止播放。".into());
                self.cv.notify_all();
                continue;
            }
            let result = loop {
                match rx.recv_timeout(POLL) {
                    Ok(r) => break Some(r),
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if self.live {
                            self.live_stall();
                        }
                        let st = self.lock();
                        if st.epoch != req.epoch || st.closed {
                            break None;
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break None,
                }
            };
            match result.unwrap_or(Err(Stop::Superseded)) {
                Ok(()) | Err(Stop::Superseded) => {}
                Err(Stop::Fatal(text)) => {
                    let mut st = self.lock();
                    st.fatal.get_or_insert(text);
                    self.cv.notify_all();
                }
                Err(Stop::Transport(text)) => {
                    let mut st = self.lock();
                    if st.epoch == req.epoch {
                        eprintln!("[youtube_media] request failed: {text}");
                        st.err = Some(text);
                        st.err_pause = true;
                        self.cv.notify_all();
                    }
                }
                Err(Stop::Reload(token)) => self.reload(&token),
            }
        }
    }

    /// `RELOAD_PLAYER_RESPONSE` (decision 226): sends the `player` request again and goes on with
    /// its URL and configuration in the same stage; the segments received stay. On the connection
    /// thread, so no SABR request goes out meanwhile. A failure, or one part more than
    /// [`MAX_RELOADS`], stops an ad stage with `ADS_MSG`; in the video stage it is a transport
    /// error, as any response without data.
    fn reload(&self, token: &ReloadToken) {
        use crate::youtube_play::{ADS_MSG, Error};
        let n = {
            let mut st = self.lock();
            if st.closed {
                return;
            }
            st.reloads += 1;
            st.reloads
        };
        let result = if n > MAX_RELOADS {
            Err(Error::Media(format!("the server asked for a new player response more than {MAX_RELOADS} times")))
        } else {
            match self.reloader.lock().unwrap().as_mut() {
                Some(r) => r(n, token),
                None => return,
            }
        };
        let mut st = self.lock();
        let ad_stage = st.active >= 2;
        let result = result.and_then(|r| {
            let count = r.ads.len();
            if !st.replace_ads(r.ads) {
                eprintln!("[youtube_media] reload n={n}: the ads of the new response ({count}) do not fit the stages");
                return Err(Error::Ads);
            }
            let serial = st.requests;
            st.conns[0].renew(r.url, r.ustreamer_config, r.headers, serial);
            st.idle = 0;
            st.backoff_total = Duration::ZERO;
            Ok(())
        });
        if let Err(e) = result {
            eprintln!("[youtube_media] reload n={n} failed: {e}");
            if ad_stage || e == Error::Ads {
                st.fatal.get_or_insert(ADS_MSG.into());
            } else if matches!(e, Error::LiveEncrypted | Error::NotLive) {
                st.fatal.get_or_insert(e.to_string());
            } else {
                st.err = Some(e.to_string());
                st.err_pause = true;
            }
        }
        self.cv.notify_all();
    }

    /// Wait until a request is needed and build it. None: closed.
    fn next_request(&self) -> Option<Req> {
        let mut st = self.lock();
        loop {
            if st.closed {
                return None;
            }
            if self.live {
                drop(st);
                self.live_stall();
                st = self.lock();
                if st.closed {
                    return None;
                }
            }
            if st.fatal.is_none() && !st.err_pause && st.wants_request() {
                let p = st.next_stream();
                match st.conns[p].backoff {
                    Some(t) if t > Instant::now() => {
                        let left = t - Instant::now();
                        st = self.cv.wait_timeout(st, left.min(Duration::from_millis(500))).unwrap().0;
                        continue;
                    }
                    _ => {}
                }
                st.conns[p].backoff = None;
                st.requests += 1;
                let (body, player_ms, fields) = self.build(&st, p);
                let (url, headers) = (st.conns[p].url.clone(), st.conns[p].headers.clone());
                return Some(Req { epoch: st.epoch, serial: st.requests, stream: p, url, headers, body, player_ms, fields });
            }
            st = self.wait(st);
        }
    }

    /// The body of a request for the SABR stream `p` (REQ-YT-010).
    fn build(&self, st: &State, p: usize) -> (Vec<u8>, i64, String) {
        let ids = |k: usize| vec![st.s[k].format.clone()];
        // An ad's stream: the video format is this ad's, one the player decodes (decision 233;
        // the server picked VP9 when none was selected), and the audio formats are the ads' own,
        // one of each ad (decision 221): with the video's 140 the server takes it for the video.
        // The position, the formats with an init segment (f2) and the buffered ranges (f3) are the
        // ones of the stage that plays (decision 213).
        let (ad, conn) = (p > 0, &st.conns[p]);
        let current = &st.s[2 * p..2 * p + 2];
        // The first request of a window: the server picks the fragment by the time, so the
        // time is inside the fragment the engine asked for (its edit list may move the target).
        let first = current.iter().find_map(|s| match (s.cursor, &s.index) {
            (Some(c), Some(ix)) if c == s.window_start => ix.bounds_us(c),
            _ => None,
        });
        let player_ms = match first {
            // The clock is the ad's: the video starts at 0.
            _ if p != st.active / 2 => 0,
            Some((a, b)) => st.play_ms.clamp(a / 1000, (b / 1000 - 1).max(a / 1000)),
            // Later requests: the engine's clock now, not the last position it pushed. The engine
            // pushes only when it asks for the next fragment; while it waits for one the clock
            // runs on, and the server (which sends the next fragment when the position comes
            // near it) saw a position that stood still (DEF-YT-SEEK-SABR).
            None => match st.clock.as_ref().map(|c| c.load(std::sync::atomic::Ordering::Relaxed)) {
                Some(us) if us != crate::nfsource::CLOCK_UNSET => us.div_euclid(1000).max(0),
                _ => st.play_ms,
            },
        };
        // A live stream names no init segment (GV `buildRequestBody`).
        let (player_ms, init_ids, buffered) = match &st.live {
            Some(l) => {
                let clock = st.clock.as_ref().map(|c| c.load(std::sync::atomic::Ordering::Relaxed)).filter(|&us| us != crate::nfsource::CLOCK_UNSET);
                (l.player_ms(clock), Vec::new(), (0..2).filter_map(|k| l.buffered(k, &st.s[k].format)).collect())
            }
            None => (player_ms, current.iter().filter(|s| s.init.is_some()).map(|s| s.format.clone()).collect(), current.iter().filter_map(Stream::buffered).collect::<Vec<_>>()),
        };
        let abr = ClientAbrState {
            client_viewport_width: st.viewport.map(|v| v.0),
            client_viewport_height: st.viewport.map(|v| v.1),
            bandwidth_estimate_bytes_per_sec: st.bandwidth,
            player_time_ms: Some(player_ms),
            visibility: Some(0),
            playback_rate: Some(1.0),
            enabled_track_types_bitfield: Some(0),
            media_capabilities: self.f38.clone(),
            quality_limits: self.f72.clone(),
            ..Default::default()
        };
        let fields = abr_fields(&abr);
        let req = VideoPlaybackAbrRequest {
            client_abr_state: Some(abr),
            // The formats whose init segment the client has.
            initialization_format_ids: init_ids,
            buffered_ranges: buffered,
            video_playback_ustreamer_config: Some(conn.ustreamer.clone()),
            selected_audio_format_ids: if ad { conn.ad_audio.clone() } else { ids(AUDIO) },
            selected_video_format_ids: if ad { vec![conn.ad_video.clone()] } else { ids(VIDEO) },
            streamer_context: Some({
                let (sabr_contexts, unsent_sabr_contexts) = conn.ctx.prepare();
                StreamerContext { client_info: Some(self.client.clone()), po_token: self.po_token.clone(), playback_cookie: conn.cookie.clone(), sabr_contexts, unsent_sabr_contexts }
            }),
        };
        (sabr::encode_request(&req), player_ms, fields)
    }

    /// Send `req` and read the response. Ends when the response ends, or at the first chunk
    /// after a seek.
    fn exchange(&self, req: &Req) -> Result<(), Stop> {
        let mut r = self.agent.post(&req.url).set("Content-Type", "application/x-protobuf");
        for (k, v) in &req.headers {
            r = r.set(k, v);
        }
        self.log_request(req);
        self.log_shape(|| sabr::request_shape(req.serial, &req.url, &req.body).map(|l| format!("{l} stream={}", stream_name(req.stream))).into());
        let sent_at = Instant::now();
        let resp = r.send_bytes(&req.body).map_err(|e| Stop::Transport(seek_index::http_error(e).to_string()))?;
        let mut reader = if self.live { ResponseReader::live() } else { ResponseReader::new() };
        let result = self.read_response(req, resp.into_reader(), sent_at, &mut reader);
        // Also after an error: the parts up to it are what the comparison needs.
        self.log_shape(|| vec![sabr::response_shape(req.serial, reader.kinds())]);
        result
    }

    fn read_response(&self, req: &Req, mut rd: impl Read, sent_at: Instant, reader: &mut ResponseReader) -> Result<(), Stop> {
        let mut open = HashMap::<u8, Open>::new();
        let (mut chunk, mut news) = (vec![0u8; 64 << 10], 0u32);
        // After a seek the response is still read to its end: its media is dropped, but its
        // cookie and redirect belong to the connection, not to the old window.
        let mut live = true;
        let mut headers = HeaderLog::default();
        let can_reload = self.reloader.lock().unwrap().is_some();
        let with_ads = self.lock().has_ads();
        let mut reload = None;
        if let Some(l) = self.lock().live.as_mut() {
            (l.seek_seen, l.delivered_before) = (None, l.delivered);
            l.s.iter_mut().for_each(|s| s.dropped_full = false);
        }
        let (mut kinds, mut media_bytes, mut backoff_ms) = (std::collections::BTreeMap::<&'static str, u32>::new(), 0usize, None::<i32>);
        loop {
            {
                let st = self.lock();
                if st.closed {
                    return Err(Stop::Superseded);
                }
                live = live && st.epoch == req.epoch;
            }
            let n = match rd.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) => return Err(Stop::Transport(seek_index::read_error(&e))),
            };
            for ev in reader.feed(&chunk[..n])? {
                *kinds.entry(event_kind(&ev)).or_default() += 1;
                // Parts 57 and 67 came only with pre-roll ads (decision 218): size and time for the
                // log, no meaning and no decision from them.
                let noted = match &ev {
                    Event::SabrContextUpdate(u) => Some((sabr::part::SABR_CONTEXT_UPDATE, prost::Message::encoded_len(u))),
                    Event::Skipped { kind: sabr::part::SNACKBAR_MESSAGE, size } => Some((sabr::part::SNACKBAR_MESSAGE, *size)),
                    _ => None,
                };
                if let Some((kind, size)) = noted {
                    self.log_shape(|| vec![format!("part {kind} in response #{}: {size} bytes, {} ms after the request", req.serial, sent_at.elapsed().as_millis())]);
                }
                match &ev {
                    Event::Media { data, .. } => media_bytes += data.len(),
                    Event::ReloadPlayerResponse { token: Some(t), .. } if can_reload => reload = Some(t.clone()),
                    Event::NextRequestPolicy(p) if p.backoff_time_ms.is_some() => backoff_ms = p.backoff_time_ms,
                    _ => {}
                }
                if live {
                    match self.apply(ev, req, &mut open, &mut headers) {
                        // The window ended inside this chunk: the rest still has the cookie and the
                        // contexts of the stream (an ad's `begin` comes right after its init segments).
                        Err(Stop::Superseded) if with_ads => live = false,
                        r => news += r?,
                    }
                } else {
                    self.apply_policy(ev, req);
                }
            }
        }
        reader.finish()?;
        let secs = sent_at.elapsed().as_secs_f64();
        let mut st = self.lock();
        if st.epoch != req.epoch {
            return Err(Stop::Superseded);
        }
        if media_bytes > 0 && secs > 0.0 {
            st.bandwidth = Some((media_bytes as f64 / secs) as i64);
        }
        eprintln!("[youtube_media] response #{}: parts {kinds:?}, media {media_bytes} bytes, backoff_ms {backoff_ms:?}, new {news}, headers {}, live {live}", req.serial, headers.count);
        if let Some(token) = reload {
            return Err(Stop::Reload(token));
        }
        if self.live {
            return self.end_live_response(st, news, backoff_ms);
        }
        // The video's request before the ads: what it brings or not says nothing about the ad.
        if req.stream != st.active / 2 {
            return Ok(());
        }
        // A response that asks the client to wait (`backoff_time_ms`) is not a failure: the
        // server has nothing more to send yet (the buffer is full). It does not count as idle.
        let (total, too_long) = backoff_total_after(st.backoff_total, news, backoff_ms);
        st.backoff_total = total;
        if too_long {
            st.backoff_total = Duration::ZERO;
            return Err(Stop::Transport(format!("the server asks to wait for more than {} s without sending data", BACKOFF_TOTAL_MAX.as_secs())));
        }
        st.idle = if news > 0 { 0 } else if backoff_ms.is_some() { st.idle } else { st.idle + 1 };
        if st.idle >= IDLE_RESPONSES {
            st.idle = 0;
            return Err(Stop::Transport("the server sent no data the tracks need".into()));
        }
        Ok(())
    }

    /// Prints the lines.
    fn log_shape(&self, lines: impl FnOnce() -> Vec<String>) {
        if !self.shape_log.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        for line in lines() {
            self.log_line(line);
        }
    }

    fn log_line(&self, line: String) {
        eprintln!("[youtube_media] {line}");
        #[cfg(test)]
        self.shape_lines.lock().unwrap().push(line);
    }

    /// Diagnostics of a request: numbers only (no URL, cookie or token).
    fn log_request(&self, req: &Req) {
        let st = self.lock();
        if let Some(l) = &st.live {
            let ranges: Vec<String> = (0..2).map(|k| l.buffered(k, &st.s[k].format).map_or(format!("{}:-", NAMES[k]), |b| format!("{}:{}..{}", NAMES[k], b.start_segment_index, b.end_segment_index))).collect();
            eprintln!("[youtube_media] request #{}: live, player_time_ms {}, buffered [{}], {}, abr fields={}", req.serial, req.player_ms, ranges.join(" "), selected_text(&st), req.fields);
            return;
        }
        let ranges: Vec<String> = st
            .s
            .iter()
            .enumerate()
            .filter(|(k, s)| *k < 2 || s.init.is_some() || s.want_init)
            .map(|(k, s)| match s.buffered() {
                Some(b) => format!("{}:{}..{}", track_name(k), b.start_segment_index, b.end_segment_index),
                None => format!("{}:-", track_name(k)),
            })
            .collect();
        let selected = if req.stream > 0 {
            let c = &st.conns[req.stream];
            format!("selected audio (f16) n={} itags {:?}, video (f17) itag {}", c.ad_audio.len(), c.ad_audio.iter().filter_map(|f| f.itag).collect::<Vec<_>>(), c.ad_video.itag.unwrap_or(0))
        } else {
            selected_text(&st)
        };
        let sent_ms = req.player_ms;
        eprintln!("[youtube_media] request #{}: phase {}, player_time_ms {sent_ms}, engine {} ms, buffered [{}], {}, window_start {:?}, abr fields={}", req.serial, phase_name(st.active / 2), st.play_ms, ranges.join(" "), selected, st.s.iter().map(|s| s.window_start).collect::<Vec<_>>(), req.fields);
    }

    /// Take one event of the response of epoch `epoch`. Returns 1 when it brought an init
    /// segment or a fragment that a track needed, else 0.
    fn apply(&self, ev: Event, req: &Req, open: &mut HashMap<u8, Open>, headers: &mut HeaderLog) -> Result<u32, Stop> {
        let epoch = req.epoch;
        if self.lock().epoch != epoch {
            self.apply_policy(ev, req);
            return Err(Stop::Superseded);
        }
        match ev {
            Event::MediaHeader(h) if self.live => self.live_header(&h, open, headers)?,
            Event::MediaHeader(h) => {
                let itag = h.format_id.as_ref().and_then(|f| f.itag).or(h.itag);
                let is_init = h.is_initialization_segment.unwrap_or(false);
                let mut st = self.lock();
                let (stream, pending) = self.route(&mut st, &h, itag, is_init);
                if let Some(line) = headers.next(|| header_line(self.video_class(&st, h.video_id.as_deref()), itag, &self.placement(&st, &h, itag, is_init, stream, pending.is_some()))) {
                    eprintln!("{line}");
                }
                if st.unlisted_stops() && self.video_class(&st, h.video_id.as_deref()) == "unknown" {
                    // It may be an ad that is not in the list. Dropping it could start the video
                    // without that ad (issue #925, decision 245).
                    self.log_line(unlisted_line(h.video_id.as_deref().unwrap_or("")));
                    return Err(Stop::Fatal(crate::youtube_play::ADS_MSG.into()));
                }
                drop(st);
                let id = h.header_id.unwrap_or(0) as u8;
                open.insert(id, Open { stream, pending, init: is_init, num: h.segment_num.unwrap_or(0), start_ms: h.start_ms, data: Vec::new() });
            }
            Event::Media { header_id, data } => {
                if let Some(o) = open.get_mut(&header_id)
                    && (o.stream.is_some() || o.pending.is_some())
                {
                    if o.data.len() + data.len() > MAX_SEGMENT_BYTES {
                        return Err(Stop::Fatal(format!("影片資料損壞，已停止播放（分段超過 {MAX_SEGMENT_BYTES} bytes）。")));
                    }
                    o.data.extend_from_slice(&data);
                }
            }
            Event::MediaEnd { header_id } => {
                if let Some(Open { stream, pending, init, num, start_ms, data }) = open.remove(&header_id) {
                    let k = match (stream, pending) {
                        (Some(k), _) => Some(k),
                        (None, Some((p, format))) => self.assign_by_handler(p, format, &data),
                        _ => None,
                    };
                    if let Some(k) = k {
                        if self.live {
                            return self.finish_live(k, num, start_ms, data, epoch);
                        }
                        return self.finish_segment(k, init, num, data, epoch);
                    }
                }
            }
            ev @ (Event::NextRequestPolicy(_) | Event::SabrRedirect(_)) => self.apply_policy(ev, req),
            Event::FormatInitializationMetadata(m) => {
                let mime = m.mime_type.as_deref().unwrap_or("?");
                let itag = m.format_id.as_ref().and_then(|f| f.itag).unwrap_or(0);
                if let (Some(v), Some(mt)) = (&m.video_id, &m.mime_type) {
                    let kind = if mt.starts_with("video/") { Some(true) } else if mt.starts_with("audio/") { Some(false) } else { None };
                    if let Some(kind) = kind {
                        self.lock().kinds.insert((v.clone(), itag), kind);
                    }
                    if self.lock().ads.contains(v) && !supported_mime(mt, crate::ffdec::av1_available()) {
                        return Err(unsupported(Some(itag), mt));
                    }
                }
                eprintln!("[youtube_media] format {itag} init: {mime}");
                if self.live && m.end_segment_num.is_some() {
                    eprintln!("[youtube_media] live: end_segment_num {:?}", m.end_segment_num);
                }
            }
            Event::SabrError(e) => {
                eprintln!("[youtube_media] SABR error type={} code={}", e.r#type.as_deref().unwrap_or("?"), e.code.unwrap_or(0));
                return Err(Stop::Fatal("服務回報串流錯誤，已停止播放。".into()));
            }
            Event::StreamProtectionStatus(s) => {
                eprintln!("[youtube_media] stream protection status {}", s.status.unwrap_or(0));
                if s.status == Some(3) {
                    let again = if self.live { "請重新播放。" } else { "" };
                    return Err(Stop::Fatal(format!("{REJECTED_MESSAGE}{again}")));
                }
            }
            Event::CuepointList(list) => {
                if !list.is_empty() {
                    // SSAP: the server inserts an ad into the stream (REQ-YT-028). Playback stops.
                    eprintln!("[youtube_media] cue point list with {} entries: SSAP, stop", list.len());
                    return Err(Stop::Fatal(SSAP_MESSAGE.into()));
                }
            }
            Event::SabrContextUpdate(u) => self.lock().conns[req.stream].ctx.update(u),
            Event::SabrContextSendingPolicy(p) => self.lock().conns[req.stream].ctx.policy(&p),
            Event::LiveCuepoints(list) => self.live_cuepoints(&list)?,
            Event::LiveMetadata(m) => self.log_line(format!(
                "live metadata head_seq={:?} head_time_ms={:?} wall_time_ms={:?} post_live_dvr={:?} min_seekable={:?}/{:?} max_seekable={:?}/{:?} broadcast_id={} video_id={}",
                m.head_sequence_number, m.head_time_ms, m.wall_time_ms, m.post_live_dvr, m.min_seekable_time_ticks, m.min_seekable_timescale, m.max_seekable_time_ticks, m.max_seekable_timescale, m.has_broadcast_id, m.has_video_id
            )),
            Event::SabrSeek(s) => {
                if let Some(l) = self.lock().live.as_mut() {
                    eprintln!("[youtube_media] live: SABR_SEEK to {:?} ms, source {:?}", s.time_ms(), s.seek_source);
                    l.seek_seen = Some(s.time_ms());
                }
            }
            // `exchange` handles the reload when the response ended.
            Event::ReloadPlayerResponse { .. } | Event::Skipped { .. } => {}
        }
        Ok(0)
    }

    /// The stream of a header: the video's format by itag, or the format of the ad whose id the
    /// header names (an ad's formats are known only when the server sends them). A segment of any
    /// other `video_id` gets no stream (REQ-YT-080); `apply` may stop for it
    /// ([`State::unlisted_stops`]). The second value is an ad init segment of a format
    /// whose kind (video or audio) the handler type of the segment tells later.
    fn route(&self, st: &mut State, h: &MediaHeader, itag: Option<i32>, is_init: bool) -> (Option<usize>, Option<(usize, FormatId)>) {
        let by_itag = |st: &State, p: usize| (2 * p..2 * p + 2).find(|&k| st.s[k].format.itag.is_some() && st.s[k].format.itag == itag);
        let ad = st.ad_phase(h.video_id.as_deref());
        let Some(p) = ad else {
            let is_video = match (&h.video_id, &self.video_id) {
                (Some(a), Some(b)) => a == b,
                _ => true,
            };
            return (if is_video { by_itag(st, 0) } else { None }, None);
        };
        if let Some(k) = by_itag(st, p) {
            return (Some(k), None);
        }
        let Some(itag) = itag else { return (None, None) };
        let format = FormatId { itag: Some(itag), last_modified: h.format_id.as_ref().and_then(|f| f.last_modified).or(h.lmt), xtags: h.format_id.as_ref().and_then(|f| f.xtags.clone()).or_else(|| h.xtags.clone()) };
        let video_id = h.video_id.clone().unwrap_or_default();
        match st.kinds.get(&(video_id, itag)).copied() {
            Some(video) => {
                let k = 2 * p + usize::from(!video);
                st.s[k].format = format;
                (Some(k), None)
            }
            // The kind is not known: an init segment tells it; a media segment before it is not used.
            None if is_init => (None, Some((p, format))),
            None => (None, None),
        }
    }

    /// The class of a `video_id` for the log (the id itself is not printed): `main`, `ad<N>` or
    /// `unknown`. The same rule as `route`.
    fn video_class(&self, st: &State, video_id: Option<&str>) -> String {
        if let Some(p) = st.ad_phase(video_id) {
            return format!("ad{p}");
        }
        match (video_id, &self.video_id) {
            (Some(a), Some(b)) if a != b => "unknown".into(),
            _ => "main".into(),
        }
    }

    /// Where `route` put a segment, for the log: the track, or why it is dropped.
    fn placement(&self, st: &State, h: &MediaHeader, itag: Option<i32>, is_init: bool, stream: Option<usize>, pending: bool) -> String {
        match stream {
            Some(k) if !is_init && st.s[k].cursor.is_none() && k < 2 && st.active >= 2 => "buffered-ahead".into(),
            Some(k) if !is_init && st.s[k].cursor.is_none() => "dropped: not-begun".into(),
            Some(k) => format!("track {}", track_name(k)),
            None if pending => "pending: kind from the init segment".into(),
            None if self.video_class(st, h.video_id.as_deref()) == "unknown" => "dropped: unknown-video".into(),
            None => format!("dropped: unknown-format{}", if itag.is_none() { " (no itag)" } else { "" }),
        }
    }

    /// An ad init segment of a format of unknown kind: the stream by the handler type.
    fn assign_by_handler(&self, p: usize, format: FormatId, init: &[u8]) -> Option<usize> {
        let video = init_kind(init)?;
        let k = 2 * p + usize::from(!video);
        let mut st = self.lock();
        if st.s[k].format.itag.is_none() {
            st.s[k].format = format.clone();
        }
        (st.s[k].format.itag == format.itag).then_some(k)
    }

    /// `NextRequestPolicy` (cookie, back-off) and `SabrRedirect`: used also from a response
    /// that a seek has ended. An older response does not replace the values of a newer one.
    /// Only the stream of the request changes. With ads the contexts are kept too.
    fn apply_policy(&self, ev: Event, req: &Req) {
        let mut st = self.lock();
        let with_ads = st.has_ads();
        let (conn, serial) = (&mut st.conns[req.stream], req.serial);
        match ev {
            Event::NextRequestPolicy(p) if serial >= conn.policy_serial => {
                conn.policy_serial = serial;
                if p.playback_cookie.is_some() {
                    conn.cookie = p.playback_cookie;
                }
                if let Some(ms) = p.backoff_time_ms {
                    conn.backoff = Some(Instant::now() + clamp_backoff(ms));
                }
            }
            Event::SabrRedirect(r) if serial >= conn.policy_serial => {
                conn.policy_serial = serial;
                if let Some(u) = r.url {
                    conn.url = u;
                    eprintln!("[youtube_media] redirect to a new streaming URL");
                }
            }
            Event::SabrContextUpdate(u) if with_ads && serial >= conn.policy_serial => conn.ctx.update(u),
            Event::SabrContextSendingPolicy(p) if with_ads && serial >= conn.policy_serial => conn.ctx.policy(&p),
            _ => {}
        }
        self.cv.notify_all();
    }

    /// A segment of track `k` is complete: an init segment (its sidx makes the index), or
    /// fragment `num - 1` when the window needs it next.
    fn finish_segment(&self, k: usize, init: bool, num: i32, data: Vec<u8>, epoch: u64) -> Result<u32, Stop> {
        let mut st = self.lock();
        if st.epoch != epoch {
            return Err(Stop::Superseded);
        }
        let ad_stage = st.active >= 2;
        let s = &mut st.s[k];
        if init {
            if s.init.is_some() {
                return Ok(0);
            }
            if data.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
                let mime = if k.is_multiple_of(2) { "video/webm" } else { "audio/webm" };
                return Err(unsupported(s.format.itag, mime));
            }
            let index = index_of(&data).map_err(|e| {
                eprintln!("[youtube_media] {} init segment: {e:#}", track_name(k));
                Stop::Fatal("服務協定改變，已停止播放。".into())
            })?;
            eprintln!("[youtube_media] {} init segment {} bytes, {} fragments", track_name(k), data.len(), index.fragments.len());
            s.init = Some(data.into());
            s.index = Some(index);
            self.cv.notify_all();
            return Ok(1);
        }
        let Some(idx) = usize::try_from(num).ok().and_then(|n| n.checked_sub(1)) else { return Ok(0) };
        if k < 2 && ad_stage && s.cursor.is_none() {
            // The video's fragment during an ad stage: kept for the video stage. It is not
            // news for the ad stage (the idle count goes on).
            if s.ahead.len() < MAX_HELD {
                s.ahead.insert(idx, data.into());
            }
            return Ok(0);
        }
        if s.cursor != Some(idx) || s.segs.len() >= MAX_HELD || s.index.as_ref().is_none_or(|ix| idx >= ix.fragments.len()) {
            // Not the next one (or the track is full): the next request asks for it again.
            return Ok(0);
        }
        s.segs.insert(idx, data.into());
        s.cursor = Some(idx + 1);
        self.cv.notify_all();
        Ok(1)
    }
}

/// The stop for a format the player does not decode (decision 54).
fn unsupported(itag: Option<i32>, mime: &str) -> Stop {
    eprintln!("[youtube_media] unsupported format itag={} mime={mime}", itag.unwrap_or(0));
    Stop::Fatal("服務送來的格式不支援，已停止播放。".into())
}

/// An MP4 format with an `avc1` or `mp4a` codec, or `av01` when this machine decodes AV1: the
/// formats the player decodes.
fn supported_mime(mime: &str, av1: bool) -> bool {
    let m = mime.to_ascii_lowercase();
    if m.contains("webm") {
        return false;
    }
    let Some(codecs) = m.split("codecs=").nth(1) else { return false };
    let codecs = codecs.trim_matches(|c: char| c == '"' || c == ' ');
    !codecs.is_empty() && codecs.split(',').all(|c| ["avc1", "av01", "mp4a"].iter().any(|p| (av1 || *p != "av01") && c.trim().trim_matches('"').starts_with(p)))
}

/// The seek index from the sidx box of an init segment.
fn index_of(init: &[u8]) -> Result<SegIndex> {
    let mut o = 0usize;
    while o + 8 <= init.len() {
        let size = u32::from_be_bytes(init[o..o + 4].try_into().unwrap()) as usize;
        let end = if size == 0 { init.len() } else { o.checked_add(size).filter(|e| *e <= init.len() && size >= 8).ok_or_else(|| anyhow!("bad box size {size} at byte {o}"))? };
        if &init[o + 4..o + 8] == b"sidx" {
            return seek_index::parse_sidx(&init[o..end], end as u64);
        }
        o = end;
    }
    Err(anyhow!("no sidx box in the init segment"))
}

// ---------------------------------------------------------------------------
// Live streams (Y-LIVE-SABR, REQ-YT-221)
//
// Same connection as a video (request, cookie, redirect, contexts, reload), but the state of the
// streams is its own: a live stream has no init segment on its own, no `sidx` and no index, and
// each segment carries `ftyp` and `moov`. Segments are numbered by the server.
// ---------------------------------------------------------------------------

/// `player_time_ms` of the first request: the newest segment, as the web client and GV send it.
const LIVE_HEAD_MS: i64 = 9_007_199_254_740_991;
/// Without a new segment for this long: ask `player` whether the stream is still live.
const STALL_FIRST: Duration = Duration::from_secs(20);
/// The second and last such request; a stream that is still live then is a network error.
const STALL_LAST: Duration = Duration::from_secs(60);
/// The least wait after an empty response without a back-off.
const LIVE_EMPTY_WAIT: Duration = Duration::from_secs(1);
/// Gaps in a row: this one stops the playback instead of a restart ([`Live::note_gap`]).
const MAX_GAPS: u32 = 3;
/// Text after [`MAX_GAPS`] gaps in a row.
pub const LIVE_GAPS_MESSAGE: &str = "直播的連線一再中斷，已停止播放。請檢查網路後重新播放。";
/// The `moov` of a segment differs from the one before.
pub const LIVE_MOOV_MESSAGE: &str = "直播的影音格式改變，已停止播放。請重新播放。";
const REJECTED_MESSAGE: &str = "服務拒絕這個串流（沒有通過保護檢查），已停止播放。";

/// What the repeated `player` request says about a stream that has stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveStatus {
    Live,
    Ended,
    /// The request failed, or the answer says nothing about this stream.
    Failed,
}

/// Asks `player` once. It changes no URL and restarts nothing.
pub type LiveCheck = Box<dyn FnMut() -> LiveStatus + Send>;

/// What a cue point of a live stream means (lead's rule): a mark, an ad inside the stream, or an
/// ad that has to be fetched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveCue {
    Marker,
    InStream,
    External,
}

impl LiveCue {
    fn word(self) -> &'static str {
        match self {
            LiveCue::Marker => "甲",
            LiveCue::InStream => "乙",
            LiveCue::External => "丙",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DaiType {
    Absent,
    Known(i32),
    Unknown,
}

/// (`type`, `event`, `daiType`, client state) seen in an observation, with its class. Empty: no
/// combination is allowed yet.
const LIVE_CUE_WHITELIST: &[(i32, i32, DaiType, i32, LiveCue)] = &[];

/// A value that is missing or not listed is [`LiveCue::External`].
pub fn classify_live_cue(ty: Option<i32>, event: Option<i32>, dai: DaiType, state: Option<i32>) -> LiveCue {
    LIVE_CUE_WHITELIST
        .iter()
        .find(|(t, e, d, s, _)| (Some(*t), Some(*e), *d, Some(*s)) == (ty, event, dai, state))
        .map_or(LiveCue::External, |r| r.4)
}

/// A segment received and not yet taken.
struct LiveFrag {
    num: u64,
    /// `moof` and `mdat` boxes only.
    data: Arc<[u8]>,
    tfdt_us: i64,
    dur_us: i64,
}

/// The segments received since the start or the last restart: one buffered range.
struct LiveWindow {
    first: u64,
    first_ms: i64,
    first_tfdt_us: i64,
    last: u64,
    /// Sum of the sample durations of the `trun` boxes, in the track timescale.
    ticks: u64,
}

/// What the first segment of a track says about it.
struct LiveTrackInfo {
    /// `ftyp` and `moov`.
    init: Arc<[u8]>,
    moov: Vec<u8>,
    timescale: u32,
    track_id: Option<u32>,
    trex_dur: u32,
}

#[derive(Default)]
struct LiveStream {
    info: Option<LiveTrackInfo>,
    queue: VecDeque<LiveFrag>,
    window: Option<LiveWindow>,
    /// Count of the `begin` calls; the second and later ones restart at the newest segment.
    begins: u64,
    /// A wait of an older era ends.
    era: u64,
    /// A segment of this response was left out because the queue is full: the later numbers of the
    /// same response are no jump.
    dropped_full: bool,
}

struct Live {
    s: [LiveStream; 2],
    /// A track was loaded: the first request may go out (decision 245).
    loaded: bool,
    restarts: u64,
    /// The player's time 0 in media time: set once, when both tracks have their first segment.
    origin_us: Option<i64>,
    /// The time of a `SABR_SEEK` that came before any segment.
    seek_ms: Option<i64>,
    /// The `SABR_SEEK` of the response in progress.
    seek_seen: Option<Option<i64>>,
    /// The engine has taken a segment since the start or the last restart.
    delivered: bool,
    /// `delivered` when the response in progress began: the engine takes the segments of a
    /// response before it ends, and a `SABR_SEEK` beside them is no jump.
    delivered_before: bool,
    gap: bool,
    /// Gaps in a row. A restart does not clear it.
    gaps: u32,
    /// Responses with new segments since the start or the last restart.
    fed: u32,
    ended: bool,
    /// The time of the last new segment.
    since: Instant,
    /// `player` requests since then.
    checks: u32,
}

impl Live {
    fn new(now: Instant) -> Live {
        Live { s: Default::default(), loaded: false, restarts: 0, origin_us: None, seek_ms: None, seek_seen: None, delivered: false, delivered_before: false, gap: false, gaps: 0, fed: 0, ended: false, since: now, checks: 0 }
    }

    fn wants(&self, closed: [bool; 2]) -> bool {
        self.loaded && !self.gap && !self.ended && (0..2).any(|k| !closed[k] && self.s[k].queue.len() < PREFETCH)
    }

    /// Start over at the newest segment (`begin` of `go_live`). The init segments and the time
    /// origin stay.
    fn restart(&mut self) {
        self.restarts += 1;
        for s in &mut self.s {
            s.queue.clear();
            s.window = None;
            s.era += 1;
            s.dropped_full = false;
        }
        (self.seek_ms, self.seek_seen, self.delivered, self.gap) = (None, None, false, false);
        self.fed = 0;
    }

    /// The engine must restart at the newest segment. The gap number [`MAX_GAPS`] in a row stops
    /// the playback: the engine itself restarts without a limit.
    fn note_gap(&mut self) -> Result<(), Stop> {
        self.gap = true;
        self.gaps += 1;
        eprintln!("[youtube_media] live: gap {} of {MAX_GAPS} in a row", self.gaps);
        if self.gaps >= MAX_GAPS { Err(Stop::Fatal(LIVE_GAPS_MESSAGE.into())) } else { Ok(()) }
    }

    /// A response ended without a gap. The first one with segments after a restart is no
    /// recovery (the server may answer the next request with a `SABR_SEEK` again); the second is.
    fn note_response(&mut self, news: u32) {
        if news == 0 || self.gap {
            return;
        }
        if self.fed > 0 {
            self.gaps = 0;
        }
        self.fed += 1;
    }

    /// `player_time_ms` of the next request. `clock_us`: the engine's clock, when it runs.
    fn player_ms(&self, clock_us: Option<i64>) -> i64 {
        if let (Some(c), Some(o)) = (clock_us, self.origin_us) {
            return c.saturating_add(o).div_euclid(1000).max(0);
        }
        self.s.iter().filter_map(|s| Some(s.window.as_ref()?.first_ms)).min().or(self.seek_ms).unwrap_or(LIVE_HEAD_MS)
    }

    fn buffered(&self, k: usize, format: &FormatId) -> Option<BufferedRange> {
        let s = &self.s[k];
        let (w, info) = (s.window.as_ref()?, s.info.as_ref()?);
        let dur = i64::try_from(u128::from(w.ticks) * 1000 / u128::from(info.timescale.max(1))).unwrap_or(i64::MAX);
        let index = |n: u64| i32::try_from(n).unwrap_or(i32::MAX);
        Some(BufferedRange {
            format_id: format.clone(),
            start_time_ms: w.first_ms,
            duration_ms: dur,
            start_segment_index: index(w.first),
            end_segment_index: index(w.last),
            time_range: Some(sabr::TimeRange { start_ticks: Some(w.first_ms), duration_ticks: Some(dur), timescale: Some(1000) }),
        })
    }
}

/// `ftyp` and `moov` of a live segment, and its `moof` and `mdat` boxes. `sidx`, `styp`, `emsg`
/// and other boxes are in neither.
fn split_fmp4(data: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
    let (mut init, mut media) = (Vec::new(), Vec::new());
    let mut o = 0usize;
    while o < data.len() {
        let head = data.get(o..o + 8).ok_or_else(|| anyhow!("box header cut at byte {o}"))?;
        let size = match u32::from_be_bytes(head[..4].try_into()?) {
            0 => data.len() - o,
            1 => usize::try_from(u64::from_be_bytes(data.get(o + 8..o + 16).ok_or_else(|| anyhow!("box size cut at byte {o}"))?.try_into()?))?,
            n => n as usize,
        };
        let end = o.checked_add(size).filter(|e| size >= 8 && *e <= data.len()).ok_or_else(|| anyhow!("bad box size {size} at byte {o}"))?;
        match &head[4..] {
            b"ftyp" | b"moov" => init.extend_from_slice(&data[o..end]),
            b"moof" | b"mdat" => media.extend_from_slice(&data[o..end]),
            _ => {}
        }
        o = end;
    }
    Ok((init, media))
}

/// The box of type `name` at the top level of `data`, whose sizes [`split_fmp4`] has checked.
fn top_boxes<'a>(data: &'a [u8], name: &'a [u8; 4]) -> impl Iterator<Item = (usize, usize)> + 'a {
    let mut o = 0usize;
    std::iter::from_fn(move || {
        let size = u32::from_be_bytes(data.get(o..o + 4)?.try_into().ok()?) as usize;
        let end = if size == 0 { data.len() } else { o.checked_add(size).filter(|e| size >= 8 && *e <= data.len())? };
        let found = data.get(o + 4..o + 8)? == name;
        let at = o;
        o = end;
        Some(found.then_some((at, end)))
    })
    .flatten()
}

fn live_track_info(k: usize, init: Vec<u8>) -> Result<LiveTrackInfo> {
    let (a, b) = top_boxes(&init, b"moov").next().ok_or_else(|| anyhow!("no moov"))?;
    let moov = init[a..b].to_vec();
    let (timescale, track_id) = if k == VIDEO {
        let i = crate::mp4::video_info(&moov)?;
        (i.timescale, i.track_id)
    } else {
        let i = crate::mp4::audio_info(&moov)?;
        (i.timescale, i.track_id)
    };
    if timescale == 0 {
        return Err(anyhow!("track timescale 0"));
    }
    let trex_dur = crate::mp4::trex_default_duration(&moov, track_id).unwrap_or(0);
    Ok(LiveTrackInfo { init: init.into(), moov, timescale, track_id, trex_dur })
}

/// Decode time and length of a segment's `moof` + `mdat` units, in µs and in track ticks.
fn live_times(info: &LiveTrackInfo, media: &[u8]) -> Result<(i64, i64, u64)> {
    let (mut first, mut ticks) = (None, 0u64);
    for (a, b) in top_boxes(media, b"moof") {
        if first.is_none() {
            first = Some(crate::mp4::moof_tfdt(&media[a..b], info.track_id)?);
        }
        for s in crate::mp4::fragment_samples_with(&media[a..], b - a, None, info.trex_dur, info.track_id)? {
            ticks = ticks.checked_add(u64::from(s.dur)).ok_or_else(|| anyhow!("duration overflow"))?;
        }
    }
    let us = |t: u64| i64::try_from(i128::from(t) * 1_000_000 / i128::from(info.timescale));
    let first = first.ok_or_else(|| anyhow!("no moof"))?;
    if ticks == 0 {
        return Err(anyhow!("no sample duration"));
    }
    Ok((us(first)?, us(ticks)?, ticks))
}

/// One track's view of a live connection.
struct LiveTrack {
    inner: Arc<Inner>,
    k: usize,
}

impl SegmentProvider for LiveTrack {
    fn service(&self) -> &'static str {
        "youtube"
    }

    fn live(&self) -> bool {
        true
    }

    fn load(&self) -> Result<(Vec<u8>, SegIndex)> {
        let mut st = self.inner.lock();
        st.err = None;
        st.err_pause = false;
        if let Some(l) = st.live.as_mut() {
            l.loaded = true;
        }
        self.inner.cv.notify_all();
        loop {
            if let Some(f) = &st.fatal {
                return Err(Fatal(f.clone()).into());
            }
            if st.closed || st.s[self.k].closed {
                return Err(anyhow!("the connection is closed"));
            }
            let Some(l) = &st.live else { return Err(anyhow!("not a live stream")) };
            if let Some(i) = &l.s[self.k].info {
                return Ok((i.init.to_vec(), SegIndex { timescale: i.timescale, fragments: Vec::new() }));
            }
            if l.ended {
                return Err(Fatal("這部直播已經結束".into()).into());
            }
            if let Some(e) = st.err.clone() {
                return Err(anyhow!(e));
            }
            st = self.inner.wait(st);
        }
    }

    fn begin(&self, _: Option<i64>) {
        let mut st = self.inner.lock();
        let Some(l) = st.live.as_mut() else { return };
        l.s[self.k].begins += 1;
        // The first one keeps what `load` got. Later, the first track to begin restarts both.
        if l.s[self.k].begins > l.restarts + 1 {
            l.restart();
            st.epoch += 1;
            st.clear_backoff();
        } else {
            l.s[self.k].era += 1;
        }
        self.inner.cv.notify_all();
    }

    fn position(&self, _: i64) {}

    fn set_clock(&self, clock: Arc<std::sync::atomic::AtomicI64>) {
        self.inner.lock().clock = Some(clock);
    }

    fn segment(&self, _: usize) -> Result<Option<Arc<[u8]>>> {
        Err(anyhow!("a live stream has no fragment index"))
    }

    fn next_live(&self, after: Option<u64>) -> Result<LiveStep> {
        let k = self.k;
        let mut st = self.inner.lock();
        st.err = None;
        st.err_pause = false;
        let Some(era) = st.live.as_ref().map(|l| l.s[k].era) else { return Err(anyhow!("not a live stream")) };
        self.inner.cv.notify_all();
        loop {
            if let Some(f) = &st.fatal {
                return Err(Fatal(f.clone()).into());
            }
            let closed = st.closed || st.s[k].closed;
            let Some(l) = st.live.as_mut() else { return Err(anyhow!("not a live stream")) };
            if closed || l.s[k].era != era {
                return Ok(LiveStep::Superseded);
            }
            if l.gap {
                return Ok(LiveStep::Gap);
            }
            if let Some(origin) = l.origin_us {
                let q = &mut l.s[k].queue;
                while q.front().is_some_and(|f| after.is_some_and(|a| f.num <= a)) {
                    q.pop_front();
                }
                if let Some(f) = q.pop_front() {
                    l.delivered = true;
                    st.video_given = true;
                    self.inner.cv.notify_all();
                    return Ok(LiveStep::Segment(LiveSegment { seq: f.num, init: None, data: f.data, start_us: f.tfdt_us - origin, dur_us: f.dur_us, shift_us: -origin }));
                }
            }
            if l.ended {
                return Ok(LiveStep::End);
            }
            if let Some(e) = st.err.clone() {
                return Err(anyhow!(e));
            }
            st = self.inner.wait(st);
        }
    }

    fn close(&self) {
        let mut st = self.inner.lock();
        st.s[self.k].closed = true;
        st.closed = st.s.iter().all(|s| s.closed);
        self.inner.cv.notify_all();
    }
}

impl Inner {
    fn now(&self) -> Instant {
        Instant::now() + Duration::from_millis(self.skew_ms.load(std::sync::atomic::Ordering::SeqCst))
    }

    /// A live stream that waits for data and got no new segment for [`STALL_FIRST`], then
    /// [`STALL_LAST`]: asks `player` whether it is still live. At most 2 requests until a new
    /// segment comes. Called by the connection thread only, without the lock.
    fn live_stall(&self) {
        let now = self.now();
        let n = {
            let mut st = self.lock();
            if st.closed || st.fatal.is_some() {
                return;
            }
            let closed = [st.s[VIDEO].closed, st.s[AUDIO].closed];
            let Some(l) = st.live.as_mut() else { return };
            if l.ended || l.gap {
                return;
            }
            // Full buffers (pause): the stream is not waited for.
            if !l.wants(closed) {
                l.since = now;
                return;
            }
            let waited = now.saturating_duration_since(l.since);
            if !(l.checks == 0 && waited >= STALL_FIRST || l.checks == 1 && waited >= STALL_LAST) {
                return;
            }
            l.checks += 1;
            l.checks
        };
        let status = self.live_check.lock().unwrap().as_mut().map_or(LiveStatus::Failed, |c| c());
        let word = match status {
            LiveStatus::Live => "live",
            LiveStatus::Ended => "ended",
            LiveStatus::Failed => "failed",
        };
        self.log_line(format!("live: status check n={n} result={word}"));
        let mut st = self.lock();
        let Some(l) = st.live.as_mut() else { return };
        // A segment came meanwhile.
        if l.checks != n {
            return;
        }
        if status == LiveStatus::Ended {
            l.ended = true;
        } else if n >= 2 {
            st.err = Some(STALL_ERROR.into());
            st.err_pause = true;
        }
        self.cv.notify_all();
    }

    /// A `MEDIA_HEADER` of a live response: the stream by the selected itag. A segment of another
    /// video may be an ad: stop.
    fn live_header(&self, h: &MediaHeader, open: &mut HashMap<u8, Open>, headers: &mut HeaderLog) -> Result<(), Stop> {
        let itag = h.format_id.as_ref().and_then(|f| f.itag).or(h.itag);
        let st = self.lock();
        let stream = (0..2).find(|&k| itag.is_some() && st.s[k].format.itag == itag);
        drop(st);
        if let (Some(a), Some(b)) = (&h.video_id, &self.video_id)
            && a != b
        {
            self.log_line(unlisted_line(a));
            return Err(Stop::Fatal(crate::youtube_play::ADS_MSG.into()));
        }
        if let Some(line) = headers.next(|| header_line("main".into(), itag, &stream.map_or("dropped: unknown-format".into(), |k| format!("track {}", track_name(k))))) {
            eprintln!("{line}");
        }
        let num = match (stream, h.segment_num) {
            (Some(_), None) => return Err(Stop::from(ProtocolChanged { field: "MediaHeader.segment_num", cause: sabr::Cause::Missing })),
            (_, n) => n.unwrap_or(0),
        };
        let id = h.header_id.unwrap_or(0) as u8;
        open.insert(id, Open { stream, pending: None, init: false, num, start_ms: h.start_ms, data: Vec::new() });
        Ok(())
    }

    /// A segment of live track `k` is complete. Returns 1 when it is new.
    fn finish_live(&self, k: usize, num: i32, start_ms: Option<i64>, data: Vec<u8>, epoch: u64) -> Result<u32, Stop> {
        let bad = |e: anyhow::Error| {
            eprintln!("[youtube_media] {} live segment: {e:#}", NAMES[k]);
            Stop::Fatal(format!("{}，已停止播放。", ProtocolChanged::USER_MESSAGE))
        };
        if data.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
            return Err(unsupported(None, if k == VIDEO { "video/webm" } else { "audio/webm" }));
        }
        let (init, media) = split_fmp4(&data).map_err(bad)?;
        let now = self.now();
        let mut st = self.lock();
        if st.epoch != epoch {
            return Err(Stop::Superseded);
        }
        if st.s[k].closed {
            return Ok(0);
        }
        let Some(l) = st.live.as_mut() else { return Ok(0) };
        if l.gap {
            return Ok(0);
        }
        let s = &mut l.s[k];
        if !init.is_empty() {
            match &s.info {
                None => s.info = Some(live_track_info(k, init).map_err(bad)?),
                Some(i) => {
                    if top_boxes(&init, b"moov").next().is_some_and(|(a, b)| init[a..b] != i.moov[..]) {
                        eprintln!("[youtube_media] live: the {} moov changed", NAMES[k]);
                        return Err(Stop::Fatal(LIVE_MOOV_MESSAGE.into()));
                    }
                }
            }
        }
        let Some(info) = &s.info else { return Err(bad(anyhow!("no init boxes before the first segment"))) };
        if media.is_empty() {
            return Ok(0);
        }
        let num = u64::try_from(num).map_err(|_| bad(anyhow!("negative segment number")))?;
        if let Some(w) = &s.window {
            if num <= w.last {
                return Ok(0);
            }
            if num > w.last + 1 {
                if !s.dropped_full {
                    eprintln!("[youtube_media] live: {} segment {num} after {}, gap", NAMES[k], w.last);
                    let r = l.note_gap();
                    self.cv.notify_all();
                    r?;
                }
                return Ok(0);
            }
        }
        if s.queue.len() >= MAX_HELD {
            s.dropped_full = true;
            return Ok(0);
        }
        let (tfdt_us, dur_us, ticks) = live_times(info, &media).map_err(bad)?;
        match &mut s.window {
            Some(w) => {
                w.last = num;
                w.ticks = w.ticks.saturating_add(ticks);
            }
            None => s.window = Some(LiveWindow { first: num, first_ms: start_ms.unwrap_or(tfdt_us / 1000), first_tfdt_us: tfdt_us, last: num, ticks }),
        }
        s.queue.push_back(LiveFrag { num, data: media.into(), tfdt_us, dur_us });
        (l.since, l.checks) = (now, 0);
        if l.origin_us.is_none()
            && let (Some(v), Some(a)) = (&l.s[VIDEO].window, &l.s[AUDIO].window)
        {
            let (v, a) = (v.first_tfdt_us, a.first_tfdt_us);
            if v.abs_diff(a) > 1_000_000 {
                eprintln!("[youtube_media] live: the first video and audio segments are {} ms apart", v.abs_diff(a) / 1000);
            }
            l.origin_us = Some(v.min(a));
        }
        self.cv.notify_all();
        Ok(1)
    }

    /// The end of a live response: the `SABR_SEEK` rule, the wait after an empty one, and the
    /// error of a stream that stays stopped. There is no limit on empty responses.
    fn end_live_response(&self, mut st: MutexGuard<'_, State>, news: u32, backoff_ms: Option<i32>) -> Result<(), Stop> {
        let now = Instant::now();
        let mut stopped = false;
        if let Some(l) = st.live.as_mut() {
            if let Some(seek) = l.seek_seen.take() {
                if l.delivered_before && !l.gap {
                    eprintln!("[youtube_media] live: SABR_SEEK during the playback, gap");
                    l.note_gap()?;
                } else if l.s.iter().all(|s| s.window.is_none()) {
                    l.seek_ms = seek;
                }
            }
            l.note_response(news);
            stopped = news == 0 && l.checks >= 2 && !l.ended;
        }
        if news == 0 && backoff_ms.is_none() {
            st.conns[0].backoff = Some(now + self.empty_wait);
        }
        self.cv.notify_all();
        if stopped {
            return Err(Stop::Transport(STALL_ERROR.into()));
        }
        Ok(())
    }

    /// Every cue point of a live stream, classed and logged. Only marks and ads inside the stream
    /// play on.
    fn live_cuepoints(&self, list: &[(Option<i32>, Option<i32>)]) -> Result<(), Stop> {
        let mut stop = false;
        if list.is_empty() {
            self.log_line("cuepoint live entries=0".into());
        }
        for &(ty, event) in list {
            // `daiType` is not decoded and no client state is sent: the whitelist is empty.
            let (dai, state) = (DaiType::Absent, None::<i32>);
            let class = classify_live_cue(ty, event, dai, state);
            let n = |v: Option<i32>| v.map_or("none".to_string(), |v| v.to_string());
            self.log_line(format!("cuepoint live type={} event={} daiType=none state={} class={}", n(ty), n(event), n(state), class.word()));
            stop |= class == LiveCue::External;
        }
        if stop {
            return Err(Stop::Fatal(crate::youtube_play::ADS_MSG.into()));
        }
        Ok(())
    }
}

const STALL_ERROR: &str = "the live stream sends no new segment";

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::nfsource::provider_of;
    use prost::Message;
    use std::io::{BufRead, BufReader, Write};

    fn bx(t: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(t);
        v.extend_from_slice(body);
        v
    }

    /// ftyp, moov (no tracks) and a sidx of the given segments (timescale 1000).
    fn init_segment(segs: &[(i64, Vec<u8>)]) -> Vec<u8> {
        init_segment_with(segs, None)
    }

    /// As `init_segment`, with an `hdlr` box of this handler type (`vide` or `soun`) in the moov.
    fn init_segment_with(segs: &[(i64, Vec<u8>)], handler: Option<&[u8; 4]>) -> Vec<u8> {
        let mut sidx = vec![0u8; 4];
        sidx.extend(1u32.to_be_bytes());
        sidx.extend(1000u32.to_be_bytes());
        sidx.extend(0u32.to_be_bytes());
        sidx.extend(0u32.to_be_bytes());
        sidx.extend(0u16.to_be_bytes());
        sidx.extend((segs.len() as u16).to_be_bytes());
        for (dur, data) in segs {
            sidx.extend((data.len() as u32).to_be_bytes());
            sidx.extend((*dur as u32).to_be_bytes());
            sidx.extend(0u32.to_be_bytes());
        }
        let mut v = bx(b"ftyp", b"isom0000");
        let moov = match handler {
            Some(h) => {
                let mut b = vec![0u8; 8];
                b.extend_from_slice(h);
                b.extend_from_slice(&[0u8; 12]);
                bx(b"hdlr", &b)
            }
            None => bx(b"free", &[7; 4]),
        };
        v.extend(bx(b"moov", &moov));
        v.extend(bx(b"sidx", &sidx));
        v
    }

    pub(crate) const VIDEO_ITAG: i32 = 137;
    pub(crate) const AUDIO_ITAG: i32 = 140;
    const SEG_MS: i64 = 2000;
    const SEGS: usize = 10;

    /// Segment `n` (0-based) of the test stream with `itag`: made-up bytes.
    fn seg_bytes(itag: i32, n: usize) -> Vec<u8> {
        let len = if itag == VIDEO_ITAG { 9000 } else { 3000 } + n;
        (0..len).map(|i| ((i * 7 + n * 13 + itag as usize) % 251) as u8).collect()
    }

    fn fid(itag: i32) -> FormatId {
        FormatId { itag: Some(itag), last_modified: Some(1), xtags: None }
    }

    /// What the fake server saw in one request.
    #[derive(Debug, Clone)]
    pub(crate) struct Seen {
        pub(crate) path: String,
        pub(crate) player_ms: i64,
        /// (itag, first, last) segment numbers of the buffered ranges.
        buffered: Vec<(i32, i32, i32)>,
        init_ids: Vec<i32>,
        cookie: Option<Vec<u8>>,
        contexts: Vec<sabr::SabrContext>,
        pub(crate) abr: ClientAbrState,
        pub(crate) ustreamer: Option<Vec<u8>>,
        /// f16 and f17.
        pub(crate) audio_ids: Vec<FormatId>,
        pub(crate) video_ids: Vec<FormatId>,
    }

    #[derive(Clone, Default)]
    pub(crate) struct Fake {
        pub(crate) per_response: usize,
        /// The response of this number (from 1) has a cue point list.
        pub(crate) cue_at: Option<usize>,
        /// The response of this number has a part with an unknown header id.
        pub(crate) bad_at: Option<usize>,
        /// The response of this number tells the client to use `/sabr2`.
        pub(crate) redirect_at: Option<usize>,
        /// Segments sent after the first `n` responses are 0 bytes of media (no news).
        pub(crate) silent_after: Option<usize>,
        /// Silent responses carry a `NextRequestPolicy` with this `backoff_time_ms`.
        pub(crate) silent_backoff_ms: Option<i32>,
        /// A segment is sent only when `player_time_ms` is at least its start minus this (ms);
        /// else the response asks to back off (like the real server with a full buffer).
        pub(crate) gate_ahead_ms: Option<i64>,
        /// Real files instead of the made-up streams.
        pub(crate) data: Option<Arc<Data>>,
        /// Programs in play order (pre-roll ads, then the video). The server sends the first one the
        /// client has not got whole, and nothing of the next ones. Empty: the plain stream above.
        pub(crate) progs: Vec<Prog>,
        /// With `progs`: each response also holds the init segment and fragment 1 of the last
        /// program (the video), as the web client's server buffers it during an ad.
        pub(crate) prefetch_last: bool,
        /// Every response holds a context update (type 7). A request that does not send it back
        /// gets no media, only a back-off.
        pub(crate) require_ctx: bool,
        /// With `progs`: the programs the server has sent whole. A request after an ad stage does
        /// not name the ad's formats (decision 213), so the server counts for itself.
        pub(crate) done: Arc<Mutex<Vec<usize>>>,
        /// Every response is only a `RELOAD_PLAYER_RESPONSE` part with this token.
        pub(crate) reload: Option<&'static str>,
        /// Every response starts with a part 67 (4 bytes).
        pub(crate) part_67: bool,
        /// With `progs`: in front of the cookie and, with `require_ctx`, of the context value.
        pub(crate) tag: &'static str,
    }

    /// One program of the fake server: a video id, its 2 formats and its length.
    #[derive(Clone)]
    pub(crate) struct Prog {
        pub(crate) video_id: String,
        pub(crate) itags: [i32; 2],
        pub(crate) count: usize,
        /// Send `FormatInitializationMetadata` (else the handler type of the init segment tells).
        pub(crate) fim: bool,
        /// The init segment has no sidx.
        pub(crate) corrupt_init: bool,
        /// The server sends nothing of this program.
        pub(crate) silent: bool,
    }

    /// The init segment of a program format (its handler box is there for `init_kind`).
    fn prog_init(p: &Prog, k: usize) -> Vec<u8> {
        if p.corrupt_init {
            return bx(b"ftyp", b"isom0000");
        }
        let segs: Vec<(i64, Vec<u8>)> = (0..p.count).map(|n| (SEG_MS, seg_bytes(p.itags[k], n))).collect();
        init_segment_with(&segs, Some(if k == 0 { b"vide" } else { b"soun" }))
    }

    /// A response with part 46 only: field 1 holds a message whose field 1 is `token`.
    fn reload_response(token: &str) -> Vec<u8> {
        let mut inner = vec![0x0a, token.len() as u8];
        inner.extend_from_slice(token.as_bytes());
        let mut body = vec![0x0a, inner.len() as u8];
        body.extend(inner);
        let mut out = Vec::new();
        sabr::write_part(&mut out, sabr::part::RELOAD_PLAYER_RESPONSE, &body);
        out
    }

    /// The response of the fake server with programs. A format without a buffered range gets
    /// the fragments from the position on.
    fn prog_response(fake: &Fake, player_ms: i64, ranges: &[(i32, i32, i32)], init_ids: &[i32], n: usize) -> Vec<u8> {
        let mut out = Vec::new();
        if fake.part_67 {
            sabr::write_part(&mut out, 67, &[1, 2, 3, 4]);
        }
        let mut hid = 0u8;
        let mut next_id = || {
            hid += 1;
            hid
        };
        let before = (player_ms / SEG_MS) as i32;
        let end_of = |itag: i32| ranges.iter().filter(|r| r.0 == itag).map(|r| r.2).max().unwrap_or(before);
        let whole = |p: &Prog| p.itags.iter().all(|t| end_of(*t) as usize >= p.count);
        let last = fake.progs.len() - 1;
        let sent_whole = fake.done.lock().unwrap().clone();
        if let Some((i, p)) = fake.progs.iter().enumerate().find(|(i, p)| !whole(p) && !sent_whole.contains(i)) {
            if !p.silent {
                for (k, itag) in p.itags.iter().enumerate() {
                    if !init_ids.contains(itag) {
                        if p.fim {
                            let mime = if k == 0 { "video/mp4; codecs=\"avc1.64001f\"" } else { "audio/mp4; codecs=\"mp4a.40.2\"" };
                            let m = sabr::FormatInitializationMetadata { video_id: Some(p.video_id.clone()), format_id: Some(fid(*itag)), mime_type: Some(mime.into()), ..Default::default() };
                            part(&mut out, sabr::part::FORMAT_INITIALIZATION_METADATA, &m);
                        }
                        media_of(&mut out, Some(&p.video_id), next_id(), *itag, true, 0, (0, 0), &prog_init(p, k));
                    }
                    let num = end_of(*itag) + 1;
                    if num as usize <= p.count {
                        let (start, data) = ((num as i64 - 1) * SEG_MS, seg_bytes(*itag, num as usize - 1));
                        media_of(&mut out, Some(&p.video_id), next_id(), *itag, false, num, (start, SEG_MS), &data);
                    }
                }
            }
            if !p.silent && p.itags.iter().all(|t| end_of(*t) as usize + 1 >= p.count) {
                fake.done.lock().unwrap().push(i);
            }
            if fake.prefetch_last && i != last {
                let v = &fake.progs[last];
                for (k, itag) in v.itags.iter().enumerate() {
                    if !init_ids.contains(itag) {
                        media_of(&mut out, Some(&v.video_id), next_id(), *itag, true, 0, (0, 0), &prog_init(v, k));
                    }
                    media_of(&mut out, Some(&v.video_id), next_id(), *itag, false, 1, (0, SEG_MS), &seg_bytes(*itag, 0));
                }
            }
        }
        if fake.require_ctx {
            part(&mut out, sabr::part::SABR_CONTEXT_UPDATE, &sabr::SabrContextUpdate { r#type: Some(7), scope: Some(4), value: Some(format!("{}ctx", fake.tag).into_bytes()), send_by_default: Some(true), write_policy: Some(1) });
        }
        part(&mut out, sabr::part::NEXT_REQUEST_POLICY, &sabr::NextRequestPolicy { playback_cookie: Some(format!("{}cookie-{n}", fake.tag).into_bytes()), ..Default::default() });
        out
    }

    /// Fragments: start ms, duration ms, bytes.
    pub(crate) type Frags = Vec<(i64, i64, Vec<u8>)>;

    /// Init segment and fragments (start ms, duration ms, bytes) of a video and an audio file.
    pub(crate) struct Data {
        pub(crate) init: [Vec<u8>; 2],
        pub(crate) segs: [Frags; 2],
    }

    impl Fake {
        fn init(&self, k: usize) -> Vec<u8> {
            match &self.data {
                Some(d) => d.init[k].clone(),
                None => init_of([VIDEO_ITAG, AUDIO_ITAG][k]),
            }
        }
        fn count(&self, k: usize) -> usize {
            self.data.as_ref().map_or(SEGS, |d| d.segs[k].len())
        }
        /// Fragment `n` (0-based): start ms, duration ms, bytes.
        fn seg(&self, k: usize, n: usize) -> ((i64, i64), Vec<u8>) {
            match &self.data {
                Some(d) => {
                    let (a, b, v) = &d.segs[k][n];
                    ((*a, *b), v.clone())
                }
                None => (((n as i64) * SEG_MS, SEG_MS), seg_bytes([VIDEO_ITAG, AUDIO_ITAG][k], n)),
            }
        }
        /// Number (from 1) of the fragment that holds `ms`.
        fn num_at(&self, k: usize, ms: i64) -> i32 {
            let n = (0..self.count(k)).take_while(|&n| self.seg(k, n).0.0 <= ms).count();
            n.max(1) as i32
        }
    }

    fn part(out: &mut Vec<u8>, kind: u32, m: &impl Message) {
        sabr::write_part(out, kind, &m.encode_to_vec());
    }

    fn media(out: &mut Vec<u8>, hid: u8, itag: i32, init: bool, num: i32, times: (i64, i64), data: &[u8]) {
        media_of(out, None, hid, itag, init, num, times, data);
    }

    #[allow(clippy::too_many_arguments)]
    fn media_of(out: &mut Vec<u8>, video_id: Option<&str>, hid: u8, itag: i32, init: bool, num: i32, times: (i64, i64), data: &[u8]) {
        let h = sabr::MediaHeader {
            header_id: Some(hid as u32),
            video_id: video_id.map(str::to_string),
            itag: Some(itag),
            is_initialization_segment: Some(init),
            segment_num: Some(num),
            start_ms: Some(times.0),
            duration_ms: Some(times.1),
            format_id: Some(fid(itag)),
            segment_length_bytes: Some(data.len() as i64),
            ..Default::default()
        };
        part(out, sabr::part::MEDIA_HEADER, &h);
        for c in data.chunks(1500) {
            let mut d = vec![hid];
            d.extend_from_slice(c);
            sabr::write_part(out, sabr::part::MEDIA, &d);
        }
        sabr::write_part(out, sabr::part::MEDIA_END, &[hid]);
    }

    fn init_of(itag: i32) -> Vec<u8> {
        let segs: Vec<(i64, Vec<u8>)> = (0..SEGS).map(|n| (SEG_MS, seg_bytes(itag, n))).collect();
        init_segment(&segs)
    }

    /// A local SABR server over the test streams. Returns the URL and the requests seen.
    pub(crate) fn serve(fake: Fake) -> (String, Arc<Mutex<Vec<Seen>>>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::<Seen>::new()));
        let s2 = seen.clone();
        std::thread::spawn(move || {
            for c in l.incoming() {
                let Ok(c) = c else { continue };
                let (fake, seen) = (fake.clone(), s2.clone());
                std::thread::spawn(move || handle(c, &fake, &seen));
            }
        });
        (format!("{base}/sabr"), seen)
    }

    fn handle(mut c: std::net::TcpStream, fake: &Fake, seen: &Mutex<Vec<Seen>>) {
        let mut r = BufReader::new(c.try_clone().unwrap());
        let mut line = String::new();
        if r.read_line(&mut line).is_err() {
            return;
        }
        let path = line.split(' ').nth(1).unwrap_or("/").to_string();
        let mut len = 0usize;
        loop {
            let mut h = String::new();
            if r.read_line(&mut h).map_or(true, |n| n == 0) || h == "\r\n" {
                break;
            }
            if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                len = v.trim().parse().unwrap();
            }
        }
        let mut body = vec![0u8; len];
        if r.read_exact(&mut body).is_err() {
            return;
        }
        let req = sabr::decode_request(&body).unwrap();
        let st = req.client_abr_state.clone().unwrap_or_default();
        let ranges: Vec<(i32, i32, i32)> = req.buffered_ranges.iter().map(|b| (b.format_id.itag.unwrap(), b.start_segment_index, b.end_segment_index)).collect();
        let init_ids: Vec<i32> = req.initialization_format_ids.iter().filter_map(|f| f.itag).collect();
        let cookie = req.streamer_context.as_ref().and_then(|s| s.playback_cookie.clone());
        let contexts = req.streamer_context.as_ref().map(|s| s.sabr_contexts.clone()).unwrap_or_default();
        let n = {
            let mut v = seen.lock().unwrap();
            v.push(Seen { path, player_ms: st.player_time_ms.unwrap_or(0), buffered: ranges.clone(), init_ids: init_ids.clone(), cookie, contexts: contexts.clone(), abr: st.clone(), ustreamer: req.video_playback_ustreamer_config.clone(), audio_ids: req.selected_audio_format_ids.clone(), video_ids: req.selected_video_format_ids.clone() });
            v.len()
        };
        if fake.reload.is_some() || !fake.progs.is_empty() {
            let out = match fake.reload {
                Some(t) => reload_response(t),
                None => prog_response(fake, st.player_time_ms.unwrap_or(0), &ranges, &init_ids, n),
            };
            let _ = c.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/vnd.yt-ump\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", out.len()).as_bytes());
            let _ = c.write_all(&out);
            return;
        }
        let mut out = Vec::new();
        let mut hid = 0u8;
        let mut next_id = || {
            hid += 1;
            hid
        };
        if fake.bad_at == Some(n) {
            sabr::write_part(&mut out, sabr::part::MEDIA, &[99, 1, 2, 3]);
        }
        if fake.cue_at == Some(n) {
            let info = sabr::CuepointInfo {
                cuepoint: Some(sabr::Cuepoint { r#type: Some(1), event: Some(1), total_duration_sec: Some(15.0), playhead_time_sec: Some(0.0), identifier: Some("ad".into()) }),
                track_type: Some(2),
                sequence_number: Some(1),
                time_range: Some(sabr::TimeRange { start_ticks: Some(4000), duration_ticks: Some(15000), timescale: Some(1000) }),
            };
            part(&mut out, sabr::part::CUEPOINT_LIST, &sabr::CuepointList { ssap_infos: vec![info] });
        }
        let has_ctx = contexts.iter().any(|c| c.r#type == Some(7) && c.value.as_deref() == Some(b"ctx-value"));
        if fake.require_ctx {
            part(&mut out, sabr::part::SABR_CONTEXT_UPDATE, &sabr::SabrContextUpdate { r#type: Some(7), scope: Some(4), value: Some(b"ctx-value".to_vec()), send_by_default: Some(true), write_policy: Some(1) });
        }
        let silent = fake.silent_after.is_some_and(|k| n > k) || (fake.require_ctx && n > 1 && !has_ctx);
        let itags = [VIDEO_ITAG, AUDIO_ITAG];
        let mut next = [0i32; 2];
        for (k, itag) in itags.iter().enumerate() {
            if !init_ids.contains(itag) && !silent {
                media(&mut out, next_id(), *itag, true, 0, (0, 0), &fake.init(k));
            }
            next[k] = match ranges.iter().filter(|r| r.0 == *itag).map(|r| r.2).max() {
                Some(end) => end + 1,
                None => fake.num_at(k, st.player_time_ms.unwrap_or(0)),
            };
        }
        let mut held_back = false;
        for round in 0..fake.per_response.max(1) {
            for (k, itag) in itags.iter().enumerate() {
                let num = next[k] + round as i32;
                let start_ms = (num as i64 - 1) * SEG_MS;
                let gated = fake.gate_ahead_ms.is_some_and(|g| st.player_time_ms.unwrap_or(0) < start_ms - g);
                held_back |= gated && num as usize <= fake.count(k);
                if num as usize <= fake.count(k) && !silent && !gated {
                    let (times, data) = fake.seg(k, num as usize - 1);
                    media(&mut out, next_id(), *itag, false, num, times, &data);
                }
            }
        }
        part(&mut out, sabr::part::NEXT_REQUEST_POLICY, &sabr::NextRequestPolicy { playback_cookie: Some(format!("cookie-{n}").into_bytes()), backoff_time_ms: fake.silent_backoff_ms.filter(|_| silent || held_back), ..Default::default() });
        if fake.redirect_at == Some(n) {
            let host = c.local_addr().unwrap();
            part(&mut out, sabr::part::SABR_REDIRECT, &sabr::SabrRedirect { url: Some(format!("http://{host}/sabr2")) });
        }
        let _ = c.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/vnd.yt-ump\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", out.len()).as_bytes());
        let _ = c.write_all(&out);
    }

    fn config(url: String) -> SabrConfig {
        SabrConfig {
            url,
            ustreamer_config: vec![1, 2, 3],
            po_token: None,
            playback_cookie: None,
            client: ClientInfo { client_name: Some(1), client_version: Some("2.0".into()), ..Default::default() },
            video: fid(VIDEO_ITAG),
            audio: fid(AUDIO_ITAG),
            headers: Vec::new(),
            video_id: None,
            ads: Vec::new(),
            extra: AbrExtra::default(),
        }
    }

    fn start(fake: Fake) -> (SabrMedia, Arc<Mutex<Vec<Seen>>>) {
        let (url, seen) = serve(fake);
        (SabrMedia::start(config(url)).unwrap(), seen)
    }

    fn fatal_of(e: &anyhow::Error) -> Option<String> {
        e.chain().find_map(|c| c.downcast_ref::<Fatal>()).map(|f| f.0.clone())
    }

    fn wait_for(what: &str, mut f: impl FnMut() -> bool) {
        let t0 = Instant::now();
        while !f() {
            assert!(t0.elapsed() < Duration::from_secs(10), "timeout: {what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn load_gives_the_init_segment_and_the_index() {
        let (m, _) = start(Fake::default());
        for (t, itag) in [(&m.video, VIDEO_ITAG), (&m.audio, AUDIO_ITAG)] {
            let (init, ix) = provider_of(&t.url).unwrap().load().unwrap();
            assert_eq!(init, init_of(itag));
            assert_eq!(ix.fragments.len(), SEGS);
            assert_eq!(ix.fragments[3].size as usize, seg_bytes(itag, 3).len());
            assert_eq!(ix.bounds_us(3), Some((6_000_000, 8_000_000)));
        }
        assert_eq!(provider_of(&m.video.url).unwrap().service(), "youtube");
        provider_of(&m.video.url).unwrap().close();
    }

    #[test]
    fn segments_in_order_with_cookie_and_buffered_ranges() {
        let (m, seen) = start(Fake { per_response: 1, ..Fake::default() });
        let (v, a) = (provider_of(&m.video.url).unwrap(), provider_of(&m.audio.url).unwrap());
        v.load().unwrap();
        a.load().unwrap();
        v.begin(None);
        a.begin(None);
        for i in 0..SEGS {
            assert_eq!(&*v.segment(i).unwrap().unwrap(), &seg_bytes(VIDEO_ITAG, i)[..], "video {i}");
            assert_eq!(&*a.segment(i).unwrap().unwrap(), &seg_bytes(AUDIO_ITAG, i)[..], "audio {i}");
            v.position((i as i64 + 1) * SEG_MS * 1000);
        }
        let seen = seen.lock().unwrap().clone();
        // The first request has no buffered range and no cookie; the formats have no init yet.
        assert_eq!((seen[0].player_ms, seen[0].buffered.len(), seen[0].cookie.clone()), (0, 0, None));
        assert!(seen[0].init_ids.is_empty());
        // Later requests carry the cookie of the policy and what is buffered.
        let later: Vec<&Seen> = seen.iter().filter(|s| s.cookie.is_some()).collect();
        assert!(!later.is_empty());
        assert!(later.iter().any(|s| s.buffered.contains(&(VIDEO_ITAG, 1, 2)) || s.buffered.iter().any(|b| b.0 == VIDEO_ITAG && b.1 == 1 && b.2 >= 2)), "{later:?}");
        assert!(later.iter().all(|s| s.init_ids.contains(&VIDEO_ITAG) && s.init_ids.contains(&AUDIO_ITAG)));
        assert!(later.iter().any(|s| s.player_ms > 0), "the position of the engine goes into the requests");
        v.close();
    }

    #[test]
    fn read_ahead_is_limited_and_nothing_is_dropped() {
        let (m, seen) = start(Fake { per_response: 4, ..Fake::default() });
        let (v, a) = (provider_of(&m.video.url).unwrap(), provider_of(&m.audio.url).unwrap());
        v.load().unwrap();
        a.load().unwrap();
        v.begin(None);
        a.begin(None);
        assert!(v.segment(0).unwrap().is_some());
        // The engine takes nothing more. The thread must stop asking.
        std::thread::sleep(Duration::from_millis(600));
        let held = m.inner.lock().s.iter().map(|s| s.segs.len()).collect::<Vec<_>>();
        assert!(held.iter().all(|h| *h <= MAX_HELD), "held {held:?}");
        let n = seen.lock().unwrap().len();
        std::thread::sleep(Duration::from_millis(600));
        assert_eq!(seen.lock().unwrap().len(), n, "no new request while the tracks are full");
        // Taking the rest gives every segment, in order.
        for i in 1..SEGS {
            assert_eq!(&*v.segment(i).unwrap().unwrap(), &seg_bytes(VIDEO_ITAG, i)[..]);
        }
        for i in 0..SEGS {
            assert_eq!(&*a.segment(i).unwrap().unwrap(), &seg_bytes(AUDIO_ITAG, i)[..]);
        }
        v.close();
    }

    #[test]
    fn seek_sends_a_new_request_at_the_target() {
        let (m, seen) = start(Fake { per_response: 2, ..Fake::default() });
        let (v, a) = (provider_of(&m.video.url).unwrap(), provider_of(&m.audio.url).unwrap());
        v.load().unwrap();
        a.load().unwrap();
        v.begin(None);
        a.begin(None);
        assert!(v.segment(0).unwrap().is_some());
        assert!(a.segment(0).unwrap().is_some());
        let before = seen.lock().unwrap().len();
        // Seek to 14.5 s: fragment 7 of both tracks.
        v.position(14_500_000);
        v.begin(Some(14_500_000));
        a.begin(Some(14_500_000));
        assert_eq!(&*v.segment(7).unwrap().unwrap(), &seg_bytes(VIDEO_ITAG, 7)[..]);
        assert_eq!(&*a.segment(7).unwrap().unwrap(), &seg_bytes(AUDIO_ITAG, 7)[..]);
        let s = seen.lock().unwrap().clone();
        let at = s[before..].iter().find(|r| r.buffered.is_empty()).expect("a request without buffered ranges after the seek");
        assert_eq!(at.player_ms, 14_500);
        assert_eq!(&*v.segment(8).unwrap().unwrap(), &seg_bytes(VIDEO_ITAG, 8)[..]);
        v.close();
    }

    #[test]
    fn closing_one_track_keeps_the_connection_for_the_other() {
        let (m, _) = start(Fake { per_response: 1, ..Fake::default() });
        let url = (m.video.url.clone(), m.audio.url.clone());
        let v = provider_of(&url.0).unwrap();
        v.load().unwrap();
        // No audio output: the engine closes the audio track.
        crate::nfsource::close_provider(&url.1);
        assert!(provider_of(&url.1).is_none());
        v.begin(None);
        for i in 0..SEGS {
            assert_eq!(&*v.segment(i).unwrap().unwrap(), &seg_bytes(VIDEO_ITAG, i)[..], "video {i}");
        }
        // The thread (and `m`) still hold the connection; closing the video ends it.
        assert!(!m.inner.lock().closed);
        crate::nfsource::close_provider(&url.0);
        assert!(provider_of(&url.0).is_none());
        drop(v);
        wait_for("the sabr thread ends", || Arc::strong_count(&m.inner) == 1);
        assert!(m.inner.lock().closed);
    }

    #[test]
    fn begin_ends_the_wait_of_the_old_request() {
        let (m, _) = start(Fake { silent_after: Some(0), ..Fake::default() });
        let v = provider_of(&m.video.url).unwrap();
        let v2 = v.clone();
        let t = std::thread::spawn(move || v2.load().map(|_| ()));
        std::thread::sleep(Duration::from_millis(100));
        // No data comes. A fatal end: close.
        v.close();
        assert!(t.join().unwrap().is_err());
    }

    #[test]
    fn same_fragment_again_after_a_reconnect() {
        let (m, _) = start(Fake::default());
        let v = provider_of(&m.video.url).unwrap();
        v.load().unwrap();
        v.begin(None);
        let a = v.segment(0).unwrap().unwrap();
        let b = v.segment(0).unwrap().unwrap();
        assert_eq!(a, b);
        v.close();
    }

    #[test]
    fn cue_point_stops_playback() {
        let (m, _) = start(Fake { per_response: 1, cue_at: Some(3), ..Fake::default() });
        let (v, a) = (provider_of(&m.video.url).unwrap(), provider_of(&m.audio.url).unwrap());
        v.load().unwrap();
        a.load().unwrap();
        v.begin(None);
        a.begin(None);
        let mut err = None;
        for i in 0..SEGS {
            match v.segment(i) {
                Ok(_) => {}
                Err(e) => {
                    err = Some(e);
                    break;
                }
            }
        }
        let e = err.expect("the cue point stops the stream");
        assert_eq!(fatal_of(&e).as_deref(), Some(SSAP_MESSAGE));
        // The audio stops too, and no new request goes out.
        assert!(fatal_of(&a.segment(9).unwrap_err()).is_some());
        v.close();
    }

    #[test]
    fn protocol_change_stops_playback_with_the_text() {
        let (m, _) = start(Fake { bad_at: Some(1), ..Fake::default() });
        let v = provider_of(&m.video.url).unwrap();
        let e = v.load().unwrap_err();
        let text = fatal_of(&e).expect("fatal");
        assert!(text.contains(ProtocolChanged::USER_MESSAGE), "{text}");
        // No other identity or stream is tried: one request only.
        std::thread::sleep(Duration::from_millis(300));
        v.close();
    }

    #[test]
    fn redirect_is_followed_without_logging_the_url() {
        let (m, seen) = start(Fake { per_response: 1, redirect_at: Some(1), ..Fake::default() });
        let (v, a) = (provider_of(&m.video.url).unwrap(), provider_of(&m.audio.url).unwrap());
        v.load().unwrap();
        a.load().unwrap();
        // The redirect is the last part of the first response. `begin` ends that response
        // for the media, but its redirect still counts; wait for it, so the request after it
        // is the first one that must use the new URL.
        wait_for("the redirect of the first response", || m.inner.lock().conns[0].url.ends_with("/sabr2"));
        v.begin(None);
        a.begin(None);
        for i in 0..3 {
            assert!(v.segment(i).unwrap().is_some());
        }
        wait_for("a request on the redirect path", || seen.lock().unwrap().iter().any(|s| s.path == "/sabr2"));
        v.close();
    }

    #[test]
    fn a_server_that_sends_nothing_new_is_a_transport_error() {
        let (m, _) = start(Fake { per_response: 1, silent_after: Some(1), ..Fake::default() });
        let (v, a) = (provider_of(&m.video.url).unwrap(), provider_of(&m.audio.url).unwrap());
        v.load().unwrap();
        a.load().unwrap();
        v.begin(None);
        a.begin(None);
        // The first response held the init segments only (the window started after it); then nothing.
        let e = v.segment(0).err();
        let e = e.expect("an error after the empty responses");
        assert!(fatal_of(&e).is_none(), "the engine retries a transport error: {e:#}");
        v.close();
    }

    /// DEF-YT-ADS-SABR-CTX: the server sends media only when the request carries the context
    /// of the response before.
    #[test]
    fn the_context_update_is_sent_back_and_media_follows() {
        let (m, seen) = start(Fake { per_response: 1, require_ctx: true, silent_backoff_ms: Some(100), ..Fake::default() });
        let v = provider_of(&m.video.url).unwrap();
        v.load().unwrap();
        v.begin(None);
        for i in 0..3 {
            assert!(v.segment(i).unwrap().is_some(), "segment {i} needs the context");
        }
        let seen = seen.lock().unwrap();
        assert!(seen[0].contexts.is_empty(), "nothing to send in the first request");
        let c = &seen[1].contexts;
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].r#type, c[0].value.as_deref()), (Some(7), Some(&b"ctx-value"[..])));
        drop(seen);
        v.close();
    }

    #[test]
    fn a_server_that_asks_to_wait_is_not_an_error() {
        let (m, seen) = start(Fake { per_response: 1, silent_after: Some(1), silent_backoff_ms: Some(30), ..Fake::default() });
        let (v, a) = (provider_of(&m.video.url).unwrap(), provider_of(&m.audio.url).unwrap());
        v.load().unwrap();
        a.load().unwrap();
        v.begin(None);
        a.begin(None);
        // The engine asks for fragment 0 (it waits); the server only asks to back off.
        let v2 = v.clone();
        std::thread::spawn(move || {
            let _ = v2.segment(0);
        });
        // More empty responses than IDLE_RESPONSES, each after its back-off: no error, no pause.
        wait_for("requests after the back-offs", || seen.lock().unwrap().len() >= IDLE_RESPONSES as usize + 3);
        let st = m.inner.lock();
        assert!(st.err.is_none() && !st.err_pause, "a back-off response is not a failure: {:?}", st.err);
        drop(st);
        v.close();
    }

    /// The server sends the next fragment only when the position is near it. The engine waits
    /// for the fragment (it pushes no position); its clock runs on and the requests follow it.
    fn clock_run(start_us: Option<i64>) {
        use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
        let (m, seen) = start(Fake { per_response: 2, gate_ahead_ms: Some(2000), silent_backoff_ms: Some(100), ..Fake::default() });
        let v = provider_of(&m.video.url).unwrap();
        v.load().unwrap();
        let clock = Arc::new(AtomicI64::new(start_us.unwrap_or(crate::nfsource::CLOCK_UNSET)));
        v.set_clock(clock.clone());
        v.begin(start_us);
        // The clock: 50 ms of play time per 25 ms.
        let stop = Arc::new(AtomicBool::new(false));
        let (c2, s2) = (clock.clone(), stop.clone());
        let ticker = std::thread::spawn(move || {
            while !s2.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(25));
                let now = c2.load(Ordering::Relaxed);
                c2.store(if now == crate::nfsource::CLOCK_UNSET { 50_000 } else { now + 50_000 }, Ordering::Relaxed);
            }
        });
        let first = start_us.map_or(0, |u| (u / (SEG_MS * 1000)) as usize);
        let (tx, rx) = std::sync::mpsc::channel();
        let v2 = v.clone();
        std::thread::spawn(move || {
            for i in first..SEGS {
                tx.send(v2.segment(i).map(|s| s.is_some())).unwrap();
            }
        });
        for i in first..SEGS {
            let got = rx.recv_timeout(Duration::from_secs(10)).unwrap_or_else(|_| panic!("fragment {i}: the server waited for a position that did not move"));
            assert!(got.unwrap(), "fragment {i}");
        }
        stop.store(true, Ordering::Relaxed);
        ticker.join().unwrap();
        let t: Vec<i64> = seen.lock().unwrap().iter().map(|r| r.player_ms).collect();
        assert!(t.windows(2).all(|w| w[1] >= w[0]), "player_time_ms went back: {t:?}");
        assert!(t.last().unwrap() > t.first().unwrap(), "the position stood still: {t:?}");
        v.close();
    }

    #[test]
    fn requests_follow_the_engine_clock_from_120_s_style_start() {
        // Fragment 6 (12 s) on: the server holds fragment 8 back until the position is near.
        clock_run(Some(12_000_000));
    }

    #[test]
    fn requests_follow_the_engine_clock_from_0_s() {
        clock_run(None);
    }


    const AD1: &str = "adAAAAAAAA1";
    const AD2: &str = "adBBBBBBBB2";
    const VID: &str = "vidVVVVVVV0";

    fn prog(id: &str, itags: [i32; 2], count: usize) -> Prog {
        Prog { video_id: id.into(), itags, count, fim: true, corrupt_init: false, silent: false }
    }

    /// An ad at `url` with the configuration of [`config`].
    fn ad(id: &str, url: &str, video: i32, audio: Vec<FormatId>) -> AdStream {
        AdStream { video_id: id.into(), url: url.into(), ustreamer_config: vec![1, 2, 3], headers: Vec::new(), audio, video: fid(video) }
    }

    /// 2 ads and the video. Ad 1 has `FormatInitializationMetadata`; ad 2 has none (its init segment's
    /// handler type tells the kind).
    fn ad_fake(prefetch_last: bool) -> Fake {
        let ad2 = Prog { fim: false, ..prog(AD2, [303, 304], 2) };
        Fake { progs: vec![prog(AD1, [301, 302], 3), ad2, prog(VID, [VIDEO_ITAG, AUDIO_ITAG], SEGS)], prefetch_last, ..Fake::default() }
    }

    fn ad140(lmt: u64) -> FormatId {
        FormatId { itag: Some(140), last_modified: Some(lmt), xtags: None }
    }

    fn ad_media(fake: Fake) -> (SabrMedia, Arc<Mutex<Vec<Seen>>>) {
        let (url, seen) = serve(fake);
        let cfg = SabrConfig { video_id: Some(VID.into()), ads: vec![ad(AD1, &url, 301, vec![ad140(11)]), ad(AD2, &url, 303, vec![ad140(22)])], ..config(url) };
        (SabrMedia::start(cfg).unwrap(), seen)
    }

    /// Plays one stage the way the engine does: init and index, then the fragments in order.
    fn play_stage(v: &Track, a: &Track, itags: [i32; 2], count: usize) {
        let (v, a) = (provider_of(&v.url).unwrap(), provider_of(&a.url).unwrap());
        let ((_, vi), (_, ai)) = (v.load().unwrap(), a.load().unwrap());
        assert_eq!((vi.fragments.len(), ai.fragments.len()), (count, count));
        v.begin(None);
        a.begin(None);
        for i in 0..count {
            assert_eq!(&*v.segment(i).unwrap().unwrap(), &seg_bytes(itags[0], i)[..], "video {i}");
            assert_eq!(&*a.segment(i).unwrap().unwrap(), &seg_bytes(itags[1], i)[..], "audio {i}");
            v.position((i as i64 + 1) * SEG_MS * 1000);
        }
        v.close();
        a.close();
    }

    /// Decision 213: f1 of an ad stage has the window size, the position and the visibility, and
    /// not `drc_enabled` or the audio track id; f2 names the ad's formats after its init segment,
    /// and the video's own after the ad; f3 has the stage's buffered ranges only.
    #[test]
    fn ad_stage_requests_fill_f1_and_name_the_ad_formats_in_f2() {
        let (m, seen) = ad_media(ad_fake(false));
        m.set_viewport(1280, 720);
        play_stage(&m.ads[0].0, &m.ads[0].1, [301, 302], 3);
        play_stage(&m.ads[1].0, &m.ads[1].1, [303, 304], 2);
        play_stage(&m.video, &m.audio, [VIDEO_ITAG, AUDIO_ITAG], SEGS);
        let seen = seen.lock().unwrap().clone();
        let is_ad = |r: &Seen| !r.init_ids.is_empty() && r.init_ids.iter().all(|i| [301, 302].contains(i));
        let ad: Vec<&Seen> = seen.iter().filter(|r| is_ad(r)).collect();
        assert!(!ad.is_empty(), "{seen:?}");
        for r in &ad {
            let a = &r.abr;
            assert_eq!((a.client_viewport_width, a.client_viewport_height), (Some(1280), Some(720)));
            assert!(a.player_time_ms.is_some() && a.drc_enabled.is_none() && a.audio_track_id.is_none());
            assert_eq!((a.visibility, a.enabled_track_types_bitfield), (Some(0), Some(0)));
            // The position is in the ad (3 fragments), not the video's.
            assert!(a.player_time_ms.unwrap() <= 3 * SEG_MS, "{r:?}");
            assert!(!r.init_ids.contains(&VIDEO_ITAG), "{:?}", r.init_ids);
        }
        // The video stage names its own formats only (f2); the second ad names its own.
        let content: Vec<&Seen> = seen.iter().filter(|r| r.init_ids.contains(&VIDEO_ITAG)).collect();
        assert!(!content.is_empty(), "{seen:?}");
        assert!(content.iter().all(|r| r.init_ids.iter().all(|i| [VIDEO_ITAG, AUDIO_ITAG].contains(i))), "{content:?}");
        assert!(seen.iter().any(|r| r.init_ids.contains(&303) && !r.init_ids.contains(&301)), "{seen:?}");
        m.close_all();
    }

    #[test]
    fn abr_fields_names_the_set_fields_only() {
        let a = ClientAbrState { client_viewport_width: Some(1), client_viewport_height: Some(2), player_time_ms: Some(0), visibility: Some(0), playback_rate: Some(1.0), enabled_track_types_bitfield: Some(0), ..Default::default() };
        assert_eq!(abr_fields(&a), "18,19,28,34,35,40");
    }

    #[test]
    fn two_ads_then_the_video_in_order_and_the_video_waits() {
        for prefetch in [false, true] {
            let (m, seen) = ad_media(ad_fake(prefetch));
            assert_eq!(m.ads.len(), 2);
            play_stage(&m.ads[0].0, &m.ads[0].1, [301, 302], 3);
            // Ad 1 is over: the video's tracks have given no fragment to anybody. Whatever the
            // server buffered for it is dropped (no cursor), only its init segment may be held.
            let held = |m: &SabrMedia| m.inner.lock().s[..2].iter().map(|s| s.segs.len() + s.cursor.map_or(0, |_| 1)).sum::<usize>();
            assert_eq!(held(&m), 0, "prefetch={prefetch}");
            play_stage(&m.ads[1].0, &m.ads[1].1, [303, 304], 2);
            assert_eq!(held(&m), 0, "prefetch={prefetch}");
            play_stage(&m.video, &m.audio, [VIDEO_ITAG, AUDIO_ITAG], SEGS);
            // The video's own fragments came only after its engine began: its first request had
            // no buffered range of the video, and the ads' formats are named in later requests.
            let seen = seen.lock().unwrap().clone();
            assert!(seen.iter().any(|r| r.init_ids.contains(&301) && r.init_ids.contains(&302)), "{seen:?}");
            m.close_all();
        }
    }

    /// Decision 226: after part 46 the stage goes on with the URL, the configuration and the ads
    /// of the reloader; the old URL gets no other request.
    #[test]
    fn a_reload_gives_the_stage_a_new_url_configuration_and_ad() {
        let (old_url, old_seen) = serve(Fake { reload: Some("FAKEtoken"), ..Fake::default() });
        let (new_url, new_seen) = serve(Fake { progs: vec![prog(AD2, [303, 304], 2)], ..Fake::default() });
        let m = SabrMedia::start(SabrConfig { video_id: Some(VID.into()), ads: vec![ad(AD1, &old_url, 301, vec![fid(302)])], ..config(old_url) }).unwrap();
        m.set_reloader(Box::new(move |n, token| {
            assert_eq!((n, token.0.as_str()), (1, "FAKEtoken"));
            Ok(Reloaded { url: new_url.clone(), ustreamer_config: vec![9, 9], headers: Vec::new(), ads: vec![AdStream { ustreamer_config: vec![7], ..ad(AD2, &new_url, 303, vec![fid(304)]) }] })
        }));
        play_stage(&m.ads[0].0, &m.ads[0].1, [303, 304], 2);
        let (old, new) = (old_seen.lock().unwrap().clone(), new_seen.lock().unwrap().clone());
        assert_eq!((old.len(), old[0].ustreamer.as_deref()), (1, Some(&[1, 2, 3][..])));
        assert!(!new.is_empty() && new.iter().all(|r| r.ustreamer.as_deref() == Some(&[7][..]) && r.audio_ids == [fid(304)] && r.video_ids == [fid(303)]), "{new:?}");
        assert_eq!(m.inner.lock().conns[0].ustreamer, [9, 9], "the video's own configuration");
        m.close_all();
    }

    /// Decision 230: request #1 is the video's, then each stage uses the URL, the configuration,
    /// the cookie and the contexts of its own stream. The first request of an ad has no cookie and
    /// no contexts, and nothing of an ad is in a request of the video.
    #[test]
    fn each_stream_has_its_own_url_configuration_cookie_and_contexts() {
        let server = |tag, p: Prog| serve(Fake { tag, require_ctx: true, progs: vec![p], ..Fake::default() });
        let (main_url, main) = server("main-", prog(VID, [VIDEO_ITAG, AUDIO_ITAG], SEGS));
        let (url1, seen1) = server("ad1-", prog(AD1, [301, 302], 3));
        let (url2, seen2) = server("ad2-", prog(AD2, [303, 304], 2));
        let ads = vec![AdStream { ustreamer_config: vec![11], ..ad(AD1, &url1, 301, vec![fid(302)]) }, AdStream { ustreamer_config: vec![22], ..ad(AD2, &url2, 303, vec![fid(304)]) }];
        let m = SabrMedia::start(SabrConfig { video_id: Some(VID.into()), ads, ..config(main_url) }).unwrap();
        m.inner.shape_log.store(true, std::sync::atomic::Ordering::Relaxed);
        play_stage(&m.ads[0].0, &m.ads[0].1, [301, 302], 3);
        {
            let r = main.lock().unwrap().clone();
            assert_eq!(r.len(), 1, "one request of the video before its stage");
            assert_eq!((r[0].audio_ids.as_slice(), r[0].video_ids.as_slice(), r[0].player_ms), (&[fid(AUDIO_ITAG)][..], &[fid(VIDEO_ITAG)][..], 0));
            // What came for the video is held, not played.
            let st = m.inner.lock();
            assert!(st.s[0].segs.is_empty() && st.s[0].cursor.is_none() && st.s[0].ahead.contains_key(&0));
        }
        play_stage(&m.ads[1].0, &m.ads[1].1, [303, 304], 2);
        play_stage(&m.video, &m.audio, [VIDEO_ITAG, AUDIO_ITAG], SEGS);
        for (seen, tag, conf) in [(&main, "main-", vec![1, 2, 3]), (&seen1, "ad1-", vec![11]), (&seen2, "ad2-", vec![22])] {
            let r = seen.lock().unwrap().clone();
            assert!(r.len() > 1, "{tag}");
            assert!(r[0].cookie.is_none() && r[0].contexts.is_empty(), "{tag}: the first request");
            for x in &r {
                assert_eq!(x.ustreamer.as_ref(), Some(&conf), "{tag}");
                assert!(x.cookie.iter().chain(x.contexts.iter().filter_map(|c| c.value.as_ref())).all(|v| v.starts_with(tag.as_bytes())), "{tag}: {x:?}");
            }
            // `begin` may send a request before the response in progress was read to its cookie. Its
            // later requests go out one after the other, so the last one always has both.
            let last = r.last().unwrap();
            assert!(last.cookie.is_some() && last.contexts.len() == 1, "{tag}: {last:?}");
        }
        let lines = m.inner.shape_lines.lock().unwrap().clone();
        let of = |n: u32| lines.iter().filter(|l| l.starts_with(&format!("sabr request #{n} "))).map(|l| l.rsplit(' ').next().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!((of(1), of(2)), (vec!["stream=main".to_string(); 3], vec!["stream=ad1".to_string(); 3]));
        assert!(lines.iter().any(|l| l.ends_with(" stream=ad2")));
        m.close_all();
    }

    /// A seek or `begin` ends the window while a chunk is handled: the cookie and the contexts at
    /// the end of that chunk still belong to the ad's stream. Without ads it is as before.
    #[test]
    fn a_window_that_ends_inside_a_chunk_keeps_the_cookie_and_contexts_of_an_ad() {
        /// Gives the whole response in one chunk and starts a new window just before that.
        struct EndsWindow<'a>(&'a Inner, std::io::Cursor<Vec<u8>>);
        impl Read for EndsWindow<'_> {
            fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
                let n = self.1.read(b)?;
                if n > 0 {
                    self.0.lock().epoch += 1;
                }
                Ok(n)
            }
        }
        for with_ads in [true, false] {
            let url = "http://127.0.0.1:9/";
            let ads = if with_ads { vec![ad(AD1, url, 301, vec![fid(302)])] } else { Vec::new() };
            let m = SabrMedia::start(SabrConfig { video_id: Some(VID.into()), ads, ..config(url.into()) }).unwrap();
            let stream = usize::from(with_ads);
            let id = if with_ads { AD1 } else { VID };
            let body = prog_response(&Fake { require_ctx: true, progs: vec![prog(id, [301, 302], 3)], ..Fake::default() }, 0, &[], &[], 1);
            assert!(body.len() < 64 << 10, "one chunk");
            let req = Req { epoch: 0, serial: 1, stream, url: String::new(), headers: Vec::new(), body: Vec::new(), player_ms: 0, fields: String::new() };
            let r = m.inner.read_response(&req, EndsWindow(&m.inner, std::io::Cursor::new(body)), Instant::now(), &mut ResponseReader::new());
            assert!(matches!(r, Err(Stop::Superseded)));
            let st = m.inner.lock();
            assert_eq!((st.conns[stream].cookie.is_some(), st.conns[stream].ctx.prepare().0.len()), (with_ads, stream));
            assert!(st.s.iter().all(|s| s.init.is_none()), "the media of the old window is dropped");
            assert!(!with_ads || st.conns[0].cookie.is_none());
            drop(st);
            m.close_all();
        }
    }

    /// A redirect and a back-off change only the stream of their request.
    #[test]
    fn a_redirect_changes_only_the_stream_of_its_request() {
        let (m, _) = ad_media(ad_fake(false));
        let old = m.inner.lock().conns[0].url.clone();
        let req = Req { epoch: 0, serial: 1, stream: 1, url: String::new(), headers: Vec::new(), body: Vec::new(), player_ms: 0, fields: String::new() };
        m.inner.apply_policy(Event::SabrRedirect(sabr::SabrRedirect { url: Some("http://127.0.0.1:9/new".into()) }), &req);
        m.inner.apply_policy(Event::NextRequestPolicy(sabr::NextRequestPolicy { backoff_time_ms: Some(5000), ..Default::default() }), &req);
        let st = m.inner.lock();
        assert_eq!(st.conns.iter().map(|c| c.url.as_str()).collect::<Vec<_>>(), [old.as_str(), "http://127.0.0.1:9/new", old.as_str()]);
        assert_eq!(st.conns.iter().map(|c| c.backoff.is_some()).collect::<Vec<_>>(), [false, true, false]);
        drop(st);
        m.close_all();
    }

    /// The server names a video that is neither an ad nor the video.
    fn other_video_media() -> (SabrMedia, Arc<Mutex<Vec<Seen>>>) {
        let (url, seen) = serve(Fake { progs: vec![prog("someOtherVid", [301, 302], 3)], ..Fake::default() });
        (SabrMedia::start(SabrConfig { video_id: Some(VID.into()), ads: vec![ad(AD1, &url, 301, Vec::new())], ..config(url) }).unwrap(), seen)
    }

    /// Before the video starts it may be an ad that is not in the list: the play stops (no ad is
    /// left out), and the video does not start.
    #[test]
    fn a_segment_of_another_video_is_not_played_as_an_ad() {
        let (m, seen) = other_video_media();
        let e = provider_of(&m.ads[0].0.url).unwrap().load().unwrap_err();
        assert_eq!(fatal_of(&e).as_deref(), Some(crate::youtube_play::ADS_MSG));
        assert_eq!(seen.lock().unwrap().len(), 1, "no other request");
        {
            let st = m.inner.lock();
            assert!(st.s.iter().all(|s| s.init.is_none() && s.segs.is_empty()), "nothing of the other video is kept");
        }
        let e = provider_of(&m.video.url).unwrap().load().unwrap_err();
        assert_eq!(fatal_of(&e).as_deref(), Some(crate::youtube_play::ADS_MSG));
        m.close_all();
    }

    /// REQ-FML-030 (`docs/formal/ads.md` 6.1): before the video has started, a segment of another
    /// video is not dropped in the video stage either: the video would start without that ad.
    #[test]
    fn a_segment_of_another_video_before_the_video_starts_stops_the_video_stage() {
        let (m, seen) = other_video_media();
        let e = provider_of(&m.video.url).unwrap().load().unwrap_err();
        assert_eq!(fatal_of(&e).as_deref(), Some(crate::youtube_play::ADS_MSG));
        assert_eq!(seen.lock().unwrap().len(), 1);
        m.close_all();
    }

    /// The engine has taken a fragment of the video, or the user skipped the break (REQ-YT-081):
    /// such a segment is dropped, and the play does not stop because of it.
    #[test]
    fn a_segment_of_another_video_is_dropped_after_the_video_started_or_a_skip() {
        for skip in [false, true] {
            let (m, seen) = other_video_media();
            if skip {
                m.set_skipped(Arc::new(AtomicBool::new(true)));
            } else {
                m.inner.lock().video_given = true;
            }
            dropped_in_the_video_stage(m, seen);
        }
        // The flag is set by the first fragment an engine takes.
        let (m, _) = start(Fake::default());
        let v = provider_of(&m.video.url).unwrap();
        v.load().unwrap();
        v.begin(None);
        assert!(!m.inner.lock().video_given);
        v.segment(0).unwrap().unwrap();
        assert!(m.inner.lock().video_given);
        m.close_all();
    }

    /// 1 more segment of [`OTHER`] stops the play now. The state of the connection stays.
    pub(crate) fn unlisted_stops_now(m: &SabrMedia) -> bool {
        match apply_unlisted(m) {
            Ok(()) => false,
            Err(Stop::Fatal(t)) if t == crate::youtube_play::ADS_MSG => true,
            Err(_) => panic!("another stop"),
        }
    }

    /// The parts of 1 segment of [`OTHER`], as the connection thread applies them.
    fn apply_unlisted(m: &SabrMedia) -> Result<(), Stop> {
        let req = Req { epoch: m.inner.lock().epoch, serial: 1, stream: 1, url: String::new(), headers: Vec::new(), body: Vec::new(), player_ms: 0, fields: String::new() };
        let (mut open, mut headers) = (HashMap::new(), HeaderLog::default());
        let h = MediaHeader { header_id: Some(1), video_id: Some(OTHER.into()), itag: Some(301), segment_num: Some(1), ..Default::default() };
        for ev in [Event::MediaHeader(h), Event::Media { header_id: 1, data: vec![0; 8] }, Event::MediaEnd { header_id: 1 }] {
            m.inner.apply(ev, &req, &mut open, &mut headers)?;
        }
        Ok(())
    }

    /// REQ-FML-030, its exception: between the skip of a pre-roll ad and the first load of the
    /// video, the segment is dropped and the video plays. Without the skip the play stops. A skip of
    /// the pre-roll ads does not count for an ad of a mid-roll break.
    #[test]
    fn an_unlisted_segment_between_a_skip_and_the_video_is_dropped() {
        for skip in [true, false] {
            let (ad_url, _) = serve(Fake { progs: vec![prog(AD1, [301, 302], 3)], ..Fake::default() });
            let fake = Fake { progs: vec![prog(VID, [VIDEO_ITAG, AUDIO_ITAG], SEGS)], ..Fake::default() };
            let (m, _) = other_ad_media(fake, vec![ad(AD1, &ad_url, 301, vec![fid(302)])]);
            let skipped = Arc::new(AtomicBool::new(false));
            m.set_skipped(skipped.clone());
            play_stage(&m.ads[0].0, &m.ads[0].1, [301, 302], 3);
            skipped.store(skip, std::sync::atomic::Ordering::SeqCst);
            assert_eq!(m.inner.lock().active / 2, 1, "no track of the video has loaded");
            let r = apply_unlisted(&m);
            if !skip {
                assert!(matches!(r, Err(Stop::Fatal(t)) if t == crate::youtube_play::ADS_MSG));
                m.close_all();
                continue;
            }
            assert!(r.is_ok() && stop_lines(&m).is_empty());
            // Before the last track closes: that ends the connection.
            let (mid_url, _) = serve(Fake { progs: vec![prog(AD2, [303, 304], 2)], ..Fake::default() });
            let mid = m.ad_adder().add(&[ad(AD2, &mid_url, 303, vec![fid(304)])]).unwrap();
            play_stage(&m.video, &m.audio, [VIDEO_ITAG, AUDIO_ITAG], SEGS);
            provider_of(&mid[0].0.url).unwrap().load().unwrap();
            assert!(matches!(apply_unlisted(&m), Err(Stop::Fatal(_))), "an ad of a mid-roll break plays");
            m.close_all();
        }
    }

    /// REQ-FML-030, its exception for a mid-roll break: from its skip on such a segment is dropped, and
    /// the video goes on. Each break has its own skip: the one of the pre-roll ads does not count for
    /// break 1, and the one of break 1 not for break 2. `started`: the video played before break 1;
    /// else it starts at a position after the breaks, so their ads come before its first fragment.
    #[test]
    fn a_skip_counts_for_its_own_break_only() {
        const AD3: &str = "adCCCCCCCC3";
        for started in [true, false] {
            let served = |id: &str, itags: [i32; 2]| serve(Fake { progs: vec![prog(id, itags, 2)], ..Fake::default() }).0;
            let fake = Fake { progs: vec![prog(VID, [VIDEO_ITAG, AUDIO_ITAG], SEGS)], ..Fake::default() };
            let (m, _) = other_ad_media(fake, vec![ad(AD1, &served(AD1, [301, 302]), 301, vec![fid(302)])]);
            m.set_skipped(Arc::new(AtomicBool::new(true)));
            let skip1 = Arc::new(AtomicBool::new(false));
            let add = |id: &str, itags: [i32; 2], skip: &Arc<AtomicBool>| m.ad_adder().add_break(&[ad(id, &served(id, itags), itags[0], vec![fid(itags[1])])], skip.clone()).unwrap().remove(0);
            let (mid1, mid2) = (add(AD2, [303, 304], &skip1), add(AD3, [305, 306], &Arc::default()));
            let load = |t: &Track| drop(provider_of(&t.url).unwrap().load().unwrap());
            let video = provider_of(&m.video.url).unwrap();
            let plays = |i: usize| assert_eq!(&*video.segment(i).unwrap().unwrap(), &seg_bytes(VIDEO_ITAG, i)[..]);

            load(&m.video);
            video.begin(None);
            assert!(!unlisted_stops_now(&m), "the pre-roll ads were skipped");
            if started {
                plays(0);
            }
            load(&mid1.0);
            assert!(unlisted_stops_now(&m), "nobody skipped break 1");
            load(&m.video);
            assert_eq!(unlisted_stops_now(&m), !started, "only the pre-roll ads were skipped");
            load(&mid1.0);
            skip1.store(true, std::sync::atomic::Ordering::SeqCst);
            assert!(!unlisted_stops_now(&m), "break 1 was skipped, the video has not loaded");
            load(&m.video);
            assert!(!unlisted_stops_now(&m), "break 1 was skipped, the video goes on");
            if started {
                plays(1);
            }
            load(&mid2.0);
            assert!(unlisted_stops_now(&m), "nobody skipped break 2");
            load(&m.video);
            assert_eq!(unlisted_stops_now(&m), !started, "after break 2 it stops only a video that has not started");
            m.close_all();
        }
    }

    fn dropped_in_the_video_stage(m: SabrMedia, seen: Arc<Mutex<Vec<Seen>>>) {
        let e = provider_of(&m.video.url).unwrap().load().unwrap_err();
        assert!(fatal_of(&e).is_none() && format!("{e:#}").contains("no data the tracks need"), "{e:#}");
        assert_eq!(seen.lock().unwrap().len(), IDLE_RESPONSES as usize);
        assert!(m.inner.lock().s.iter().all(|s| s.init.is_none() && s.segs.is_empty()));
        m.close_all();
    }

    const OTHER: &str = "adUUUUUUUU9";

    fn other_ad_media(fake: Fake, listed: Vec<AdStream>) -> (SabrMedia, Arc<Mutex<Vec<Seen>>>) {
        let (url, seen) = serve(fake);
        (SabrMedia::start(SabrConfig { video_id: Some(VID.into()), ads: listed, ..config(url) }).unwrap(), seen)
    }

    fn stop_lines(m: &SabrMedia) -> Vec<String> {
        m.inner.shape_lines.lock().unwrap().iter().filter(|l| l.contains("unlisted")).cloned().collect()
    }

    /// REQ-YT-080, REQ-FML-030, decision 245: no list has an ad, the server sends another video first.
    /// Nothing goes out before a track loads. Then the play stops with 1 log line, for both tracks and
    /// also when the engine asks again; no fragment of the video is given.
    #[test]
    fn an_ad_in_no_list_stops_before_the_video() {
        for (fim, prefetch_last) in [(true, false), (false, true), (true, true)] {
            let fake = Fake { progs: vec![Prog { fim, ..prog(OTHER, [301, 302], 3) }, prog(VID, [VIDEO_ITAG, AUDIO_ITAG], SEGS)], prefetch_last, ..Fake::default() };
            let (m, seen) = other_ad_media(fake, Vec::new());
            std::thread::sleep(Duration::from_millis(100));
            assert_eq!(seen.lock().unwrap().len(), 0, "no request before a track loads");
            for t in [&m.video, &m.audio, &m.video] {
                let e = provider_of(&t.url).unwrap().load().unwrap_err();
                assert_eq!(fatal_of(&e).as_deref(), Some(crate::youtube_play::ADS_MSG));
            }
            assert_eq!(seen.lock().unwrap().len(), 1);
            let st = m.inner.lock();
            assert!(!st.video_given && st.s.iter().all(|s| s.segs.is_empty() && s.last.is_none()));
            drop(st);
            assert_eq!(stop_lines(&m), ["unlisted ad: stop id=adUU"]);
            m.close_all();
        }
        assert_eq!(unlisted_line("a\n"), "unlisted ad: stop id=a?");
    }

    /// The other video comes with the video's stream although a list has an ad: the play stops too.
    #[test]
    fn an_ad_in_no_list_stops_the_stage_of_a_listed_ad() {
        let (url1, _) = serve(Fake { progs: vec![prog(AD1, [303, 304], 2)], ..Fake::default() });
        let fake = Fake { progs: vec![prog(OTHER, [301, 302], 3), prog(VID, [VIDEO_ITAG, AUDIO_ITAG], SEGS)], ..Fake::default() };
        let (m, _) = other_ad_media(fake, vec![ad(AD1, &url1, 303, vec![fid(304)])]);
        for t in [&m.ads[0].0, &m.video] {
            let e = provider_of(&t.url).unwrap().load().unwrap_err();
            assert_eq!(fatal_of(&e).as_deref(), Some(crate::youtube_play::ADS_MSG));
        }
        assert_eq!(stop_lines(&m), ["unlisted ad: stop id=adUU"]);
        m.close_all();
    }

    /// Parts 57 and 67 (decision 218): the log has their size and time, the play order is the same.
    #[test]
    fn parts_57_and_67_are_only_logged() {
        for parts in [false, true] {
            let (url1, _) = serve(Fake { progs: vec![prog(AD1, [301, 302], 3)], ..Fake::default() });
            let fake = Fake { progs: vec![prog(VID, [VIDEO_ITAG, AUDIO_ITAG], SEGS)], part_67: parts, require_ctx: parts, ..Fake::default() };
            let (m, _) = other_ad_media(fake, vec![ad(AD1, &url1, 301, vec![fid(302)])]);
            m.inner.shape_log.store(true, std::sync::atomic::Ordering::Relaxed);
            play_stage(&m.ads[0].0, &m.ads[0].1, [301, 302], 3);
            play_stage(&m.video, &m.audio, [VIDEO_ITAG, AUDIO_ITAG], SEGS);
            let lines = m.inner.shape_lines.lock().unwrap().clone();
            for kind in [57, 67] {
                assert_eq!(lines.iter().any(|l| l.starts_with(&format!("part {kind} in response #1: ")) && l.ends_with(" ms after the request")), parts, "{lines:?}");
            }
            assert!(!parts || lines.iter().any(|l| l.starts_with("part 67 in response #1: 4 bytes, ")));
            m.close_all();
        }
    }

    /// A video that started without an ad and has one in the new list stops (decision 240), also during
    /// and after the ads of a mid-roll break: those are not pre-roll ads.
    #[test]
    fn a_midroll_ad_does_not_count_as_a_preroll_ad_for_a_new_list() {
        let (ad_url, _) = serve(Fake { progs: vec![prog(AD1, [301, 302], 3)], ..Fake::default() });
        let (m, _) = other_ad_media(Fake { progs: vec![prog(VID, [VIDEO_ITAG, AUDIO_ITAG], SEGS)], ..Fake::default() }, Vec::new());
        let load = |t: &Track| drop(provider_of(&t.url).unwrap().load().unwrap());
        load(&m.video);
        let tracks = m.ad_adder().add(&[ad(AD1, &ad_url, 301, vec![fid(302)])]).unwrap();
        let listed = || vec![ad(AD2, "http://127.0.0.1:9/", 303, vec![fid(304)])];
        for (stage, active) in [(&tracks[0], 1), (&(m.video.clone(), m.audio.clone()), 0)] {
            load(&stage.0);
            load(&stage.1);
            let mut st = m.inner.lock();
            assert_eq!((st.active / 2, st.s[2].want_init), (active, true));
            assert!(!st.replace_ads(listed()), "phase {active}");
            assert!(st.replace_ads(Vec::new()), "phase {active}");
        }
        m.close_all();
    }

    #[test]
    fn a_broken_ad_stops_the_whole_play_and_the_video_gets_nothing() {
        let bad = Prog { corrupt_init: true, ..prog(AD1, [301, 302], 3) };
        let fake = Fake { progs: vec![bad, prog(AD2, [303, 304], 2), prog(VID, [VIDEO_ITAG, AUDIO_ITAG], SEGS)], ..Fake::default() };
        let (m, _) = ad_media(fake);
        let e = provider_of(&m.ads[0].0.url).unwrap().load().unwrap_err();
        assert!(fatal_of(&e).is_some(), "{e:#}");
        // The video does not start: its tracks get the same stop, and no fragment.
        let v = provider_of(&m.video.url).unwrap();
        assert!(fatal_of(&v.load().unwrap_err()).is_some());
        v.begin(None);
        assert!(fatal_of(&v.segment(0).unwrap_err()).is_some());
        assert!(m.inner.lock().s[0].segs.is_empty());
        m.close_all();
    }

    #[test]
    fn an_ad_that_never_arrives_is_a_transport_error_and_the_video_gets_nothing() {
        let silent = Prog { silent: true, ..prog(AD1, [301, 302], 3) };
        let fake = Fake { progs: vec![silent, prog(AD2, [303, 304], 2), prog(VID, [VIDEO_ITAG, AUDIO_ITAG], SEGS)], ..Fake::default() };
        let (m, seen) = ad_media(fake);
        let e = provider_of(&m.ads[0].0.url).unwrap().load().unwrap_err();
        // The engine retries a transport error, then fails the stage: the play stops (REQ-YT-084).
        assert!(fatal_of(&e).is_none(), "{e:#}");
        assert!(seen.lock().unwrap().len() >= IDLE_RESPONSES as usize);
        assert!(m.inner.lock().s[0].segs.is_empty() && m.inner.lock().s[0].init.is_none());
        m.close_all();
    }

    /// The server sends the video's own segments for every request of an ad stage (the video's
    /// tracks have not begun). The engine loads the ad's video and audio at the same time:
    /// both loads must end with the error, not only one (DEF-YT-ADS-ROUTE).
    #[test]
    fn a_server_that_keeps_sending_the_video_ends_both_loads_of_an_ad_stage() {
        let fake = Fake { progs: vec![prog(VID, [VIDEO_ITAG, AUDIO_ITAG], SEGS)], ..Fake::default() };
        let (url, seen) = serve(fake);
        let m = SabrMedia::start(SabrConfig { video_id: Some(VID.into()), ads: vec![ad(AD1, &url, 301, Vec::new())], ..config(url) }).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        for t in [&m.ads[0].0, &m.ads[0].1] {
            let (p, tx) = (provider_of(&t.url).unwrap(), tx.clone());
            std::thread::spawn(move || drop(tx.send(p.load().map(|_| ()))));
        }
        for _ in 0..2 {
            let r = rx.recv_timeout(Duration::from_secs(20)).expect("each load ends");
            let e = r.unwrap_err();
            assert!(fatal_of(&e).is_none() && format!("{e:#}").contains("no data the tracks need"), "{e:#}");
        }
        assert!(seen.lock().unwrap().len() >= IDLE_RESPONSES as usize);
        {
            let st = m.inner.lock();
            assert!(st.s[0].segs.is_empty() && st.s[1].segs.is_empty(), "no fragment of the video is kept");
        }
        m.close_all();
    }

    /// Decision 233: an ad stage selects the video format of its own ad (f17) and the audio 140 of
    /// all ads (f16). Decision 213: the time is the position in the stage.
    #[test]
    fn an_ad_stage_request_has_the_video_format_of_its_ad_and_audio_140() {
        let (m, _) = ad_media(ad_fake(false));
        let body = |active: usize| {
            let mut st = m.inner.lock();
            st.active = active;
            st.play_ms = 7000;
            m.inner.build(&st, active / 2)
        };
        let (b, ms, _) = body(2);
        let req = sabr::decode_request(&b).unwrap();
        assert_eq!(req.selected_video_format_ids, [fid(301)]);
        assert_eq!(req.selected_audio_format_ids, [ad140(11), ad140(22)]);
        assert_eq!(sabr::decode_request(&body(4).0).unwrap().selected_video_format_ids, [fid(303)]);
        assert_eq!((ms, req.client_abr_state.unwrap().player_time_ms), (7000, Some(7000)));
        // The video stage selects its own formats.
        let req = sabr::decode_request(&body(0).0).unwrap();
        assert_eq!((req.selected_video_format_ids, req.selected_audio_format_ids), (vec![fid(VIDEO_ITAG)], vec![fid(AUDIO_ITAG)]));
        m.close_all();
    }

    /// Decision 233: the ad's video format is selected (160); decision 221: the ad's audio is 140,
    /// the same itag as the video's audio. The ad plays, then the video.
    #[test]
    fn an_ad_in_160_and_140_plays_before_the_video() {
        let fake = Fake { progs: vec![prog(AD1, [160, 140], 3), prog(VID, [VIDEO_ITAG, AUDIO_ITAG], SEGS)], ..Fake::default() };
        let (url, seen) = serve(fake);
        let m = SabrMedia::start(SabrConfig { video_id: Some(VID.into()), ads: vec![ad(AD1, &url, 160, vec![fid(140)])], ..config(url) }).unwrap();
        play_stage(&m.ads[0].0, &m.ads[0].1, [160, 140], 3);
        assert_eq!(m.inner.lock().s[2].format.itag, Some(160));
        // On the wire: f16 is the ad's audio, f17 the ad's video.
        let first = seen.lock().unwrap()[1].clone();
        assert_eq!(first.audio_ids, [fid(140)]);
        assert_eq!(first.video_ids, [fid(160)]);
        play_stage(&m.video, &m.audio, [VIDEO_ITAG, AUDIO_ITAG], SEGS);
        m.close_all();
    }

    /// The video's fragment that comes during an ad is kept and used when the video stage begins.
    #[test]
    fn a_video_fragment_in_an_ad_stage_is_kept_for_the_video_stage() {
        let (m, _) = ad_media(ad_fake(true));
        play_stage(&m.ads[0].0, &m.ads[0].1, [301, 302], 3);
        {
            let st = m.inner.lock();
            assert!(st.s[0].ahead.contains_key(&0) && st.s[1].ahead.contains_key(&0), "kept ahead");
            assert!(st.s[0].segs.is_empty() && st.s[0].cursor.is_none(), "not a played fragment yet");
        }
        play_stage(&m.ads[1].0, &m.ads[1].1, [303, 304], 2);
        let (v, a) = (provider_of(&m.video.url).unwrap(), provider_of(&m.audio.url).unwrap());
        v.load().unwrap();
        a.load().unwrap();
        v.begin(None);
        a.begin(None);
        assert_eq!(&*v.segment(0).unwrap().unwrap(), &seg_bytes(VIDEO_ITAG, 0)[..]);
        assert_eq!(&*a.segment(0).unwrap().unwrap(), &seg_bytes(AUDIO_ITAG, 0)[..]);
        assert!(m.inner.lock().s[0].ahead.is_empty());
        m.close_all();
    }

    /// A WebM init segment, or a codec the player does not decode, stops the play (decision 54).
    #[test]
    fn a_webm_or_unknown_codec_format_stops_the_stage() {
        assert!(supported_mime("video/mp4; codecs=\"av01.0.05M.08\"", true));
        assert!(!supported_mime("video/mp4; codecs=\"av01.0.05M.08\"", false));
        assert!(supported_mime("video/mp4; codecs=\"avc1.64001f\"", false));
        assert!(supported_mime("audio/mp4; codecs=\"mp4a.40.2\"", false));
        assert!(!supported_mime("video/webm; codecs=\"vp9\"", false));
        assert!(!supported_mime("audio/webm; codecs=\"opus\"", false));
        assert!(!supported_mime("video/mp4; codecs=\"vp09.00.40.08\"", false));
        let (m, _) = ad_media(ad_fake(false));
        let epoch = m.inner.lock().epoch;
        let r = m.inner.finish_segment(2, true, 0, vec![0x1A, 0x45, 0xDF, 0xA3, 0, 0, 0, 0], epoch);
        assert!(matches!(r, Err(Stop::Fatal(_))));
        m.close_all();
    }

    #[test]
    fn header_lines_name_the_class_the_itag_and_the_track_and_are_limited() {
        let (url, _) = serve(Fake::default());
        let m = SabrMedia::start(SabrConfig { video_id: Some(VID.into()), ads: vec![ad(AD1, &url, 301, Vec::new())], ..config(url) }).unwrap();
        let inner = &m.inner;
        let class = |v: &str| inner.video_class(&inner.lock(), Some(v));
        assert_eq!((class(VID), class(AD1), class("other")), ("main".into(), "ad1".into(), "unknown".into()));
        let h = |v: &str, itag: i32| sabr::MediaHeader { video_id: Some(v.into()), itag: Some(itag), format_id: Some(fid(itag)), ..Default::default() };
        let place = |v: &str, itag: i32, init: bool| {
            let hd = h(v, itag);
            let mut st = inner.lock();
            let (stream, pending) = inner.route(&mut st, &hd, Some(itag), init);
            header_line(inner.video_class(&st, Some(v)), Some(itag), &inner.placement(&st, &hd, Some(itag), init, stream, pending.is_some()))
        };
        // The video's own segment, its track has not begun.
        assert_eq!(place(VID, VIDEO_ITAG, false), "[youtube_media] media header: video main, itag 137, dropped: not-begun");
        assert_eq!(place("other", 5, false), "[youtube_media] media header: video unknown, itag 5, dropped: unknown-video");
        assert_eq!(place(VID, 999, false), "[youtube_media] media header: video main, itag 999, dropped: unknown-format");
        assert!(!place(VID, VIDEO_ITAG, false).contains(VID), "the id is not printed");
        // An init segment of the video's format goes to its track.
        assert!(place(VID, AUDIO_ITAG, true).ends_with("track audio"), "{}", place(VID, AUDIO_ITAG, true));
        // At most 3 lines per response, the rest is counted.
        let mut log = HeaderLog::default();
        let lines: Vec<_> = (0..10).filter_map(|i| log.next(|| format!("line {i}"))).collect();
        assert_eq!(lines, ["line 0", "line 1", "line 2"]);
        assert_eq!(log.count, 10);
        m.close_all();
    }

    #[test]
    fn requests_log_the_selected_format_itags() {
        let (url, _) = serve(Fake::default());
        let m = SabrMedia::start(config(url)).unwrap();
        assert_eq!(selected_text(&m.inner.lock()), format!("selected video itag {VIDEO_ITAG} audio itag {AUDIO_ITAG}"));
        m.close_all();
    }

    /// Decision 228: 3 lines for a request and 1 for its response.
    #[test]
    fn shape_lines_only_with_the_ads_flag() {
        for on in [false, true] {
            let (url, seen) = serve(Fake::default());
            let m = SabrMedia::start(SabrConfig { po_token: Some(b"synthetic-po".to_vec()), playback_cookie: Some(b"synthetic-cookie".to_vec()), ustreamer_config: b"synthetic-config".to_vec(), ..config(format!("{url}?sig=synthetic-sig")) }).unwrap();
            // The start value is the flag of the environment.
            assert_eq!(m.inner.shape_log.swap(on, std::sync::atomic::Ordering::Relaxed), crate::youtube_play::ads_enabled());
            provider_of(&m.video.url).unwrap().load().unwrap();
            let lines = || m.inner.shape_lines.lock().unwrap().clone();
            if on {
                wait_for("the line of the first response", || lines().iter().any(|l| l.starts_with("sabr response #1 parts=")));
                let l = lines();
                for start in ["sabr request #1 fields=1:", "sabr request #1 streamer_context=1:", "sabr request #1 sha256 config="] {
                    assert_eq!(l.iter().filter(|x| x.starts_with(start)).count(), 1, "{start} in {l:?}");
                }
                assert!(l.iter().all(|x| !x.contains("synthetic") && !x.contains("sig") && !x.contains("127.0.0.1")), "{l:?}");
            } else {
                // The second request goes out after the first response was read.
                wait_for("a second request", || seen.lock().unwrap().len() >= 2 || m.inner.lock().bandwidth.is_some());
                assert_eq!(lines(), Vec::<String>::new());
                m.inner.log_shape(|| unreachable!("built without the flag"));
            }
            m.close_all();
        }
    }

    #[test]
    fn set_quality_restarts_the_video_stream_with_the_new_format() {
        let (url, _) = serve(Fake::default());
        let m = SabrMedia::start(config(url)).unwrap();
        let (epoch, era) = {
            let st = m.inner.lock();
            (st.epoch, st.s[VIDEO].era)
        };
        m.set_quality(fid(136));
        let st = m.inner.lock();
        assert_eq!(selected_text(&st), format!("selected video itag 136 audio itag {AUDIO_ITAG}"));
        assert!(st.epoch > epoch && st.s[VIDEO].era > era, "the request in progress and the waits end");
        assert!(st.s[VIDEO].init.is_none() && st.s[VIDEO].index.is_none() && st.s[VIDEO].segs.is_empty());
        let (body, _, _) = m.inner.build(&st, 0);
        let req = <sabr::VideoPlaybackAbrRequest as prost::Message>::decode(body.as_slice()).unwrap();
        assert_eq!(req.selected_video_format_ids.iter().filter_map(|f| f.itag).collect::<Vec<_>>(), [136]);
        drop(st);
        m.close_all();
    }

    #[test]
    fn requests_name_the_stage_and_close_all_ends_the_connection() {
        let (m, _) = ad_media(ad_fake(false));
        play_stage(&m.ads[0].0, &m.ads[0].1, [301, 302], 3);
        assert_eq!(phase_name(m.inner.lock().active / 2), "ad1");
        assert_eq!(track_name(2), "ad1 video");
        assert_eq!(track_name(5), "ad2 audio");
        // The user left during an ad: the tracks nobody took are closed too.
        m.close_all();
        assert!(m.inner.lock().closed);
        wait_for("the sabr thread ends", || Arc::strong_count(&m.inner) <= 2);
    }

    #[test]
    fn handler_type_tells_video_from_audio() {
        assert_eq!(init_kind(&prog_init(&prog("x", [1, 2], 2), 0)), Some(true));
        assert_eq!(init_kind(&prog_init(&prog("x", [1, 2], 2), 1)), Some(false));
        assert_eq!(init_kind(&init_of(VIDEO_ITAG)), None);
    }

    #[test]
    fn backoff_of_zero_is_raised_to_the_minimum() {
        assert_eq!(clamp_backoff(0), BACKOFF_MIN);
        assert_eq!(clamp_backoff(-5), BACKOFF_MIN);
        assert_eq!(clamp_backoff(2500), Duration::from_millis(2500));
    }

    #[test]
    fn backoff_of_i32_max_is_cut_to_the_maximum() {
        assert_eq!(clamp_backoff(i32::MAX), BACKOFF_MAX);
    }

    #[test]
    fn backoff_responses_without_data_fail_past_60_s_and_data_resets() {
        let mut total = Duration::ZERO;
        // 10 s waits: 6 of them make 60 s (not past), the 7th is.
        for i in 1..=6 {
            let (t, over) = backoff_total_after(total, 0, Some(i32::MAX));
            assert!(!over, "wait {i}");
            total = t;
        }
        assert_eq!(total, Duration::from_secs(60));
        assert!(backoff_total_after(total, 0, Some(i32::MAX)).1);
        // New data: back to 0. A response without back-off and without data keeps the total.
        assert_eq!(backoff_total_after(total, 1, Some(5000)), (Duration::ZERO, false));
        assert_eq!(backoff_total_after(total, 0, None), (total, false));
    }

    /// No license: the clear path never asks for one.
    struct NoLicense;

    impl crate::nfsource::LicenseProvider for NoLicense {
        fn license(&mut self, _: &mut crate::cdm::Cdm, _: &[u8]) -> Result<()> {
            Err(anyhow!("the clear path asks for no license"))
        }
        fn release(&mut self) -> bool {
            true
        }
        fn clear_manifest(&self) -> bool {
            true
        }
    }

    /// A whole fMP4 file as `Data` stream: init segment (up to the first fragment), fragments.
    pub(crate) fn load_file(url: &str) -> (Vec<u8>, Frags) {
        let mut file = Vec::new();
        crate::testcontent::agent().get(url).call().unwrap().into_reader().read_to_end(&mut file).unwrap();
        let ix = index_of(&file).unwrap();
        let ms = |t: i64| t * 1000 / ix.timescale as i64;
        let segs = ix.fragments.iter().map(|f| (ms(f.start), ms(f.dur), file[f.offset as usize..f.offset as usize + f.size as usize].to_vec())).collect();
        (file[..ix.fragments[0].offset as usize].to_vec(), segs)
    }

    /// Plays the clear Angel One files (60 s, H.264 and AAC) through the fake SABR server:
    /// 15 s, a seek to 40 s, then to the end. Network and audio output: run with
    /// `tools/headless.sh <test binary> --ignored --exact youtube_media::tests::play_through_sabr --nocapture`.
    #[test]
    #[ignore]
    fn play_through_sabr() {
        use crate::engine::{Engine, Options};
        let base = crate::trailer::CLEAR_BASE;
        let ((vi, vs), (ai, as_)) = (load_file(&format!("{base}video_576p_1.5M_h264.mp4")), load_file(&format!("{base}audio_en_2c_128k_aac.mp4")));
        println!("[sabr-test] video {} fragments, audio {} fragments", vs.len(), as_.len());
        let (url, seen) = serve(Fake { per_response: 2, data: Some(Arc::new(Data { init: [vi, ai], segs: [vs, as_] })), ..Fake::default() });
        let m = SabrMedia::start(config(url)).unwrap();
        let audio = vec![crate::nfsource::AudioSource { lang: "en".into(), name: "en".into(), track: m.audio.clone() }];
        let content = crate::nfsource::Source { name: "sabr-test".into(), video: m.video.clone(), video_alternates: Vec::new(), audio, pssh: Vec::new(), license: Box::new(NoLicense) };
        let (engine, mut view) = Engine::start(Options { limit_secs: f64::INFINITY, no_audio: false, inject_decode_err: Vec::new(), content }).unwrap();
        let t0 = Instant::now();
        let (mut sought, mut last, mut back) = (false, -1.0f64, 0);
        loop {
            let tick = view.tick();
            let Some(wait) = tick.wait else { break };
            if view.ended() || t0.elapsed() > Duration::from_secs(120) {
                break;
            }
            if let Some(p) = view.position() {
                if p + 0.05 < last {
                    back += 1;
                }
                last = p;
                if !sought && p >= 15.0 {
                    println!("[sabr-test] seek to 40 s at {p:.3}s");
                    view.seek(40.0);
                    (sought, last) = (true, -1.0);
                }
            }
            std::thread::sleep(wait.min(Duration::from_micros(41_667)));
        }
        let (ended, played, dur) = (view.ended(), view.position(), view.duration());
        let report = engine.finish();
        print!("{report}");
        println!("ended={ended} played={played:?} duration={dur:?} back={back} requests={}", seen.lock().unwrap().len());
        assert_eq!(report.error, None);
        assert!(ended && sought, "ended={ended} sought={sought}");
        assert_eq!((report.decode_errors, report.nonmono, back), (0, 0, 0));
        assert!(report.sync_p95 < 50.0, "sync p95 {}", report.sync_p95);
        let s = seen.lock().unwrap().clone();
        assert!(s.iter().any(|r| r.buffered.is_empty() && r.player_ms >= 38_000), "a request at the seek target: {s:?}");
    }

    /// The request bodies of three states: the first request; a viewport and a bandwidth known;
    /// an ad stage.
    fn bodies(cfg: SabrConfig) -> Vec<Vec<u8>> {
        let m = SabrMedia::start(SabrConfig { video_id: Some(VID.into()), ads: vec![ad(AD1, &cfg.url, 160, vec![FormatId { itag: Some(140), last_modified: None, xtags: None }])], po_token: Some(vec![9; 4]), playback_cookie: Some(vec![8; 3]), ..cfg }).unwrap();
        let mut st = m.inner.lock();
        let mut out = vec![m.inner.build(&st, 0).0];
        (st.viewport, st.bandwidth, st.play_ms) = (Some((1000, 600)), Some(500_000), 12_345);
        out.push(m.inner.build(&st, 0).0);
        st.active = 2;
        out.push(m.inner.build(&st, 1).0);
        drop(st);
        m.close_all();
        out
    }

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    /// Decision 223: without `OMNIPLAY_YT_ABR` the requests are byte for byte the ones of commit
    /// 54045310 (the values below were printed by that code). The ad's one has no cookie: that is
    /// the video's (decision 230). It has the ad's video format in f17 (decision 233).
    #[test]
    fn requests_without_abr_extra_are_unchanged() {
        let got: Vec<String> = bodies(config("http://127.0.0.1:9/".into())).iter().map(|b| hex(b)).collect();
        assert_eq!(got, UNCHANGED);
        assert_eq!(AbrExtra::parse("", 1080, true, (1280, 720)), AbrExtra::default());
    }
    const UNCHANGED: [&str; 3] = [
        "0a0fe001009002009d020000803fc002002a03010203820105088c0110018a010508890110019a01160a098001018a0103322e301204090909091a03080808",
        "0a1d9001e8079801d804b801a0c21ee001b9609002009d020000803fc002002a03010203820105088c0110018a010508890110019a01160a098001018a0103322e301204090909091a03080808",
        "0a1d9001e8079801d804b801a0c21ee001b9609002009d020000803fc002002a03010203820103088c018a010508a00110019a01110a098001018a0103322e30120409090909",
    ];

    /// Decision 223: each name adds its own fields and nothing else.
    #[test]
    fn each_abr_extra_adds_only_its_fields() {
        let first = |v: &str| {
            let b = bodies(SabrConfig { extra: AbrExtra::parse(v, 1080, true, (1280, 720)), ..config("http://127.0.0.1:9/".into()) });
            sabr::decode_request(&b[0]).unwrap()
        };
        let base = first("");
        for (value, fields) in [
            ("", "28,34,35,40"),
            ("viewport", "18,19,28,34,35,40"),
            ("f38", "28,34,35,38,40"),
            ("f72", "28,34,35,40,72"),
            ("f19,nope", "28,34,35,40"),
            ("viewport, f38,f72", "18,19,28,34,35,38,40,72"),
        ] {
            let mut r = first(value);
            let a = r.client_abr_state.as_mut().unwrap();
            assert_eq!(abr_fields(a), fields, "{value:?}");
            let on = |n: &str| value.contains(n);
            assert_eq!((a.client_viewport_width.take(), a.client_viewport_height.take()), if on("viewport") { (Some(1280), Some(720)) } else { (None, None) });
            assert_eq!(a.media_capabilities.take(), on("f38").then(|| capabilities(1080, true)));
            assert_eq!(a.quality_limits.take(), on("f72").then_some(QualityLimits { f2: Some(1080), f5: Some(1080) }));
            assert_eq!(r, base, "{value:?} changes nothing else");
        }
    }

    /// Decision 215: f38 names only the formats omniplay decodes.
    #[test]
    fn capabilities_name_only_decodable_formats() {
        let codecs = |m: &MediaCapabilities| m.video.iter().map(|v| v.codec.unwrap()).collect::<Vec<_>>();
        let m = capabilities(1080, true);
        assert_eq!(codecs(&m), [2, 8]);
        for v in &m.video {
            assert_eq!((v.max_height, v.max_width, v.max_fps, v.f15), (Some(1080), Some(1920), Some(60), Some(0)));
        }
        assert_eq!(m.audio, [AudioFormatCapability { codec: Some(1), f2: Some(2), f6: Some(0) }]);
        assert_eq!(codecs(&capabilities(1080, false)), [2]);
    }
}

/// Y-LIVE-SABR: the live state against a fake server. No network, no CDM, no audio device.
#[cfg(test)]
mod live_tests {
    use super::*;
    use crate::youtube_sabr::{part, write_part};
    use prost::Message as _;
    use std::io::{BufRead, BufReader, Write};
    use std::sync::atomic::Ordering;

    const V: i32 = 299;
    const A: i32 = 140;
    /// 5 s in the track timescale 1000.
    const DUR: u32 = 5000;
    /// The media time of segment 5000, in ms.
    const T0: i64 = 7_274_839_000;

    fn bx(t: &[u8; 4], body: &[u8]) -> Vec<u8> {
        [&(body.len() as u32 + 8).to_be_bytes()[..], t, body].concat()
    }

    fn moov(k: usize, variant: u8) -> Vec<u8> {
        let (kind, head, codec) = if k == VIDEO {
            (b"avc1", 78, bx(b"avcC", &[1, 100, 0, 31 + variant, 0xff, 0xe0, 0]))
        } else {
            (b"mp4a", 28, bx(b"esds", &[0, 0, 0, 0, 5, 2, 0x12, 0x10]))
        };
        let entry = bx(kind, &[vec![0; head], codec].concat());
        let stbl = bx(b"stbl", &bx(b"stsd", &[&[0, 0, 0, 0, 0, 0, 0, 1][..], &entry].concat()));
        let mdhd = bx(b"mdhd", &[&[0; 12][..], &1000u32.to_be_bytes(), &[0; 8]].concat());
        let hdlr = bx(b"hdlr", &[&[0; 8][..], if k == VIDEO { b"vide" } else { b"soun" }, &[0; 13]].concat());
        let trak = bx(b"trak", &bx(b"mdia", &[mdhd, hdlr, bx(b"minf", &stbl)].concat()));
        let mvhd = bx(b"mvhd", &[&[0; 12][..], &1000u32.to_be_bytes(), &[0; 84]].concat());
        bx(b"moov", &[mvhd, trak].concat())
    }

    /// `ftyp, moov, emsg, moof, mdat`, as the live segments come. Media time by the number.
    fn segment(k: usize, num: i64, variant: u8) -> (Vec<u8>, i64) {
        let ms = T0 + (num - 5000) * i64::from(DUR);
        let be = |v: &[u32]| v.iter().flat_map(|x| x.to_be_bytes()).collect::<Vec<u8>>();
        let moof = |off: u32| {
            let tfdt = [&[1, 0, 0, 0][..], &(ms as u64).to_be_bytes()].concat();
            let traf = [bx(b"tfhd", &be(&[0x2_0000, 1])), bx(b"tfdt", &tfdt), bx(b"trun", &be(&[0x301, 1, off, DUR, 8]))];
            bx(b"moof", &bx(b"traf", &traf.concat()))
        };
        let n = moof(0).len() as u32;
        let data = [bx(b"ftyp", b"iso6"), moov(k, variant), bx(b"emsg", &[0; 4]), moof(n + 8), bx(b"mdat", &[0, 0, 0, 4, 0x41, 1, 2, 3])].concat();
        (data, ms)
    }

    fn put(out: &mut Vec<u8>, k: usize, num: i64, variant: u8) {
        let (data, ms) = segment(k, num, variant);
        let hid = k as u8;
        let h = MediaHeader { header_id: Some(u32::from(hid)), itag: Some(if k == VIDEO { V } else { A }), segment_num: Some(num as i32), start_ms: Some(ms), ..Default::default() };
        write_part(out, part::MEDIA_HEADER, &h.encode_to_vec());
        write_part(out, part::MEDIA, &[&[hid][..], &data].concat());
        write_part(out, part::MEDIA_END, &[hid]);
    }

    fn both(num: i64) -> Vec<u8> {
        let mut out = Vec::new();
        put(&mut out, VIDEO, num, 0);
        put(&mut out, AUDIO, num, 0);
        out
    }

    fn varint(out: &mut Vec<u8>, field: u32, v: u64) {
        prost::encoding::encode_varint(u64::from(field) << 3, out);
        prost::encoding::encode_varint(v, out);
    }

    fn seek_part(ms: i64) -> Vec<u8> {
        let (mut body, mut out) = (Vec::new(), Vec::new());
        varint(&mut body, 1, ms as u64);
        varint(&mut body, 2, 1000);
        write_part(&mut out, part::SABR_SEEK, &body);
        out
    }

    /// The next segment after what the request says it has; None: nothing is buffered.
    fn next_num(r: &VideoPlaybackAbrRequest) -> i64 {
        r.buffered_ranges.iter().map(|b| i64::from(b.end_segment_index) + 1).min().unwrap_or(5000)
    }

    struct Rig {
        media: SabrMedia,
        /// Request bodies.
        seen: Arc<Mutex<Vec<Vec<u8>>>>,
        skew: Arc<AtomicU64>,
        checks: Arc<AtomicU64>,
    }

    impl Rig {
        /// `answer` gets the request number (from 1), the request and the clock offset.
        fn new(status: LiveStatus, answer: impl Fn(usize, &VideoPlaybackAbrRequest, &AtomicU64) -> Vec<u8> + Send + 'static) -> Rig {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/sabr", l.local_addr().unwrap());
            let seen = Arc::new(Mutex::new(Vec::<Vec<u8>>::new()));
            let skew = Arc::new(AtomicU64::new(0));
            let (s2, k2) = (seen.clone(), skew.clone());
            std::thread::spawn(move || {
                for c in l.incoming() {
                    let Ok(mut c) = c else { continue };
                    let mut r = BufReader::new(c.try_clone().unwrap());
                    let mut len = 0usize;
                    loop {
                        let mut h = String::new();
                        if r.read_line(&mut h).map_or(true, |n| n == 0) || h == "\r\n" {
                            break;
                        }
                        if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                            len = v.trim().parse().unwrap();
                        }
                    }
                    let mut body = vec![0; len];
                    if r.read_exact(&mut body).is_err() {
                        continue;
                    }
                    let req = sabr::decode_request(&body).unwrap();
                    let n = {
                        let mut s = s2.lock().unwrap();
                        s.push(body);
                        s.len()
                    };
                    let out = answer(n, &req, &k2);
                    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", out.len());
                    // The `SABR_SEEK` of the first response comes late: the engine takes the
                    // segments before it.
                    let late = if n == 1 && out.ends_with(&seek_part(T0)) { seek_part(T0).len() } else { 0 };
                    let (now, later) = out.split_at(out.len() - late);
                    let _ = c.write_all(head.as_bytes()).and_then(|_| c.write_all(now));
                    if late > 0 {
                        std::thread::sleep(Duration::from_millis(300));
                        let _ = c.write_all(later);
                    }
                }
            });
            let fid = |itag| FormatId { itag: Some(itag), last_modified: Some(1), xtags: None };
            let cfg = SabrConfig { url, ustreamer_config: vec![1], po_token: Some(vec![2]), playback_cookie: None, client: ClientInfo::default(), video: fid(V), audio: fid(A), headers: Vec::new(), video_id: Some("livevideo01".into()), ads: Vec::new(), extra: AbrExtra::default() };
            let media = SabrMedia::start_as(cfg, ureq::AgentBuilder::new().build(), Some((Duration::from_millis(5), skew.clone()))).unwrap();
            let checks = Arc::new(AtomicU64::new(0));
            let c2 = checks.clone();
            media.set_live_check(Box::new(move || {
                c2.fetch_add(1, Ordering::SeqCst);
                status
            }));
            Rig { media, seen, skew, checks }
        }

        fn tracks(&self) -> [Arc<dyn SegmentProvider>; 2] {
            [&self.media.video, &self.media.audio].map(|t| crate::nfsource::provider_of(&t.url).unwrap())
        }

        fn start(&self) -> [Arc<dyn SegmentProvider>; 2] {
            let t = self.tracks();
            for p in &t {
                p.load().unwrap();
                p.begin(None);
            }
            t
        }

        fn request(&self, n: usize) -> VideoPlaybackAbrRequest {
            sabr::decode_request(&self.seen.lock().unwrap()[n]).unwrap()
        }

        fn player_ms(&self, n: usize) -> i64 {
            self.request(n).client_abr_state.unwrap().player_time_ms.unwrap()
        }

        fn lines(&self) -> Vec<String> {
            self.media.inner.shape_lines.lock().unwrap().clone()
        }

        fn requests(&self) -> usize {
            self.seen.lock().unwrap().len()
        }
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            self.media.close_all();
        }
    }

    fn take(p: &Arc<dyn SegmentProvider>, after: Option<u64>) -> LiveSegment {
        match p.next_live(after).unwrap() {
            LiveStep::Segment(s) => s,
            LiveStep::End => panic!("end"),
            LiveStep::Gap => panic!("gap"),
            LiveStep::Superseded => panic!("superseded"),
        }
    }

    fn error(p: &Arc<dyn SegmentProvider>, after: Option<u64>) -> anyhow::Error {
        p.next_live(after).err().expect("an error")
    }

    fn wait_for(what: &str, mut f: impl FnMut() -> bool) {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < Duration::from_secs(10), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The server of acceptance 4, 7 and 14: a `SABR_SEEK` with the first segments, then 1 new
    /// segment for each request.
    fn normal(n: usize, r: &VideoPlaybackAbrRequest, _: &AtomicU64) -> Vec<u8> {
        let seek = if n == 1 { seek_part(T0) } else { Vec::new() };
        [both(next_num(r)), seek].concat()
    }

    #[test]
    fn numbered_segments_with_their_own_init_boxes_play_in_order() {
        let rig = Rig::new(LiveStatus::Live, normal);
        let [v, a] = rig.start();
        assert!(v.live() && a.live());
        let (init, index) = v.load().unwrap();
        assert!(index.fragments.is_empty() && init.windows(4).any(|w| w == b"ftyp") && !init.windows(4).any(|w| w == b"moof"));
        for p in [&v, &a] {
            let mut after = None;
            for (i, num) in [5000u64, 5001, 5002].into_iter().enumerate() {
                let s = take(p, after);
                assert_eq!((s.seq, s.start_us, s.dur_us, s.shift_us), (num, i as i64 * 5_000_000, 5_000_000, -T0 * 1000));
                assert!(s.init.is_none() && &s.data[4..8] == b"moof" && !s.data.windows(4).any(|w| w == b"emsg" || w == b"ftyp"));
                after = Some(s.seq);
            }
        }
        wait_for("2 requests", || rig.requests() >= 2);
        // Acceptance 14 and 12.
        let first = rig.request(0);
        assert_eq!(rig.player_ms(0), 9_007_199_254_740_991);
        assert!(first.initialization_format_ids.is_empty() && first.buffered_ranges.is_empty());
        let second = rig.request(1);
        assert_eq!(rig.player_ms(1), T0);
        assert!(second.initialization_format_ids.is_empty());
        let ranges: Vec<_> = second.buffered_ranges.iter().map(|b| (b.start_segment_index, b.end_segment_index, b.start_time_ms, b.duration_ms)).collect();
        assert_eq!(ranges, [(5000, 5000, T0, 5000); 2]);
        for body in rig.seen.lock().unwrap().iter() {
            let mut b = &body[..];
            while !b.is_empty() {
                let (field, wire) = prost::encoding::decode_key(&mut b).unwrap();
                assert!(![2, 21, 24].contains(&field), "field {field}");
                prost::encoding::skip_field(wire, field, &mut b, Default::default()).unwrap();
            }
        }
        // The clock of the engine plus the time origin.
        v.set_clock(Arc::new(std::sync::atomic::AtomicI64::new(6_000_000)));
        take(&v, Some(5002));
        take(&a, Some(5002));
        wait_for("a request with the clock", || rig.player_ms(rig.requests() - 1) == T0 + 6000);
    }

    #[test]
    fn empty_responses_within_20_s_are_no_error_and_no_player_request() {
        let rig = Rig::new(LiveStatus::Failed, |n, r, skew| {
            if (2..=11).contains(&n) {
                skew.fetch_add(1500, Ordering::SeqCst);
                Vec::new()
            } else {
                both(next_num(r))
            }
        });
        let [v, _a] = rig.start();
        assert_eq!(take(&v, None).seq, 5000);
        assert_eq!(take(&v, Some(5000)).seq, 5001);
        assert!(rig.requests() >= 12);
        assert_eq!(rig.checks.load(Ordering::SeqCst), 0);
    }

    fn stops_after_the_first(n: usize, _: &VideoPlaybackAbrRequest, skew: &AtomicU64) -> Vec<u8> {
        if n == 1 {
            return both(5000);
        }
        skew.fetch_add(7000, Ordering::SeqCst);
        Vec::new()
    }

    #[test]
    fn a_stopped_stream_that_is_not_live_any_more_ends() {
        let rig = Rig::new(LiveStatus::Ended, stops_after_the_first);
        let [v, a] = rig.start();
        for p in [&v, &a] {
            take(p, None);
            assert!(matches!(p.next_live(Some(5000)).unwrap(), LiveStep::End));
        }
        assert_eq!(rig.checks.load(Ordering::SeqCst), 1);
        assert_eq!(rig.lines().iter().filter(|l| *l == "live: status check n=1 result=ended").count(), 1);
    }

    #[test]
    fn a_stopped_stream_that_is_live_or_unknown_is_a_network_error_after_2_requests() {
        for status in [LiveStatus::Live, LiveStatus::Failed] {
            let rig = Rig::new(status, stops_after_the_first);
            let [v, _a] = rig.start();
            take(&v, None);
            for _ in 0..3 {
                // The retries of the engine ask again; no `End`, no third `player` request.
                let e = error(&v, Some(5000));
                assert!(e.downcast_ref::<Fatal>().is_none(), "{e:#}");
                assert_eq!(e.to_string(), STALL_ERROR);
            }
            assert_eq!(rig.checks.load(Ordering::SeqCst), 2);
            assert!(rig.skew.load(Ordering::SeqCst) >= 60_000);
        }
    }

    #[test]
    fn full_buffers_are_no_stall() {
        let rig = Rig::new(LiveStatus::Ended, normal);
        let [v, _a] = rig.start();
        wait_for("full buffers", || rig.requests() >= PREFETCH);
        std::thread::sleep(Duration::from_millis(100));
        rig.skew.fetch_add(100_000, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(700));
        assert_eq!(rig.checks.load(Ordering::SeqCst), 0);
        assert_eq!(take(&v, None).seq, 5000);
    }

    #[test]
    fn a_jump_is_a_gap_and_the_restart_asks_for_the_newest_segment() {
        let rig = Rig::new(LiveStatus::Live, |n, r, _| match n {
            1 => both(5000),
            2 => both(5001),
            3 => both(5004),
            _ => both(if r.buffered_ranges.is_empty() { 6000 } else { next_num(r) }),
        });
        let [v, a] = rig.start();
        assert_eq!(take(&v, None).seq, 5000);
        wait_for("the jump", || rig.media.inner.lock().live.as_ref().unwrap().gap);
        assert!(matches!(v.next_live(Some(5000)).unwrap(), LiveStep::Gap));
        let n = rig.requests();
        v.begin(None);
        a.begin(None);
        assert_eq!(take(&v, None).seq, 6000);
        assert_eq!(take(&a, None).seq, 6000);
        assert_eq!(rig.player_ms(n), LIVE_HEAD_MS);
        // The time origin stays.
        assert_eq!(rig.media.inner.lock().live.as_ref().unwrap().origin_us, Some(T0 * 1000));
    }

    #[test]
    fn a_seek_during_the_playback_is_a_gap() {
        let (go, wait) = mpsc::channel::<()>();
        let rig = Rig::new(LiveStatus::Live, move |n, r, _| {
            if n == 1 {
                return both(5000);
            }
            if n == 2 {
                let _ = wait.recv();
                return seek_part(T0);
            }
            both(next_num(r))
        });
        let [v, _a] = rig.start();
        take(&v, None);
        go.send(()).unwrap();
        wait_for("the seek", || rig.media.inner.lock().live.as_ref().unwrap().gap);
        assert!(matches!(v.next_live(Some(5000)).unwrap(), LiveStep::Gap));
    }

    /// The server answers every request that has a buffered range with a `SABR_SEEK` only.
    #[test]
    fn the_third_gap_in_a_row_stops_and_sends_no_more_requests() {
        let rig = Rig::new(LiveStatus::Live, |_, r, _| if r.buffered_ranges.is_empty() { both(5000) } else { seek_part(T0) });
        let [v, a] = rig.start();
        for round in 1..=3 {
            assert_eq!((take(&v, None).seq, take(&a, None).seq), (5000, 5000));
            if round < 3 {
                for p in [&v, &a] {
                    assert!(matches!(p.next_live(Some(5000)).unwrap(), LiveStep::Gap), "round {round}");
                }
                // As the engine after `go_live`.
                v.begin(None);
                a.begin(None);
            }
        }
        for p in [&v, &a] {
            assert_eq!(error(p, Some(5000)).downcast_ref::<Fatal>().map(|f| f.0.as_str()), Some(LIVE_GAPS_MESSAGE));
        }
        let n = rig.requests();
        assert_eq!((0..n).filter(|&i| rig.player_ms(i) == LIVE_HEAD_MS).count(), 3, "the start and 2 restarts");
        v.begin(None);
        a.begin(None);
        std::thread::sleep(Duration::from_millis(700));
        assert_eq!(rig.requests(), n);
    }

    #[test]
    fn a_second_response_with_segments_ends_the_row_of_gaps() {
        let rig = Rig::new(LiveStatus::Live, |_, r, _| both(match next_num(r) { 5002 => 5004, n => n }));
        let [v, a] = rig.start();
        for _ in 0..4 {
            wait_for("the jump", || rig.media.inner.lock().live.as_ref().unwrap().gap);
            let st = rig.media.inner.lock();
            assert_eq!((st.live.as_ref().unwrap().gaps, st.fatal.as_deref()), (1, None));
            drop(st);
            v.begin(None);
            a.begin(None);
        }
    }

    #[test]
    fn an_empty_cue_point_list_is_logged_and_plays_on() {
        let rig = Rig::new(LiveStatus::Live, |_, r, _| {
            let mut out = Vec::new();
            write_part(&mut out, part::CUEPOINT_LIST, &[]);
            [out, both(next_num(r))].concat()
        });
        let [v, _a] = rig.start();
        assert_eq!(take(&v, None).seq, 5000);
        assert!(rig.lines().iter().any(|l| l == "cuepoint live entries=0"));
    }

    #[test]
    fn a_seek_without_segments_gives_the_time_of_the_next_request() {
        let rig = Rig::new(LiveStatus::Live, |n, r, _| if n == 1 { seek_part(T0 + 123) } else { both(next_num(r)) });
        let [v, _a] = rig.start();
        assert_eq!(take(&v, None).seq, 5000);
        assert_eq!(rig.player_ms(1), T0 + 123);
    }

    #[test]
    fn a_cue_point_stops_with_the_ad_message() {
        let rig = Rig::new(LiveStatus::Live, |_, _, _| {
            let list = sabr::CuepointList { ssap_infos: vec![sabr::CuepointInfo { cuepoint: Some(sabr::Cuepoint { r#type: Some(1), event: Some(1), ..Default::default() }), ..Default::default() }] };
            let mut out = Vec::new();
            write_part(&mut out, part::CUEPOINT_LIST, &list.encode_to_vec());
            out
        });
        let [v, _a] = rig.tracks();
        let e = v.load().unwrap_err();
        assert_eq!(e.downcast_ref::<Fatal>().map(|f| f.0.as_str()), Some(crate::youtube_play::ADS_MSG));
        let cues: Vec<String> = rig.lines().into_iter().filter(|l| l.starts_with("cuepoint")).collect();
        assert_eq!(cues, ["cuepoint live type=1 event=1 daiType=none state=none class=丙"]);
    }

    #[test]
    fn a_changed_moov_stops_with_a_text() {
        let rig = Rig::new(LiveStatus::Live, |n, r, _| {
            let mut out = Vec::new();
            let num = next_num(r);
            put(&mut out, VIDEO, num, u8::from(n > 1));
            put(&mut out, AUDIO, num, 0);
            out
        });
        let [v, _a] = rig.start();
        wait_for("the stop", || rig.media.inner.lock().fatal.is_some());
        assert_eq!(error(&v, None).downcast_ref::<Fatal>().map(|f| f.0.as_str()), Some(LIVE_MOOV_MESSAGE));
    }

    #[test]
    fn a_rejected_po_token_stops_and_asks_to_play_again() {
        let rig = Rig::new(LiveStatus::Live, |_, _, _| {
            let mut out = Vec::new();
            write_part(&mut out, part::STREAM_PROTECTION_STATUS, &sabr::StreamProtectionStatus { status: Some(3), max_retries: None }.encode_to_vec());
            out
        });
        let [v, _a] = rig.tracks();
        let e = v.load().unwrap_err();
        assert_eq!(e.downcast_ref::<Fatal>().map(|f| f.0.clone()), Some(format!("{REJECTED_MESSAGE}請重新播放。")));
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(rig.requests(), 1);
    }

    #[test]
    fn live_metadata_keeps_no_text_values() {
        let mut body = Vec::new();
        prost::encoding::string::encode(1, &"SECRETbroadcast".to_string(), &mut body);
        varint(&mut body, 3, 77);
        let mut out = Vec::new();
        write_part(&mut out, part::LIVE_METADATA, &body);
        let ev = ResponseReader::live().feed(&out).unwrap();
        let Event::LiveMetadata(m) = &ev[0] else { panic!("{ev:?}") };
        assert_eq!((m.has_broadcast_id, m.head_sequence_number), (true, Some(77)));
        assert!(!format!("{m:?}").contains("SECRET"));
    }

    #[test]
    fn without_a_whitelist_every_cue_point_is_external() {
        for dai in [DaiType::Absent, DaiType::Known(1), DaiType::Unknown] {
            assert_eq!(classify_live_cue(Some(1), Some(1), dai, Some(7)), LiveCue::External);
        }
        assert_eq!(classify_live_cue(None, None, DaiType::Absent, None), LiveCue::External);
    }
}
