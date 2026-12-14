//! AAC / HE-AAC decode (libavcodec) + resample to f32 stereo 48 kHz (libswresample),
//! and cpal output with a sample-counting clock. Decrypted audio stays in memory.

use crate::av_sys::*;
use anyhow::{anyhow, bail, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub const OUT_RATE: u32 = 48_000;
pub const OUT_CH: usize = 2;
const EAGAIN: i32 = -11;
const AVERROR_EOF: i32 = -0x2046_4F45;

pub struct AacDecoder {
    ctx: *mut AVCodecContext,
    pkt: *mut AVPacket,
    frame: *mut AVFrame,
    swr: *mut SwrContext,
    buf: Vec<u8>,
}

unsafe impl Send for AacDecoder {}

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
                let mut optr = out.as_mut_ptr().add(start) as *mut u8;
                let n = swr_convert(self.swr, &mut optr, cap as i32, f.extended_data as *mut *const u8, f.nb_samples);
                if n < 0 { bail!("swr_convert {n}"); }
                out.truncate(start + n as usize * OUT_CH);
                av_frame_unref(self.frame);
            }
            Ok(())
        }
    }
}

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

/// Shared PCM queue between producer threads and the cpal callback.
pub struct Pcm {
    q: Mutex<VecDeque<f32>>,
    space: Condvar,
    cap: usize,
    /// Frames (per-channel samples) handed to the device so far.
    played: AtomicU64,
    /// Where the device clock was at the last callback, for interpolation.
    at: Mutex<ClockAt>,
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
    /// Last value returned by `clock` (f64 bits), so the clock never goes back.
    last_clock: AtomicU64,
    pub paused: AtomicBool,
    pub volume: Mutex<f32>,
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

/// One `[audio] stats` line (without the prefix).
fn stats_line(t: f64, frames: u64, src_sq: f64, out_sq: f64, gain: f32) -> String {
    format!(
        "stats t={t:.3} frames={frames} rms_src={} rms_out={} gain={gain:.2} track=-",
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
        eprintln!("[audio] {}", stats_line(t, frames, ss, so, gain));
        if !heard && dbfs(so, frames).is_some_and(|d| d > SOUND_DBFS) {
            heard = true;
            let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
            eprintln!("[audio] first sound unix={:.3} t={t:.3}", unix.as_secs_f64());
        }
    }
}

#[derive(Clone, Copy)]
struct ClockAt {
    /// `played` before the last callback.
    base: u64,
    /// Real frames written by the last callback.
    n: u64,
    at: Option<Instant>,
}

impl Pcm {
    fn new(cap_frames: usize, stats: bool) -> Self {
        Pcm {
            q: Mutex::new(VecDeque::new()),
            space: Condvar::new(),
            cap: cap_frames * OUT_CH,
            played: AtomicU64::new(0),
            at: Mutex::new(ClockAt { base: 0, n: 0, at: None }),
            latency_us: AtomicU64::new(0),
            latency_src: AtomicU8::new(0),
            peak: AtomicU32::new(0),
            queued_max: AtomicUsize::new(0),
            stopped: AtomicBool::new(false),
            last_clock: AtomicU64::new(0),
            paused: AtomicBool::new(false),
            volume: Mutex::new(1.0),
            stats: stats.then(Stats::default),
        }
    }

    /// Push samples; blocks while the queue would grow past `cap` (1 s).
    /// Returns at once after `stop`.
    pub fn push(&self, s: &[f32]) {
        let mut q = self.q.lock().unwrap();
        while !q.is_empty() && q.len() + s.len() > self.cap {
            if self.stopped.load(Ordering::SeqCst) {
                return;
            }
            q = self.space.wait_timeout(q, Duration::from_millis(100)).unwrap().0;
        }
        if self.stopped.load(Ordering::SeqCst) {
            return;
        }
        q.extend(s.iter().copied());
        self.queued_max.fetch_max(q.len() / OUT_CH, Ordering::Relaxed);
    }
    /// Wake and release producers blocked in `push`; later pushes are dropped.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        let _q = self.q.lock().unwrap();
        self.space.notify_all();
    }
    pub fn clear(&self) {
        self.q.lock().unwrap().clear();
        self.space.notify_all();
    }
    pub fn queued_frames(&self) -> usize {
        self.q.lock().unwrap().len() / OUT_CH
    }
    /// Largest queue length seen so far, in frames.
    pub fn queued_max_frames(&self) -> usize {
        self.queued_max.load(Ordering::Relaxed)
    }
    /// Frames handed to the device so far (0 = output has not started).
    pub fn played_frames(&self) -> u64 {
        self.played.load(Ordering::Relaxed)
    }
    /// Seconds of audio actually heard: frames handed to the device, minus the output
    /// latency, interpolated with the wall clock since the last callback. Never negative.
    /// Monotonic: never less than the last returned value (the latency can change between
    /// callbacks, and pause and resume must not move it back).
    pub fn clock(&self) -> f64 {
        let a = *self.at.lock().unwrap();
        let Some(at) = a.at else { return 0.0 };
        let rate = OUT_RATE as f64;
        let since = at.elapsed().as_secs_f64().min(a.n as f64 / rate);
        let lat = self.latency_us.load(Ordering::Relaxed) as f64 / 1e6;
        let c = (a.base as f64 / rate + since - lat).max(0.0);
        // Non-negative f64 bits sort like the values.
        let last = self.last_clock.fetch_max(c.to_bits(), Ordering::Relaxed);
        c.max(f64::from_bits(last))
    }
    pub fn set_clock(&self, secs: f64) {
        let f = (secs * OUT_RATE as f64) as u64;
        self.played.store(f, Ordering::Relaxed);
        *self.at.lock().unwrap() = ClockAt { base: f, n: 0, at: Some(Instant::now()) };
        self.last_clock.store(secs.max(0.0).to_bits(), Ordering::Relaxed);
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
        let now = Instant::now();
        let ts = info.timestamp();
        match ts.playback.checked_duration_since(ts.callback) {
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
        let vol = *self.volume.lock().unwrap();
        let mut q = self.q.lock().unwrap();
        let n = out.len().min(q.len());
        let frames = (n / OUT_CH) as u64;
        let peak = match &self.stats {
            Some(st) => {
                let (peak, ss, so) = scale::<true>(out, q.drain(..n), vol);
                st.add(ss, so, frames);
                peak
            }
            None => scale::<false>(out, q.drain(..n), vol).0,
        };
        out[n..].fill(0.0);
        drop(q);
        self.peak.fetch_max(peak.to_bits(), Ordering::Relaxed); // non-negative f32 bits sort like the values
        let base = self.played.fetch_add(frames, Ordering::Relaxed);
        *self.at.lock().unwrap() = ClockAt { base, n: frames, at: Some(now) };
        self.space.notify_all();
    }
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
        assert_eq!(stats_line(1.0, frames, 0.0, 0.0, 1.0), "stats t=1.000 frames=4800 rms_src=-inf rms_out=-inf gain=1.00 track=-");
        assert_eq!(stats_line(2.5, 0, 0.0, 0.0, 0.0), "stats t=2.500 frames=0 rms_src=-inf rms_out=-inf gain=0.00 track=-");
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

    #[test]
    fn stats_take_resets() {
        let st = Stats::default();
        st.add(1.5, 0.5, 10);
        st.add(1.0, 0.25, 5);
        assert_eq!(st.take(), (15, 2.5, 0.75));
        assert_eq!(st.take(), (0, 0.0, 0.0));
    }
}
