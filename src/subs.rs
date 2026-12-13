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
}

impl Track {
    /// All cues, sorted by start time.
    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }

    /// Cues visible at time `t` (seconds): `start <= t < end`. Overlapping cues are all returned,
    /// in start order.
    pub fn at(&self, t: f64) -> Vec<&Cue> {
        // A cue visible at t has start in (t - max_dur, t].
        let hi = self.cues.partition_point(|c| c.start <= t);
        let lo = self.cues[..hi].partition_point(|c| c.start < t - self.max_dur);
        self.cues[lo..hi].iter().filter(|c| t < c.end).collect()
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
    Ok(Track { cues, max_dur })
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
