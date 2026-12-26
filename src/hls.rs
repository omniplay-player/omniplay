//! HLS playlists: master and media playlist parsing, encryption detection (D1-HLS, REQ-DSN-020..025).
//!
//! - Master playlist: `EXT-X-STREAM-INF`, `EXT-X-MEDIA`, `EXT-X-SESSION-KEY` (`parse_master`).
//! - Media playlist: `EXT-X-MAP`, `EXTINF`, `EXT-X-KEY`, `EXT-X-BYTERANGE`,
//!   `EXT-X-DISCONTINUITY` (`parse_media`). Segment start times are the sum of the `EXTINF`
//!   durations before them, also across a discontinuity: the time line never goes back.
//! - Track choice (`select`, REQ-DSN-021): `avc1` video and AAC audio only. Audio by language
//!   and format only; of 2 tracks with the same language and format the encrypted one
//!   (`select_with`, REQ-DSN-017, lead decision 59 addition 4).
//! - Encryption (`key_set_protection`, `combine`, REQ-DSN-022, lead decisions 54, 62):
//!   `SAMPLE-AES-CTR` with the Widevine `KEYFORMAT` is `cenc`, `SAMPLE-AES` with it is `cbcs`;
//!   both go through the CDM. `AES-128`, ClearKey and `SAMPLE-AES` without a Widevine
//!   `KEYFORMAT` (FairPlay only, no DRM) are not supported: the player would need the key
//!   itself. One encrypted track makes the whole title encrypted.
//!
//! Only playlist text is read here. Key URIs are never fetched: the only one used is the
//! Widevine PSSH in a `data:` URI, which goes to the CDM.

use crate::seek_index;
use anyhow::{anyhow, bail, Context, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// `KEYFORMAT` of Widevine (compared without case).
pub const WIDEVINE_KEYFORMAT: &str = "urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed";
/// `KEYFORMAT` of FairPlay.
const FAIRPLAY_KEYFORMAT: &str = "com.apple.streamingkeydelivery";
/// ClearKey `KEYFORMAT` values: the W3C ClearKey system id and name. A missing `KEYFORMAT`
/// is `identity` (the key itself at the URI), also a key the player would hold.
const CLEARKEY_KEYFORMATS: [&str; 3] = ["identity", "org.w3.clearkey", "urn:uuid:e2719d58-a985-b3c9-781a-b030af78d30e"];
/// Largest playlist or subtitle segment read (bytes).
const TEXT_MAX: u64 = 10 << 20;

/// Attributes of a tag (`KEY=VALUE,KEY="quoted, value"`), in order, quotes removed.
fn attrs(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = s.trim();
    while !rest.is_empty() {
        let Some(eq) = rest.find('=') else { break };
        let key = rest[..eq].trim().to_string();
        rest = &rest[eq + 1..];
        let value = if let Some(q) = rest.strip_prefix('"') {
            let end = q.find('"').unwrap_or(q.len());
            let v = q[..end].to_string();
            rest = q.get(end + 1..).unwrap_or("");
            v
        } else {
            let end = rest.find(',').unwrap_or(rest.len());
            let v = rest[..end].trim().to_string();
            rest = &rest[end..];
            v
        };
        out.push((key, value));
        rest = rest.trim_start().strip_prefix(',').unwrap_or(rest).trim_start();
    }
    out
}

fn attr<'a>(a: &'a [(String, String)], k: &str) -> Option<&'a str> {
    a.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
}

/// `rel` resolved against the playlist URL `base` (absolute URLs and `data:` URIs as they are).
pub fn resolve(base: &str, rel: &str) -> String {
    if rel.contains("://") || rel.starts_with("data:") {
        return rel.to_string();
    }
    let base = base.split(['?', '#']).next().unwrap_or(base);
    if let Some(path) = rel.strip_prefix('/') {
        let host_end = base.find("://").map(|i| i + 3).and_then(|i| base[i..].find('/').map(|j| i + j)).unwrap_or(base.len());
        return format!("{}/{path}", &base[..host_end]);
    }
    match base.rfind('/') {
        Some(i) => format!("{}{rel}", &base[..=i]),
        None => rel.to_string(),
    }
}

/// Playlist lines without the BOM, blank lines and comments (`#` not followed by `EXT`).
/// The first line must be `#EXTM3U`.
fn lines(text: &str) -> Result<Vec<&str>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let v: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && (!l.starts_with('#') || l.starts_with("#EXT"))).collect();
    if v.first() != Some(&"#EXTM3U") {
        bail!("not an HLS playlist: no #EXTM3U");
    }
    Ok(v)
}

/// One `EXT-X-KEY` or `EXT-X-SESSION-KEY`.
#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    pub method: String,
    pub uri: Option<String>,
    /// None: `identity` (the default).
    pub keyformat: Option<String>,
}

impl Key {
    fn from_attrs(a: &[(String, String)]) -> Key {
        Key { method: attr(a, "METHOD").unwrap_or("NONE").to_string(), uri: attr(a, "URI").map(String::from), keyformat: attr(a, "KEYFORMAT").map(String::from) }
    }

    pub fn is_widevine(&self) -> bool {
        self.keyformat.as_deref().is_some_and(|f| f.eq_ignore_ascii_case(WIDEVINE_KEYFORMAT))
    }

    /// The PSSH box of a Widevine key whose URI is a base64 `data:` URI.
    pub fn pssh(&self) -> Option<Vec<u8>> {
        if !self.is_widevine() {
            return None;
        }
        let uri = self.uri.as_deref()?.strip_prefix("data:")?;
        let (meta, data) = uri.split_once(',')?;
        if !meta.ends_with(";base64") {
            return None;
        }
        B64.decode(data.trim()).ok()
    }
}

/// One `EXT-X-STREAM-INF` variant.
#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    /// Media playlist URL (resolved).
    pub uri: String,
    pub bandwidth: u64,
    pub codecs: Vec<String>,
    pub resolution: Option<(u32, u32)>,
    /// `AUDIO` and `SUBTITLES` group ids.
    pub audio: Option<String>,
    pub subtitles: Option<String>,
    /// `HDCP-LEVEL` as written (`NONE`, `TYPE-0`, `TYPE-1`). None: not given.
    pub hdcp_level: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaType {
    Audio,
    Video,
    Subtitles,
    ClosedCaptions,
}

/// One `EXT-X-MEDIA` rendition.
#[derive(Debug, Clone, PartialEq)]
pub struct Rendition {
    pub kind: MediaType,
    pub group: String,
    /// Media playlist URL (resolved). None: in the variant's own stream.
    pub uri: Option<String>,
    pub lang: Option<String>,
    pub name: String,
    pub default: bool,
    pub forced: bool,
    /// First number of `CHANNELS`.
    pub channels: Option<u32>,
}

/// A master playlist.
#[derive(Debug, Clone, PartialEq)]
pub struct Master {
    pub variants: Vec<Variant>,
    pub media: Vec<Rendition>,
    pub session_keys: Vec<Key>,
}

/// Parse a master playlist downloaded from `base`.
pub fn parse_master(text: &str, base: &str) -> Result<Master> {
    let mut m = Master { variants: Vec::new(), media: Vec::new(), session_keys: Vec::new() };
    let mut inf: Option<Vec<(String, String)>> = None;
    for l in lines(text)?.into_iter().skip(1) {
        if let Some(a) = l.strip_prefix("#EXT-X-STREAM-INF:") {
            inf = Some(attrs(a));
        } else if let Some(a) = l.strip_prefix("#EXT-X-MEDIA:") {
            let a = attrs(a);
            let kind = match attr(&a, "TYPE") {
                Some("AUDIO") => MediaType::Audio,
                Some("VIDEO") => MediaType::Video,
                Some("SUBTITLES") => MediaType::Subtitles,
                Some("CLOSED-CAPTIONS") => MediaType::ClosedCaptions,
                t => bail!("EXT-X-MEDIA: bad TYPE {t:?}"),
            };
            m.media.push(Rendition {
                kind,
                group: attr(&a, "GROUP-ID").ok_or_else(|| anyhow!("EXT-X-MEDIA without GROUP-ID"))?.to_string(),
                uri: attr(&a, "URI").map(|u| resolve(base, u)),
                lang: attr(&a, "LANGUAGE").map(String::from),
                name: attr(&a, "NAME").unwrap_or_default().to_string(),
                default: attr(&a, "DEFAULT") == Some("YES"),
                forced: attr(&a, "FORCED") == Some("YES"),
                channels: attr(&a, "CHANNELS").and_then(|c| c.split('/').next()?.parse().ok()),
            });
        } else if let Some(a) = l.strip_prefix("#EXT-X-SESSION-KEY:") {
            m.session_keys.push(Key::from_attrs(&attrs(a)));
        } else if !l.starts_with('#') {
            let Some(a) = inf.take() else { continue };
            let resolution = attr(&a, "RESOLUTION").and_then(|r| {
                let (w, h) = r.split_once(['x', 'X'])?;
                Some((w.parse().ok()?, h.parse().ok()?))
            });
            m.variants.push(Variant {
                uri: resolve(base, l),
                bandwidth: attr(&a, "BANDWIDTH").and_then(|b| b.parse().ok()).unwrap_or(0),
                codecs: attr(&a, "CODECS").map(|c| c.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default(),
                resolution,
                audio: attr(&a, "AUDIO").map(String::from),
                subtitles: attr(&a, "SUBTITLES").map(String::from),
                hdcp_level: attr(&a, "HDCP-LEVEL").map(String::from),
            });
        }
    }
    Ok(m)
}

/// A byte range of a resource: `len` bytes from `offset`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByteRange {
    pub offset: u64,
    pub len: u64,
}

/// A resource, or a byte range of it (`EXT-X-MAP`).
#[derive(Debug, Clone, PartialEq)]
pub struct ByteRef {
    pub uri: String,
    pub range: Option<ByteRange>,
}

/// One media segment.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub uri: String,
    /// Sum of the `EXTINF` durations before it, in seconds.
    pub start: f64,
    pub duration: f64,
    pub range: Option<ByteRange>,
    /// `EXT-X-DISCONTINUITY` before it.
    pub discontinuity: bool,
    /// Index into `MediaPlaylist::key_sets` (0: no key, clear).
    pub keys: usize,
    /// Index into `MediaPlaylist::maps`. None: no `EXT-X-MAP` (not fMP4).
    pub map: Option<usize>,
}

/// A media playlist.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaPlaylist {
    pub segments: Vec<Segment>,
    /// Key sets in force over the segments: the `EXT-X-KEY` tags that apply together (one per
    /// key system). `key_sets[0]` is empty (clear).
    pub key_sets: Vec<Vec<Key>>,
    pub maps: Vec<ByteRef>,
    /// `EXT-X-ENDLIST` seen (VOD).
    pub ended: bool,
}

impl MediaPlaylist {
    /// Sum of all segment durations, in seconds.
    pub fn duration(&self) -> f64 {
        self.segments.iter().map(|s| s.duration).sum()
    }

    /// Index of the first segment without an `EXT-X-MAP` (a TS segment), if any.
    pub fn first_unmapped(&self) -> Option<usize> {
        self.segments.iter().position(|s| s.map.is_none())
    }

    /// One line per run of segments with the same `EXT-X-MAP`, for the log: the map number,
    /// the segments (1-based), their time, the key sets (`Protection::name`) and the part
    /// name from the path (`map_dir`). No URL, key id or PSSH (DEF-DSN-MULTIMAP).
    pub fn map_summary(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < self.segments.len() {
            let m = self.segments[i].map;
            let j = self.segments[i..].iter().position(|s| s.map != m).map_or(self.segments.len(), |k| i + k);
            let run = &self.segments[i..j];
            let mut keys: Vec<&str> = Vec::new();
            for s in run {
                let n = key_set_protection(&self.key_sets[s.keys]).name();
                if !keys.contains(&n) {
                    keys.push(n);
                }
            }
            let map = m.map_or("none".to_string(), |m| format!("{}/{}", m + 1, self.maps.len()));
            let dir = map_dir(&run[0].uri).map_or(String::new(), |d| format!(", dir {d}"));
            let secs: f64 = run.iter().map(|s| s.duration).sum();
            out.push(format!("map {map}: segments {}-{} ({secs:.1}s), keys {}{dir}", i + 1, j, keys.join("+")));
            i = j;
        }
        out
    }
}

/// Part name of a segment for the log: the last `-` part of the next-to-last path segment
/// (`.../x-MAIN/f.mp4` gives `...-MAIN`). None when that path segment holds `=` or `~`
/// (a signature).
fn map_dir(uri: &str) -> Option<String> {
    let path = uri.split(['?', '#']).next().unwrap_or(uri);
    let mut it = path.rsplit('/');
    it.next()?;
    let d = it.next().filter(|d| !d.is_empty() && !d.contains(['=', '~']))?;
    Some(match d.rsplit_once('-') {
        Some((_, last)) => format!("...-{last}"),
        None => d.to_string(),
    })
}

/// `<len>[@<offset>]`. Without an offset the range starts where the previous one of the same
/// resource ended (`prev`).
fn byte_range(s: &str, prev: Option<u64>) -> Result<ByteRange> {
    let (len, off) = match s.split_once('@') {
        Some((l, o)) => (l, Some(o.trim().parse::<u64>().with_context(|| format!("bad BYTERANGE offset {s:?}"))?)),
        None => (s, None),
    };
    let len = len.trim().parse::<u64>().with_context(|| format!("bad BYTERANGE {s:?}"))?;
    let offset = off.or(prev).ok_or_else(|| anyhow!("BYTERANGE {s:?} without an offset and no earlier range of the same file"))?;
    if len == 0 || offset.checked_add(len).is_none() {
        bail!("bad BYTERANGE {s:?}");
    }
    Ok(ByteRange { offset, len })
}

/// Parse a media playlist downloaded from `base`.
pub fn parse_media(text: &str, base: &str) -> Result<MediaPlaylist> {
    let mut p = MediaPlaylist { segments: Vec::new(), key_sets: vec![Vec::new()], maps: Vec::new(), ended: false };
    let (mut dur, mut range, mut disc) = (None::<f64>, None::<String>, false);
    let mut keys = 0usize;
    let mut map = None;
    let mut start = 0.0;
    // The previous tag was an EXT-X-KEY: the next one joins the same set.
    let mut in_keys = false;
    // End of the last byte range, per resource.
    let mut last_end: Option<(String, u64)> = None;
    // Errors name a segment by its number, never by its URI: a segment URI may hold a
    // signature in its path or query (REQ-MSV-061, PR #211 review 1).
    for l in lines(text)?.into_iter().skip(1) {
        let was_key = std::mem::replace(&mut in_keys, false);
        let n = p.segments.len() + 1;
        if let Some(a) = l.strip_prefix("#EXTINF:") {
            let d = a.split(',').next().unwrap_or("").trim();
            let d: f64 = d.parse().map_err(|_| anyhow!("segment {n}: bad EXTINF duration"))?;
            if !d.is_finite() || d < 0.0 {
                bail!("segment {n}: bad EXTINF duration {d}");
            }
            dur = Some(d);
        } else if let Some(a) = l.strip_prefix("#EXT-X-BYTERANGE:") {
            range = Some(a.trim().to_string());
        } else if l == "#EXT-X-DISCONTINUITY" {
            disc = true;
        } else if l == "#EXT-X-ENDLIST" {
            p.ended = true;
        } else if let Some(a) = l.strip_prefix("#EXT-X-KEY:") {
            let k = Key::from_attrs(&attrs(a));
            in_keys = true;
            if was_key && keys != 0 {
                // A set may hold one key per key system; METHOD=NONE ends encryption.
                if k.method != "NONE" {
                    p.key_sets[keys].push(k);
                }
            } else if k.method == "NONE" {
                keys = 0;
            } else {
                p.key_sets.push(vec![k]);
                keys = p.key_sets.len() - 1;
            }
        } else if let Some(a) = l.strip_prefix("#EXT-X-MAP:") {
            let a = attrs(a);
            let uri = resolve(base, attr(&a, "URI").ok_or_else(|| anyhow!("EXT-X-MAP without URI"))?);
            let r = attr(&a, "BYTERANGE").map(|r| byte_range(r, Some(0))).transpose()?;
            // The same init segment again (same URI and range) keeps its index, as the web
            // client's cache by URI (DEF-DSN-MULTIMAP): no decoder change for it.
            let m = ByteRef { uri, range: r };
            map = Some(match p.maps.iter().position(|x| *x == m) {
                Some(i) => i,
                None => {
                    p.maps.push(m);
                    p.maps.len() - 1
                }
            });
        } else if !l.starts_with('#') {
            let duration = dur.take().ok_or_else(|| anyhow!("segment {n} without EXTINF"))?;
            let uri = resolve(base, l);
            let r = match range.take() {
                Some(r) => {
                    let prev = last_end.as_ref().filter(|(u, _)| *u == uri).map(|(_, e)| *e);
                    let r = byte_range(&r, prev)?;
                    last_end = Some((uri.clone(), r.offset + r.len));
                    Some(r)
                }
                None => None,
            };
            p.segments.push(Segment { uri, start, duration, range: r, discontinuity: std::mem::take(&mut disc), keys, map });
            start += duration;
        }
    }
    if p.segments.is_empty() {
        bail!("media playlist has no segments");
    }
    Ok(p)
}

/// Encryption scheme of a Widevine key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    Cenc,
    Cbcs,
}

/// How a title or a key set is protected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protection {
    /// No encryption signal.
    Clear,
    /// Widevine through the CDM (`DecryptAndDecodeFrame` for video).
    Widevine(Scheme),
    /// Encrypted in a way this player does not support; the reason is for the log.
    Unsupported(&'static str),
}

impl Protection {
    pub fn name(&self) -> &'static str {
        match self {
            Protection::Clear => "clear",
            Protection::Widevine(Scheme::Cenc) => "cenc",
            Protection::Widevine(Scheme::Cbcs) => "cbcs",
            Protection::Unsupported(r) => r,
        }
    }
}

/// Protection of one key set (the keys of all key systems for the same segments).
pub fn key_set_protection(keys: &[Key]) -> Protection {
    let active: Vec<&Key> = keys.iter().filter(|k| k.method != "NONE").collect();
    if active.is_empty() {
        return Protection::Clear;
    }
    if active.iter().any(|k| k.method == "AES-128") {
        return Protection::Unsupported("AES-128");
    }
    if let Some(k) = active.iter().find(|k| k.is_widevine()) {
        return match k.method.as_str() {
            "SAMPLE-AES-CTR" => Protection::Widevine(Scheme::Cenc),
            "SAMPLE-AES" => Protection::Widevine(Scheme::Cbcs),
            _ => Protection::Unsupported("Widevine key with an unknown METHOD"),
        };
    }
    let fmt = |k: &&&Key| k.keyformat.as_deref().unwrap_or("identity").to_ascii_lowercase();
    if active.iter().any(|k| CLEARKEY_KEYFORMATS.contains(&fmt(&k).as_str())) {
        return Protection::Unsupported("ClearKey");
    }
    if active.iter().all(|k| fmt(&k) == FAIRPLAY_KEYFORMAT) {
        return Protection::Unsupported("FairPlay only");
    }
    Protection::Unsupported("no Widevine KEYFORMAT")
}

/// Protection of a title from the protection of its key sets: any unsupported set makes it
/// unsupported, else any Widevine set makes it Widevine (the clear segments too, decision 54).
pub fn combine(items: impl IntoIterator<Item = Protection>) -> Protection {
    let mut out = Protection::Clear;
    for p in items {
        match (out, p) {
            (Protection::Unsupported(_), _) => {}
            (_, Protection::Unsupported(r)) => out = Protection::Unsupported(r),
            (Protection::Widevine(a), Protection::Widevine(b)) if a != b => out = Protection::Unsupported("both cenc and cbcs"),
            (_, Protection::Widevine(s)) => out = Protection::Widevine(s),
            (_, Protection::Clear) => {}
        }
    }
    out
}

/// Protection of a title: its session keys and every key set of its media playlists.
pub fn title_protection(master: &Master, playlists: &[&MediaPlaylist]) -> Protection {
    let sets = playlists.iter().flat_map(|p| p.key_sets.iter());
    combine(std::iter::once(&master.session_keys[..]).chain(sets.map(|s| &s[..])).map(key_set_protection))
}

/// The Widevine PSSH boxes of the session keys and the playlists' keys, each once,
/// concatenated (CENC init data may hold several boxes). Empty when there is none.
pub fn widevine_pssh(master: &Master, playlists: &[&MediaPlaylist]) -> Vec<u8> {
    let keys = master.session_keys.iter().chain(playlists.iter().flat_map(|p| p.key_sets.iter().flatten()));
    let mut boxes: Vec<Vec<u8>> = Vec::new();
    for b in keys.filter_map(Key::pssh) {
        if !boxes.contains(&b) {
            boxes.push(b);
        }
    }
    boxes.concat()
}

/// Kind of one `CODECS` entry.
#[derive(Debug, PartialEq)]
enum Codec {
    Avc1,
    OtherVideo,
    Aac,
    OtherAudio,
    Other,
}

fn codec(c: &str) -> Codec {
    let c = c.to_ascii_lowercase();
    let fourcc = c.split('.').next().unwrap_or("");
    match fourcc {
        "avc1" => Codec::Avc1,
        "avc3" | "hvc1" | "hev1" | "dvh1" | "dvhe" | "av01" | "vp09" | "vp9" | "vp8" => Codec::OtherVideo,
        "mp4a" if c.starts_with("mp4a.40.") => Codec::Aac,
        "mp4a" | "ec-3" | "ac-3" | "ac-4" | "opus" | "flac" | "mha1" | "mhm1" | "dtsc" | "dtse" | "dtsx" => Codec::OtherAudio,
        _ => Codec::Other,
    }
}

/// Tracks chosen from a master playlist.
#[derive(Debug, Clone, PartialEq)]
pub struct Selection {
    pub video: Variant,
    /// One per language (2 channels when there is a choice), the `DEFAULT=YES` language
    /// first, then manifest order.
    pub audio: Vec<Rendition>,
    pub subtitles: Vec<Rendition>,
}

/// Choose the video variant and its audio and subtitle renditions (REQ-DSN-021): the variant
/// with the highest resolution within `max` (width, height) whose video is `avc1` and whose
/// audio is AAC; ties by bandwidth. Other codecs are skipped, not an error. The variant's
/// `AUDIO` group must have renditions with a URI (audio in the video stream is not supported).
pub fn select(m: &Master, max: (u32, u32)) -> Result<Selection> {
    select_with(m, max, &mut |_| false)
}

/// `select`, with the audio rule of lead decision 59 addition 4 (REQ-DSN-017): per language,
/// the format is the channel count (2 channels when there is a choice). When several
/// renditions have the same language and format, the first encrypted one is taken, else the
/// first one. `encrypted` says whether a rendition's playlist has an encryption signal; it is
/// called only for such ties. Encryption never makes a track win over another language or format.
pub fn select_with(m: &Master, max: (u32, u32), encrypted: &mut dyn FnMut(&Rendition) -> bool) -> Result<Selection> {
    let ok = |v: &&Variant| {
        let kinds: Vec<Codec> = v.codecs.iter().map(|c| codec(c)).collect();
        kinds.contains(&Codec::Avc1)
            && !kinds.iter().any(|k| matches!(k, Codec::OtherVideo | Codec::OtherAudio))
            && v.resolution.is_none_or(|(w, h)| w <= max.0 && h <= max.1)
    };
    let area = |v: &Variant| v.resolution.map_or(0, |(w, h)| w as u64 * h as u64);
    let video = m.variants.iter().filter(ok).max_by_key(|v| (area(v), v.bandwidth)).ok_or_else(|| anyhow!("no avc1 + AAC variant within {}x{}", max.0, max.1))?;
    let group = |kind: MediaType, g: &Option<String>| -> Vec<&Rendition> {
        m.media.iter().filter(|r| r.kind == kind && r.uri.is_some() && Some(&r.group) == g.as_ref()).collect()
    };
    let all = group(MediaType::Audio, &video.audio);
    if all.is_empty() {
        bail!("the variant has no separate audio playlist (AUDIO group {:?})", video.audio);
    }
    let mut langs: Vec<Option<&String>> = Vec::new();
    for r in &all {
        if !langs.contains(&r.lang.as_ref()) {
            langs.push(r.lang.as_ref());
        }
    }
    if let Some(d) = all.iter().find(|r| r.default)
        && let Some(i) = langs.iter().position(|l| *l == d.lang.as_ref())
    {
        let l = langs.remove(i);
        langs.insert(0, l);
    }
    let audio = langs
        .into_iter()
        .filter_map(|l| {
            let same: Vec<&Rendition> = all.iter().copied().filter(|r| r.lang.as_ref() == l).collect();
            let format = if same.iter().any(|r| r.channels == Some(2)) { Some(2) } else { same.first()?.channels };
            let ties: Vec<&Rendition> = same.into_iter().filter(|r| r.channels == format).collect();
            let pick = if ties.len() > 1 { ties.iter().find(|r| encrypted(r)).or(ties.first()) } else { ties.first() };
            pick.map(|r| (*r).clone())
        })
        .collect();
    let subtitles = group(MediaType::Subtitles, &video.subtitles).into_iter().cloned().collect();
    Ok(Selection { video: video.clone(), audio, subtitles })
}

/// The Widevine keys of a media playlist, each URI once, in order.
pub fn widevine_keys(p: &MediaPlaylist) -> Vec<&Key> {
    let mut out: Vec<&Key> = Vec::new();
    for k in p.key_sets.iter().flatten().filter(|k| k.method != "NONE" && k.is_widevine()) {
        if !out.iter().any(|o| o.uri == k.uri) {
            out.push(k);
        }
    }
    out
}

/// Playlist texts (keep number, URL, text) that `fetch_text` gives without a request.
static KEPT: Mutex<Vec<(u64, String, String)>> = Mutex::new(Vec::new());
static KEPT_SEQ: AtomicU64 = AtomicU64::new(0);

/// The texts of one `keep_texts` call stay in memory until this is dropped.
pub struct KeptTexts(u64);

impl Drop for KeptTexts {
    fn drop(&mut self) {
        KEPT.lock().unwrap_or_else(|e| e.into_inner()).retain(|(n, ..)| *n != self.0);
    }
}

/// Keep `texts` (URL, text) for `fetch_text`: the engine reads the media playlists of a title
/// again, without the request headers that a service needs for them (Apple TV).
pub fn keep_texts(texts: Vec<(String, String)>) -> KeptTexts {
    let n = KEPT_SEQ.fetch_add(1, Ordering::Relaxed);
    KEPT.lock().unwrap_or_else(|e| e.into_inner()).extend(texts.into_iter().map(|(u, t)| (n, u, t)));
    KeptTexts(n)
}

fn kept_text(url: &str) -> Option<String> {
    KEPT.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(_, u, _)| u == url).map(|(.., t)| t.clone())
}

/// GET `url` as text, at most `TEXT_MAX` bytes. Errors leave out the URL query. A URL of
/// `keep_texts` needs no request.
pub fn fetch_text(agent: &ureq::Agent, url: &str) -> Result<String> {
    if let Some(t) = kept_text(url) {
        return Ok(t);
    }
    let resp = agent.get(url).call().map_err(|e| seek_index::http_error(e).context(format!("GET {}", seek_index::url_for_log(url))))?;
    let mut s = String::new();
    resp.into_reader().take(TEXT_MAX + 1).read_to_string(&mut s).map_err(|e| anyhow!("{} ({})", seek_index::read_error(&e), seek_index::url_for_log(url)))?;
    if s.len() as u64 > TEXT_MAX {
        bail!("{}: larger than {TEXT_MAX} bytes", seek_index::url_for_log(url));
    }
    Ok(s)
}

/// An HLS title ready for the engine.
#[derive(Debug, Clone)]
pub struct Title {
    pub selection: Selection,
    pub protection: Protection,
    /// Widevine PSSH boxes (`widevine_pssh`).
    pub pssh: Vec<u8>,
}

/// Log line of an audio playlist not read for the track choice (`open`): no URL query and
/// no signed path segment; the error names segments by number (`parse_media`).
fn audio_skip_log(url: &str, e: &anyhow::Error) -> String {
    format!("[hls] audio playlist {} not read for the track choice ({})", seek_index::url_for_log(url), seek_index::redact_queries(&format!("{e:#}")))
}

/// Download the master playlist at `url`, choose the tracks (`select`) and decide the
/// protection over the master's session keys and the chosen video and audio playlists.
/// An unsupported protection is an error, so nothing is played. Logs one `[hls]` line.
pub fn open(agent: &ureq::Agent, url: &str, max: (u32, u32)) -> Result<Title> {
    let master = parse_master(&fetch_text(agent, url)?, url).context("master playlist")?;
    Ok(open_master(agent, &master, max)?.title)
}

/// A title with the media playlists that `open_master` read for it.
pub struct OpenedMaster {
    pub title: Title,
    pub video: MediaPlaylist,
    /// Same order as `Selection::audio`.
    pub audio: Vec<MediaPlaylist>,
    /// (URL, text) of each of these playlists.
    pub texts: Vec<(String, String)>,
}

/// `open` for a master playlist that is already read (the caller can filter its variants).
pub fn open_master(agent: &ureq::Agent, master: &Master, max: (u32, u32)) -> Result<OpenedMaster> {
    // Ties of language and format: read the candidates' playlists for their encryption signal.
    let mut encrypted = |r: &Rendition| {
        let Some(u) = r.uri.as_deref() else { return false };
        match fetch_text(agent, u).and_then(|t| parse_media(&t, u)) {
            Ok(p) => p.key_sets.iter().any(|k| key_set_protection(k) != Protection::Clear),
            Err(e) => {
                eprintln!("{}", audio_skip_log(u, &e));
                false
            }
        }
    };
    let selection = select_with(master, max, &mut encrypted)?;
    let mut playlists = Vec::new();
    let mut texts = Vec::new();
    for u in std::iter::once(&selection.video.uri).chain(selection.audio.iter().filter_map(|r| r.uri.as_ref())) {
        let text = fetch_text(agent, u)?;
        playlists.push(parse_media(&text, u).with_context(|| format!("media playlist {}", seek_index::url_for_log(u)))?);
        texts.push((u.clone(), text));
    }
    let refs: Vec<&MediaPlaylist> = playlists.iter().collect();
    let protection = title_protection(master, &refs);
    let v = &selection.video;
    eprintln!(
        "[hls] master: {} variants; video {} {} {} kbit/s; audio {} ({}); subtitles {}; encryption {}",
        master.variants.len(),
        v.resolution.map_or("?".into(), |(w, h)| format!("{w}x{h}")),
        v.codecs.join(","),
        v.bandwidth / 1000,
        selection.audio.len(),
        selection.audio.iter().map(|r| r.lang.as_deref().unwrap_or("?")).collect::<Vec<_>>().join(","),
        selection.subtitles.len(),
        protection.name()
    );
    if let Protection::Unsupported(r) = protection {
        return Err(crate::engine::Unsupported(format!("這部片的加密方式不支援（{r}），已停止播放。")).into());
    }
    let title = Title { pssh: widevine_pssh(master, &refs), selection, protection };
    let video = playlists.remove(0);
    Ok(OpenedMaster { title, video, audio: playlists, texts })
}

/// Download the WebVTT segments `urls` (in order) and merge them (`subs::merge_segments`).
/// Any failed segment fails the whole track: no track with missing parts. Up to
/// `SUB_PARALLEL` segments are read at once.
pub fn subtitle_text(urls: &[String]) -> Result<String> {
    let agent = crate::testcontent::agent();
    let mut segs = Vec::with_capacity(urls.len());
    let mut total = 0u64;
    for (c, chunk) in urls.chunks(SUB_PARALLEL).enumerate() {
        let got: Vec<Result<String>> = std::thread::scope(|s| {
            let hs: Vec<_> = chunk.iter().map(|u| s.spawn(|| fetch_text(&agent, u))).collect();
            hs.into_iter().map(|h| h.join().unwrap_or_else(|_| Err(anyhow!("download thread panicked")))).collect()
        });
        for (k, r) in got.into_iter().enumerate() {
            let s = r.with_context(|| format!("subtitle segment {} of {}", c * SUB_PARALLEL + k + 1, urls.len()))?;
            total += s.len() as u64;
            if total > TEXT_MAX {
                bail!("subtitle segments larger than {TEXT_MAX} bytes");
            }
            segs.push(s);
        }
    }
    crate::subs::merge_segments(&segs)
}

/// Subtitle segments read at once (`subtitle_text`).
const SUB_PARALLEL: usize = 8;

/// Segment URLs of the subtitle media playlist at `url`.
pub fn subtitle_segments(agent: &ureq::Agent, url: &str) -> Result<Vec<String>> {
    Ok(parse_media(&fetch_text(agent, url)?, url)?.segments.into_iter().map(|s| s.uri).collect())
}

#[cfg(test)]
mod tests;
