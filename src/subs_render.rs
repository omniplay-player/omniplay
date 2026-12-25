//! Subtitle drawing with egui: CJK font loading, styled spans, cue positioning (G4). Owner: task G4-RENDER.
//!
//! Call `install_fonts` once at startup, then `paint` each UI pass with the cues from
//! `subs::Track::at` and the rectangle the video is drawn in.
//! Style: text height 5 % of the video height, white text. Black box per row with an opacity
//! from `--sub-bg-opacity` / `OMNIPLAY_SUB_BG_OPACITY` (REQ-PLAY-056, default 0: no box). Below
//! 50 % each row also gets one drop shadow (one more text draw). No outline (an outline draws
//! the text many times and costs CPU).

use crate::subs::Cue;
use crate::theme::subs::{box_bg, SHADOW};
use eframe::egui::{
    self,
    text::{LayoutJob, TextFormat},
    Align, Color32, FontData, FontDefinitions, FontFamily, FontId, Rect,
};
use eframe::egui::epaint::text::{FallbackRequest, FontProvider};
use egui_system_font_provider::SystemFontProvider;
#[cfg(unix)]
use std::os::fd::AsRawFd;
use std::path::PathBuf;
#[cfg(unix)]
use std::process::Command;
use std::sync::Arc;

/// Font family for regular and italic subtitle text.
pub const FAMILY: &str = "subs";
/// Font family for `<b>` text. Same as `FAMILY` when no bold face is found.
pub const FAMILY_BOLD: &str = "subs-bold";

/// Set to `1` to act as if no CJK font is installed (test of the fallback path).
const NO_CJK_ENV: &str = "NFVIEW_NO_CJK_FONT";
/// fontconfig patterns, tried in order.
#[cfg(unix)]
const PATTERNS: [&str; 2] = ["Noto Sans CJK TC", "Noto Sans CJK"];
/// Where the font was looked for, for the warning line.
#[cfg(unix)]
fn searched() -> String {
    format!("fc-match '{}'", PATTERNS[0])
}
#[cfg(windows)]
fn searched() -> String {
    format!("{} msjh.ttc mingliu.ttc msyh.ttc", crate::platform::windows::fonts_dir(&|k| std::env::var_os(k)).display())
}

/// Text height as a fraction of the video height.
const TEXT_SCALE: f32 = 0.05;
/// Gap between the video bottom and the last row of a bottom cue, as a fraction of the video height.
const BOTTOM_MARGIN: f32 = 0.05;
/// Minimum gap between a cue box and the left or right video edge, as a fraction of the video width.
const SIDE_MARGIN: f32 = 0.02;
/// Text wraps at this fraction of the video width.
const MAX_WIDTH: f32 = 0.9;
/// Set to `1` to log the row box rectangles (in points) when they change (test measurement).
const BOX_LOG_ENV: &str = "NFVIEW_SUB_BOX_LOG";
/// Below this box opacity (percent) each row gets a drop shadow.
const SHADOW_BELOW: u8 = 50;
/// Shadow offset (right and down) as a fraction of the text height; at least 1 pixel.
const SHADOW_OFFSET: f32 = 0.06;

/// Which fonts `install_fonts` installed.
#[derive(Debug, Clone, PartialEq)]
pub enum FontStatus {
    /// A CJK face was found. `bold` is `None` when only the regular face exists.
    Cjk { regular: PathBuf, bold: Option<PathBuf> },
    /// No CJK font: egui's default fonts are used. CJK text shows in another system font, or as
    /// boxes when there is none.
    Fallback,
}

/// A font face found by fontconfig: file and face index inside a `.ttc`.
struct Face {
    path: PathBuf,
    index: u32,
}

/// Install the subtitle font families (`FAMILY`, `FAMILY_BOLD`) and add the CJK face as the
/// last fallback of the proportional family, so other UI text can show CJK too.
/// Characters that none of these fonts has (emoji, other scripts) use the installed system font
/// that has them, once the system font list is read (`add_when_ready`, DEF-YT-TITLE-GLYPH).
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
    #[cfg(windows)]
    if regular.is_some() {
        add_fallbacks(&mut defs);
    }
    ctx.set_fonts(defs);
    if !disabled {
        add_when_ready(ctx, system_fonts);
    }

    match regular {
        Some(regular) => FontStatus::Cjk { regular, bold },
        None => {
            eprintln!("warning: no CJK font found ({}); subtitles use the default font, CJK text may show as boxes", searched());
            FontStatus::Fallback
        }
    }
}

/// Run `load` in a thread, then add its fonts to `ctx`. Until then a character without a glyph
/// shows as a box and nothing waits; egui lays the text out again when the fonts are added.
fn add_when_ready(ctx: &egui::Context, load: impl FnOnce() -> Arc<dyn FontProvider> + Send + 'static) {
    let ctx = ctx.clone();
    let run = move || ctx.add_font_provider(load());
    if let Err(e) = std::thread::Builder::new().name("system-fonts".into()).spawn(run) {
        eprintln!("warning: no system font fallback ({e})");
    }
}

/// The system fonts, with their list read. `SystemFontProvider` reads the list in a thread of
/// its own and a lookup waits for it, so do 1 lookup here, not in the UI thread.
fn system_fonts() -> Arc<dyn FontProvider> {
    let fonts = SystemFontProvider::new();
    fonts.font_for(&FallbackRequest { cluster: "\u{1F4A5}", family: &FontFamily::Proportional });
    Arc::new(fonts)
}

/// Windows: the system CJK font has no Hangul and few symbols, so add the fonts of
/// `platform::windows::fallback_fonts` last in every family that has it.
#[cfg(windows)]
fn add_fallbacks(defs: &mut FontDefinitions) {
    let dir = crate::platform::windows::fonts_dir(&|k| std::env::var_os(k));
    for (i, path) in crate::platform::windows::fallback_fonts(&dir).into_iter().enumerate() {
        let name = format!("subs-fallback-{i}");
        if load(defs, &name, Face { path, index: 0 }).is_none() {
            continue;
        }
        for family in [FontFamily::Name(FAMILY.into()), FontFamily::Name(FAMILY_BOLD.into()), FontFamily::Proportional] {
            defs.families.entry(family).or_default().push(name.clone());
        }
    }
}

/// Windows: the system CJK font from `%WINDIR%\Fonts` (`platform::windows::cjk_font`).
#[cfg(windows)]
fn find_face(bold: bool) -> Option<Face> {
    let dir = crate::platform::windows::fonts_dir(&|k| std::env::var_os(k));
    crate::platform::windows::cjk_font(&dir, bold).map(|(path, index)| Face { path, index })
}

/// Ask fontconfig for a Noto Sans CJK face. fc-match always returns some font, so the result is
/// accepted only when its family is a CJK one (and, for bold, its style is Bold).
#[cfg(unix)]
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
#[cfg(unix)]
fn face_index(s: &str) -> u32 {
    s.trim().parse::<u32>().unwrap_or(0) & 0xFFFF
}

/// Map the font file into `defs` under `name`. Falls back to reading it into memory when mmap
/// fails, and on Windows (no mmap there, REQ-XPL-030). Returns its path, or `None` when it
/// cannot be read.
fn load(defs: &mut FontDefinitions, name: &str, face: Face) -> Option<PathBuf> {
    #[cfg(unix)]
    let blob: Arc<dyn AsRef<[u8]> + Send + Sync> = match Mmap::open(&face.path) {
        Ok(m) => Arc::new(m),
        Err(e) => {
            eprintln!("warning: mmap {} failed ({e}); reading it into memory", face.path.display());
            Arc::new(std::fs::read(&face.path).ok()?)
        }
    };
    #[cfg(not(unix))]
    let blob: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(std::fs::read(&face.path).ok()?);
    defs.font_data.insert(name.to_string(), Arc::new(FontData::from_blob(blob, face.index)));
    Some(face.path)
}

/// Read-only private mapping of a whole file. Pages are clean and file-backed, so only the pages
/// the font parser touches count in RSS, and they are shared with other processes using the font.
#[cfg(unix)]
struct Mmap {
    ptr: *mut libc::c_void,
    len: usize,
}

// SAFETY: the mapping is read-only and never changes while it lives.
#[cfg(unix)]
unsafe impl Send for Mmap {}
#[cfg(unix)]
unsafe impl Sync for Mmap {}

#[cfg(unix)]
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

#[cfg(unix)]
impl AsRef<[u8]> for Mmap {
    fn as_ref(&self) -> &[u8] {
        // SAFETY: `ptr` maps `len` readable bytes until drop.
        unsafe { std::slice::from_raw_parts(self.ptr.cast::<u8>(), self.len) }
    }
}

#[cfg(unix)]
impl Drop for Mmap {
    fn drop(&mut self) {
        // SAFETY: `ptr`/`len` come from a successful mmap and are unmapped once.
        unsafe { libc::munmap(self.ptr, self.len) };
    }
}

/// A box opacity value: an integer from 0 to 100 (spaces around it allowed).
pub fn parse_opacity(s: &str) -> Option<u8> {
    s.trim().parse::<u8>().ok().filter(|v| *v <= 100)
}

/// Box opacity from the `--sub-bg-opacity` value `cli`, else from `env` (variable name and
/// value, empty value = not set), else 0. A bad value of the one used gives 0 and a warning.
pub fn resolve_opacity(cli: Option<&str>, env: Option<(&str, &str)>) -> (u8, Option<String>) {
    let (name, v) = match (cli, env.filter(|(_, e)| !e.is_empty())) {
        (Some(c), _) => ("--sub-bg-opacity", c),
        (None, Some(e)) => e,
        (None, None) => return (0, None),
    };
    match parse_opacity(v) {
        Some(o) => (o, None),
        None => (0, Some(format!("warning: {name} {v:?} is not an integer from 0 to 100; the subtitle box opacity is 0"))),
    }
}

/// `resolve_opacity` with the environment (`OMNIPLAY_SUB_BG_OPACITY`, else the old
/// `NFVIEW_SUB_BG_OPACITY`, see `userenv`); prints the warning on stderr.
pub fn bg_opacity(cli: Option<&str>) -> u8 {
    let env = crate::userenv::lookup(crate::userenv::SUB_BG_OPACITY);
    let (o, warn) = resolve_opacity(cli, env.as_ref().map(|(k, v)| (k.as_str(), v.as_str())));
    if let Some(w) = warn {
        eprintln!("{w}");
    }
    o
}

/// Alpha (0 to 255) of a box opacity in percent.
fn box_alpha(opacity: u8) -> u8 {
    ((u32::from(opacity.min(100)) * 255 + 50) / 100) as u8
}

/// Draw `cues` with the box opacity of `OMNIPLAY_SUB_BG_OPACITY` (read once). For commands
/// without `--sub-bg-opacity` (test-subs-render).
pub fn paint(painter: &egui::Painter, video: Rect, cues: &[&Cue]) {
    static ENV: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    paint_with(painter, video, cues, *ENV.get_or_init(|| bg_opacity(None)));
}

/// Draw `cues` inside the `video` rectangle (not the whole window). Cues without `line:` stack
/// upwards from the bottom; cues with `line:` start at that percentage from the top and stack
/// downwards. Cues never overlap. `opacity`: row box opacity in percent (0: no box).
pub fn paint_with(painter: &egui::Painter, video: Rect, cues: &[&Cue], opacity: u8) {
    if cues.is_empty() || !video.is_positive() {
        return;
    }
    let size = video.height() * TEXT_SCALE;
    let pad = egui::vec2(size * 0.25, size * 0.08);
    let alpha = box_alpha(opacity);
    let shadow = (opacity < SHADOW_BELOW).then(|| {
        let px = 1.0 / painter.ctx().pixels_per_point();
        let d = (size * SHADOW_OFFSET).max(px);
        egui::vec2(d, d)
    });
    let mut boxes: Vec<Rect> = Vec::new();
    // install_fonts not called (or not active yet): use the default font instead of panicking.
    let has_subs = painter.ctx().fonts(|f| f.definitions().families.contains_key(&FontFamily::Name(FAMILY.into())));
    let mut placed: Vec<Rect> = Vec::with_capacity(cues.len());
    for cue in cues {
        let galley = painter.layout_job(layout(cue, size, video.width() * MAX_WIDTH, has_subs));
        let r = place(video, cue, galley.rect.size() + 2.0 * pad, &placed);
        placed.push(r);
        let origin = r.min + pad - galley.rect.min.to_vec2();
        let mut prev: Option<Rect> = None;
        for row in &galley.rows {
            let (Some(first), Some(last)) = (row.glyphs.first(), row.glyphs.last()) else { continue };
            let min = origin + row.pos.to_vec2() + egui::vec2(first.logical_rect().min.x, 0.0);
            let max = origin + row.pos.to_vec2() + egui::vec2(last.logical_rect().max.x, row.size.y);
            let mut b = Rect::from_min_max(min, max).expand2(pad);
            // The padding of two rows of one cue overlaps; a part drawn twice would be darker.
            if let Some(p) = prev.filter(|p| b.min.y < p.max.y) {
                b.min.y = p.max.y;
            }
            prev = Some(b);
            if alpha > 0 {
                painter.rect_filled(b, 0.0, box_bg(alpha));
            }
            boxes.push(b);
        }
        if let Some(d) = shadow {
            painter.galley_with_override_text_color(origin + d, galley.clone(), SHADOW);
        }
        painter.galley(origin, galley, Color32::WHITE);
    }
    log_boxes(painter.ctx().pixels_per_point(), &boxes);
}

/// With `NFVIEW_SUB_BOX_LOG=1`: one log line each time the row boxes change, for the
/// subtitle box measurement (REQ-PLAY-056). Rectangles in points: `x0,y0,x1,y1`, rows `;`-separated.
fn log_boxes(ppp: f32, boxes: &[Rect]) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    static LAST: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
    if !*ON.get_or_init(|| std::env::var_os(BOX_LOG_ENV).is_some_and(|v| v == "1")) {
        return;
    }
    let s = boxes.iter().map(|r| format!("{:.2},{:.2},{:.2},{:.2}", r.min.x, r.min.y, r.max.x, r.max.y)).collect::<Vec<_>>().join(";");
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if *last != s {
        eprintln!("[subs] boxes ppp={ppp:.3} {s}");
        *last = s;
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
    use std::time::{Duration, Instant};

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

    /// X1-WIN-UI-FAKE: what Noto Sans CJK shows on Linux has a glyph on Windows too.
    /// Not checked where the system has no such font files.
    #[cfg(windows)]
    #[test]
    fn windows_fonts_cover_hangul_and_symbols() {
        let dir = crate::platform::windows::fonts_dir(&|k| std::env::var_os(k));
        if crate::platform::windows::cjk_font(&dir, false).is_none() || crate::platform::windows::fallback_fonts(&dir).len() < 2 {
            eprintln!("skipped: fonts missing in {}", dir.display());
            return;
        }
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut out = ctx.run_ui(Default::default(), |_| {});
        // No renderer takes the font atlas here.
        out.textures_delta.clear();
        for family in [FontFamily::Proportional, FontFamily::Name(FAMILY.into()), FontFamily::Name(FAMILY_BOLD.into())] {
            let id = FontId::new(20.0, family);
            for c in "繁简あア駅한국어♪♫✓✔▶".chars() {
                assert!(ctx.fonts_mut(|f| f.has_glyph(&id, c)), "{c} in {id:?}");
            }
        }
    }

    /// 1 pass that lays out `text`: the time it took and whether each character has a glyph.
    fn lay_out(ctx: &egui::Context, text: &str) -> (Duration, bool) {
        let id = FontId::proportional(20.0);
        let t = Instant::now();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            ui.label(egui::RichText::new(text).font(id.clone()));
        });
        // No renderer takes the font atlas here.
        out.textures_delta.clear();
        (t.elapsed(), text.chars().all(|c| ctx.fonts_mut(|f| f.has_glyph(&id, c))))
    }

    /// Passes until each character of `text` has a glyph, at most 30 s.
    fn wait_for_glyphs(ctx: &egui::Context, text: &str) -> bool {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(30) {
            if lay_out(ctx, text).1 {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    /// DEF-YT-TITLE-GLYPH: a title with U+1F4A5 has a glyph for each character.
    /// Not checked where the system has no font with that character.
    #[cfg(unix)]
    #[test]
    fn title_emoji_has_glyph() {
        let out = Command::new("fc-list").args([":charset=1f4a5", "file"]).output();
        if !out.is_ok_and(|o| o.status.success() && !o.stdout.is_empty()) {
            eprintln!("skipped: no system font has U+1F4A5");
            return;
        }
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let title = "Test Colors\u{1F4A5}Sample 4K - Video";
        assert!(wait_for_glyphs(&ctx, title));
        for family in [FontFamily::Name(FAMILY.into()), FontFamily::Name(FAMILY_BOLD.into())] {
            let id = FontId::new(20.0, family);
            for c in title.chars() {
                assert!(ctx.fonts_mut(|f| f.has_glyph(&id, c)), "{c:?} in {id:?}");
            }
        }
    }

    /// The layout does not wait for the font list, and the same text gets its glyph (and is
    /// laid out again) when the list is there. The late font is `Hack`, with a character that the
    /// proportional fonts of egui lack.
    #[test]
    fn layout_does_not_wait_for_system_fonts() {
        const TEXT: &str = "a\u{256C}b";
        let width = |ctx: &egui::Context| ctx.fonts_mut(|f| f.layout_no_wrap(TEXT.into(), FontId::proportional(20.0), Color32::WHITE).size().x);
        let ctx = egui::Context::default();
        let (release, wait) = std::sync::mpsc::channel::<()>();
        add_when_ready(&ctx, move || {
            wait.recv().unwrap();
            Arc::new(|_: &FallbackRequest<'_>| {
                let data = FontData::clone(&FontDefinitions::default().font_data["Hack"]);
                Some(egui::epaint::text::FontInsert::new("late", data, Vec::new()))
            })
        });
        // The list is held back until `release`: a layout that waits for it would never return.
        let (took, all) = lay_out(&ctx, TEXT);
        assert!(!all, "the character has a glyph before the late font");
        eprintln!("layout without the font list: {took:?}");
        let before = width(&ctx);
        release.send(()).unwrap();
        assert!(wait_for_glyphs(&ctx, TEXT));
        assert_ne!(width(&ctx), before, "the text was not laid out again");
    }

    #[cfg(unix)]
    #[test]
    fn face_index_drops_instance_bits() {
        assert_eq!(face_index("0"), 0);
        assert_eq!(face_index("2\n"), 2);
        assert_eq!(face_index("65536"), 0);
        assert_eq!(face_index("131073"), 1);
        assert_eq!(face_index("x"), 0);
    }

    #[cfg(unix)]
    #[test]
    fn mmap_reads_file() {
        let path = std::env::current_exe().unwrap();
        let m = Mmap::open(&path).unwrap();
        assert_eq!(m.as_ref(), std::fs::read(&path).unwrap().as_slice());
    }

    #[test]
    fn opacity_values() {
        assert_eq!(parse_opacity("0"), Some(0));
        assert_eq!(parse_opacity(" 60 "), Some(60));
        assert_eq!(parse_opacity("100"), Some(100));
        for bad in ["101", "150", "-1", "abc", "", "6.5", "60%", "256"] {
            assert_eq!(parse_opacity(bad), None, "{bad}");
        }
        assert_eq!(box_alpha(0), 0);
        assert_eq!(box_alpha(60), 153);
        assert_eq!(box_alpha(100), 255);
    }

    #[test]
    fn opacity_priority() {
        let e = |v| Some(("OMNIPLAY_SUB_BG_OPACITY", v));
        // Not set: 0, no warning.
        assert_eq!(resolve_opacity(None, None), (0, None));
        assert_eq!(resolve_opacity(None, e("")), (0, None));
        // Environment only.
        assert_eq!(resolve_opacity(None, e("60")), (60, None));
        // The command line wins over the environment.
        assert_eq!(resolve_opacity(Some("0"), e("60")), (0, None));
        assert_eq!(resolve_opacity(Some("60"), e("0")), (60, None));
        // A bad value of the one used: 0 and a warning (not the other value).
        for (cli, env) in [(Some("150"), None), (Some("abc"), None), (Some("abc"), e("60")), (None, e("150"))] {
            let (o, w) = resolve_opacity(cli, env);
            assert_eq!(o, 0, "{cli:?} {env:?}");
            assert!(w.is_some_and(|w| w.starts_with("warning: ")), "{cli:?} {env:?}");
        }
        // A bad environment value is not used when the command line is given.
        assert_eq!(resolve_opacity(Some("60"), e("abc")), (60, None));
    }

    #[test]
    fn clean_marks_and_nbsp() {
        assert_eq!(clean("\u{200e}a\u{a0}b\u{200f}"), "a b");
    }
}
