//! Portable part of the path B probe (X1-windows-mfprobe, REQ-XPL-031, lead decision 148):
//! the public PlayReady test content, its DASH manifest and segment URLs, the PlayReady `pssh`
//! of an init segment, the test license server URL, the HTTP exchange and the log lines. No
//! COM here: it builds on every platform and its unit tests run on Linux. `mfplay` (Windows
//! only) plays with it.
//!
//! Hard limits (REQ-XPL-032): the challenge and the license are opaque bytes. This file only
//! takes the challenge out of the PlayReady key message envelope (UTF-16 XML that names the
//! HTTP headers) and sends it; the license answer goes back unchanged. Neither is written to a
//! file or printed: the log has their lengths only.

use anyhow::{anyhow, bail, Context, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use regex::Regex;
use std::io::Read;
use std::time::Duration;

/// Microsoft's public PlayReady test content (PlayReady 2.x test content page): Tears of Steel,
/// DASH (SegmentTemplate and SegmentTimeline), CENC `cenc` (AES-CTR), H.264 up to 4096x1828
/// and AAC 128 kbit/s, one key for both tracks.
pub const MPD_URL: &str = "https://test.playready.microsoft.com/media/profficialsite/tearsofsteel_4k.ism/manifest.mpd";

/// Unencrypted test content (TD-WIN-PLAY-VERIFY, lead decision 167): Tears of Steel of the
/// public Axinom DASH test vectors, no `ContentProtection`. `browse --fake` with
/// `NFVIEW_WIN_PLAY_CLEAR=1` only.
pub const CLEAR_MPD_URL: &str = "https://media.axprod.net/TestVectors/v7-Clear/Manifest_1080p.mpd";

/// The public PlayReady test license server. Its `cfg` query sets the license rights.
pub const LA_URL: &str = "https://test.playready.microsoft.com/service/rightsmanager.asmx";

/// PlayReady system id of a `pssh` box (9a04f079-9840-4286-ab92-e65be0885f95).
pub const PLAYREADY_SYSTEM_ID: [u8; 16] =
    [0x9a, 0x04, 0xf0, 0x79, 0x98, 0x40, 0x42, 0x86, 0xab, 0x92, 0xe6, 0x5b, 0xe0, 0x88, 0x5f, 0x95];

/// Highest video height the probe picks (the window is at most 1080p).
pub const MAX_HEIGHT: u32 = 1080;

/// PlayReady security level of the key system the probe got (lead decision 148: `.3000` with
/// `sl:3000` first, else the base key system with `sl:2000`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Sl2000,
    Sl3000,
}

impl Level {
    /// In the order the probe tries them.
    pub const TRY_ORDER: [Level; 2] = [Level::Sl3000, Level::Sl2000];

    pub fn key_system(self) -> &'static str {
        match self {
            Level::Sl2000 => "com.microsoft.playready.recommendation",
            Level::Sl3000 => "com.microsoft.playready.recommendation.3000",
        }
    }

    /// The EME robustness string of the capabilities.
    pub fn robustness(self) -> &'static str {
        match self {
            Level::Sl2000 => "2000",
            Level::Sl3000 => "3000",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Level::Sl2000 => "SL2000",
            Level::Sl3000 => "SL3000",
        }
    }

    /// `--sl 2000|3000`.
    pub fn parse(s: &str) -> Option<Level> {
        match s {
            "2000" => Some(Level::Sl2000),
            "3000" => Some(Level::Sl3000),
            _ => None,
        }
    }
}

/// The license server URL for `level`: a non-persistent license (`persist:false`, a temporary
/// session) with the minimum security level `sl`.
pub fn license_url(level: Level) -> String {
    format!("{LA_URL}?{}", license_cfg(level))
}

/// The `cfg` query alone, for the log (it holds no key and no token).
pub fn license_cfg(level: Level) -> String {
    format!("cfg=(persist:false,sl:{})", level.robustness())
}

// ---------------------------------------------------------------- log lines (REQ-XPL-031)

pub fn line_license_ok(level: Level) -> String {
    format!("[mfplay] license ok level={}", level.name())
}

pub fn line_license_error(code: &str) -> String {
    format!("[mfplay] license error code={code}")
}

pub fn line_size(w: u32, h: u32) -> String {
    format!("[mfplay] size={w}x{h}")
}

/// Length line of an opaque message (`challenge` or `license`): never its bytes.
pub fn line_len(what: &str, n: usize) -> String {
    format!("[mfplay] {what} len={n}")
}

/// An HRESULT as the error code of the log.
pub fn hresult_code(hr: i32) -> String {
    format!("0x{:08X}", hr as u32)
}

// ---------------------------------------------------------------- DASH manifest

/// One segment: absolute URL, start and duration in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub url: String,
    pub start: f64,
    pub duration: f64,
}

/// One track the probe plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// MSE type, for example `video/mp4; codecs="avc1.640028"`.
    pub mime: String,
    pub bandwidth: u64,
    pub width: u32,
    pub height: u32,
    pub init: String,
    pub segments: Vec<Segment>,
    /// The PlayReady Object of the AdaptationSet (`mspr:pro`), decoded; empty when none.
    pub pro: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    pub duration: f64,
    pub video: Track,
    pub audio: Option<Track>,
}

#[derive(Clone, Debug, Default)]
struct Template {
    timescale: u64,
    media: String,
    init: String,
    start_number: u64,
    /// SegmentTimeline: (t, d, r). Empty with `duration` set: fixed-length segments.
    timeline: Vec<(Option<u64>, u64, i64)>,
    duration: u64,
}

#[derive(Clone, Debug, Default)]
struct Rep {
    id: String,
    bandwidth: u64,
    width: u32,
    height: u32,
    codecs: String,
    mime: String,
    template: Option<Template>,
}

#[derive(Clone, Debug, Default)]
struct Set {
    kind: String,
    mime: String,
    codecs: String,
    template: Option<Template>,
    reps: Vec<Rep>,
    pro: String,
}

fn attrs(s: &str) -> Vec<(String, String)> {
    let re = Regex::new(r#"([\w:]+)\s*=\s*"([^"]*)""#).unwrap();
    re.captures_iter(s).map(|c| (c[1].to_string(), c[2].replace("&amp;", "&"))).collect()
}

fn attr<'a>(a: &'a [(String, String)], k: &str) -> Option<&'a str> {
    a.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
}

fn num<T: std::str::FromStr>(a: &[(String, String)], k: &str) -> Option<T> {
    attr(a, k).and_then(|v| v.parse().ok())
}

/// `PT12M14S`, `PT1H2M3.5S`: seconds.
pub fn iso_duration(s: &str) -> Option<f64> {
    let re = Regex::new(r"^PT(?:(\d+(?:\.\d+)?)H)?(?:(\d+(?:\.\d+)?)M)?(?:(\d+(?:\.\d+)?)S)?$").unwrap();
    let c = re.captures(s.trim())?;
    let f = |i: usize| c.get(i).map_or(Ok(0.0), |m| m.as_str().parse::<f64>()).ok();
    Some(f(1)? * 3600.0 + f(2)? * 60.0 + f(3)?)
}

/// Parse the MPD `xml` from `mpd_url`: one Period, SegmentTemplate (on the AdaptationSet or
/// the Representation) with a SegmentTimeline or a fixed `duration`. Video: the highest
/// bandwidth with a height up to `max_height`. Audio: the highest bandwidth.
pub fn parse_mpd(xml: &str, mpd_url: &str, max_height: u32) -> Result<Manifest> {
    let base = url::Url::parse(mpd_url).context("MPD URL")?;
    let tag = Regex::new(r#"<(/?)([A-Za-z][\w:.-]*)((?:[^>"]|"[^"]*")*?)(/?)>"#).unwrap();
    let mut duration = None;
    let mut sets: Vec<Set> = Vec::new();
    let mut cur: Option<Set> = None;
    // Where a SegmentTemplate and its timeline go: the set (false) or its last rep (true).
    let mut in_rep = false;
    let mut in_template = false;
    let mut pro_start: Option<usize> = None;
    for m in tag.captures_iter(xml) {
        let close = !m[1].is_empty();
        let name = &m[2];
        let empty = !m[4].is_empty();
        let a = attrs(&m[3]);
        let whole = m.get(0).unwrap();
        match (name, close) {
            ("MPD", false) => duration = attr(&a, "mediaPresentationDuration").and_then(iso_duration),
            ("BaseURL", false) => bail!("BaseURL is not supported"),
            ("AdaptationSet", false) => {
                let mime = attr(&a, "mimeType").unwrap_or("").to_string();
                let kind = attr(&a, "contentType").map(str::to_string).unwrap_or_else(|| mime.split('/').next().unwrap_or("").to_string());
                cur = Some(Set { kind, mime, codecs: attr(&a, "codecs").unwrap_or("").to_string(), ..Set::default() });
            }
            ("AdaptationSet", true) => sets.extend(cur.take().map(|mut s| {
                // Some manifests name the type on the representations only.
                if s.kind.is_empty() {
                    s.kind = s.reps.first().and_then(|r| r.mime.split('/').next()).unwrap_or("").to_string();
                }
                s
            })),
            ("Representation", false) => {
                if let Some(s) = cur.as_mut() {
                    s.reps.push(Rep {
                        id: attr(&a, "id").unwrap_or("").to_string(),
                        bandwidth: num(&a, "bandwidth").unwrap_or(0),
                        width: num(&a, "width").unwrap_or(0),
                        height: num(&a, "height").unwrap_or(0),
                        codecs: attr(&a, "codecs").unwrap_or("").to_string(),
                        mime: attr(&a, "mimeType").unwrap_or("").to_string(),
                        template: None,
                    });
                    in_rep = !empty;
                }
            }
            ("Representation", true) => in_rep = false,
            ("SegmentTemplate", false) => {
                let t = Template {
                    timescale: num(&a, "timescale").unwrap_or(1),
                    media: attr(&a, "media").unwrap_or("").to_string(),
                    init: attr(&a, "initialization").unwrap_or("").to_string(),
                    start_number: num(&a, "startNumber").unwrap_or(1),
                    timeline: Vec::new(),
                    duration: num(&a, "duration").unwrap_or(0),
                };
                if let Some(s) = cur.as_mut() {
                    match (in_rep, s.reps.last_mut()) {
                        (true, Some(r)) => r.template = Some(t),
                        _ => s.template = Some(t),
                    }
                }
                in_template = !empty;
            }
            ("SegmentTemplate", true) => in_template = false,
            ("S", false) if in_template => {
                let s = (num(&a, "t"), num(&a, "d").context("S without d")?, num(&a, "r").unwrap_or(0));
                if let Some(set) = cur.as_mut() {
                    let t = match (in_rep, set.reps.last_mut()) {
                        (true, Some(r)) => r.template.as_mut(),
                        _ => set.template.as_mut(),
                    };
                    t.context("S outside a SegmentTemplate")?.timeline.push(s);
                }
            }
            ("mspr:pro", false) => pro_start = Some(whole.end()),
            ("mspr:pro", true) => {
                if let (Some(st), Some(s)) = (pro_start.take(), cur.as_mut()) {
                    s.pro = xml[st..whole.start()].trim().to_string();
                }
            }
            _ => {}
        }
    }
    let duration = duration.context("MPD without mediaPresentationDuration")?;
    let pick = |kind: &str, max_h: u32| -> Result<Option<Track>> {
        let Some(set) = sets.iter().find(|s| s.kind == kind) else { return Ok(None) };
        let Some(rep) = set.reps.iter().filter(|r| kind != "video" || (r.height > 0 && r.height <= max_h)).max_by_key(|r| r.bandwidth) else {
            bail!("no {kind} representation");
        };
        let t = rep.template.as_ref().or(set.template.as_ref()).with_context(|| format!("{kind}: no SegmentTemplate"))?;
        let mime = if rep.mime.is_empty() { &set.mime } else { &rep.mime };
        let codecs = if rep.codecs.is_empty() { &set.codecs } else { &rep.codecs };
        let pro = if set.pro.is_empty() { Vec::new() } else { B64.decode(&set.pro).context("mspr:pro base64")? };
        Ok(Some(Track {
            mime: format!("{mime}; codecs=\"{codecs}\""),
            bandwidth: rep.bandwidth,
            width: rep.width,
            height: rep.height,
            init: base.join(&expand(&t.init, rep, None, None)?)?.to_string(),
            segments: segments(t, rep, duration, &base)?,
            pro,
        }))
    };
    let video = pick("video", max_height)?.context("MPD without video")?;
    let audio = pick("audio", u32::MAX)?;
    Ok(Manifest { duration, video, audio })
}

fn segments(t: &Template, rep: &Rep, duration: f64, base: &url::Url) -> Result<Vec<Segment>> {
    let ts = t.timescale.max(1) as f64;
    let mut out = Vec::new();
    let mut number = t.start_number;
    let mut push = |time: u64, d: u64, number: u64| -> Result<()> {
        let url = base.join(&expand(&t.media, rep, Some(time), Some(number))?)?.to_string();
        out.push(Segment { url, start: time as f64 / ts, duration: d as f64 / ts });
        Ok(())
    };
    if t.timeline.is_empty() {
        if t.duration == 0 {
            bail!("SegmentTemplate without SegmentTimeline or duration");
        }
        let n = (duration * ts / t.duration as f64).ceil() as u64;
        for i in 0..n {
            push(i * t.duration, t.duration, number)?;
            number += 1;
        }
        return Ok(out);
    }
    let mut time = 0u64;
    for &(st, d, r) in &t.timeline {
        if let Some(st) = st {
            time = st;
        }
        if r < 0 {
            bail!("SegmentTimeline r=-1 is not supported");
        }
        for _ in 0..=r {
            push(time, d, number)?;
            time += d;
            number += 1;
        }
    }
    Ok(out)
}

/// Fill a DASH URL template: `$RepresentationID$`, `$Bandwidth$`, `$Time$`, `$Number$` (with an
/// optional `%0Nd` width) and `$$`.
fn expand(tpl: &str, rep: &Rep, time: Option<u64>, number: Option<u64>) -> Result<String> {
    let re = Regex::new(r"\$(\w*)(?:%0(\d+)d)?\$").unwrap();
    let mut err = None;
    let s = re.replace_all(tpl, |c: &regex::Captures| {
        let width: usize = c.get(2).map_or(0, |w| w.as_str().parse().unwrap_or(0));
        let v = match &c[1] {
            "" => return "$".to_string(),
            "RepresentationID" => return rep.id.clone(),
            "Bandwidth" => Some(rep.bandwidth),
            "Time" => time,
            "Number" => number,
            other => {
                err = Some(anyhow!("template identifier ${other}$"));
                None
            }
        };
        match v {
            Some(v) => format!("{v:0width$}"),
            None => {
                err.get_or_insert_with(|| anyhow!("template {} without a value", &c[0]));
                String::new()
            }
        }
    });
    match err {
        Some(e) => Err(e),
        None => Ok(s.into_owned()),
    }
}

// ---------------------------------------------------------------- PlayReady init data

/// The first PlayReady `pssh` box of an init segment (top level or in `moov`), whole: the
/// `cenc` init data of `GenerateRequest`. Only box headers and the system id are read.
pub fn playready_pssh(init: &[u8]) -> Option<Vec<u8>> {
    fn find(b: &[u8]) -> Option<Vec<u8>> {
        let mut o = 0usize;
        while o + 8 <= b.len() {
            let mut size = u32::from_be_bytes(b[o..o + 4].try_into().ok()?) as usize;
            let kind = &b[o + 4..o + 8];
            let mut hdr = 8;
            if size == 1 {
                size = usize::try_from(u64::from_be_bytes(b.get(o + 8..o + 16)?.try_into().ok()?)).ok()?;
                hdr = 16;
            } else if size == 0 {
                size = b.len() - o;
            }
            if size < hdr || o + size > b.len() {
                return None;
            }
            match kind {
                b"pssh" if b.get(o + hdr + 4..o + hdr + 20) == Some(&PLAYREADY_SYSTEM_ID[..]) => return Some(b[o..o + size].to_vec()),
                b"moov" => {
                    if let Some(p) = find(&b[o + hdr..o + size]) {
                        return Some(p);
                    }
                }
                _ => {}
            }
            o += size;
        }
        None
    }
    find(init)
}

/// A version 0 PlayReady `pssh` box around a PlayReady Object (`mspr:pro` of the MPD): the init
/// data when the init segment has no `pssh`.
pub fn pssh_from_pro(pro: &[u8]) -> Vec<u8> {
    let size = 32 + pro.len();
    let mut b = Vec::with_capacity(size);
    b.extend((size as u32).to_be_bytes());
    b.extend(b"pssh");
    b.extend([0u8; 4]);
    b.extend(PLAYREADY_SYSTEM_ID);
    b.extend((pro.len() as u32).to_be_bytes());
    b.extend(pro);
    b
}

// ---------------------------------------------------------------- clear content and statistics

/// The manifest names a protection, or an init segment has an encrypted sample entry or a
/// `pssh`: not clear content.
pub fn encryption_signal(mpd: &str, inits: &[&[u8]]) -> bool {
    mpd.contains("ContentProtection") || inits.iter().any(|b| b.windows(4).any(|w| matches!(w, b"encv" | b"enca" | b"pssh")))
}

/// Samples in a media segment: the `sample_count` of each `moof`/`traf`/`trun`. Box headers
/// only, never the sample data; 0 for an init segment.
pub fn fragment_samples(b: &[u8]) -> u64 {
    let (mut o, mut n) = (0usize, 0u64);
    while let Some(head) = b.get(o..o + 8) {
        let size = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        // A 64-bit or open size is that of an `mdat`: no box of interest is that large.
        let Some(body) = (size >= 8).then(|| b.get(o + 8..o.saturating_add(size))).flatten() else { break };
        match &head[4..8] {
            b"moof" | b"traf" => n += fragment_samples(body),
            // Version and flags, then the count.
            b"trun" => n += body.get(4..8).map_or(0, |c| u64::from(u32::from_be_bytes([c[0], c[1], c[2], c[3]]))),
            _ => {}
        }
        o += size;
    }
    n
}

/// What the player knows of the audio it gave the engine. It does not show that sound is heard.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AudioStats {
    /// Media segments appended to the audio source buffer, and their samples.
    pub segments: u64,
    pub samples: u64,
    /// The audio buffered range that holds the play position.
    pub buffered: Option<(f64, f64)>,
    pub has_audio: bool,
    pub muted: bool,
    pub volume: f64,
}

impl AudioStats {
    /// Count 1 appended segment (an init segment has no samples and is not counted).
    pub fn appended(&mut self, segment: &[u8]) {
        let n = fragment_samples(segment);
        if n > 0 {
            self.segments += 1;
            self.samples += n;
        }
    }

    pub fn line(&self, t: f64) -> String {
        let buffered = self.buffered.map_or_else(|| "none".to_string(), |(a, b)| format!("{a:.1}-{b:.1}"));
        format!(
            "[mfplay] audio segments={} samples={} buffered={buffered} t={t:.1} has_audio={} muted={} volume={:.2}",
            self.segments, self.samples, self.has_audio, self.muted, self.volume
        )
    }
}

// ---------------------------------------------------------------- license exchange

/// HTTP request headers (name, value).
pub type Headers = Vec<(String, String)>;

/// The HTTP request of a PlayReady key message: the body to POST and its headers. The system's
/// PlayReady wraps the challenge in a `PlayReadyKeyMessage` (UTF-16LE XML) with the HTTP
/// headers; only that envelope is read, the challenge inside goes on unchanged. A message
/// without the envelope is sent whole, with the SOAP headers of the test server.
pub fn license_request(message: &[u8]) -> Result<(Vec<u8>, Headers)> {
    let soap = || {
        vec![
            ("Content-Type".to_string(), "text/xml; charset=utf-8".to_string()),
            ("SOAPAction".to_string(), "\"http://schemas.microsoft.com/DRM/2007/03/protocols/AcquireLicense\"".to_string()),
        ]
    };
    let Some(text) = utf16le(message).filter(|t| t.contains("<PlayReadyKeyMessage")) else {
        return Ok((message.to_vec(), soap()));
    };
    let ch = Regex::new(r"(?s)<Challenge[^>]*>(.*?)</Challenge>").unwrap();
    let b64: String = ch.captures(&text).context("key message: no request element")?[1].chars().filter(|c| !c.is_whitespace()).collect();
    let body = B64.decode(b64).context("key message: bad base64")?;
    let hh = Regex::new(r"(?s)<HttpHeader>\s*<name>(.*?)</name>\s*<value>(.*?)</value>\s*</HttpHeader>").unwrap();
    let mut headers: Vec<(String, String)> = hh.captures_iter(&text).map(|c| (c[1].trim().to_string(), c[2].trim().to_string())).collect();
    if headers.is_empty() {
        headers = soap();
    }
    Ok((body, headers))
}

fn utf16le(b: &[u8]) -> Option<String> {
    let b = b.strip_prefix(&[0xFF, 0xFE]).unwrap_or(b);
    if !b.len().is_multiple_of(2) || b.len() < 2 || b[1] != 0 {
        return None;
    }
    let u: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    String::from_utf16(&u).ok()
}

/// The error code of a failed license request: the PlayReady `StatusCode` of a SOAP fault
/// (`0x8004C600`), else `http<status>`, else the transport error kind.
pub fn license_error_code(status: Option<u16>, body: &[u8]) -> String {
    let text = String::from_utf8_lossy(body);
    let re = Regex::new(r"<StatusCode>\s*(0x[0-9A-Fa-f]{8})\s*</StatusCode>").unwrap();
    if let Some(c) = re.captures(&text) {
        return c[1].to_uppercase().replacen("0X", "0x", 1);
    }
    match status {
        Some(s) => format!("http{s}"),
        None => "transport".to_string(),
    }
}

/// HTTP agent: 10 s connect, 30 s read. Only the Microsoft test server is contacted.
pub fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .user_agent(concat!("omniplay/", env!("CARGO_PKG_VERSION")))
        .build()
}

/// POST the challenge; the license on success, the error code ([`license_error_code`]) on
/// failure. Nothing of either body is logged here.
pub fn post_license(agent: &ureq::Agent, url: &str, body: &[u8], headers: &[(String, String)]) -> std::result::Result<Vec<u8>, String> {
    let mut req = agent.post(url);
    for (k, v) in headers {
        req = req.set(k, v);
    }
    match req.send_bytes(body) {
        Ok(r) => {
            let mut out = Vec::new();
            r.into_reader().read_to_end(&mut out).map_err(|_| "read".to_string())?;
            Ok(out)
        }
        Err(ureq::Error::Status(s, r)) => {
            let mut out = Vec::new();
            let _ = r.into_reader().take(64 << 10).read_to_end(&mut out);
            Err(license_error_code(Some(s), &out))
        }
        Err(ureq::Error::Transport(_)) => Err(license_error_code(None, &[])),
    }
}

/// GET one segment (or the MPD) from the test content server.
pub fn fetch(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>> {
    let r = agent.get(url).call().map_err(crate::seek_index::http_error)?;
    let mut out = Vec::new();
    r.into_reader().read_to_end(&mut out).map_err(|e| anyhow!("{}", crate::seek_index::read_error(&e)))?;
    Ok(out)
}

/// The segments of `t` that start before `secs` (plus 1 segment), so the probe does not
/// download the whole film.
pub fn segments_for(t: &Track, secs: f64) -> &[Segment] {
    let n = t.segments.iter().take_while(|s| s.start < secs).count();
    &t.segments[..(n + 1).min(t.segments.len())]
}

/// The segment of `t` that holds `secs` (the first one before the start).
pub fn segment_at(t: &Track, secs: f64) -> usize {
    t.segments.iter().take_while(|s| s.start <= secs).count().saturating_sub(1)
}

/// The end of the buffered range (`(start, end)` in seconds) that holds `now`, when one does.
/// A range that starts after `now` does not: what is before it is still to be fetched.
pub fn held_end(ranges: impl IntoIterator<Item = (f64, f64)>, now: f64) -> Option<f64> {
    ranges.into_iter().find(|&(a, b)| a <= now && now < b).map(|(_, b)| b)
}

/// The segment to fetch: `next`, or the one that holds the end of what is buffered from the
/// play position on (`held`) when that is further. After a seek into buffered media the
/// segments up to there are not appended again: an append over the play position makes the
/// video stall (DEF-WIN-SEEK-STALL).
pub fn next_segment(next: usize, held: Option<f64>, at: impl Fn(f64) -> usize) -> usize {
    held.map_or(next, |end| next.max(at(end)))
}

/// Gaps of up to this many seconds between buffered ranges do not split them ([`stale_spans`]).
const MERGE_GAP: f64 = 1.0;

/// What to remove from a source buffer (`(start, end)` in seconds): keep the contiguous range
/// that holds `t`, from `back` s before `t` to its end, and remove all other media. The span
/// before and the span after, each only when a buffered range reaches into it. The engine caps
/// the media a source buffer holds; ranges left by earlier seeks that are never played over
/// count against it (DEF-WIN-APPEND-QUOTA, 0x80700016). No range holds `t`: everything goes
/// when `clear_if_none` (a seek into media that is not buffered), else nothing (a stall: what
/// is buffered ahead is still wanted).
pub fn stale_spans(ranges: impl IntoIterator<Item = (f64, f64)>, t: f64, back: f64, duration: f64, clear_if_none: bool) -> Vec<(f64, f64)> {
    if !(duration.is_finite() && duration > 0.0) {
        return Vec::new();
    }
    // Ranges with a gap of up to MERGE_GAP s are 1 (timestamps off by a few ms, audio priming).
    let mut sorted: Vec<(f64, f64)> = ranges.into_iter().collect();
    sorted.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut ranges: Vec<(f64, f64)> = Vec::new();
    for (a, b) in sorted {
        match ranges.last_mut() {
            Some(last) if a - last.1 <= MERGE_GAP => last.1 = last.1.max(b),
            _ => ranges.push((a, b)),
        }
    }
    let Some(&(ha, hb)) = ranges.iter().find(|&&(a, b)| a <= t + 0.5 && t < b) else {
        let any = ranges.iter().any(|&(a, b)| b > a);
        return if clear_if_none && any { vec![(0.0, duration)] } else { Vec::new() };
    };
    let lo = ha.max(t - back);
    let mut out = Vec::new();
    if ranges.iter().any(|&(a, _)| a < lo) {
        out.push((0.0, lo));
    }
    if ranges.iter().any(|&(_, b)| b > hb) {
        out.push((hb, duration));
    }
    out
}

/// The position of a seek by `delta` s from `now`: in the film, not in its last second.
pub fn seek_target(now: f64, delta: f64, duration: f64) -> f64 {
    (now + delta).clamp(0.0, (duration - 1.0).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_spans_keep_the_range_that_holds_the_position() {
        // 1 range: nothing to remove.
        assert!(stale_spans([(80.0, 140.0)], 100.0, 30.0, 600.0, false).is_empty());
        assert!(stale_spans([(80.0, 140.0)], 100.0, 30.0, 600.0, true).is_empty());
        // A separate range after the position (left by an earlier seek) goes.
        assert_eq!(stale_spans([(80.0, 140.0), (400.0, 420.0)], 100.0, 30.0, 600.0, false), vec![(140.0, 600.0)]);
        // More than 30 s before the position goes; ranges before the held one go too.
        assert_eq!(stale_spans([(10.0, 30.0), (20.0, 140.0)], 100.0, 30.0, 600.0, false), vec![(0.0, 70.0)]);
        assert_eq!(stale_spans([(10.0, 30.0), (90.0, 140.0)], 100.0, 30.0, 600.0, false), vec![(0.0, 90.0)]);
        // A seek target inside buffered media keeps that range, with all of its media ahead.
        assert_eq!(stale_spans([(10.0, 30.0), (200.0, 300.0), (500.0, 520.0)], 250.0, 30.0, 600.0, true), vec![(0.0, 220.0), (300.0, 600.0)]);
        // No range holds the position: all goes on a seek, nothing on a stall.
        assert_eq!(stale_spans([(10.0, 30.0), (400.0, 420.0)], 100.0, 30.0, 600.0, true), vec![(0.0, 600.0)]);
        assert!(stale_spans([(10.0, 30.0), (400.0, 420.0)], 100.0, 30.0, 600.0, false).is_empty());
        assert!(stale_spans([], 100.0, 30.0, 600.0, true).is_empty());
        // A gap of 0.02 s is no gap: the media after it stays (also the other way round).
        assert!(stale_spans([(80.0, 120.0), (120.02, 140.0)], 100.0, 30.0, 600.0, false).is_empty());
        assert!(stale_spans([(120.02, 140.0), (80.0, 120.0)], 100.0, 30.0, 600.0, true).is_empty());
        // No usable duration: nothing is removed.
        assert!(stale_spans([(80.0, 140.0), (400.0, 420.0)], 100.0, 30.0, 0.0, true).is_empty());
        assert!(stale_spans([(80.0, 140.0), (400.0, 420.0)], 100.0, 30.0, f64::NAN, true).is_empty());
        // A gap of 2 s is one.
        assert_eq!(stale_spans([(80.0, 120.0), (122.0, 140.0)], 100.0, 30.0, 600.0, false), vec![(120.0, 600.0)]);
    }

    #[test]
    fn seek_segment_and_target() {
        let v = parse_mpd(MPD, MPD_URL, MAX_HEIGHT).unwrap().video;
        assert_eq!(segment_at(&v, -1.0), 0);
        assert_eq!(segment_at(&v, 3.9), 1);
        assert_eq!(segment_at(&v, 4.0), 2);
        assert_eq!(segment_at(&v, 1e9), v.segments.len() - 1);
        assert_eq!(seek_target(5.0, -10.0, 734.0), 0.0);
        assert_eq!(seek_target(100.0, 10.0, 734.0), 110.0);
        assert_eq!(seek_target(730.0, 10.0, 734.0), 733.0);
    }

    #[test]
    fn buffered_range_that_holds_the_position() {
        let ranges = [(0.0, 8.0), (20.0, 40.0)];
        assert_eq!(held_end(ranges, 0.0), Some(8.0));
        assert_eq!(held_end(ranges, 25.0), Some(40.0));
        // In a gap, at the end of a range and before a range: nothing is held.
        assert_eq!(held_end(ranges, 8.0), None);
        assert_eq!(held_end(ranges, 19.9), None);
        assert_eq!(held_end([], 1.0), None);
    }

    #[test]
    fn no_fetch_of_buffered_segments_after_a_seek() {
        let v = parse_mpd(MPD, MPD_URL, MAX_HEIGHT).unwrap().video;
        let at = |t| segment_at(&v, t);
        // A seek to 104 s with 84..130 s buffered: go on at 130 s, not at 104 s.
        assert_eq!(next_segment(at(104.0), held_end([(84.0, 130.0)], 104.0), at), at(130.0));
        // A seek out of the buffer: from the target.
        assert_eq!(next_segment(at(104.0), held_end([(364.0, 390.0)], 104.0), at), at(104.0));
        // Never back: the segments after the buffered end are queued already.
        assert_eq!(next_segment(70, Some(130.0), at), 70);
        // An end a little past a segment boundary (composition offset): the next segment.
        assert_eq!(next_segment(0, Some(130.083), at), at(130.0));
    }

    /// The shape of the Tears of Steel MPD (shortened: 3 video, 1 audio representation).
    const MPD: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" profiles="urn:mpeg:dash:profile:isoff-live:2011" type="static" xmlns:cenc="urn:mpeg:cenc:2013" xmlns:mspr="urn:microsoft:playready" mediaPresentationDuration="PT12M14S" minBufferTime="PT3S"><Period><AdaptationSet id="1" group="1" contentType="video" mimeType="video/mp4" codecs="avc1.640033" maxWidth="4096" maxHeight="1828" startWithSAP="1"><ContentProtection schemeIdUri="urn:mpeg:dash:mp4protection:2011" value="cenc" cenc:default_KID="6F651AE1-DBE4-4434-BCB4-690D1564C41C"/><ContentProtection schemeIdUri="urn:uuid:9A04F079-9840-4286-AB92-E65BE0885F95" value="2.0"><mspr:pro>AQIDBA==</mspr:pro></ContentProtection><SegmentTemplate timescale="10000000" media="QualityLevels($Bandwidth$)/Fragments(video=$Time$,format=mpd-time-csf)" initialization="QualityLevels($Bandwidth$)/Fragments(video=i,format=mpd-time-csf)"><SegmentTimeline><S d="20000000" r="366"/></SegmentTimeline></SegmentTemplate><Representation id="1_V_video_1" bandwidth="19538914" width="4096" height="1828"/><Representation id="1_V_video_8" bandwidth="5820064" codecs="avc1.640028" width="1920" height="860"/><Representation id="1_V_video_9" bandwidth="4535153" codecs="avc1.640028" width="1920" height="860"/></AdaptationSet><AdaptationSet id="2" group="5" contentType="audio" mimeType="audio/mp4" codecs="mp4a.40.2"><Label>aac_UND_2_128</Label><SegmentTemplate timescale="10000000" media="QualityLevels($Bandwidth$)/Fragments(aac_UND_2_128=$Time$,format=mpd-time-csf)" initialization="QualityLevels($Bandwidth$)/Fragments(aac_UND_2_128=i,format=mpd-time-csf)"><SegmentTimeline><S d="20053333" r="1"/><S d="20053334"/></SegmentTimeline></SegmentTemplate><Representation id="5_A_aac_UND_2_128_1" bandwidth="128003" audioSamplingRate="48000"/></AdaptationSet></Period></MPD>"#;

    const BASE: &str = "https://test.playready.microsoft.com/media/profficialsite/tearsofsteel_4k.ism/";

    #[test]
    fn mpd_tears_of_steel() {
        let m = parse_mpd(MPD, MPD_URL, MAX_HEIGHT).unwrap();
        assert_eq!(m.duration, 734.0);
        let v = &m.video;
        // The highest bandwidth up to 1080 lines, with the codecs of its representation.
        assert_eq!((v.width, v.height, v.bandwidth), (1920, 860, 5820064));
        assert_eq!(v.mime, r#"video/mp4; codecs="avc1.640028""#);
        assert_eq!(v.init, format!("{BASE}QualityLevels(5820064)/Fragments(video=i,format=mpd-time-csf)"));
        assert_eq!(v.segments.len(), 367);
        assert_eq!(v.segments[0].url, format!("{BASE}QualityLevels(5820064)/Fragments(video=0,format=mpd-time-csf)"));
        assert_eq!(v.segments[1].url, format!("{BASE}QualityLevels(5820064)/Fragments(video=20000000,format=mpd-time-csf)"));
        assert_eq!((v.segments[2].start, v.segments[2].duration), (4.0, 2.0));
        assert_eq!(v.pro, vec![1, 2, 3, 4]);
        let a = m.audio.unwrap();
        // The codecs of the AdaptationSet.
        assert_eq!(a.mime, r#"audio/mp4; codecs="mp4a.40.2""#);
        assert_eq!(a.init, format!("{BASE}QualityLevels(128003)/Fragments(aac_UND_2_128=i,format=mpd-time-csf)"));
        let t: Vec<&str> = a.segments.iter().map(|s| s.url.rsplit('=').nth(1).unwrap()).collect();
        assert_eq!(t, ["0,format", "20053333,format", "40106666,format"]);
        assert!(a.pro.is_empty());
    }

    #[test]
    fn mpd_max_height_and_errors() {
        let m = parse_mpd(MPD, MPD_URL, 4096).unwrap();
        assert_eq!(m.video.height, 1828);
        assert!(parse_mpd(MPD, MPD_URL, 480).is_err());
        assert!(parse_mpd(&MPD.replace("<Period>", "<Period><BaseURL>x/</BaseURL>"), MPD_URL, MAX_HEIGHT).is_err());
        assert!(parse_mpd(&MPD.replace(r#" mediaPresentationDuration="PT12M14S""#, ""), MPD_URL, MAX_HEIGHT).is_err());
    }

    #[test]
    fn mpd_number_template_and_fixed_duration() {
        let x = r#"<MPD mediaPresentationDuration="PT5S"><Period><AdaptationSet contentType="video" mimeType="video/mp4"><Representation id="v1" bandwidth="100" width="640" height="360" codecs="avc1.4d401e"><SegmentTemplate timescale="1000" duration="2000" startNumber="1" media="$RepresentationID$/seg-$Number%05d$.m4s" initialization="$RepresentationID$/init.mp4"/></Representation></AdaptationSet></Period></MPD>"#;
        let m = parse_mpd(x, "https://h.example/a/b.mpd", MAX_HEIGHT).unwrap();
        let u: Vec<&str> = m.video.segments.iter().map(|s| s.url.as_str()).collect();
        assert_eq!(u, ["https://h.example/a/v1/seg-00001.m4s", "https://h.example/a/v1/seg-00002.m4s", "https://h.example/a/v1/seg-00003.m4s"]);
        assert_eq!(m.video.init, "https://h.example/a/v1/init.mp4");
        assert!(m.audio.is_none());
    }

    /// The shape of the Axinom clear manifest: the type is on the representations only.
    #[test]
    fn mpd_type_on_the_representation() {
        let set = |mime: &str, id: &str| format!(r#"<AdaptationSet><SegmentTemplate timescale="24" duration="96" media="$RepresentationID$/$Number%04d$.m4s" initialization="$RepresentationID$/init.mp4"/><Representation id="{id}" mimeType="{mime}" codecs="c" height="288" bandwidth="1"></Representation></AdaptationSet>"#);
        let x = format!(r#"<MPD mediaPresentationDuration="PT0H0M8.000S"><Period>{}{}{}</Period></MPD>"#, set("video/mp4", "1"), set("audio/mp4", "15"), set("application/mp4", "18"));
        let m = parse_mpd(&x, CLEAR_MPD_URL, MAX_HEIGHT).unwrap();
        assert_eq!(m.video.mime, r#"video/mp4; codecs="c""#);
        assert_eq!(m.audio.unwrap().segments[1].url, "https://media.axprod.net/TestVectors/v7-Clear/15/0002.m4s");
    }

    #[test]
    fn encryption_signals() {
        assert!(!encryption_signal("<MPD/>", &[b"....avc1....", b"....mp4a...."]));
        assert!(encryption_signal(MPD, &[]));
        for x in [b"..encv..", b"..enca..", b"..pssh.."] {
            assert!(encryption_signal("<MPD/>", &[b"clear", x]));
        }
    }

    #[test]
    fn audio_samples_and_line() {
        let trun = |n: u32| boxed(b"trun", &[[0u8; 4], n.to_be_bytes()].concat());
        let traf = boxed(b"traf", &[boxed(b"tfhd", &[0; 8]), trun(93)].concat());
        let moof = boxed(b"moof", &[traf, boxed(b"traf", &trun(2))].concat());
        let segment = [boxed(b"styp", b"msdh"), moof, boxed(b"mdat", &trun(1000))].concat();
        // The bytes of `mdat` are not read as boxes.
        assert_eq!(fragment_samples(&segment), 95);
        assert_eq!(fragment_samples(&boxed(b"moov", &[0; 16])), 0);
        // Cut off or broken sizes: no panic.
        for n in 0..segment.len() {
            fragment_samples(&segment[..n]);
        }
        assert_eq!(fragment_samples(&[0, 0, 0, 1, b'm', b'o', b'o', b'f']), 0);

        let mut s = AudioStats { has_audio: true, volume: 1.0, ..AudioStats::default() };
        s.appended(&boxed(b"moov", &[]));
        s.appended(&segment);
        assert_eq!((s.segments, s.samples), (1, 95));
        assert_eq!(s.line(4.25), "[mfplay] audio segments=1 samples=95 buffered=none t=4.2 has_audio=true muted=false volume=1.00");
        s.buffered = Some((0.0, 24.0));
        assert!(s.line(4.0).contains(" buffered=0.0-24.0 "));
    }

    #[test]
    fn iso_durations() {
        assert_eq!(iso_duration("PT12M14S"), Some(734.0));
        assert_eq!(iso_duration("PT1H0M2.5S"), Some(3602.5));
        assert_eq!(iso_duration("PT60S"), Some(60.0));
        assert_eq!(iso_duration("P1D"), None);
    }

    #[test]
    fn segments_for_secs() {
        let m = parse_mpd(MPD, MPD_URL, MAX_HEIGHT).unwrap();
        // 60 s: 0..58 s start before 60 (30 segments) and 1 more.
        assert_eq!(segments_for(&m.video, 60.0).len(), 31);
        assert_eq!(segments_for(&m.audio.unwrap(), 1000.0).len(), 3);
    }

    fn boxed(kind: &[u8], body: &[u8]) -> Vec<u8> {
        let mut b = ((8 + body.len()) as u32).to_be_bytes().to_vec();
        b.extend(kind);
        b.extend(body);
        b
    }

    #[test]
    fn pssh_in_moov() {
        let pr = pssh_from_pro(b"PRO");
        // A pssh of another system before it.
        let wv = boxed(b"pssh", &[&[0u8; 4][..], &[0xed; 16], &0u32.to_be_bytes()].concat());
        let moov = boxed(b"moov", &[boxed(b"mvhd", &[0; 100]), wv, pr.clone()].concat());
        let init = [boxed(b"ftyp", b"isom"), moov].concat();
        assert_eq!(playready_pssh(&init), Some(pr.clone()));
        // Top level too.
        assert_eq!(playready_pssh(&[boxed(b"ftyp", b"isom"), pr.clone()].concat()), Some(pr));
        assert_eq!(playready_pssh(&boxed(b"ftyp", b"isom")), None);
        // A box larger than the data: no panic.
        assert_eq!(playready_pssh(&[0, 0, 1, 0, b'm', b'o', b'o', b'v']), None);
    }

    #[test]
    fn pssh_from_pro_layout() {
        let p = pssh_from_pro(&[9, 9]);
        assert_eq!(p.len(), 34);
        assert_eq!(&p[..8], &[0, 0, 0, 34, b'p', b's', b's', b'h']);
        assert_eq!(&p[12..28], &PLAYREADY_SYSTEM_ID);
        assert_eq!(&p[28..], &[0, 0, 0, 2, 9, 9]);
    }

    fn utf16(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect()
    }

    #[test]
    fn license_request_envelope() {
        let challenge = b"<soap:Envelope>opaque</soap:Envelope>";
        let xml = format!(
            "<PlayReadyKeyMessage type=\"LicenseAcquisition\"><LicenseAcquisition Version=\"1\"><Challenge encoding=\"base64encoded\">{}</Challenge><HttpHeaders><HttpHeader><name>Content-Type</name><value>text/xml; charset=utf-8</value></HttpHeader><HttpHeader><name>SOAPAction</name><value>\"http://schemas.microsoft.com/DRM/2007/03/protocols/AcquireLicense\"</value></HttpHeader></HttpHeaders></LicenseAcquisition></PlayReadyKeyMessage>",
            B64.encode(challenge)
        );
        for msg in [utf16(&xml), [vec![0xFF, 0xFE], utf16(&xml)].concat()] {
            let (body, headers) = license_request(&msg).unwrap();
            assert_eq!(body, challenge);
            assert_eq!(headers[0], ("Content-Type".to_string(), "text/xml; charset=utf-8".to_string()));
            assert_eq!(headers[1].0, "SOAPAction");
        }
        // Not wrapped: the whole message, with the SOAP headers.
        let (body, headers) = license_request(b"<soap:Envelope/>").unwrap();
        assert_eq!(body, b"<soap:Envelope/>");
        assert_eq!(headers.len(), 2);
        // Wrapped without a challenge: an error, not an empty request.
        assert!(license_request(&utf16("<PlayReadyKeyMessage></PlayReadyKeyMessage>")).is_err());
    }

    #[test]
    fn license_urls() {
        assert_eq!(license_url(Level::Sl3000), "https://test.playready.microsoft.com/service/rightsmanager.asmx?cfg=(persist:false,sl:3000)");
        assert_eq!(license_url(Level::Sl2000), "https://test.playready.microsoft.com/service/rightsmanager.asmx?cfg=(persist:false,sl:2000)");
        assert_eq!(Level::TRY_ORDER, [Level::Sl3000, Level::Sl2000]);
        assert_eq!(Level::Sl3000.key_system(), "com.microsoft.playready.recommendation.3000");
        assert_eq!(Level::Sl2000.key_system(), "com.microsoft.playready.recommendation");
        assert_eq!(Level::parse("3000"), Some(Level::Sl3000));
        assert_eq!(Level::parse("150"), None);
    }

    #[test]
    fn log_lines() {
        assert_eq!(line_license_ok(Level::Sl3000), "[mfplay] license ok level=SL3000");
        assert_eq!(line_license_ok(Level::Sl2000), "[mfplay] license ok level=SL2000");
        assert_eq!(line_license_error("0x8004C600"), "[mfplay] license error code=0x8004C600");
        assert_eq!(line_size(1920, 860), "[mfplay] size=1920x860");
        assert_eq!(line_len("challenge", 4210), "[mfplay] challenge len=4210");
        assert_eq!(hresult_code(0x8004_C600_u32 as i32), "0x8004C600");
        // REQ-XPL-031 (3): every line with "challenge" or "license" is one of these shapes.
        let re = Regex::new(r"^\[mfplay\] (license ok level=SL(2000|3000)|license error code=\S+|(challenge|license) len=\d+)$").unwrap();
        for l in [line_license_ok(Level::Sl3000), line_license_error("http500"), line_len("license", 1), line_len("challenge", 2)] {
            assert!(re.is_match(&l), "{l}");
        }
        assert!(!license_cfg(Level::Sl3000).to_lowercase().contains("license"));
    }

    #[test]
    fn license_error_codes() {
        let fault = b"<soap:Fault><detail><Exception><StatusCode>0x8004c600</StatusCode></Exception></detail></soap:Fault>";
        assert_eq!(license_error_code(Some(500), fault), "0x8004C600");
        assert_eq!(license_error_code(Some(404), b"not found"), "http404");
        assert_eq!(license_error_code(None, b""), "transport");
    }
}
