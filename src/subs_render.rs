//! Subtitle drawing with egui: CJK font loading, styled spans, cue positioning (G4). Owner: task G4-RENDER.
//!
//! Call `install_fonts` once at startup, then `paint` each UI pass with the cues from
//! `subs::Track::at` and the rectangle the video is drawn in.
//! Style: text height 5 % of the video height, white text, a half-transparent black box per row,
//! no outline (an outline draws the text many times and costs CPU).

use crate::subs::Cue;
use eframe::egui::{
    self,
    text::{LayoutJob, TextFormat},
    Align, Color32, FontData, FontDefinitions, FontFamily, FontId, Rect,
};
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

/// Font family for regular and italic subtitle text.
pub const FAMILY: &str = "subs";
/// Font family for `<b>` text. Same as `FAMILY` when no bold face is found.
pub const FAMILY_BOLD: &str = "subs-bold";

/// Set to `1` to act as if no CJK font is installed (test of the fallback path).
const NO_CJK_ENV: &str = "NFVIEW_NO_CJK_FONT";
/// fontconfig patterns, tried in order.
const PATTERNS: [&str; 2] = ["Noto Sans CJK TC", "Noto Sans CJK"];

/// Text height as a fraction of the video height.
const TEXT_SCALE: f32 = 0.05;
/// Gap between the video bottom and the last row of a bottom cue, as a fraction of the video height.
const BOTTOM_MARGIN: f32 = 0.05;
/// Minimum gap between a cue box and the left or right video edge, as a fraction of the video width.
const SIDE_MARGIN: f32 = 0.02;
/// Text wraps at this fraction of the video width.
const MAX_WIDTH: f32 = 0.9;
/// Row box: black at about 60 % alpha.
const BOX_ALPHA: u8 = 153;

/// Which fonts `install_fonts` installed.
#[derive(Debug, Clone, PartialEq)]
pub enum FontStatus {
    /// A CJK face was found. `bold` is `None` when only the regular face exists.
    Cjk { regular: PathBuf, bold: Option<PathBuf> },
    /// No CJK font: egui's default fonts are used and CJK text shows as boxes.
    Fallback,
}

/// A font face found by fontconfig: file and face index inside a `.ttc`.
struct Face {
    path: PathBuf,
    index: u32,
}

/// Install the subtitle font families (`FAMILY`, `FAMILY_BOLD`) and add the CJK face as the
/// last fallback of the proportional family, so other UI text can show CJK too.
/// Without a CJK font, prints one warning line on stderr and uses egui's default fonts.
pub fn install_fonts(ctx: &egui::Context) -> FontStatus {
    let mut defs = FontDefinitions::default();
    let base = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();

    let disabled = std::env::var_os(NO_CJK_ENV).is_some_and(|v| v == "1");
    let regular = if disabled { None } else { find_face(false).and_then(|f| load(&mut defs, "subs-cjk", f)) };
    let bold = regular.as_ref().and_then(|_| find_face(true)).and_then(|f| load(&mut defs, "subs-cjk-bold", f));

    let with = |first: Option<&str>| first.map(str::to_string).into_iter().chain(base.iter().cloned()).collect();
    let reg_name = regular.as_ref().map(|_| "subs-cjk");
    let bold_name = if bold.is_some() { Some("subs-cjk-bold") } else { reg_name };
    defs.families.insert(FontFamily::Name(FAMILY.into()), with(reg_name));
    defs.families.insert(FontFamily::Name(FAMILY_BOLD.into()), with(bold_name));
    if let Some(n) = reg_name {
        defs.families.entry(FontFamily::Proportional).or_default().push(n.to_string());
    }
    ctx.set_fonts(defs);

    match regular {
        Some(regular) => FontStatus::Cjk { regular, bold },
        None => {
            eprintln!("warning: no CJK font found (fc-match '{}'); subtitles use the default font, CJK text shows as boxes", PATTERNS[0]);
            FontStatus::Fallback
        }
    }
}

/// Ask fontconfig for a Noto Sans CJK face. fc-match always returns some font, so the result is
/// accepted only when its family is a CJK one (and, for bold, its style is Bold).
fn find_face(bold: bool) -> Option<Face> {
    PATTERNS.iter().find_map(|p| {
        let pat = if bold { format!("{p}:style=Bold") } else { p.to_string() };
        let out = Command::new("fc-match").args(["-f", "%{file}\t%{index}\t%{family}\t%{style}", &pat]).output().ok()?;
        if !out.status.success() {
            return None;
        }
        let s = String::from_utf8_lossy(&out.stdout);
        let mut it = s.split('\t');
        let (file, index, family, style) = (it.next()?, it.next()?, it.next()?, it.next().unwrap_or(""));
        if !family.contains("CJK") || (bold && !style.contains("Bold")) {
            return None;
        }
        Some(Face { path: file.into(), index: face_index(index) })
    })
}

/// Face number from fontconfig's `%{index}`. For variable fonts fontconfig adds
/// `(named instance + 1) << 16`; the font parser wants only the face number in the low 16 bits.
fn face_index(s: &str) -> u32 {
    s.trim().parse::<u32>().unwrap_or(0) & 0xFFFF
}

/// Map the font file into `defs` under `name`. Falls back to reading it into memory when mmap
/// fails. Returns its path, or `None` when it cannot be read.
fn load(defs: &mut FontDefinitions, name: &str, face: Face) -> Option<PathBuf> {
    let blob: Arc<dyn AsRef<[u8]> + Send + Sync> = match Mmap::open(&face.path) {
        Ok(m) => Arc::new(m),
        Err(e) => {
            eprintln!("warning: mmap {} failed ({e}); reading it into memory", face.path.display());
            Arc::new(std::fs::read(&face.path).ok()?)
        }
    };
    defs.font_data.insert(name.to_string(), Arc::new(FontData::from_blob(blob, face.index)));
    Some(face.path)
}

/// Read-only private mapping of a whole file. Pages are clean and file-backed, so only the pages
/// the font parser touches count in RSS, and they are shared with other processes using the font.
struct Mmap {
    ptr: *mut libc::c_void,
    len: usize,
}

// SAFETY: the mapping is read-only and never changes while it lives.
unsafe impl Send for Mmap {}
unsafe impl Sync for Mmap {}

impl Mmap {
    fn open(path: &std::path::Path) -> std::io::Result<Self> {
        let file = std::fs::File::open(path)?;
        let len = usize::try_from(file.metadata()?.len()).map_err(std::io::Error::other)?;
        if len == 0 {
            return Err(std::io::Error::other("empty file"));
        }
        // SAFETY: valid fd and length; the fd can be closed after mmap (dropping `file`).
        let ptr = unsafe {
            libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ, libc::MAP_PRIVATE, file.as_raw_fd(), 0)
        };
        if ptr == libc::MAP_FAILED {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Mmap { ptr, len })
    }
}

impl AsRef<[u8]> for Mmap {
    fn as_ref(&self) -> &[u8] {
        // SAFETY: `ptr` maps `len` readable bytes until drop.
        unsafe { std::slice::from_raw_parts(self.ptr.cast::<u8>(), self.len) }
    }
}

impl Drop for Mmap {
    fn drop(&mut self) {
        // SAFETY: `ptr`/`len` come from a successful mmap and are unmapped once.
        unsafe { libc::munmap(self.ptr, self.len) };
    }
}

/// Draw `cues` inside the `video` rectangle (not the whole window). Cues without `line:` stack
/// upwards from the bottom; cues with `line:` start at that percentage from the top and stack
/// downwards. Cues never overlap.
pub fn paint(painter: &egui::Painter, video: Rect, cues: &[&Cue]) {
    if cues.is_empty() || !video.is_positive() {
        return;
    }
    let size = video.height() * TEXT_SCALE;
    let pad = egui::vec2(size * 0.25, size * 0.08);
    // install_fonts not called (or not active yet): use the default font instead of panicking.
    let has_subs = painter.ctx().fonts(|f| f.definitions().families.contains_key(&FontFamily::Name(FAMILY.into())));
    let mut placed: Vec<Rect> = Vec::with_capacity(cues.len());
    for cue in cues {
        let galley = painter.layout_job(layout(cue, size, video.width() * MAX_WIDTH, has_subs));
        let r = place(video, cue, galley.rect.size() + 2.0 * pad, &placed);
        placed.push(r);
        let origin = r.min + pad - galley.rect.min.to_vec2();
        for row in &galley.rows {
            let (Some(first), Some(last)) = (row.glyphs.first(), row.glyphs.last()) else { continue };
            let min = origin + row.pos.to_vec2() + egui::vec2(first.logical_rect().min.x, 0.0);
            let max = origin + row.pos.to_vec2() + egui::vec2(last.logical_rect().max.x, row.size.y);
            painter.rect_filled(Rect::from_min_max(min, max).expand2(pad), 0.0, Color32::from_black_alpha(BOX_ALPHA));
        }
        painter.galley(origin, galley, Color32::WHITE);
    }
}

/// Build the text layout of one cue: one paragraph per cue line, `<i>` as italics, `<b>` as the
/// bold family. Text alignment inside the box follows `align:`.
fn layout(cue: &Cue, size: f32, max_width: f32, has_subs: bool) -> LayoutJob {
    let family = |bold: bool| match (has_subs, bold) {
        (false, _) => FontFamily::Proportional,
        (true, false) => FontFamily::Name(FAMILY.into()),
        (true, true) => FontFamily::Name(FAMILY_BOLD.into()),
    };
    let fmt = |italics: bool, bold: bool| TextFormat {
        font_id: FontId::new(size, family(bold)),
        color: Color32::WHITE,
        italics,
        ..Default::default()
    };
    let mut job = LayoutJob { halign: halign(cue), ..Default::default() };
    job.wrap.max_width = max_width;
    for (i, line) in cue.lines.iter().enumerate() {
        if i > 0 {
            job.append("\n", 0.0, fmt(false, false));
        }
        for s in line {
            job.append(&clean(&s.text), 0.0, fmt(s.italic, s.bold));
        }
    }
    job
}

/// Drop U+200E / U+200F (direction marks); U+00A0 becomes a plain space.
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\u{200e}' | '\u{200f}'))
        .map(|c| if c == '\u{a0}' { ' ' } else { c })
        .collect()
}

fn halign(cue: &Cue) -> Align {
    match cue.align.as_deref() {
        Some("start" | "left") => Align::LEFT,
        Some("end" | "right") => Align::RIGHT,
        _ => Align::Center,
    }
}

/// Box rectangle for a cue of box size `size`, moved so it does not overlap `placed`.
/// Horizontal: `position:` is the anchor (default 50 %, or 0 % / 100 % for start / end
/// alignment); `align:` picks the box edge on the anchor. The box stays inside the video.
fn place(video: Rect, cue: &Cue, size: egui::Vec2, placed: &[Rect]) -> Rect {
    let (anchor, default_pos) = match halign(cue) {
        Align::LEFT => (0.0, 0.0),
        Align::RIGHT => (1.0, 100.0),
        Align::Center => (0.5, 50.0),
    };
    let pos = cue.position.unwrap_or(default_pos).clamp(0.0, 100.0);
    let side = video.width() * SIDE_MARGIN;
    let x = video.left() + video.width() * pos / 100.0 - size.x * anchor;
    let x = x.min(video.right() - side - size.x).max(video.left() + side);
    let y = match cue.line {
        Some(l) => video.top() + video.height() * l.clamp(0.0, 100.0) / 100.0,
        None => video.bottom() - video.height() * BOTTOM_MARGIN - size.y,
    };
    let y = y.min(video.bottom() - size.y).max(video.top());
    let mut r = Rect::from_min_size(egui::pos2(x, y), size);
    // Each move clears one placed box; placed boxes never move, so this ends.
    for _ in 0..=placed.len() {
        let Some(o) = placed.iter().find(|o| o.intersects(r) && o.intersect(r).area() > 0.0) else { break };
        let dy = if cue.line.is_some() { o.bottom() - r.top() } else { o.top() - r.bottom() };
        r = r.translate(egui::vec2(0.0, dy));
    }
    // Stacking can push a box out of the video; keep it inside even if it then overlaps.
    let y = r.top().min(video.bottom() - size.y).max(video.top());
    Rect::from_min_size(egui::pos2(r.left(), y), size)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(line: Option<f32>, position: Option<f32>, align: Option<&str>) -> Cue {
        Cue { start: 0.0, end: 1.0, lines: vec![], line, position, align: align.map(str::to_string) }
    }

    fn video() -> Rect {
        Rect::from_min_size(egui::pos2(0.0, 100.0), egui::vec2(1000.0, 400.0))
    }

    const SIZE: egui::Vec2 = egui::vec2(200.0, 40.0);

    #[test]
    fn bottom_centered_by_default() {
        let r = place(video(), &cue(None, None, None), SIZE, &[]);
        assert_eq!(r.center().x, 500.0);
        assert_eq!(r.bottom(), 500.0 - 400.0 * BOTTOM_MARGIN);
    }

    #[test]
    fn line_sets_top() {
        let r = place(video(), &cue(Some(10.0), None, None), SIZE, &[]);
        assert_eq!(r.top(), 140.0);
    }

    #[test]
    fn position_and_align() {
        let l = place(video(), &cue(None, Some(10.0), Some("start")), SIZE, &[]);
        assert_eq!(l.left(), 100.0);
        let r = place(video(), &cue(None, Some(90.0), Some("end")), SIZE, &[]);
        assert_eq!(r.right(), 900.0);
        // Kept inside the video with the side margin.
        let e = place(video(), &cue(None, Some(100.0), None), SIZE, &[]);
        assert_eq!(e.right(), 1000.0 - 1000.0 * SIDE_MARGIN);
    }

    #[test]
    fn overlapping_cues_stack() {
        let c = cue(None, None, None);
        let a = place(video(), &c, SIZE, &[]);
        let b = place(video(), &c, SIZE, &[a]);
        assert_eq!(b.bottom(), a.top());
        let d = place(video(), &c, SIZE, &[a, b]);
        assert_eq!(d.bottom(), b.top());
        // Top cues stack downwards.
        let t = cue(Some(5.0), None, None);
        let t1 = place(video(), &t, SIZE, &[]);
        let t2 = place(video(), &t, SIZE, &[t1]);
        assert_eq!(t2.top(), t1.bottom());
    }

    #[test]
    fn many_bottom_cues_stay_inside_video() {
        let c = cue(None, None, None);
        let mut placed = Vec::new();
        for _ in 0..20 {
            let r = place(video(), &c, SIZE, &placed);
            placed.push(r);
        }
        for r in &placed {
            assert!(video().contains_rect(*r), "{r:?} outside {:?}", video());
        }
    }

    #[test]
    fn face_index_drops_instance_bits() {
        assert_eq!(face_index("0"), 0);
        assert_eq!(face_index("2\n"), 2);
        assert_eq!(face_index("65536"), 0);
        assert_eq!(face_index("131073"), 1);
        assert_eq!(face_index("x"), 0);
    }

    #[test]
    fn mmap_reads_file() {
        let path = std::env::current_exe().unwrap();
        let m = Mmap::open(&path).unwrap();
        assert_eq!(m.as_ref(), std::fs::read(&path).unwrap().as_slice());
    }

    #[test]
    fn clean_marks_and_nbsp() {
        assert_eq!(clean("\u{200e}a\u{a0}b\u{200f}"), "a b");
    }
}
