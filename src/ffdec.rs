//! Minimal libavcodec H.264 decoder (bindgen binding, in-process).
//! Input: AVC (length-prefixed) samples + avcC extradata. Output: packed I420.

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals, dead_code, unnecessary_transmutes, clippy::all)]
mod sys {
    include!(concat!(env!("OUT_DIR"), "/av.rs"));
}

use crate::cdm::VideoFrame;
use anyhow::{bail, Result};
use sys::*;

const EAGAIN: i32 = -11;
const AVERROR_EOF: i32 = -0x2046_4F45; // FFERRTAG('E','O','F',' ')

pub struct H264 {
    ctx: *mut AVCodecContext,
    pkt: *mut AVPacket,
    frame: *mut AVFrame,
    buf: Vec<u8>,
}

impl H264 {
    /// `threads` = 0 lets libavcodec pick (one per core).
    pub fn new(avcc: &[u8], threads: i32) -> Result<Self> {
        unsafe {
            let codec = avcodec_find_decoder(AVCodecID::AV_CODEC_ID_H264);
            if codec.is_null() { bail!("no H.264 decoder"); }
            let ctx = avcodec_alloc_context3(codec);
            let pad = AV_INPUT_BUFFER_PADDING_SIZE as usize;
            let ed = av_mallocz(avcc.len() + pad) as *mut u8;
            std::ptr::copy_nonoverlapping(avcc.as_ptr(), ed, avcc.len());
            (*ctx).extradata = ed;
            (*ctx).extradata_size = avcc.len() as i32;
            (*ctx).thread_count = threads;
            let rc = avcodec_open2(ctx, codec, std::ptr::null_mut());
            if rc < 0 { bail!("avcodec_open2 {rc}"); }
            Ok(H264 { ctx, pkt: av_packet_alloc(), frame: av_frame_alloc(), buf: Vec::new() })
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
                let (w, h) = (f.width as usize, f.height as usize);
                let (cw, ch) = ((w + 1) / 2, (h + 1) / 2);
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

impl Drop for H264 {
    fn drop(&mut self) {
        unsafe {
            av_frame_free(&mut self.frame);
            av_packet_free(&mut self.pkt);
            avcodec_free_context(&mut self.ctx);
        }
    }
}
