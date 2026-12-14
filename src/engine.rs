//! Playback engine: download, CDM thread, audio decode, frame queue, audio clock. No GUI dependency.
//!
//! Threads:
//! - download x2 (video, audio): fMP4 -> fragments -> `sync_channel(FRAG_CHAN)` each.
//! - CDM: the only `Cdm` (one license). Video goes through `DecryptAndDecodeFrame`, audio
//!   through `Decrypt`. Audio goes first while the PCM queue holds less than 0.5 s.
//!   Frames -> `sync_channel(FRAME_CHAN)` -> `View`. Decrypted AAC -> audio decode thread.
//! - audio decode: AAC -> `Pcm::push` (blocks at 1 s of PCM: back-pressure).
//!
//! The GUI owns the `View` and calls `View::tick` on each repaint. The audio clock is the
//! master clock; without audio the system monotonic clock is used.
//! `View::pause` stops the clock (audio: `Pcm::paused`; monotonic: the paused time is left out).
//! The download and decode threads stop by themselves when their queues are full.
//! `Engine::finish` stops every thread and joins the CDM thread after it dropped the `Cdm`
//! (DEF-EXIT-SEGV). Call it before main returns.

use crate::audio::{AacDecoder, AudioOut, Pcm, OUT_RATE};
use crate::{cdm, mp4, testcontent};
use anyhow::{anyhow, bail, Result};
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Decoded frames in the channel. The CDM thread holds one more (`pending`) and the `View`
/// one more (`next`), so at most 8 decoded frames exist (REQ-PLAY-103).
const FRAME_CHAN: usize = 6;
/// Downloaded fragments waiting for the CDM thread, per stream.
const FRAG_CHAN: usize = 2;
/// Decrypted AAC access units waiting for the audio decoder (about 0.3 s).
const AU_CHAN: usize = 16;
/// The CDM thread serves audio first while less than this much PCM is queued.
const AUDIO_LOW_FRAMES: usize = OUT_RATE as usize / 2;
/// Wait this long after the first frame before the clock starts, so the queues fill.
const PREBUFFER: Duration = Duration::from_millis(500);
/// Start anyway after this long, even if the PCM queue is not half full.
const PREBUFFER_MAX: Duration = Duration::from_secs(3);
/// Errors in the first second of play are start-up, kept out of the sync statistics.
const STARTUP_US: i64 = 1_000_000;
/// A sync check point is printed every 5 s of play, from 5 s.
const CHECKPOINT_US: i64 = 5_000_000;
/// Stop after this many video fragments in a row fail to decode (REQ-PLAY-083).
const FAIL_LIMIT: u32 = 3;
const UNSET: i64 = i64::MIN;
/// Repaint wait returned by `View::tick` while paused: nothing changes until input.
const PAUSED_WAIT: Duration = Duration::from_secs(3600);

pub struct Options {
    /// Stop after this many seconds of play.
    pub limit_secs: f64,
    /// Do not play audio; use the monotonic clock (REQ-PLAY-124).
    pub no_audio: bool,
    /// 1-based video fragment numbers whose first sample fails as a decode error.
    pub inject_decode_err: Vec<u32>,
}

/// Per stream index into the fragment queue counters.
const VIDEO: usize = 0;
const AUDIO: usize = 1;

enum Msg {
    Init(Vec<u8>),
    Frag(Frag),
}

struct Frag {
    /// 1-based fragment number in the stream.
    seq: u32,
    /// moof followed by mdat.
    buf: Vec<u8>,
    moof_end: usize,
}

enum AuMsg {
    Asc(Vec<u8>),
    Au(Vec<u8>),
}

#[derive(Default)]
struct GuiStats {
    shown: u64,
    dropped: u64,
    first: Option<Instant>,
    last: Option<Instant>,
    /// `frame pts - clock` in ms for each shown frame after start-up.
    errs: Vec<f64>,
    startup_max: f64,
    checkpoints: u32,
    checkpoint_max: f64,
    /// Monotonic mode: largest |play time - wall time| at the check points, in s.
    mono_diff_max: f64,
}

struct Shared {
    stop: AtomicBool,
    /// The View found no frame; the CDM thread wakes it on the next send.
    starved: AtomicBool,
    waker: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
    error: Mutex<Option<String>>,
    audio_origin_us: AtomicI64,
    audio_eos: AtomicBool,
    /// Movie duration in µs (mvhd, or mehd for fragmented files); UNSET until the moov is read.
    duration_us: AtomicI64,
    /// Decoded frames alive: CDM `pending` + channel + View `next`.
    frames_q: AtomicI64,
    frames_q_max: AtomicI64,
    /// Fragments in each download channel. The CDM thread receives under this lock,
    /// so the count never exceeds the channel's real length.
    frag_q: [Mutex<i64>; 2],
    frag_q_max: [AtomicI64; 2],
    nonmono: AtomicU64,
    decode_errors: AtomicU64,
    gui: Mutex<GuiStats>,
}

impl Shared {
    fn wake(&self) {
        if let Some(w) = &*self.waker.lock().unwrap() {
            w();
        }
    }
    /// Record the first error (in Chinese, shown to the user) and wake the GUI.
    /// Errors after `stop` are side effects of the shutdown and are ignored.
    fn fail(&self, msg: String) {
        if self.stop.load(Ordering::SeqCst) {
            return;
        }
        eprintln!("[engine] {msg}");
        self.error.lock().unwrap().get_or_insert(msg);
        self.wake();
    }
    fn failed(&self) -> bool {
        self.error.lock().unwrap().is_some()
    }
    /// A frame came out of the decoder (it is in `pending` now).
    fn frame_decoded(&self) {
        let n = self.frames_q.fetch_add(1, Ordering::SeqCst) + 1;
        self.frames_q_max.fetch_max(n, Ordering::Relaxed);
    }
    fn frame_sent(&self) {
        if self.starved.swap(false, Ordering::SeqCst) {
            self.wake();
        }
    }
    fn frag_sent(&self, i: usize) {
        let mut n = self.frag_q[i].lock().unwrap();
        *n += 1;
        self.frag_q_max[i].fetch_max(*n, Ordering::Relaxed);
    }
    fn frag_recv(&self, i: usize, rx: &Receiver<Msg>) -> Result<Msg, TryRecvError> {
        let mut n = self.frag_q[i].lock().unwrap();
        let r = rx.try_recv();
        if r.is_ok() {
            *n -= 1;
        }
        r
    }
}

/// Owner of the playback threads. Keep it in main; give the `View` to the GUI.
pub struct Engine {
    sh: Arc<Shared>,
    /// CDM thread first: it is joined first.
    threads: Vec<(&'static str, JoinHandle<()>)>,
    audio: Option<AudioOut>,
}

impl Engine {
    pub fn start(opts: Options) -> Result<(Engine, View)> {
        let sh = Arc::new(Shared {
            stop: AtomicBool::new(false),
            starved: AtomicBool::new(false),
            waker: Mutex::new(None),
            error: Mutex::new(None),
            audio_origin_us: AtomicI64::new(UNSET),
            audio_eos: AtomicBool::new(false),
            duration_us: AtomicI64::new(UNSET),
            frames_q: AtomicI64::new(0),
            frames_q_max: AtomicI64::new(0),
            frag_q: [Mutex::new(0), Mutex::new(0)],
            frag_q_max: [AtomicI64::new(0), AtomicI64::new(0)],
            nonmono: AtomicU64::new(0),
            decode_errors: AtomicU64::new(0),
            gui: Mutex::new(GuiStats::default()),
        });
        let audio = if opts.no_audio {
            eprintln!("[engine] audio off (NFVIEW_NO_AUDIO); using the monotonic clock");
            None
        } else {
            match AudioOut::open() {
                Ok(a) => {
                    // Silent until the View starts the clock.
                    a.pcm.paused.store(true, Ordering::SeqCst);
                    Some(a)
                }
                Err(e) => {
                    eprintln!("[engine] audio output unavailable ({e:#}); using the monotonic clock");
                    None
                }
            }
        };
        let pcm = audio.as_ref().map(|a| a.pcm.clone());

        let (ftx, frx) = mpsc::sync_channel(FRAME_CHAN);
        let (vtx, vrx) = mpsc::sync_channel(FRAG_CHAN);
        let mut threads = Vec::new();
        let mut downloads = vec![spawn_download("download-video", testcontent::VIDEO_1080P, vtx, sh.clone(), VIDEO)?];
        let (arx, autx) = match &pcm {
            Some(p) => {
                let (atx, arx) = mpsc::sync_channel(FRAG_CHAN);
                downloads.push(spawn_download("download-audio", testcontent::AUDIO_EN, atx, sh.clone(), AUDIO)?);
                let (autx, aurx) = mpsc::sync_channel(AU_CHAN);
                let (p, s) = (p.clone(), sh.clone());
                let h = std::thread::Builder::new().name("audio-decode".into()).spawn(move || {
                    if let Err(e) = audio_decode(aurx, &p, &s) {
                        s.fail(format!("音訊解碼失敗，已停止播放（{e:#}）。請關閉視窗後重新播放。"));
                    }
                })?;
                downloads.push(("audio-decode", h));
                (Some(arx), Some(autx))
            }
            None => (None, None),
        };
        let (s, p, inject) = (sh.clone(), pcm.clone(), opts.inject_decode_err);
        let cdm = std::thread::Builder::new().name("cdm".into()).spawn(move || cdm_main(&s, vrx, ftx, arx, autx, p, inject))?;
        threads.push(("cdm", cdm));
        threads.extend(downloads);

        let view = View {
            sh: sh.clone(),
            rx: frx,
            next: None,
            done: false,
            pcm,
            limit_us: (opts.limit_secs * 1e6) as i64,
            first_seen: None,
            start: None,
            clock_started: false,
            next_cp: CHECKPOINT_US,
            paused: false,
            paused_at: None,
            last_clock: None,
        };
        Ok((Engine { sh, threads, audio }, view))
    }

    /// Stop all threads and join them. The CDM thread is joined first, after it has
    /// dropped the `Cdm`; only then may main return (DEF-EXIT-SEGV).
    pub fn finish(mut self) -> Report {
        self.shutdown();
        let sh = &self.sh;
        let g = sh.gui.lock().unwrap();
        let span = match (g.first, g.last) {
            (Some(a), Some(b)) => (b - a).as_secs_f64(),
            _ => 0.0,
        };
        let mut abs: Vec<f64> = g.errs.iter().map(|e| e.abs()).collect();
        abs.sort_by(f64::total_cmp);
        let p95 = if abs.is_empty() { 0.0 } else { abs[((abs.len() as f64 * 0.95).ceil() as usize).clamp(1, abs.len()) - 1] };
        let pcm = self.audio.as_ref().map(|a| &a.pcm);
        Report {
            shown: g.shown,
            dropped: g.dropped,
            span,
            sync_n: g.errs.len(),
            sync_mean: if g.errs.is_empty() { 0.0 } else { g.errs.iter().sum::<f64>() / g.errs.len() as f64 },
            sync_p95: p95,
            sync_max: abs.last().copied().unwrap_or(0.0),
            startup_max: g.startup_max,
            checkpoints: g.checkpoints,
            checkpoint_max: g.checkpoint_max,
            mono_diff_max: g.mono_diff_max,
            audio: pcm.map(|p| {
                let (lat, src) = p.latency();
                AudioReport { latency_ms: lat * 1000.0, from_cpal: src == Some(true), peak: p.peak(), pcm_max_s: p.queued_max_frames() as f64 / OUT_RATE as f64 }
            }),
            frames_q_max: sh.frames_q_max.load(Ordering::Relaxed),
            frag_q_max: [sh.frag_q_max[VIDEO].load(Ordering::Relaxed), sh.frag_q_max[AUDIO].load(Ordering::Relaxed)],
            nonmono: sh.nonmono.load(Ordering::Relaxed),
            decode_errors: sh.decode_errors.load(Ordering::Relaxed),
            error: sh.error.lock().unwrap().clone(),
        }
    }

    fn shutdown(&mut self) {
        self.sh.stop.store(true, Ordering::SeqCst);
        if let Some(a) = &self.audio {
            a.pcm.stop();
        }
        for (name, h) in self.threads.drain(..) {
            if h.join().is_err() {
                self.sh.error.lock().unwrap().get_or_insert(format!("{name} 執行緒異常結束"));
            }
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub struct AudioReport {
    pub latency_ms: f64,
    pub from_cpal: bool,
    pub peak: f32,
    pub pcm_max_s: f64,
}

pub struct Report {
    pub shown: u64,
    pub dropped: u64,
    pub span: f64,
    pub sync_n: usize,
    pub sync_mean: f64,
    pub sync_p95: f64,
    pub sync_max: f64,
    pub startup_max: f64,
    pub checkpoints: u32,
    pub checkpoint_max: f64,
    pub mono_diff_max: f64,
    /// None = monotonic clock.
    pub audio: Option<AudioReport>,
    pub frames_q_max: i64,
    pub frag_q_max: [i64; 2],
    pub nonmono: u64,
    pub decode_errors: u64,
    /// Message shown to the user when playback stopped on an error.
    pub error: Option<String>,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let fps = if self.span > 0.0 { (self.shown.saturating_sub(1)) as f64 / self.span } else { 0.0 };
        let total = self.shown + self.dropped;
        let pct = if total > 0 { self.dropped as f64 * 100.0 / total as f64 } else { 0.0 };
        writeln!(f, "frames: shown={} dropped={} ({pct:.2}%) span={:.2}s avg_fps={fps:.2}", self.shown, self.dropped, self.span)?;
        writeln!(
            f,
            "sync (pts - clock, after 1 s): n={} mean={:+.1}ms p95|err|={:.1}ms max|err|={:.1}ms; startup max|err|={:.1}ms; checkpoints={} max|err|={:.1}ms",
            self.sync_n, self.sync_mean, self.sync_p95, self.sync_max, self.startup_max, self.checkpoints, self.checkpoint_max
        )?;
        match &self.audio {
            Some(a) => {
                let how = if a.from_cpal { "cpal timestamp" } else { "not available, 0" };
                writeln!(f, "clock: audio; output latency={:.1}ms ({how})", a.latency_ms)?;
                writeln!(f, "audio: peak sent to device={:.3} (limited to 1.0)", a.peak)?;
            }
            None => writeln!(f, "clock: monotonic (no audio); max|play - wall| at checkpoints={:.3}s", self.mono_diff_max)?,
        }
        let pcm = self.audio.as_ref().map_or("n/a".into(), |a| format!("{:.3}s", a.pcm_max_s));
        writeln!(
            f,
            "queues max: frames={}/8 video_frag={}/2 audio_frag={}/2 pcm={pcm}/1s",
            self.frames_q_max, self.frag_q_max[VIDEO], self.frag_q_max[AUDIO]
        )?;
        writeln!(f, "cdm: nonmono={} decode_errors={}", self.nonmono, self.decode_errors)
    }
}

/// What the GUI does after a tick.
pub struct Tick {
    /// Upload this frame.
    pub frame: Option<cdm::VideoFrame>,
    /// Repaint after this delay. `None`: playback is over (end, limit or error).
    pub wait: Option<Duration>,
}

/// GUI side: picks the frame for the clock. Holds only the next frame.
pub struct View {
    sh: Arc<Shared>,
    rx: Receiver<cdm::VideoFrame>,
    next: Option<cdm::VideoFrame>,
    /// The CDM thread finished video (channel disconnected).
    done: bool,
    /// None = monotonic clock.
    pcm: Option<Arc<Pcm>>,
    limit_us: i64,
    first_seen: Option<Instant>,
    /// (wall time at start, pts of play time 0 in µs)
    start: Option<(Instant, i64)>,
    clock_started: bool,
    next_cp: i64,
    /// Paused by the user (`View::pause`).
    paused: bool,
    /// Monotonic clock: when the pause began (the paused time is left out of the clock).
    paused_at: Option<Instant>,
    /// Last clock value from `tick`, in µs on the pts scale.
    last_clock: Option<i64>,
}

impl View {
    /// Called (from any thread) when a frame arrives after the View found none.
    pub fn set_waker(&self, f: impl Fn() + Send + Sync + 'static) {
        *self.sh.waker.lock().unwrap() = Some(Box::new(f));
    }

    /// Message for the user when playback stopped on an error.
    pub fn error(&self) -> Option<String> {
        self.sh.error.lock().unwrap().clone()
    }

    /// Pause or resume. Audio: the callback outputs silence and `played` stops, so the
    /// clock stops. Monotonic clock: the paused time is left out. Takes effect at once;
    /// the next `tick` shows no newer frame while paused.
    pub fn pause(&mut self, on: bool) {
        if on == self.paused {
            return;
        }
        self.paused = on;
        let now = Instant::now();
        match &self.pcm {
            // Before the clock starts, `tick` sets `paused` from `self.paused`.
            Some(p) => {
                if self.start.is_some() {
                    p.paused.store(on, Ordering::SeqCst);
                }
            }
            None => {
                if on {
                    self.paused_at = Some(now);
                } else if let (Some(at), Some((t0, p0))) = (self.paused_at.take(), self.start) {
                    self.start = Some((t0 + (now - at), p0));
                }
            }
        }
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Output volume, 0.0 to 1.0. Only scales the samples; the clock does not change.
    pub fn set_volume(&self, v: f32) {
        if let Some(p) = &self.pcm {
            *p.volume.lock().unwrap() = v.clamp(0.0, 1.0);
        }
    }

    /// Whether audio is played (false: monotonic clock, no audio).
    pub fn has_audio(&self) -> bool {
        self.pcm.is_some()
    }

    /// Current media time in seconds (pts scale, the same scale as subtitle cue times).
    /// None before the clock starts.
    pub fn position(&self) -> Option<f64> {
        self.last_clock.map(|c| c as f64 / 1e6)
    }

    /// Movie duration in seconds, once the video moov has been read.
    pub fn duration(&self) -> Option<f64> {
        let d = self.sh.duration_us.load(Ordering::Relaxed);
        (d != UNSET).then(|| d as f64 / 1e6)
    }

    fn refill(&mut self) {
        if self.next.is_none() {
            match self.rx.try_recv() {
                Ok(f) => self.next = Some(f),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.done = true,
            }
        }
    }

    fn take_next(&mut self) -> Option<cdm::VideoFrame> {
        let f = self.next.take();
        if f.is_some() {
            self.sh.frames_q.fetch_sub(1, Ordering::SeqCst);
        }
        f
    }

    /// No frame queued: ask the CDM thread to wake us on its next send, then re-check
    /// so a frame sent in between is not missed. 100 ms fallback.
    fn starve(&mut self) -> Duration {
        self.sh.starved.store(true, Ordering::SeqCst);
        self.refill();
        if self.next.is_some() {
            self.sh.starved.store(false, Ordering::SeqCst);
            Duration::ZERO
        } else {
            Duration::from_millis(100)
        }
    }

    /// Clock in µs on the pts scale. None while the audio output has not started.
    fn clock(&mut self, now: Instant) -> Option<i64> {
        let (t0, p0) = self.start?;
        match &self.pcm {
            Some(p) if p.played_frames() == 0 => None,
            Some(p) => {
                if !self.clock_started {
                    let (lat, src) = p.latency();
                    match src {
                        Some(true) => eprintln!("[engine] output latency {:.1} ms (cpal timestamp)", lat * 1000.0),
                        _ => eprintln!("[engine] WARNING: cpal timestamp not available; output latency taken as 0"),
                    }
                }
                self.clock_started = true;
                Some(p0 + (p.clock() * 1e6) as i64)
            }
            None => Some(p0 + (self.paused_at.unwrap_or(now) - t0).as_micros() as i64),
        }
    }

    pub fn tick(&mut self) -> Tick {
        let now = Instant::now();
        let over = Tick { frame: None, wait: None };
        if self.sh.failed() {
            if let Some(p) = &self.pcm {
                p.paused.store(true, Ordering::SeqCst);
            }
            return over;
        }
        self.refill();
        if self.start.is_none() {
            let Some(f) = &self.next else {
                return if self.done { over } else { Tick { frame: None, wait: Some(self.starve()) } };
            };
            let first = *self.first_seen.get_or_insert(now);
            let waited = now - first;
            let audio_ready = self.pcm.as_ref().is_none_or(|p| {
                p.queued_frames() >= AUDIO_LOW_FRAMES || self.sh.audio_eos.load(Ordering::SeqCst)
            });
            if !self.done && (waited < PREBUFFER || (!audio_ready && waited < PREBUFFER_MAX)) {
                return Tick { frame: None, wait: Some(Duration::from_millis(10)) };
            }
            // Play time 0 is the first audio sample (decision 3); the first frame without audio.
            let origin = self.sh.audio_origin_us.load(Ordering::SeqCst);
            let p0 = match &self.pcm {
                Some(p) => {
                    p.paused.store(self.paused, Ordering::SeqCst);
                    if origin == UNSET { f.ts } else { origin }
                }
                None => f.ts,
            };
            self.start = Some((now, p0));
            if self.pcm.is_none() && self.paused {
                self.paused_at = Some(now);
            }
        }
        let (t0, p0) = self.start.unwrap();

        let Some(clock) = self.clock(now) else {
            // Audio output has not started: show the first frame and wait.
            let shown = self.sh.gui.lock().unwrap().shown;
            let frame = if shown == 0 { self.take_next() } else { None };
            if frame.is_some() {
                let mut g = self.sh.gui.lock().unwrap();
                g.shown += 1;
                g.first = Some(now);
                g.last = Some(now);
            }
            // Paused before the first audio callback: `played` stays 0 until resume, so
            // polling would only repaint for nothing (decision 9).
            let wait = if self.paused { PAUSED_WAIT } else { Duration::from_millis(5) };
            return Tick { frame, wait: Some(wait) };
        };

        // Newest due frame; older due frames are dropped.
        let mut show: Option<cdm::VideoFrame> = None;
        loop {
            self.refill();
            match &self.next {
                Some(f) if f.ts <= clock => {
                    let f = self.take_next();
                    if show.replace(f.unwrap()).is_some() {
                        self.sh.gui.lock().unwrap().dropped += 1;
                    }
                }
                _ => break,
            }
        }
        self.last_clock = Some(clock);
        if let Some(f) = &show {
            let wall = self.paused_at.unwrap_or(now) - t0;
            self.record(f.ts, clock, p0, wall, now);
        }

        let play = clock - p0;
        if play >= self.limit_us || (self.done && self.next.is_none()) {
            return Tick { frame: show, wait: None };
        }
        if self.paused {
            return Tick { frame: show, wait: Some(PAUSED_WAIT) };
        }
        let wait = match &self.next {
            Some(f) => Duration::from_micros(((f.ts - clock).max(0) as u64).min((self.limit_us - play) as u64)),
            None => self.starve(),
        };
        Tick { frame: show, wait: Some(wait) }
    }

    fn record(&mut self, ts: i64, clock: i64, p0: i64, wall: Duration, now: Instant) {
        let mut g = self.sh.gui.lock().unwrap();
        g.shown += 1;
        g.first.get_or_insert(now);
        g.last = Some(now);
        let err = (ts - clock) as f64 / 1000.0;
        let play = clock - p0;
        if play < STARTUP_US {
            g.startup_max = g.startup_max.max(err.abs());
        } else {
            g.errs.push(err);
        }
        if play >= self.next_cp {
            while play >= self.next_cp {
                self.next_cp += CHECKPOINT_US;
            }
            g.checkpoints += 1;
            g.checkpoint_max = g.checkpoint_max.max(err.abs());
            let t = play as f64 / 1e6;
            if self.pcm.is_some() {
                println!("sync t={t:.1}s pts-clock={err:+.1}ms");
            } else {
                let (shown_play, wall) = ((ts - p0) as f64 / 1e6, wall.as_secs_f64());
                let diff = shown_play - wall;
                g.mono_diff_max = g.mono_diff_max.max(diff.abs());
                println!("mono t={t:.1}s play={shown_play:.3}s wall={wall:.3}s diff={diff:+.3}s pts-clock={err:+.1}ms");
            }
        }
    }
}

fn spawn_download(name: &'static str, url: &'static str, tx: SyncSender<Msg>, sh: Arc<Shared>, idx: usize) -> Result<(&'static str, JoinHandle<()>)> {
    let h = std::thread::Builder::new().name(name.into()).spawn(move || {
        if let Err(e) = download(url, tx, &sh, idx) {
            sh.fail(format!("下載失敗，已停止播放（{name}: {e:#}）。請檢查網路後重新播放。"));
        }
    })?;
    Ok((name, h))
}

/// Split a fMP4 stream into moov and moof+mdat fragments.
fn download(url: &str, tx: SyncSender<Msg>, sh: &Shared, idx: usize) -> Result<()> {
    // Read timeout: a stalled network must not block join() after the window closes.
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(10))
        .build();
    let mut r = std::io::BufReader::with_capacity(1 << 16, agent.get(url).call()?.into_reader());
    let mut seq = 0;
    while let Some(mut b) = mp4::read_box(&mut r)? {
        if sh.stop.load(Ordering::SeqCst) {
            return Ok(());
        }
        let msg = match &b[4..8] {
            b"moov" => Msg::Init(b),
            b"moof" => {
                let moof_end = b.len();
                let mdat = mp4::read_box(&mut r)?.ok_or_else(|| anyhow!("moof without mdat"))?;
                b.extend_from_slice(&mdat);
                seq += 1;
                Msg::Frag(Frag { seq, buf: b, moof_end })
            }
            _ => continue,
        };
        if tx.send(msg).is_err() {
            return Ok(()); // CDM thread has left.
        }
        sh.frag_sent(idx);
    }
    Ok(())
}

fn audio_decode(rx: Receiver<AuMsg>, pcm: &Pcm, sh: &Shared) -> Result<()> {
    let mut dec: Option<AacDecoder> = None;
    let mut out = Vec::new();
    for m in rx {
        if sh.stop.load(Ordering::SeqCst) {
            return Ok(());
        }
        match m {
            AuMsg::Asc(asc) => dec = Some(AacDecoder::new(&asc)?),
            AuMsg::Au(au) => {
                out.clear();
                dec.as_mut().ok_or_else(|| anyhow!("audio sample before moov"))?.decode(Some(&au), &mut out)?;
                pcm.push(&out);
            }
        }
    }
    if let Some(d) = dec.as_mut() {
        out.clear();
        d.decode(None, &mut out)?;
        pcm.push(&out);
    }
    sh.audio_eos.store(true, Ordering::SeqCst);
    Ok(())
}

/// CDM thread. The whole CDM lives here (CDM objects do not cross threads).
fn cdm_main(
    sh: &Shared,
    vrx: Receiver<Msg>,
    ftx: SyncSender<cdm::VideoFrame>,
    arx: Option<Receiver<Msg>>,
    autx: Option<SyncSender<AuMsg>>,
    pcm: Option<Arc<Pcm>>,
    inject: Vec<u32>,
) {
    let mut c = match cdm::Cdm::load(crate::DEFAULT_CDM, &crate::storage_dir()) {
        Ok(c) => c,
        Err(e) => return sh.fail(format!("無法載入 CDM，已停止播放（{e:#}）。請確認已安裝 Chrome。")),
    };
    let mut v = VideoTrack { rx: vrx, tx: Some(ftx), info: None, cur: None, pending: None, flushing: false, done: false, inject, fails_in_row: 0, last_ts: None };
    let mut a = match (arx, autx) {
        (Some(rx), Some(tx)) => Some(AudioTrack { rx, tx: Some(tx), timescale: 0, crypto: None, cur: None, pending: None, done: false, plain: Vec::new() }),
        _ => None,
    };
    let r = cdm_loop(&mut c, sh, &mut v, &mut a, pcm.as_deref());
    // Report before the Cdm is destroyed, so the cause is on stderr even if destroy crashes.
    if let Err(e) = r {
        sh.fail(format!("解密或解碼失敗，已停止播放（{e:#}）。請關閉視窗後重新播放。"));
    }
    // Close the channels first so the GUI and the audio decoder see the end.
    drop(v);
    drop(a);
    sh.wake();
    drop(c);
}

fn cdm_loop(c: &mut cdm::Cdm, sh: &Shared, v: &mut VideoTrack, a: &mut Option<AudioTrack>, pcm: Option<&Pcm>) -> Result<()> {
    testcontent::license(c)?;
    loop {
        if sh.stop.load(Ordering::SeqCst) || sh.failed() {
            return Ok(());
        }
        let audio_low = pcm.is_some_and(|p| p.queued_frames() < AUDIO_LOW_FRAMES);
        let mut progressed = false;
        for audio in [audio_low, !audio_low] {
            progressed = if audio { audio_step(a, c, sh)? } else { v.step(c, sh)? };
            if progressed {
                break;
            }
        }
        if v.done && a.as_ref().is_none_or(|a| a.done) {
            return Ok(());
        }
        if !progressed {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

fn audio_step(a: &mut Option<AudioTrack>, c: &mut cdm::Cdm, sh: &Shared) -> Result<bool> {
    match a {
        Some(a) => a.step(c, sh),
        None => Ok(false),
    }
}

struct Cur {
    frag: Frag,
    samples: Vec<mp4::FragSample>,
    next: usize,
}

struct VideoTrack {
    rx: Receiver<Msg>,
    tx: Option<SyncSender<cdm::VideoFrame>>,
    /// Track info and Annex B parameter sets.
    info: Option<(mp4::VideoInfo, Vec<u8>)>,
    cur: Option<Cur>,
    /// Decoded frame waiting for room in the frame channel.
    pending: Option<cdm::VideoFrame>,
    flushing: bool,
    done: bool,
    inject: Vec<u32>,
    fails_in_row: u32,
    last_ts: Option<i64>,
}

impl VideoTrack {
    /// Do one unit of work. Returns false when blocked or idle.
    fn step(&mut self, c: &mut cdm::Cdm, sh: &Shared) -> Result<bool> {
        if self.done {
            return Ok(false);
        }
        if let Some(f) = self.pending.take() {
            match self.tx.as_ref().unwrap().try_send(f) {
                Ok(()) => sh.frame_sent(),
                Err(TrySendError::Full(f)) => {
                    self.pending = Some(f);
                    return Ok(false);
                }
                Err(TrySendError::Disconnected(_)) => {
                    sh.frames_q.fetch_sub(1, Ordering::SeqCst);
                    self.finish();
                }
            }
            return Ok(true);
        }
        if self.flushing {
            match c.decode(None, 0)? {
                Some(f) => self.emit(f, sh),
                None => self.finish(),
            }
            return Ok(true);
        }
        if let Some(cur) = &self.cur {
            if cur.next < cur.samples.len() {
                self.decode_next(c, sh);
            } else {
                // Whole fragment decoded.
                self.fails_in_row = 0;
                self.cur = None;
            }
            return Ok(true);
        }
        match sh.frag_recv(VIDEO, &self.rx) {
            Ok(Msg::Init(moov)) => {
                if let Some(d) = movie_duration_us(&moov) {
                    sh.duration_us.store(d, Ordering::Relaxed);
                }
                let vi = mp4::video_info(&moov)?;
                let cbcs = vi.crypto.as_ref().is_some_and(|c| &c.scheme == b"cbcs");
                c.init_video_h264(vi.width, vi.height, &[], cbcs)?;
                eprintln!("video {}x{} timescale {}", vi.width, vi.height, vi.timescale);
                let (ps, len_size) = mp4::avcc_annexb(&vi.avcc);
                if len_size != 4 {
                    bail!("NAL length size {len_size} not supported");
                }
                self.info = Some((vi, ps));
            }
            Ok(Msg::Frag(frag)) => {
                let (vi, _) = self.info.as_ref().ok_or_else(|| anyhow!("video moof before moov"))?;
                let samples = mp4::fragment_samples(&frag.buf, frag.moof_end, vi.crypto.as_ref())?;
                self.cur = Some(Cur { frag, samples, next: 0 });
            }
            Err(TryRecvError::Empty) => return Ok(false),
            Err(TryRecvError::Disconnected) => self.flushing = true,
        }
        Ok(true)
    }

    /// Decode one sample. A decode error skips the rest of the fragment (REQ-PLAY-083).
    fn decode_next(&mut self, c: &mut cdm::Cdm, sh: &Shared) {
        let (vi, ps) = self.info.as_ref().unwrap();
        let cur = self.cur.as_mut().unwrap();
        let first = cur.next == 0;
        let s = &mut cur.samples[cur.next];
        cur.next += 1;
        let seq = cur.frag.seq;
        let r = if first && self.inject.contains(&seq) {
            Err(anyhow!("injected decode error (NFVIEW_INJECT_DECODE_ERR)"))
        } else {
            decode_sample(c, vi, ps, &cur.frag.buf, s)
        };
        match r {
            Ok(Some(f)) => self.emit(f, sh),
            Ok(None) => {}
            Err(e) => {
                let n = sh.decode_errors.fetch_add(1, Ordering::SeqCst) + 1;
                self.fails_in_row += 1;
                self.cur = None;
                eprintln!("[engine] video fragment {seq}: {e:#}; fragment skipped (decode errors={n}, in a row={})", self.fails_in_row);
                if self.fails_in_row >= FAIL_LIMIT {
                    sh.fail(format!("影片連續 {FAIL_LIMIT} 個片段解碼失敗，已停止播放。請關閉視窗後重新播放；如果一直發生，請回報問題。"));
                }
            }
        }
    }

    fn emit(&mut self, f: cdm::VideoFrame, sh: &Shared) {
        // CDM outputs in display order (G3-VIDEO); no reorder buffer. Count violations.
        if self.last_ts.is_some_and(|l| f.ts <= l) {
            sh.nonmono.fetch_add(1, Ordering::Relaxed);
        }
        self.last_ts = Some(f.ts);
        sh.frame_decoded();
        self.pending = Some(f);
    }

    /// Drop the frame sender: the View sees the end after the queued frames.
    fn finish(&mut self) {
        self.tx = None;
        self.pending = None;
        self.done = true;
    }
}

/// Decrypt and decode one video sample inside the CDM (DecryptAndDecodeFrame only).
fn decode_sample(c: &mut cdm::Cdm, vi: &mp4::VideoInfo, ps: &[u8], buf: &[u8], s: &mut mp4::FragSample) -> Result<Option<cdm::VideoFrame>> {
    let pts_us = (s.dts as i64 + s.cto) * 1_000_000 / vi.timescale.max(1) as i64;
    // Annex B like Chrome feeds the CDM; SPS/PPS before every IDR.
    let mut data = buf[s.off..s.off + s.size].to_vec();
    if mp4::avc_to_annexb(&mut data)? {
        let mut v = ps.to_vec();
        v.extend_from_slice(&data);
        data = v;
        if !s.subs.is_empty() {
            s.subs[0] += ps.len() as u32;
        } else if s.encrypted {
            s.subs = vec![ps.len() as u32, s.size as u32];
        }
    }
    let (kid, scheme): (&[u8], _) = match &vi.crypto {
        Some(cr) if &cr.scheme == b"cbcs" => (&cr.kid, cdm::Scheme::Cbcs { crypt: cr.crypt, skip: cr.skip }),
        Some(cr) => (&cr.kid, cdm::Scheme::Cenc),
        None => (&[], cdm::Scheme::Cenc),
    };
    let iv: &[u8] = if s.encrypted { &s.iv } else { &[] };
    let smp = cdm::Sample { data: &data, key_id: kid, iv, subsamples: &s.subs, scheme };
    c.decode(Some(&smp), pts_us)
}

struct AudioTrack {
    rx: Receiver<Msg>,
    tx: Option<SyncSender<AuMsg>>,
    timescale: u32,
    crypto: Option<mp4::TrackCrypto>,
    cur: Option<Cur>,
    pending: Option<AuMsg>,
    done: bool,
    plain: Vec<u8>,
}

impl AudioTrack {
    fn step(&mut self, c: &mut cdm::Cdm, sh: &Shared) -> Result<bool> {
        if self.done {
            return Ok(false);
        }
        if let Some(m) = self.pending.take() {
            match self.tx.as_ref().unwrap().try_send(m) {
                Ok(()) => {}
                Err(TrySendError::Full(m)) => {
                    self.pending = Some(m);
                    return Ok(false);
                }
                Err(TrySendError::Disconnected(_)) => self.finish(),
            }
            return Ok(true);
        }
        if let Some(cur) = &mut self.cur {
            if cur.next >= cur.samples.len() {
                self.cur = None;
                return Ok(true);
            }
            let s = &cur.samples[cur.next];
            cur.next += 1;
            if sh.audio_origin_us.load(Ordering::SeqCst) == UNSET {
                let us = s.dts as i64 * 1_000_000 / self.timescale.max(1) as i64;
                sh.audio_origin_us.store(us, Ordering::SeqCst);
            }
            let data = &cur.frag.buf[s.off..s.off + s.size];
            let au = match (&self.crypto, s.encrypted) {
                (Some(tc), true) => {
                    let scheme = match &tc.scheme {
                        b"cbcs" => cdm::Scheme::Cbcs { crypt: tc.crypt, skip: tc.skip },
                        _ => cdm::Scheme::Cenc,
                    };
                    let smp = cdm::Sample { data, key_id: &tc.kid, iv: &s.iv, subsamples: &s.subs, scheme };
                    c.decrypt(&smp, s.dts as i64, &mut self.plain)?;
                    self.plain.clone()
                }
                _ => data.to_vec(),
            };
            self.pending = Some(AuMsg::Au(au));
            return Ok(true);
        }
        match sh.frag_recv(AUDIO, &self.rx) {
            Ok(Msg::Init(moov)) => {
                let ai = mp4::audio_info(&moov)?;
                self.timescale = ai.timescale;
                self.crypto = ai.crypto;
                self.pending = Some(AuMsg::Asc(ai.asc));
            }
            Ok(Msg::Frag(frag)) => {
                if self.timescale == 0 {
                    bail!("audio moof before moov");
                }
                let samples = mp4::fragment_samples(&frag.buf, frag.moof_end, self.crypto.as_ref())?;
                self.cur = Some(Cur { frag, samples, next: 0 });
            }
            Err(TryRecvError::Empty) => return Ok(false),
            Err(TryRecvError::Disconnected) => self.finish(),
        }
        Ok(true)
    }

    /// Drop the AU sender: the audio decoder flushes and ends.
    fn finish(&mut self) {
        self.tx = None;
        self.pending = None;
        self.done = true;
    }
}

/// Box list `(type, start, end)` in `b[from..to]`. A size that overflows, is smaller than
/// its header, or runs past `to` stops the parse with an error.
fn boxes(b: &[u8], from: usize, to: usize) -> Result<Vec<([u8; 4], usize, usize)>> {
    if to > b.len() {
        bail!("box range end {to} past the buffer ({})", b.len());
    }
    let mut v = Vec::new();
    let mut o = from;
    while o.checked_add(8).is_some_and(|h| h <= to) {
        let mut hl = 8;
        let mut size = u32::from_be_bytes(b[o..o + 4].try_into().unwrap()) as u64;
        if size == 1 {
            if o + 16 > to {
                bail!("box at {o}: truncated 64-bit size");
            }
            size = u64::from_be_bytes(b[o + 8..o + 16].try_into().unwrap());
            hl = 16;
        } else if size == 0 {
            size = (to - o) as u64;
        }
        match usize::try_from(size).ok().and_then(|n| o.checked_add(n)) {
            Some(e) if size >= hl && e <= to => {
                v.push((b[o + 4..o + 8].try_into().unwrap(), o, e));
                o = e;
            }
            _ => bail!("box at {o}: bad size {size} (header {hl}, range end {to})"),
        }
    }
    Ok(v)
}

/// Movie duration in µs from `mvhd`, or from `mvex/mehd` when `mvhd` says 0 (fragmented files).
fn movie_duration_us(moov: &[u8]) -> Option<i64> {
    let be = |o: usize, n: usize| -> Option<u64> {
        let s = moov.get(o..o + n)?;
        Some(s.iter().fold(0u64, |a, &x| (a << 8) | x as u64))
    };
    let top = boxes(moov, 8, moov.len()).ok()?;
    let &(_, ms, _) = top.iter().find(|(t, _, _)| t == b"mvhd")?;
    let (timescale, mut dur) = if be(ms + 8, 1)? == 1 { (be(ms + 28, 4)?, be(ms + 32, 8)?) } else { (be(ms + 20, 4)?, be(ms + 24, 4)?) };
    if dur == 0 {
        let &(_, xs, xe) = top.iter().find(|(t, _, _)| t == b"mvex")?;
        let inner = boxes(moov, xs + 8, xe).ok()?;
        let &(_, hs, _) = inner.iter().find(|(t, _, _)| t == b"mehd")?;
        dur = if be(hs + 8, 1)? == 1 { be(hs + 12, 8)? } else { be(hs + 12, 4)? };
    }
    if timescale == 0 || dur == 0 {
        return None;
    }
    Some((dur as u128 * 1_000_000 / timescale as u128) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bx(t: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(t);
        v.extend_from_slice(body);
        v
    }

    fn mvhd_v0(timescale: u32, dur: u32) -> Vec<u8> {
        let mut b = vec![0u8; 4 + 8];
        b.extend_from_slice(&timescale.to_be_bytes());
        b.extend_from_slice(&dur.to_be_bytes());
        b.resize(100, 0);
        bx(b"mvhd", &b)
    }

    #[test]
    fn duration_from_mvhd() {
        let moov = bx(b"moov", &mvhd_v0(1000, 90_500));
        assert_eq!(movie_duration_us(&moov), Some(90_500_000));
    }

    #[test]
    fn duration_from_mehd_when_mvhd_is_zero() {
        // Sintel 1080p: mvhd timescale 12288, duration 0; mehd 0x00a68000.
        let mut body = mvhd_v0(12288, 0);
        let mut mehd = vec![0u8; 4];
        mehd.extend_from_slice(&0x00a6_8000u32.to_be_bytes());
        body.extend(bx(b"mvex", &bx(b"mehd", &mehd)));
        let moov = bx(b"moov", &body);
        assert_eq!(movie_duration_us(&moov), Some(888_000_000));
    }

    #[test]
    fn boxes_bad_sizes() {
        // 64-bit size u64::MAX: overflow, error (no panic, no endless loop).
        let mut b = 1u32.to_be_bytes().to_vec();
        b.extend_from_slice(b"free");
        b.extend_from_slice(&u64::MAX.to_be_bytes());
        assert!(boxes(&b, 0, b.len()).is_err());
        // 64-bit size smaller than its 16-byte header.
        b[8..16].copy_from_slice(&8u64.to_be_bytes());
        assert!(boxes(&b, 0, b.len()).is_err());
        // 32-bit size smaller than the 8-byte header, and size past the end.
        let mut s = bx(b"free", &[]);
        s[0..4].copy_from_slice(&4u32.to_be_bytes());
        assert!(boxes(&s, 0, s.len()).is_err());
        s[0..4].copy_from_slice(&9u32.to_be_bytes());
        assert!(boxes(&s, 0, s.len()).is_err());
        // Size 0: the box runs to the end of the range.
        let mut z = bx(b"free", &[0; 4]);
        z.extend(bx(b"skip", &[0; 4]));
        z[0..4].copy_from_slice(&0u32.to_be_bytes());
        assert_eq!(boxes(&z, 0, z.len()).unwrap(), vec![(*b"free", 0, z.len())]);
        // Range end past the buffer.
        assert!(boxes(&z, 0, z.len() + 1).is_err());
        // A bad child box in moov: no duration, no panic.
        let mut m = bx(b"moov", &bx(b"mvhd", &[]));
        m[8..12].copy_from_slice(&u32::MAX.to_be_bytes());
        assert_eq!(movie_duration_us(&m), None);
    }

    #[test]
    fn duration_missing() {
        assert_eq!(movie_duration_us(&bx(b"moov", &mvhd_v0(1000, 0))), None);
        assert_eq!(movie_duration_us(&bx(b"moov", &[])), None);
    }
}
