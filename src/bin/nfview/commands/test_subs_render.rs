//! test-subs-render <file|lang> [--at secs] [--from secs] [--secs n]: draw subtitles in a
//! 1280x720 window over a dark grey 1920:818 area that stands in for the video.
//!
//! Without `--at`, time runs on the monotonic clock from `--from` (default 0). The UI repaints
//! only when a cue starts or ends, and prints one line per change:
//! `t=<actual secs> cue=<start>-><end> diff=<actual - boundary, ms>`.
//! `--at` freezes time (for screenshots). `--secs` closes the window after that many seconds.

use anyhow::{anyhow, bail, Context, Result};
use eframe::egui;
use nfplay::{subs, subs_render, testcontent};
use regex::Regex;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Video aspect ratio of the stand-in area (Sintel 1080p is 1920x818).
const VIDEO_W: f32 = 1920.0;
const VIDEO_H: f32 = 818.0;

pub fn run(args: &[String]) -> Result<()> {
    let mut src = None;
    let (mut at, mut from, mut secs) = (None, 0.0, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut num = |name: &str| -> Result<f64> {
            let v: f64 =
                it.next().ok_or_else(|| anyhow!("{name} needs a value"))?.parse().with_context(|| format!("bad {name} value"))?;
            if !v.is_finite() {
                bail!("{name} must be a finite number, got {v}");
            }
            Ok(v)
        };
        match a.as_str() {
            "--at" => at = Some(num("--at")?),
            "--from" => from = num("--from")?,
            "--secs" => secs = Some(num("--secs")?),
            _ if src.is_none() => src = Some(a.clone()),
            _ => bail!("unexpected argument: {a}"),
        }
    }
    if secs.is_some_and(|s| s <= 0.0) {
        bail!("--secs must be > 0");
    }
    let Some(src) = src else { bail!("usage: nfview test-subs-render <file|lang> [--at secs] [--from secs] [--secs n]") };

    let text = if std::path::Path::new(&src).is_file() {
        std::fs::read_to_string(&src).with_context(|| format!("read {src}"))?
    } else {
        sintel_track(&src)?
    };
    let track = subs::parse(&text)?;
    println!("cues: {}", track.cues().len());
    let mut events: Vec<f64> = track.cues().iter().flat_map(|c| [c.start, c.end]).collect();
    events.sort_by(f64::total_cmp);
    events.dedup();

    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("nfview test-subs-render").with_inner_size([1280.0, 720.0]),
        ..Default::default()
    };
    eframe::run_native(
        "nfview",
        opts,
        Box::new(move |cc| {
            match subs_render::install_fonts(&cc.egui_ctx) {
                subs_render::FontStatus::Cjk { regular, bold } => {
                    eprintln!("font: {} bold: {}", regular.display(), bold.map_or("(regular)".into(), |b| b.display().to_string()));
                }
                subs_render::FontStatus::Fallback => eprintln!("font: egui default"),
            }
            Ok(Box::new(App { track: Arc::new(track), events, at, from, secs, t0: None, shown: None }))
        }),
    )
    .map_err(|e| anyhow!("eframe: {e}"))
}

struct App {
    track: Arc<subs::Track>,
    /// Sorted, unique cue start and end times.
    events: Vec<f64>,
    at: Option<f64>,
    from: f64,
    secs: Option<f64>,
    /// Monotonic time of the first UI pass (time `from`).
    t0: Option<Instant>,
    /// (start, end) of the cues shown now; None before the first pass.
    shown: Option<Vec<(f64, f64)>>,
}

impl App {
    /// Print one line when the visible cues change.
    fn report(&mut self, t: f64, cues: &[&subs::Cue]) {
        let now: Vec<(f64, f64)> = cues.iter().map(|c| (c.start, c.end)).collect();
        if self.shown.as_ref() == Some(&now) {
            return;
        }
        let first = self.shown.replace(now).is_none();
        if let Some(at) = self.at {
            let list: Vec<String> = cues.iter().map(|c| format!("{:.3}->{:.3}", c.start, c.end)).collect();
            println!("t={at:.3} cues=[{}]", list.join(" "));
            return;
        }
        // The boundary that caused the change: the latest event at or before t.
        let i = self.events.partition_point(|e| *e <= t);
        let Some(&b) = i.checked_sub(1).and_then(|i| self.events.get(i)) else { return };
        if first && b < self.from {
            return; // cues already on screen at --from: no boundary was crossed
        }
        let Some(c) = self.track.cues().iter().find(|c| c.start == b || c.end == b) else { return };
        println!("t={t:.3} cue={:.3}->{:.3} diff={:.1}", c.start, c.end, (t - b) * 1000.0);
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 1.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = Instant::now();
        let t0 = *self.t0.get_or_insert(now);
        let elapsed = (now - t0).as_secs_f64();
        let t = self.at.unwrap_or(self.from + elapsed);
        let track = self.track.clone();
        let cues = track.at(t);
        self.report(t, &cues);

        let area = ui.max_rect();
        let scale = (area.width() / VIDEO_W).min(area.height() / VIDEO_H);
        let video = egui::Rect::from_center_size(area.center(), egui::vec2(VIDEO_W * scale, VIDEO_H * scale));
        let painter = ui.painter();
        painter.rect_filled(video, 0.0, egui::Color32::from_gray(40));
        subs_render::paint(painter, video, &cues);

        let left = self.secs.map(|s| s - elapsed);
        if left.is_some_and(|l| l <= 0.0) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let next = match self.at {
            Some(_) => None,
            None => self.events.get(self.events.partition_point(|e| *e <= t)).map(|e| e - t),
        };
        let wait = match (next, left) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        if let Some(w) = wait {
            ctx.request_repaint_after(Duration::from_secs_f64(w.max(0.0)));
        }
    }
}

/// Download the Sintel WebVTT track for `lang` (same lookup as test-subs).
fn sintel_track(lang: &str) -> Result<String> {
    let mpd = ureq::get(testcontent::DASH_MPD).call()?.into_string()?;
    let set = Regex::new(r#"(?s)<AdaptationSet\b([^>]*)>(.*?)</AdaptationSet>"#).unwrap();
    let lang_re = Regex::new(r#"\blang="([^"]+)""#).unwrap();
    let base = Regex::new(r"<BaseURL>([^<]+)</BaseURL>").unwrap();
    let file = set
        .captures_iter(&mpd)
        .filter(|c| c[1].contains(r#"contentType="text""#))
        .find(|c| lang_re.captures(&c[1]).is_some_and(|l| &l[1] == lang))
        .and_then(|c| Some(base.captures(&c[2])?[1].trim().to_string()))
        .ok_or_else(|| anyhow!("not a file and no Sintel subtitle track for language: {lang}"))?;
    Ok(ureq::get(&format!("{}{file}", testcontent::BASE)).call()?.into_string()?)
}
