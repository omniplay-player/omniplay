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
    fn new(cap_frames: usize) -> Self {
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
        let mut peak = 0f32;
        for (o, s) in out.iter_mut().zip(q.drain(..n)) {
            *o = (s * vol).clamp(-1.0, 1.0);
            peak = peak.max(o.abs());
        }
        out[n..].fill(0.0);
        drop(q);
        self.peak.fetch_max(peak.to_bits(), Ordering::Relaxed); // non-negative f32 bits sort like the values
        let frames = (n / OUT_CH) as u64;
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
    pub fn open() -> Result<Self> {
        let host = cpal::default_host();
        let dev = host.default_output_device().ok_or_else(|| anyhow!("no audio output device"))?;
        let cfg = cpal::StreamConfig {
            channels: OUT_CH as u16,
            sample_rate: OUT_RATE,
            buffer_size: cpal::BufferSize::Default,
        };
        let pcm = Arc::new(Pcm::new(OUT_RATE as usize));
        let p = pcm.clone();
        let stream = dev.build_output_stream(
            cfg,
            move |out: &mut [f32], info: &cpal::OutputCallbackInfo| p.fill(out, info),
            |e| eprintln!("[audio] {e}"),
            None,
        )?;
        stream.play()?;
        Ok(AudioOut { pcm, _stream: stream })
    }
}
