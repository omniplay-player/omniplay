//! AAC / HE-AAC decode (libavcodec) + resample to f32 stereo 48 kHz (libswresample),
//! and cpal output with a sample-counting clock. Decrypted audio stays in memory.

#[cfg(not(windows))]
use crate::av_sys::*;
use anyhow::{anyhow, bail, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub const OUT_RATE: u32 = 48_000;
pub const OUT_CH: usize = 2;
#[cfg(not(windows))]
pub(crate) const EAGAIN: i32 = -11;
#[cfg(not(windows))]
pub(crate) const AVERROR_EOF: i32 = -0x2046_4F45;

#[cfg(not(windows))]
pub struct AacDecoder {
    ctx: *mut AVCodecContext,
    pkt: *mut AVPacket,
    frame: *mut AVFrame,
    swr: *mut SwrContext,
    buf: Vec<u8>,
}

#[cfg(not(windows))]
unsafe impl Send for AacDecoder {}

#[cfg(not(windows))]
impl AacDecoder {
    pub fn new(asc: &[u8]) -> Result<Self> {
        unsafe {
            let codec = avcodec_find_decoder(AVCodecID::AV_CODEC_ID_AAC);
            if codec.is_null() { bail!("no AAC decoder"); }
            let ctx = avcodec_alloc_context3(codec);
            let pad = AV_INPUT_BUFFER_PADDING_SIZE as usize;
            let ed = av_mallocz(asc.len() + pad) as *mut u8;
            std::ptr::copy_nonoverlapping(asc.as_ptr(), ed, asc.len());
            (*ctx).extradata = ed;
            (*ctx).extradata_size = asc.len() as i32;
            let rc = avcodec_open2(ctx, codec, std::ptr::null_mut());
            if rc < 0 { bail!("avcodec_open2(aac) {rc}"); }
            Ok(AacDecoder { ctx, pkt: av_packet_alloc(), frame: av_frame_alloc(), swr: std::ptr::null_mut(), buf: Vec::new() })
        }
    }

    fn init_swr(&mut self) -> Result<()> {
        unsafe {
            let f = &*self.frame;
            let mut out_layout: AVChannelLayout = std::mem::zeroed();
            av_channel_layout_default(&mut out_layout, OUT_CH as i32);
            let rc = swr_alloc_set_opts2(
                &mut self.swr,
                &out_layout,
                AVSampleFormat::AV_SAMPLE_FMT_FLT,
                OUT_RATE as i32,
                &f.ch_layout,
                std::mem::transmute::<i32, AVSampleFormat>(f.format),
                f.sample_rate,
                0,
                std::ptr::null_mut(),
            );
            if rc < 0 || swr_init(self.swr) < 0 { bail!("swr init {rc}"); }
            Ok(())
        }
    }

    /// Decode one AAC access unit; append interleaved f32 stereo 48 kHz samples.
    pub fn decode(&mut self, data: Option<&[u8]>, out: &mut Vec<f32>) -> Result<()> {
        unsafe {
            let rc = match data {
                Some(d) => {
                    self.buf.clear();
                    self.buf.extend_from_slice(d);
                    self.buf.resize(d.len() + AV_INPUT_BUFFER_PADDING_SIZE as usize, 0);
                    (*self.pkt).data = self.buf.as_mut_ptr();
                    (*self.pkt).size = d.len() as i32;
                    avcodec_send_packet(self.ctx, self.pkt)
                }
                None => avcodec_send_packet(self.ctx, std::ptr::null()),
            };
            if rc < 0 && rc != EAGAIN && rc != AVERROR_EOF { bail!("aac send_packet {rc}"); }
            loop {
                let rc = avcodec_receive_frame(self.ctx, self.frame);
                if rc == EAGAIN || rc == AVERROR_EOF { break; }
                if rc < 0 { bail!("aac receive_frame {rc}"); }
                if self.swr.is_null() { self.init_swr()?; }
                let f = &*self.frame;
                let cap = swr_get_out_samples(self.swr, f.nb_samples).max(0) as usize;
                let start = out.len();
                out.resize(start + cap * OUT_CH, 0.0);
                let optr = out.as_mut_ptr().add(start) as *mut u8;
                let n = swr_convert(self.swr, &optr, cap as i32, f.extended_data as *mut *const u8, f.nb_samples);
                if n < 0 { bail!("swr_convert {n}"); }
                out.truncate(start + n as usize * OUT_CH);
                av_frame_unref(self.frame);
            }
            Ok(())
        }
    }

    /// Drop the decoder's buffered state (seek): `avcodec_flush_buffers`, and a new
    /// resampler on the next frame so no old samples come out.
    pub fn flush(&mut self) {
        unsafe {
            avcodec_flush_buffers(self.ctx);
            if !self.swr.is_null() { swr_free(&mut self.swr); }
        }
    }
}

#[cfg(not(windows))]
impl Drop for AacDecoder {
    fn drop(&mut self) {
        unsafe {
            if !self.swr.is_null() { swr_free(&mut self.swr); }
            av_frame_free(&mut self.frame);
            av_packet_free(&mut self.pkt);
            avcodec_free_context(&mut self.ctx);
        }
    }
}

/// Windows: build only (PUB-REPO). No libav.
#[cfg(windows)]
pub struct AacDecoder;

#[cfg(windows)]
impl AacDecoder {
    pub fn new(_asc: &[u8]) -> Result<Self> {
        bail!("此平台不支援")
    }

    pub fn decode(&mut self, _data: Option<&[u8]>, _out: &mut Vec<f32>) -> Result<()> {
        bail!("此平台不支援")
    }

    pub fn flush(&mut self) {}
}

/// The new track's PCM waits in `Queue::next` until it is ready; the old track's PCM plays
/// on meanwhile (TD-AUDIO-SWITCH-GAP).
const SWITCH_READY_FRAMES: usize = OUT_RATE as usize / 10;

/// Audio track switch in progress (`Pcm::begin_switch`). Only plain values and the language,
/// so the callback neither allocates nor frees here.
#[derive(Default)]
struct Switch {
    active: bool,
    /// Media position in frames of the first sample in `Queue::next` (None: none pushed yet).
    start: Option<f64>,
    /// Playback speed of the samples in `Queue::next` (UX-SPEED): the speed when the switch
    /// began. A speed change waits until the switch is complete (`Pcm::respeed`).
    speed: f64,
    lang: Option<Arc<str>>,
    /// The decoder pushed the last PCM of the new generation (`Pcm::end_gen`).
    ended: bool,
    /// The old PCM ran out at this time, before the new PCM was ready: the clock stops.
    gap_at: Option<Instant>,
}

/// A completed switch, for the View (`Pcm::switch_done`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitchDone {
    pub generation: u64,
    /// When the callback wrote the first sample of the new track (output latency not added).
    pub at: Instant,
    /// How long the clock stood still because the old PCM ran out first.
    pub gap: Duration,
    /// The new generation ended without a sample to play (the switch target is after the
    /// end of the stream): the switch completed when the old PCM ran out (TD-SWITCH-END).
    pub at_end: bool,
}

/// PCM samples with the generation they belong to and their track language.
struct Queue {
    s: VecDeque<f32>,
    /// Only `push_gen` with this generation is taken (set by `reset` and `begin_switch`).
    generation: u64,
    /// Clock epoch: the generation of the last `reset`. A track switch keeps the clock.
    epoch: u64,
    /// Media position in frames of the next sample `drain` takes from `s`. Not a whole
    /// number at a speed other than 1 (UX-SPEED).
    head: f64,
    sw: Switch,
    /// PCM of the new track while `sw.active` (the capacity is kept between switches).
    next: VecDeque<f32>,
    done: Option<SwitchDone>,
    /// (index in the pushed total of the first sample, language) for each track change
    /// not yet reached by the callback.
    marks: VecDeque<(u64, Arc<str>)>,
    /// Samples (f32 values) pushed and taken by the callback so far.
    pushed: u64,
    popped: u64,
    /// Language of the samples the callback plays now (`[audio] stats` `track=`).
    playing: Option<Arc<str>>,
    /// Playback speed (UX-SPEED) of the samples pushed from now on (set by the producer,
    /// `Pcm::respeed`), of the last sample in `s`, of the next sample `drain` takes, and the
    /// speed the clock was last told (`Breaks`). One output frame of `s` is `speed` media
    /// frames.
    feed_speed: f64,
    tail_speed: f64,
    play_speed: f64,
    clock_speed: f64,
    /// (index in the pushed total of the first sample, speed) for each speed change in `s`
    /// not yet reached by the callback.
    speed_marks: VecDeque<(u64, f64)>,
}

/// What `Pcm::respeed` did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Respeed {
    /// A track switch is in progress: try again later.
    Later,
    /// The speed applies to the next push; nothing was dropped (an other generation).
    Set,
    /// The queued PCM after this media time in µs was dropped: push it again at the new speed.
    Cut(i64),
}

/// Speed changes met by one callback: (frame in the callback, speed from there). More than
/// `BREAKS` in one callback (some ms) do not happen; the last one then replaces the one before.
#[derive(Clone, Copy, Default)]
struct Breaks {
    v: [(u64, f64); BREAKS],
    n: usize,
}

const BREAKS: usize = 4;

impl Breaks {
    fn push(&mut self, at: u64, speed: f64) {
        let i = self.n.min(BREAKS - 1);
        self.v[i] = (at, speed);
        self.n = i + 1;
    }
}

/// Shared PCM queue between producer threads and the cpal callback.
pub struct Pcm {
    q: Mutex<Queue>,
    space: Condvar,
    cap: usize,
    /// Frames (per-channel samples) handed to the device since the last `set_clock`.
    played: AtomicU64,
    /// Where the device clock was at the last callback, for interpolation.
    at: Mutex<ClockAt>,
    /// Number of cpal callbacks so far (paused ones too): shows that the device runs.
    callbacks: AtomicU64,
    /// Output latency (callback -> playback) in µs, from the cpal timestamp.
    latency_us: AtomicU64,
    /// 0 = no callback yet, 1 = cpal timestamp, 2 = not available (latency 0).
    latency_src: AtomicU8,
    /// Largest |sample| sent to the device, after volume and limiting (f32 bits).
    peak: AtomicU32,
    /// Largest queue length seen, in frames.
    queued_max: AtomicUsize,
    /// Set by `stop`: `push` returns at once instead of waiting.
    stopped: AtomicBool,
    pub paused: AtomicBool,
    pub volume: Mutex<f32>,
    /// Playback speed asked for by the View (f64 bits); the audio decode thread applies it
    /// (`respeed`).
    target_speed: AtomicU64,
    /// Signal totals for `NFVIEW_AUDIO_STATS=1`; `None` when not enabled.
    stats: Option<Stats>,
}

/// Running totals since the last report, written by the cpal callback (lock-free).
#[derive(Default)]
struct Stats {
    /// Sum of squares of the samples before volume (f64 bits).
    src_sq: AtomicU64,
    /// Sum of squares of the samples sent to the device, after volume and limiting (f64 bits).
    out_sq: AtomicU64,
    /// Real frames sent to the device (not the zero fill).
    frames: AtomicU64,
}

/// Add `v` to an f64 stored as bits. Lock-free CAS loop, no allocation.
fn add_f64(a: &AtomicU64, v: f64) {
    let mut cur = a.load(Ordering::Relaxed);
    while let Err(now) = a.compare_exchange_weak(cur, (f64::from_bits(cur) + v).to_bits(), Ordering::Relaxed, Ordering::Relaxed) {
        cur = now;
    }
}

impl Stats {
    fn add(&self, src_sq: f64, out_sq: f64, frames: u64) {
        add_f64(&self.src_sq, src_sq);
        add_f64(&self.out_sq, out_sq);
        self.frames.fetch_add(frames, Ordering::Relaxed);
    }
    /// Read and reset: (frames, src_sq, out_sq).
    fn take(&self) -> (u64, f64, f64) {
        (
            self.frames.swap(0, Ordering::Relaxed),
            f64::from_bits(self.src_sq.swap(0, Ordering::Relaxed)),
            f64::from_bits(self.out_sq.swap(0, Ordering::Relaxed)),
        )
    }
}

/// Scale `src` by `vol`, limit to ±1.0, and write to `out`. Returns (peak, src_sq, out_sq);
/// the sums of squares are 0 unless `STATS`.
fn scale<const STATS: bool>(out: &mut [f32], src: impl Iterator<Item = f32>, vol: f32) -> (f32, f64, f64) {
    let (mut peak, mut ss, mut so) = (0f32, 0f64, 0f64);
    for (o, s) in out.iter_mut().zip(src) {
        *o = (s * vol).clamp(-1.0, 1.0);
        peak = peak.max(o.abs());
        if STATS {
            ss += (s as f64) * (s as f64);
            so += (*o as f64) * (*o as f64);
        }
    }
    (peak, ss, so)
}

/// RMS level in dBFS of `frames` stereo frames whose sum of squares is `sum_sq`.
/// `None` (= -inf) for 0 frames or silence.
fn dbfs(sum_sq: f64, frames: u64) -> Option<f64> {
    if frames == 0 || sum_sq <= 0.0 {
        return None;
    }
    Some(20.0 * (sum_sq / (frames as f64 * OUT_CH as f64)).sqrt().log10())
}

fn fmt_db(db: Option<f64>) -> String {
    db.map_or_else(|| "-inf".to_string(), |d| format!("{d:.1}"))
}

/// One `[audio] stats` line (without the prefix). `track`: language of the PCM played, or `-`.
fn stats_line(t: f64, frames: u64, src_sq: f64, out_sq: f64, gain: f32, track: &str) -> String {
    format!(
        "stats t={t:.3} frames={frames} rms_src={} rms_out={} gain={gain:.2} track={track}",
        fmt_db(dbfs(src_sq, frames)),
        fmt_db(dbfs(out_sq, frames))
    )
}

/// Level above which the output counts as sound, for `first sound`.
const SOUND_DBFS: f64 = -60.0;

/// Print one `[audio] stats` line per second until `pcm` is dropped.
fn stats_loop(pcm: std::sync::Weak<Pcm>) {
    let mut next = Instant::now();
    let mut heard = false;
    loop {
        next += Duration::from_secs(1);
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
        let Some(p) = pcm.upgrade() else { return };
        let Some(st) = &p.stats else { return };
        let (frames, ss, so) = st.take();
        let t = p.clock();
        let gain = *p.volume.lock().unwrap();
        let track = p.track();
        eprintln!("[audio] {}", stats_line(t, frames, ss, so, gain, track.as_deref().unwrap_or("-")));
        if !heard && dbfs(so, frames).is_some_and(|d| d > SOUND_DBFS) {
            heard = true;
            let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
            eprintln!("[audio] first sound unix={:.3} t={t:.3}", unix.as_secs_f64());
        }
    }
}

/// Clock state, under one lock so `set_clock` and `clock` never mix old and new values.
#[derive(Clone, Copy)]
struct ClockAt {
    /// `played` before the last callback.
    base: u64,
    /// Real frames written by the last callback.
    n: u64,
    /// Time of the last callback; None since `set_clock` until the next callback.
    at: Option<Instant>,
    /// Media time in seconds of the first frame played after `set_clock`.
    origin: f64,
    /// Last value returned by `clock`, so the clock never goes back between two
    /// `set_clock` calls (the latency can change between callbacks; pause and resume).
    last: f64,
    /// Clock epoch (`Queue::epoch`, the generation of the last `reset`). A callback that took
    /// samples of an other epoch does not move it.
    generation: u64,
    /// Speed pieces since `set_clock` (UX-SPEED), the last `SEGS`: (output frame, media
    /// frames since the origin there, speed from there). One piece at speed 1: media frames =
    /// output frames.
    segs: [(u64, f64, f64); SEGS],
    nsegs: usize,
}

const SEGS: usize = 4;

impl ClockAt {
    fn new(origin: f64, generation: u64, speed: f64) -> Self {
        ClockAt { base: 0, n: 0, at: None, origin, last: origin, generation, segs: [(0, 0.0, speed); SEGS], nsegs: 1 }
    }

    /// Media frames since the origin at output frame `x` (after `set_clock`).
    fn media_at(&self, x: f64) -> f64 {
        let segs = &self.segs[..self.nsegs];
        let s = segs.iter().rev().find(|s| s.0 as f64 <= x).unwrap_or(&segs[0]);
        s.1 + (x - s.0 as f64) * s.2
    }

    /// The output from frame `at` on plays at `speed`.
    fn speed_from(&mut self, at: u64, speed: f64) {
        if self.segs[self.nsegs - 1].2 == speed {
            return;
        }
        let m = self.media_at(at as f64);
        if self.nsegs == SEGS {
            self.segs.copy_within(1.., 0);
            self.nsegs -= 1;
        }
        self.segs[self.nsegs] = (at, m, speed);
        self.nsegs += 1;
    }
}

impl Pcm {
    pub(crate) fn new(cap_frames: usize, stats: bool) -> Self {
        Pcm {
            q: Mutex::new(Queue {
                s: VecDeque::new(),
                generation: 0,
                epoch: 0,
                head: 0.0,
                sw: Switch::default(),
                next: VecDeque::new(),
                done: None,
                marks: VecDeque::new(),
                pushed: 0,
                popped: 0,
                playing: None,
                feed_speed: 1.0,
                tail_speed: 1.0,
                play_speed: 1.0,
                clock_speed: 1.0,
                speed_marks: VecDeque::new(),
            }),
            space: Condvar::new(),
            cap: cap_frames * OUT_CH,
            played: AtomicU64::new(0),
            at: Mutex::new(ClockAt::new(0.0, 0, 1.0)),
            callbacks: AtomicU64::new(0),
            latency_us: AtomicU64::new(0),
            latency_src: AtomicU8::new(0),
            peak: AtomicU32::new(0),
            queued_max: AtomicUsize::new(0),
            stopped: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            volume: Mutex::new(1.0),
            target_speed: AtomicU64::new(1f64.to_bits()),
            stats: stats.then(Stats::default),
        }
    }

    /// Push samples; blocks while the queue would grow past `cap` (1 s).
    /// Returns at once after `stop`. No generation check, no track language.
    pub fn push(&self, s: &[f32]) {
        let generation = self.q.lock().unwrap().generation;
        self.push_gen(generation, s, None);
    }

    /// `push_at` without a media time.
    pub fn push_gen(&self, generation: u64, s: &[f32], lang: Option<&Arc<str>>) -> bool {
        self.push_at(generation, None, s, lang)
    }

    /// Push samples of generation `generation` (see `reset`), of track `lang`, whose first
    /// sample is at media time `at_us` (needed for the first push after `begin_switch`;
    /// None there: at the play position). Blocks while the queued PCM (old and new track
    /// together) would grow past `cap` (1 s, REQ-PLAY-103). Returns false (samples dropped)
    /// when `generation` is not the current generation, also when `reset` or `begin_switch`
    /// changes it while waiting, or after `stop`.
    pub fn push_at(&self, generation: u64, at_us: Option<i64>, s: &[f32], lang: Option<&Arc<str>>) -> bool {
        let mut q = self.q.lock().unwrap();
        loop {
            if self.stopped.load(Ordering::SeqCst) || q.generation != generation {
                return false;
            }
            let used = q.s.len() + q.next.len();
            if used == 0 || used + s.len() <= self.cap {
                break;
            }
            q = self.space.wait_timeout(q, Duration::from_millis(100)).unwrap().0;
        }
        let q = &mut *q;
        // The language also from a push with every sample cut: a switch may complete
        // without a new sample (TD-SWITCH-END).
        if q.sw.active && q.sw.lang.is_none() {
            q.sw.lang = lang.cloned();
        }
        if s.is_empty() {
            return true;
        }
        if q.sw.active {
            if q.sw.start.is_none() {
                q.sw.start = Some(at_us.map_or(q.head, |u| us_to_frames(u) as f64));
            }
            q.next.extend(s.iter().copied());
        } else {
            if q.feed_speed != q.tail_speed {
                q.speed_marks.push_back((q.pushed, q.feed_speed));
                q.tail_speed = q.feed_speed;
            }
            if let Some(l) = lang {
                let last = q.marks.back().map(|m| &m.1).or(q.playing.as_ref());
                if last != Some(l) {
                    q.marks.push_back((q.pushed, l.clone()));
                }
            }
            q.s.extend(s.iter().copied());
            q.pushed += s.len() as u64;
        }
        self.queued_max.fetch_max((q.s.len() + q.next.len()) / OUT_CH, Ordering::Relaxed);
        true
    }

    /// Start generation `generation` at media time `secs`: drop the queued samples (and wake
    /// producers blocked in `push_gen`, whose samples are then dropped), cancel a track
    /// switch, and `set_clock(secs)`. The clock restarts under the queue lock, so a callback
    /// sees the new generation in both or in neither.
    pub fn reset(&self, generation: u64, secs: f64) {
        {
            let mut q = self.q.lock().unwrap();
            q.generation = generation;
            q.epoch = generation;
            Self::drop_queued(&mut q);
            q.head = us_to_frames((secs.max(0.0) * 1e6).round() as i64) as f64;
            q.clock_speed = q.play_speed;
            let mut a = self.at.lock().unwrap();
            self.played.store(0, Ordering::Relaxed);
            *a = ClockAt::new(secs.max(0.0), generation, q.play_speed);
        }
        self.space.notify_all();
    }

    /// Audio track switch to generation `generation` without a stop (TD-AUDIO-SWITCH-GAP):
    /// the queued PCM of the old track plays on and the clock runs. Pushes of `generation`
    /// go to a second queue; once it holds `SWITCH_READY_FRAMES` (or the new generation has
    /// ended), the callback switches at the first new sample: the old PCM from there on is
    /// dropped, and new samples before the play position are dropped. The clock goes on
    /// without a step. A switch in progress is cancelled (its PCM dropped). Returns the media
    /// time in µs at the end of the old PCM.
    pub fn begin_switch(&self, generation: u64) -> i64 {
        let end = {
            let mut q = self.q.lock().unwrap();
            q.generation = generation;
            q.next.clear();
            q.sw = Switch { active: true, speed: q.feed_speed, ..Switch::default() };
            frames_to_us((q.head + Self::media_ahead(&q, q.s.len())).round() as i64)
        };
        self.space.notify_all();
        end
    }

    /// The decoder pushed the last PCM of generation `generation`: a switch to it does not
    /// wait for `SWITCH_READY_FRAMES` any more. Without a new sample to play, the switch
    /// completes when the old PCM runs out (`drain`), or now if it ran out already. So after
    /// this call, no queued PCM means no switch in progress (`Engine::audio_done`).
    pub fn end_gen(&self, generation: u64) {
        let mut q = self.q.lock().unwrap();
        if q.sw.active && q.generation == generation {
            q.sw.ended = true;
            Self::switch_at_end(&mut q, Instant::now());
        }
    }

    /// Complete a switch whose new generation ended without a sample once the old PCM is
    /// played (TD-SWITCH-END).
    fn switch_at_end(q: &mut Queue, at: Instant) {
        if q.sw.active && q.sw.ended && q.next.is_empty() && q.s.is_empty() {
            Self::switch_now(q, at);
        }
    }

    /// The switch to generation `generation` is complete (the callback plays its PCM).
    pub fn switch_done(&self, generation: u64) -> Option<SwitchDone> {
        self.q.lock().unwrap().done.filter(|d| d.generation == generation)
    }

    fn drop_queued(q: &mut Queue) {
        q.s.clear();
        q.popped = q.pushed;
        q.marks.clear();
        q.next.clear();
        q.sw = Switch::default();
        // Nothing queued: the next push plays at the feed speed.
        q.speed_marks.clear();
        (q.tail_speed, q.play_speed) = (q.feed_speed, q.feed_speed);
    }

    /// Media frames of the first `n` samples (f32 values) of `s`, at their speeds.
    fn media_ahead(q: &Queue, n: usize) -> f64 {
        let end = q.popped + n as u64;
        let (mut from, mut speed, mut m) = (q.popped, q.play_speed, 0.0);
        for &(i, sp) in &q.speed_marks {
            if i >= end {
                break;
            }
            let i = i.max(from);
            m += ((i - from) / OUT_CH as u64) as f64 * speed;
            (from, speed) = (i, sp);
        }
        m + ((end - from) / OUT_CH as u64) as f64 * speed
    }

    /// Playback speed asked for (UX-SPEED, REQ-UX-025): the audio decode thread applies it
    /// with `respeed`. The clock follows the samples played.
    pub fn set_target_speed(&self, speed: f64) {
        self.target_speed.store(speed.to_bits(), Ordering::SeqCst);
    }

    pub fn target_speed(&self) -> f64 {
        f64::from_bits(self.target_speed.load(Ordering::SeqCst))
    }

    /// The audio decode thread changes the speed of the PCM it pushes to `speed` (UX-SPEED).
    /// Of generation `generation`, the queued PCM after the first `keep_frames` output frames
    /// is dropped (`Respeed::Cut`, with the media time of the cut): the thread pushes it again
    /// at the new speed, so the change is heard after `keep_frames`. The clock does not jump:
    /// it counts the media time of the samples played. During a track switch nothing
    /// changes (`Respeed::Later`). An other generation: nothing queued to drop.
    pub fn respeed(&self, generation: u64, keep_frames: usize, speed: f64) -> Respeed {
        let mut guard = self.q.lock().unwrap();
        let q = &mut *guard;
        if q.sw.active {
            return Respeed::Later;
        }
        q.feed_speed = speed;
        if q.generation != generation {
            if q.s.is_empty() {
                q.speed_marks.clear();
                (q.tail_speed, q.play_speed) = (speed, speed);
            }
            return Respeed::Set;
        }
        let keep = (keep_frames * OUT_CH).min(q.s.len());
        let cut = q.head + Self::media_ahead(q, keep);
        q.s.truncate(keep);
        q.pushed = q.popped + keep as u64;
        let pushed = q.pushed;
        q.speed_marks.retain(|m| m.0 < pushed);
        q.marks.retain(|m| m.0 < pushed);
        q.tail_speed = q.speed_marks.back().map_or(q.play_speed, |m| m.1);
        if q.s.is_empty() {
            q.speed_marks.clear();
            (q.tail_speed, q.play_speed) = (speed, speed);
        }
        drop(guard);
        self.space.notify_all();
        Respeed::Cut(frames_to_us(cut.round() as i64))
    }

    /// Current generation (`reset`).
    pub fn generation(&self) -> u64 {
        self.q.lock().unwrap().generation
    }

    /// Language of the samples being played now (None before any labelled sample).
    pub fn track(&self) -> Option<Arc<str>> {
        self.q.lock().unwrap().playing.clone()
    }

    /// Number of cpal callbacks so far, paused ones included.
    pub fn callbacks(&self) -> u64 {
        self.callbacks.load(Ordering::Relaxed)
    }
    /// Wake and release producers blocked in `push`; later pushes are dropped.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        let _q = self.q.lock().unwrap();
        self.space.notify_all();
    }
    pub fn clear(&self) {
        Self::drop_queued(&mut self.q.lock().unwrap());
        self.space.notify_all();
    }
    /// Frames queued, of the old and the new track during a switch.
    pub fn queued_frames(&self) -> usize {
        let q = self.q.lock().unwrap();
        (q.s.len() + q.next.len()) / OUT_CH
    }
    /// Frames queued of the current generation: of the new track during a switch.
    pub fn fill_frames(&self) -> usize {
        let q = self.q.lock().unwrap();
        let n = if q.sw.active { q.next.len() } else { q.s.len() };
        n / OUT_CH
    }
    /// Largest queue length seen so far, in frames.
    pub fn queued_max_frames(&self) -> usize {
        self.queued_max.load(Ordering::Relaxed)
    }
    /// Frames handed to the device since the last `set_clock` (0 = output has not started).
    pub fn played_frames(&self) -> u64 {
        self.played.load(Ordering::Relaxed)
    }
    /// Media time in seconds of the audio actually heard: the `set_clock` origin plus the
    /// frames handed to the device since then, minus the output latency, interpolated with
    /// the wall clock since the last callback. Never less than the origin. Monotonic between
    /// two `set_clock` calls (the latency can change between callbacks, and pause and resume
    /// must not move it back).
    pub fn clock(&self) -> f64 {
        self.clock_at(Instant::now())
    }
    fn clock_at(&self, now: Instant) -> f64 {
        let mut a = self.at.lock().unwrap();
        let c = match a.at {
            None => a.origin,
            Some(at) => {
                let rate = OUT_RATE as f64;
                let since = now.saturating_duration_since(at).as_secs_f64().min(a.n as f64 / rate);
                let lat = self.latency_us.load(Ordering::Relaxed) as f64 / 1e6;
                // The output frame heard now, then its media time (UX-SPEED: at its speed).
                let x = (a.base as f64 / rate + since - lat).max(0.0);
                a.origin + a.media_at(x * rate) / rate
            }
        };
        let c = c.max(a.last);
        a.last = c;
        c
    }
    /// Restart the clock at media time `secs` (seek, also backwards): the next `clock`
    /// returns `secs`, and it moves on once new frames reach the device and the output
    /// latency has passed, so it never reads less than `secs`.
    pub fn set_clock(&self, secs: f64) {
        let mut q = self.q.lock().unwrap();
        q.head = us_to_frames((secs.max(0.0) * 1e6).round() as i64) as f64;
        q.clock_speed = q.play_speed;
        let mut a = self.at.lock().unwrap();
        self.played.store(0, Ordering::Relaxed);
        *a = ClockAt::new(secs.max(0.0), a.generation, q.play_speed);
    }
    /// Output latency in seconds, and whether it came from the cpal timestamp
    /// (`None` = no callback yet, `Some(false)` = not available, treated as 0).
    pub fn latency(&self) -> (f64, Option<bool>) {
        let src = match self.latency_src.load(Ordering::Relaxed) {
            0 => None,
            1 => Some(true),
            _ => Some(false),
        };
        (self.latency_us.load(Ordering::Relaxed) as f64 / 1e6, src)
    }
    /// Largest |sample| sent to the device (after volume and the ±1.0 limit).
    pub fn peak(&self) -> f32 {
        f32::from_bits(self.peak.load(Ordering::Relaxed))
    }

    /// cpal data callback body.
    fn fill(&self, out: &mut [f32], info: &cpal::OutputCallbackInfo) {
        let ts = info.timestamp();
        self.fill_at(out, ts.playback.checked_duration_since(ts.callback), Instant::now());
    }

    /// Callback body with the output latency (None = not available) and the time `now`.
    pub(crate) fn fill_at(&self, out: &mut [f32], latency: Option<Duration>, now: Instant) {
        self.callbacks.fetch_add(1, Ordering::Relaxed);
        match latency {
            Some(d) if d > Duration::ZERO => {
                self.latency_us.store(d.as_micros() as u64, Ordering::Relaxed);
                self.latency_src.store(1, Ordering::Relaxed);
            }
            _ => {
                self.latency_us.store(0, Ordering::Relaxed);
                self.latency_src.store(2, Ordering::Relaxed);
            }
        }
        if self.paused.load(Ordering::Relaxed) {
            out.fill(0.0);
            return;
        }
        let (epoch, frames, br) = self.drain(out, now);
        self.advance(epoch, frames, br, now);
        self.space.notify_all();
    }

    /// Move queued samples to `out` (zero fill after them), and do a pending track switch
    /// (`begin_switch`). Returns the clock epoch, the number of real frames (silence
    /// played to reach the new track's first sample counts) and the speed changes met
    /// (UX-SPEED). No allocation, no other lock.
    fn drain(&self, out: &mut [f32], now: Instant) -> (u64, u64, Breaks) {
        let vol = *self.volume.lock().unwrap();
        let mut guard = self.q.lock().unwrap();
        let q = &mut *guard;
        let total = out.len() / OUT_CH;
        let (mut done, mut peak, mut ss, mut so) = (0usize, 0f32, 0f64, 0f64);
        let mut br = Breaks::default();
        while done < total {
            // Speed marks reached: the samples from here on play at their speed (UX-SPEED).
            while let Some(&(i, sp)) = q.speed_marks.front()
                && i <= q.popped
            {
                q.speed_marks.pop_front();
                q.play_speed = sp;
            }
            if q.play_speed != q.clock_speed {
                q.clock_speed = q.play_speed;
                br.push(done as u64, q.play_speed);
            }
            let room = total - done;
            // Frames of `s` to play before the switch point (no limit while the new PCM is
            // not ready: the old track plays on).
            let mut limit = usize::MAX;
            if q.sw.active
                && let Some(start) = q.sw.start
            {
                // Media frames to output frames: `next` at the switch's speed, `s` at the
                // speed of its next sample (UX-SPEED).
                let nsp = q.sw.speed;
                let late = (((q.head - start) / nsp).floor() as i64).clamp(0, (q.next.len() / OUT_CH) as i64);
                if late > 0 {
                    q.next.drain(..late as usize * OUT_CH);
                    q.sw.start = Some(start + late as f64 * nsp);
                }
                let start = start + late as f64 * nsp;
                let ready = q.next.len() / OUT_CH >= SWITCH_READY_FRAMES || (q.sw.ended && !q.next.is_empty());
                if ready {
                    if start <= q.head {
                        Self::switch_now(q, now + Duration::from_micros(frames_to_us(done as i64) as u64));
                        continue;
                    }
                    let to_start = ((start - q.head) / q.play_speed).ceil() as usize;
                    if q.s.is_empty() {
                        // The old PCM ends just before the new one starts: silence up to it,
                        // so the clock stays on the media time of the samples.
                        let k = to_start.min(room);
                        out[done * OUT_CH..(done + k) * OUT_CH].fill(0.0);
                        q.head += k as f64 * q.play_speed;
                        done += k;
                        continue;
                    }
                    limit = to_start;
                }
            }
            // Up to the next speed change.
            let to_mark = q.speed_marks.front().map_or(usize::MAX, |m| ((m.0 - q.popped) / OUT_CH as u64) as usize);
            let k = room.min(q.s.len() / OUT_CH).min(limit).min(to_mark);
            if k == 0 {
                break;
            }
            let n = k * OUT_CH;
            let o = &mut out[done * OUT_CH..done * OUT_CH + n];
            match &self.stats {
                Some(_) => {
                    let (p, a, b) = scale::<true>(o, q.s.drain(..n), vol);
                    (peak, ss, so) = (peak.max(p), ss + a, so + b);
                }
                None => peak = peak.max(scale::<false>(o, q.s.drain(..n), vol).0),
            }
            q.popped += n as u64;
            q.head += k as f64 * q.play_speed;
            done += k;
            // The track label changes when its first sample is played.
            while q.marks.front().is_some_and(|m| m.0 < q.popped) {
                q.playing = q.marks.pop_front().map(|m| m.1);
            }
        }
        out[done * OUT_CH..].fill(0.0);
        Self::switch_at_end(q, now + Duration::from_micros(frames_to_us(done as i64) as u64));
        if q.sw.active && done < total && q.sw.gap_at.is_none() {
            q.sw.gap_at = Some(now + Duration::from_micros(frames_to_us(done as i64) as u64));
        }
        if let Some(st) = &self.stats {
            st.add(ss, so, done as u64);
        }
        let epoch = q.epoch;
        drop(guard);
        self.peak.fetch_max(peak.to_bits(), Ordering::Relaxed); // non-negative f32 bits sort like the values
        (epoch, done as u64, br)
    }

    /// Play the new track from now on (`drain`, at `at`): drop the rest of the old PCM.
    fn switch_now(q: &mut Queue, at: Instant) {
        let at_end = q.next.is_empty();
        q.s.clear();
        std::mem::swap(&mut q.s, &mut q.next);
        q.marks.clear();
        q.popped = q.pushed;
        q.pushed += q.s.len() as u64;
        q.playing = q.sw.lang.take();
        // The new PCM plays at the switch's speed (a speed change waits for the switch).
        q.speed_marks.clear();
        (q.tail_speed, q.play_speed) = (q.sw.speed, q.sw.speed);
        let gap = q.sw.gap_at.map_or(Duration::ZERO, |g| at.saturating_duration_since(g));
        q.done = Some(SwitchDone { generation: q.generation, at, gap, at_end });
        q.sw = Switch::default();
    }

    /// Count `frames` of clock epoch `epoch` as played at `now`, with the speed changes `br`
    /// among them. Dropped when `reset` started an other epoch since `drain` (the frames
    /// belong to the old origin).
    fn advance(&self, epoch: u64, frames: u64, br: Breaks, now: Instant) {
        let mut a = self.at.lock().unwrap();
        if a.generation != epoch {
            return;
        }
        let base = self.played.fetch_add(frames, Ordering::Relaxed);
        for &(at, speed) in &br.v[..br.n] {
            a.speed_from(base + at, speed);
        }
        a.base = base;
        a.n = frames;
        a.at = Some(now);
    }
}

/// Media time in µs -> position in output frames (rounded).
fn us_to_frames(us: i64) -> i64 {
    ((us as i128 * OUT_RATE as i128 + 500_000).div_euclid(1_000_000)) as i64
}

/// Position in output frames -> media time in µs (rounded).
fn frames_to_us(f: i64) -> i64 {
    ((f as i128 * 1_000_000 + OUT_RATE as i128 / 2).div_euclid(OUT_RATE as i128)) as i64
}

pub struct AudioOut {
    pub pcm: Arc<Pcm>,
    _stream: cpal::Stream,
}

impl AudioOut {
    /// Open the default output at 48 kHz stereo f32 with ~1 s of queue.
    /// With `NFVIEW_AUDIO_STATS=1`, a thread prints signal levels once a second.
    pub fn open() -> Result<Self> {
        let host = cpal::default_host();
        let dev = host.default_output_device().ok_or_else(|| anyhow!("no audio output device"))?;
        let cfg = cpal::StreamConfig {
            channels: OUT_CH as u16,
            sample_rate: OUT_RATE,
            buffer_size: cpal::BufferSize::Default,
        };
        let stats = std::env::var("NFVIEW_AUDIO_STATS").is_ok_and(|v| v == "1");
        let pcm = Arc::new(Pcm::new(OUT_RATE as usize, stats));
        let p = pcm.clone();
        let stream = dev.build_output_stream(
            cfg,
            move |out: &mut [f32], info: &cpal::OutputCallbackInfo| p.fill(out, info),
            |e| eprintln!("[audio] {e}"),
            None,
        )?;
        stream.play()?;
        if stats {
            let w = Arc::downgrade(&pcm);
            std::thread::Builder::new().name("audio-stats".into()).spawn(move || stats_loop(w))?;
        }
        Ok(AudioOut { pcm, _stream: stream })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stereo sine at 1 kHz, `secs` long, amplitude `amp`.
    fn sine(amp: f32, secs: f64) -> Vec<f32> {
        let n = (secs * OUT_RATE as f64) as usize;
        (0..n)
            .flat_map(|i| {
                let v = amp * (2.0 * std::f64::consts::PI * 1000.0 * i as f64 / OUT_RATE as f64).sin() as f32;
                [v, v]
            })
            .collect()
    }

    fn levels(src: &[f32], vol: f32) -> (Option<f64>, Option<f64>, u64) {
        let mut out = vec![0f32; src.len()];
        let (_, ss, so) = scale::<true>(&mut out, src.iter().copied(), vol);
        let frames = (src.len() / OUT_CH) as u64;
        (dbfs(ss, frames), dbfs(so, frames), frames)
    }

    #[test]
    fn sine_half_amplitude_is_minus_9_03() {
        let (src, out, _) = levels(&sine(0.5, 1.0), 1.0);
        let theory = 20.0 * (0.5 / 2f64.sqrt()).log10();
        assert!((theory - -9.03).abs() < 0.01);
        assert!((src.unwrap() - theory).abs() < 0.1, "{src:?}");
        assert!((out.unwrap() - src.unwrap()).abs() < 1e-6);
    }

    #[test]
    fn silence_and_no_frames_print_minus_inf() {
        let (src, out, frames) = levels(&vec![0f32; 9600], 1.0);
        assert_eq!(fmt_db(src), "-inf");
        assert_eq!(fmt_db(out), "-inf");
        assert_eq!(stats_line(1.0, frames, 0.0, 0.0, 1.0, "-"), "stats t=1.000 frames=4800 rms_src=-inf rms_out=-inf gain=1.00 track=-");
        assert_eq!(stats_line(2.5, 0, 0.0, 0.0, 0.0, "de"), "stats t=2.500 frames=0 rms_src=-inf rms_out=-inf gain=0.00 track=de");
        assert_eq!(fmt_db(dbfs(1.0, 0)), "-inf");
    }

    #[test]
    fn half_volume_is_minus_6_02() {
        let (src, out, _) = levels(&sine(0.5, 1.0), 0.5);
        let d = out.unwrap() - src.unwrap();
        assert!((d - -6.02).abs() < 0.05, "{d}");
        let (_, muted, _) = levels(&sine(0.5, 1.0), 0.0);
        assert_eq!(fmt_db(muted), "-inf");
    }

    const LAT: Duration = Duration::from_millis(40);

    /// Play `secs` of queued audio in 10 ms callbacks starting at `t`; returns the time after.
    fn play(p: &Pcm, t: Instant, secs: f64) -> Instant {
        let mut out = vec![0f32; OUT_RATE as usize / 100 * OUT_CH];
        let mut t = t;
        for _ in 0..(secs * 100.0).round() as usize {
            p.fill_at(&mut out, Some(LAT), t);
            t += Duration::from_millis(10);
        }
        t
    }

    #[test]
    fn set_clock_forward() {
        let p = Pcm::new(OUT_RATE as usize * 3, false);
        let t0 = Instant::now();
        p.push(&vec![0.1; OUT_RATE as usize * OUT_CH]);
        let t = play(&p, t0, 0.5);
        assert!((p.clock_at(t) - 0.46).abs() < 0.02, "{}", p.clock_at(t));
        // Seek forward to 300 s: the clock reads 300 at once, before any new callback.
        p.reset(1, 300.0);
        assert_eq!(p.clock_at(t), 300.0);
        assert_eq!(p.played_frames(), 0);
        // New samples: during the output latency the clock stays at 300, never below.
        p.push_gen(1, &vec![0.1; OUT_RATE as usize * 2 * OUT_CH], None);
        let t1 = play(&p, t, 0.02);
        assert_eq!(p.clock_at(t1), 300.0);
        // 1 s after the seek the clock moved about 1 s (minus the latency).
        let t2 = play(&p, t1, 0.98);
        let c = p.clock_at(t2);
        assert!((c - (301.0 - LAT.as_secs_f64())).abs() < 0.02, "{c}");
    }

    #[test]
    fn set_clock_backward() {
        let p = Pcm::new(OUT_RATE as usize * 3, false);
        let t0 = Instant::now();
        p.reset(1, 500.0);
        p.push_gen(1, &vec![0.1; OUT_RATE as usize * 2 * OUT_CH], None);
        let t = play(&p, t0, 1.0);
        assert!(p.clock_at(t) > 500.9);
        // Back to 100 s: the clock goes down (the old maximum does not hold it).
        p.reset(2, 100.0);
        assert_eq!(p.clock_at(t), 100.0);
        p.push_gen(2, &vec![0.1; OUT_RATE as usize * 2 * OUT_CH], None);
        let t2 = play(&p, t, 1.0);
        let c = p.clock_at(t2);
        assert!((100.0..=101.0).contains(&c) && (c - (101.0 - LAT.as_secs_f64())).abs() < 0.02, "{c}");
        // Monotonic within the generation: a smaller latency on a later call can not move it back.
        let c1 = p.clock_at(t2);
        assert!(c1 >= c);
    }

    #[test]
    fn stale_generation_dropped() {
        let p = Pcm::new(OUT_RATE as usize, false);
        p.reset(3, 10.0);
        assert!(!p.push_gen(2, &[0.5; 960], None));
        assert_eq!(p.queued_frames(), 0);
        assert!(p.push_gen(3, &[0.5; 960], None));
        assert_eq!(p.queued_frames(), 480);
        // A producer blocked on a full queue is released by reset and its samples dropped.
        let p = Arc::new(Pcm::new(480, false));
        assert!(p.push_gen(0, &[0.5; 960], None));
        let q = p.clone();
        let h = std::thread::spawn(move || q.push_gen(0, &[0.5; 960], None));
        std::thread::sleep(Duration::from_millis(50));
        p.reset(1, 0.0);
        assert!(!h.join().unwrap());
        assert_eq!(p.queued_frames(), 0);
    }

    #[test]
    fn track_label_follows_playback() {
        let p = Pcm::new(OUT_RATE as usize * 2, false);
        let (en, de): (Arc<str>, Arc<str>) = ("en".into(), "de".into());
        let t = Instant::now();
        p.push_gen(0, &vec![0.1; 4800 * OUT_CH], Some(&en));
        p.push_gen(0, &vec![0.1; 4800 * OUT_CH], Some(&de));
        assert_eq!(p.track(), None);
        let t = play(&p, t, 0.05);
        assert_eq!(p.track().as_deref(), Some("en"));
        // The label changes only when the callback reaches the German samples.
        let t = play(&p, t, 0.06);
        assert_eq!(p.track().as_deref(), Some("de"));
        // After a switch back, the old label stays until new samples play.
        p.reset(1, 1.0);
        p.push_gen(1, &vec![0.1; 4800 * OUT_CH], Some(&en));
        assert_eq!(p.track().as_deref(), Some("de"));
        play(&p, t, 0.01);
        assert_eq!(p.track().as_deref(), Some("en"));
    }

    #[test]
    fn old_generation_frames_not_counted_after_reset() {
        let p = Pcm::new(OUT_RATE as usize * 3, false);
        let t = Instant::now();
        p.reset(1, 10.0);
        p.push_gen(1, &vec![0.1; OUT_RATE as usize * OUT_CH], None);
        let t = play(&p, t, 0.1);
        // A callback takes 10 ms of generation 1; a seek (reset) comes before it counts them.
        let mut out = vec![0f32; OUT_RATE as usize / 100 * OUT_CH];
        let (g, frames, br) = p.drain(&mut out, t);
        assert_eq!((g, frames), (1, 480));
        p.reset(2, 300.0);
        p.advance(g, frames, br, t);
        assert_eq!(p.played_frames(), 0, "old frames not added to the new origin");
        assert_eq!(p.clock_at(t + Duration::from_millis(50)), 300.0);
        // Frames of the new generation count.
        p.push_gen(2, &vec![0.1; OUT_RATE as usize * OUT_CH], None);
        let t2 = play(&p, t, 0.5);
        assert_eq!(p.played_frames(), 24_000);
        assert!((p.clock_at(t2) - (300.5 - LAT.as_secs_f64())).abs() < 0.02, "{}", p.clock_at(t2));
    }

    /// Stereo PCM for media frames `from..to` whose value encodes the frame (`sign` tells
    /// the tracks apart): `sign * (frame - base) * 1e-6`.
    fn ramp(sign: f32, base: i64, from: i64, to: i64) -> Vec<f32> {
        (from..to).flat_map(|f| {
            let v = sign * (f - base) as f32 * 1e-6;
            [v, v]
        }).collect()
    }

    /// Play `n` 10 ms callbacks from `t`; returns the left channel written and the time after.
    fn capture(p: &Pcm, t: Instant, n: usize) -> (Vec<f32>, Instant) {
        let mut out = vec![0f32; OUT_RATE as usize / 100 * OUT_CH];
        let (mut t, mut left) = (t, Vec::new());
        for _ in 0..n {
            p.fill_at(&mut out, Some(LAT), t);
            left.extend(out.iter().step_by(OUT_CH));
            t += Duration::from_millis(10);
        }
        (left, t)
    }

    const BASE: i64 = 480_000; // 10 s

    /// Old track (positive ramp) queued from 10 s, then a switch to generation 1.
    fn switching(old_frames: i64) -> (Pcm, Arc<str>, Arc<str>) {
        let p = Pcm::new(OUT_RATE as usize, false);
        let (en, de): (Arc<str>, Arc<str>) = ("en".into(), "de".into());
        p.reset(0, 10.0);
        assert!(p.push_gen(0, &ramp(1.0, BASE, BASE, BASE + old_frames), Some(&en)));
        (p, en, de)
    }

    #[test]
    fn switch_at_first_new_sample() {
        // 0.5 s of the old track queued; the new track is ready from 10.3 s.
        let (p, _, de) = switching(24_000);
        let t = Instant::now();
        let (_, t) = capture(&p, t, 10); // 0.1 s played: head at 10.1 s
        let end = p.begin_switch(1);
        assert_eq!(end, 10_500_000, "end of the old PCM");
        let start = BASE + 14_400; // 10.3 s
        assert!(p.push_at(1, Some(frames_to_us(start)), &ramp(-1.0, BASE, start, start + 9_600), Some(&de)));
        assert!(!p.push_gen(0, &[0.5; 960], None), "old generation not taken any more");
        assert_eq!(p.fill_frames(), 9_600);
        assert_eq!(p.queued_frames(), 19_200 + 9_600);
        let c0 = p.clock_at(t);
        let (left, t2) = capture(&p, t, 41);
        // Frame k of this capture is media frame BASE + 4800 + k: the old track up to 10.3 s,
        // then the new one from exactly its first sample (no frame lost or repeated).
        for (k, v) in left.iter().enumerate().take(9_600 + 9_600) {
            let f = 4_800 + k as i64;
            let want = if f < 14_400 { f as f32 * 1e-6 } else { -(f as f32) * 1e-6 };
            assert_eq!(*v, want, "frame {f}");
        }
        assert!(left[19_200..].iter().all(|v| *v == 0.0), "new PCM ended: silence");
        let d = p.switch_done(1).expect("switch done");
        assert_eq!(d.gap, Duration::ZERO);
        assert_eq!(d.at, t + Duration::from_millis(200), "switch at the callback that reaches 10.3 s");
        assert_eq!(p.track().as_deref(), Some("de"));
        // The clock went on without a step: 0.3 s of real frames played, nothing dropped.
        assert_eq!(p.played_frames(), 4_800 + 19_200);
        let c = p.clock_at(t2);
        assert!(c > c0 && (c - (10.5 - LAT.as_secs_f64())).abs() < 0.011, "{c}");
        assert!(p.switch_done(0).is_none());
    }

    #[test]
    fn switch_drops_new_samples_before_the_clock() {
        // The new track comes late: its first samples are before the play position.
        let (p, _, de) = switching(48_000);
        let t = Instant::now();
        p.begin_switch(1);
        let (_, t) = capture(&p, t, 20); // head at 10.2 s
        let start = BASE + 4_800; // 10.1 s
        p.push_at(1, Some(frames_to_us(start)), &ramp(-1.0, BASE, start, start + 9_600), Some(&de));
        let (left, _) = capture(&p, t, 1);
        // The first sample written is media frame 10.2 s of the new track.
        assert_eq!(left[0], -(9_600f32) * 1e-6);
        assert_eq!(left[479], -(10_079f32) * 1e-6);
        assert_eq!(p.switch_done(1).unwrap().gap, Duration::ZERO);
        assert_eq!(p.queued_frames(), 9_600 - 4_800 - 480, "old PCM and late new samples dropped");
        assert_eq!(p.played_frames(), 10_080);
    }

    #[test]
    fn old_pcm_runs_out_first_waits() {
        // 0.1 s of the old track; the new one comes after it ran out.
        let (p, _, de) = switching(4_800);
        let t = Instant::now();
        let end = p.begin_switch(1);
        let (_, t) = capture(&p, t, 10);
        let c0 = p.clock_at(t);
        let played = p.played_frames();
        assert_eq!(played, 4_800);
        // Not ready yet (less than SWITCH_READY_FRAMES): the clock stays.
        let start = us_to_frames(end);
        p.push_at(1, Some(end), &ramp(-1.0, BASE, start, start + 2_400), Some(&de));
        let (left, t1) = capture(&p, t, 5);
        assert!(left.iter().all(|v| *v == 0.0));
        assert_eq!(p.played_frames(), played, "clock stopped");
        assert!(p.switch_done(1).is_none());
        assert_eq!(p.clock_at(t1), c0, "clock stopped");
        // Ready: the new track starts where the old one ended.
        p.push_gen(1, &ramp(-1.0, BASE, start + 2_400, start + 9_600), Some(&de));
        let (left, _) = capture(&p, t1, 1);
        assert_eq!(left[0], -(4_800f32) * 1e-6);
        let d = p.switch_done(1).unwrap();
        assert_eq!(d.gap, Duration::from_millis(50), "the old PCM ran out at t+100 ms, the switch came at t+150 ms");
        assert_eq!(p.played_frames(), played + 480);
        // A short end of the new track counts as ready too.
        let (p, _, de) = switching(480);
        let end = p.begin_switch(2);
        p.push_at(2, Some(end), &[-0.25; 200], Some(&de));
        capture(&p, t, 1);
        assert!(p.switch_done(2).is_none());
        p.end_gen(2);
        let (left, _) = capture(&p, t, 1);
        assert_eq!((left[0], left[99], left[100]), (-0.25, -0.25, 0.0));
        assert!(p.switch_done(2).is_some());
    }

    #[test]
    fn switch_completes_at_end_without_new_samples() {
        // TD-SWITCH-END: the switch target is after the end of the stream, so the new
        // generation ends without a sample. The old PCM plays out, then the switch completes.
        let (p, en, de) = switching(4_800);
        let t = Instant::now();
        let end = p.begin_switch(1);
        assert!(p.push_at(1, Some(end), &[], Some(&de)), "all samples cut before the target");
        p.end_gen(1);
        assert!(p.switch_done(1).is_none(), "the old PCM is still queued");
        let (left, t1) = capture(&p, t, 5);
        assert!(left[0] == 0.0 && left[1..].iter().all(|v| *v > 0.0), "the old track plays on");
        assert!(p.switch_done(1).is_none());
        // The old PCM runs out at the end of the 10th callback (t + 100 ms).
        let (left, t2) = capture(&p, t1, 5);
        assert!(left.iter().all(|v| *v > 0.0));
        let d = p.switch_done(1).expect("switch done at end");
        assert_eq!((d.at, d.gap, d.at_end), (t + Duration::from_millis(100), Duration::ZERO, true));
        assert_eq!(p.track().as_deref(), Some("de"));
        assert_eq!(p.queued_frames(), 0);
        assert_eq!(p.played_frames(), 4_800);
        // Silence after the end; the clock stays.
        let (left, _) = capture(&p, t2, 2);
        assert!(left.iter().all(|v| *v == 0.0));
        assert_eq!(p.played_frames(), 4_800);
        // A seek back (reset): the new track plays, no state of the switch is left.
        p.reset(2, 10.0);
        assert!(p.push_gen(2, &vec![-0.5; 4_800 * OUT_CH], Some(&de)));
        assert!(!p.push_gen(1, &[0.5; 960], Some(&en)));
        let (left, _) = capture(&p, t2, 1);
        assert!(left.iter().all(|v| *v == -0.5));
        assert_eq!(p.track().as_deref(), Some("de"));
        assert!(p.switch_done(2).is_none(), "a seek is not a switch");
        assert_eq!(p.fill_frames(), 4_800 - 480);
    }

    #[test]
    fn switch_at_end_after_the_old_pcm_ran_out() {
        // The old PCM ran out before the new generation ended: the switch completes at
        // `end_gen`, with the real gap, so no queued PCM means no switch in progress.
        let (p, _, de) = switching(480);
        let t = Instant::now() - Duration::from_secs(1);
        p.begin_switch(1);
        capture(&p, t, 2); // runs out at t + 10 ms
        assert!(p.switch_done(1).is_none());
        // The decoder's last push (flush) is empty: every sample is before the target.
        p.push_gen(1, &[], Some(&de));
        let before = Instant::now();
        p.end_gen(1);
        let d = p.switch_done(1).expect("switch done");
        assert!(d.at_end && d.at >= before, "{d:?}");
        assert!(d.gap >= Duration::from_millis(990) && d.gap == d.at - (t + Duration::from_millis(10)), "{d:?}");
        assert_eq!(p.track().as_deref(), Some("de"));
        // New samples all before the play position (dropped), then the end: at end too.
        let (p, _, de) = switching(9_600);
        p.begin_switch(2);
        let (_, t1) = capture(&p, t, 10); // head at 10.1 s
        p.push_at(2, Some(10_000_000), &vec![-0.5; 2_400 * OUT_CH], Some(&de));
        p.end_gen(2);
        let (left, _) = capture(&p, t1, 10);
        assert!(left.iter().all(|v| *v > 0.0), "the old track plays out");
        let d = p.switch_done(2).expect("switch done");
        assert!(d.at_end && d.gap == Duration::ZERO, "{d:?}");
        assert_eq!(p.queued_frames(), 0);
    }

    #[test]
    fn switch_cancelled_by_new_generation() {
        let (p, _, de) = switching(24_000);
        let t = Instant::now();
        p.begin_switch(1);
        p.push_at(1, Some(10_100_000), &vec![-0.5; 9_600 * OUT_CH], Some(&de));
        // A second switch: the PCM of generation 1 is dropped and not taken any more.
        let end = p.begin_switch(2);
        assert_eq!(end, 10_500_000);
        assert_eq!(p.fill_frames(), 0);
        assert!(!p.push_gen(1, &[-0.5; 960], Some(&de)));
        let (left, t) = capture(&p, t, 20);
        assert!(left.iter().all(|v| *v >= 0.0), "only the old track plays");
        assert!(p.switch_done(1).is_none());
        // A seek (reset) cancels the switch to generation 2.
        p.push_at(2, Some(10_250_000), &vec![-0.5; 4_800 * OUT_CH], Some(&de));
        p.reset(3, 50.0);
        assert!(!p.push_gen(2, &[-0.5; 960], Some(&de)));
        assert_eq!(p.queued_frames(), 0);
        assert!(p.push_gen(3, &vec![0.75; 4_800 * OUT_CH], None));
        let (left, _) = capture(&p, t, 1);
        assert!(left.iter().all(|v| *v == 0.75));
        assert!(p.switch_done(2).is_none());
        assert_eq!(p.track().as_deref(), Some("en"));
    }

    #[test]
    fn switch_respects_the_queue_cap() {
        // Old and new PCM together stay within the cap (REQ-PLAY-103).
        let p = Arc::new(Pcm::new(4_800, false));
        p.reset(0, 0.0);
        assert!(p.push_gen(0, &vec![0.1; 4_800 * OUT_CH], None));
        p.begin_switch(1);
        let q = p.clone();
        let h = std::thread::spawn(move || q.push_at(1, Some(100_000), &vec![-0.1; 960 * OUT_CH], None));
        std::thread::sleep(Duration::from_millis(50));
        assert!(!h.is_finished(), "blocked while the old PCM fills the cap");
        capture(&p, Instant::now(), 2);
        assert!(h.join().unwrap());
        assert!(p.queued_max_frames() <= 4_800);
    }

    #[test]
    fn frames_us_round_trip() {
        assert_eq!(us_to_frames(10_300_000), 494_400);
        assert_eq!(frames_to_us(494_400), 10_300_000);
        assert_eq!(us_to_frames(frames_to_us(12_345)), 12_345);
        assert_eq!(us_to_frames(0), 0);
    }

    #[test]
    fn stats_take_resets() {
        let st = Stats::default();
        st.add(1.5, 0.5, 10);
        st.add(1.0, 0.25, 5);
        assert_eq!(st.take(), (15, 2.5, 0.75));
        assert_eq!(st.take(), (0, 0.0, 0.0));
    }

    /// UX-SPEED: PCM pushed at 1.5x moves the clock 1.5 s of media per second of output,
    /// at 0.5x 0.5 s. The clock follows the speed of the samples heard (after the latency).
    #[test]
    fn clock_runs_at_the_speed_of_the_samples() {
        for speed in [0.5, 1.5] {
            let p = Pcm::new(OUT_RATE as usize * 3, false);
            p.reset(0, 10.0);
            assert_eq!(p.respeed(1, RESPEED_KEEP, speed), Respeed::Set, "other generation: nothing queued");
            assert!(p.push_gen(0, &vec![0.1; OUT_RATE as usize * 2 * OUT_CH], None));
            let t = play(&p, Instant::now(), 0.5);
            let c0 = p.clock_at(t);
            let t = play(&p, t, 1.0);
            let c1 = p.clock_at(t);
            assert!((c1 - c0 - speed).abs() < 0.005, "speed {speed}: {c0} -> {c1}");
        }
    }

    const RESPEED_KEEP: usize = OUT_RATE as usize / 10;

    /// A speed change: the queued PCM after 0.1 s is dropped at the media time of the cut, the
    /// decode thread pushes it again at the new speed, the clock goes on without a jump and
    /// changes its rate when the new samples are heard.
    #[test]
    fn respeed_cuts_the_queue_and_the_clock_does_not_jump() {
        let p = Pcm::new(OUT_RATE as usize * 3, false);
        p.reset(0, 0.0);
        let en: Arc<str> = Arc::from("en");
        assert!(p.push_gen(0, &vec![0.1; OUT_RATE as usize * OUT_CH], Some(&en)));
        let t = play(&p, Instant::now(), 0.3);
        // Queued: 0.7 s at 1x, from media 0.3 s. Keep 0.1 s: cut at 0.4 s.
        assert_eq!(p.respeed(0, RESPEED_KEEP, 1.5), Respeed::Cut(400_000));
        assert_eq!(p.queued_frames(), RESPEED_KEEP);
        // The rest (0.6 s of media) again at 1.5x: 0.4 s of output.
        assert!(p.push_at(0, Some(400_000), &vec![0.2; OUT_RATE as usize * 4 / 10 * OUT_CH], Some(&en)));
        // Steps of 10 ms: no jump (at most 1.5 x 10 ms, and a little for the interpolation).
        let (mut t, mut last) = (t, p.clock_at(t));
        let mut steps = Vec::new();
        for _ in 0..40 {
            t = play(&p, t, 0.01);
            let c = p.clock_at(t);
            steps.push(c - last);
            assert!(c - last >= 0.0 && c - last <= 0.0151, "{last} -> {c}");
            last = c;
        }
        // 1x before the new samples are heard, 1.5x after.
        assert!((steps[2] - 0.01).abs() < 1e-6, "{steps:?}");
        assert!((steps[30] - 0.015).abs() < 1e-6, "{steps:?}");
        // All played: media time 1.0 s less the output latency at 1.5x.
        let t = play(&p, t, 0.2);
        let c = p.clock_at(t);
        assert!((c - (1.0 - 1.5 * LAT.as_secs_f64())).abs() < 0.002, "{c}");
        assert_eq!(p.track().as_deref(), Some("en"));
    }

    /// During a track switch the speed waits; the switch end media time counts the speed.
    #[test]
    fn respeed_waits_for_a_switch() {
        let p = Pcm::new(OUT_RATE as usize * 3, false);
        p.reset(0, 0.0);
        assert_eq!(p.respeed(0, RESPEED_KEEP, 1.5), Respeed::Cut(0));
        assert!(p.push_gen(0, &vec![0.1; OUT_RATE as usize * OUT_CH], None));
        // 1 s of output at 1.5x ends at media 1.5 s.
        assert_eq!(p.begin_switch(1), 1_500_000);
        assert_eq!(p.respeed(1, RESPEED_KEEP, 1.0), Respeed::Later);
    }
}
