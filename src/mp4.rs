//! Minimal fragmented-MP4 (CENC) handling for playback.
//! Reads a stream box by box, decrypts each sample in place through a
//! `decrypt` callback (the CDM), and turns protection boxes into `free`
//! boxes so a regular demuxer sees clear media. Box sizes never change,
//! so sidx/trun offsets stay valid. Output stays in memory.

use anyhow::{anyhow, bail, Context, Result};
use std::io::Read;

const WIDEVINE_SYSTEM: [u8; 16] = [0xed, 0xef, 0x8b, 0xa9, 0x79, 0xd6, 0x4a, 0xce, 0xa3, 0xc8, 0x27, 0xdc, 0xd5, 0x1d, 0x21, 0xed];
/// Limit of `PsshInfo::kids` (network input).
const MAX_PSSH_KIDS: usize = 64;
/// Limit of the `stsd` entries and of the `seig` groups read for the log (network input).
const MAX_LOG_ENTRIES: usize = 16;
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

/// The `pssh` boxes of a moov, of the init data of a source or of a playlist key. The
/// diagnostic log uses it (the key ids are never printed as they are, DEF-ATV-KEY-DIAG), and
/// the engine takes the key id of an HLS playlist key from `kids`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PsshInfo {
    /// Number of `pssh` boxes, all DRM systems.
    pub count: usize,
    /// Key ids of the Widevine boxes, each once, in box order, at most `MAX_PSSH_KIDS`.
    pub kids: Vec<[u8; 16]>,
    /// Box version of each Widevine box, in box order.
    pub versions: Vec<u8>,
}

impl PsshInfo {
    /// The boxes in `boxes` (CENC init data: `pssh` boxes one after the other).
    pub fn of(boxes: &[u8]) -> Self {
        let mut p = Self::default();
        for (t, s, hl, e) in children_prefix(boxes, 0, boxes.len()).0 {
            if &t == b"pssh" {
                p.add(&boxes[s + hl..e]);
            }
        }
        p
    }

    /// Count one `pssh` box with the body `b` (after the box header). A bad field ends the
    /// read of its key ids, never an error: the key ids read before it stay in `kids`.
    fn add(&mut self, b: &[u8]) {
        self.count += 1;
        if b.get(4..20).is_some_and(|id| id == WIDEVINE_SYSTEM) {
            self.versions.push(b[0]);
            let _ = read_widevine_kids(b, &mut self.kids);
        }
    }
}

pub struct EncSample<'a> {
    pub data: &'a [u8],
    pub kid: &'a [u8],
    pub iv: &'a [u8],     // padded to 16 bytes
    pub subs: &'a [u32],  // (clear, cipher) pairs; empty = whole sample encrypted
    pub crypto: &'a TrackCrypto,
}

fn be32(b: &[u8], o: usize) -> u32 { u32::from_be_bytes(b[o..o + 4].try_into().unwrap()) }
fn be64(b: &[u8], o: usize) -> u64 { u64::from_be_bytes(b[o..o + 8].try_into().unwrap()) }

/// Largest box `read_box` accepts (also the limit for a size-0 box that runs to the end).
pub const MAX_BOX: usize = 512 << 20;

/// `len` bytes of a box field at `o`. The field must end at or before `end` (the box end)
/// and inside `b`; otherwise an error, never a panic. Input comes from the network.
fn field(b: &[u8], o: usize, len: usize, end: usize) -> Result<&[u8]> {
    match o.checked_add(len) {
        Some(e) if e <= end => b.get(o..e).ok_or_else(|| anyhow!("field at {o}+{len} past the buffer ({})", b.len())),
        _ => Err(anyhow!("field at {o}+{len} past the box end {end}")),
    }
}
fn u8_in(b: &[u8], o: usize, end: usize) -> Result<u8> { Ok(field(b, o, 1, end)?[0]) }
fn u16_in(b: &[u8], o: usize, end: usize) -> Result<u16> { Ok(u16::from_be_bytes(field(b, o, 2, end)?.try_into().unwrap())) }
fn u32_in(b: &[u8], o: usize, end: usize) -> Result<u32> { Ok(u32::from_be_bytes(field(b, o, 4, end)?.try_into().unwrap())) }
fn u64_in(b: &[u8], o: usize, end: usize) -> Result<u64> { Ok(u64::from_be_bytes(field(b, o, 8, end)?.try_into().unwrap())) }

type Child = ([u8; 4], usize, usize, usize);

/// (type, start, header_len, end) for each child box in buf[from..to]. A size that
/// overflows, is smaller than its header, or runs past `to` is an error.
fn children(buf: &[u8], from: usize, to: usize) -> Result<Vec<Child>> {
    let (v, err) = children_prefix(buf, from, to);
    match err {
        Some(e) => Err(e),
        None => Ok(v),
    }
}

/// The boxes before the first bad size, and the error at that size. For a buffer that may
/// end inside a box (the first bytes of a stream).
fn children_prefix(buf: &[u8], from: usize, to: usize) -> (Vec<Child>, Option<anyhow::Error>) {
    let mut v = Vec::new();
    if to > buf.len() {
        return (v, Some(anyhow!("box range end {to} past the buffer ({})", buf.len())));
    }
    let mut p = from;
    while p.checked_add(8).is_some_and(|h| h <= to) {
        let mut size = be32(buf, p) as u64;
        let t: [u8; 4] = buf[p + 4..p + 8].try_into().unwrap();
        let mut hl = 8;
        if size == 1 {
            if p + 16 > to {
                return (v, Some(anyhow!("box at {p}: truncated 64-bit size")));
            }
            size = be64(buf, p + 8);
            hl = 16;
        } else if size == 0 {
            size = (to - p) as u64;
        }
        match usize::try_from(size).ok().and_then(|n| p.checked_add(n)) {
            Some(e) if size >= hl as u64 && e <= to => {
                v.push((t, p, hl, e));
                p = e;
            }
            _ => return (v, Some(anyhow!("box at {p}: bad size {size} (header {hl}, range end {to})"))),
        }
    }
    (v, None)
}

fn find<'a>(c: &'a [Child], t: &[u8; 4]) -> Option<&'a Child> {
    c.iter().find(|x| &x.0 == t)
}

/// Add to `kids` the key ids of the Widevine `pssh` box body `b`: the KID list of a version 1
/// box, then the `key_ids` (field 2) of the WidevinePsshData message. None at a bad field.
fn read_widevine_kids(b: &[u8], kids: &mut Vec<[u8; 16]>) -> Option<()> {
    let mut add = |k: &[u8]| {
        if let Ok(k) = <[u8; 16]>::try_from(k)
            && kids.len() < MAX_PSSH_KIDS
            && !kids.contains(&k)
        {
            kids.push(k);
        }
    };
    // fullbox(4) SystemID(16), version 1: KID_count(4) KID(16 each), then DataSize(4) Data
    let mut o = 20;
    if b[0] > 0 {
        let n = u32_in(b, o, b.len()).ok()? as usize;
        let list = field(b, o + 4, n.checked_mul(16)?, b.len()).ok()?;
        list.as_chunks::<16>().0.iter().for_each(|k| add(k));
        o += 4 + list.len();
    }
    let n = u32_in(b, o, b.len()).ok()? as usize;
    let mut d = field(b, o + 4, n, b.len()).ok()?;
    while !d.is_empty() {
        let tag = varint(&mut d)?;
        let len = match tag & 7 {
            0 => {
                varint(&mut d)?;
                0
            }
            1 => 8,
            2 => usize::try_from(varint(&mut d)?).ok()?,
            5 => 4,
            _ => return None,
        };
        let v = d.get(..len)?;
        if tag == (2 << 3 | 2) {
            add(v);
        }
        d = &d[len..];
    }
    Some(())
}

/// Take one protobuf varint from the front of `d`.
fn varint(d: &mut &[u8]) -> Option<u64> {
    let mut v = 0u64;
    for i in 0..10 {
        let (&b, rest) = d.split_first()?;
        *d = rest;
        v |= u64::from(b & 0x7f) << (7 * i);
        if b & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

/// Handler type (`hdlr`) of a video and of an audio track.
pub const VIDEO: &[u8; 4] = b"vide";
pub const AUDIO: &[u8; 4] = b"soun";

/// One `trak` of a moov.
struct Trak {
    /// Box start, and the range of its content.
    start: usize,
    body: (usize, usize),
    /// `track_ID` of the `tkhd`.
    id: Option<u32>,
    /// Handler type of the `hdlr`.
    handler: Option<[u8; 4]>,
}

/// The tracks of `moov` (starts at the box header), in box order. A `tkhd` or `hdlr` that is
/// missing or too short leaves its field None.
fn traks(moov: &[u8]) -> Result<Vec<Trak>> {
    let list = children(moov, 8, moov.len())?.into_iter().filter(|c| &c.0 == b"trak");
    Ok(list
        .map(|(_, start, hl, e)| {
            let body = (start + hl, e);
            // tkhd: fullbox(4), creation and modification time (4 each, version 1: 8), track_ID(4)
            let id = descend(moov, body, &[b"tkhd"]).and_then(|(a, b)| {
                let o = if u8_in(moov, a, b).ok()? == 1 { 20 } else { 12 };
                u32_in(moov, a + o, b).ok()
            });
            // hdlr: fullbox(4) pre_defined(4) handler_type(4)
            let handler = descend(moov, body, &[b"mdia", b"hdlr"]).and_then(|(a, b)| field(moov, a + 8, 4, b).ok()?.try_into().ok());
            Trak { start, body, id, handler }
        })
        .collect())
}

/// The one track of `moov` with the handler type `kind` (`VIDEO` or `AUDIO`), and its
/// `track_ID` when `moov` has other tracks too. None or several of them: an error.
///
/// A moov with one track gives the id None: there is nothing to tell apart, so every `traf`
/// and the first `trex` are its own. Its `hdlr` may be missing.
fn select(moov: &[u8], kind: &[u8; 4]) -> Result<(Trak, Option<u32>)> {
    let mut all = traks(moov)?;
    let total = all.len();
    all.retain(|t| t.handler.map_or(total == 1, |h| &h == kind));
    if all.len() != 1 {
        bail!("moov with {total} tracks has {} of type {}, not 1", all.len(), kind.escape_ascii());
    }
    let trak = all.remove(0);
    let id = if total == 1 { None } else { Some(trak.id.ok_or_else(|| anyhow!("trak without a tkhd track_ID"))?) };
    Ok((trak, id))
}

/// The `track_id` of the track of type `kind`, as in `VideoInfo` and `AudioInfo`.
pub fn track_id(moov: &[u8], kind: &[u8; 4]) -> Result<Option<u32>> {
    Ok(select(moov, kind)?.1)
}

/// Log line of an init segment: the number of tracks, the id of the one of type `kind`, and
/// the sample entry types of the others.
pub fn init_line(moov: &[u8], kind: &[u8; 4]) -> Result<String> {
    let all = traks(moov)?;
    let play = select(moov, kind)?.0;
    let others: Vec<String> = all
        .iter()
        .filter(|t| t.start != play.start)
        .filter_map(|t| descend(moov, t.body, &[b"mdia", b"minf", b"stbl", b"stsd"]))
        .flat_map(|(a, b)| children_prefix(moov, a + 8, b).0)
        .take(MAX_LOG_ENTRIES)
        .map(|c| c.0.escape_ascii().to_string())
        .collect();
    Ok(format!(
        "[mp4] init traks={} play_track={} others={}",
        all.len(),
        play.id.map_or("-".into(), |i| i.to_string()),
        if others.is_empty() { "-".into() } else { others.join(",") }
    ))
}

/// Rewrite the init segment (moov) in place; return the track's crypto info and what the
/// `pssh` boxes held before they became `free`.
pub fn rewrite_moov(buf: &mut [u8], start: usize, end: usize) -> Result<(Option<TrackCrypto>, PsshInfo)> {
    rewrite_moov_trak(buf, start, end, None)
}

/// `rewrite_moov` for the `trak` box that starts at `only`: the others are not read and stay
/// as they are. None: all of them.
fn rewrite_moov_trak(buf: &mut [u8], start: usize, end: usize, only: Option<usize>) -> Result<(Option<TrackCrypto>, PsshInfo)> {
    let mut crypto = None;
    let mut pssh = PsshInfo::default();
    let moov = children(buf, start + 8, end)?;
    for (t, s, hl, e) in &moov {
        if t == b"pssh" {
            pssh.add(&buf[s + hl..*e]);
            buf[s + 4..s + 8].copy_from_slice(b"free");
        }
        if t != b"trak" || only.is_some_and(|o| o != *s) {
            continue;
        }
        let path = [b"mdia", b"minf", b"stbl", b"stsd"];
        let (mut s0, mut e0) = (*s + 8, *e);
        let mut ok = true;
        for p in path {
            match find(&children(buf, s0, e0)?, p) {
                Some(&(_, cs, hl, ce)) => { s0 = cs + hl; e0 = ce; }
                None => { ok = false; break; }
            }
        }
        if !ok { continue; }
        // stsd: fullbox header (4) + entry_count (4)
        for (et, es, _, ee) in children(buf, s0 + 8, e0)? {
            let skip = match &et {
                b"encv" => 78,
                b"enca" => 28,
                _ => continue,
            };
            let mut orig = None;
            for (ct, cs, _, ce) in children(buf, es + 8 + skip, ee)? {
                if &ct != b"sinf" { continue; }
                let sinf = children(buf, cs + 8, ce)?;
                if let Some(&(_, fs, _, fe)) = find(&sinf, b"frma") {
                    orig = Some(<[u8; 4]>::try_from(field(buf, fs + 8, 4, fe).context("frma")?).unwrap());
                }
                let scheme: [u8; 4] = match find(&sinf, b"schm") {
                    Some(&(_, ss, _, se)) => field(buf, ss + 12, 4, se).context("schm")?.try_into().unwrap(),
                    None => *b"cenc",
                };
                if let Some(&(_, si, _, se)) = find(&sinf, b"schi")
                    && let Some(&(_, ts, _, te)) = find(&children(buf, si + 8, se)?, b"tenc") {
                    let ver = u8_in(buf, ts + 8, te).context("tenc")?;
                    let pat = u8_in(buf, ts + 13, te).context("tenc")?;
                    let iv_size = u8_in(buf, ts + 15, te).context("tenc")?;
                    if iv_size > 16 { bail!("tenc: IV size {iv_size} > 16"); }
                    let kid: [u8; 16] = field(buf, ts + 16, 16, te).context("tenc")?.try_into().unwrap();
                    let mut const_iv = Vec::new();
                    if iv_size == 0 {
                        let n = u8_in(buf, ts + 32, te).context("tenc")? as usize;
                        const_iv = field(buf, ts + 33, n, te).context("tenc")?.to_vec();
                    }
                    let (crypt, skip) = if ver >= 1 { ((pat >> 4) as u32, (pat & 15) as u32) } else { (0, 0) };
                    crypto = Some(TrackCrypto { scheme, kid, iv_size, const_iv, crypt, skip });
                }
                buf[cs + 4..cs + 8].copy_from_slice(b"free");
            }
            if let Some(o) = orig {
                buf[es + 4..es + 8].copy_from_slice(&o);
            }
        }
    }
    Ok((crypto, pssh))
}

/// Content range of the box at `path` (the first box of each type) under `range` of `buf`.
fn descend(buf: &[u8], range: (usize, usize), path: &[&[u8; 4]]) -> Option<(usize, usize)> {
    path.iter().try_fold(range, |(a, b), t| find(&children_prefix(buf, a, b).0, t).map(|&(_, s, hl, e)| (s + hl, e)))
}

/// Content range of the `stbl` of each track of `moov` (starts at the box header).
fn stbls(moov: &[u8]) -> Vec<(usize, usize)> {
    let traks = children_prefix(moov, 8, moov.len()).0.into_iter().filter(|c| &c.0 == b"trak");
    traks.filter_map(|(_, s, hl, e)| descend(moov, (s + hl, e), &[b"mdia", b"minf", b"stbl"])).collect()
}

/// One sample entry of an `stsd`. For the diagnostic log only (DEF-ATV-KEY-DIAG2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StsdEntry {
    /// Box type before `rewrite_moov`, such as `enca`.
    pub kind: [u8; 4],
    /// Key id in the `tenc` of an `encv` or `enca` entry.
    pub kid: Option<[u8; 16]>,
}

/// The sample entries of all tracks of `moov` (starts at the box header, not rewritten), at
/// most `MAX_LOG_ENTRIES`. Read only; a bad box ends the read, never an error.
pub fn stsd_entries(moov: &[u8]) -> Vec<StsdEntry> {
    let mut out = Vec::new();
    for (a, b) in stbls(moov).into_iter().filter_map(|r| descend(moov, r, &[b"stsd"])) {
        for (kind, s, hl, e) in children_prefix(moov, a + 8, b).0 {
            let skip = match &kind {
                b"encv" => Some(78),
                b"enca" => Some(28),
                _ => None,
            };
            let kid = skip.and_then(|n| {
                let (a, b) = descend(moov, (s + hl + n, e), &[b"sinf", b"schi", b"tenc"])?;
                field(moov, a + 8, 16, b).ok()?.try_into().ok()
            });
            out.push(StsdEntry { kind, kid });
        }
    }
    out.truncate(MAX_LOG_ENTRIES);
    out
}

/// The `seig` sample groups of a moov or a moof. For the diagnostic log only (DEF-ATV-KEY-DIAG2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SeigInfo {
    /// There is an `sgpd` box with grouping type `seig`.
    pub sgpd: bool,
    /// Key ids of its entries, in order, at most `MAX_LOG_ENTRIES`.
    pub kids: Vec<[u8; 16]>,
    /// There is an `sbgp` box with grouping type `seig`.
    pub sbgp: bool,
}

impl SeigInfo {
    /// Count the group boxes in `buf[from..to]` (the content of a `traf` or `stbl`).
    fn add(&mut self, buf: &[u8], from: usize, to: usize) {
        for (t, s, hl, e) in children_prefix(buf, from, to).0 {
            let b = &buf[s + hl..e];
            // Both boxes: fullbox(4) grouping_type(4).
            if b.get(4..8) != Some(&b"seig"[..]) {
                continue;
            }
            match &t {
                b"sbgp" => self.sbgp = true,
                b"sgpd" => {
                    self.sgpd = true;
                    self.kids.extend(sgpd_kids(b));
                    self.kids.truncate(MAX_LOG_ENTRIES);
                }
                _ => {}
            }
        }
    }
}

/// The `seig` groups in the track fragments of `moof` (starts at the box header). Read only;
/// a bad field ends the read of its box, never an error.
pub fn moof_seig(moof: &[u8]) -> SeigInfo {
    let mut out = SeigInfo::default();
    for (_, s, hl, e) in children_prefix(moof, 8, moof.len()).0.into_iter().filter(|c| &c.0 == b"traf") {
        out.add(moof, s + hl, e);
    }
    out
}

/// The `seig` groups in the sample tables of `moov`, as `moof_seig`.
pub fn moov_seig(moov: &[u8]) -> SeigInfo {
    let mut out = SeigInfo::default();
    for (a, b) in stbls(moov) {
        out.add(moov, a, b);
    }
    out
}

/// The key ids of the `seig` `sgpd` box body `b`.
fn sgpd_kids(b: &[u8]) -> Vec<[u8; 16]> {
    let ver = b[0];
    let (kids, whole) = seig_entries(b, 8 + 4 * usize::from(ver.min(2)), ver >= 1);
    if ver >= 2 && !whole {
        // Editions of ISO/IEC 14496-12 differ on version 2: the default group index comes
        // after default_length, or instead of it. The right one fills the box.
        let (other, whole) = seig_entries(b, 12, false);
        if whole {
            return other;
        }
    }
    kids
}

/// The key ids of the entries of a `seig` `sgpd` body `b` whose entry_count is at `o`, and
/// true when the entries fill the box. `sized`: default_length is at 8 (0: each entry has a
/// length of its own); else an entry has the length of its fields.
fn seig_entries(b: &[u8], mut o: usize, sized: bool) -> (Vec<[u8; 16]>, bool) {
    let mut kids = Vec::new();
    let mut read = || -> Result<bool> {
        let default_len = if sized { u32_in(b, 8, b.len())? } else { 0 };
        let n = u32_in(b, o, b.len())?;
        o += 4;
        for _ in 0..n {
            let mut len = default_len as usize;
            if sized && len == 0 {
                len = u32_in(b, o, b.len())? as usize;
                o += 4;
            }
            // reserved(1) pattern(1) isProtected(1) IV_size(1) KID(16), then for a protected
            // group with IV size 0: constant IV size(1) and the IV.
            let e = field(b, o, 20, b.len())?;
            if !sized {
                len = 20;
                if e[2] == 1 && e[3] == 0 {
                    len += 1 + u8_in(b, o + 20, b.len())? as usize;
                }
            }
            if len < 20 { bail!("seig entry of {len} bytes"); }
            field(b, o, len, b.len())?;
            if kids.len() < MAX_LOG_ENTRIES {
                kids.push(e[4..].try_into()?);
            }
            o += len;
        }
        Ok(o == b.len())
    };
    let whole = read().unwrap_or(false);
    (kids, whole)
}

pub struct FragSample {
    pub off: usize,
    pub size: usize,
    pub iv: [u8; 16],
    pub subs: Vec<u32>,
    pub dts: u64,
    /// Sample duration in the track timescale (trun sample_duration, or the tfhd default).
    pub dur: u32,
    pub cto: i64,
    pub encrypted: bool,
}

/// Parse the samples of a moof+mdat unit (`buf` starts at moof).
pub fn fragment_samples(buf: &[u8], moof_end: usize, crypto: Option<&TrackCrypto>) -> Result<Vec<FragSample>> {
    fragment_samples_with(buf, moof_end, crypto, 0, None)
}

/// `default_sample_duration` of the `moov/mvex/trex` box of `track` (`moov` starts at the box
/// header); `track` None (a moov with one track): of the first trex. None without that trex.
pub fn trex_default_duration(moov: &[u8], track: Option<u32>) -> Option<u32> {
    let top = children(moov, 8, moov.len()).ok()?;
    let &(_, xs, xhl, xe) = find(&top, b"mvex")?;
    let trexs = children(moov, xs + xhl, xe).ok()?;
    let &(_, ts, _, te) = trexs.iter().find(|c| &c.0 == b"trex" && track.is_none_or(|id| u32_in(moov, c.1 + 12, c.3).is_ok_and(|t| t == id)))?;
    // fullbox(4) track_ID(4) default_sample_description_index(4) default_sample_duration(4)
    u32_in(moov, ts + 20, te).ok()
}

/// The edit list (`trak/edts/elst`) of a track, reduced to where the presentation starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditList {
    /// `media_time` of the first edit with `media_time >= 0`, in the track timescale: the
    /// media time shown at presentation time `empty`. 0 when every edit is empty. For AAC
    /// this holds the encoder priming (e.g. 1024 or 2112 samples).
    pub media_time: i64,
    /// Sum of the empty edits (`media_time = -1`) before it, in the movie timescale: the
    /// presentation starts this late.
    pub empty: u64,
    /// Track (mdhd) and movie (mvhd) timescale.
    pub timescale: u32,
    pub movie_timescale: u32,
    /// `media_time - empty` in µs: subtract it from a media pts (dts + cto) to get the
    /// presentation time, where 0 is the start of both streams.
    pub origin_us: i64,
}

impl EditList {
    pub fn media_time_secs(&self) -> f64 {
        self.media_time as f64 / self.timescale as f64
    }
    pub fn empty_secs(&self) -> f64 {
        if self.empty == 0 { 0.0 } else { self.empty as f64 / self.movie_timescale as f64 }
    }
}

/// Edit list of `track` in `moov` (starts at the box header); None (a moov with one track): of
/// the first one. Version 0 and 1. `Ok(None)` without edts/elst; a box or entry past its end, a
/// zero timescale or an overflow is an error, never a panic (network input, G5-FIX).
pub fn edit_list(moov: &[u8], track: Option<u32>) -> Result<Option<EditList>> {
    let top = children(moov, 8, moov.len())?;
    let Some(&(_, hs, _, he)) = find(&top, b"mvhd") else { bail!("no mvhd") };
    let movie_timescale = if u8_in(moov, hs + 8, he).context("mvhd")? == 1 { u32_in(moov, hs + 28, he) } else { u32_in(moov, hs + 20, he) }.context("mvhd")?;
    let body = match track {
        None => find(&top, b"trak").map(|&(_, s, hl, e)| (s + hl, e)),
        Some(_) => Some(traks(moov)?.iter().find(|t| t.id == track).ok_or_else(|| anyhow!("no trak with the track_ID"))?.body),
    };
    let Some((ts, te)) = body else { return Ok(None) };
    let trak = children(moov, ts, te)?;
    let Some(&(_, es, ehl, ee)) = find(&trak, b"edts") else { return Ok(None) };
    let Some(&(_, ls, _, le)) = find(&children(moov, es + ehl, ee)?, b"elst") else { return Ok(None) };
    let Some(&(_, ms, mhl, me)) = find(&trak, b"mdia") else { bail!("trak without mdia") };
    let Some(&(_, ds, _, de)) = find(&children(moov, ms + mhl, me)?, b"mdhd") else { bail!("mdia without mdhd") };
    let timescale = mdhd_timescale(moov, ds, de)?;

    let version = u8_in(moov, ls + 8, le).context("elst")?;
    let count = u32_in(moov, ls + 12, le).context("elst")? as usize;
    let size = match version {
        0 => 12,
        1 => 20,
        v => bail!("elst version {v} not supported"),
    };
    let total = count.checked_mul(size).ok_or_else(|| anyhow!("elst: {count} entries overflow"))?;
    field(moov, ls + 16, total, le).with_context(|| format!("elst: {count} entries"))?;
    let (mut empty, mut media_time) = (0u64, None);
    for i in 0..count {
        let o = ls + 16 + i * size;
        let (dur, mt) = if version == 1 {
            (u64_in(moov, o, le)?, u64_in(moov, o + 8, le)? as i64)
        } else {
            (u32_in(moov, o, le)? as u64, u32_in(moov, o + 4, le)? as i32 as i64)
        };
        if mt >= 0 {
            media_time = Some(mt);
            break;
        }
        empty = empty.checked_add(dur).ok_or_else(|| anyhow!("elst: empty edit overflow"))?;
    }
    let media_time = media_time.unwrap_or(0);
    if timescale == 0 { bail!("elst: track timescale 0"); }
    if empty != 0 && movie_timescale == 0 { bail!("elst: empty edit with movie timescale 0"); }
    let mt_us = media_time as i128 * 1_000_000 / timescale as i128;
    let empty_us = if empty == 0 { 0 } else { empty as i128 * 1_000_000 / movie_timescale as i128 };
    let origin_us = i64::try_from(mt_us - empty_us).map_err(|_| anyhow!("elst: media_time {media_time} / empty {empty} out of range"))?;
    Ok(Some(EditList { media_time, empty, timescale, movie_timescale, origin_us }))
}

/// `fragment_samples` with the trex `default_sample_duration`, used when neither the trun
/// nor the tfhd gives a duration (ISO/IEC 14496-12), and only the track fragments of `track`
/// (`VideoInfo::track_id`; None: all of them, for a moov with one track).
pub fn fragment_samples_with(buf: &[u8], moof_end: usize, crypto: Option<&TrackCrypto>, trex_dur: u32, track: Option<u32>) -> Result<Vec<FragSample>> {
    let mut out = Vec::new();
    for &(t, ts, _, te) in &children(buf, 8, moof_end)? {
        if &t != b"traf" { continue; }
        let traf = children(buf, ts + 8, te)?;
        let Some(&(_, hs, _, he)) = find(&traf, b"tfhd") else { bail!("no tfhd") };
        let hflags = u32_in(buf, hs + 8, he).context("tfhd")? & 0xFFFFFF;
        if let Some(id) = track
            && u32_in(buf, hs + 12, he).context("tfhd")? != id
        {
            continue;
        }
        let mut o = hs + 16;
        let base = if hflags & 1 != 0 { let b = u64_in(buf, o, he).context("tfhd")?; o += 8; b } else { 0 };
        if base != 0 { bail!("absolute base-data-offset not supported"); }
        if hflags & 2 != 0 { o += 4; }
        let def_dur = if hflags & 8 != 0 { let d = u32_in(buf, o, he).context("tfhd")?; o += 4; d } else { trex_dur };
        let def_size = if hflags & 0x10 != 0 { u32_in(buf, o, he).context("tfhd")? } else { 0 };
        let mut dts = match find(&traf, b"tfdt") {
            Some(&(_, ds, _, de)) => tfdt_value(buf, ds, de)?,
            None => 0,
        };

        // All truns in box order: the samples and the decode time continue from one to the next.
        let first = out.len();
        let mut truns = 0;
        // Data start of a trun without a data offset: the moof start for the first one, else
        // the end of the data of the trun before it.
        let mut p = 0;
        for &(_, rs, _, re) in traf.iter().filter(|c| &c.0 == b"trun") {
            truns += 1;
            let rver = u8_in(buf, rs + 8, re).context("trun")?;
            let rflags = u32_in(buf, rs + 8, re).context("trun")? & 0xFFFFFF;
            let count = u32_in(buf, rs + 12, re).context("trun")? as usize;
            // Total over all trafs: at most one sample per byte of the fragment.
            if out.len().saturating_add(count) > buf.len() { bail!("trun: {} samples in a {}-byte fragment", out.len().saturating_add(count), buf.len()); }
            let mut o = rs + 16;
            if rflags & 1 != 0 {
                let d = u32_in(buf, o, re).context("trun")? as i32;
                o += 4;
                p = usize::try_from(d).map_err(|_| anyhow!("trun: negative data offset {d}"))?;
            }
            if rflags & 4 != 0 { o += 4; }
            for _ in 0..count {
                let dur = if rflags & 0x100 != 0 { let v = u32_in(buf, o, re).context("trun")?; o += 4; v } else { def_dur };
                let sz = if rflags & 0x200 != 0 { let v = u32_in(buf, o, re).context("trun")?; o += 4; v } else { def_size } as usize;
                if rflags & 0x400 != 0 { o += 4; }
                let cto = if rflags & 0x800 != 0 {
                    let v = u32_in(buf, o, re).context("trun")?; o += 4;
                    if rver == 0 { v as i64 } else { v as i32 as i64 }
                } else { 0 };
                let end = p.checked_add(sz).filter(|&e| e <= buf.len()).ok_or_else(|| anyhow!("sample outside fragment"))?;
                out.push(FragSample { off: p, size: sz, iv: [0; 16], subs: Vec::new(), dts, dur, cto, encrypted: false });
                p = end;
                dts = dts.checked_add(dur as u64).ok_or_else(|| anyhow!("trun: decode time overflow"))?;
            }
        }
        if truns == 0 { continue; }
        let count = out.len() - first;
        if truns > 1 { eprintln!("[mp4] traf truns={truns} samples={count}"); }

        // Per-sample IVs and subsamples from senc, or the PIFF uuid form
        // (Netflix): same payload after a 16-byte uuid, optional override block.
        let Some(crypto) = crypto else { continue };
        let Some(&(st, ss, _, se)) = traf.iter().find(|x| &x.0 == b"senc" || is_piff(buf, x)) else { continue };
        let fb = if &st == b"uuid" { ss + 24 } else { ss + 8 };
        let sflags = u32_in(buf, fb, se).context("senc")? & 0xFFFFFF;
        let mut o = fb + 4;
        if sflags & 1 != 0 { o += 20; } // AlgorithmID(3) + IV_size(1) + KID(16)
        let n = u32_in(buf, o, se).context("senc")? as usize;
        o += 4;
        if n != count { bail!("senc count {n} != trun count {count} ({truns} truns)"); }
        if crypto.iv_size > 16 { bail!("IV size {} > 16", crypto.iv_size); }
        for smp in &mut out[first..] {
            if crypto.iv_size > 0 {
                let k = crypto.iv_size as usize;
                smp.iv[..k].copy_from_slice(field(buf, o, k, se).context("senc overrun")?);
                o += k;
            } else {
                let k = crypto.const_iv.len().min(16);
                smp.iv[..k].copy_from_slice(&crypto.const_iv[..k]);
            }
            if sflags & 2 != 0 {
                let sc = u16_in(buf, o, se).context("senc overrun")? as usize;
                o += 2;
                for _ in 0..sc {
                    smp.subs.push(u16_in(buf, o, se).context("senc overrun")? as u32);
                    smp.subs.push(u32_in(buf, o + 2, se).context("senc overrun")?);
                    o += 6;
                }
            }
            smp.encrypted = true;
        }
    }
    Ok(out)
}

/// Track id and number of samples of each `traf` that `fragment_samples_with` leaves out for
/// `track`. For the log only: a bad field ends the read, never an error.
pub fn skipped_trafs(buf: &[u8], moof_end: usize, track: Option<u32>) -> Vec<(u32, u64)> {
    let Some(track) = track else { return Vec::new() };
    let trafs = children_prefix(buf, 8, moof_end).0.into_iter().filter(|c| &c.0 == b"traf");
    trafs
        .filter_map(|(_, s, hl, e)| {
            let traf = children_prefix(buf, s + hl, e).0;
            let &(_, hs, _, he) = find(&traf, b"tfhd")?;
            let id = u32_in(buf, hs + 12, he).ok().filter(|&id| id != track)?;
            let count = |c: &Child| u32_in(buf, c.1 + 12, c.3).map_or(0, u64::from);
            Some((id, traf.iter().filter(|c| &c.0 == b"trun").map(count).sum()))
        })
        .collect()
}

/// A PIFF sample-encryption box: `uuid` with the PIFF senc uuid inside the box.
fn is_piff(buf: &[u8], c: &Child) -> bool {
    &c.0 == b"uuid" && field(buf, c.1 + 8, 16, c.3).is_ok_and(|u| u == PIFF_SENC)
}

/// baseMediaDecodeTime of a tfdt box at `ds..de`.
fn tfdt_value(buf: &[u8], ds: usize, de: usize) -> Result<u64> {
    Ok(if u8_in(buf, ds + 8, de).context("tfdt")? == 1 {
        u64_in(buf, ds + 12, de).context("tfdt")?
    } else {
        u32_in(buf, ds + 12, de).context("tfdt")? as u64
    })
}

/// baseMediaDecodeTime (tfdt) of the first track fragment of `track` in a moof box (`moof`
/// starts at the box header); None (a moov with one track): of the first one.
pub fn moof_tfdt(moof: &[u8], track: Option<u32>) -> Result<u64> {
    if moof.get(4..8) != Some(&b"moof"[..]) { bail!("not a moof box"); }
    for &(t, ts, _, te) in &children(moof, 8, moof.len())? {
        if &t != b"traf" { continue; }
        let traf = children(moof, ts + 8, te)?;
        if let Some(id) = track {
            let Some(&(_, hs, _, he)) = find(&traf, b"tfhd") else { bail!("no tfhd") };
            if u32_in(moof, hs + 12, he).context("tfhd")? != id { continue; }
        }
        let Some(&(_, ds, _, de)) = find(&traf, b"tfdt") else { bail!("no tfdt") };
        return tfdt_value(moof, ds, de);
    }
    bail!("no traf")
}

/// Movie duration in seconds from an init segment (top-level boxes, e.g. ftyp + moov):
/// mvex/mehd when present, else mvhd. None when the duration is 0 or unknown.
pub fn movie_duration(init: &[u8]) -> Result<Option<f64>> {
    let Some(&(_, ms, mhl, me)) = find(&children(init, 0, init.len())?, b"moov") else { bail!("no moov") };
    let moov = children(init, ms + mhl, me)?;
    let Some(&(_, hs, _, he)) = find(&moov, b"mvhd") else { bail!("no mvhd") };
    let (timescale, mut dur) = if u8_in(init, hs + 8, he).context("mvhd")? == 1 {
        (u32_in(init, hs + 28, he).context("mvhd")?, u64_in(init, hs + 32, he).context("mvhd")?)
    } else {
        (u32_in(init, hs + 20, he).context("mvhd")?, u32_in(init, hs + 24, he).context("mvhd")? as u64)
    };
    if let Some(&(_, xs, xhl, xe)) = find(&moov, b"mvex")
        && let Some(&(_, ds, _, de)) = find(&children(init, xs + xhl, xe)?, b"mehd")
    {
        dur = if u8_in(init, ds + 8, de).context("mehd")? == 1 {
            u64_in(init, ds + 12, de).context("mehd")?
        } else {
            u32_in(init, ds + 12, de).context("mehd")? as u64
        };
    }
    if timescale == 0 || dur == 0 || dur == u32::MAX as u64 || dur == u64::MAX { return Ok(None); }
    Ok(Some(dur as f64 / timescale as f64))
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
    for &(t, ts, _, te) in &children(buf, 8, moof_end)? {
        if &t != b"traf" { continue; }
        for (bt, bs, _, be) in children(buf, ts + 8, te)? {
            if matches!(&bt, b"senc" | b"saiz" | b"saio") || is_piff(buf, &(bt, bs, 0, be)) {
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
    /// `av1C` record of an AV1 track (`av01`); empty for H.264.
    pub av1c: Vec<u8>,
    pub crypto: Option<TrackCrypto>,
    pub pssh: PsshInfo,
    /// `track_ID` of the video track when the moov has other tracks too; None: it is the only one.
    pub track_id: Option<u32>,
}

/// Timescale of an mdhd box at `hs..he`.
fn mdhd_timescale(m: &[u8], hs: usize, he: usize) -> Result<u32> {
    let o = if u8_in(m, hs + 8, he).context("mdhd")? == 1 { hs + 28 } else { hs + 20 };
    u32_in(m, o, he).context("mdhd")
}

/// Info of the video track of `moov`. Other tracks (captions) are not read.
pub fn video_info(moov: &[u8]) -> Result<VideoInfo> {
    let (trak, track_id) = select(moov, VIDEO)?;
    let mut m = moov.to_vec();
    let n = m.len();
    let (crypto, pssh) = rewrite_moov_trak(&mut m, 0, n, Some(trak.start))?;
    let mut info = VideoInfo { width: 0, height: 0, timescale: 0, avcc: Vec::new(), av1c: Vec::new(), crypto, pssh, track_id };
    for (t, s, _, e) in children(&m, 8, n)? {
        if &t != b"trak" || s != trak.start { continue; }
        let Some(&(_, ms, mhl, me)) = find(&children(&m, s + 8, e)?, b"mdia") else { continue };
        let mdia = children(&m, ms + mhl, me)?;
        if let Some(&(_, hs, _, he)) = find(&mdia, b"mdhd") {
            info.timescale = mdhd_timescale(&m, hs, he)?;
        }
        let (mut s0, mut e0) = (ms + mhl, me);
        for p in [b"minf", b"stbl", b"stsd"] {
            let Some(&(_, cs, hl, ce)) = find(&children(&m, s0, e0)?, p) else { bail!("no {}", String::from_utf8_lossy(p)) };
            s0 = cs + hl;
            e0 = ce;
        }
        for (et, es, _, ee) in children(&m, s0 + 8, e0)? {
            if &et == b"av01" {
                info.width = u16_in(&m, es + 8 + 24, ee).context("av01")? as u32;
                info.height = u16_in(&m, es + 8 + 26, ee).context("av01")? as u32;
                if let Some(&(_, cs, hl, ce)) = find(&children(&m, es + 8 + 78, ee)?, b"av1C") {
                    info.av1c = m[cs + hl..ce].to_vec();
                }
                continue;
            }
            if !matches!(&et, b"avc1" | b"avc3") { continue; }
            info.width = u16_in(&m, es + 8 + 24, ee).context("avc1")? as u32;
            info.height = u16_in(&m, es + 8 + 26, ee).context("avc1")? as u32;
            if let Some(&(_, cs, hl, ce)) = find(&children(&m, es + 8 + 78, ee)?, b"avcC") {
                info.avcc = m[cs + hl..ce].to_vec();
            }
        }
    }
    if !info.av1c.is_empty() {
        if info.av1c.len() < 4 { bail!("av1C too short ({} bytes)", info.av1c.len()); }
        if info.crypto.is_some() { bail!("加密的 AV1 不支援"); }
    }
    if info.avcc.is_empty() && info.av1c.is_empty() { bail!("no avcC or av1C (only H.264 and AV1 supported)"); }
    Ok(info)
}

pub fn read_box(r: &mut dyn Read) -> Result<Option<Vec<u8>>> {
    read_box_max(r, MAX_BOX)
}

/// `read_box` with a size limit of `max` bytes (header included; `max` >= 16).
fn read_box_max(r: &mut dyn Read, max: usize) -> Result<Option<Vec<u8>>> {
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
        // The box runs to the end of the stream: read at most `max` bytes in total.
        Read::take(&mut *r, (max - v.len()) as u64 + 1).read_to_end(&mut v)?;
        if v.len() > max { bail!("box to the end of the stream is larger than {max} bytes"); }
        return Ok(Some(v));
    }
    let cur = v.len() as u64;
    if size < cur || size > max as u64 { bail!("bad box size {size}"); }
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
                crypto = rewrite_moov(&mut b, 0, n)?.0;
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
    let (list, err) = children_prefix(buf, from, to);
    if let Some(e) = err {
        eprintln!("{}! {e:#}", "  ".repeat(depth));
    }
    for (t, s, hl, e) in list {
        let name = String::from_utf8_lossy(&t).into_owned();
        let extra = match field(buf, s + 8, 16, e) {
            Ok(u) if &t == b"uuid" => format!(" {}", u.iter().map(|b| format!("{b:02x}")).collect::<String>()),
            _ => String::new(),
        };
        eprintln!("{}{} {}{}", "  ".repeat(depth), name, e - s, extra);
        if &t == b"moof" { moofs += 1; if moofs > 2 { break; } }
        let skip = match &t { b"stsd" => 8, b"encv" => 78, b"enca" => 28, b"avc1" | b"av01" => 78, b"mp4a" => 28, b"tenc" | b"senc" | b"saiz" | b"saio" | b"tfhd" | b"trun" => usize::MAX, _ => 0 };
        let is_container = matches!(&t, b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" | b"stsd" | b"encv" | b"enca" | b"avc1" | b"av01" | b"mp4a" | b"sinf" | b"schi" | b"moof" | b"traf" | b"mvex");
        if is_container && skip != usize::MAX {
            dump(buf, s + hl + skip, e, depth + 1);
        }
    }
}

/// Default KID from the init segment (moov) found in the first bytes of a stream
/// (the buffer may end inside a later box): of its video track, else of its audio track.
/// None when that track is clear, or when neither can be told.
pub fn init_kid(buf: &[u8]) -> Option<[u8; 16]> {
    let (_, s, _, e) = *children_prefix(buf, 0, buf.len()).0.iter().find(|x| &x.0 == b"moov")?;
    let mut m = buf[s..e].to_vec();
    let n = m.len();
    let (trak, _) = select(&m, VIDEO).or_else(|_| select(&m, AUDIO)).ok()?;
    rewrite_moov_trak(&mut m, 0, n, Some(trak.start)).ok()?.0.map(|c| c.kid)
}

/// SPS/PPS from avcC as Annex B, plus the NAL length size. Stops at the first
/// parameter set that runs past the end of `avcc`.
pub fn avcc_annexb(avcc: &[u8]) -> (Vec<u8>, usize) {
    let mut out = Vec::new();
    if avcc.len() < 7 { return (out, 4); }
    let len_size = (avcc[4] & 3) as usize + 1;
    let end = avcc.len();
    // `count` length-prefixed parameter sets from `o`; returns the end, or None when one is cut.
    let mut sets = |mut o: usize, count: usize| -> Option<usize> {
        for _ in 0..count {
            let n = u16_in(avcc, o, end).ok()? as usize;
            let ps = field(avcc, o + 2, n, end).ok()?;
            out.extend_from_slice(&[0, 0, 0, 1]);
            out.extend_from_slice(ps);
            o += 2 + n;
        }
        Some(o)
    };
    if let Some(o) = sets(6, (avcc[5] & 0x1f) as usize)
        && let Ok(npps) = u8_in(avcc, o, end)
    {
        sets(o + 1, npps as usize);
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
    pub pssh: PsshInfo,
    /// As `VideoInfo::track_id`, for the audio track.
    pub track_id: Option<u32>,
}

/// Read an MPEG-4 descriptor length (1-4 bytes, 7 bits each) that must end before `end`.
fn desc_len(b: &[u8], o: &mut usize, end: usize) -> Result<usize> {
    let mut n = 0usize;
    for _ in 0..4 {
        let c = u8_in(b, *o, end).context("esds")?;
        *o += 1;
        n = (n << 7) | (c & 0x7f) as usize;
        if c & 0x80 == 0 { break; }
    }
    Ok(n)
}

/// Info of the audio track of `moov`. Other tracks are not read.
pub fn audio_info(moov: &[u8]) -> Result<AudioInfo> {
    let (trak, track_id) = select(moov, AUDIO)?;
    let mut m = moov.to_vec();
    let n = m.len();
    let (crypto, pssh) = rewrite_moov_trak(&mut m, 0, n, Some(trak.start))?;
    let mut info = AudioInfo { asc: Vec::new(), timescale: 0, crypto, pssh, track_id };
    for (t, s, _, e) in children(&m, 8, n)? {
        if &t != b"trak" || s != trak.start { continue; }
        let Some(&(_, ms, mhl, me)) = find(&children(&m, s + 8, e)?, b"mdia") else { continue };
        let mdia = children(&m, ms + mhl, me)?;
        if let Some(&(_, hs, _, he)) = find(&mdia, b"mdhd") {
            info.timescale = mdhd_timescale(&m, hs, he)?;
        }
        let (mut s0, mut e0) = (ms + mhl, me);
        for p in [b"minf", b"stbl", b"stsd"] {
            let Some(&(_, cs, hl, ce)) = find(&children(&m, s0, e0)?, p) else { bail!("no {}", String::from_utf8_lossy(p)) };
            s0 = cs + hl;
            e0 = ce;
        }
        for (et, es, _, ee) in children(&m, s0 + 8, e0)? {
            if &et != b"mp4a" { continue; }
            let Some(&(_, ds, _, de)) = find(&children(&m, es + 8 + 28, ee)?, b"esds") else { continue };
            // fullbox(4) then ES_Descriptor(0x03) > DecoderConfig(0x04) > DecoderSpecificInfo(0x05)
            let mut o = ds + 12;
            while o < de {
                let tag = u8_in(&m, o, de).context("esds")?;
                o += 1;
                let len = desc_len(&m, &mut o, de)?;
                match tag {
                    0x03 => {
                        let flags = u8_in(&m, o + 2, de).context("esds")?;
                        o += 3;
                        if flags & 0x80 != 0 { o += 2; }
                        if flags & 0x40 != 0 { o += 1 + u8_in(&m, o, de).context("esds")? as usize; }
                        if flags & 0x20 != 0 { o += 2; }
                    }
                    0x04 => o += 13,
                    0x05 => { info.asc = field(&m, o, len, de).context("esds")?.to_vec(); break; }
                    _ => o += len,
                }
            }
        }
    }
    if info.asc.is_empty() { bail!("no AAC AudioSpecificConfig"); }
    Ok(info)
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

    /// A box header with a 64-bit size.
    fn large(size: u64) -> Vec<u8> {
        let mut v = 1u32.to_be_bytes().to_vec();
        v.extend_from_slice(b"free");
        v.extend_from_slice(&size.to_be_bytes());
        v
    }

    #[test]
    fn children_bad_sizes() {
        // 64-bit size u64::MAX: overflow is an error, no panic, no endless loop.
        let b = large(u64::MAX);
        assert!(children(&b, 0, b.len()).is_err());
        // Size smaller than the header (64-bit and 32-bit).
        let b = large(15);
        assert!(children(&b, 0, b.len()).is_err());
        let mut b = bx(b"free", &[]);
        b[0..4].copy_from_slice(&7u32.to_be_bytes());
        assert!(children(&b, 0, b.len()).is_err());
        // Size past the range end.
        b[0..4].copy_from_slice(&9u32.to_be_bytes());
        assert!(children(&b, 0, b.len()).is_err());
        // 64-bit size header cut by the range end.
        let b = large(16);
        assert!(children(&b, 0, 12).is_err());
        // Size 0: the box runs to the range end.
        let mut b = bx(b"free", &[0; 4]);
        b.extend(bx(b"skip", &[0; 4]));
        b[0..4].copy_from_slice(&0u32.to_be_bytes());
        assert_eq!(children(&b, 0, b.len()).unwrap(), vec![(*b"free", 0, 8, b.len())]);
        // Range end past the buffer.
        assert!(children(&b, 0, b.len() + 1).is_err());
        // Callers get the error instead of a panic.
        let mut moov = bx(b"moov", &large(u64::MAX));
        let n = moov.len();
        assert!(rewrite_moov(&mut moov, 0, n).is_err());
        assert!(video_info(&moov).is_err());
        // The stream prefix keeps the boxes before a cut box.
        let mut s = bx(b"moov", &[]);
        s.extend(bx(b"mdat", &[0; 16]));
        let (v, err) = children_prefix(&s, 0, s.len() - 4);
        assert_eq!(v.len(), 1);
        assert!(err.is_some());
    }

    #[test]
    fn read_box_bad_sizes() {
        let rd = |b: Vec<u8>| read_box(&mut std::io::Cursor::new(b));
        // 64-bit size u64::MAX: error, nothing allocated.
        assert!(rd(large(u64::MAX)).is_err());
        // Size smaller than the header.
        assert!(rd(large(8)).is_err());
        let mut b = bx(b"free", &[0; 4]);
        b[0..4].copy_from_slice(&4u32.to_be_bytes());
        assert!(rd(b).is_err());
        // Size 0: the box runs to the end of the stream.
        let mut b = bx(b"mdat", &[7; 20]);
        b[0..4].copy_from_slice(&0u32.to_be_bytes());
        assert_eq!(rd(b.clone()).unwrap(), Some(b));
        // A good box, then the end of the stream.
        let b = bx(b"free", &[1, 2]);
        let mut r = std::io::Cursor::new(b.clone());
        assert_eq!(read_box(&mut r).unwrap(), Some(b));
        assert_eq!(read_box(&mut r).unwrap(), None);
    }

    #[test]
    fn read_box_size0_limit() {
        use std::io::Read as _;
        let head = || {
            let mut h = 0u32.to_be_bytes().to_vec();
            h.extend(b"mdat");
            h
        };
        // An endless stream: stops after max + 1 bytes with an error.
        let mut r = std::io::Cursor::new(head()).chain(std::io::repeat(7));
        assert!(read_box_max(&mut r, 64).is_err());
        // Exactly max bytes is fine; one more is an error.
        let mut b = head();
        b.extend([7; 56]);
        assert_eq!(read_box_max(&mut std::io::Cursor::new(b.clone()), 64).unwrap(), Some(b.clone()));
        b.push(7);
        assert!(read_box_max(&mut std::io::Cursor::new(b), 64).is_err());
        assert_eq!(MAX_BOX, 512 << 20);
    }

    /// moov > trak > mdia > (mdhd, minf > stbl > stsd > `entry`).
    fn moov_with(mdhd: &[u8], entry: &[u8]) -> Vec<u8> {
        let mut stsd = vec![0; 8];
        stsd.extend(entry);
        let mdia = [bx(b"mdhd", mdhd), bx(b"minf", &bx(b"stbl", &bx(b"stsd", &stsd)))].concat();
        bx(b"moov", &bx(b"trak", &bx(b"mdia", &mdia)))
    }

    fn encv(sinf: &[Vec<u8>]) -> Vec<u8> {
        let mut b = vec![0; 78];
        b.extend(bx(b"sinf", &sinf.concat()));
        bx(b"encv", &b)
    }

    fn tenc(iv_size: u8, tail: &[u8]) -> Vec<u8> {
        let mut b = vec![0, 0, 0, 0, 0, 0, 1, iv_size];
        b.extend([0x11; 16]);
        b.extend(tail);
        bx(b"schi", &bx(b"tenc", &b))
    }

    #[test]
    fn av1_track_rules() {
        let av01 = |ext: &[Vec<u8>]| {
            let mut e = vec![0; 78];
            e[24..26].copy_from_slice(&3840u16.to_be_bytes());
            e[26..28].copy_from_slice(&2160u16.to_be_bytes());
            e.extend(ext.concat());
            e
        };
        let mdhd = [0u8; 24];
        // A good av01 with a 4-byte av1C.
        let good = moov_with(&mdhd, &bx(b"av01", &av01(&[bx(b"av1C", &[0x81, 0, 0, 0])])));
        let vi = video_info(&good).unwrap();
        assert_eq!((vi.width, vi.height, vi.av1c.len(), vi.avcc.len()), (3840, 2160, 4, 0));
        // av1C shorter than 4 bytes.
        assert!(video_info(&moov_with(&mdhd, &bx(b"av01", &av01(&[bx(b"av1C", &[0x81, 0, 0])])))).is_err());
        // Encrypted AV1 (encv with frma av01): refused, never the H.264 CDM init.
        let mut b = av01(&[bx(b"av1C", &[0x81, 0, 0, 0])]);
        b.extend(bx(b"sinf", &[bx(b"frma", b"av01"), tenc(8, &[])].concat()));
        let Err(e) = video_info(&moov_with(&mdhd, &bx(b"encv", &b))) else { panic!("encrypted AV1 accepted") };
        assert!(format!("{e:#}").contains("加密的 AV1"), "{e:#}");
    }

    /// `pssh` box body of `system`, version 1 with `v1` as its KID list, or 0 when empty.
    fn pssh(system: [u8; 16], v1: &[[u8; 16]], data: &[u8]) -> Vec<u8> {
        let mut b = vec![u8::from(!v1.is_empty()), 0, 0, 0];
        b.extend(system);
        if !v1.is_empty() {
            b.extend((v1.len() as u32).to_be_bytes());
            b.extend(v1.concat());
        }
        b.extend((data.len() as u32).to_be_bytes());
        b.extend(data);
        b
    }

    /// WidevinePsshData: algorithm (varint field 1), `kids` (field 2), provider (field 3).
    fn wv_data(kids: &[[u8; 16]]) -> Vec<u8> {
        let mut d = vec![0x08, 1];
        for k in kids {
            d.extend([0x12, 16]);
            d.extend(k);
        }
        d.extend([0x1a, 2, b'x', b'y']);
        d
    }

    /// DEF-ATV-KEY-DIAG: 2 `pssh` (Widevine and another system) are counted, only the
    /// Widevine key id is read, and the output bytes are only the renamed box types.
    #[test]
    fn moov_pssh_is_reported_and_still_freed() {
        let playready = [0x9a, 0x04, 0xf0, 0x79, 0x98, 0x40, 0x42, 0x86, 0xab, 0x92, 0xe6, 0x5b, 0xe0, 0x88, 0x5f, 0x95];
        // `names`: the types of the pssh, encv and sinf boxes, before and after.
        let moov = |names: [&[u8; 4]; 3]| {
            let mut e = vec![0; 78];
            e.extend(bx(names[2], &[bx(b"frma", b"avc1"), tenc(8, &[])].concat()));
            let mut m = moov_with(&[0; 24], &bx(names[1], &e));
            m.extend(bx(names[0], &pssh(WIDEVINE_SYSTEM, &[], &wv_data(&[[0xa1; 16]]))));
            m.extend(bx(names[0], &pssh(playready, &[[0xb2; 16]], &wv_data(&[[0xb3; 16]]))));
            let n = m.len() as u32;
            m[..4].copy_from_slice(&n.to_be_bytes());
            m
        };
        let mut m = moov([b"pssh", b"encv", b"sinf"]);
        let n = m.len();
        let (crypto, p) = rewrite_moov(&mut m, 0, n).unwrap();
        assert_eq!(crypto.unwrap().kid, [0x11; 16]);
        assert_eq!(p, PsshInfo { count: 2, kids: vec![[0xa1; 16]], versions: vec![0] });
        assert_eq!(m, moov([b"free", b"avc1", b"free"]));
    }

    /// DEF-ATV-KEY-DIAG2: 2 encrypted sample entries (H7): both types and `tenc` key ids; a
    /// clear entry has none. Cut anywhere: no panic.
    #[test]
    fn stsd_entries_lists_every_entry() {
        let entry = |t: &[u8; 4], skip: usize, kid: u8| {
            let mut tenc = vec![0, 0, 0, 0, 0, 0, 1, 8];
            tenc.extend([kid; 16]);
            let mut b = vec![0; skip];
            b.extend(bx(b"sinf", &[bx(b"frma", b"mp4a"), bx(b"schi", &bx(b"tenc", &tenc))].concat()));
            bx(t, &b)
        };
        let m = moov_with(&[0; 24], &[entry(b"enca", 28, 1), entry(b"encv", 78, 2), bx(b"mp4a", &[0; 28])].concat());
        let e = |kind: &[u8; 4], kid: Option<u8>| StsdEntry { kind: *kind, kid: kid.map(|k| [k; 16]) };
        assert_eq!(stsd_entries(&m), [e(b"enca", Some(1)), e(b"encv", Some(2)), e(b"mp4a", None)]);
        for n in 0..m.len() {
            stsd_entries(&m[..n]);
        }
    }

    /// DEF-ATV-KEY-DIAG2 (H6): the `seig` key ids of all `sgpd` versions; other grouping
    /// types do not count; bad input gives no panic.
    #[test]
    fn seig_cases() {
        let group = |t: &[u8; 4], kind: &[u8; 4], ver: u8, rest: &[u8]| bx(t, &[&[ver, 0, 0, 0][..], kind, rest].concat());
        let moof = |b: &[Vec<u8>]| bx(b"moof", &bx(b"traf", &b.concat()));
        let entry = |kid: u8| [&[0, 0x19, 1, 8][..], &[kid; 16]].concat();
        // Constant IV of 2 bytes.
        let civ = |kid: u8| [&[0, 0x19, 1, 0][..], &[kid; 16], &[2, 9, 9]].concat();
        let be = |n: u32| n.to_be_bytes().to_vec();
        let bodies = [
            (0, [be(2), civ(1), entry(2)].concat()),
            (1, [be(20), be(2), entry(1), entry(2)].concat()),
            (1, [be(0), be(2), be(23), civ(1), be(20), entry(2)].concat()),
            (2, [be(20), be(1), be(2), entry(1), entry(2)].concat()),
            // Version 2 without default_length (ISO/IEC 14496-12:2015).
            (2, [be(1), be(2), civ(1), entry(2)].concat()),
        ];
        for (ver, body) in &bodies {
            let m = moof(&[group(b"sgpd", b"seig", *ver, body), group(b"sbgp", b"seig", 0, &[0; 4])]);
            assert_eq!(moof_seig(&m), SeigInfo { sgpd: true, kids: vec![[1; 16], [2; 16]], sbgp: true }, "version {ver}");
            // Only in the sample table of the moov.
            let stbl = bx(b"stbl", &group(b"sgpd", b"seig", *ver, body));
            let moov = bx(b"moov", &bx(b"trak", &bx(b"mdia", &bx(b"minf", &stbl))));
            assert_eq!(moov_seig(&moov), SeigInfo { sgpd: true, kids: vec![[1; 16], [2; 16]], sbgp: false }, "version {ver}");
            for n in 0..m.len() {
                moof_seig(&m[..n]);
            }
        }
        // Cut inside the box: no panic.
        for (ver, body) in &bodies {
            for n in 0..body.len() {
                moof_seig(&moof(&[group(b"sgpd", b"seig", *ver, &body[..n])]));
            }
        }
        let roll = moof(&[group(b"sgpd", b"roll", 1, &bodies[1].1), group(b"sbgp", b"roll", 0, &[0; 4])]);
        assert_eq!(moof_seig(&roll), SeigInfo::default());
        // A huge count or length ends the read.
        let huge = moof(&[group(b"sgpd", b"seig", 1, &[be(20), be(u32::MAX), entry(1)].concat())]);
        assert_eq!(moof_seig(&huge), SeigInfo { sgpd: true, kids: vec![[1; 16]], sbgp: false });
    }

    #[test]
    fn widevine_kids_cases() {
        let widevine_kids = |body: &[u8]| PsshInfo::of(&bx(b"pssh", body)).kids;
        let (a, b) = ([1u8; 16], [2u8; 16]);
        // Version 1 list and message: each key once.
        let v1 = pssh(WIDEVINE_SYSTEM, &[a], &wv_data(&[a, b]));
        assert_eq!(widevine_kids(&v1), [a, b]);
        // Cut anywhere: no panic, never a key that is not there.
        for n in 0..v1.len() {
            assert!(widevine_kids(&v1[..n]).iter().all(|k| *k == a || *k == b));
        }
        // A huge KID count or field length ends the read.
        let mut bad = v1.clone();
        bad[20..24].fill(0xff);
        assert!(widevine_kids(&bad).is_empty());
        let huge = [&[0x12][..], &[0xff; 9], &[1]].concat();
        assert!(widevine_kids(&pssh(WIDEVINE_SYSTEM, &[], &huge)).is_empty());
        // A bad pssh does not fail the moov.
        let mut m = bx(b"moov", &bx(b"pssh", &[0; 3]));
        let n = m.len();
        assert_eq!(rewrite_moov(&mut m, 0, n).unwrap().1, PsshInfo { count: 1, ..Default::default() });
        // At most MAX_PSSH_KIDS.
        let many: Vec<[u8; 16]> = (0..100).map(|i| [i; 16]).collect();
        assert_eq!(widevine_kids(&pssh(WIDEVINE_SYSTEM, &[], &wv_data(&many))).len(), MAX_PSSH_KIDS);
    }

    #[test]
    fn box_fields_out_of_bounds() {
        let rw = |mut m: Vec<u8>| {
            let n = m.len();
            rewrite_moov(&mut m, 0, n)
        };
        let frma = bx(b"frma", b"avc1");
        // A good encv: crypto info read, entry renamed.
        let c = rw(moov_with(&[0; 24], &encv(&[frma.clone(), tenc(8, &[])]))).unwrap().0.unwrap();
        assert_eq!((c.iv_size, c.kid, &c.scheme), (8, [0x11; 16], b"cenc"));
        // frma shorter than its 4-byte field.
        assert!(rw(moov_with(&[0; 24], &encv(&[bx(b"frma", b"av")]))).is_err());
        // schm without the scheme type.
        assert!(rw(moov_with(&[0; 24], &encv(&[frma.clone(), bx(b"schm", &[0; 6])]))).is_err());
        // tenc cut before the KID end, and a constant IV longer than the box.
        assert!(rw(moov_with(&[0; 24], &encv(&[frma.clone(), bx(b"schi", &bx(b"tenc", &[0; 10]))]))).is_err());
        assert!(rw(moov_with(&[0; 24], &encv(&[frma.clone(), tenc(0, &[16, 1, 2])]))).is_err());
        assert!(rw(moov_with(&[0; 24], &encv(&[frma, tenc(17, &[])]))).is_err());
        // avc1 too short for width/height; mdhd too short for the timescale.
        assert!(video_info(&moov_with(&[0; 24], &bx(b"avc1", &[0; 20]))).is_err());
        assert!(video_info(&moov_with(&[0; 4], &bx(b"avc1", &[0; 20]))).is_err());
        // esds with a descriptor longer than the box.
        let mut mp4a = vec![0; 28];
        mp4a.extend(bx(b"esds", &[0, 0, 0, 0, 0x05, 0x10, 1, 2]));
        assert!(audio_info(&moov_with(&[0; 24], &bx(b"mp4a", &mp4a))).is_err());
        // avcC cut inside a parameter set: no panic, the complete sets only.
        assert_eq!(avcc_annexb(&[1, 0x64, 0, 0x28, 0xFF, 0xE1, 0, 2, 0x67, 0x64, 1, 0, 9, 0x68]), (vec![0, 0, 0, 1, 0x67, 0x64], 4));
    }

    #[test]
    fn fragment_fields_out_of_bounds() {
        // tfhd shorter than its flags say (default duration and size).
        let mut tfhd = vec![0, 0, 0, 0x18];
        tfhd.extend(1u32.to_be_bytes());
        let moof = bx(b"moof", &bx(b"traf", &bx(b"tfhd", &tfhd)));
        assert!(fragment_samples(&moof, moof.len(), None).is_err());
        // trun with 2 samples but one sample size.
        let mut trun = vec![0, 0, 2, 0];
        trun.extend(2u32.to_be_bytes());
        trun.extend(1u32.to_be_bytes());
        let traf = [bx(b"tfhd", &[0; 8]), bx(b"trun", &trun)].concat();
        let moof = bx(b"moof", &bx(b"traf", &traf));
        assert!(fragment_samples(&moof, moof.len(), None).is_err());
        // Negative data offset.
        let mut trun = vec![0, 0, 2, 1];
        trun.extend(1u32.to_be_bytes());
        trun.extend((-100i32).to_be_bytes());
        trun.extend(1u32.to_be_bytes());
        let traf = [bx(b"tfhd", &[0; 8]), bx(b"trun", &trun)].concat();
        let moof = bx(b"moof", &bx(b"traf", &traf));
        assert!(fragment_samples(&moof, moof.len(), None).is_err());
        // tfdt: good v1, and cut.
        let mut tfdt = vec![1, 0, 0, 0];
        tfdt.extend(123456789u64.to_be_bytes());
        let moof = bx(b"moof", &bx(b"traf", &[bx(b"tfhd", &[0; 8]), bx(b"tfdt", &tfdt)].concat()));
        assert_eq!(moof_tfdt(&moof, None).unwrap(), 123456789);
        let moof = bx(b"moof", &bx(b"traf", &[bx(b"tfhd", &[0; 8]), bx(b"tfdt", &tfdt[..8])].concat()));
        assert!(moof_tfdt(&moof, None).is_err());
        assert!(fragment_samples(&moof, moof.len(), None).is_err());
    }

    /// tfhd (flags `hflags`, default duration `dd` when 0x8) + tfdt v1 + trun of `n` samples
    /// with sizes only (flag 0x200), each 1 byte, data offset pointing past the moof.
    fn frag_with(hflags: u32, dd: u32, tfdt: u64, n: u32) -> Vec<u8> {
        let mut tfhd = hflags.to_be_bytes().to_vec();
        tfhd.extend(1u32.to_be_bytes());
        if hflags & 8 != 0 { tfhd.extend(dd.to_be_bytes()); }
        let mut tf = vec![1, 0, 0, 0];
        tf.extend(tfdt.to_be_bytes());
        let mut trun = 0x201u32.to_be_bytes().to_vec();
        trun.extend(n.to_be_bytes());
        trun.extend(0u32.to_be_bytes()); // data offset, patched below
        for _ in 0..n { trun.extend(1u32.to_be_bytes()); }
        let mut moof = bx(b"moof", &bx(b"traf", &[bx(b"tfhd", &tfhd), bx(b"tfdt", &tf), bx(b"trun", &trun)].concat()));
        let off = moof.len() as u32 + 8;
        let p = moof.len() - (4 * n as usize) - 4;
        moof[p..p + 4].copy_from_slice(&off.to_be_bytes());
        moof.extend(bx(b"mdat", &vec![0xAA; n as usize]));
        moof
    }

    #[test]
    fn trex_default_duration_used() {
        let mut trex = vec![0; 4];
        trex.extend(1u32.to_be_bytes());
        trex.extend(1u32.to_be_bytes());
        trex.extend(1024u32.to_be_bytes());
        trex.extend([0; 8]);
        let moov = bx(b"moov", &[bx(b"mvhd", &[0; 20]), bx(b"mvex", &bx(b"trex", &trex))].concat());
        assert_eq!(trex_default_duration(&moov, None), Some(1024));
        assert_eq!(trex_default_duration(&bx(b"moov", &bx(b"mvhd", &[0; 20])), None), None);
        // trex cut before the duration.
        assert_eq!(trex_default_duration(&bx(b"moov", &bx(b"mvex", &bx(b"trex", &trex[..14]))), None), None);
        // Neither trun nor tfhd has a duration: the trex value counts.
        let f = frag_with(0, 0, 1000, 3);
        let moof_end = f.len() - 11;
        let s = fragment_samples_with(&f, moof_end, None, 1024, None).unwrap();
        assert_eq!(s.iter().map(|x| (x.dts, x.dur)).collect::<Vec<_>>(), vec![(1000, 1024), (2024, 1024), (3048, 1024)]);
        // Without trex (old entry point) the duration stays 0, as before.
        assert!(fragment_samples(&f, moof_end, None).unwrap().iter().all(|x| x.dts == 1000 && x.dur == 0));
        // The tfhd default wins over trex.
        let f = frag_with(8, 512, 0, 2);
        let s = fragment_samples_with(&f, f.len() - 10, None, 1024, None).unwrap();
        assert_eq!(s.iter().map(|x| x.dur).collect::<Vec<_>>(), vec![512, 512]);
    }

    #[test]
    fn dts_overflow_is_an_error() {
        let f = frag_with(8, 10, u64::MAX - 15, 3);
        let e = fragment_samples(&f, f.len() - 11, None).err().expect("overflow error");
        assert!(format!("{e:#}").contains("overflow"), "{e:#}");
        // Just fits: last sample at MAX - 5, the end at MAX - 5 + 10 would overflow only after it.
        let f = frag_with(8, 10, u64::MAX - 30, 3);
        assert_eq!(fragment_samples(&f, f.len() - 11, None).unwrap().len(), 3);
    }

    #[test]
    fn sample_total_limited_over_trafs() {
        // Two trafs, each with a trun whose count fits the fragment alone, but not together.
        // tfhd default size 0 and no per-sample fields: the samples take no bytes.
        let mut trun = 0u32.to_be_bytes().to_vec();
        let traf = |n: u32, trun: &mut Vec<u8>| {
            trun.truncate(4);
            trun.extend(n.to_be_bytes());
            bx(b"traf", &[bx(b"tfhd", &[0; 8]), bx(b"trun", trun)].concat())
        };
        let a = traf(50, &mut trun);
        let b = traf(50, &mut trun);
        let moof = bx(b"moof", &[a, b].concat());
        assert_eq!(moof.len(), 88);
        let e = fragment_samples(&moof, moof.len(), None).err().expect("count error");
        assert!(format!("{e:#}").contains("samples in a"), "{e:#}");
        // One traf alone is accepted.
        let one = bx(b"moof", &traf(30, &mut trun));
        assert_eq!(fragment_samples(&one, one.len(), None).unwrap().len(), 30);
    }

    /// moof+mdat with one traf: tfdt 1000, default duration 10, one trun per entry of `truns`
    /// (sample sizes; true: with a data offset), and a senc with `senc` 8-byte IVs (`[i; 8]`
    /// for sample `i`). `gap` bytes come before the data of each trun with a data offset.
    /// Returns the unit and the moof end.
    fn multi_trun(truns: &[(&[u32], bool)], gap: usize, senc: Option<u8>) -> (Vec<u8>, usize) {
        let be = |v: u32| v.to_be_bytes();
        let build = |moof_len: usize| {
            let mut data = Vec::new();
            let mut boxes = vec![bx(b"tfhd", &[be(8), be(1), be(10)].concat()), bx(b"tfdt", &[be(0), be(1000)].concat())];
            for &(sizes, with_off) in truns {
                let mut t = [be(0x200 | u32::from(with_off)), be(sizes.len() as u32)].concat();
                if with_off {
                    data.resize(data.len() + gap, 0);
                    t.extend(be((moof_len + 8 + data.len()) as u32));
                }
                for &n in sizes {
                    t.extend(be(n));
                    data.resize(data.len() + n as usize, 0xAA);
                }
                boxes.push(bx(b"trun", &t));
            }
            if let Some(n) = senc {
                let ivs: Vec<u8> = (0..n).flat_map(|i| [i; 8]).collect();
                boxes.push(bx(b"senc", &[&be(0)[..], &be(n.into()), &ivs].concat()));
            }
            (bx(b"moof", &bx(b"traf", &boxes.concat())), data)
        };
        let end = build(0).0.len();
        let (moof, data) = build(end);
        ([moof, bx(b"mdat", &data)].concat(), end)
    }

    fn cenc8() -> TrackCrypto {
        TrackCrypto { scheme: *b"cenc", kid: [1; 16], iv_size: 8, const_iv: Vec::new(), crypt: 0, skip: 0 }
    }

    /// DEF-MP4-MULTI-TRUN: offset (from the first data byte), size and dts of each sample.
    fn placed(s: &[FragSample], moof_end: usize) -> Vec<(usize, usize, u64)> {
        s.iter().map(|x| (x.off - moof_end - 8, x.size, x.dts)).collect()
    }

    #[test]
    fn multi_trun_encrypted() {
        let (f, end) = multi_trun(&[(&[3, 4, 5], true), (&[6, 7], true)], 2, Some(5));
        let s = fragment_samples(&f, end, Some(&cenc8())).unwrap();
        assert_eq!(placed(&s, end), [(2, 3, 1000), (5, 4, 1010), (9, 5, 1020), (16, 6, 1030), (22, 7, 1040)]);
        for (i, x) in s.iter().enumerate() {
            assert!(x.encrypted);
            assert_eq!(x.iv[..8], [i as u8; 8]);
        }
    }

    #[test]
    fn multi_trun_clear() {
        let (f, end) = multi_trun(&[(&[3, 4, 5], true), (&[6, 7], true)], 2, None);
        let s = fragment_samples(&f, end, None).unwrap();
        assert_eq!(placed(&s, end), [(2, 3, 1000), (5, 4, 1010), (9, 5, 1020), (16, 6, 1030), (22, 7, 1040)]);
        assert!(s.iter().all(|x| !x.encrypted));
    }

    #[test]
    fn multi_trun_without_data_offset() {
        let (f, end) = multi_trun(&[(&[3, 4, 5], true), (&[6, 7], false)], 2, Some(5));
        let s = fragment_samples(&f, end, Some(&cenc8())).unwrap();
        assert_eq!(placed(&s, end), [(2, 3, 1000), (5, 4, 1010), (9, 5, 1020), (14, 6, 1030), (20, 7, 1040)]);
    }

    #[test]
    fn multi_trun_senc_count() {
        let (f, end) = multi_trun(&[(&[3, 4, 5], true), (&[6, 7], true)], 0, Some(4));
        let e = fragment_samples(&f, end, Some(&cenc8())).err().expect("count error");
        assert_eq!(e.to_string(), "senc count 4 != trun count 5 (2 truns)");
    }

    /// moov with mvhd (timescale `mts`), one trak with mdhd (timescale `ts`) and, when
    /// given, an elst body (fullbox header included).
    fn elst_moov(mts: u32, ts: u32, elst: Option<Vec<u8>>) -> Vec<u8> {
        let hd = |t: u32| {
            let mut v = vec![0; 20];
            v[12..16].copy_from_slice(&t.to_be_bytes());
            v
        };
        let mut trak = bx(b"mdia", &bx(b"mdhd", &hd(ts)));
        if let Some(e) = elst {
            trak.extend(bx(b"edts", &bx(b"elst", &e)));
        }
        bx(b"moov", &[bx(b"mvhd", &hd(mts)), bx(b"trak", &trak)].concat())
    }

    /// elst body: version, then (segment_duration, media_time) entries.
    fn elst_body(version: u8, entries: &[(u64, i64)]) -> Vec<u8> {
        let mut v = vec![version, 0, 0, 0];
        v.extend((entries.len() as u32).to_be_bytes());
        for &(d, m) in entries {
            if version == 1 {
                v.extend(d.to_be_bytes());
                v.extend(m.to_be_bytes());
            } else {
                v.extend((d as u32).to_be_bytes());
                v.extend((m as i32).to_be_bytes());
            }
            v.extend([0, 1, 0, 0]); // media_rate 1.0
        }
        v
    }

    #[test]
    fn edit_list_versions() {
        // AAC priming: 1024 samples at 48 kHz, v0 and v1.
        for ver in [0, 1] {
            let e = edit_list(&elst_moov(1000, 48000, Some(elst_body(ver, &[(0, 1024)]))), None).unwrap().unwrap();
            assert_eq!((e.media_time, e.empty, e.timescale, e.origin_us), (1024, 0, 48000, 21333), "v{ver}");
            assert!((e.media_time_secs() - 1024.0 / 48000.0).abs() < 1e-12);
            assert_eq!(e.empty_secs(), 0.0);
        }
        // v1 with a media_time past 32 bits.
        let e = edit_list(&elst_moov(1000, 90000, Some(elst_body(1, &[(0, 90000 << 20)]))), None).unwrap().unwrap();
        assert_eq!(e.origin_us, 1_000_000 << 20);
    }

    #[test]
    fn edit_list_empty_edit() {
        // 0.5 s empty edit (movie timescale 1000), then media_time 2 frames at 12800.
        let e = edit_list(&elst_moov(1000, 12800, Some(elst_body(0, &[(500, -1), (100_000, 1024)]))), None).unwrap().unwrap();
        assert_eq!((e.media_time, e.empty), (1024, 500));
        assert_eq!(e.empty_secs(), 0.5);
        assert_eq!(e.origin_us, 80_000 - 500_000);
        // Only empty edits: media_time 0.
        let e = edit_list(&elst_moov(1000, 12800, Some(elst_body(1, &[(250, -1)]))), None).unwrap().unwrap();
        assert_eq!((e.media_time, e.empty, e.origin_us), (0, 250, -250_000));
        // The edits after the first one with media_time >= 0 are not read.
        let e = edit_list(&elst_moov(1000, 48000, Some(elst_body(0, &[(0, 2112), (10, -1)]))), None).unwrap().unwrap();
        assert_eq!((e.media_time, e.empty, e.origin_us), (2112, 0, 44_000));
    }

    #[test]
    fn edit_list_missing() {
        assert_eq!(edit_list(&elst_moov(1000, 48000, None), None).unwrap(), None);
        // No trak at all.
        let mut hd = vec![0; 20];
        hd[12..16].copy_from_slice(&1000u32.to_be_bytes());
        assert_eq!(edit_list(&bx(b"moov", &bx(b"mvhd", &hd)), None).unwrap(), None);
    }

    #[test]
    fn edit_list_bad_lengths() {
        // entry_count larger than the box (v0, v1), and a count that overflows the size.
        for (ver, n) in [(0u8, 2u32), (1, 2), (0, u32::MAX), (1, u32::MAX)] {
            let mut b = elst_body(ver, &[(0, 1024)]);
            b[4..8].copy_from_slice(&n.to_be_bytes());
            assert!(edit_list(&elst_moov(1000, 48000, Some(b)), None).is_err(), "v{ver} count {n}");
        }
        // Truncated header, unknown version, zero timescales, empty edit overflow.
        assert!(edit_list(&elst_moov(1000, 48000, Some(vec![0, 0, 0, 0, 0, 0])), None).is_err());
        assert!(edit_list(&elst_moov(1000, 48000, Some(elst_body(2, &[]))), None).is_err());
        assert!(edit_list(&elst_moov(1000, 0, Some(elst_body(0, &[(0, 1024)]))), None).is_err());
        assert!(edit_list(&elst_moov(0, 48000, Some(elst_body(0, &[(5, -1), (0, 0)]))), None).is_err());
        assert!(edit_list(&elst_moov(1000, 48000, Some(elst_body(1, &[(u64::MAX, -1), (1, -1), (0, 0)]))), None).is_err());
        // media_time near i64::MAX at timescale 1: the µs value does not fit.
        assert!(edit_list(&elst_moov(1000, 1, Some(elst_body(1, &[(0, i64::MAX)]))), None).is_err());
        // Bad box sizes inside the trak.
        let mut m = elst_moov(1000, 48000, Some(elst_body(0, &[(0, 1024)])));
        let n = m.len();
        m[n - 28..n - 24].copy_from_slice(&999u32.to_be_bytes()); // elst size past its parent
        assert!(edit_list(&m, None).is_err());
    }

    /// A track of `two_tracks`: track_ID, handler type, media timescale, elst media_time and
    /// sample entry.
    type TrakSpec<'a> = (u32, &'a [u8; 4], u32, i64, &'a [u8]);

    /// moov with one trak and one trex (default duration 100 * track_ID) per entry of `list`.
    fn moov_of(list: &[TrakSpec]) -> Vec<u8> {
        let be = |v: &[u32]| v.iter().flat_map(|x| x.to_be_bytes()).collect::<Vec<u8>>();
        let mut boxes = vec![bx(b"mvhd", &be(&[0, 0, 0, 1000, 0]))];
        let mut trexs = Vec::new();
        for &(id, kind, ts, media_time, entry) in list {
            let stsd = [&be(&[0, 1])[..], entry].concat();
            let mdia = [
                bx(b"mdhd", &be(&[0, 0, 0, ts, 0])),
                bx(b"hdlr", &[&be(&[0, 0])[..], kind, &[0; 13]].concat()),
                bx(b"minf", &bx(b"stbl", &bx(b"stsd", &stsd))),
            ];
            let trak = [
                bx(b"tkhd", &be(&[0, 0, 0, id, 0])),
                bx(b"edts", &bx(b"elst", &elst_body(0, &[(0, media_time)]))),
                bx(b"mdia", &mdia.concat()),
            ];
            boxes.push(bx(b"trak", &trak.concat()));
            trexs.extend(bx(b"trex", &be(&[0, id, 1, 100 * id, 0, 0])));
        }
        boxes.push(bx(b"mvex", &trexs));
        bx(b"moov", &boxes.concat())
    }

    /// Encrypted H.264 sample entry, 1920x1080, with key id `[0x11; 16]`.
    fn encv_avc() -> Vec<u8> {
        let mut e = vec![0; 78];
        e[24..26].copy_from_slice(&1920u16.to_be_bytes());
        e[26..28].copy_from_slice(&1080u16.to_be_bytes());
        e.extend(bx(b"avcC", &[1, 0x64, 0, 0x28, 0xFF, 0xE0, 0]));
        e.extend(bx(b"sinf", &[bx(b"frma", b"avc1"), tenc(8, &[])].concat()));
        bx(b"encv", &e)
    }

    /// Clear AAC sample entry with a 2-byte AudioSpecificConfig.
    fn mp4a() -> Vec<u8> {
        bx(b"mp4a", &[&[0; 28][..], &bx(b"esds", &[0, 0, 0, 0, 0x05, 2, 0x11, 0x90])].concat())
    }

    /// DEF-MP4-MULTI-TRACK: a video track and a CEA-608 caption track, in both orders: every
    /// value is the video track's.
    #[test]
    fn caption_track_is_not_read() {
        let (e, c608) = (encv_avc(), bx(b"c608", &[0; 8]));
        let video: TrakSpec = (1, VIDEO, 24000, 2002, &e);
        let caption: TrakSpec = (2, b"clcp", 600, 77, &c608);
        for list in [[video, caption], [caption, video]] {
            let m = moov_of(&list);
            let vi = video_info(&m).unwrap();
            assert_eq!((vi.width, vi.height, vi.timescale, vi.track_id), (1920, 1080, 24000, Some(1)));
            assert_eq!(vi.crypto.unwrap().kid, [0x11; 16]);
            assert_eq!(track_id(&m, VIDEO).unwrap(), Some(1));
            let el = edit_list(&m, vi.track_id).unwrap().unwrap();
            assert_eq!((el.media_time, el.timescale), (2002, 24000));
            assert_eq!(trex_default_duration(&m, vi.track_id), Some(100));
            assert_eq!(init_line(&m, VIDEO).unwrap(), "[mp4] init traks=2 play_track=1 others=c608");
            assert!(audio_info(&m).is_err());
            // Cut anywhere: no panic.
            for n in 8..m.len() {
                let _ = (video_info(&m[..n]), init_line(&m[..n], VIDEO), edit_list(&m[..n], Some(1)));
            }
        }
        // An id that no track has.
        let m = moov_of(&[video, caption]);
        assert!(edit_list(&m, Some(9)).is_err());
        assert_eq!(trex_default_duration(&m, Some(9)), None);
    }

    /// The audio track next to an encrypted video track: its own values, and no key of the video.
    #[test]
    fn audio_track_next_to_video() {
        let (e, a) = (encv_avc(), mp4a());
        for list in [[(1, VIDEO, 24000, 0, &e[..]), (2, AUDIO, 48000, 1024, &a[..])], [(2, AUDIO, 48000, 1024, &a[..]), (1, VIDEO, 24000, 0, &e[..])]] {
            let m = moov_of(&list);
            let ai = audio_info(&m).unwrap();
            assert_eq!((ai.asc, ai.timescale, ai.track_id), (vec![0x11, 0x90], 48000, Some(2)));
            assert!(ai.crypto.is_none());
            assert_eq!(edit_list(&m, Some(2)).unwrap().unwrap().media_time, 1024);
            assert_eq!(trex_default_duration(&m, Some(2)), Some(200));
        }
    }

    #[test]
    fn needs_one_track_of_the_type() {
        let (e, c608) = (encv_avc(), bx(b"c608", &[0; 8]));
        let video = |id| (id, VIDEO, 24000, 0, &e[..]);
        let caption = |id| (id, b"clcp", 600, 0, &c608[..]);
        let err = |list: &[TrakSpec]| video_info(&moov_of(list)).err().expect("error").to_string();
        assert_eq!(err(&[caption(1), caption(2)]), "moov with 2 tracks has 0 of type vide, not 1");
        assert_eq!(err(&[caption(1)]), "moov with 1 tracks has 0 of type vide, not 1");
        assert_eq!(err(&[video(1), video(2)]), "moov with 2 tracks has 2 of type vide, not 1");
        assert_eq!(err(&[]), "moov with 0 tracks has 0 of type vide, not 1");
        // One track: there is no other to tell it from.
        let m = moov_of(&[video(5)]);
        assert_eq!(video_info(&m).unwrap().track_id, None);
        assert_eq!(init_line(&m, VIDEO).unwrap(), "[mp4] init traks=1 play_track=5 others=-");
    }

    /// An encrypted video and an encrypted audio track with different key ids: the video's key
    /// id, in both orders. Without a video track: the audio's.
    #[test]
    fn init_kid_is_of_the_selected_track() {
        let e = encv_avc();
        let mut schi = tenc(8, &[]);
        let n = schi.len();
        schi[n - 16..].fill(0x22);
        let a = bx(b"enca", &[&[0; 28][..], &bx(b"sinf", &[bx(b"frma", b"mp4a"), schi].concat())].concat());
        let c608 = bx(b"c608", &[0; 8]);
        let video: TrakSpec = (1, VIDEO, 24000, 0, &e);
        let audio: TrakSpec = (2, AUDIO, 48000, 0, &a);
        let caption: TrakSpec = (3, b"clcp", 600, 0, &c608);
        assert_eq!(init_kid(&moov_of(&[video, audio])), Some([0x11; 16]));
        assert_eq!(init_kid(&moov_of(&[audio, video])), Some([0x11; 16]));
        assert_eq!(init_kid(&moov_of(&[caption, audio])), Some([0x22; 16]));
        assert_eq!(init_kid(&moov_of(&[audio])), Some([0x22; 16]));
        // A clear video track: not the key of the audio.
        let clear = bx(b"avc1", &[0; 78]);
        assert_eq!(init_kid(&moov_of(&[(1, VIDEO, 24000, 0, &clear), audio])), None);
    }

    /// moof+mdat with one traf per entry of `list`: track_ID, tfdt, number of samples and
    /// sample size; the sample data in the same order, each byte the track_ID. A senc with
    /// 8-byte IVs for track 1. Returns the unit and the moof end.
    fn multi_traf(list: &[(u32, u32, u32, u32)]) -> (Vec<u8>, usize) {
        let be = |v: &[u32]| v.iter().flat_map(|x| x.to_be_bytes()).collect::<Vec<u8>>();
        let build = |moof_len: usize| {
            let (mut data, mut trafs) = (Vec::new(), Vec::new());
            for &(id, tfdt, n, size) in list {
                let mut boxes = vec![
                    bx(b"tfhd", &be(&[0x18, id, 10, size])),
                    bx(b"tfdt", &be(&[0, tfdt])),
                    bx(b"trun", &be(&[1, n, (moof_len + 8 + data.len()) as u32])),
                ];
                if id == 1 {
                    boxes.push(bx(b"senc", &[be(&[0, n]), (0..n).flat_map(|i| [i as u8; 8]).collect()].concat()));
                }
                trafs.extend(bx(b"traf", &boxes.concat()));
                data.resize(data.len() + (n * size) as usize, id as u8);
            }
            (bx(b"moof", &trafs), data)
        };
        let end = build(0).0.len();
        let (moof, data) = build(end);
        ([moof, bx(b"mdat", &data)].concat(), end)
    }

    /// DEF-MP4-MULTI-TRACK: 87 video samples and 2 caption samples in one moof, in both orders.
    #[test]
    fn caption_traf_is_skipped() {
        let (video, caption) = ((1, 5000, 87, 3), (2, 70, 2, 4));
        for (list, at) in [([video, caption], 0), ([caption, video], 8)] {
            let (f, end) = multi_traf(&list);
            let s = fragment_samples_with(&f, end, Some(&cenc8()), 0, Some(1)).unwrap();
            assert_eq!(s.len(), 87);
            for (i, x) in s.iter().enumerate() {
                assert_eq!((x.off, x.size, x.dts), (end + 8 + at + 3 * i, 3, 5000 + 10 * i as u64));
                assert_eq!(f[x.off..x.off + x.size], [1; 3]);
                assert!(x.encrypted && x.iv[..8] == [i as u8; 8]);
            }
            assert_eq!(moof_tfdt(&f[..end], Some(1)).unwrap(), 5000);
            assert_eq!(moof_tfdt(&f[..end], Some(2)).unwrap(), 70);
            assert_eq!(moof_tfdt(&f[..end], None).unwrap(), u64::from(list[0].1));
            assert!(moof_tfdt(&f[..end], Some(9)).is_err());
            assert_eq!(skipped_trafs(&f, end, Some(1)), [(2, 2)]);
            assert_eq!(skipped_trafs(&f, end, Some(2)), [(1, 87)]);
            // A moov with one track: nothing is left out.
            assert_eq!(fragment_samples(&f, end, None).unwrap().len(), 89);
            assert!(skipped_trafs(&f, end, None).is_empty());
        }
    }

    #[test]
    fn movie_duration_mehd_mvhd() {
        let mut mvhd = vec![0; 20];
        mvhd[12..16].copy_from_slice(&1000u32.to_be_bytes());
        mvhd[16..20].copy_from_slice(&5000u32.to_be_bytes());
        let init = [bx(b"ftyp", b"isom"), bx(b"moov", &bx(b"mvhd", &mvhd))].concat();
        assert_eq!(movie_duration(&init).unwrap(), Some(5.0));
        let mut mehd = vec![0; 8];
        mehd[4..8].copy_from_slice(&7500u32.to_be_bytes());
        let init = bx(b"moov", &[bx(b"mvhd", &mvhd), bx(b"mvex", &bx(b"mehd", &mehd))].concat());
        assert_eq!(movie_duration(&init).unwrap(), Some(7.5));
        assert!(movie_duration(&bx(b"moov", &bx(b"mvhd", &mvhd[..10]))).is_err());
    }
}
