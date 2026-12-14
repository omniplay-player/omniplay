//! Playback screen (G5): video, subtitles, control bar, menus, shortcuts, fullscreen.
//!
//! `run` opens the window and drives an `engine::View`. It does not know where the content
//! comes from: the caller gives the subtitle sources and audio track names (`Config`).
//! G7 `nfview play` uses the same screen.
//!
//! Repaint: on a new frame (`View::tick` wait), on input, on a finished subtitle download,
//! and on the timers below (single click, control bar hide). Nothing else repaints, so a
//! paused player with no input does not repaint.
//! Log lines start with `[ui]` and give the time since start, the action, how it was
//! triggered (`via=`), and the latency where the action is delayed or asynchronous.

use crate::engine::View;
use crate::subs;
use crate::subs_render;
use crate::video_out::VideoOut;
use anyhow::{anyhow, Result};
use eframe::egui::{self, Align, Align2, Color32, CursorIcon, Event, FontId, Id, Key, Layout, Modifiers, Order, Pos2, Rect, Sense, Stroke, Vec2};
use eframe::egui_wgpu::{self, wgpu};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A single click on the video waits this long for a second click (double click =
/// fullscreen) before it toggles pause. Counted from the release of the first click.
const DOUBLE_CLICK: Duration = Duration::from_millis(180);
/// Fullscreen: the control bar and the cursor hide after the mouse is still this long.
const HIDE_AFTER: Duration = Duration::from_secs(3);
/// Volume step of the up and down keys, in percent.
const VOLUME_STEP: i32 = 10;
const BAR_HEIGHT: f32 = 64.0;
/// All subtitle tracks are downloaded in the background after this delay, so a later menu
/// switch is instant (they are small: Sintel about 2 KiB each).
const PREFETCH_AFTER: Duration = Duration::from_secs(3);
/// Neutral colours only (REQ-PLAY-115): dark grey bar, white text, light grey accent.
const BAR_BG: Color32 = Color32::from_rgba_premultiplied(20, 20, 20, 225);
const ACCENT: Color32 = Color32::from_gray(225);
const TRACK_BG: Color32 = Color32::from_gray(90);

/// Where a subtitle track is read from.
#[derive(Clone, Debug)]
pub enum SubSrc {
    Url(String),
    File(PathBuf),
}

/// One subtitle language in the subtitle menu.
#[derive(Clone, Debug)]
pub struct SubSource {
    pub lang: String,
    /// Forced narrative: shown even when subtitles are off.
    pub forced: bool,
    pub src: SubSrc,
}

pub struct Config {
    pub title: String,
    /// Subtitle menu entries, in menu order (after "關閉").
    pub subs: Vec<SubSource>,
    /// Language shown at start. When no regular track has it, subtitles start off (REQ-PLAY-052).
    pub sub_lang: String,
    /// Audio track names. G5 plays the first; switching is G6.
    pub audio: Vec<String>,
}

/// Open the playback window and run until it closes (window closed, `Q`, end of play).
/// The caller stops the engine afterwards.
pub fn run(view: View, cfg: Config) -> Result<()> {
    // Low power GPU: the CDM decodes on the CPU, the GPU only converts colour (G3-VIDEO: -17 MiB).
    let mut wgpu_options = egui_wgpu::WgpuConfiguration::default();
    if let egui_wgpu::WgpuSetup::CreateNew(c) = &mut wgpu_options.wgpu_setup {
        c.power_preference = wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::LowPower);
    }
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title(cfg.title.clone()).with_inner_size([1280.0, 720.0]),
        wgpu_options,
        ..Default::default()
    };
    let mut view = Some(view);
    let mut cfg = Some(cfg);
    eframe::run_native(
        "nfview",
        opts,
        Box::new(|cc| {
            let rs = cc.wgpu_render_state.as_ref().ok_or_else(|| anyhow!("wgpu backend not available"))?;
            let ai = rs.adapter.get_info();
            eprintln!("[ui] GPU: {} ({:?}, {:?})", ai.name, ai.device_type, ai.backend);
            // Subtitles and the Chinese menu labels need the CJK font (mapped, not read: G4-FONTMEM).
            subs_render::install_fonts(&cc.egui_ctx);
            set_style(&cc.egui_ctx);
            let view = view.take().expect("app created once");
            let ctx = cc.egui_ctx.clone();
            view.set_waker(move || ctx.request_repaint());
            Ok(Box::new(Player::new(view, VideoOut::new(rs), cfg.take().expect("app created once"), cc.egui_ctx.clone())))
        }),
    )
    .map_err(|e| anyhow!("eframe: {e}"))
}

fn set_style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0, Color32::BLACK);
    for (w, g) in [
        (&mut v.widgets.inactive, 55),
        (&mut v.widgets.hovered, 80),
        (&mut v.widgets.active, 105),
    ] {
        w.weak_bg_fill = Color32::from_gray(g);
        w.bg_fill = Color32::from_gray(g);
        w.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    }
    v.widgets.inactive.bg_fill = TRACK_BG;
    v.window_fill = Color32::from_gray(32);
    ctx.set_visuals(v);
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum MenuKind {
    Subs,
    Audio,
}

struct Menu {
    kind: MenuKind,
    /// Highlighted item (keyboard and mouse hover).
    hi: usize,
}

/// A parsed subtitle track.
type Loaded = Arc<subs::Track>;

struct Player {
    view: View,
    video: VideoOut,
    ctx: egui::Context,
    t0: Instant,
    title_audio: Vec<String>,
    subs: Vec<SubSource>,
    /// Selected regular track (None = off). The shown track follows when it is loaded.
    sel: Option<usize>,
    /// Shown regular track.
    shown: Option<(usize, Loaded)>,
    /// Last regular track that was on, for `C`.
    last_on: Option<usize>,
    cache: HashMap<usize, Loaded>,
    /// Tracks being downloaded, with the time they were requested.
    loading: HashMap<usize, Instant>,
    sub_tx: Sender<(usize, Result<subs::Track, String>)>,
    sub_rx: Receiver<(usize, Result<subs::Track, String>)>,
    /// Forced narrative track, shown while subtitles are off.
    forced: Option<usize>,
    /// Volume in percent, kept while muted.
    volume: i32,
    muted: bool,
    menu: Option<Menu>,
    /// Menu rectangle of the last pass (for click-outside).
    menu_rect: Option<Rect>,
    fullscreen: bool,
    /// Fullscreen change asked for: (when, target, via).
    fs_req: Option<(Instant, bool, &'static str)>,
    last_move: Instant,
    bar_shown: bool,
    /// Release time of a single click on the video, waiting for a possible second click.
    pending_click: Option<Instant>,
    /// The next click release on the video is part of a double click or closed a menu.
    swallow_click: bool,
    layout_log: bool,
    last_layout: String,
    clock_seen: bool,
}

impl Player {
    fn new(view: View, video: VideoOut, cfg: Config, ctx: egui::Context) -> Self {
        let (sub_tx, sub_rx) = mpsc::channel();
        let now = Instant::now();
        let mut p = Player {
            view,
            video,
            ctx,
            t0: now,
            title_audio: cfg.audio,
            subs: cfg.subs,
            sel: None,
            shown: None,
            last_on: None,
            cache: HashMap::new(),
            loading: HashMap::new(),
            sub_tx,
            sub_rx,
            forced: None,
            volume: 100,
            muted: false,
            menu: None,
            menu_rect: None,
            fullscreen: false,
            fs_req: None,
            last_move: now,
            bar_shown: true,
            pending_click: None,
            swallow_click: false,
            layout_log: std::env::var("NFVIEW_UI_LAYOUT").is_ok_and(|v| v == "1"),
            last_layout: String::new(),
            clock_seen: false,
        };
        let langs: Vec<&str> = p.subs.iter().map(|s| s.lang.as_str()).collect();
        eprintln!("[ui] subtitle menu: 關閉 {}", langs.join(" "));
        eprintln!("[ui] audio menu: {}", p.title_audio.join(" "));
        p.forced = p.subs.iter().position(|s| s.forced);
        if let Some(f) = p.forced {
            p.request(f);
        }
        // The last match wins, so a `--subs` file (added after the manifest tracks) is preferred.
        match p.subs.iter().rposition(|s| !s.forced && s.lang == cfg.sub_lang) {
            Some(i) => {
                eprintln!("[ui] subtitles: default {} found", cfg.sub_lang);
                p.select_sub(Some(i), "default");
            }
            None => eprintln!("[ui] subtitles: default {} not in the list; subtitles off", cfg.sub_lang),
        }
        p.prefetch();
        p
    }

    /// Download every subtitle track one after another in one background thread.
    fn prefetch(&self) {
        let list: Vec<(usize, SubSrc)> = self.subs.iter().enumerate().map(|(i, s)| (i, s.src.clone())).collect();
        let (tx, ctx) = (self.sub_tx.clone(), self.ctx.clone());
        let r = std::thread::Builder::new().name("subs-prefetch".into()).spawn(move || {
            std::thread::sleep(PREFETCH_AFTER);
            for (i, src) in list {
                let r = load_sub(&src).map_err(|e| format!("{e:#}"));
                if tx.send((i, r)).is_err() {
                    return; // window closed
                }
                ctx.request_repaint();
            }
        });
        if let Err(e) = r {
            eprintln!("[ui] subtitles: cannot start the prefetch thread: {e}");
        }
    }

    fn secs(&self, now: Instant) -> f64 {
        (now - self.t0).as_secs_f64()
    }

    // ---- actions ----

    fn toggle_pause(&mut self, via: &str, since: Instant) {
        let on = !self.view.is_paused();
        let pos = self.view.position().unwrap_or(0.0);
        self.view.pause(on);
        let now = Instant::now();
        eprintln!(
            "[ui] t={:.3} {} via={via} pos={pos:.3}s latency={:.1}ms",
            self.secs(now),
            if on { "pause" } else { "play" },
            (now - since).as_secs_f64() * 1000.0
        );
    }

    fn apply_volume(&mut self, via: &str) {
        let eff = if self.muted { 0 } else { self.volume };
        self.view.set_volume(eff as f32 / 100.0);
        eprintln!("[ui] t={:.3} volume={}% muted={} output={eff}% via={via}", self.secs(Instant::now()), self.volume, self.muted);
    }

    fn step_volume(&mut self, d: i32, via: &str) {
        self.muted = false;
        self.volume = (self.volume + d).clamp(0, 100);
        self.apply_volume(via);
    }

    fn toggle_mute(&mut self, via: &str) {
        self.muted = !self.muted;
        self.apply_volume(via);
    }

    fn toggle_fullscreen(&mut self, via: &'static str) {
        let target = !self.fullscreen;
        self.fs_req = Some((Instant::now(), target, via));
        self.ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(target));
    }

    /// Start a download of subtitle track `i` unless it is cached or already loading.
    fn request(&mut self, i: usize) {
        if self.cache.contains_key(&i) || self.loading.contains_key(&i) {
            return;
        }
        self.loading.insert(i, Instant::now());
        let (src, tx, ctx) = (self.subs[i].src.clone(), self.sub_tx.clone(), self.ctx.clone());
        let r = std::thread::Builder::new().name("subs-load".into()).spawn(move || {
            let r = load_sub(&src).map_err(|e| format!("{e:#}"));
            let _ = tx.send((i, r));
            ctx.request_repaint();
        });
        if let Err(e) = r {
            self.loading.remove(&i);
            eprintln!("[ui] subtitles: cannot start the download thread: {e}");
        }
    }

    /// Select a regular track (None = off). The old track stays on screen until the new one
    /// is loaded.
    fn select_sub(&mut self, i: Option<usize>, via: &str) {
        self.sel = i;
        let now = Instant::now();
        let name = i.map_or("關閉", |i| self.subs[i].lang.as_str()).to_string();
        eprintln!("[ui] t={:.3} subtitles={name} via={via}", self.secs(now));
        match i {
            None => self.shown = None,
            Some(i) => {
                self.last_on = Some(i);
                match self.cache.get(&i) {
                    Some(t) => {
                        self.shown = Some((i, t.clone()));
                        eprintln!("[ui] t={:.3} subtitles={name} shown (cached) latency=0.0ms", self.secs(now));
                    }
                    None => self.request(i),
                }
            }
        }
    }

    fn poll_subs(&mut self) {
        while let Ok((i, r)) = self.sub_rx.try_recv() {
            let asked = self.loading.remove(&i);
            let now = Instant::now();
            let lang = self.subs[i].lang.clone();
            match r {
                Ok(t) => {
                    if self.cache.contains_key(&i) {
                        continue; // loaded twice (prefetch and a request)
                    }
                    let t = Arc::new(t);
                    self.cache.insert(i, t.clone());
                    if self.sel == Some(i) {
                        self.shown = Some((i, t.clone()));
                        let ms = asked.map_or(0.0, |a| (now - a).as_secs_f64() * 1000.0);
                        eprintln!("[ui] t={:.3} subtitles={lang} shown cues={} latency={ms:.1}ms", self.secs(now), t.cues().len());
                    }
                }
                Err(e) => eprintln!("[ui] subtitles {lang}: load failed ({e}); keeping the previous track"),
            }
        }
    }

    fn toggle_subs(&mut self, via: &str) {
        if self.sel.is_some() {
            self.select_sub(None, via);
        } else {
            let i = self.last_on.or_else(|| self.subs.iter().position(|s| !s.forced));
            if let Some(i) = i {
                self.select_sub(Some(i), via);
            }
        }
    }

    fn menu_len(&self, kind: MenuKind) -> usize {
        match kind {
            MenuKind::Subs => self.subs.len() + 1,
            MenuKind::Audio => self.title_audio.len(),
        }
    }

    fn close_menu(&mut self, via: &str) {
        if let Some(m) = self.menu.take() {
            eprintln!("[ui] t={:.3} menu {:?} closed via={via}", self.secs(Instant::now()), m.kind);
        }
    }

    fn open_menu(&mut self, kind: MenuKind) {
        if self.menu.as_ref().is_some_and(|m| m.kind == kind) {
            self.close_menu("button");
            return;
        }
        eprintln!("[ui] t={:.3} menu {kind:?} open", self.secs(Instant::now()));
        let hi = match kind {
            MenuKind::Subs => self.sel.map_or(0, |i| i + 1),
            MenuKind::Audio => 0,
        };
        self.menu = Some(Menu { kind, hi });
    }

    fn menu_pick(&mut self, kind: MenuKind, item: usize, via: &str) {
        match kind {
            MenuKind::Subs => self.select_sub(item.checked_sub(1), via),
            MenuKind::Audio => {
                let name = self.title_audio.get(item).cloned().unwrap_or_default();
                eprintln!("[ui] t={:.3} audio={name} via={via} (current track; playback unchanged)", self.secs(Instant::now()));
            }
        }
        self.menu = None;
    }

    // ---- input ----

    /// Shortcuts (REQ-PLAY-070, 071). Keys are consumed before the widgets run, so a focused
    /// slider or button does not act on them a second time.
    fn keys(&mut self) {
        let pass_start = Instant::now();
        let pressed = |k: Key| self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let keys = [Key::Space, Key::K, Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight, Key::M, Key::F, Key::Escape, Key::C, Key::Q, Key::Enter];
        let hit: Vec<Key> = keys.into_iter().filter(|k| pressed(*k)).collect();
        for k in hit {
            if let Some(m) = &mut self.menu {
                // Menu open: arrows, space and enter only work the menu (REQ-PLAY-071).
                let n = match m.kind {
                    MenuKind::Subs => self.subs.len() + 1,
                    MenuKind::Audio => self.title_audio.len(),
                };
                match k {
                    Key::ArrowUp => {
                        m.hi = m.hi.saturating_sub(1);
                        continue;
                    }
                    Key::ArrowDown => {
                        m.hi = (m.hi + 1).min(n.saturating_sub(1));
                        continue;
                    }
                    Key::Space | Key::Enter => {
                        let (kind, hi) = (m.kind, m.hi);
                        self.menu_pick(kind, hi, "menu-key");
                        continue;
                    }
                    Key::ArrowLeft | Key::ArrowRight => continue,
                    Key::Escape if !self.fullscreen => {
                        self.close_menu("Esc");
                        continue;
                    }
                    _ => {}
                }
            }
            match k {
                Key::Space => self.toggle_pause("space", pass_start),
                Key::K => self.toggle_pause("K", pass_start),
                Key::ArrowUp => self.step_volume(VOLUME_STEP, "up"),
                Key::ArrowDown => self.step_volume(-VOLUME_STEP, "down"),
                Key::M => self.toggle_mute("M"),
                Key::F => self.toggle_fullscreen("F"),
                Key::Escape if self.fullscreen => self.toggle_fullscreen("Esc"),
                Key::C => self.toggle_subs("C"),
                Key::Q => {
                    eprintln!("[ui] t={:.3} quit via=Q", self.secs(Instant::now()));
                    self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                // Left and right (seek) are G6.
                _ => {}
            }
        }
    }

    /// Track the real fullscreen state and log each change with its latency.
    fn watch_fullscreen(&mut self, now: Instant) {
        let (fs, inner, outer) = self.ctx.input(|i| (i.viewport().fullscreen.unwrap_or(false), i.viewport().inner_rect, i.viewport().outer_rect));
        if fs == self.fullscreen {
            return;
        }
        self.fullscreen = fs;
        let (via, ms) = match self.fs_req.take() {
            Some((at, target, via)) if target == fs => (via, format!("{:.1}ms", (now - at).as_secs_f64() * 1000.0)),
            _ => ("window-manager", "n/a".to_string()),
        };
        let r = |r: Option<Rect>| r.map_or("?".into(), |r| format!("{}x{}+{}+{}", r.width(), r.height(), r.min.x, r.min.y));
        eprintln!("[ui] t={:.3} epoch={:.3} fullscreen={fs} via={via} latency={ms} inner={} outer={}", self.secs(now), epoch(), r(inner), r(outer));
        self.last_move = now;
    }

    // ---- drawing ----

    fn draw_bar(&mut self, ui: &mut egui::Ui, bar: Rect) {
        let painter = ui.painter().clone();
        painter.rect_filled(bar, 0.0, BAR_BG);
        // Absorb clicks on the empty bar so they do not reach the video.
        ui.interact(bar, Id::unique("bar-bg"), Sense::click());

        // Progress (display only; seeking is G6).
        let pos = self.view.position().unwrap_or(0.0);
        let dur = self.view.duration();
        let track = Rect::from_min_max(Pos2::new(bar.left() + 12.0, bar.top() + 8.0), Pos2::new(bar.right() - 12.0, bar.top() + 12.0));
        painter.rect_filled(track, 2.0, TRACK_BG);
        if let Some(d) = dur.filter(|d| *d > 0.0) {
            let f = (pos / d).clamp(0.0, 1.0) as f32;
            painter.rect_filled(Rect::from_min_max(track.min, Pos2::new(track.left() + track.width() * f, track.bottom())), 2.0, ACCENT);
        }

        let row = Rect::from_min_max(Pos2::new(bar.left() + 8.0, bar.top() + 20.0), Pos2::new(bar.right() - 8.0, bar.bottom() - 6.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(Layout::left_to_right(Align::Center)));
        let ui = &mut child;
        let btn = |ui: &mut egui::Ui, text: &str, w: f32| ui.add(egui::Button::new(egui::RichText::new(text).size(18.0)).min_size(Vec2::new(w, 30.0)));
        let mut rects: Vec<(&str, Rect)> = Vec::new();

        let paused = self.view.is_paused();
        let play = btn(ui, "", 40.0);
        icon(ui, play.rect, if paused { Icon::Play } else { Icon::Pause });
        rects.push(("play", play.rect));
        if play.clicked() {
            self.toggle_pause("button", Instant::now());
        }
        ui.add_space(8.0);
        let text = format!("{} / {}", fmt_time(pos), dur.map_or("--:--".into(), fmt_time));
        ui.label(egui::RichText::new(text).size(16.0).color(Color32::WHITE).monospace());

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let fs = btn(ui, if self.fullscreen { "視窗" } else { "全螢幕" }, 64.0);
            rects.push(("fullscreen", fs.rect));
            if fs.clicked() {
                self.toggle_fullscreen("button");
            }
            let audio = btn(ui, "音軌", 52.0);
            rects.push(("audio", audio.rect));
            if audio.clicked() {
                self.open_menu(MenuKind::Audio);
            }
            let sub_label = match self.sel {
                Some(i) => format!("字幕 {}", self.subs[i].lang),
                None => "字幕 關閉".into(),
            };
            // Fixed width, so the slider does not move when the language changes.
            let subs = btn(ui, &sub_label, 100.0);
            rects.push(("subs", subs.rect));
            if subs.clicked() {
                self.open_menu(MenuKind::Subs);
            }
            ui.add_space(8.0);
            ui.spacing_mut().slider_width = 110.0;
            let mut v = if self.muted { 0.0 } else { self.volume as f32 };
            let slider = ui.add(egui::Slider::new(&mut v, 0.0..=100.0).step_by(1.0).show_value(false).trailing_fill(true));
            rects.push(("volume", slider.rect));
            if slider.changed() {
                self.muted = false;
                self.volume = v.round() as i32;
                self.apply_volume("slider");
            }
            let mute = btn(ui, "", 40.0);
            icon(ui, mute.rect, if self.muted || self.volume == 0 { Icon::Muted } else { Icon::Speaker });
            rects.push(("mute", mute.rect));
            if mute.clicked() {
                self.toggle_mute("button");
            }
            if let Some(m) = &self.menu {
                let anchor = if m.kind == MenuKind::Subs { subs.rect } else { audio.rect };
                self.draw_menu(anchor);
            } else {
                self.menu_rect = None;
            }
        });

        if self.layout_log {
            let ppp = ui.ctx().pixels_per_point();
            let s: Vec<String> = rects.iter().map(|(n, r)| format!("{n}={:.0},{:.0}..{:.0},{:.0}", r.min.x, r.min.y, r.max.x, r.max.y)).collect();
            let line = format!("ppp={ppp} bar={:.0},{:.0}..{:.0},{:.0} {}", bar.min.x, bar.min.y, bar.max.x, bar.max.y, s.join(" "));
            if line != self.last_layout {
                eprintln!("[ui] layout {line}");
                self.last_layout = line;
            }
        }
    }

    fn draw_menu(&mut self, anchor: Rect) {
        let Some(m) = &self.menu else { return };
        let kind = m.kind;
        let mut hi = m.hi;
        let items: Vec<(String, bool)> = match kind {
            MenuKind::Subs => std::iter::once(("關閉".to_string(), self.sel.is_none()))
                .chain(self.subs.iter().enumerate().map(|(i, s)| {
                    let name = if s.forced { format!("{}（強制）", s.lang) } else { s.lang.clone() };
                    (name, self.sel == Some(i))
                }))
                .collect(),
            MenuKind::Audio => self.title_audio.iter().enumerate().map(|(i, a)| (a.clone(), i == 0)).collect(),
        };
        let mut picked = None;
        let resp = egui::Area::new(Id::unique("menu"))
            .order(Order::Foreground)
            .fixed_pos(anchor.left_top() - Vec2::new(0.0, 6.0))
            .pivot(Align2::LEFT_BOTTOM)
            .show(&self.ctx, |ui| {
                egui::Frame::new().fill(Color32::from_gray(32)).stroke(Stroke::new(1.0, Color32::from_gray(70))).corner_radius(4.0).inner_margin(4.0).show(ui, |ui| {
                    for (i, (name, cur)) in items.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(140.0, 28.0), Sense::click());
                        if resp.hovered() {
                            hi = i;
                        }
                        if i == hi {
                            ui.painter().rect_filled(r, 3.0, Color32::from_gray(70));
                        }
                        let mark = if *cur { "✓ " } else { "   " };
                        ui.painter().text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, format!("{mark}{name}"), FontId::proportional(16.0), Color32::WHITE);
                        if resp.clicked() {
                            picked = Some(i);
                        }
                    }
                });
            });
        self.menu_rect = Some(resp.response.rect);
        let n = self.menu_len(kind);
        if let Some(m) = &mut self.menu {
            m.hi = hi.min(n.saturating_sub(1));
        }
        if let Some(i) = picked {
            self.menu_pick(kind, i, "menu-click");
        }
    }

    fn draw_error(&self, ui: &egui::Ui, msg: &str) {
        let area = ui.max_rect();
        let galley = ui.painter().layout(msg.to_string(), FontId::proportional(22.0), Color32::WHITE, area.width() * 0.8);
        let rect = Rect::from_center_size(area.center(), galley.size() + Vec2::new(32.0, 24.0));
        ui.painter().rect_filled(rect, 8.0, Color32::from_black_alpha(200));
        ui.painter().galley(rect.min + Vec2::new(16.0, 12.0), galley, Color32::WHITE);
    }
}

impl eframe::App for Player {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 1.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let now = Instant::now();
        let t = self.view.tick();
        let paused_at_tick = self.view.is_paused();
        if let (Some(f), Some(rs)) = (&t.frame, frame.wgpu_render_state()) {
            if self.video.video_rect(Rect::ZERO).is_none() {
                eprintln!("[ui] t={:.3} epoch={:.3} first frame (control bar shown since the first pass)", self.secs(now), epoch());
            }
            self.video.upload(rs, f.width, f.height, &f.data);
        }
        if !self.clock_seen && self.view.position().is_some() {
            self.clock_seen = true;
            eprintln!("[ui] t={:.3} epoch={:.3} clock started (audio playing)", self.secs(now), epoch());
        }
        self.poll_subs();
        self.watch_fullscreen(now);
        if self.ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. }))) {
            self.last_move = now;
        }
        self.keys();

        let area = ui.max_rect();
        self.video.paint(ui);
        if let Some(msg) = self.view.error() {
            // Stopped on an error: keep the window open with the message (REQ-PLAY-083).
            self.draw_error(ui, &msg);
            return;
        }
        let vrect = self.video.video_rect(area);
        if let (Some(vr), Some(pos)) = (vrect, self.view.position()) {
            let mut cues: Vec<&subs::Cue> = Vec::new();
            let regular = self.shown.as_ref().map(|(_, t)| t.clone());
            let forced = if self.sel.is_none() { self.forced.and_then(|f| self.cache.get(&f).cloned()) } else { None };
            if let Some(t) = &regular {
                cues.extend(t.at(pos));
            }
            if let Some(t) = &forced {
                cues.extend(t.at(pos));
            }
            subs_render::paint(ui.painter(), vr, &cues);
        }

        // Control bar: always in a window; in fullscreen hidden after HIDE_AFTER without
        // mouse movement, unless paused or a menu is open (REQ-PLAY-043).
        let idle = now - self.last_move;
        let show_bar = !self.fullscreen || self.view.is_paused() || self.menu.is_some() || idle < HIDE_AFTER;
        if show_bar != self.bar_shown {
            self.bar_shown = show_bar;
            let what = if show_bar { "shown" } else { "hidden" };
            eprintln!("[ui] t={:.3} epoch={:.3} bar {what} (idle {:.0}ms)", self.secs(now), epoch(), idle.as_secs_f64() * 1000.0);
        }
        if !show_bar {
            self.ctx.set_cursor_icon(CursorIcon::None);
        }
        let bar = Rect::from_min_max(Pos2::new(area.left(), area.bottom() - BAR_HEIGHT), area.max);

        // Video area: single click = pause (after the double-click wait), double click = fullscreen.
        let video_resp = ui.interact(area, Id::unique("video"), Sense::click());
        let pressed = self.ctx.input(|i| i.pointer.primary_pressed());
        let press_pos = self.ctx.input(|i| i.pointer.interact_pos());
        if pressed && video_resp.hovered() {
            let in_bar = show_bar && press_pos.is_some_and(|p| bar.contains(p));
            let in_menu = press_pos.is_some_and(|p| self.menu_rect.is_some_and(|r| r.contains(p)));
            if self.menu.is_some() && !in_bar && !in_menu {
                self.close_menu("click-outside");
                self.swallow_click = true;
            } else if !in_bar && self.pending_click.is_some_and(|c| now - c < DOUBLE_CLICK) {
                self.pending_click = None;
                self.swallow_click = true;
                self.toggle_fullscreen("double-click");
            }
        }
        if video_resp.clicked() {
            if self.swallow_click {
                self.swallow_click = false;
            } else {
                self.pending_click = Some(now);
            }
        }
        if let Some(c) = self.pending_click
            && now - c >= DOUBLE_CLICK
        {
            self.pending_click = None;
            self.toggle_pause("click", c);
        }

        if show_bar {
            self.draw_bar(ui, bar);
        }

        // Repaint plan.
        let Some(mut wait) = t.wait else {
            eprintln!("[ui] t={:.3} playback over; closing", self.secs(now));
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        };
        if self.view.is_paused() != paused_at_tick {
            // Paused or resumed after the tick: its wait no longer holds (resume after a
            // pause would otherwise wait for the paused-state timeout).
            wait = Duration::ZERO;
        }
        if let Some(c) = self.pending_click {
            wait = wait.min((c + DOUBLE_CLICK).saturating_duration_since(now));
        }
        if self.fullscreen && show_bar && !self.view.is_paused() && self.menu.is_none() {
            wait = wait.min(HIDE_AFTER.saturating_sub(idle) + Duration::from_millis(5));
        }
        self.ctx.request_repaint_after(wait);
    }
}

#[derive(Clone, Copy)]
enum Icon {
    Play,
    Pause,
    Speaker,
    Muted,
}

/// Draw a button icon with shapes (the default fonts have no media symbols).
fn icon(ui: &egui::Ui, r: Rect, which: Icon) {
    let p = ui.painter();
    let c = r.center();
    let col = Color32::WHITE;
    let pt = |x: f32, y: f32| Pos2::new(c.x + x, c.y + y);
    match which {
        Icon::Play => {
            p.add(egui::Shape::convex_polygon(vec![pt(-5.0, -8.0), pt(8.0, 0.0), pt(-5.0, 8.0)], col, Stroke::NONE));
        }
        Icon::Pause => {
            p.rect_filled(Rect::from_min_max(pt(-7.0, -8.0), pt(-2.0, 8.0)), 1.0, col);
            p.rect_filled(Rect::from_min_max(pt(2.0, -8.0), pt(7.0, 8.0)), 1.0, col);
        }
        Icon::Speaker | Icon::Muted => {
            p.add(egui::Shape::convex_polygon(vec![pt(-9.0, -3.0), pt(-5.0, -3.0), pt(0.0, -8.0), pt(0.0, 8.0), pt(-5.0, 3.0), pt(-9.0, 3.0)], col, Stroke::NONE));
            let s = Stroke::new(1.8, col);
            if matches!(which, Icon::Muted) {
                p.line_segment([pt(3.0, -4.0), pt(10.0, 4.0)], s);
                p.line_segment([pt(3.0, 4.0), pt(10.0, -4.0)], s);
            } else {
                p.line_segment([pt(3.0, -3.0), pt(3.0, 3.0)], s);
                p.line_segment([pt(6.5, -6.0), pt(6.5, 6.0)], s);
                p.line_segment([pt(10.0, -8.0), pt(10.0, 8.0)], s);
            }
        }
    }
}

fn load_sub(src: &SubSrc) -> Result<subs::Track> {
    let text = match src {
        SubSrc::Url(u) => ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(10))
            .timeout_read(Duration::from_secs(10))
            .build()
            .get(u)
            .call()?
            .into_string()?,
        SubSrc::File(p) => std::fs::read_to_string(p).map_err(|e| anyhow!("read {}: {e}", p.display()))?,
    };
    subs::parse(&text)
}

/// Wall clock in Unix seconds, to line up log lines with an outside test driver.
fn epoch() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

/// `m:ss`, or `h:mm:ss` from one hour.
fn fmt_time(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_format() {
        assert_eq!(fmt_time(0.0), "0:00");
        assert_eq!(fmt_time(59.9), "0:59");
        assert_eq!(fmt_time(888.05), "14:48");
        assert_eq!(fmt_time(3725.0), "1:02:05");
        assert_eq!(fmt_time(-1.0), "0:00");
    }
}
