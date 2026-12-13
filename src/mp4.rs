//! Minimal fragmented-MP4 (CENC) handling for playback.
//! Reads a stream box by box, decrypts each sample in place through a
//! `decrypt` callback (the CDM), and turns protection boxes into `free`
//! boxes so a regular demuxer sees clear media. Box sizes never change,
//! so sidx/trun offsets stay valid. Output stays in memory.

use anyhow::{bail, Context, Result};
use std::io::Read;

const PIFF_SENC: [u8; 16] = [0xa2, 0x39, 0x4f, 0x52, 0x5a, 0x9b, 0x4f, 0x14, 0xa2, 0x44, 0x6c, 0x42, 0x7c, 0x64, 0x8d, 0xf4];

#[derive(Clone, Debug)]
pub struct TrackCrypto {
    pub scheme: [u8; 4], // b"cenc" or b"cbcs"
    pub kid: [u8; 16],
    pub iv_size: u8,
    pub const_iv: Vec<u8>,
    pub crypt: u32,
    pub skip: u32,
}

pub struct EncSample<'a> {
    pub data: &'a [u8],
    pub kid: &'a [u8],
    pub iv: &'a [u8],     // padded to 16 bytes
    pub subs: &'a [u32],  // (clear, cipher) pairs; empty = whole sample encrypted
    pub crypto: &'a TrackCrypto,
}

fn be32(b: &[u8], o: usize) -> u32 { u32::from_be_bytes(b[o..o + 4].try_into().unwrap()) }
fn be16(b: &[u8], o: usize) -> u16 { u16::from_be_bytes(b[o..o + 2].try_into().unwrap()) }
fn be64(b: &[u8], o: usize) -> u64 { u64::from_be_bytes(b[o..o + 8].try_into().unwrap()) }

/// (type, start, header_len, end) for each child box in buf[from..to].
fn children(buf: &[u8], from: usize, to: usize) -> Vec<([u8; 4], usize, usize, usize)> {
    let mut v = Vec::new();
    let mut p = from;
    while p + 8 <= to {
        let mut size = be32(buf, p) as usize;
        let t: [u8; 4] = buf[p + 4..p + 8].try_into().unwrap();
        let mut hl = 8;
        if size == 1 {
            size = be64(buf, p + 8) as usize;
            hl = 16;
        } else if size == 0 {
            size = to - p;
        }
        if size < hl || p + size > to {
            break;
        }
        v.push((t, p, hl, p + size));
        p += size;
    }
    v
}

fn find<'a>(c: &'a [([u8; 4], usize, usize, usize)], t: &[u8; 4]) -> Option<&'a ([u8; 4], usize, usize, usize)> {
    c.iter().find(|x| &x.0 == t)
}

/// Rewrite the init segment (moov) in place; return the track's crypto info.
pub fn rewrite_moov(buf: &mut [u8], start: usize, end: usize) -> Result<Option<TrackCrypto>> {
    let mut crypto = None;
    let moov = children(buf, start + 8, end);
    for (t, s, _, e) in &moov {
        if t == b"pssh" {
            buf[s + 4..s + 8].copy_from_slice(b"free");
        }
        if t != b"trak" {
            continue;
        }
        let path = [b"mdia", b"minf", b"stbl", b"stsd"];
        let (mut s0, mut e0) = (*s + 8, *e);
        let mut ok = true;
        for p in path {
            match find(&children(buf, s0, e0), p) {
                Some(&(_, cs, hl, ce)) => { s0 = cs + hl; e0 = ce; }
                None => { ok = false; break; }
            }
        }
        if !ok { continue; }
        // stsd: fullbox header (4) + entry_count (4)
        for (et, es, _, ee) in children(buf, s0 + 8, e0) {
            let skip = match &et {
                b"encv" => 78,
                b"enca" => 28,
                _ => continue,
            };
            let mut orig = None;
            for (ct, cs, _, ce) in children(buf, es + 8 + skip, ee) {
                if &ct != b"sinf" { continue; }
                let sinf = children(buf, cs + 8, ce);
                if let Some(&(_, fs, _, _)) = find(&sinf, b"frma") {
                    orig = Some(<[u8; 4]>::try_from(&buf[fs + 8..fs + 12]).unwrap());
                }
                let scheme: [u8; 4] = match find(&sinf, b"schm") {
                    Some(&(_, ss, _, _)) => buf[ss + 12..ss + 16].try_into().unwrap(),
                    None => *b"cenc",
                };
                if let Some(&(_, si, _, se)) = find(&sinf, b"schi") {
                    if let Some(&(_, ts, _, _)) = find(&children(buf, si + 8, se), b"tenc") {
                        let ver = buf[ts + 8];
                        let pat = buf[ts + 13];
                        let iv_size = buf[ts + 15];
                        let kid: [u8; 16] = buf[ts + 16..ts + 32].try_into().unwrap();
                        let mut const_iv = Vec::new();
                        if iv_size == 0 {
                            let n = buf[ts + 32] as usize;
                            const_iv = buf[ts + 33..ts + 33 + n].to_vec();
                        }
                        let (crypt, skip) = if ver >= 1 { ((pat >> 4) as u32, (pat & 15) as u32) } else { (0, 0) };
                        crypto = Some(TrackCrypto { scheme, kid, iv_size, const_iv, crypt, skip });
                    }
                }
                buf[cs + 4..cs + 8].copy_from_slice(b"free");
            }
            if let Some(o) = orig {
                buf[es + 4..es + 8].copy_from_slice(&o);
            }
        }
    }
    Ok(crypto)
}

pub struct FragSample {
    pub off: usize,
    pub size: usize,
    pub iv: [u8; 16],
    pub subs: Vec<u32>,
    pub dts: u64,
    pub cto: i64,
    pub encrypted: bool,
}

/// Parse the samples of a moof+mdat unit (`buf` starts at moof).
pub fn fragment_samples(buf: &[u8], moof_end: usize, crypto: Option<&TrackCrypto>) -> Result<Vec<FragSample>> {
    let mut out = Vec::new();
    for &(t, ts, _, te) in &children(buf, 8, moof_end) {
        if &t != b"traf" { continue; }
        let traf = children(buf, ts + 8, te);
        let Some(&(_, hs, _, _)) = find(&traf, b"tfhd") else { bail!("no tfhd") };
        let hflags = be32(buf, hs + 8) & 0xFFFFFF;
        let mut o = hs + 16;
        let base = if hflags & 1 != 0 { let b = be64(buf, o) as usize; o += 8; b } else { 0 };
        if base != 0 { bail!("absolute base-data-offset not supported"); }
        if hflags & 2 != 0 { o += 4; }
        let def_dur = if hflags & 8 != 0 { let d = be32(buf, o); o += 4; d } else { 0 };
        let def_size = if hflags & 0x10 != 0 { be32(buf, o) } else { 0 };
        let mut dts = match find(&traf, b"tfdt") {
            Some(&(_, ds, _, _)) => if buf[ds + 8] == 1 { be64(buf, ds + 12) } else { be32(buf, ds + 12) as u64 },
            None => 0,
        };

        let Some(&(_, rs, _, _)) = find(&traf, b"trun") else { continue };
        let rver = buf[rs + 8];
        let rflags = be32(buf, rs + 8) & 0xFFFFFF;
        let count = be32(buf, rs + 12) as usize;
        let mut o = rs + 16;
        let data_off = if rflags & 1 != 0 { let d = be32(buf, o) as i32; o += 4; d } else { 0 };
        if rflags & 4 != 0 { o += 4; }
        let mut p = data_off as i64 as usize;
        let first = out.len();
        for _ in 0..count {
            let dur = if rflags & 0x100 != 0 { let v = be32(buf, o); o += 4; v } else { def_dur };
            let sz = if rflags & 0x200 != 0 { let v = be32(buf, o); o += 4; v } else { def_size } as usize;
            if rflags & 0x400 != 0 { o += 4; }
            let cto = if rflags & 0x800 != 0 {
                let v = be32(buf, o); o += 4;
                if rver == 0 { v as i64 } else { v as i32 as i64 }
            } else { 0 };
            if p + sz > buf.len() { bail!("sample outside fragment"); }
            out.push(FragSample { off: p, size: sz, iv: [0; 16], subs: Vec::new(), dts, cto, encrypted: false });
            p += sz;
            dts += dur as u64;
        }

        // Per-sample IVs and subsamples from senc, or the PIFF uuid form
        // (Netflix): same payload after a 16-byte uuid, optional override block.
        let Some(crypto) = crypto else { continue };
        let piff = |b: &[u8], s: usize| b[s + 4..s + 8] == *b"uuid" && b[s + 8..s + 24] == PIFF_SENC;
        let Some(&(_, ss, _, se)) = traf.iter().find(|x| &x.0 == b"senc" || piff(buf, x.1)) else { continue };
        let fb = if piff(buf, ss) { ss + 24 } else { ss + 8 };
        let sflags = be32(buf, fb) & 0xFFFFFF;
        let mut o = fb + 4;
        if sflags & 1 != 0 { o += 20; } // AlgorithmID(3) + IV_size(1) + KID(16)
        let n = be32(buf, o) as usize;
        o += 4;
        if n != count { bail!("senc count {n} != trun count {count}"); }
        for smp in &mut out[first..] {
            if crypto.iv_size > 0 {
                let k = crypto.iv_size as usize;
                smp.iv[..k].copy_from_slice(&buf[o..o + k]);
                o += k;
            } else {
                let k = crypto.const_iv.len().min(16);
                smp.iv[..k].copy_from_slice(&crypto.const_iv[..k]);
            }
            if sflags & 2 != 0 {
                let sc = be16(buf, o) as usize;
                o += 2;
                for _ in 0..sc {
                    smp.subs.push(be16(buf, o) as u32);
                    smp.subs.push(be32(buf, o + 2));
                    o += 6;
                }
            }
            if o > se { bail!("senc overrun"); }
            smp.encrypted = true;
        }
    }
    Ok(out)
}

/// Decrypt every sample of a moof+mdat unit in place. `buf` starts at moof.
pub fn decrypt_fragment(
    buf: &mut [u8],
    moof_end: usize,
    crypto: &TrackCrypto,
    decrypt: &mut dyn FnMut(&EncSample) -> Result<Vec<u8>>,
) -> Result<()> {
    for s in fragment_samples(buf, moof_end, Some(crypto))? {
        if !s.encrypted { continue; }
        let plain = decrypt(&EncSample { data: &buf[s.off..s.off + s.size], kid: &crypto.kid, iv: &s.iv, subs: &s.subs, crypto })?;
        buf[s.off..s.off + plain.len()].copy_from_slice(&plain);
    }
    for &(t, ts, _, te) in &children(buf, 8, moof_end) {
        if &t != b"traf" { continue; }
        for (bt, bs, _, _) in children(buf, ts + 8, te) {
            if matches!(&bt, b"senc" | b"saiz" | b"saio") || (&bt == b"uuid" && buf[bs + 8..bs + 24] == PIFF_SENC) {
                buf[bs + 4..bs + 8].copy_from_slice(b"free");
            }
        }
    }
    Ok(())
}

/// Track info needed to drive a decoder from the init segment.
pub struct VideoInfo {
    pub width: u32,
    pub height: u32,
    pub timescale: u32,
    pub avcc: Vec<u8>,
    pub crypto: Option<TrackCrypto>,
}

pub fn video_info(moov: &[u8]) -> Result<VideoInfo> {
    let mut m = moov.to_vec();
    let n = m.len();
    let crypto = rewrite_moov(&mut m, 0, n)?;
    let mut info = VideoInfo { width: 0, height: 0, timescale: 0, avcc: Vec::new(), crypto };
    for (t, s, _, e) in children(&m, 8, n) {
        if &t != b"trak" { continue; }
        let Some(&(_, ms, mhl, me)) = find(&children(&m, s + 8, e), b"mdia") else { continue };
        let mdia = children(&m, ms + mhl, me);
        if let Some(&(_, hs, _, _)) = find(&mdia, b"mdhd") {
            info.timescale = if m[hs + 8] == 1 { be32(&m, hs + 28) } else { be32(&m, hs + 20) };
        }
        let (mut s0, mut e0) = (ms + mhl, me);
        for p in [b"minf", b"stbl", b"stsd"] {
            let Some(&(_, cs, hl, ce)) = find(&children(&m, s0, e0), p) else { bail!("no {}", String::from_utf8_lossy(p)) };
            s0 = cs + hl;
            e0 = ce;
        }
        for (et, es, _, ee) in children(&m, s0 + 8, e0) {
            if !matches!(&et, b"avc1" | b"avc3") { continue; }
            info.width = be16(&m, es + 8 + 24) as u32;
            info.height = be16(&m, es + 8 + 26) as u32;
            if let Some(&(_, cs, hl, ce)) = find(&children(&m, es + 8 + 78, ee), b"avcC") {
                info.avcc = m[cs + hl..ce].to_vec();
            }
        }
    }
    if info.avcc.is_empty() { bail!("no avcC (only H.264 supported for CDM decode)"); }
    Ok(info)
}

pub fn read_box(r: &mut dyn Read) -> Result<Option<Vec<u8>>> {
    let mut h = [0u8; 8];
    match r.read_exact(&mut h) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e.into()),
    }
    let mut size = be32(&h, 0) as u64;
    let mut v = h.to_vec();
    if size == 1 {
        let mut l = [0u8; 8];
        r.read_exact(&mut l)?;
        size = u64::from_be_bytes(l);
        v.extend_from_slice(&l);
    } else if size == 0 {
        r.read_to_end(&mut v)?;
        return Ok(Some(v));
    }
    let cur = v.len() as u64;
    if size < cur || size > 512 << 20 { bail!("bad box size {size}"); }
    let start = v.len();
    v.resize(size as usize, 0);
    r.read_exact(&mut v[start..]).context("truncated box")?;
    Ok(Some(v))
}

/// Read an encrypted fMP4 stream and emit clear chunks through `emit`.
pub fn process_stream(
    r: &mut dyn Read,
    decrypt: &mut dyn FnMut(&EncSample) -> Result<Vec<u8>>,
    emit: &mut dyn FnMut(Vec<u8>) -> Result<()>,
) -> Result<()> {
    let mut crypto: Option<TrackCrypto> = None;
    while let Some(mut b) = read_box(r)? {
        match &b[4..8] {
            b"moov" => {
                let n = b.len();
                crypto = rewrite_moov(&mut b, 0, n)?;
                emit(b)?;
            }
            b"moof" => {
                let moof_end = b.len();
                let Some(mdat) = read_box(r)? else { bail!("moof without mdat") };
                b.extend_from_slice(&mdat);
                if let Some(c) = &crypto {
                    decrypt_fragment(&mut b, moof_end, c, decrypt)?;
                }
                emit(b)?;
            }
            _ => emit(b)?,
        }
    }
    Ok(())
}

/// Debug: print the box tree (first 2 moof only).
pub fn dump(buf: &[u8], from: usize, to: usize, depth: usize) {
    let mut moofs = 0;
    for (t, s, hl, e) in children(buf, from, to) {
        let name = String::from_utf8_lossy(&t).into_owned();
        let extra = if &t == b"uuid" { format!(" {}", buf[s + 8..s + 24].iter().map(|b| format!("{b:02x}")).collect::<String>()) } else { String::new() };
        eprintln!("{}{} {}{}", "  ".repeat(depth), name, e - s, extra);
        if &t == b"moof" { moofs += 1; if moofs > 2 { break; } }
        let skip = match &t { b"stsd" => 8, b"encv" => 78, b"enca" => 28, b"avc1" => 78, b"mp4a" => 28, b"tenc" | b"senc" | b"saiz" | b"saio" | b"tfhd" | b"trun" => usize::MAX, _ => 0 };
        let is_container = matches!(&t, b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" | b"stsd" | b"encv" | b"enca" | b"avc1" | b"mp4a" | b"sinf" | b"schi" | b"moof" | b"traf" | b"mvex");
        if is_container && skip != usize::MAX {
            dump(buf, s + hl + skip, e, depth + 1);
        }
    }
}

/// Default KID from the init segment (moov) found in the first bytes of a stream.
pub fn init_kid(buf: &[u8]) -> Option<[u8; 16]> {
    let (_, s, _, e) = *children(buf, 0, buf.len()).iter().find(|x| &x.0 == b"moov")?;
    let mut m = buf[s..e].to_vec();
    let n = m.len();
    rewrite_moov(&mut m, 0, n).ok().flatten().map(|c| c.kid)
}

/// SPS/PPS from avcC as Annex B, plus the NAL length size.
pub fn avcc_annexb(avcc: &[u8]) -> (Vec<u8>, usize) {
    let mut out = Vec::new();
    if avcc.len() < 7 { return (out, 4); }
    let len_size = (avcc[4] & 3) as usize + 1;
    let mut o = 5;
    let nsps = (avcc[o] & 0x1f) as usize;
    o += 1;
    for _ in 0..nsps {
        let n = be16(avcc, o) as usize;
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(&avcc[o + 2..o + 2 + n]);
        o += 2 + n;
    }
    let npps = avcc[o] as usize;
    o += 1;
    for _ in 0..npps {
        let n = be16(avcc, o) as usize;
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(&avcc[o + 2..o + 2 + n]);
        o += 2 + n;
    }
    (out, len_size)
}

/// Convert one AVC sample (4-byte NAL lengths) to Annex B in place-size:
/// lengths become start codes, so subsample offsets stay valid. Returns
/// whether the sample holds an IDR slice. NAL headers are in clear bytes.
pub fn avc_to_annexb(data: &mut [u8]) -> Result<bool> {
    let mut o = 0;
    let mut idr = false;
    while o + 4 <= data.len() {
        let n = be32(data, o) as usize;
        if o + 4 + n > data.len() { bail!("bad NAL length"); }
        data[o..o + 4].copy_from_slice(&[0, 0, 0, 1]);
        if n > 0 && data[o + 4] & 0x1f == 5 { idr = true; }
        o += 4 + n;
    }
    Ok(idr)
}

/// Audio track info: AudioSpecificConfig (from esds), sample rate, timescale.
pub struct AudioInfo {
    pub asc: Vec<u8>,
    pub timescale: u32,
    pub crypto: Option<TrackCrypto>,
}

/// Read an MPEG-4 descriptor length (1-4 bytes, 7 bits each).
fn desc_len(b: &[u8], o: &mut usize) -> usize {
    let mut n = 0usize;
    for _ in 0..4 {
        let c = b[*o];
        *o += 1;
        n = (n << 7) | (c & 0x7f) as usize;
        if c & 0x80 == 0 { break; }
    }
    n
}

pub fn audio_info(moov: &[u8]) -> Result<AudioInfo> {
    let mut m = moov.to_vec();
    let n = m.len();
    let crypto = rewrite_moov(&mut m, 0, n)?;
    let mut info = AudioInfo { asc: Vec::new(), timescale: 0, crypto };
    for (t, s, _, e) in children(&m, 8, n) {
        if &t != b"trak" { continue; }
        let Some(&(_, ms, mhl, me)) = find(&children(&m, s + 8, e), b"mdia") else { continue };
        let mdia = children(&m, ms + mhl, me);
        if let Some(&(_, hs, _, _)) = find(&mdia, b"mdhd") {
            info.timescale = if m[hs + 8] == 1 { be32(&m, hs + 28) } else { be32(&m, hs + 20) };
        }
        let (mut s0, mut e0) = (ms + mhl, me);
        for p in [b"minf", b"stbl", b"stsd"] {
            let Some(&(_, cs, hl, ce)) = find(&children(&m, s0, e0), p) else { bail!("no {}", String::from_utf8_lossy(p)) };
            s0 = cs + hl;
            e0 = ce;
        }
        for (et, es, _, ee) in children(&m, s0 + 8, e0) {
            if &et != b"mp4a" { continue; }
            let Some(&(_, ds, _, de)) = find(&children(&m, es + 8 + 28, ee), b"esds") else { continue };
            // fullbox(4) then ES_Descriptor(0x03) > DecoderConfig(0x04) > DecoderSpecificInfo(0x05)
            let mut o = ds + 12;
            while o < de {
                let tag = m[o];
                o += 1;
                let len = desc_len(&m, &mut o);
                match tag {
                    0x03 => { let flags = m[o + 2]; o += 3; if flags & 0x80 != 0 { o += 2; } if flags & 0x40 != 0 { o += 1 + m[o] as usize; } if flags & 0x20 != 0 { o += 2; } }
                    0x04 => o += 13,
                    0x05 => { info.asc = m[o..o + len].to_vec(); break; }
                    _ => o += len,
                }
            }
        }
    }
    if info.asc.is_empty() { bail!("no AAC AudioSpecificConfig"); }
    Ok(info)
}
