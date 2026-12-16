//! Seek index: time -> byte range from the sidx box, and HTTP Range download from a fragment (G6).
//! The sidx box lists every fragment (moof+mdat) of a stream with its duration and size.
//! `load` reads the init segment and the sidx with HTTP Range requests; `open_from` streams
//! the file from the start of one fragment. Only byte positions and times are read here.

use anyhow::{anyhow, bail, Result};
use std::borrow::Cow;
use std::io::Read;
use std::sync::atomic::{AtomicUsize, Ordering};

/// First read of the file head when the sidx position is unknown; doubled up to `PROBE_MAX`.
const PROBE_FIRST: usize = 64 << 10;
const PROBE_MAX: usize = 4 << 20;

/// One fragment (moof+mdat). `start` and `dur` are in the stream timescale; `offset` is the
/// file position of the moof. `start` is the sidx `earliest_presentation_time`: a
/// presentation time (pts = dts + cto), not the tfdt decode time. Compare it with pts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fragment {
    pub start: i64,
    pub dur: i64,
    pub offset: u64,
    pub size: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SegIndex {
    pub timescale: u32,
    pub fragments: Vec<Fragment>,
}

impl SegIndex {
    /// Index of the fragment that holds `t_secs` (presentation time): fragment k holds
    /// [start_k, start_k+1). A time before the first fragment gives 0, a time after the last
    /// gives the last. The index must not be empty (`parse_sidx` and `load` never return an
    /// empty one); for an empty index the result 0 is not a valid fragment.
    pub fn locate(&self, t_secs: f64) -> usize {
        let t = (t_secs * self.timescale as f64).floor();
        self.fragments.partition_point(|f| f.start as f64 <= t).saturating_sub(1)
    }

    /// Start and end of fragment `i` in µs of presentation time (sidx times, no edit list).
    /// None when `i` is out of range.
    pub fn bounds_us(&self, i: usize) -> Option<(i64, i64)> {
        let f = self.fragments.get(i)?;
        let us = |t: i64| (t as i128 * 1_000_000 / self.timescale.max(1) as i128) as i64;
        Some((us(f.start), us(f.start + f.dur)))
    }

    /// Sum of all fragment durations, in seconds.
    pub fn duration_secs(&self) -> f64 {
        self.fragments.iter().map(|f| f.dur).sum::<i64>() as f64 / self.timescale as f64
    }
}

/// Big-endian reader over one box; every read past the end is an error.
struct Cur<'a> {
    b: &'a [u8],
    o: usize,
}

impl<'a> Cur<'a> {
    fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        let s = self.o.checked_add(n).and_then(|e| self.b.get(self.o..e));
        let s = s.ok_or_else(|| anyhow!("sidx truncated: need byte {}+{n}, box has {}", self.o, self.b.len()))?;
        self.o += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8> { Ok(self.bytes(1)?[0]) }
    fn u16(&mut self) -> Result<u16> { Ok(u16::from_be_bytes(self.bytes(2)?.try_into().unwrap())) }
    fn u32(&mut self) -> Result<u32> { Ok(u32::from_be_bytes(self.bytes(4)?.try_into().unwrap())) }
    fn u64(&mut self) -> Result<u64> { Ok(u64::from_be_bytes(self.bytes(8)?.try_into().unwrap())) }
}

/// Parse a sidx box (`sidx` starts at the box header). `sidx_end_offset` is the file
/// position of the end of the box; the first fragment starts `first_offset` bytes after it.
/// Version 0 and 1. A reference to another sidx (reference_type 1) is an error.
pub fn parse_sidx(sidx: &[u8], sidx_end_offset: u64) -> Result<SegIndex> {
    let mut c = Cur { b: sidx, o: 0 };
    let mut size = c.u32()? as u64;
    if c.bytes(4)? != b"sidx" { bail!("not a sidx box"); }
    if size == 1 { size = c.u64()?; }
    if size == 0 { size = sidx.len() as u64; }
    if size < c.o as u64 { bail!("sidx: bad box size {size}"); }
    if size > sidx.len() as u64 { bail!("sidx truncated: box size {size}, have {} bytes", sidx.len()); }
    c.b = &sidx[..size as usize];

    let version = c.u8()?;
    c.bytes(3)?; // flags
    c.u32()?; // reference_ID
    let timescale = c.u32()?;
    let (ept, first_offset) = match version {
        0 => (c.u32()? as u64, c.u32()? as u64),
        1 => (c.u64()?, c.u64()?),
        v => bail!("sidx version {v} not supported"),
    };
    c.u16()?; // reserved
    let count = c.u16()?;
    if timescale == 0 { bail!("sidx timescale 0"); }
    if count == 0 { bail!("sidx has no references"); }

    let overflow = || anyhow!("sidx: offset or time overflow");
    let mut offset = sidx_end_offset.checked_add(first_offset).ok_or_else(overflow)?;
    let mut start = i64::try_from(ept).map_err(|_| overflow())?;
    let mut fragments = Vec::with_capacity(count as usize);
    for i in 0..count {
        let r = c.u32()?;
        let dur = c.u32()? as i64;
        c.u32()?; // SAP fields
        if r >> 31 == 1 { bail!("sidx reference {i}: reference_type 1 (nested sidx) not supported"); }
        let size = r & 0x7FFF_FFFF;
        fragments.push(Fragment { start, dur, offset, size });
        offset = offset.checked_add(size as u64).ok_or_else(overflow)?;
        start = start.checked_add(dur).ok_or_else(overflow)?;
    }
    Ok(SegIndex { timescale, fragments })
}

static RANGE_REQUESTS: AtomicUsize = AtomicUsize::new(0);

/// Number of Range requests answered with 206 so far in this process (for test output).
pub fn range_requests() -> usize {
    RANGE_REQUESTS.load(Ordering::Relaxed)
}

/// `url` without its query and fragment, as it is: for decisions on the path (file type).
/// Messages use `url_for_log`, which also masks path segments.
pub fn url_path(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

/// `url` without its query and fragment, and with every path segment that holds `=` or `~`
/// replaced by `…`, for messages: stream URLs carry signature tokens in the query (G7-PLAY
/// review F1) or in the path (Disney+ CDN, DEF-DSN-MULTIMAP).
pub fn url_for_log(url: &str) -> Cow<'_, str> {
    let base = url_path(url);
    if !base.contains(['=', '~']) {
        return Cow::Borrowed(base);
    }
    Cow::Owned(base.split('/').map(|s| if s.contains(['=', '~']) { "…" } else { s }).collect::<Vec<_>>().join("/"))
}

/// `text` with every URL query cut (`?...` up to a space, quote or bracket becomes `?…`) and
/// every path segment that holds `=` replaced by `/…`, for logs of errors that come from
/// other libraries.
pub fn redact_queries(text: &str) -> String {
    let t = regex::Regex::new(r#"\?[^\s"'()<>\[\]]+"#).unwrap().replace_all(text, "?…");
    regex::Regex::new(r#"/[^/?\s"'()<>\[\]]*=[^/?\s"'()<>\[\]]*"#).unwrap().replace_all(&t, "/…").into_owned()
}

/// A ureq error without the URL: the status code, or the transport error kind (and the
/// I/O error kind under it). ureq's own `Display` prints the full URL.
pub fn http_error(e: ureq::Error) -> anyhow::Error {
    match e {
        ureq::Error::Status(code, _) => anyhow!("HTTP {code}"),
        ureq::Error::Transport(t) => {
            let mut cur: Option<&(dyn std::error::Error + 'static)> = std::error::Error::source(&t);
            while let Some(e) = cur {
                if let Some(io) = e.downcast_ref::<std::io::Error>() {
                    return anyhow!("{:?} ({:?})", t.kind(), io.kind());
                }
                cur = e.source();
            }
            anyhow!("{:?}", t.kind())
        }
    }
}

/// An I/O error while reading a body, by kind only (ureq's text may hold the URL).
pub fn read_error(e: &std::io::Error) -> String {
    format!("read error {:?}", e.kind())
}

/// GET with `Range: bytes=<start>-[<end>]`. Anything but 206 with a Content-Range from
/// `start` is an error; a 200 (no Range support) is dropped without reading the body.
fn get_range(agent: &ureq::Agent, url: &str, start: u64, end: Option<u64>) -> Result<ureq::Response> {
    let range = match end {
        Some(e) => format!("bytes={start}-{e}"),
        None => format!("bytes={start}-"),
    };
    let resp = agent.get(url).set("Range", &range).call().map_err(|e| http_error(e).context(format!("GET {} ({range})", url_for_log(url))))?;
    if resp.status() != 206 {
        bail!("{range}: server answered {} instead of 206 (no Range support)", resp.status());
    }
    let cr = resp.header("Content-Range").unwrap_or_default();
    if !cr.starts_with(&format!("bytes {start}-")) {
        bail!("{range}: unexpected Content-Range {cr:?}");
    }
    RANGE_REQUESTS.fetch_add(1, Ordering::Relaxed);
    Ok(resp)
}

/// Up to `len` bytes from `start`. Fewer bytes means the file ends there.
fn fetch(agent: &ureq::Agent, url: &str, start: u64, len: usize) -> Result<Vec<u8>> {
    let resp = get_range(agent, url, start, Some(start + len as u64 - 1))?;
    let mut v = Vec::with_capacity(len);
    resp.into_reader().take(len as u64).read_to_end(&mut v).map_err(|e| anyhow!("{} ({})", read_error(&e), url_for_log(url)))?;
    Ok(v)
}

type TopBox = ([u8; 4], usize, u64);

/// Top-level boxes whose header is in `buf`, as (type, start, end). The last one may end
/// past `buf`. A size-0 box (to the end of the file) ends the list with end = u64::MAX.
fn top_boxes(buf: &[u8]) -> Result<Vec<TopBox>> {
    let mut v = Vec::new();
    let mut p = 0usize;
    while let Some(h) = buf.get(p..p + 8) {
        let t: [u8; 4] = h[4..8].try_into().unwrap();
        let (size, hl) = match u32::from_be_bytes(h[..4].try_into().unwrap()) {
            0 => {
                v.push((t, p, u64::MAX));
                break;
            }
            1 => match buf.get(p + 8..p + 16) {
                Some(l) => (u64::from_be_bytes(l.try_into().unwrap()), 16),
                None => break,
            },
            n => (n as u64, 8),
        };
        let end = (p as u64).checked_add(size).filter(|_| size >= hl);
        let end = end.ok_or_else(|| anyhow!("top-level box at byte {p}: bad size {size}"))?;
        v.push((t, p, end));
        match usize::try_from(end) {
            Ok(e) if e <= buf.len() => p = e,
            _ => break,
        }
    }
    Ok(v)
}

/// ftyp (when present) + moov from `boxes`; both must lie inside `buf`.
fn init_segment(buf: &[u8], boxes: &[TopBox]) -> Result<Vec<u8>> {
    let whole = |t: &[u8; 4]| boxes.iter().find(|b| &b.0 == t).filter(|b| b.2 <= buf.len() as u64).map(|b| &buf[b.1..b.2 as usize]);
    let moov = whole(b"moov").ok_or_else(|| anyhow!("no moov before the sidx"))?;
    let mut init = whole(b"ftyp").unwrap_or_default().to_vec();
    init.extend_from_slice(moov);
    Ok(init)
}

/// Read the init segment (ftyp + moov) and the sidx of a fragmented MP4 at `url` with
/// HTTP Range requests. `sidx_range` is (offset, size) of the sidx box when known (the
/// Netflix manifest gives it); then one request reads bytes 0 to the sidx end. Otherwise the
/// file head is read (64 KiB, doubled up to 4 MiB) until ftyp, moov and sidx are found.
pub fn load(agent: &ureq::Agent, url: &str, sidx_range: Option<(u64, u32)>) -> Result<(Vec<u8>, SegIndex)> {
    if let Some((off, size)) = sidx_range {
        let end = off.checked_add(size as u64).filter(|&e| e <= PROBE_MAX as u64);
        let end = end.ok_or_else(|| anyhow!("sidx range {off}+{size} ends past {PROBE_MAX} bytes"))? as usize;
        let buf = fetch(agent, url, 0, end)?;
        if buf.len() < end { bail!("file ends at byte {} before the sidx end {end}", buf.len()); }
        let off = off as usize;
        let init = init_segment(&buf[..off], &top_boxes(&buf[..off])?)?;
        let sidx = &buf[off..];
        match top_boxes(sidx)?.first() {
            Some((t, _, e)) if t == b"sidx" && *e == size as u64 => {}
            other => bail!("no sidx box of {size} bytes at byte {off} (found {other:?})"),
        }
        return Ok((init, parse_sidx(sidx, end as u64)?));
    }

    let mut buf = Vec::new();
    let mut want = PROBE_FIRST;
    loop {
        let need = want - buf.len();
        let got = fetch(agent, url, buf.len() as u64, need)?;
        let eof = got.len() < need;
        buf.extend_from_slice(&got);
        let boxes = top_boxes(&buf)?;
        for (i, &(t, s, e)) in boxes.iter().enumerate() {
            match &t {
                b"sidx" if e <= buf.len() as u64 => {
                    let init = init_segment(&buf, &boxes[..i])?;
                    return Ok((init, parse_sidx(&buf[s..e as usize], e)?));
                }
                b"moof" | b"mdat" => bail!("{} at byte {s} before any sidx", String::from_utf8_lossy(&t)),
                _ => {}
            }
        }
        if eof { bail!("no sidx in the file ({} bytes)", buf.len()); }
        if want >= PROBE_MAX { bail!("no complete sidx in the first {PROBE_MAX} bytes"); }
        want = (want * 2).min(PROBE_MAX);
    }
}

/// Stream `url` from the start of fragment `frag` (`Range: bytes=<offset>-`). The reader
/// starts at the moof of that fragment.
pub fn open_from(agent: &ureq::Agent, url: &str, index: &SegIndex, frag: usize) -> Result<impl Read + Send> {
    let f = index.fragments.get(frag).ok_or_else(|| anyhow!("fragment {frag} out of range ({})", index.fragments.len()))?;
    Ok(get_range(agent, url, f.offset, None)?.into_reader())
}

/// Stream fragment `frag` (moof+mdat) from byte `from` of the fragment to its end, with one
/// `Range: bytes=<offset+from>-<offset+size-1>` request. Reading the body to its end lets
/// the agent reuse the connection (no new TCP and TLS handshake for the next fragment).
/// The reader borrows nothing, so another thread can open it (G6-SEEK-FIX2 plan C).
pub fn open_fragment(agent: &ureq::Agent, url: &str, index: &SegIndex, frag: usize, from: u64) -> Result<impl Read + Send + use<>> {
    let f = index.fragments.get(frag).ok_or_else(|| anyhow!("fragment {frag} out of range ({})", index.fragments.len()))?;
    let size = f.size as u64;
    if from >= size { bail!("fragment {frag}: start {from} not before its size {size}"); }
    let start = f.offset.checked_add(from).ok_or_else(|| anyhow!("fragment {frag}: offset overflow"))?;
    Ok(get_range(agent, url, start, Some(f.offset + size - 1))?.into_reader())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sidx box; refs are (reference_type, size, duration).
    fn sidx(version: u8, ept: u64, first_offset: u64, refs: &[(u32, u32, u32)]) -> Vec<u8> {
        let mut b = vec![version, 0, 0, 0];
        b.extend(1u32.to_be_bytes()); // reference_ID
        b.extend(1000u32.to_be_bytes()); // timescale
        if version == 0 {
            b.extend((ept as u32).to_be_bytes());
            b.extend((first_offset as u32).to_be_bytes());
        } else {
            b.extend(ept.to_be_bytes());
            b.extend(first_offset.to_be_bytes());
        }
        b.extend(0u16.to_be_bytes());
        b.extend((refs.len() as u16).to_be_bytes());
        for &(ty, size, dur) in refs {
            b.extend((ty << 31 | size).to_be_bytes());
            b.extend(dur.to_be_bytes());
            b.extend(0x9000_0000u32.to_be_bytes());
        }
        let mut v = ((b.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend(b"sidx");
        v.extend(b);
        v
    }

    fn frag(start: i64, dur: i64, offset: u64, size: u32) -> Fragment {
        Fragment { start, dur, offset, size }
    }

    #[test]
    fn parse_sidx_v0() {
        let b = sidx(0, 0, 0, &[(0, 100, 2000), (0, 50, 2000), (0, 70, 1500)]);
        let idx = parse_sidx(&b, 800).unwrap();
        assert_eq!(idx.timescale, 1000);
        assert_eq!(idx.fragments, vec![frag(0, 2000, 800, 100), frag(2000, 2000, 900, 50), frag(4000, 1500, 950, 70)]);
        assert_eq!(idx.duration_secs(), 5.5);
    }

    #[test]
    fn parse_sidx_v1() {
        let ept = 5u64 << 32;
        let b = sidx(1, ept, 10, &[(0, 100, 3000), (0, 200, 3000)]);
        let idx = parse_sidx(&b, 1 << 33).unwrap();
        let o = (1u64 << 33) + 10;
        assert_eq!(idx.fragments, vec![frag(ept as i64, 3000, o, 100), frag(ept as i64 + 3000, 3000, o + 100, 200)]);
        // Trailing bytes after the box are ignored.
        let mut b2 = b.clone();
        b2.extend([0; 7]);
        assert_eq!(parse_sidx(&b2, 1 << 33).unwrap(), idx);
    }

    #[test]
    fn parse_sidx_errors() {
        // reference_type 1: points to another sidx.
        let b = sidx(0, 0, 0, &[(0, 100, 2000), (1, 50, 2000)]);
        assert!(format!("{:#}", parse_sidx(&b, 0).unwrap_err()).contains("reference_type 1"));
        // Truncated box: every cut is an error, never a panic.
        let b = sidx(1, 0, 0, &[(0, 100, 2000), (0, 50, 2000)]);
        for n in 0..b.len() {
            assert!(parse_sidx(&b[..n], 0).is_err(), "cut at {n}");
        }
        // Box size says more than the references hold.
        let mut short = sidx(0, 0, 0, &[(0, 100, 2000)]);
        short[30..32].copy_from_slice(&2u16.to_be_bytes()); // reference_count 2
        assert!(parse_sidx(&short, 0).is_err());
        // Not a sidx, bad version, no references, offset overflow.
        let mut b = sidx(0, 0, 0, &[(0, 100, 2000)]);
        b[4..8].copy_from_slice(b"free");
        assert!(parse_sidx(&b, 0).is_err());
        let mut b = sidx(0, 0, 0, &[(0, 100, 2000)]);
        b[8] = 2;
        assert!(parse_sidx(&b, 0).is_err());
        assert!(parse_sidx(&sidx(0, 0, 0, &[]), 0).is_err());
        assert!(parse_sidx(&sidx(1, 0, u64::MAX, &[(0, 100, 2000)]), 1).is_err());
    }

    #[test]
    fn locate_cases() {
        let idx = SegIndex { timescale: 1000, fragments: vec![frag(1000, 2000, 0, 1), frag(3000, 2000, 1, 1), frag(5000, 1000, 2, 1)] };
        // Before the first fragment.
        assert_eq!(idx.locate(0.0), 0);
        assert_eq!(idx.locate(-5.0), 0);
        // After the last fragment.
        assert_eq!(idx.locate(6.0), 2);
        assert_eq!(idx.locate(1e9), 2);
        // Boundaries: a fragment start belongs to that fragment.
        assert_eq!(idx.locate(1.0), 0);
        assert_eq!(idx.locate(2.999), 0);
        assert_eq!(idx.locate(3.0), 1);
        assert_eq!(idx.locate(5.0), 2);
        // Middle.
        assert_eq!(idx.locate(4.2), 1);
        assert_eq!(idx.locate(5.5), 2);
        // Empty index.
        assert_eq!(SegIndex { timescale: 1000, fragments: vec![] }.locate(3.0), 0);
    }

    #[test]
    fn bounds_us_cases() {
        let idx = SegIndex { timescale: 90000, fragments: vec![frag(0, 360000, 0, 1), frag(360000, 180000, 1, 1)] };
        assert_eq!(idx.bounds_us(0), Some((0, 4_000_000)));
        assert_eq!(idx.bounds_us(1), Some((4_000_000, 6_000_000)));
        assert_eq!(idx.bounds_us(2), None);
    }

    /// G6-INDEX review suggestion 6: a known sidx range is read only within the first 4 MiB.
    #[test]
    fn load_sidx_range_limit_4mib() {
        let agent = ureq::agent();
        // Port 9 on localhost: refused at once if a request is sent.
        let url = "http://127.0.0.1:9/never";
        for r in [(4 << 20, 1), ((4 << 20) - 10, 11), (u64::MAX, 8), (0, u32::MAX)] {
            let e = format!("{:#}", load(&agent, url, Some(r)).unwrap_err());
            assert!(e.contains("ends past 4194304 bytes"), "{r:?}: {e}");
        }
        // Ends exactly at 4 MiB: passes the limit and fails on the request instead.
        let e = format!("{:#}", load(&agent, url, Some(((4 << 20) - 10, 10))).unwrap_err());
        assert!(!e.contains("ends past"), "{e}");
    }

    /// G7-PLAY review F1: no URL query (token) in the errors.
    #[test]
    fn errors_hide_url_query() {
        let agent = ureq::agent();
        let url = "http://127.0.0.1:9/x?t=SECRET";
        for r in [None, Some((100, 50))] {
            let e = format!("{:#}", load(&agent, url, r).unwrap_err());
            assert!(!e.contains("SECRET") && !e.contains('?'), "{e}");
            assert!(e.contains("http://127.0.0.1:9/x"), "{e}");
        }
        let idx = SegIndex { timescale: 1000, fragments: vec![Fragment { start: 0, dur: 1000, offset: 0, size: 10 }] };
        let e = format!("{:#}", open_fragment(&agent, url, &idx, 0, 0).err().unwrap());
        assert!(!e.contains("SECRET"), "{e}");
        assert_eq!(url_for_log("https://h/p/f.mp4?o=1&t=x#y"), "https://h/p/f.mp4");
        assert_eq!(
            redact_queries("license request failed: https://h/x?reqName=a&t=SECRET: reset (final URL https://h/l?n=1)"),
            "license request failed: https://h/x?… reset (final URL https://h/l?…)"
        );
    }

    /// DEF-DSN-MULTIMAP (triage case 12): signature in the path.
    #[test]
    fn url_for_log_masks_path_signature() {
        assert_eq!(url_for_log("https://h/a=1~hmac=x/ps01/f.m3u8?x=1"), "https://h/…/ps01/f.m3u8");
        assert_eq!(url_for_log("https://h/a~b/c=d/f.mp4"), "https://h/…/…/f.mp4");
        assert!(matches!(url_for_log("https://h/p/f.mp4?t=1"), Cow::Borrowed("https://h/p/f.mp4")));
        assert!(url_for_log("https://h/a=1~hmac=x/f.m3u8").ends_with(".m3u8"));
    }

    /// PR #211 review 2: the path for decisions is not masked.
    #[test]
    fn url_path_keeps_the_path() {
        assert_eq!(url_path("https://h/a=1~b/video~main.m3u8?t=1#f"), "https://h/a=1~b/video~main.m3u8");
        assert_eq!(url_path("https://h/v.mp4#x?y"), "https://h/v.mp4");
        assert_eq!(url_path("https://h/v.mp4"), "https://h/v.mp4");
    }

    /// DEF-DSN-MULTIMAP (triage case 14).
    #[test]
    fn redact_queries_masks_path_signature() {
        let r = redact_queries("GET https://h/a=1~hmac=x/f.mp4?y=2 failed");
        assert!(!r.contains("hmac"), "{r}");
        assert_eq!(r, "GET https://h/…/f.mp4?… failed");
        assert_eq!(redact_queries("[video] path=cdm scheme=cenc"), "[video] path=cdm scheme=cenc");
        let r = redact_queries("media playlist https://h/x/aid=1~did=2~psid=3~hmac=4/v.m3u8: bad");
        assert!(!r.contains("hmac=") && !r.contains("psid=") && !r.contains("aid=") && !r.contains("did="), "{r}");
    }

    #[test]
    fn top_boxes_and_init() {
        let bx = |t: &[u8; 4], n: usize| {
            let mut v = ((n + 8) as u32).to_be_bytes().to_vec();
            v.extend(t);
            v.extend(vec![0xAB; n]);
            v
        };
        let mut f = bx(b"ftyp", 4);
        f.extend(bx(b"moov", 10));
        f.extend(bx(b"sidx", 20));
        let b = top_boxes(&f).unwrap();
        assert_eq!(b, vec![(*b"ftyp", 0, 12), (*b"moov", 12, 30), (*b"sidx", 30, 58)]);
        assert_eq!(init_segment(&f, &b[..2]).unwrap(), f[..30].to_vec());
        // Cut inside the sidx: the box is listed with its real end.
        assert_eq!(top_boxes(&f[..40]).unwrap()[2], (*b"sidx", 30, 58));
        // Cut inside moov: no init segment.
        assert!(init_segment(&f[..20], &top_boxes(&f[..20]).unwrap()).is_err());
        // Bad size is an error.
        let mut bad = bx(b"free", 0);
        bad[..4].copy_from_slice(&3u32.to_be_bytes());
        assert!(top_boxes(&bad).is_err());
    }
}
