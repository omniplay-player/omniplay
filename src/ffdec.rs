//! Minimal libavcodec H.264 decoder (bindgen binding, in-process).
//! Input: AVC (length-prefixed) samples + avcC extradata. Output: packed I420.


use crate::cdm::VideoFrame;
use anyhow::{bail, Result};
#[cfg(not(windows))]
use crate::av_sys::*;

#[cfg(not(windows))]
const AV_PIX_FMT_YUV420P: i32 = 0;
#[cfg(not(windows))]
const AV_PIX_FMT_YUVJ420P: i32 = 12;
#[cfg(not(windows))]
const EAGAIN: i32 = -11;
#[cfg(not(windows))]
const AVERROR_EOF: i32 = -0x2046_4F45; // FFERRTAG('E','O','F',' ')

#[cfg(not(windows))]
pub struct VideoDec {
    ctx: *mut AVCodecContext,
    pkt: *mut AVPacket,
    frame: *mut AVFrame,
    buf: Vec<u8>,
}

#[cfg(not(windows))]
impl VideoDec {
    /// `threads` = 0 lets libavcodec pick (one per core).
    pub fn new_h264(avcc: &[u8], threads: i32) -> Result<Self> {
        unsafe {
            let codec = avcodec_find_decoder(AVCodecID::AV_CODEC_ID_H264);
            if codec.is_null() { bail!("no H.264 decoder"); }
            Self::open(codec, avcc, threads)
        }
    }

    /// AV1 decoder (`libdav1d`, else `libaom-av1`). `av1c`: the `av1C` record as extradata.
    pub fn new_av1(av1c: &[u8], threads: i32) -> Result<Self> {
        unsafe {
            let codec = av1_decoder();
            if codec.is_null() { bail!("no AV1 decoder"); }
            Self::open(codec, av1c, threads)
        }
    }

    unsafe fn open(codec: *const AVCodec, avcc: &[u8], threads: i32) -> Result<Self> {
        unsafe {
            let ctx = avcodec_alloc_context3(codec);
            let pad = AV_INPUT_BUFFER_PADDING_SIZE as usize;
            let ed = av_mallocz(avcc.len() + pad) as *mut u8;
            std::ptr::copy_nonoverlapping(avcc.as_ptr(), ed, avcc.len());
            (*ctx).extradata = ed;
            (*ctx).extradata_size = avcc.len() as i32;
            (*ctx).thread_count = threads;
            let rc = avcodec_open2(ctx, codec, std::ptr::null_mut());
            if rc < 0 {
                avcodec_free_context(&mut { ctx });
                bail!("avcodec_open2 {rc}");
            }
            Ok(VideoDec { ctx, pkt: av_packet_alloc(), frame: av_frame_alloc(), buf: Vec::new() })
        }
    }

    /// Decode one sample (`None` = flush). Pushes every finished picture.
    pub fn decode(&mut self, data: Option<&[u8]>, pts: i64, out: &mut Vec<VideoFrame>) -> Result<()> {
        unsafe {
            let rc = match data {
                Some(d) => {
                    self.buf.clear();
                    self.buf.extend_from_slice(d);
                    self.buf.resize(d.len() + AV_INPUT_BUFFER_PADDING_SIZE as usize, 0);
                    (*self.pkt).data = self.buf.as_mut_ptr();
                    (*self.pkt).size = d.len() as i32;
                    (*self.pkt).pts = pts;
                    avcodec_send_packet(self.ctx, self.pkt)
                }
                None => avcodec_send_packet(self.ctx, std::ptr::null()),
            };
            if rc < 0 && rc != EAGAIN && !(data.is_none() && rc == AVERROR_EOF) { bail!("send_packet {rc}"); }
            loop {
                let rc = avcodec_receive_frame(self.ctx, self.frame);
                if rc == EAGAIN || rc == AVERROR_EOF { break; }
                if rc < 0 { bail!("receive_frame {rc}"); }
                let f = &*self.frame;
                // The copy below is 8 bit 4:2:0 only (yuv420p, or the full-range yuvj420p).
                if f.format != AV_PIX_FMT_YUV420P && f.format != AV_PIX_FMT_YUVJ420P {
                    let name = av_get_pix_fmt_name(f.format);
                    let name = if name.is_null() { format!("#{}", f.format) } else { std::ffi::CStr::from_ptr(name).to_string_lossy().into_owned() };
                    av_frame_unref(self.frame);
                    bail!("unsupported pixel format {name} (8 bit 4:2:0 only)");
                }
                let (w, h) = (f.width as usize, f.height as usize);
                let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
                let mut v = Vec::with_capacity(w * h + 2 * cw * ch);
                for p in 0..3 {
                    let (pw, ph) = if p == 0 { (w, h) } else { (cw, ch) };
                    for row in 0..ph {
                        let src = f.data[p].add(row * f.linesize[p] as usize);
                        v.extend_from_slice(std::slice::from_raw_parts(src, pw));
                    }
                }
                out.push(VideoFrame { ts: f.pts, width: w as u32, height: h as u32, data: v });
                av_frame_unref(self.frame);
            }
            Ok(())
        }
    }
}

#[cfg(not(windows))]
fn av1_decoder() -> *const AVCodec {
    unsafe {
        // libav's own `av1` decoder needs a hardware device: it opens, then fails to decode.
        let d = avcodec_find_decoder_by_name(c"libdav1d".as_ptr());
        if d.is_null() { avcodec_find_decoder_by_name(c"libaom-av1".as_ptr()) } else { d }
    }
}

/// True when a decoder for AV1 exists (`libdav1d` or `libaom-av1`).
#[cfg(not(windows))]
pub fn av1_available() -> bool {
    !av1_decoder().is_null()
}

#[cfg(windows)]
pub fn av1_available() -> bool {
    false
}

#[cfg(not(windows))]
impl Drop for VideoDec {
    fn drop(&mut self) {
        unsafe {
            av_frame_free(&mut self.frame);
            av_packet_free(&mut self.pkt);
            avcodec_free_context(&mut self.ctx);
        }
    }
}

/// Windows: build only (PUB-REPO). No libav.
#[cfg(windows)]
pub struct VideoDec;

#[cfg(windows)]
impl VideoDec {
    pub fn new_h264(_avcc: &[u8], _threads: i32) -> Result<Self> {
        bail!("此平台不支援")
    }

    pub fn new_av1(_av1c: &[u8], _threads: i32) -> Result<Self> {
        bail!("此平台不支援")
    }

    pub fn decode(&mut self, _data: Option<&[u8]>, _pts: i64, _out: &mut Vec<VideoFrame>) -> Result<()> {
        bail!("此平台不支援")
    }
}
