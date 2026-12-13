//! AAC / HE-AAC decode (libavcodec) + resample to f32 stereo 48 kHz (libswresample),
//! and cpal output with a sample-counting clock. Decrypted audio stays in memory.

use crate::av_sys::*;
use anyhow::{anyhow, bail, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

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
    pub paused: AtomicBool,
    pub volume: Mutex<f32>,
}

impl Pcm {
    /// Push samples; blocks while more than `cap` samples are queued.
    pub fn push(&self, s: &[f32]) {
        let mut q = self.q.lock().unwrap();
        while q.len() > self.cap {
            q = self.space.wait(q).unwrap();
        }
        q.extend(s.iter().copied());
    }
    pub fn clear(&self) {
        self.q.lock().unwrap().clear();
        self.space.notify_all();
    }
    pub fn queued_frames(&self) -> usize {
        self.q.lock().unwrap().len() / OUT_CH
    }
    /// Seconds of audio actually played (device clock).
    pub fn clock(&self) -> f64 {
        self.played.load(Ordering::Relaxed) as f64 / OUT_RATE as f64
    }
    pub fn set_clock(&self, secs: f64) {
        self.played.store((secs * OUT_RATE as f64) as u64, Ordering::Relaxed);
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
        let pcm = Arc::new(Pcm {
            q: Mutex::new(VecDeque::new()),
            space: Condvar::new(),
            cap: OUT_RATE as usize * OUT_CH,
            played: AtomicU64::new(0),
            paused: AtomicBool::new(false),
            volume: Mutex::new(1.0),
        });
        let p = pcm.clone();
        let stream = dev.build_output_stream(
            cfg,
            move |out: &mut [f32], _| {
                if p.paused.load(Ordering::Relaxed) {
                    out.fill(0.0);
                    return;
                }
                let vol = *p.volume.lock().unwrap();
                let mut q = p.q.lock().unwrap();
                let n = out.len().min(q.len());
                for (o, s) in out.iter_mut().zip(q.drain(..n)) {
                    *o = s * vol;
                }
                out[n..].fill(0.0);
                drop(q);
                p.played.fetch_add((n / OUT_CH) as u64, Ordering::Relaxed);
                p.space.notify_all();
            },
            |e| eprintln!("[audio] {e}"),
            None,
        )?;
        stream.play()?;
        Ok(AudioOut { pcm, _stream: stream })
    }
}
