//! WebVTT parsing and cue lookup by time (G4). Owner: task G4-SUBS.
//!
//! Scope: the subset Netflix `webvtt-lssdh-ios8` and the Sintel test files use.
//! Header metadata (`X-TIMESTAMP-MAP` etc.), `NOTE`, `STYLE` and `REGION` blocks are skipped.
//! Markup: `<i>` and `<b>` (nested) become span flags; `<rt>` ruby annotations are dropped with
//! their text; every other tag is dropped, its text kept.
use anyhow::{bail, Result};

/// A run of text with one style.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub text: String,
    pub italic: bool,
    pub bold: bool,
}

/// One cue. `line` and `position` are percentages (0..100), only set when the
/// setting is given as a percentage. `align` is the raw `align:` value.
#[derive(Debug, Clone, PartialEq)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub lines: Vec<Vec<Span>>,
    pub line: Option<f32>,
    pub position: Option<f32>,
    pub align: Option<String>,
}

/// Parsed subtitle track. Cues are sorted by start time.
#[derive(Debug, Clone, Default)]
pub struct Track {
    cues: Vec<Cue>,
    max_dur: f64,
    /// Same cues (times, order, settings) with other text: Taiwan terms (`subs_twterms`,
    /// TD-SUB-TWTERMS). Kept next to the original, so a switch needs no new parse or download.
    alt: Option<Vec<Cue>>,
    /// Characters of the original text that `alt` changes.
    alt_changed: usize,
    /// Log lines that list the words `alt` changes (`subs_twterms::pair_lines`, REQ-PLAY-064).
    /// Empty unless the word pair log option is on.
    alt_pairs: Vec<String>,
}

impl Track {
    /// All cues, sorted by start time.
    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }

    /// Cues visible at time `t` (seconds): `start <= t < end`. Overlapping cues are all returned,
    /// in start order.
    pub fn at(&self, t: f64) -> Vec<&Cue> {
        self.at_alt(t, false)
    }

    /// As `at`, from the `alt` cues when `alt` is true and the track has them. Both lists have
    /// the same times, so the same indexes are visible.
    pub fn at_alt(&self, t: f64, alt: bool) -> Vec<&Cue> {
        // A cue visible at t has start in (t - max_dur, t].
        let hi = self.cues.partition_point(|c| c.start <= t);
        let lo = self.cues[..hi].partition_point(|c| c.start < t - self.max_dur);
        let list = match &self.alt {
            Some(a) if alt => a,
            _ => &self.cues,
        };
        list[lo..hi].iter().filter(|c| t < c.end).collect()
    }

    /// The alternative cues, if set.
    pub fn alt(&self) -> Option<&[Cue]> {
        self.alt.as_deref()
    }

    /// Characters of the original text that the alternative cues change (0 without them).
    pub fn alt_changed(&self) -> usize {
        self.alt_changed
    }

    /// Log lines that list the words the alternative cues change (empty when not set).
    pub fn alt_pairs(&self) -> &[String] {
        &self.alt_pairs
    }

    /// Set the log lines of `alt_pairs`.
    pub fn set_alt_pairs(&mut self, lines: Vec<String>) {
        self.alt_pairs = lines;
    }

    /// Set the alternative cues: one per cue, same times and settings, only the text changed.
    /// `changed`: characters of the original text that they change.
    pub fn set_alt(&mut self, alt: Vec<Cue>, changed: usize) -> Result<()> {
        let same = alt.len() == self.cues.len()
            && alt.iter().zip(&self.cues).all(|(a, c)| {
                (a.start, a.end, a.line, a.position, &a.align, a.lines.len()) == (c.start, c.end, c.line, c.position, &c.align, c.lines.len())
            });
        if !same {
            bail!("alternative cues differ from the track in count, time or settings");
        }
        self.alt = Some(alt);
        self.alt_changed = changed;
        Ok(())
    }
}

/// Parse a WebVTT document.
pub fn parse(text: &str) -> Result<Track> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut blocks = split_blocks(&text);

    let header = blocks.next().unwrap_or_default();
    let sig = header.first().copied().unwrap_or("");
    if !(sig == "WEBVTT" || sig.starts_with("WEBVTT ") || sig.starts_with("WEBVTT\t")) {
        bail!("not a WebVTT file: missing WEBVTT header");
    }

    let mut cues: Vec<Cue> = blocks.filter_map(|b| parse_block(&b)).collect();
    cues.sort_by(|a, b| a.start.total_cmp(&b.start));
    let max_dur = cues.iter().map(|c| c.end - c.start).fold(0.0, f64::max);
    Ok(Track { cues, max_dur, ..Track::default() })
}

/// Print `timing_lines` of one subtitle file (Q-VTT-TSMAP, REQ-PLAY-053). One write, so the
/// lines of two files loaded at once do not mix.
pub fn log_timing(text: &str, track: &Track) {
    eprintln!("{}", timing_lines(text, track).join("\n"));
}

/// Log lines of a single-file WebVTT: its header `X-TIMESTAMP-MAP` and the start times of the
/// first 3 cues of `track`, the parse of `text`. No cue text. `applied=no`: `parse` does not
/// move cue times by the header.
fn timing_lines(text: &str, track: &Track) -> Vec<String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let header = split_blocks(&text).next().unwrap_or_default();
    let tsmap = match header.iter().find_map(|l| l.strip_prefix("X-TIMESTAMP-MAP=")) {
        Some(m) => match timestamp_map_values(m) {
            Some((mpegts, local)) => format!("[subs] tsmap mpegts={mpegts} local_ms={} applied=no", (local * 1000.0).round() as u64),
            None => "[subs] tsmap bad".to_string(),
        },
        None => "[subs] tsmap none".to_string(),
    };
    let cues = track.cues().iter().take(3).enumerate();
    std::iter::once(tsmap)
        .chain(cues.map(|(i, c)| format!("[subs] cue n={} start_ms={}", i + 1, (c.start * 1000.0).round() as u64)))
        .collect()
}

/// Merge HLS WebVTT segments (in playlist order) into one WebVTT document for `parse`
/// (D1-HLS, REQ-DSN-025). Each segment's cue times move by its `X-TIMESTAMP-MAP`:
/// `MPEGTS / 90000 - LOCAL` seconds (0 without the header). A cue that spans a segment
/// boundary is repeated in each segment; a cue equal to one already taken (same times after
/// the move, same settings and text) is taken once. A segment that is empty or only has the
/// header has no cues. `NOTE`, `STYLE` and `REGION` blocks are dropped.
pub fn merge_segments<S: AsRef<str>>(segments: &[S]) -> Result<String> {
    let mut out = String::from("WEBVTT\n");
    let mut seen: Vec<String> = Vec::new();
    for (i, seg) in segments.iter().enumerate() {
        let text = seg.as_ref();
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        if text.trim().is_empty() {
            continue;
        }
        let mut blocks = split_blocks(&text);
        let header = blocks.next().unwrap_or_default();
        let sig = header.first().copied().unwrap_or("");
        if !(sig == "WEBVTT" || sig.starts_with("WEBVTT ") || sig.starts_with("WEBVTT\t")) {
            bail!("subtitle segment {}: not a WebVTT file: missing WEBVTT header", i + 1);
        }
        let shift = match header.iter().find_map(|l| l.strip_prefix("X-TIMESTAMP-MAP=")) {
            Some(m) => timestamp_map(m).ok_or_else(|| anyhow::anyhow!("subtitle segment {}: bad X-TIMESTAMP-MAP {m:?}", i + 1))?,
            None => 0.0,
        };
        for b in blocks {
            let first = b[0];
            if ["NOTE", "STYLE", "REGION"].iter().any(|k| is_keyword_block(first, k)) {
                continue;
            }
            let ti = if first.contains("-->") { 0 } else { 1 };
            let Some(timing) = b.get(ti).filter(|l| l.contains("-->")) else { continue };
            let Some((s, rest)) = timing.split_once("-->") else { continue };
            let rest = rest.trim_start();
            let (e, settings) = rest.split_once([' ', '\t']).unwrap_or((rest, ""));
            let (Some(s), Some(e)) = (parse_ts(s.trim()), parse_ts(e)) else { continue };
            let mut cue = format!("{} --> {}", fmt_ts(s + shift), fmt_ts(e + shift));
            if !settings.trim().is_empty() {
                cue.push(' ');
                cue.push_str(settings.trim());
            }
            for l in &b[ti + 1..] {
                cue.push('\n');
                cue.push_str(l);
            }
            if !seen.contains(&cue) {
                out.push('\n');
                out.push_str(&cue);
                out.push('\n');
                seen.push(cue);
            }
        }
    }
    Ok(out)
}

/// `MPEGTS:<90 kHz>,LOCAL:<time>` (either order) to the shift in seconds.
fn timestamp_map(m: &str) -> Option<f64> {
    let (mpegts, local) = timestamp_map_values(m)?;
    Some(mpegts as f64 / 90000.0 - local)
}

/// The `MPEGTS` ticks and the `LOCAL` seconds of an `X-TIMESTAMP-MAP` value.
fn timestamp_map_values(m: &str) -> Option<(u64, f64)> {
    let (mut ts, mut local) = (None, None);
    for kv in m.split(',') {
        let (k, v) = kv.split_once(':')?;
        match k.trim() {
            "MPEGTS" => ts = v.trim().parse::<u64>().ok(),
            "LOCAL" => local = parse_ts(v.trim()),
            _ => {}
        }
    }
    Some((ts?, local?))
}

/// Seconds to `hh:mm:ss.ttt` (negative times become 0).
fn fmt_ts(t: f64) -> String {
    let ms = (t.max(0.0) * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02}.{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

/// Split into blocks of non-empty lines separated by one or more blank lines.
fn split_blocks(text: &str) -> impl Iterator<Item = Vec<&str>> {
    let mut blocks = Vec::new();
    let mut cur = Vec::new();
    for l in text.lines() {
        if l.trim().is_empty() {
            if !cur.is_empty() {
                blocks.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(l);
        }
    }
    if !cur.is_empty() {
        blocks.push(cur);
    }
    blocks.into_iter()
}

fn is_keyword_block(first: &str, kw: &str) -> bool {
    first
        .strip_prefix(kw)
        .is_some_and(|r| r.is_empty() || r.starts_with([' ', '\t']))
}

fn parse_block(block: &[&str]) -> Option<Cue> {
    let first = *block.first()?;
    if ["NOTE", "STYLE", "REGION"].iter().any(|k| is_keyword_block(first, k)) {
        return None;
    }
    // Optional cue identifier on the first line.
    let ti = if first.contains("-->") { 0 } else { 1 };
    let timing = block.get(ti).filter(|l| l.contains("-->"))?;
    let (start_s, rest) = timing.split_once("-->")?;
    let mut rest = rest.split_whitespace();
    let start = parse_ts(start_s.trim())?;
    let end = parse_ts(rest.next()?)?;

    let mut cue = Cue { start, end, lines: Vec::new(), line: None, position: None, align: None };
    for setting in rest {
        let Some((k, v)) = setting.split_once(':') else { continue };
        match k {
            "line" => cue.line = percent(v),
            "position" => cue.position = percent(v),
            "align" => cue.align = Some(v.to_string()),
            _ => {}
        }
    }
    cue.lines = parse_text(&block[ti + 1..]);
    Some(cue)
}

/// `[hh:]mm:ss.ttt` to seconds.
fn parse_ts(s: &str) -> Option<f64> {
    let (hms, ms) = s.split_once('.')?;
    if ms.len() != 3 || !ms.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let parts: Vec<&str> = hms.split(':').collect();
    let num = |p: &str| -> Option<u64> {
        (!p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse().ok())?
    };
    let (h, m, sec) = match parts.as_slice() {
        [m, s] => (0, num(m)?, num(s)?),
        [h, m, s] => (num(h)?, num(m)?, num(s)?),
        _ => return None,
    };
    if m > 59 || sec > 59 {
        return None;
    }
    Some((h * 3600 + m * 60 + sec) as f64 + ms.parse::<u64>().ok()? as f64 / 1000.0)
}

/// `"10%"` or `"84.67%,end"` to `10.0` / `84.67`. Non-percentage values give `None`.
fn percent(v: &str) -> Option<f32> {
    let v = v.split(',').next()?;
    v.strip_suffix('%')?.parse().ok()
}

/// Parse cue text lines into styled spans. Style state carries across lines.
fn parse_text(lines: &[&str]) -> Vec<Vec<Span>> {
    let (mut italic, mut bold, mut rt) = (0u32, 0u32, 0u32);
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let mut spans: Vec<Span> = Vec::new();
        let mut rest = *line;
        while !rest.is_empty() {
            if let Some(after) = rest.strip_prefix('<') {
                let Some(close) = after.find('>') else {
                    if rt == 0 {
                        push(&mut spans, &decode_entities(rest), italic > 0, bold > 0);
                    }
                    break;
                };
                let tag = &after[..close];
                rest = &after[close + 1..];
                let (closing, tag) = match tag.strip_prefix('/') {
                    Some(t) => (true, t),
                    None => (false, tag),
                };
                let name = tag.split(['.', ' ', '\t']).next().unwrap_or("");
                let ctr = match name {
                    "i" => &mut italic,
                    "b" => &mut bold,
                    "rt" => &mut rt, // ruby annotation: drop its text
                    "ruby" if closing => {
                        rt = 0; // </ruby> also ends an unclosed <rt>
                        continue;
                    }
                    _ => continue, // <c.x>, <v name>, <u>, <ruby>, timestamps: drop tag
                };
                *ctr = if closing { ctr.saturating_sub(1) } else { *ctr + 1 };
            } else {
                let n = rest.find('<').unwrap_or(rest.len());
                if rt == 0 {
                    push(&mut spans, &decode_entities(&rest[..n]), italic > 0, bold > 0);
                }
                rest = &rest[n..];
            }
        }
        out.push(spans);
    }
    out
}

/// Append text, merging into the previous span when the style matches.
fn push(spans: &mut Vec<Span>, text: &str, italic: bool, bold: bool) {
    if text.is_empty() {
        return;
    }
    match spans.last_mut() {
        Some(s) if s.italic == italic && s.bold == bold => s.text.push_str(text),
        _ => spans.push(Span { text: text.to_string(), italic, bold }),
    }
}

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let decoded = rest.find(';').and_then(|j| entity(&rest[1..j]).map(|c| (c, j)));
        match decoded {
            Some((c, j)) => {
                out.push(c);
                rest = &rest[j + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "lrm" => '\u{200e}',
        "rlm" => '\u{200f}',
        _ => {
            let n = name.strip_prefix('#')?;
            let code = match n.strip_prefix(['x', 'X']) {
                Some(h) => u32::from_str_radix(h, 16).ok()?,
                None => n.parse().ok()?,
            };
            return char::from_u32(code);
        }
    })
}

#[cfg(test)]
mod tests;
