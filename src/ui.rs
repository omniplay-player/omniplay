//! Playback screen (G5, G6): video, subtitles, control bar, menus, shortcuts, fullscreen,
//! seek (progress bar, left and right keys), audio track switch, end of play, network error.
//!
//! `run` opens the window and drives an `engine::View`. It does not know where the content
//! comes from: the caller gives the subtitle sources and audio track names (`Config`).
//! G7 `nfview play` uses the same screen.
//! `Player` is the screen itself; `run` puts it in its own window. `nfview browse` (B3-PLAY)
//! puts it in the browse window (YouTube: in the play overlay on the browse page, `set_windowed`)
//! instead (`Player::new(.., embedded = true)`): there `Esc` (not in fullscreen) and `Q` go back to the browse page, and the end of play closes only
//! the player (`PlayerState::Closed`). The caller stops the engine in both cases.
//! The control bar is in `player_bar.rs`, the audio and subtitle menus in `player_menu.rs`
//! (TD-UI-PLAYER-SPLIT); both add methods to `Player`.
//!
//! Repaint: on a new frame (`View::tick` wait), on input, on a finished subtitle download,
//! and on the timers below (single click, control bar hide). Nothing else repaints, so a
//! paused player with no input does not repaint.
//! Log lines start with `[ui]` and give the time since start, the action, how it was
//! triggered (`via=`), and the latency where the action is delayed or asynchronous.

use crate::browse::{key_arg, Starter};
use crate::engine::{Engine, Stopper, View};
pub use crate::player_bar::BarTitle;
use crate::player_bar::{back_rect, bar_rect, fmt_time, ACCENT, SLIDER_RAIL};
use crate::player_menu::{Menu, MenuKind};
use crate::playreport::{PlayReport, Snapshot};
use crate::subs;
use crate::subs_render;
use crate::theme::player::{
    E123_BG, E123_BUTTON, E123_GAP, E123_PAD, FONT_E123, FONT_E123_BUTTON, FONT_MESSAGE, FONT_NOTICE, FONT_POST_PLAY, FONT_WAIT, MESSAGE_BG, NOTICE_BG, POST_PLAY_ARROW, POST_PLAY_BG, POST_PLAY_HEIGHT, POST_PLAY_HOVER, POST_PLAY_MARGIN, POST_PLAY_PAD, RADIUS_E123, RADIUS_MESSAGE, RADIUS_NOTICE, RADIUS_POST_PLAY, RADIUS_WAIT, SUB_BAR_GAP, WAIT_BG, WIDGET_ACTIVE_BG, WIDGET_HOVERED_BG, WIDGET_INACTIVE_BG, WINDOW_FILL,
};
use crate::media::Media;
use crate::video_out::VideoOut;
use crate::youtube_catalog::Chapter;
use anyhow::{anyhow, Result};
use eframe::egui::{self, Color32, Event, FontId, Id, Key, LayerId, Modifiers, Pos2, Rect, Sense, Stroke, Vec2};
use eframe::egui::emath::TSTransform;
use eframe::egui::layers::ShapeIdx;
use eframe::egui_wgpu::{self, wgpu};
use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A single click on the video waits this long for a second click (double click =
/// fullscreen) before it toggles pause. Counted from the release of the first click.
const DOUBLE_CLICK: Duration = Duration::from_millis(180);
/// After a fullscreen change, `geometry` lines log the window rectangles this long.
const GEOMETRY_LOG: Duration = Duration::from_secs(3);
/// X11: the window counts as placed after the exit from fullscreen when its rectangle has not
/// changed for this long (see `watch_geometry`).
const SETTLE: Duration = Duration::from_millis(250);
/// A volume or mute change is saved once no other change came for this long (REQ-PLAY-034).
const VOLUME_SAVE_AFTER: Duration = Duration::from_millis(500);
/// Message on the video while the engine is paused on a network error (REQ-PLAY-082).
const NET_MSG: &str = "網路中斷，按播放鍵重試";
/// The default subtitle track's menu neighbours are downloaded in the background after this
/// delay, so a switch up or down is instant. Other tracks load when they are picked.
const PREFETCH_AFTER: Duration = Duration::from_secs(3);
/// Most subtitle tracks kept in memory; the least recently used goes first (G7-SUBS).
const SUB_CACHE_MAX: usize = 8;
/// A message on the video (for example a failed subtitle download) stays this long.
const NOTICE_FOR: Duration = Duration::from_secs(3);
/// The loading notice of a picked subtitle track stays until the download ends, at most this
/// long; then the pick counts as failed (G7-SUBS-FIX).
const LOADING_MAX: Duration = Duration::from_secs(30);
/// Largest subtitle file read from disk (`SubSrc::File`).
pub const SUB_FILE_MAX: u64 = 10 << 20;

/// Where a subtitle track is read from.
#[derive(Clone, Debug)]
pub enum SubSrc {
    Url(String),
    File(PathBuf),
    /// HLS WebVTT segment URLs in order, merged in memory (`hls::subtitle_text`, D1-HLS).
    Segments(Vec<String>),
    /// A download run when the track is picked, returning the WebVTT text (YouTube, Y-SUBS).
    Text(SubText),
}

/// The deferred download of `SubSrc::Text`.
#[derive(Clone)]
pub struct SubText(Arc<dyn Fn() -> Result<String, String> + Send + Sync>);

impl SubText {
    pub fn new(f: impl Fn() -> Result<String, String> + Send + Sync + 'static) -> Self {
        SubText(Arc::new(f))
    }
    pub fn get(&self) -> Result<String, String> {
        (self.0)()
    }
}

impl std::fmt::Debug for SubText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SubText")
    }
}

/// Subtitle language when no `--sub-lang` and no `OMNIPLAY_SUB_LANG` is set (REQ-PLAY-052).
pub const DEFAULT_SUB_LANG: &str = "zh-Hant";

/// The subtitle language at start (REQ-PLAY-125 (a)), first one that is set: `--sub-lang` (`arg`),
/// the choice of the user (`remembered`, `SubMemory`), `OMNIPLAY_SUB_LANG` (`env`), else
/// `DEFAULT_SUB_LANG`. Not the system locale.
fn start_sub_lang(arg: Option<String>, remembered: Option<String>, env: Option<String>) -> String {
    arg.or(remembered).or(env).unwrap_or_else(|| DEFAULT_SUB_LANG.into())
}

/// `start_sub_lang` of a play without `--sub-lang` that remembers no choice. `Config::remembering`
/// adds the choice of the user.
pub fn sub_lang() -> String {
    start_sub_lang(None, None, crate::userenv::var(crate::userenv::SUB_LANG))
}

/// Where the subtitle choice of the user is kept (REQ-PLAY-125 (g)): the field of `service` in the
/// settings file `file`.
#[derive(Clone, Debug)]
pub struct SubMemory {
    pub service: crate::service::ServiceId,
    pub file: std::path::PathBuf,
}

impl SubMemory {
    /// The saved choice, a language code or `off`, and the warning when it cannot be used (no
    /// file content). No choice yet: no warning.
    fn load(&self) -> (Option<String>, Option<String>) {
        let r = crate::settings::Settings::load(&self.file).map_err(|e| e.to_string());
        match r.and_then(|s| s.sub_pref(self.service).map(|v| v.map(str::to_string))) {
            Ok(v) => (v, None),
            Err(e) => (None, Some(e)),
        }
    }

    /// Save the choice `want` for the next plays. An error is logged; the play goes on.
    fn save(&self, want: &str) {
        let r = crate::settings::Settings::load(&self.file).map_err(|e| e.to_string()).and_then(|mut s| {
            s.set_sub_pref(self.service, want)?;
            s.save(&self.file).map_err(|e| e.to_string())
        });
        match r {
            Ok(()) => eprintln!("[ui] subtitles: saved service={} want={want}", self.service.name()),
            Err(e) => eprintln!("[ui] warning: cannot save the subtitle choice: {e}"),
        }
    }
}

/// One subtitle track in the subtitle menu.
#[derive(Clone, Debug)]
pub struct SubSource {
    /// Language code (REQ-PLAY-125 (b)): the default rule, the Taiwan terms and the carry use it.
    pub lang: String,
    /// Name in the menu and on the screen (REQ-PLAY-125 (b)); the same as `lang` when the service
    /// gives no name.
    pub name: String,
    /// Forced narrative: shown even when subtitles are off.
    pub forced: bool,
    /// Regular, or automatic (generated by speech recognition).
    pub kind: crate::player_next::SubKind,
    pub src: SubSrc,
}

pub struct Config {
    /// Window title.
    pub title: String,
    /// Title and episode shown in the control bar (REQ-UX-020).
    pub bar_title: BarTitle,
    /// Subtitle menu entries known at start (for example local files), in menu order
    /// (after "關閉" and after the `subs_later` entries).
    pub subs: Vec<SubSource>,
    /// Subtitle entries that need a slow fetch (the title's track list). Runs in a
    /// background thread after the window opens; the menu shows "載入中" until it returns.
    /// These entries come first in the menu.
    pub subs_later: Option<Box<dyn FnOnce() -> Vec<SubSource> + Send>>,
    /// Language shown at start. When no regular track has it, subtitles start off (REQ-PLAY-052).
    pub sub_lang: String,
    /// Where a choice in the subtitle menu is saved (`remembering`). None: not saved (test
    /// commands, trailers, ads).
    pub sub_memory: Option<SubMemory>,
    /// Audio track names, used only when the engine lists none (`View::audio_tracks`).
    pub audio: Vec<String>,
    /// Subtitle row box opacity in percent, 0 to 100 (`subs_render::bg_opacity`, REQ-PLAY-056).
    pub sub_bg_opacity: u8,
    /// Public test content (`testcontent`, e.g. Sintel). Only then may a test screenshot
    /// (`shot`) save the decoded picture; false for a Netflix title.
    pub test_content: bool,
    /// Close the window `ERROR_EXIT_AFTER` after the engine stops on an error (REQ-PLAY-087).
    /// True for the `test-*` commands; false for `play` and `browse`: the message stays until
    /// the user closes the window.
    pub exit_on_error: bool,
    /// Episodes of the playing show, from the browse window (UX-NEXT): the episode panel,
    /// the next episode button and countdown. None: a movie, or not known (`play`, `test-*`).
    pub episodes: Option<crate::player_next::Episodes>,
    /// The intro `(start, end)` in seconds that the service itself gives (Netflix: the manifest's
    /// `skip_credits`, UX-SKIP-NF). None: none known. `Player::set_skips` takes it; the browse
    /// window prefers the catalog's own.
    pub intro: Option<(u32, u32)>,
    /// The recap `(start, end)` in seconds (Netflix: the manifest's `recap`, UX-SKIP-RECAP-NF).
    /// None: none known. `Player::set_skips` takes it with `intro`.
    pub recap: Option<(u32, u32)>,
}

impl Config {
    /// A play of `service` that starts with the subtitle choice of the user and saves a new one
    /// (REQ-PLAY-125 (g)), in the settings file. It is read now, so call this at each start.
    pub fn remembering(self, service: crate::service::ServiceId) -> Config {
        self.with_memory(SubMemory { service, file: crate::settings::file() })
    }

    /// `remembering` with the settings file of `m`.
    pub(crate) fn with_memory(mut self, m: SubMemory) -> Config {
        let (want, warning) = m.load();
        if let Some(w) = warning {
            eprintln!("[ui] warning: saved subtitle choice not used ({w}); default used");
        }
        if let Some(w) = &want {
            eprintln!("[ui] subtitles: remembered service={} want={w}", m.service.name());
        }
        self.sub_lang = start_sub_lang(None, want, crate::userenv::var(crate::userenv::SUB_LANG));
        self.sub_memory = Some(m);
        self
    }
}

/// `Config::exit_on_error`: the error message stays this long, then the window closes.
pub const ERROR_EXIT_AFTER: Duration = Duration::from_secs(3);

/// What `ErrorExit::poll` asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorExitStep {
    /// Nothing to do (no error, or `exit_on_error` is off).
    Stay,
    /// The message is shown; repaint after this time.
    Wait(Duration),
    /// The time is over: close the window now.
    Close,
}

/// The close after an error of `Config::exit_on_error`.
#[derive(Clone, Copy, Debug)]
pub struct ErrorExit {
    on: bool,
    /// The error was first seen.
    since: Option<Instant>,
    /// `poll` returned `Close` before (the close is logged once).
    closing: bool,
}

impl ErrorExit {
    pub fn new(on: bool) -> Self {
        ErrorExit { on, since: None, closing: false }
    }

    /// True only the first time: log the close once (the close command is sent on each pass
    /// until the window is gone).
    pub fn first_close(&mut self) -> bool {
        !std::mem::replace(&mut self.closing, true)
    }

    /// Call on each pass while the error message is shown.
    pub fn poll(&mut self, now: Instant) -> ErrorExitStep {
        if !self.on {
            return ErrorExitStep::Stay;
        }
        let since = *self.since.get_or_insert(now);
        match (since + ERROR_EXIT_AFTER).checked_duration_since(now) {
            Some(d) if !d.is_zero() => ErrorExitStep::Wait(d),
            _ => ErrorExitStep::Close,
        }
    }
}

/// Open the playback window and run until it closes (window closed, `Q`, end of play).
/// The caller stops the engine afterwards.
pub fn run(view: View, cfg: Config) -> Result<()> {
    // Low power GPU: the CDM decodes on the CPU, the GPU only converts colour (G3-VIDEO: -17 MiB).
    let mut wgpu_options = egui_wgpu::WgpuConfiguration::default();
    if let egui_wgpu::WgpuSetup::CreateNew(c) = &mut wgpu_options.wgpu_setup {
        c.power_preference = wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::LowPower);
        // Vulkan only, GL when Vulkan has no adapter: GL costs about 16 MiB PSS (TD-PSS-VULKAN).
        c.instance_descriptor.backends = crate::gpu_select::backends();
    }
    let opts = eframe::NativeOptions {
        viewport: crate::app_window::viewport(cfg.title.clone(), None),
        wgpu_options,
        ..Default::default()
    };
    let mut view = Some(view);
    let mut cfg = Some(cfg);
    eframe::run_native(
        "omniplay",
        opts,
        Box::new(|cc| {
            let rs = cc.wgpu_render_state.as_ref().ok_or_else(|| anyhow!("wgpu backend not available"))?;
            let ai = rs.adapter.get_info();
            eprintln!("[ui] GPU: {} ({:?}, {:?})", ai.name, ai.device_type, ai.backend);
            // Subtitles and the Chinese menu labels need the CJK font (mapped, not read: G4-FONTMEM).
            subs_render::install_fonts(&cc.egui_ctx);
            let view = view.take().expect("app created once");
            let p = Player::new(view, cfg.take().expect("app created once"), rs, cc.egui_ctx.clone(), is_x11(cc), false);
            Ok(Box::new(Standalone(p)))
        }),
    )
    .map_err(|e| anyhow!("eframe: {e}"))
}

/// Visuals of the playback screen (`Player::new` sets them).
pub fn set_style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0, Color32::BLACK);
    for (w, g) in [
        (&mut v.widgets.inactive, WIDGET_INACTIVE_BG),
        (&mut v.widgets.hovered, WIDGET_HOVERED_BG),
        (&mut v.widgets.active, WIDGET_ACTIVE_BG),
    ] {
        w.weak_bg_fill = g;
        w.bg_fill = g;
        w.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    }
    v.widgets.inactive.bg_fill = SLIDER_RAIL;
    v.window_fill = WINDOW_FILL;
    ctx.set_visuals(v);
}

/// A parsed subtitle track.
type Loaded = Arc<subs::Track>;
/// A finished subtitle download: track, whether it came from `request` (not the prefetch),
/// and the result.
type SubMsg = (usize, bool, Result<subs::Track, String>);

/// What `Player::update` gives back after each pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerState {
    Running,
    /// Embedded player only: the user went back (`via` = "Esc", "Q") or the play ended
    /// (`via` = "ended"). The caller stops the engine (`Engine::finish`) and drops the player.
    Closed(&'static str),
    /// Retry after E123 (only after `enable_retry`): the caller drops the player, finishes the
    /// engine, and only then starts the title again (G7-RETRY).
    Retry,
    /// The license or the stream URLs expired (only after `enable_reopen`, DEF-PAUSE-EXPIRE):
    /// as `Retry`, and the new start is at `Player::reopen_at` with the same audio and
    /// subtitles (`Player::carry`).
    Reopen,
    /// The playback was an ad (`Player::set_ad_stage`) and it ended or was skipped: the caller
    /// finishes its engine and starts the next stage (the next ad, or the video).
    NextStage,
}

/// The message of an ad stage that stopped on the error `msg` (lead decision 240, supplement): an ad
/// that the player cannot play (`Fatal` with `ADS_MSG`) keeps its message. Else the ad failed: its
/// segments did not arrive or did not decode.
pub fn ad_error_text(msg: &str) -> &'static str {
    use crate::{youtube_ads::AD_FAILED_MSG, youtube_play::ADS_MSG};
    if msg == ADS_MSG { ADS_MSG } else { AD_FAILED_MSG }
}

/// The error screen text (DEF-PAUSE-EXPIRE 3.3). `after`: the playback follows a reopen;
/// `shown`: it showed a frame. After a reopen an error before the first frame (the manifest or
/// the license) is `EXPIRED_MESSAGE`, except E123, which keeps its screen and retry button.
fn reopen_error_text(after: bool, shown: bool, msg: String) -> String {
    if after && !shown && !crate::netflix::is_e123_message(&msg) {
        crate::engine::EXPIRED_MESSAGE.to_string()
    } else {
        msg
    }
}

/// The reopen after an expired license (DEF-PAUSE-EXPIRE 3.2), set by the caller.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Reopen {
    /// No reopen: an expiry ends playback with `engine::EXPIRED_MESSAGE` (`run`, test commands).
    #[default]
    Off,
    /// The first playback of the play: an expiry asks the caller (`PlayerState::Reopen`).
    Allowed,
    /// The playback after the reopen (one per play): a second expiry, or an error before the
    /// first frame other than E123, shows `engine::EXPIRED_MESSAGE`. `pending`: the
    /// `[play] reopen ok|failed` line is still to come.
    After { pending: bool },
}

/// Least time between two playback starts of the same title, so the retry button cannot send
/// many license requests (G7-RETRY).
pub const RETRY_GAP: Duration = Duration::from_secs(10);

/// The retry button of the E123 screen. It sends a new start `RETRY_GAP` after the start of the
/// failed attempt at the earliest. A press before that arms it: the retry then runs when the
/// countdown ends (no second request in the gap).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RetryGate {
    ready_at: Instant,
    armed: bool,
}

impl RetryGate {
    /// `since`: when the start of the attempt that failed began.
    pub fn new(since: Instant) -> Self {
        RetryGate { ready_at: since + RETRY_GAP, armed: false }
    }

    /// The button was pressed: true when the retry runs now; else it is armed.
    pub fn press(&mut self, now: Instant) -> bool {
        if now >= self.ready_at {
            return true;
        }
        self.armed = true;
        false
    }

    /// Armed and the countdown has ended: the retry runs now.
    pub fn due(&self, now: Instant) -> bool {
        self.armed && now >= self.ready_at
    }

    /// Time left in the countdown, None when it has ended.
    pub fn left(&self, now: Instant) -> Option<Duration> {
        let d = self.ready_at.saturating_duration_since(now);
        (!d.is_zero()).then_some(d)
    }

    pub fn armed(&self) -> bool {
        self.armed
    }
}

/// The `NFVIEW_UI_SCRIPT` actions not run yet, and their time base: handed from one standalone
/// player to the next one after a retry, so each action runs once.
pub struct ScriptState {
    t0: Instant,
    items: std::collections::VecDeque<(Duration, String)>,
}

/// The quality choices of a video and the call that sets one (Y-QUALITY-MENU).
pub struct QualityHook {
    /// `(height, itag)`, high to low.
    pub choices: Vec<(u32, u32)>,
    /// Sets the format (`None`: automatic); false when the itag is not a choice.
    pub set: Box<dyn Fn(Option<u32>) -> bool + Send>,
    /// Called with the size of the screen (logical pixels) in the first frame and when it changes
    /// (the SABR request's viewport, Y-ADS-REQ2). None: nothing is told.
    pub viewport: Option<Box<dyn Fn(i32, i32) + Send>>,
}

/// The playback screen of one `engine::View`.
pub struct Player {
    pub(crate) view: Box<dyn Media>,
    video: VideoOut,
    pub(crate) ctx: egui::Context,
    t0: Instant,
    pub(crate) title_audio: Vec<String>,
    pub(crate) subs: Vec<SubSource>,
    /// Menu order of `subs` (indexes into `subs`).
    pub(crate) order: Vec<usize>,
    /// The `subs_later` list, until it arrives.
    pub(crate) list_rx: Option<Receiver<Vec<SubSource>>>,
    /// Default subtitle language (applied again when `subs_later` arrives).
    pub(crate) sub_lang: String,
    /// `Config::sub_memory`.
    sub_memory: Option<SubMemory>,
    /// `Config::sub_bg_opacity`.
    sub_bg_opacity: u8,
    /// `Config::test_content`.
    test_content: bool,
    /// The user chose a subtitle setting; a late default does not change it.
    sub_chosen: bool,
    /// The user turned the subtitles off, here or in the video before (REQ-YT-212 (c1)). Means
    /// something only while `sel` is None; a track that fails to load goes back to it.
    pub(crate) sub_off: bool,
    /// Selected regular track (None = off). The shown track follows when it is loaded.
    pub(crate) sel: Option<usize>,
    /// Shown regular track.
    shown: Option<(usize, Loaded)>,
    /// Last regular track that was on, for `C`.
    last_on: Option<usize>,
    cache: SubCache<Loaded>,
    /// Default track (`sub_lang`), kept in the cache.
    sub_default: Option<usize>,
    /// Tracks being downloaded by `request`, with the time they were requested. Only the
    /// result of that request removes the entry (not a prefetch result).
    loading: HashMap<usize, Instant>,
    sub_tx: Sender<SubMsg>,
    sub_rx: Receiver<SubMsg>,
    /// Message shown on the video, and when it was set. It is hidden `NOTICE_FOR` after that
    /// time, so a loading notice sets a later time (`LoadingNotice::notice_at`).
    notice: Option<(String, Instant)>,
    /// Track whose loading notice is in `notice`.
    loading_notice: Option<LoadingNotice>,
    /// Forced narrative track, shown while subtitles are off.
    forced: Option<usize>,
    /// Volume in percent, kept while muted.
    pub(crate) volume: i32,
    pub(crate) muted: bool,
    /// Last volume or mute change not saved yet (REQ-PLAY-034).
    volume_unsaved: Option<Instant>,
    pub(crate) menu: Option<Menu>,
    /// Menu rectangle of the last pass (for click-outside).
    pub(crate) menu_rect: Option<Rect>,
    /// A press of this button closed the menu in the play overlay: its release goes to no one
    /// (`menu_press`).
    menu_swallow: Option<egui::PointerButton>,
    pub(crate) fullscreen: bool,
    /// Fullscreen change asked for: (when, target, via).
    fs_req: Option<(Instant, bool, &'static str)>,
    /// Window runs on the winit X11 backend (XWayland included). See `toggle_fullscreen`.
    x11: bool,
    /// Last fullscreen state change seen by `watch_fullscreen`.
    fs_changed: Option<Instant>,
    /// Window rectangles (inner, outer, viewport size) of the last `geometry` log line, and when
    /// they changed. Wayland gives no position, so inner and outer are unknown there.
    geom: Option<(Option<Rect>, Option<Rect>, Vec2, Instant)>,
    /// X11: client area to restore after leaving fullscreen, and the client area position at
    /// our latest request to enter fullscreen (where winit puts the frame when it leaves).
    fs_saved: Option<(Rect, Pos2)>,
    /// X11: left fullscreen; check the position once the window is placed (`watch_geometry`).
    fs_check: bool,
    pub(crate) last_move: Instant,
    pub(crate) bar_shown: bool,
    /// Clicks and window drag on the video (REQ-PLAY-011, 040, 044).
    clicks: VideoPointer,
    pub(crate) layout_log: bool,
    /// The loading screen of the start goes on until the first frame (`set_loading`,
    /// REQ-UX-070).
    pub(crate) start_loading: bool,
    pub(crate) last_layout: String,
    /// `NFVIEW_UI_LAYOUT=1`: the last `[ui] layout video` line (DEF-SEEK-SHRINK).
    video_layout: String,
    /// Control bar text (`Config::bar_title`).
    pub(crate) bar_text: String,
    /// The chapters of the video, sorted (`set_chapters`, REQ-YT-067). Empty: none.
    pub(crate) chapters: Vec<Chapter>,
    /// The progress track with the chapters, from the last draw. None: make it again.
    pub(crate) chapter_bar: Option<Arc<crate::player_bar::ChapterBar>>,
    /// How often `chapter_bar` was made.
    #[cfg(test)]
    pub(crate) chapter_builds: u32,
    /// The play overlay fills the main window's content area (`set_overlay`).
    overlay_max: bool,
    /// The size of the picture area in the play overlay once it does not grow (`set_overlay`).
    overlay_size: Vec2,
    /// What the player asks of the play overlay (`take_overlay_ask`).
    overlay_ask: Option<OverlayAsk>,
    /// Test actions from `NFVIEW_UI_SCRIPT`, in time order (time since start).
    script: VecDeque<(Duration, String)>,
    /// Pointer events of `move=` and `tap=` actions, one group per frame (`raw_input`).
    inject: VecDeque<Vec<Event>>,
    clock_seen: bool,
    /// Progress bar drag in progress: the time shown (seek on release).
    pub(crate) drag: Option<f64>,
    /// A seek or a track switch was asked after the tick: tick again at once, so the engine
    /// is polled for the new frame (its waker only fires after a tick found no frame).
    pub(crate) kick: bool,
    /// Since the last seek: waiting for its first frame, and for the first regular subtitle
    /// cue (logged once each, for the seek tests).
    seek_frame: Option<Instant>,
    seek_cue: Option<Instant>,
    /// Last seen `View::ended` and network error state, to log each change once.
    ended_seen: bool,
    net_seen: bool,
    /// In the browse window (B3-PLAY), not in a window of its own.
    embedded: bool,
    /// A YouTube video in the play overlay (`set_windowed`, REQ-YT-150): the browse window owns the
    /// size of the overlay and the fullscreen (`set_overlay`, `take_overlay_ask`), and `Backspace`
    /// goes back as `Q` does.
    pub(crate) windowed: bool,
    /// The speeds of the speed menu and keys (`atempo::SPEEDS`, or a YouTube video's).
    pub(crate) speeds: &'static [f64],
    /// The new speed shown in the middle of the video, and since when (`player_keys`).
    pub(crate) speed_note: Option<(f64, Instant)>,
    /// The seek hint (UX-SEEK-FEEDBACK).
    seekfx: crate::player_seekfx::SeekFx,
    /// Direction of the last frame step (`player_keys`).
    pub(crate) step_dir: bool,
    /// `take_video_step`.
    pub(crate) video_step: Option<bool>,
    /// Embedded player: closed, and how.
    pub(crate) closed: Option<&'static str>,
    /// Retry button on the E123 screen (`enable_retry`); None: no retry (`run`, test commands).
    retry: Option<RetryGate>,
    /// The retry was asked for (`PlayerState::Retry`).
    retrying: bool,
    /// `enable_reopen`, `after_reopen`.
    reopen: Reopen,
    /// With `retrying`: the reopen after an expiry was asked for (`PlayerState::Reopen`).
    reopening: bool,
    /// The video formats of the playing video and how to pick one (Y-QUALITY-MENU). None: no menu.
    quality: Option<QualityHook>,
    /// The itag picked in the quality menu (None: automatic).
    pub(crate) quality_pick: Option<u32>,
    /// The screen size last given to `QualityHook::viewport`.
    viewport_sent: Option<(i32, i32)>,
    /// This playback is a pre-roll ad: its number and the count (`set_ad_stage`, Y-ADS-PLAY). No
    /// seek is possible in it, and its end asks for the next stage (`PlayerState::NextStage`).
    pub(crate) ad_stage: Option<(usize, usize)>,
    /// The ad break (`set_ad_run`): the bar reads the label and the skip time from it (Y-ADS-PLAY-2B).
    pub(crate) ad_run: Option<Arc<crate::youtube_ads::AdRun>>,
    /// The ad skip button last drawn, for the `[ui] ad skip` log lines.
    pub(crate) ad_skip_shown: bool,
    /// The ad number last logged (`[ui] ad show`).
    pub(crate) ad_logged: Option<usize>,
    /// The ad stage ended, or was skipped: the caller starts the next stage.
    pub(crate) stage_done: bool,
    /// The caller ends this stage by setting it (`set_stage_over`).
    stage_over: Option<Arc<AtomicBool>>,
    /// Embedded player: `close` asked to leave fullscreen (see `take_fs_restore`).
    closed_fs: bool,
    /// Progress reports (B4-WIRE), ticked on each pass. The caller finishes them.
    report: Option<PlayReport>,
    /// User seeks so far, for `report`.
    seeks: u64,
    /// `Config::exit_on_error`.
    error_exit: ErrorExit,
    /// `Config::episodes` and the next-episode state (`player_next`).
    pub(crate) next: Option<crate::player_next::NextState>,
    /// Embedded player, a movie played to the end: the post-play screen is shown, since then
    /// (`end_step`, REQ-UX-034).
    post_play: Option<Instant>,
    /// The choice carried from the episode before (`carry_tracks`, REQ-PLAY-063), until the
    /// subtitle track is picked.
    carry: Option<crate::player_next::NextTracks>,
    /// The "跳過片頭" button (`set_skips`, UX-SKIP).
    pub(crate) skip: crate::player_skip::SkipState,
    /// How the button was pressed (`Enter` or `click`), for the log of the later seek.
    pub(crate) skip_via: &'static str,
    /// The right-click menu of the video (UX-CONTEXT-MENU-PLAYER, REQ-UX-076).
    pub(crate) ctxmenu: crate::context_menu::Host<()>,
    /// `close_at_end`: a trailer (UX-TRAILER-BTN) closes at its end, back to the details page.
    close_at_end: bool,
    /// `set_plays_on`: the end goes on to the next video of the playlist (REQ-YT-092).
    plays_on: bool,
}

/// A change of the play overlay (`Player::take_overlay_ask`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayAsk {
    /// Fullscreen, or back to the look before.
    Fullscreen(bool),
    /// From maximized back to the card.
    Card,
    /// Move the window with the mouse (REQ-YT-151 (h)).
    Drag,
}

impl Player {
    /// `x11`: the window runs on the winit X11 backend (see `toggle_fullscreen`).
    /// `embedded`: in the browse window. The test actions of `NFVIEW_UI_SCRIPT` are then left to
    /// the browse window (its key actions reach the player as input), so they run only once.
    pub fn new(view: View, cfg: Config, rs: &egui_wgpu::RenderState, ctx: egui::Context, x11: bool, embedded: bool) -> Self {
        Self::build(Box::new(view), cfg, VideoOut::new(rs), ctx, x11, embedded)
    }

    /// The screen over a picture another layer shows ([`Media::picture`]): the UI layer of a
    /// platform player (X1-windows-ui). Always embedded in a browse session: back, not quit.
    pub fn over(media: Box<dyn Media>, cfg: Config, ctx: egui::Context) -> Self {
        Self::build(media, cfg, VideoOut::outside(), ctx, false, true)
    }

    fn build(view: Box<dyn Media>, cfg: Config, mut video: VideoOut, ctx: egui::Context, x11: bool, embedded: bool) -> Self {
        set_style(&ctx);
        let waker = ctx.clone();
        view.set_waker(Box::new(move || waker.request_repaint()));
        video.set_display(view.display_size());
        let (sub_tx, sub_rx) = mpsc::channel();
        let now = Instant::now();
        let mut p = Player {
            view,
            video,
            ctx,
            t0: now,
            title_audio: Vec::new(),
            order: (0..cfg.subs.len()).collect(),
            subs: cfg.subs,
            list_rx: None,
            // A remembered "關閉" is the user's choice: it carries on as one (REQ-YT-212 (c1)).
            sub_off: cfg.sub_lang == crate::settings::SUB_OFF,
            sub_lang: cfg.sub_lang,
            sub_memory: cfg.sub_memory,
            sub_bg_opacity: cfg.sub_bg_opacity,
            test_content: cfg.test_content,
            sub_chosen: false,
            notice: None,
            loading_notice: None,
            sel: None,
            shown: None,
            last_on: None,
            cache: SubCache::default(),
            sub_default: None,
            loading: HashMap::new(),
            sub_tx,
            sub_rx,
            forced: None,
            volume: 100,
            muted: false,
            volume_unsaved: None,
            menu: None,
            menu_rect: None,
            menu_swallow: None,
            fullscreen: false,
            fs_req: None,
            x11,
            fs_changed: None,
            geom: None,
            fs_saved: None,
            fs_check: false,
            last_move: now,
            bar_shown: true,
            clicks: VideoPointer::default(),
            layout_log: std::env::var("NFVIEW_UI_LAYOUT").is_ok_and(|v| v == "1"),
            start_loading: false,
            last_layout: String::new(),
            video_layout: String::new(),
            bar_text: cfg.bar_title.text(),
            chapters: Vec::new(),
            chapter_bar: None,
            #[cfg(test)]
            chapter_builds: 0,
            overlay_max: false,
            overlay_size: Vec2::ZERO,
            overlay_ask: None,
            inject: VecDeque::new(),
            script: if embedded { Default::default() } else { parse_script(&std::env::var("NFVIEW_UI_SCRIPT").unwrap_or_default()) },
            clock_seen: false,
            drag: None,
            kick: false,
            seek_frame: None,
            seek_cue: None,
            ended_seen: false,
            net_seen: false,
            embedded,
            windowed: false,
            speeds: &crate::atempo::SPEEDS,
            speed_note: None,
            seekfx: Default::default(),
            step_dir: true,
            video_step: None,
            closed: None,
            retry: None,
            retrying: false,
            reopen: Reopen::Off,
            reopening: false,
            ad_stage: None,
            ad_run: None,
            ad_skip_shown: false,
            ad_logged: None,
            quality: None,
            quality_pick: None,
            viewport_sent: None,
            stage_done: false,
            stage_over: None,
            closed_fs: false,
            report: None,
            seeks: 0,
            error_exit: ErrorExit::new(cfg.exit_on_error),
            next: cfg.episodes.map(crate::player_next::NextState::new),
            post_play: None,
            carry: None,
            skip: Default::default(),
            skip_via: "",
            ctxmenu: crate::context_menu::Host::new(std::env::var("NFVIEW_UI_LAYOUT").is_ok_and(|v| v == "1")),
            close_at_end: false,
            plays_on: false,
        };
        let tracks = p.view.audio_tracks();
        p.title_audio = if tracks.is_empty() { cfg.audio } else { tracks };
        if let Some(f) = cfg.subs_later {
            p.list_rx = spawn_list(p.ctx.clone(), f);
        }
        p.restore_volume();
        p.log_sub_menu();
        eprintln!("[ui] audio menu: {}", p.title_audio.join(" "));
        eprintln!("[ui] bar title: {}", if p.bar_text.is_empty() { "(none)" } else { &p.bar_text });
        p.add_subs(0);
        p
    }

    /// The test actions of the player over a platform picture ([`Player::over`]), from its own
    /// variable: `NFVIEW_UI_SCRIPT` is for the browse window there.
    #[cfg(windows)]
    pub(crate) fn set_test_script(&mut self, script: &str) {
        self.script = parse_script(script);
    }

    /// The user picked track `i` in the subtitle menu (None: "關閉"): the next plays of the service
    /// want it too (REQ-PLAY-125 (g)). Not when the menu has no regular track: "關閉" is then the
    /// only item, no choice.
    pub(crate) fn remember_sub(&self, i: Option<usize>) {
        if let Some(m) = &self.sub_memory
            && self.subs.iter().any(|s| !s.forced)
        {
            m.save(i.map_or(crate::settings::SUB_OFF, |i| &self.subs[i].lang));
        }
    }

    /// The subtitle setting the user chose, as a `Config::sub_lang` (`off`: none), for a player
    /// that makes its screen again (Windows, a new key session). `None`: no choice.
    #[cfg(windows)]
    pub(crate) fn sub_choice(&self) -> Option<String> {
        self.sub_chosen.then(|| self.sel.map_or_else(|| "off".to_string(), |i| self.subs[i].lang.clone()))
    }

    /// It plays public test content (`Config::test_content`): a test screenshot may be taken.
    pub fn test_content(&self) -> bool {
        self.test_content
    }

    /// A trailer (UX-TRAILER-BTN, REQ-UX-072): at the end of the streams the player closes
    /// (`via` `ended`) instead of the post-play screen. Only the browse window's trailer sets it.
    pub fn close_at_end(&mut self) {
        self.close_at_end = true;
    }

    /// A YouTube video with a next one in its playlist (REQ-YT-092): at the end the player closes
    /// (`via` `ended`) and the browse window starts that one. The playlist can come after the
    /// start, so the browse window tells it on each frame.
    pub fn set_plays_on(&mut self, on: bool) {
        self.plays_on = on;
    }

    /// Show the retry button on the E123 screen (G7-RETRY). `since`: when the start of this
    /// attempt began (the 10 s gap counts from it). The caller handles `PlayerState::Retry`.
    pub fn enable_retry(&mut self, since: Instant) {
        self.retry = Some(RetryGate::new(since));
    }

    /// The quality choices of this video (`youtube_play::Opened::qualities` and `set_quality`).
    /// The menu lists `QualityHook::heights`, and a pick calls `Player::pick_quality`.
    pub fn set_quality_hook(&mut self, hook: QualityHook) {
        self.quality = Some(hook);
    }

    /// The heights of the quality menu (high to low) with their itags; empty when there is none.
    pub fn quality_choices(&self) -> &[(u32, u32)] {
        self.quality.as_ref().map_or(&[], |q| &q.choices)
    }

    /// The user picked a quality (`None`: automatic). The source asks for the format from now on
    /// (`QualityHook::set`), then the engine loads the video track again from the position now
    /// (`View::reload_video`): the sound goes on. False: no such choice, nothing changed.
    pub fn pick_quality(&mut self, itag: Option<u32>) -> bool {
        let Some(q) = &self.quality else { return false };
        if !(q.set)(itag) {
            return false;
        }
        eprintln!("[ui] t={:.3} quality pick itag={}", self.secs(Instant::now()), itag.map_or("auto".to_string(), |i| i.to_string()));
        self.view.reload_video();
        true
    }

    /// This playback is ad `n` of `m` (Y-ADS-PLAY): no seek, and the end gives
    /// `PlayerState::NextStage`.
    pub fn set_ad_stage(&mut self, n: usize, m: usize) {
        self.ad_stage = Some((n, m));
    }

    /// The ad break of this play: the bar shows the ad label and the skip button from it.
    pub fn set_ad_run(&mut self, run: Option<Arc<crate::youtube_ads::AdRun>>) {
        self.ad_run = run;
    }

    /// The caller sets `over` when this playback stops for the next stage: `PlayerState::NextStage`,
    /// and nothing more is shown or heard of it (the video at a mid-roll break, Y-ADS-MIDROLL).
    pub fn set_stage_over(&mut self, over: Arc<AtomicBool>) {
        self.stage_over = Some(over);
    }

    /// What the bar shows for the ad that plays now. None outside an ad stage. An ad that failed
    /// has no skip (`ad_error`): no button, and `Enter` does not take it.
    pub(crate) fn ad_view(&self) -> Option<crate::youtube_ads::AdView> {
        self.ad_stage?;
        let mut v = self.ad_run.as_ref()?.view()?;
        if self.ad_error().is_some() {
            v.skip = crate::youtube_ads::SkipUi::None;
        }
        Some(v)
    }

    /// This playback is an ad and its engine has an error, fatal or of the network: its message
    /// (REQ-YT-084, lead decision 240). The whole play stops, nothing starts the next stage. Read from the
    /// engine, because the watch thread of the caller sees a network error up to 250 ms later.
    /// `Media::error` is None after a stop, so the network error is read on its own.
    pub(crate) fn ad_error(&self) -> Option<&'static str> {
        self.ad_stage?;
        self.view.error().or_else(|| self.view.net_error()).map(|m| ad_error_text(&m))
    }

    /// The user skipped this ad while it was paused: the video starts paused
    /// (`docs/design/Y-ADS-PLAY.md`). An ad that ended was not paused. The player pauses the video
    /// itself at a mid-roll break: that does not count.
    pub(crate) fn skipped_paused(&self) -> bool {
        self.ad_stage.is_some() && self.stage_done && self.view.is_paused()
    }

    /// The ad stage is over before its end (the user skipped it): `PlayerState::NextStage`.
    pub fn end_ad_stage(&mut self, via: &str) {
        if self.ad_stage.is_some() && !self.stage_done {
            eprintln!("[ui] t={:.3} ad stage over via={via}", self.secs(Instant::now()));
            self.stage_done = true;
        }
    }

    /// An expired license opens the title again (`PlayerState::Reopen`, DEF-PAUSE-EXPIRE): the
    /// first playback of a play.
    pub fn enable_reopen(&mut self) {
        self.reopen = Reopen::Allowed;
    }

    /// This playback follows the reopen (or a retry after it): no second reopen. `log`: the
    /// start of the reopen itself, which logs `[play] reopen ok` at the first frame or
    /// `[play] reopen failed (...)` on an error before it.
    pub fn after_reopen(&mut self, log: bool) {
        self.reopen = Reopen::After { pending: log };
    }

    /// The position in seconds where the license expired (`PlayerState::Reopen`).
    pub fn reopen_at(&self) -> Option<f64> {
        self.view.expired().map(|(_, pos)| pos)
    }

    /// The audio track index of the engine (`View::audio_track`).
    pub fn audio_track(&self) -> usize {
        self.view.audio_track()
    }

    /// The name of the audio track that plays (`View::audio_tracks`), for the reopen.
    fn audio_name(&self) -> Option<String> {
        self.view.audio_tracks().get(self.view.audio_track()).cloned()
    }

    /// Once per pass after the frame: the reopen after an expiry (DEF-PAUSE-EXPIRE 3.2), and
    /// the result line of a reopen.
    fn watch_expired(&mut self, now: Instant) {
        if let Reopen::After { pending: true } = self.reopen {
            if self.video.video_rect(Rect::ZERO).is_some() {
                eprintln!("[play] reopen ok");
                self.reopen = Reopen::After { pending: false };
            } else if let Some(m) = self.view.error() {
                let why = if crate::netflix::is_e123_message(&m) { "E123" } else if self.view.expired().is_some() { "expired again" } else { "license" };
                eprintln!("[play] reopen failed ({why})");
                self.reopen = Reopen::After { pending: false };
            }
        }
        if self.reopening || self.closed.is_some() || self.view.error().is_some() {
            return;
        }
        let Some((reason, pos)) = self.view.expired() else { return };
        if self.reopen == Reopen::Allowed {
            eprintln!("[ui] t={:.3} license expired reason={reason} pos={pos:.3}: reopen", self.secs(now));
            if self.embedded && self.fullscreen && !self.windowed {
                self.toggle_fullscreen("reopen");
                self.closed_fs = true;
            }
            self.retrying = true;
            self.reopening = true;
        } else {
            if self.reopen == (Reopen::After { pending: true }) {
                eprintln!("[play] reopen failed (expired again)");
                self.reopen = Reopen::After { pending: false };
            }
            self.view.fail_expired();
        }
    }

    /// The message of the error screen: after a reopen, an error before the first frame other
    /// than E123 (the manifest or the license) is `EXPIRED_MESSAGE` (DEF-PAUSE-EXPIRE 3.3). An ad
    /// that failed shows `ad_error_text`.
    fn error_text(&self, msg: String) -> String {
        if self.ad_stage.is_some() {
            return ad_error_text(&msg).into();
        }
        reopen_error_text(matches!(self.reopen, Reopen::After { .. }), self.video.video_rect(Rect::ZERO).is_some(), msg)
    }

    /// The message of a network error: no hint about the network for an ad (decision 226).
    fn net_text(&self) -> &'static str {
        if self.ad_stage.is_some() { crate::youtube_ads::AD_FAILED_MSG } else { NET_MSG }
    }

    /// The start showed the loading screen (REQ-UX-070): until the first frame, draw the
    /// spinner on black and no control bar. The first frame, an error or a close before it
    /// ends it (`[ui] loading hide reason=<frame|error|cancel>`).
    pub fn set_loading(&mut self) {
        self.start_loading = true;
    }

    /// A YouTube video in the play overlay (Y-OVERLAY-PLAY): see `windowed`.
    pub fn set_windowed(&mut self) {
        self.windowed = true;
        self.set_speeds(&crate::atempo::SPEEDS_YOUTUBE);
    }

    /// The chapters of the video (REQ-YT-067 (a), (b)). They can come after the start: the caller
    /// gives what it knows on each frame.
    pub fn set_chapters(&mut self, chapters: &[Chapter]) {
        if self.chapters != chapters {
            self.chapters = chapters.to_vec();
            self.chapter_bar = None;
            eprintln!("[ui] chapters count={}", chapters.len());
        }
    }

    /// How the play overlay shows this player, on each frame: over the whole window
    /// (`fullscreen`), over the content area (`max`), or as a card. `size`: the picture area, the
    /// full one while the card grows.
    pub fn set_overlay(&mut self, fullscreen: bool, max: bool, size: Vec2) {
        if self.fullscreen != fullscreen || self.overlay_max != max {
            self.last_move = Instant::now();
        }
        (self.fullscreen, self.overlay_max, self.overlay_size) = (fullscreen, max, size);
    }

    /// The change of the overlay that the user asked for in the player, once.
    pub fn take_overlay_ask(&mut self) -> Option<OverlayAsk> {
        self.overlay_ask.take()
    }

    /// The buttons on the maximized overlay show: with the control bar, and on every screen that
    /// has none.
    pub fn overlay_buttons_shown(&self) -> bool {
        self.bar_shown || self.start_loading || self.post_play.is_some() || self.view.error().is_some()
    }

    /// The speeds the user can pick (REQ-PLAY-074).
    pub fn set_speeds(&mut self, speeds: &'static [f64]) {
        self.speeds = speeds;
    }

    /// Close for the next (`via` `next-video`, or `ended` in a playlist) or previous video: the browse window starts it.
    /// The window keeps its fullscreen state, as for the next episode (REQ-UX-035).
    pub fn close_for_video(&mut self, via: &'static str) {
        eprintln!("[ui] t={:.3} back via={via} fullscreen={} (kept)", self.secs(Instant::now()), self.fullscreen);
        self.closed = Some(via);
        self.ctx.request_repaint();
    }

    /// The error screen shows. Not the network error: playback goes on there with the play key.
    fn stopped_on_error(&self) -> bool {
        let net = self.view.net_error();
        self.view.error().is_some_and(|m| net.as_ref() != Some(&m))
    }

    /// End the loading screen, once (`set_loading`).
    fn loading_hide(&mut self, reason: &str) {
        if std::mem::take(&mut self.start_loading) && self.layout_log {
            eprintln!("[ui] loading hide reason={reason} epoch={:.3}", epoch());
        }
    }

    /// Standalone player: the test script actions not run yet (see `ScriptState`).
    pub fn take_script(&mut self) -> ScriptState {
        ScriptState { t0: self.t0, items: std::mem::take(&mut self.script) }
    }

    /// Standalone player after a retry: go on with the script of the player before, and use its
    /// time base (also for the log times).
    pub fn resume_script(&mut self, s: ScriptState) {
        self.t0 = s.t0;
        self.script = s.items;
    }

    /// Stopped on E123 and the retry button is on.
    fn e123(&self) -> bool {
        self.retry.is_some() && self.view.error().is_some_and(|m| crate::netflix::is_e123_message(&m))
    }

    /// The retry button (Enter, click): retry now, or arm it until the countdown ends.
    fn press_retry(&mut self, via: &str) {
        let now = Instant::now();
        let Some(g) = &mut self.retry else { return };
        if g.press(now) {
            self.start_retry(via, now);
        } else {
            let left = g.left(now).unwrap_or_default().as_secs_f64();
            eprintln!("[ui] t={:.3} retry via={via} armed: runs in {left:.1}s (10 s gap)", self.secs(now));
        }
    }

    /// Ask the caller for the retry. Embedded: leave fullscreen first, as `close` (the browse
    /// window shows the loading screen).
    fn start_retry(&mut self, via: &str, now: Instant) {
        eprintln!("[ui] t={:.3} retry via={via}", self.secs(now));
        if self.embedded && self.fullscreen && !self.windowed {
            self.toggle_fullscreen("retry");
            self.closed_fs = true;
        }
        self.retrying = true;
    }

    /// E123 screen, `Esc` or the close button: back (embedded) or close the window.
    fn leave_error(&mut self, via: &'static str) {
        if self.embedded {
            self.close(via);
        } else {
            eprintln!("[ui] t={:.3} quit via={via}", self.secs(Instant::now()));
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Entries `subs[from..]` are new: pick the forced and the default track among them,
    /// and prefetch the default's neighbours once the list is complete.
    fn add_subs(&mut self, from: usize) {
        if self.forced.is_none() {
            self.forced = (from..self.subs.len()).find(|&i| self.subs[i].forced);
            if let Some(f) = self.forced {
                self.request(f);
            }
        }
        if self.carry.is_some() {
            self.carry_subs();
        } else if self.sel.is_none() && !self.sub_chosen {
            let (pick, step) = self.default_pick();
            // While the track list loads, only a regular track of the same code is final: a
            // later track of the list could be the better one (REQ-PLAY-125 (c)).
            if self.list_rx.is_some() && step != 1 {
                eprintln!("[ui] subtitles: default want={} waiting for the track list", self.sub_lang);
            } else {
                self.log_default(pick, step);
                self.sub_default = pick;
                if pick.is_some() {
                    self.select_sub(pick, "default");
                }
            }
        }
        if self.list_rx.is_none() {
            let regular: Vec<usize> = self.order.iter().copied().filter(|&i| !self.subs[i].forced).collect();
            let list = prefetch_picks(&self.subs, &regular, self.sub_default);
            let langs: Vec<&str> = list.iter().map(|&i| self.subs[i].lang.as_str()).collect();
            eprintln!("[ui] subtitles: prefetch {}", if langs.is_empty() { "(none)".to_string() } else { langs.join(",") });
            self.prefetch(&list, PREFETCH_AFTER.saturating_sub(self.t0.elapsed()));
        }
    }

    /// The default track for `sub_lang` (REQ-PLAY-052, REQ-PLAY-125 (c)): an index into `subs`, and
    /// the step of the rule (4: none, subtitles off). The regular and automatic tracks of the menu,
    /// not forced ones.
    fn default_pick(&self) -> (Option<usize>, u8) {
        let regular: Vec<usize> = self.order.iter().copied().filter(|&i| !self.subs[i].forced).collect();
        let tracks: Vec<(String, crate::player_next::SubKind)> = regular.iter().map(|&i| (self.subs[i].lang.clone(), self.subs[i].kind)).collect();
        let (pick, step) = crate::player_next::pick_default(&self.sub_lang, &tracks);
        (pick.map(|p| regular[p]), step)
    }

    /// The result of `default_pick` (REQ-PLAY-125 (f)).
    fn log_default(&self, pick: Option<usize>, step: u8) {
        let kind = pick.map_or("-", |i| self.track_kind(i));
        let lang = pick.map_or("off", |i| self.subs[i].lang.as_str());
        eprintln!("[ui] subtitles: default want={} pick={lang} kind={kind} step={step}", self.sub_lang);
    }

    /// The kind of track `i` for the log (`SubKind::name`).
    fn track_kind(&self, i: usize) -> &'static str {
        self.subs[i].kind.name()
    }

    /// The next episode of a show starts with the choice of the episode before (REQ-PLAY-063):
    /// `t.audio` is the engine's first track already; the subtitle setting follows here once
    /// the track list is known.
    pub fn carry_tracks(&mut self, t: crate::player_next::NextTracks) {
        self.carry = Some(t);
        self.carry_subs();
    }

    /// The subtitle track of `carry` (`player_next::pick_sub`), and the `next tracks` line.
    /// Waits for the `subs_later` list while the carried language is not in the menu yet.
    fn carry_subs(&mut self) {
        let Some(t) = self.carry.clone() else { return };
        if self.sub_chosen {
            // The user chose before the list came: that choice stays.
            self.carry = None;
            return;
        }
        // Off by the default rule before: the same code is wanted again (REQ-YT-212 (c2)).
        let missing = if let crate::player_next::SubPick::Missing { want } = &t.subs {
            self.sub_lang = want.clone();
            true
        } else {
            false
        };
        let regular: Vec<usize> = self.order.iter().copied().filter(|&i| !self.subs[i].forced).collect();
        let tracks: Vec<(String, crate::player_next::SubKind)> = regular.iter().map(|&i| (self.subs[i].lang.clone(), self.subs[i].kind)).collect();
        let (default, step) = self.default_pick();
        let default = default.and_then(|d| regular.iter().position(|&i| i == d));
        let (pick, matched) = crate::player_next::pick_sub(&t.subs, &tracks, default);
        if !matched && self.list_rx.is_some() {
            eprintln!("[ui] subtitles: carried track not in the list yet; waiting for the track list");
            return;
        }
        self.carry = None;
        let pick = pick.map(|p| regular[p]);
        if missing {
            self.log_default(pick, step);
        }
        self.sub_off = t.subs == crate::player_next::SubPick::Off;
        self.sub_default = pick;
        if pick != self.sel {
            self.select_sub(pick, "next");
        }
        // A later default does not change it.
        self.sub_chosen = true;
        let lang = pick.map(|i| self.subs[i].lang.clone());
        eprintln!("[ui] {}", crate::player_next::tracks_line(&t, lang.as_deref(), matched));
    }

    /// The `subs_later` list arrived: put it first in the menu.
    fn poll_list(&mut self) {
        let Some(rx) = &self.list_rx else { return };
        let list = match rx.try_recv() {
            Ok(v) => v,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                // The thread panicked before it sent (its exit still repaints): no list.
                eprintln!("[ui] subtitles: track list thread ended without a list");
                Vec::new()
            }
        };
        self.list_rx = None;
        let from = self.subs.len();
        self.subs.extend(list);
        self.order = (from..self.subs.len()).chain(self.order.drain(..)).collect();
        self.log_sub_menu();
        // An open menu keeps the highlight on the same entry.
        if let Some(m) = &mut self.menu
            && m.kind == MenuKind::Subs
            && m.hi > 0
        {
            m.hi += self.subs.len() - from;
        }
        self.add_subs(from);
    }

    /// Download tracks `list` (not cached or loading yet) one after another in one background
    /// thread. Called once, when the track list is complete.
    fn prefetch(&self, list: &[usize], delay: Duration) {
        let list: Vec<(usize, SubSrc, String)> = list.iter().filter(|&&i| !self.cache.contains(i) && !self.loading.contains_key(&i)).map(|&i| (i, self.subs[i].src.clone(), self.subs[i].lang.clone())).collect();
        if list.is_empty() {
            return;
        }
        let (tx, ctx) = (self.sub_tx.clone(), self.ctx.clone());
        let r = std::thread::Builder::new().name("subs-prefetch".into()).spawn(move || {
            std::thread::sleep(delay);
            for (i, src, lang) in list {
                let r = load_sub(&src, &lang).map_err(|e| format!("{e:#}"));
                if tx.send((i, false, r)).is_err() {
                    return; // window closed
                }
                ctx.request_repaint();
            }
        });
        if let Err(e) = r {
            eprintln!("[ui] subtitles: cannot start the prefetch thread: {e}");
        }
    }

    /// The subtitle track on screen: the selected regular track, else the forced track while
    /// subtitles are off. Its index, and the parsed track when it is loaded.
    pub(crate) fn screen_sub(&self) -> Option<(usize, Option<Loaded>)> {
        match self.sel {
            Some(i) => Some((i, self.shown.as_ref().filter(|(j, _)| *j == i).map(|(_, t)| t.clone()))),
            None => self.forced.map(|f| (f, self.cache.peek(f).cloned())),
        }
    }

    pub(crate) fn secs(&self, now: Instant) -> f64 {
        (now - self.t0).as_secs_f64()
    }

    // ---- actions ----

    /// Play key, play button and single click. At the end of play: replay from the start
    /// (REQ-PLAY-014). After a network error the engine is paused, so this resumes, and the
    /// engine reconnects at the current position (REQ-PLAY-082).
    pub(crate) fn toggle_pause(&mut self, via: &str, since: Instant) {
        if self.ad_error().is_some() {
            // No reconnect: a resume would clear the network error before the caller sees it.
            return;
        }
        if self.view.ended() {
            self.seek_to(0.0, "replay");
            self.view.pause(false);
            if let Some(r) = &self.report {
                r.replay(self.seeks);
            }
            return;
        }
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

    /// Seek to `t` seconds (the engine clamps it to the movie). Keeps the pause state
    /// (REQ-PLAY-023). `seek done` is logged when the engine reports the seek complete.
    pub(crate) fn seek_to(&mut self, t: f64, via: &str) {
        // An ad cannot be skipped over (REQ-YT-081): every way to a seek ends here.
        if ad_blocks_seek(self.ad_stage) {
            eprintln!("[ui] t={:.3} seek blocked via={via} reason=ad", self.secs(Instant::now()));
            return;
        }
        let before = self.view.position();
        let from = before.unwrap_or(0.0);
        self.view.seek(t);
        self.seeks += 1;
        self.kick = true;
        let now = Instant::now();
        self.seek_frame = Some(now);
        self.seek_cue = self.sel.is_some().then_some(now);
        self.seekfx.seeked(via, t, before, self.view.position(), now);
        let target = self.view.position().unwrap_or(t);
        eprintln!("[ui] t={:.3} seek via={via} target={target:.3} from={from:.3}", self.secs(Instant::now()));
    }

    pub(crate) fn step_seek(&mut self, d: f64, via: &str) {
        let pos = self.view.position().unwrap_or(0.0);
        self.seek_to(pos + d, via);
    }

    /// Select audio track `i` (REQ-PLAY-060, 061).
    pub(crate) fn select_audio(&mut self, i: usize, via: &str) {
        let Some(name) = self.title_audio.get(i).cloned() else { return };
        let pos = self.view.position().unwrap_or(0.0);
        let now = self.secs(Instant::now());
        if i == self.view.audio_track() {
            eprintln!("[ui] t={now:.3} audio track={name} via={via} pos={pos:.3} (current track; unchanged)");
            return;
        }
        if !self.view.has_audio() {
            // No audio output (NFVIEW_NO_AUDIO=1 or no device): the engine keeps the track.
            eprintln!("[ui] t={now:.3} audio track={name} via={via} ignored (no audio)");
            return;
        }
        self.view.set_audio_track(i);
        self.kick = true;
        eprintln!("[ui] t={now:.3} audio track={name} via={via} pos={pos:.3}");
    }

    /// Log the seek and track switch reports of the engine (complete after 2 s of play, or
    /// superseded by a later one).
    fn log_events(&mut self, now: Instant) {
        // Missing values print as `-`. `frame_ms`: time to the first frame at the target
        // (lead decision 39). A seek while paused reports at that frame, with `resume_ms=-`.
        let ms = |v: Option<f64>| v.map_or("-".into(), |v| format!("{v:.0}"));
        while let Some(e) = self.view.take_event() {
            let sup = if e.superseded { " superseded" } else { "" };
            let sync = e.sync_p95_2s.map_or("-".into(), |v| format!("{v:.1}ms"));
            match &e.track {
                None => eprintln!(
                    "[ui] t={:.3} seek done target={:.3} first_pts={} frame_ms={} resume_ms={} sync_p95_2s={sync}{sup}",
                    self.secs(now),
                    e.clamped,
                    e.first_pts.map_or("-".into(), |v| format!("{v:.3}")),
                    ms(e.frame_ms),
                    ms(e.resume_ms)
                ),
                Some(lang) => eprintln!("[ui] t={:.3} audio switch done track={lang} at={:.3} resume_ms={} sync_p95_2s={sync}{sup}", self.secs(now), e.target, ms(e.resume_ms)),
            }
        }
    }

    /// Log the start and the end of the end-of-play and network error states.
    fn watch_state(&mut self, now: Instant) {
        let ended = self.view.ended();
        if ended != self.ended_seen {
            self.ended_seen = ended;
            let pos = self.view.position().unwrap_or(0.0);
            let what = if ended { "ended (last frame stays; play button = replay)" } else { "ended state left" };
            eprintln!("[ui] t={:.3} {what} pos={pos:.3}s", self.secs(now));
        }
        let net = self.view.net_error();
        if net.is_some() != self.net_seen {
            self.net_seen = net.is_some();
            match net {
                Some(e) => eprintln!("[ui] t={:.3} network error shown: {} ({e})", self.secs(now), self.net_text()),
                None => eprintln!("[ui] t={:.3} network error cleared", self.secs(now)),
            }
        }
    }

    pub(crate) fn apply_volume(&mut self, via: &str) {
        self.output_volume(via);
        self.volume_unsaved = Some(Instant::now());
    }

    fn output_volume(&mut self, via: &str) {
        let eff = if self.muted { 0 } else { self.volume };
        self.view.set_volume(eff as f32 / 100.0);
        eprintln!("[ui] t={:.3} volume={}% muted={} output={eff}% via={via}", self.secs(Instant::now()), self.volume, self.muted);
    }

    /// The volume and mute of the last play (REQ-PLAY-034), shared by all services.
    fn restore_volume(&mut self) {
        // Unit tests must not read or write the settings file of the user who runs them.
        if cfg!(test) {
            return self.output_volume("test");
        }
        let (volume, muted, warn) = crate::settings::saved_volume(crate::settings::Settings::load(&crate::settings::file()));
        if let Some(w) = warn {
            eprintln!("[ui] warning: saved volume not used ({w}); default used");
        }
        self.volume = volume;
        self.muted = muted;
        eprintln!("[ui] volume restored={volume} muted={muted}");
        self.output_volume("restore");
    }

    /// Save the volume and mute when the last change is `VOLUME_SAVE_AFTER` old, or at once
    /// (`force`, leaving the play). Returns the time until the save is due.
    fn save_volume(&mut self, now: Instant, force: bool) -> Option<Duration> {
        let at = self.volume_unsaved?;
        let left = (at + VOLUME_SAVE_AFTER).saturating_duration_since(now);
        if !force && !left.is_zero() {
            return Some(left);
        }
        self.volume_unsaved = None;
        if cfg!(test) {
            return None;
        }
        let path = crate::settings::file();
        let r = crate::settings::Settings::load(&path).and_then(|mut s| {
            s.set_int(crate::settings::VOLUME, self.volume.into());
            s.set_bool(crate::settings::MUTED, self.muted);
            s.save(&path)
        });
        match r {
            Ok(()) => eprintln!("[ui] volume saved={} muted={}", self.volume, self.muted),
            Err(e) => eprintln!("[ui] warning: cannot save the volume: {e}"),
        }
        None
    }

    pub(crate) fn step_volume(&mut self, d: i32, via: &str) {
        self.muted = false;
        self.volume = (self.volume + d).clamp(0, 100);
        self.apply_volume(via);
    }

    pub(crate) fn toggle_mute(&mut self, via: &str) {
        self.muted = !self.muted;
        self.apply_volume(via);
    }

    pub(crate) fn toggle_fullscreen(&mut self, via: &'static str) {
        let target = !self.fullscreen;
        if self.windowed {
            eprintln!("[ui] t={:.3} overlay fullscreen={target} via={via}", self.secs(Instant::now()));
            self.overlay_ask = Some(OverlayAsk::Fullscreen(target));
            self.ctx.request_repaint();
            return;
        }
        self.fs_req = Some((Instant::now(), target, via));
        // See `watch_geometry`: X11 restores the saved client area after the exit.
        if target && self.x11 {
            let cur = self.ctx.input(|i| i.viewport().inner_rect);
            self.fs_saved = fs_save(self.fs_check, self.fs_saved, cur);
        }
        self.ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(target));
    }

    /// Move the window with the mouse, out of fullscreen first (REQ-PLAY-044). The window system
    /// takes a maximized window out of that state itself. The play overlay's window is the browse
    /// window's.
    fn drag_window(&mut self, now: Instant) {
        if self.windowed {
            self.overlay_ask = Some(OverlayAsk::Drag);
            self.ctx.request_repaint();
            return;
        }
        if self.fullscreen {
            self.toggle_fullscreen("drag");
            // The window goes where the mouse takes it, not back to its place (`watch_geometry`).
            self.fs_saved = None;
        }
        eprintln!("[ui] t={:.3} window drag start", self.secs(now));
        self.ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }

    /// Start a download of subtitle track `i` unless it is cached or already loading.
    fn request(&mut self, i: usize) {
        if self.cache.contains(i) || self.loading.contains_key(&i) {
            return;
        }
        self.loading.insert(i, Instant::now());
        let (src, lang, tx, ctx) = (self.subs[i].src.clone(), self.subs[i].lang.clone(), self.sub_tx.clone(), self.ctx.clone());
        let r = std::thread::Builder::new().name("subs-load".into()).spawn(move || {
            let r = load_sub(&src, &lang).map_err(|e| format!("{e:#}"));
            let _ = tx.send((i, true, r));
            ctx.request_repaint();
        });
        if let Err(e) = r {
            self.loading.remove(&i);
            let now = Instant::now();
            eprintln!("[ui] t={:.3} subtitles {}: cannot start the download thread: {e}", self.secs(now), self.subs[i].lang);
            self.pick_failed(i, now);
        }
    }

    /// Select a regular track (None = off). The old track stays on screen until the new one
    /// is loaded.
    pub(crate) fn select_sub(&mut self, i: Option<usize>, via: &str) {
        let now = Instant::now();
        if let Some(p) = self.sel {
            self.clear_loading_notice(p, now);
        }
        self.sel = i;
        if via != "default" {
            self.sub_chosen = true;
        }
        if i.is_none() && via != "default" && via != "next" {
            self.sub_off = true;
        }
        let name = i.map_or("關閉", |i| self.subs[i].lang.as_str()).to_string();
        eprintln!("[ui] t={:.3} subtitles={name} via={via}", self.secs(now));
        match i {
            None => self.shown = None,
            Some(i) => {
                self.last_on = Some(i);
                match self.cache.get(i) {
                    Some(t) => {
                        self.shown = Some((i, t.clone()));
                        eprintln!("[ui] t={:.3} subtitles={name} shown (cached) latency=0.0ms", self.secs(now));
                    }
                    None => {
                        self.request(i);
                        // The user's choice is not cached and is downloading (a failed start
                        // has shown the failure notice): show that it is loading.
                        if via != "default" && via != "next" && self.loading.contains_key(&i) {
                            let msg = loading_msg(&self.subs[i].name);
                            eprintln!("[ui] t={:.3} notice: {msg}", self.secs(now));
                            let n = LoadingNotice { track: i, since: now };
                            self.notice = Some((msg, n.notice_at()));
                            self.loading_notice = Some(n);
                        }
                    }
                }
            }
        }
    }

    /// Hide the loading notice of track `i`, if it is the one shown. Compares the track
    /// index: two tracks can have the same language.
    fn clear_loading_notice(&mut self, i: usize, now: Instant) {
        if self.loading_notice.is_some_and(|n| n.is_for(i)) {
            self.loading_notice = None;
            if self.notice.take().is_some() {
                eprintln!("[ui] t={:.3} notice hidden", self.secs(now));
            }
        }
    }

    /// Track `i` did not load (download failed, timed out, or did not start). When it is the
    /// selected track, the menu goes back to the track on screen and a failure notice shows.
    fn pick_failed(&mut self, i: usize, now: Instant) {
        let shown = self.shown.as_ref().map(|(j, _)| *j);
        let Some(back) = failed_pick(self.sel, self.cache.contains(i), i, shown) else { return };
        self.loading.remove(&i);
        self.clear_loading_notice(i, now);
        self.sel = back;
        let lang = &self.subs[i].name;
        let back = back.map_or("關閉", |j| self.subs[j].lang.as_str());
        eprintln!("[ui] t={:.3} subtitles={back} via=load-failed (menu restored; notice shown)", self.secs(now));
        let msg = format!("字幕 {lang} 載入失敗");
        eprintln!("[ui] t={:.3} notice: {msg}", self.secs(now));
        self.notice = Some((msg, now));
    }

    fn poll_subs(&mut self) {
        while let Ok((i, from_request, r)) = self.sub_rx.try_recv() {
            let asked = if from_request { self.loading.remove(&i) } else { self.loading.get(&i).copied() };
            let now = Instant::now();
            let lang = self.subs[i].lang.clone();
            match r {
                Ok(t) => {
                    if self.cache.contains(i) {
                        continue; // loaded twice (prefetch and a request)
                    }
                    let t = Arc::new(t);
                    let keep = [self.shown.as_ref().map(|(j, _)| *j), self.sel, self.forced, self.sub_default];
                    for j in self.cache.insert(i, t.clone(), &keep.into_iter().flatten().collect::<Vec<_>>()) {
                        eprintln!("[ui] subtitles: evict {}", self.subs[j].lang);
                    }
                    if self.sel == Some(i) {
                        self.clear_loading_notice(i, now);
                        self.shown = Some((i, t.clone()));
                        let ms = asked.map_or(0.0, |a| (now - a).as_secs_f64() * 1000.0);
                        eprintln!("[ui] t={:.3} subtitles={lang} shown cues={} latency={ms:.1}ms", self.secs(now), t.cues().len());
                    }
                }
                Err(e) => {
                    let via = if from_request { "request" } else { "prefetch" };
                    eprintln!("[ui] t={:.3} subtitles {lang}: load failed via={via} ({e}); keeping the previous track", self.secs(now));
                    // A failed prefetch of the selected track counts too: the request for it
                    // returned early (or is still running) and shows no failure itself.
                    self.pick_failed(i, now);
                }
            }
        }
        // The loading notice is due to be hidden: the download took too long.
        let now = Instant::now();
        if let Some(n) = self.loading_notice
            && n.timed_out(now)
        {
            eprintln!("[ui] t={:.3} subtitles {}: still loading after {}s; giving up", self.secs(now), self.subs[n.track].lang, LOADING_MAX.as_secs());
            self.clear_loading_notice(n.track, now);
            self.pick_failed(n.track, now);
        }
    }

    pub(crate) fn toggle_subs(&mut self, via: &str) {
        if self.sel.is_some() {
            self.select_sub(None, via);
        } else {
            let i = self.last_on.or_else(|| self.order.iter().copied().find(|&i| !self.subs[i].forced));
            if let Some(i) = i {
                self.select_sub(Some(i), via);
            }
        }
    }

    // ---- input ----

    /// Run the due `NFVIEW_UI_SCRIPT` actions (test input on a display without an input
    /// device; syntax at `parse_script`). Runs before `keys`, so a `key=` action goes through
    /// the same path as a real key press.
    fn run_script(&mut self, now: Instant) {
        while self.script.front().is_some_and(|(at, _)| now - self.t0 >= *at) {
            let (_, a) = self.script.pop_front().unwrap();
            eprintln!("[ui] t={:.3} script {a}", self.secs(now));
            let (verb, arg) = a.split_once('=').unwrap_or((a.as_str(), ""));
            match verb {
                "key" => match key_arg(arg) {
                    Some((key, modifiers)) => self.ctx.input_mut(|i| {
                        i.events.push(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers })
                    }),
                    None => eprintln!("[ui] script: unknown key {arg}"),
                },
                "menu" => match arg {
                    "subs" => self.open_menu(MenuKind::Subs),
                    "audio" => self.open_menu(MenuKind::Audio),
                    "panel" => self.toggle_panel("script"),
                    "speed" => self.open_menu(MenuKind::Speed),
                    "quality" => self.open_menu(MenuKind::Quality),
                    _ => eprintln!("[ui] script: unknown menu {arg}"),
                },
                "seek" => match arg.parse::<f64>() {
                    Ok(t) if t.is_finite() => self.seek_to(t, "click"),
                    _ => eprintln!("[ui] script: bad seek time {arg}"),
                },
                "track" => match self.title_audio.iter().position(|l| l == arg) {
                    Some(i) => self.menu_pick(MenuKind::Audio, i, "script"),
                    None => eprintln!("[ui] script: no audio track {arg} in the menu"),
                },
                "shot" => {
                    shot(&self.ctx, arg, self.test_content, "ui", self.t0);
                }
                "move" | "tap" | "rtap" => match point_arg(arg) {
                    Some(pos) => {
                        if verb == "move" {
                            self.inject.push_back(vec![Event::PointerMoved(pos)]);
                        } else {
                            let button = if verb == "rtap" { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
                            self.inject.extend(tap_events(pos, button));
                        }
                        // The events go in at the next frame (`raw_input`): make one now.
                        self.ctx.request_repaint();
                    }
                    None => eprintln!("[ui] script: bad point {arg}"),
                },
                "drag" => match drag_arg(arg) {
                    Some((pos, d)) => {
                        self.inject.extend(drag_events(pos, d));
                        // The events go in at the next frame (`raw_input`): make one now.
                        self.ctx.request_repaint();
                    }
                    None => eprintln!("[ui] script: bad drag {arg}"),
                },
                // The window loses or gets the keyboard focus (right-click menu `reason=focus`).
                "window-focus" => match arg {
                    "on" | "off" => {
                        self.inject.push_back(vec![Event::WindowFocused(arg == "on")]);
                        self.ctx.request_repaint();
                    }
                    _ => eprintln!("[ui] script: bad window-focus {arg}"),
                },
                "maximize" => match arg {
                    "on" | "off" => self.ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(arg == "on")),
                    _ => eprintln!("[ui] script: bad maximize {arg}"),
                },
                "wheel" => match wheel_arg(arg) {
                    Some((pos, dy)) => {
                        self.inject.extend(wheel_events(pos, dy));
                        // The events go in at the next frame (`raw_input`): make one now.
                        self.ctx.request_repaint();
                    }
                    None => eprintln!("[ui] script: bad wheel {arg}"),
                },
                "sub" if arg == "off" => self.menu_pick(MenuKind::Subs, 0, "script"),
                "sub" => match self.order.iter().rposition(|&i| self.subs[i].lang == arg) {
                    Some(k) => self.menu_pick(MenuKind::Subs, k + 1, "script"),
                    None => eprintln!("[ui] script: no subtitle {arg} in the menu"),
                },
                _ => eprintln!("[ui] script: unknown action {a}"),
            }
        }
    }

    /// `Esc` with no menu open (`player_keys`).
    pub(crate) fn escape_key(&mut self) {
        if self.fullscreen {
            self.toggle_fullscreen("Esc");
        } else if self.windowed && self.overlay_max {
            self.overlay_ask = Some(OverlayAsk::Card);
            self.ctx.request_repaint();
        } else if self.embedded {
            self.close("Esc");
        } else if self.e123() {
            self.leave_error("Esc");
        }
    }

    pub(crate) fn enter_key(&mut self) {
        if self.e123() {
            self.press_retry("Enter");
        }
    }

    pub(crate) fn quit_key(&mut self) {
        if self.embedded {
            return self.close("Q");
        }
        eprintln!("[ui] t={:.3} quit via=Q", self.secs(Instant::now()));
        self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// An ad plays (`set_ad_stage`).
    pub(crate) fn in_ad(&self) -> bool {
        self.ad_stage.is_some()
    }

    /// Track the real fullscreen state and log each change with its latency.
    fn watch_fullscreen(&mut self, now: Instant) {
        if self.windowed {
            return; // `set_overlay`
        }
        let (fs, inner, outer) = self.ctx.input(|i| (i.viewport().fullscreen.unwrap_or(false), i.viewport().inner_rect, i.viewport().outer_rect));
        let size = self.ctx.input(|i| i.viewport_rect().size());
        if fs == self.fullscreen {
            self.watch_geometry(now, inner, outer, size);
            return;
        }
        self.fullscreen = fs;
        self.fs_changed = Some(now);
        self.geom = None;
        let (via, ms) = match self.fs_req.take() {
            Some((at, target, via)) if target == fs => (via, format!("{:.1}ms", (now - at).as_secs_f64() * 1000.0)),
            _ => ("window-manager", "n/a".to_string()),
        };
        if fs && via == "window-manager" {
            self.fs_saved = None; // not entered by us: nothing saved for this exit
        }
        self.fs_check = !fs && self.fs_saved.is_some();
        eprintln!("[ui] t={:.3} epoch={:.3} fullscreen={fs} via={via} latency={ms} inner={} outer={}", self.secs(now), epoch(), rect_str(inner), rect_str(outer));
        self.last_move = now;
    }

    /// For GEOMETRY_LOG after a fullscreen change, log each change of the window rectangles
    /// (the `fullscreen=` line shows them before the window manager has moved the window).
    ///
    /// X11 (DEF-X11-FS-POS): on KWin/XWayland the client window is not nested in a frame
    /// window, so winit 0.30 sets the frame extents to 0 and its outer position is the client
    /// area position. winit saves that position when it enters fullscreen and sends it back as
    /// the window position (ConfigureWindow x/y) when it leaves. KWin places the frame there
    /// (NorthWest gravity), so the client area ends one title bar lower after each exit. When
    /// the window is placed, move it back: the frame extents are `now - entry` (winit asked for
    /// the client area position at the fullscreen request, `entry`), so ask for the position
    /// `saved - extents`, and KWin puts the client area at `saved`. `entry` differs from `saved`
    /// when fullscreen was entered again before the last restore (TD-X11-FS-RAPID).
    fn watch_geometry(&mut self, now: Instant, inner: Option<Rect>, outer: Option<Rect>, size: Vec2) {
        let Some(at) = self.fs_changed else { return };
        if now - at > GEOMETRY_LOG {
            self.fs_check = false;
            return;
        }
        let last = self.geom;
        if last.is_none_or(|(gi, go, gs, _)| (gi, go, gs) != (inner, outer, size)) {
            self.geom = Some((inner, outer, size, now));
            eprintln!("[ui] t={:.3} geometry fs={} size={}x{} inner={} outer={}", self.secs(now), self.fullscreen, size.x, size.y, rect_str(inner), rect_str(outer));
        } else if self.fs_check
            && last.is_some_and(|(.., since)| now - since >= SETTLE)
            // Entering fullscreen again (TD-X11-FS-RAPID): no restore now; the next exit restores.
            && !matches!(self.fs_req, Some((_, true, _)))
        {
            self.fs_check = false;
            // Only once the window has its size from before fullscreen again.
            if let (Some((saved, entry)), Some(inner)) = (self.fs_saved.take(), inner)
                && (inner.size() - saved.size()).length() <= 1.0
                && let Some(to) = restore_target(saved.min, entry, inner.min)
            {
                eprintln!("[ui] t={:.3} restore position via=x11 saved={},{} now={},{} request={},{}", self.secs(now), saved.min.x, saved.min.y, inner.min.x, inner.min.y, to.x, to.y);
                self.ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(to));
            }
        }
        if self.fs_check {
            self.ctx.request_repaint_after(SETTLE);
        }
    }

    // ---- drawing ----

    /// Subtitles above the control bar (REQ-UX-026): the subtitle shapes painted on `layer`
    /// since `start`, moved up as one block when the bar shows (`bar_top`), so the lowest row
    /// ends `SUB_BAR_GAP` above the bar. Bar hidden: not moved, so they are where they were
    /// before the bar showed. Gives the subtitle area after the move (None: nothing painted).
    fn lift_subs(&self, layer: LayerId, start: ShapeIdx, bar_top: Option<f32>) -> Option<Rect> {
        let ppp = self.ctx.pixels_per_point();
        self.ctx.graphics_mut(|g| {
            let list = g.entry(layer);
            let end = list.next_idx();
            let area = list.all_entries().skip(start.0).map(|c| c.shape.visual_bounding_rect()).filter(|r| r.is_positive()).fold(Rect::NOTHING, |a, r| a.union(r));
            if !area.is_positive() {
                return None;
            }
            let dy = bar_top.map_or(0.0, |top| sub_lift(area.bottom(), top, ppp));
            if dy > 0.0 {
                list.transform_range(start, end, TSTransform::from_translation(Vec2::new(0.0, -dy)));
            }
            Some(area.translate(Vec2::new(0.0, -dy)))
        })
    }

    /// Short message at the top of the video area.
    fn draw_notice(&self, ui: &egui::Ui, area: Rect, msg: &str) {
        let galley = ui.painter().layout_no_wrap(msg.to_string(), FontId::proportional(FONT_NOTICE), Color32::WHITE);
        let rect = Rect::from_center_size(Pos2::new(area.center().x, area.top() + 40.0), galley.size() + Vec2::new(28.0, 16.0));
        ui.painter().rect_filled(rect, RADIUS_NOTICE, NOTICE_BG);
        ui.painter().galley(rect.min + Vec2::new(14.0, 8.0), galley, Color32::WHITE);
    }

    /// The E123 message with the retry and close (embedded: back) buttons. While the countdown
    /// runs, the retry button shows the seconds left and a press arms it.
    fn draw_e123(&mut self, ui: &mut egui::Ui, msg: &str, now: Instant) {
        let Some(g) = self.retry else { return };
        let area = ui.max_rect();
        let galley = ui.painter().layout(msg.to_string(), FontId::proportional(FONT_E123), Color32::WHITE, area.width() * 0.8);
        let btn = E123_BUTTON;
        let (gap, pad) = (E123_GAP, E123_PAD);
        let inner = Vec2::new(galley.size().x.max(btn.x * 2.0 + gap), galley.size().y + gap + btn.y);
        let rect = Rect::from_center_size(area.center(), inner + pad * 2.0);
        ui.painter().rect_filled(rect, RADIUS_E123, E123_BG);
        ui.painter().galley(Pos2::new(rect.center().x - galley.size().x / 2.0, rect.top() + pad.y), galley, Color32::WHITE);
        let y = rect.bottom() - pad.y - btn.y;
        let left = g.left(now);
        let label = match left {
            Some(d) if g.armed() => format!("{} 秒後重試", d.as_secs_f64().ceil()),
            Some(d) => format!("重試（{} 秒）", d.as_secs_f64().ceil()),
            None => "重試（Enter）".to_string(),
        };
        let back = if self.embedded { "返回（Esc）" } else { "關閉（Esc）" };
        let button = |t: &str| egui::Button::new(egui::RichText::new(t).size(FONT_E123_BUTTON));
        if ui.put(Rect::from_min_size(Pos2::new(rect.center().x - gap / 2.0 - btn.x, y), btn), button(&label)).clicked() {
            self.press_retry("click");
        }
        if ui.put(Rect::from_min_size(Pos2::new(rect.center().x + gap / 2.0, y), btn), button(back)).clicked() {
            self.leave_error("click");
        }
        if let Some(d) = left {
            // Repaint when the shown second changes (and when the countdown ends).
            let frac = (d.as_nanos() % 1_000_000_000) as u64;
            self.ctx.request_repaint_after(if frac == 0 { Duration::from_secs(1) } else { Duration::from_nanos(frac) });
        }
    }

    fn draw_error(&self, ui: &egui::Ui, msg: &str) {
        draw_message(ui, msg);
    }

    /// `Config::exit_on_error`: close the window `ERROR_EXIT_AFTER` after the error is shown
    /// (REQ-PLAY-087). The caller then finishes the engine (license end, REQ-PLAY-090).
    fn exit_after_error(&mut self, now: Instant) {
        let first = self.error_exit.since.is_none();
        match self.error_exit.poll(now) {
            ErrorExitStep::Stay => {}
            ErrorExitStep::Wait(d) => {
                if first {
                    eprintln!("[ui] t={:.3} playback error shown; closing in {} s (exit_on_error)", self.secs(now), ERROR_EXIT_AFTER.as_secs());
                }
                self.ctx.request_repaint_after(d);
            }
            ErrorExitStep::Close => {
                if self.error_exit.first_close() {
                    eprintln!("[ui] t={:.3} closing after the playback error (exit_on_error)", self.secs(now));
                }
                if self.embedded {
                    self.close("error");
                } else {
                    self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }
}

// ---- end of the title in the browse window (DEF-PLAY-END-MOVIE) ----

/// What the player does at the end of the streams (`View::ended`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EndStep {
    /// Nothing here: not at the end, the standalone player (the last frame stays, play =
    /// replay, REQ-PLAY-014), or an episode with a next one (`player_next` plays it, or the
    /// last frame stays after "觀看片尾").
    Stay,
    /// A movie in the browse window: the post-play screen (REQ-UX-034, lead decision 110).
    PostPlay,
    /// The last episode of a show in the browse window: back to the details page
    /// (REQ-BRW-022 [待觀察]).
    Close,
    /// A YouTube video with a next one in its playlist: the browse window plays it at once
    /// (REQ-YT-092).
    PlayOn,
}

/// `has_next`: `None` for a movie, else whether the show has an episode after this one.
/// `plays_on`: `Player::set_plays_on`.
pub(crate) fn end_step(embedded: bool, ended: bool, has_next: Option<bool>, plays_on: bool) -> EndStep {
    match (embedded && ended, has_next) {
        (true, None) if plays_on => EndStep::PlayOn,
        (false, _) | (true, Some(true)) => EndStep::Stay,
        (true, None) => EndStep::PostPlay,
        (true, Some(false)) => EndStep::Close,
    }
}

/// An ad stage (`Player::set_ad_stage`) cannot be sought: drag, click, arrow keys, digits and the
/// 10 s buttons all end in `Player::seek_to`, which asks this (REQ-YT-081).
pub(crate) fn ad_blocks_seek(ad_stage: Option<(usize, usize)>) -> bool {
    ad_stage.is_some()
}

/// A key on the post-play screen: close the player with this `via`. `Esc` and `Enter` (the
/// only button) go back to the page before the play; `Q` ends the program (`QUIT`).
pub(crate) fn post_play_key(k: Key) -> Option<&'static str> {
    match k {
        Key::Escape => Some("Esc"),
        Key::Enter => Some("post-play-Enter"),
        Key::Q => Some(QUIT),
        _ => None,
    }
}

/// `PlayerState::Closed` via: `Q` on the post-play screen. The caller finishes the engine
/// (license released), then ends the program.
pub const QUIT: &str = "quit";

/// The button of the post-play screen: text, size, and margin from the top left corner.
const POST_PLAY_TEXT: &str = "返回瀏覽（Esc）";
/// Repaint interval of the post-play screen with no input (progress reports and the script
/// have their own times).
const POST_PLAY_WAIT: Duration = Duration::from_secs(1);

impl Player {
    /// At the end of the streams: the post-play screen for a movie, back to the details page
    /// after the last episode (`end_step`). The post-play screen stays with no time limit; the
    /// engine (and its license) stays as while paused, until the player closes.
    fn watch_end(&mut self, now: Instant) {
        if self.post_play.is_some() || self.closed.is_some() {
            return;
        }
        if self.ad_stage.is_some() {
            if self.view.ended() && self.ad_error().is_none() {
                self.end_ad_stage("ended");
            }
            return;
        }
        // A trailer ends as the last episode does: back to the details page.
        let has_next = if self.close_at_end { Some(false) } else { self.next.as_ref().map(|n| n.has_next()) };
        let pos = self.view.position().unwrap_or(0.0);
        match end_step(self.embedded, self.view.ended(), has_next, self.plays_on) {
            EndStep::Stay => {}
            EndStep::PostPlay => {
                self.post_play = Some(now);
                self.menu = None;
                self.drag = None;
                eprintln!("[ui] t={:.3} epoch={:.3} post-play screen shown pos={pos:.3} (back button only; license kept until back)", self.secs(now), epoch());
            }
            EndStep::Close => {
                let what = if self.close_at_end { "trailer" } else { "last episode" };
                eprintln!("[ui] t={:.3} {what} ended pos={pos:.3}; back to the details page", self.secs(now));
                self.close("ended");
            }
            EndStep::PlayOn => {
                eprintln!("[ui] t={:.3} ended pos={pos:.3}; the next video of the playlist", self.secs(now));
                self.close_for_video("ended");
            }
        }
    }

    /// One pass of the post-play screen: no video, no control bar, only the back button at
    /// the top left. Keys: `post_play_key`; other keys do nothing.
    fn post_play_pass(&mut self, ui: &mut egui::Ui, over: bool, now: Instant) {
        if over {
            // Ctrl-C: the engine stopped (`end_play` names it).
            self.close("ended");
            return;
        }
        let keys = [Key::Escape, Key::Enter, Key::Q];
        let hit = keys.into_iter().find(|k| self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, *k)));
        if self.windowed && hit == Some(Key::Escape) && (self.fullscreen || self.overlay_max) {
            return self.escape_key();
        }
        // `Backspace` closes the play overlay on every screen (REQ-YT-152 (e)).
        let back = self.windowed && self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Backspace));
        if let Some(via) = hit.and_then(post_play_key).or(back.then_some("Backspace")) {
            self.leave_post_play(via, now);
            return;
        }
        ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::BLACK);
        if draw_back_to_browse(ui) {
            self.leave_post_play("post-play-click", now);
            return;
        }
        let mut wait = POST_PLAY_WAIT;
        if let Some(d) = self.report.as_ref().and_then(PlayReport::wake_in) {
            wait = wait.min(d);
        }
        self.ctx.request_repaint_after(wait);
    }

    fn leave_post_play(&mut self, via: &'static str, now: Instant) {
        let shown = self.post_play.map_or(0.0, |at| (now - at).as_secs_f64());
        eprintln!("[ui] t={:.3} post-play screen left via={via} shown_s={shown:.1}", self.secs(now));
        self.close(via);
    }
}

/// The "返回瀏覽" button at the top left of `ui` (the post-play screen, and the error screen of the
/// play overlay). True: clicked.
pub fn draw_back_to_browse(ui: &egui::Ui) -> bool {
    let area = ui.max_rect();
    let galley = ui.painter().layout_no_wrap(POST_PLAY_TEXT.to_string(), FontId::proportional(FONT_POST_PLAY), Color32::WHITE);
    let w = POST_PLAY_PAD + POST_PLAY_ARROW + galley.size().x + POST_PLAY_PAD;
    let r = Rect::from_min_size(area.min + Vec2::splat(POST_PLAY_MARGIN), Vec2::new(w, POST_PLAY_HEIGHT));
    let resp = ui.interact(r, Id::unique("post-play-back"), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, RADIUS_POST_PLAY, if resp.hovered() { POST_PLAY_HOVER } else { POST_PLAY_BG });
    let c = Pos2::new(r.left() + POST_PLAY_PAD + POST_PLAY_ARROW / 2.0 - 2.0, r.center().y);
    let s = Stroke::new(2.0, Color32::WHITE);
    p.line_segment([Pos2::new(c.x - 7.0, c.y), Pos2::new(c.x + 7.0, c.y)], s);
    p.line_segment([Pos2::new(c.x - 7.0, c.y), Pos2::new(c.x - 1.0, c.y - 6.0)], s);
    p.line_segment([Pos2::new(c.x - 7.0, c.y), Pos2::new(c.x - 1.0, c.y + 6.0)], s);
    p.galley(Pos2::new(r.left() + POST_PLAY_PAD + POST_PLAY_ARROW, r.center().y - galley.size().y / 2.0), galley, Color32::WHITE);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// A message box in the middle of `ui` (error messages on the video).
pub fn draw_message(ui: &egui::Ui, msg: &str) {
    let area = ui.max_rect();
    let galley = ui.painter().layout(msg.to_string(), FontId::proportional(FONT_MESSAGE), Color32::WHITE, area.width() * 0.8);
    let rect = Rect::from_center_size(area.center(), galley.size() + Vec2::new(32.0, 24.0));
    ui.painter().rect_filled(rect, RADIUS_MESSAGE, MESSAGE_BG);
    ui.painter().galley(rect.min + Vec2::new(16.0, 12.0), galley, Color32::WHITE);
}

/// Background of the playback screen.
pub const CLEAR: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// The player in a window of its own (`run`).
struct Standalone(Player);

impl eframe::App for Standalone {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        CLEAR
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        crate::theme::log_window_inner(ui.ctx());
        self.0.update(ui, frame);
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.0.raw_input(raw);
    }
}

impl Player {
    /// One pass: input, video, subtitles, control bar, repaint plan.
    pub fn update(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) -> PlayerState {
        self.step(ui, frame.wgpu_render_state())
    }

    /// [`Self::update`] without a window of eframe ([`Self::over`]).
    pub fn update_over(&mut self, ui: &mut egui::Ui) -> PlayerState {
        self.step(ui, None)
    }

    fn step(&mut self, ui: &mut egui::Ui, rs: Option<&egui_wgpu::RenderState>) -> PlayerState {
        if let Some(tell) = self.quality.as_ref().and_then(|q| q.viewport.as_ref()) {
            let size = if self.windowed { self.overlay_size } else { ui.ctx().content_rect().size() };
            let now = (size.x.round() as i32, size.y.round() as i32);
            if now.0 > 0 && now.1 > 0 && self.viewport_sent != Some(now) {
                self.viewport_sent = Some(now);
                tell(now.0, now.1);
            }
        }
        if self.closed.is_none() && !self.retrying && !self.stage_done {
            self.pass(ui, rs);
        }
        if self.closed.is_some() || self.retrying || self.stage_done {
            // Closed before the first frame (`Esc`, the back button).
            self.loading_hide("cancel");
        }
        match self.closed {
            Some(via) => PlayerState::Closed(via),
            None if self.stage_done => PlayerState::NextStage,
            None if self.retrying && self.reopening => PlayerState::Reopen,
            None if self.retrying => PlayerState::Retry,
            None => PlayerState::Running,
        }
    }

    /// `move=` and `tap=` input of the script (`run_script`): one group per frame, ahead of the
    /// frame's own input; then the right-click menu (presses outside it, the window focus, the
    /// wheel; no menu open: the input is not changed). For the window's `raw_input_hook` (the
    /// browse window's too, while it plays).
    pub fn raw_input(&mut self, raw: &mut egui::RawInput) {
        if let Some(group) = self.inject.pop_front() {
            raw.events.extend(group);
            self.ctx.request_repaint();
        }
        self.ctxmenu.raw_input_except(&mut raw.events, |p| on_window_button(&self.ctx, p));
        if self.windowed {
            self.menu_press(&mut raw.events);
        }
    }

    /// The play overlay with a menu open: a press outside the menu, on the page or on the overlay,
    /// closes it and goes to no one, nor does its release (REQ-YT-152 (k)). In the raw input,
    /// because the page is not the player's. Not in fullscreen, where no page shows: `VideoPointer`
    /// closes the menu there, and the control bar works. Not on the window buttons either: they
    /// work at once (REQ-YT-152 (i)).
    fn menu_press(&mut self, events: &mut Vec<Event>) {
        // The error screen draws no menu. In fullscreen a release may still be due: the press was
        // before it.
        let mut open = self.menu.is_some() && !self.fullscreen && !self.stopped_on_error();
        let was = open;
        events.retain(|e| match e {
            Event::PointerButton { pos, button, pressed: true, .. } => {
                let outside = open && !self.menu_rect.is_some_and(|r| r.contains(*pos)) && !on_window_button(&self.ctx, *pos);
                if outside {
                    open = false;
                    self.menu_swallow = Some(*button);
                } else if self.menu_swallow == Some(*button) {
                    // The release of the last one never came.
                    self.menu_swallow = None;
                }
                !outside
            }
            Event::PointerButton { button, pressed: false, .. } if self.menu_swallow == Some(*button) => {
                self.menu_swallow = None;
                false
            }
            _ => true,
        });
        if was && !open {
            self.close_menu("click-outside");
        }
    }

    /// The right-click menu can be open: the video shows (not the loading screen of the start,
    /// REQ-UX-070), with no panel, speed menu, episode panel, countdown, prompt, error screen or
    /// post-play screen (`docs/design/UX-CONTEXT-MENU-PLAYER.md`).
    fn ctx_ok(&self) -> bool {
        self.closed.is_none() && !self.retrying && !self.start_loading && self.post_play.is_none() && !self.stopped_on_error() && self.menu.is_none() && !self.next.as_ref().is_some_and(|n| n.overlay_open())
    }

    /// The menu items, their text from the state now (REQ-UX-076).
    fn context_items(&self) -> Vec<crate::context_menu::Item> {
        use crate::context_menu::Item;
        let play = self.view.is_paused() || self.view.ended();
        let mut items = vec![Item::new("pause", if play { "播放" } else { "暫停" })];
        // No audio and subtitle panel in an ad (design `Y-ADS-PLAY.md`, section 2).
        if !self.in_ad() {
            items.push(Item::new("tracks", "音軌與字幕"));
        }
        items.push(Item::new("fullscreen", if self.fullscreen { "離開全螢幕" } else { "全螢幕" }));
        items.push(Item::new("back", "返回"));
        items
    }

    /// After the video, the control bar and the overlays: open the menu on a right click on the
    /// video (not on `controls`), or at the video's top left on the menu key; draw it.
    fn context_frame(&mut self, video: &egui::Response, area: Rect, controls: &[Rect], now: Instant) {
        if self.ctx_ok() {
            let at = video.secondary_clicked().then(|| self.ctx.input(|i| i.pointer.press_origin().or(i.pointer.interact_pos()))).flatten();
            if let Some(p) = at.filter(|p| !controls.iter().any(|r| r.contains(*p))) {
                let items = self.context_items();
                self.ctxmenu.open(&self.ctx, "player", items, p, area, false, ());
            }
            if self.ctxmenu.take_key_open() {
                let items = self.context_items();
                self.ctxmenu.open(&self.ctx, "player", items, area.min, area, true, ());
            }
        }
        if let Some(((), code)) = self.ctxmenu.draw(&self.ctx) {
            self.context_pick(code, now);
        }
    }

    /// Run a picked menu item: the same function as its key or button (REQ-UX-076).
    fn context_pick(&mut self, code: &str, now: Instant) {
        match code {
            "pause" => self.toggle_pause("context", now),
            "tracks" if self.in_ad() => {}
            "tracks" => self.toggle_panel("context"),
            "fullscreen" => self.toggle_fullscreen("context"),
            // The back button; the window of its own has none: `Q` there.
            "back" if self.embedded => self.close("context"),
            "back" => {
                eprintln!("[ui] t={:.3} quit via=context", self.secs(Instant::now()));
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            _ => {}
        }
    }

    /// Embedded player: back to the browse page. Leaves fullscreen first, but not in the play
    /// overlay (`windowed`), which goes or keeps its state for the next video.
    pub(crate) fn close(&mut self, via: &'static str) {
        if self.fullscreen && !self.windowed {
            self.toggle_fullscreen(via);
            self.closed_fs = true;
        }
        eprintln!("[ui] t={:.3} back via={via}", self.secs(Instant::now()));
        self.closed = Some(via);
    }

    /// Progress reports (B4-WIRE): ticked on each pass; the caller finishes them.
    pub fn set_report(&mut self, r: PlayReport) {
        self.report = Some(r);
    }

    /// X11, embedded player closed in fullscreen: the restore step of `watch_geometry` for the
    /// caller to run after the player is gone (B3-PLAY review N1). None on Wayland, or when
    /// the player was not in fullscreen.
    pub fn take_fs_restore(&mut self) -> Option<FsRestore> {
        if !(self.x11 && self.closed_fs) {
            return None;
        }
        let (saved, entry) = self.fs_saved.take()?;
        Some(FsRestore::leave((saved, entry)))
    }

    fn pass(&mut self, ui: &mut egui::Ui, rs: Option<&egui_wgpu::RenderState>) {
        let now = Instant::now();
        let t = self.view.tick();
        let paused_at_tick = self.view.is_paused();
        if let Some(r) = &self.report {
            let v = &self.view;
            // No position before the first frame: a start seek gives a position before any
            // play, and an attempt without a license (E123) never shows a frame.
            let position_s = self.video.video_rect(Rect::ZERO).and(v.position());
            r.tick(Snapshot { position_s, paused: v.is_paused(), ended: v.ended(), audio_track: v.audio_track(), seeks: self.seeks });
        }
        if self.stage_over.as_ref().is_some_and(|o| o.load(std::sync::atomic::Ordering::SeqCst)) {
            // The frame of this tick may be past the end of the stage: it is not drawn. The pause
            // stops the sound now, not when the engine is finished.
            eprintln!("[ui] t={:.3} stage over pos={:.3}", self.secs(now), self.view.position().unwrap_or(0.0));
            self.view.pause(true);
            self.stage_done = true;
            return;
        }
        if let Some((w, h)) = self.view.picture() {
            if self.video.video_rect(Rect::ZERO).is_none() {
                eprintln!("[ui] t={:.3} epoch={:.3} first frame (picture under the UI layer)", self.secs(now), epoch());
                self.loading_hide("frame");
            }
            self.video.set_outside(w, h);
        }
        if let (Some(f), Some(rs)) = (&t.frame, rs) {
            if self.video.video_rect(Rect::ZERO).is_none() {
                eprintln!("[ui] t={:.3} epoch={:.3} first frame (control bar shown since the first pass)", self.secs(now), epoch());
                self.loading_hide("frame");
            }
            self.video.upload(rs, f.width, f.height, &f.data);
            if let Some(at) = self.seek_frame.take() {
                let pos = self.view.position().unwrap_or(0.0);
                eprintln!("[ui] t={:.3} seek frame shown pts={:.3} bar={} pos={pos:.3} latency={:.0}ms", self.secs(now), f.ts as f64 / 1e6, fmt_time(pos), (now - at).as_secs_f64() * 1000.0);
            }
        }
        self.log_step();
        self.watch_expired(now);
        if !self.clock_seen && self.view.position().is_some() {
            self.clock_seen = true;
            eprintln!("[ui] t={:.3} epoch={:.3} clock started (audio playing)", self.secs(now), epoch());
        }
        self.poll_list();
        self.poll_subs();
        self.log_events(now);
        self.watch_state(now);
        self.watch_fullscreen(now);
        // The mouse on the page next to the overlay does not show the control bar.
        let here = |i: &egui::InputState| !self.windowed || i.pointer.latest_pos().is_some_and(|p| ui.max_rect().contains(p));
        if self.ctx.input(|i| here(i) && i.events.iter().any(|e| matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. }))) {
            self.last_move = now;
        }
        self.run_script(now);
        // The right-click menu takes the keys first (REQ-UX-073), before the panels, the
        // skip button and the shortcuts.
        let can = self.ctx_ok();
        if !can {
            self.ctxmenu.close(crate::context_menu::Reason::Focus);
        }
        if let Some(((), code)) = self.ctxmenu.keys(&self.ctx, can) {
            self.context_pick(code, now);
        }
        self.next_pass(now);
        self.watch_end(now);
        if self.closed.is_some() {
            return;
        }
        if self.post_play.is_some() {
            self.post_play_pass(ui, t.wait.is_none(), now);
            return;
        }
        self.skip_pass(now);
        self.keys();
        if self.retry.is_some_and(|g| g.due(now)) && self.e123() {
            self.start_retry("countdown", now);
        }
        if self.closed.is_some() || self.retrying {
            return;
        }

        let area = ui.max_rect();
        self.video.paint(ui);
        let net = self.view.net_error();
        if net.is_some() || self.view.error().is_some() {
            // An error before the first frame: its message instead of the spinner.
            self.loading_hide("error");
        }
        if let Some(msg) = self.view.error().filter(|m| net.as_ref() != Some(m)) {
            let msg = self.error_text(msg);
            if self.e123() {
                // E123 with the retry button (G7-RETRY).
                self.draw_e123(ui, &msg, now);
            } else {
                // Stopped on an error: keep the window open with the message (REQ-PLAY-083).
                self.draw_error(ui, &msg);
            }
            if let Some((at, _)) = self.script.front() {
                self.ctx.request_repaint_after((self.t0 + *at).saturating_duration_since(now));
            }
            self.exit_after_error(now);
            return;
        }
        let (show_bar, idle) = self.watch_bar(now);
        // Before the first frame of a start from the browse window: the spinner, no bar
        // (REQ-UX-070).
        if self.start_loading {
            paint_loading(ui, area, false);
        }
        let show_bar = show_bar && !self.start_loading;
        let bar = bar_rect(area);
        let mut sub_area = None;
        let vrect = self.video.video_rect(area);
        if self.layout_log && let (Some(r), Some((tw, th))) = (vrect, self.video.tex_size()) {
            let line = format!("[ui] layout video rect={:.0},{:.0},{:.0},{:.0} tex={tw}x{th}", r.min.x, r.min.y, r.width(), r.height());
            if line != self.video_layout {
                eprintln!("{line}");
                self.video_layout = line;
            }
        }
        if let (Some(vr), Some(pos)) = (vrect, self.view.position()) {
            let mut cues: Vec<&subs::Cue> = Vec::new();
            let regular = self.shown.as_ref().map(|(_, t)| t.clone());
            let forced = if self.sel.is_none() { self.forced.and_then(|f| self.cache.peek(f).cloned()) } else { None };
            let tw = crate::subs_twterms::enabled();
            if let Some(t) = &regular {
                cues.extend(t.at_alt(pos, tw));
                if let (Some(at), Some(c)) = (self.seek_cue, cues.first()) {
                    self.seek_cue = None;
                    eprintln!("[ui] t={:.3} subtitles after seek: cue {:.3}-{:.3} shown pos={pos:.3} latency={:.0}ms", self.secs(now), c.start, c.end, (now - at).as_secs_f64() * 1000.0);
                }
            }
            if let Some(t) = &forced {
                cues.extend(t.at_alt(pos, tw));
            }
            let layer = ui.layer_id();
            let start = self.ctx.graphics(|g| g.get(layer).map_or(ShapeIdx(0), |l| l.next_idx()));
            subs_render::paint_with(ui.painter(), vr, &cues, self.sub_bg_opacity);
            sub_area = self.lift_subs(layer, start, show_bar.then_some(bar.top()));
        }
        if self.notice.as_ref().is_some_and(|(_, at)| now - *at >= NOTICE_FOR) {
            self.notice = None;
            eprintln!("[ui] t={:.3} notice hidden", self.secs(now));
        }
        if let Some((msg, _)) = &self.notice {
            self.draw_notice(ui, area, msg);
        }
        let speed_note = self.draw_speed_note(ui, area, now);
        if net.is_some() {
            // Paused by the engine; the play key resumes and reconnects (REQ-PLAY-082).
            self.draw_error(ui, self.net_text());
        }

        // Back button, top left (REQ-BRW-024): only in the browse window, shown with the bar. The
        // play overlay has none: its × closes it (REQ-YT-152 (e)).
        let back = (self.embedded && !self.windowed).then(|| back_rect(area));

        // Video area: single click = pause (after the double-click wait), double click =
        // fullscreen, press and move = drag the window (`VideoPointer`).
        let video_resp = ui.interact(area, Id::unique("video"), Sense::click());
        let controls: Vec<Rect> = if show_bar { std::iter::once(bar).chain(back).collect() } else { Vec::new() };
        let f = pointer_frame(&self.ctx, &video_resp, now, &controls, self.menu_rect, self.menu.is_some());
        for a in self.clicks.step(&f) {
            match a {
                VideoAction::CloseMenu => self.close_menu("click-outside"),
                VideoAction::Fullscreen => self.toggle_fullscreen("double-click"),
                VideoAction::Pause(c) => self.toggle_pause("click", c),
                VideoAction::StartDrag => self.drag_window(now),
                VideoAction::DragSkipped => eprintln!("[ui] t={:.3} window drag skipped (double-click window)", self.secs(now)),
            }
        }

        let rects = if show_bar {
            Some(self.draw_bar(ui, bar, back))
        } else {
            self.drag = None;
            None
        };
        self.log_layout(bar, rects.as_deref(), sub_area);
        // After the bar, so a press of its 10 s buttons shows in this frame.
        let seekfx = self.seekfx.draw(ui, area, now, self.layout_log);
        self.draw_next(area);
        self.draw_skip(area);
        self.context_frame(&video_resp, area, &controls, now);

        // Repaint plan.
        let Some(mut wait) = t.wait else {
            eprintln!("[ui] t={:.3} playback over; closing", self.secs(now));
            if self.embedded {
                // The caller stops an ad that failed: not the end of the video (REQ-YT-084).
                self.close(if self.ad_error().is_some() { "error" } else { "ended" });
            } else {
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        };
        // Take `kick` first, so it is cleared on every frame: with `a || take(..)` the take
        // is skipped on the frame where the pause state changed, and the next frame would
        // tick again for no reason.
        let kicked = std::mem::take(&mut self.kick);
        if self.view.is_paused() != paused_at_tick || kicked {
            // Paused, resumed, seeked or switched after the tick: its wait no longer holds
            // (resume after a pause would otherwise wait for the paused-state timeout).
            wait = Duration::ZERO;
        }
        if let Some(c) = self.clicks.pending_click {
            wait = wait.min((c + DOUBLE_CLICK).saturating_duration_since(now));
        }
        if let Some((_, at)) = &self.notice {
            wait = wait.min((*at + NOTICE_FOR).saturating_duration_since(now));
        }
        if let Some((at, _)) = self.script.front() {
            wait = wait.min((self.t0 + *at).saturating_duration_since(now));
        }
        if let Some(d) = self.bar_hide_in(show_bar, idle) {
            wait = wait.min(d);
        }
        if let Some(d) = self.report.as_ref().and_then(PlayReport::wake_in) {
            wait = wait.min(d);
        }
        for d in [speed_note, seekfx].into_iter().flatten() {
            wait = wait.min(d);
        }
        if let Some(d) = self.next_wake() {
            wait = wait.min(d);
        }
        if let Some(d) = self.save_volume(now, false) {
            wait = wait.min(d);
        }
        self.ctx.request_repaint_after(wait);
    }
}

/// Leaving the play (window closed, back to browse, retry): save a volume change not saved yet.
impl Drop for Player {
    fn drop(&mut self) {
        self.save_volume(Instant::now(), true);
    }
}

// ---- clicks and window drag on the video (REQ-PLAY-011, 040, 044) ----

/// Distance from the press position (points = logical pixels) after which a press on the video
/// drags the window (REQ-PLAY-044). Same as egui's click limit (`max_click_dist`), so a press
/// is either a click or a drag, never both.
const DRAG_START: f32 = 6.0;

/// What the pointer did on the video area in one pass (`pointer_frame`), for `VideoPointer::step`.
#[derive(Clone, Copy, Debug)]
struct PointerFrame {
    now: Instant,
    /// The primary button went down on the video area (it is the top widget under the mouse):
    /// the press position.
    pressed: Option<Pos2>,
    /// The press is on the control bar or the back button.
    on_controls: bool,
    /// The press is in the open menu.
    in_menu: bool,
    menu_open: bool,
    /// egui saw a click on the video area (released near the press, not held too long).
    clicked: bool,
    /// The primary button went up.
    released: bool,
    /// Mouse position while the primary button is held.
    held_at: Option<Pos2>,
    /// The mouse left the window or the window focus changed. After a window drag the window
    /// manager has the pointer, so the release may never come (lead decision 97, item 5).
    reset: bool,
    /// Any pointer event (move or button) this pass.
    pointer_event: bool,
    /// Window frame rectangle (None on Wayland).
    outer: Option<Rect>,
}

/// A press on the video, from press to release.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Gesture {
    #[default]
    Idle,
    /// Pressed, not moved past `DRAG_START` yet. `second`: second press of a double click.
    /// `can_drag`: no menu open, not on the controls (REQ-PLAY-044).
    /// `skip`: same, but within the double-click time after a release; past `DRAG_START` only
    /// logs once (DEF-BACK-SHRINK).
    Pressed { origin: Pos2, second: bool, can_drag: bool, skip: bool },
    /// `StartDrag` sent; the window manager moves the window. `outer`: window frame then.
    Dragging { outer: Option<Rect> },
}

/// What `VideoPointer::step` asks the player to do.
#[derive(Clone, Copy, Debug, PartialEq)]
enum VideoAction {
    /// Single click: toggle pause. The time is the click release.
    Pause(Instant),
    /// Double click: toggle fullscreen.
    Fullscreen,
    /// Press outside the open menu: close it (this click does nothing else).
    CloseMenu,
    /// Move the window with the mouse (`ViewportCommand::StartDrag`).
    StartDrag,
    /// A drag past `DRAG_START` right after a click: nothing moves, only a log line.
    DragSkipped,
}

/// Clicks and window drag on the video area. Single click = pause after the double-click wait;
/// double click = fullscreen, decided at the second release; a press that moves past
/// `DRAG_START` drags the window and is no click (REQ-PLAY-011, 040, 044, lead decision 97).
#[derive(Debug, Default)]
struct VideoPointer {
    gesture: Gesture,
    /// Release time of a single click, waiting for a possible second click.
    pending_click: Option<Instant>,
    /// The last release of the button, after any press.
    released_at: Option<Instant>,
    /// The next click release on the video closed a menu: no pause.
    swallow_click: bool,
}

impl VideoPointer {
    fn step(&mut self, f: &PointerFrame) -> Vec<VideoAction> {
        let mut out = Vec::new();
        if f.reset {
            self.gesture = Gesture::Idle;
        }
        if let Gesture::Dragging { outer } = self.gesture
            && f.pointer_event
            && f.outer != outer
        {
            // First pointer event after the window moved: the drag is over.
            self.gesture = Gesture::Idle;
        }
        if let Some(origin) = f.pressed {
            // A new press also ends a drag whose release never came.
            self.gesture = Gesture::Idle;
            if f.menu_open && !f.on_controls && !f.in_menu {
                out.push(VideoAction::CloseMenu);
                self.swallow_click = true;
            } else if !f.on_controls {
                let second = self.pending_click.is_some_and(|c| f.now - c < DOUBLE_CLICK);
                if second {
                    // Decided at the release: a drag is no second click.
                    self.pending_click = None;
                }
                let drag = !f.menu_open && !f.in_menu;
                let recent = self.released_at.is_some_and(|r| f.now - r < DOUBLE_CLICK);
                self.gesture = Gesture::Pressed { origin, second, can_drag: drag && !recent, skip: drag && recent };
            }
        }
        if let (Gesture::Pressed { origin, can_drag: true, .. }, Some(pos)) = (self.gesture, f.held_at)
            && pos.distance(origin) > DRAG_START
        {
            self.gesture = Gesture::Dragging { outer: f.outer };
            self.pending_click = None;
            out.push(VideoAction::StartDrag);
        }
        if let (Gesture::Pressed { origin, second, skip: true, .. }, Some(pos)) = (self.gesture, f.held_at)
            && pos.distance(origin) > DRAG_START
        {
            // Like a drag: no click, no half of a double click; but the window stays.
            self.gesture = Gesture::Pressed { origin, second, can_drag: false, skip: false };
            self.pending_click = None;
            out.push(VideoAction::DragSkipped);
        }
        if f.clicked {
            if self.swallow_click {
                self.swallow_click = false;
            } else if let Gesture::Pressed { second: true, .. } = self.gesture {
                out.push(VideoAction::Fullscreen);
            } else {
                self.pending_click = Some(f.now);
            }
        }
        if f.released {
            self.released_at = Some(f.now);
            self.gesture = Gesture::Idle;
            self.swallow_click = false;
        }
        if let Some(c) = self.pending_click
            && f.now - c >= DOUBLE_CLICK
        {
            self.pending_click = None;
            out.push(VideoAction::Pause(c));
        }
        out
    }
}

/// `pos` is on a window button that the app draws in its top bar (`app_window::draw_buttons`).
pub(crate) fn on_window_button(ctx: &egui::Context, pos: Pos2) -> bool {
    crate::app_window::WinButton::ALL.iter().any(|b| ctx.read_response(Id::unique(("window-button", b.name()))).is_some_and(|r| r.rect.contains(pos)))
}

/// The pointer input of this pass for `VideoPointer::step`. `resp`: the video area;
/// `controls`: control bar and back button rectangles while they are shown.
fn pointer_frame(ctx: &egui::Context, resp: &egui::Response, now: Instant, controls: &[Rect], menu_rect: Option<Rect>, menu_open: bool) -> PointerFrame {
    // The response reads the context: not inside `ctx.input` (its lock is not reentrant).
    let (hovered, clicked) = (resp.hovered(), resp.clicked());
    ctx.input(|i| {
        let p = &i.pointer;
        let pressed = (p.primary_pressed() && hovered).then(|| p.press_origin().or(p.interact_pos())).flatten();
        let at = |r: &Rect| pressed.is_some_and(|q| r.contains(q));
        PointerFrame {
            now,
            pressed,
            on_controls: controls.iter().any(at),
            in_menu: menu_rect.as_ref().is_some_and(at),
            menu_open,
            clicked,
            released: p.primary_released(),
            held_at: p.primary_down().then(|| p.latest_pos()).flatten(),
            reset: i.events.iter().any(|e| matches!(e, Event::PointerGone | Event::WindowFocused(_))),
            pointer_event: i.events.iter().any(|e| matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. })),
            outer: i.viewport().outer_rect,
        }
    })
}

// ---- standalone player with retry (nfview play, G7-RETRY) ----

/// A started playback attempt: the engine, its view and the screen settings.
pub struct Session {
    pub engine: Engine,
    pub view: View,
    pub cfg: Config,
    /// Progress reports of this attempt (B4-WIRE): the player ticks them; `Retry::finish`
    /// finishes them.
    pub report: Option<PlayReport>,
    /// Pre-roll ad `n` of `m` (Y-ADS-PLAY): the player blocks seeks and ends with
    /// `PlayerState::NextStage`. None: the video, or any other title.
    pub ad_stage: Option<(usize, usize)>,
    /// The ad break of an ad stage (`Player::set_ad_run`).
    pub ad_run: Option<Arc<crate::youtube_ads::AdRun>>,
    /// `Player::set_stage_over`.
    pub stage_over: Option<Arc<AtomicBool>>,
    /// `Player::set_speeds`.
    pub speeds: &'static [f64],
}

/// Opens the title and starts a new engine (retry after E123). Err: the message for the user.
pub type Restart = Arc<dyn Fn(&AtomicBool) -> std::result::Result<Session, String> + Send + Sync>;
/// Finishes an engine and reports it; the `&str` says why.
pub type Finish = Arc<dyn Fn(Engine, &str) + Send + Sync>;

/// What `run_retry` needs from the command.
pub struct Retry {
    /// Title id (for the log).
    pub id: u64,
    /// Open the title and start a new engine, on a start worker thread. Checks the cancel flag
    /// between its steps. Err: the message for the user.
    pub restart: Restart,
    /// Stop an engine (`Engine::finish`: threads joined, a held license released once) and
    /// report it. `via`: why (`retry`, `cancel`, `exit`). Runs on the UI or a worker thread.
    pub finish: Finish,
    /// Ctrl-C: the stopper of the engine that plays, None while none plays.
    pub set_stopper: Box<dyn Fn(Option<Stopper>)>,
    /// Ctrl-C was pressed.
    pub interrupted: fn() -> bool,
    /// A retry start failed: its message for the user (the exit status of the command).
    pub failed: Box<dyn Fn(&str)>,
    /// The next stage after an ad (`PlayerState::NextStage`): start its engine, on a start worker
    /// thread, the old engine finished before. Err: the message for the user. None: no stages.
    pub next_stage: Option<Restart>,
}

/// While a retry starts, check Ctrl-C this often (the handler cannot wake the window).
const START_POLL: Duration = Duration::from_millis(100);

enum Stage {
    Playing(Box<Player>, Engine),
    /// The loading screen after a retry (REQ-UX-070); the script goes on to the next player.
    Starting(Starter<Session>, ScriptState),
    /// The retry start failed: its message, until the window closes (the script goes on).
    Failed(String, ScriptState),
    Done,
}

/// The player in a window of its own, with the retry after E123: drop the player, finish the
/// engine and only then start a new one (`browse::retry_work`), as in the browse window.
struct Retrying {
    stage: Stage,
    r: Retry,
    attempt: u32,
    /// Start worker threads of cancelled retries; joined before the next start and at the end.
    pending: Vec<std::thread::JoinHandle<()>>,
    x11: bool,
    ctx: egui::Context,
    /// The play reopened after an expired license (once per play, DEF-PAUSE-EXPIRE).
    reopened: bool,
    /// The start that runs is the reopen: the subtitle choice to carry (audio: the same track
    /// index, set in the start work).
    reopen_start: Option<crate::player_next::NextTracks>,
    /// The subtitle choice of the video stage before a mid-roll break, for the video stage after
    /// its ads (REQ-YT-210 (c), (d)). The ads leave it.
    stage_tracks: Option<crate::player_next::NextTracks>,
    /// The next stage starts paused (`Player::skipped_paused`).
    start_paused: bool,
    /// `Config::exit_on_error` of the first player, for a start that failed (`Stage::Failed`).
    error_exit: ErrorExit,
}

/// Open the playback window of `first` (its start began at `since`) and run until it closes.
/// The E123 screen has the retry button. Every engine is finished (`Retry::finish`) before this
/// returns, also the one that plays at the end.
pub fn run_retry(first: Session, since: Instant, r: Retry) -> Result<()> {
    let mut wgpu_options = egui_wgpu::WgpuConfiguration::default();
    if let egui_wgpu::WgpuSetup::CreateNew(c) = &mut wgpu_options.wgpu_setup {
        c.power_preference = wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::LowPower);
        // Vulkan only, GL when Vulkan has no adapter: GL costs about 16 MiB PSS (TD-PSS-VULKAN).
        c.instance_descriptor.backends = crate::gpu_select::backends();
    }
    let opts = eframe::NativeOptions {
        viewport: crate::app_window::viewport(first.cfg.title.clone(), None),
        wgpu_options,
        ..Default::default()
    };
    let mut init = Some((first, r));
    let res = eframe::run_native(
        "omniplay",
        opts,
        Box::new(|cc| {
            let (first, r) = init.take().expect("app created once");
            let Some(rs) = cc.wgpu_render_state.as_ref() else {
                drop(first.view);
                (r.finish)(first.engine, "error");
                return Err(anyhow!("wgpu backend not available").into());
            };
            let ai = rs.adapter.get_info();
            eprintln!("[ui] GPU: {} ({:?}, {:?})", ai.name, ai.device_type, ai.backend);
            subs_render::install_fonts(&cc.egui_ctx);
            let (intro, recap) = (first.cfg.intro, first.cfg.recap);
            let error_exit = ErrorExit::new(first.cfg.exit_on_error);
            let mut p = Player::new(first.view, first.cfg, rs, cc.egui_ctx.clone(), is_x11(cc), false);
            p.set_skips(intro, recap);
            p.set_speeds(first.speeds);
            p.enable_retry(since);
            match first.ad_stage {
                Some((n, m)) => {
                    p.set_ad_stage(n, m);
                    p.set_ad_run(first.ad_run.clone());
                }
                None => p.enable_reopen(),
            }
            if let Some(o) = first.stage_over {
                p.set_stage_over(o);
            }
            p.report = first.report;
            Ok(Box::new(Retrying {
                stage: Stage::Playing(Box::new(p), first.engine),
                r,
                attempt: 1,
                pending: Vec::new(),
                x11: is_x11(cc),
                ctx: cc.egui_ctx.clone(),
                reopened: false,
                reopen_start: None,
                stage_tracks: None,
                start_paused: false,
                error_exit,
            }))
        }),
    );
    // The app was never made (the window did not open): the first engine is still here.
    if let Some((first, r)) = init.take() {
        drop(first.view);
        (r.finish)(first.engine, "error");
    }
    res.map_err(|e| anyhow!("eframe: {e}"))
}

/// The choice of `p` for a new player of the same video. The caller sets the audio track.
fn same_tracks(p: &Player) -> crate::player_next::NextTracks {
    crate::player_next::NextTracks { audio: p.audio_name().unwrap_or_else(|| "-".into()), audio_match: true, subs: p.carry(&[]).subs }
}

impl Retrying {
    fn join_pending(&mut self) {
        for h in self.pending.drain(..) {
            let _ = h.join();
        }
    }

    fn retry(&mut self, now: Instant) {
        let Stage::Playing(mut p, engine) = std::mem::replace(&mut self.stage, Stage::Done) else { return };
        let script = p.take_script();
        drop(p);
        (self.r.set_stopper)(None);
        self.join_pending();
        self.attempt += 1;
        eprintln!("[play] retry after E123 (attempt {})", self.attempt);
        let (finish, restart) = (self.r.finish.clone(), self.r.restart.clone());
        let work = crate::browse::retry_work(engine, move |e| finish(e, "retry"), move |c| restart(c));
        self.spawn(work, script, now);
    }

    /// The stage is over (an ad, or the video at a mid-roll break; Y-ADS-PLAY): its engine is finished first, then the next stage (the
    /// next ad, or the video) starts. The loading screen shows between them.
    fn next_stage(&mut self, now: Instant) {
        let Some(next) = self.r.next_stage.clone() else { return };
        let Stage::Playing(mut p, engine) = std::mem::replace(&mut self.stage, Stage::Done) else { return };
        let script = p.take_script();
        self.start_paused = p.skipped_paused();
        // An ad has no subtitles: its "off" is no choice.
        if !p.in_ad() {
            self.stage_tracks = Some(same_tracks(&p));
        }
        drop(p);
        (self.r.set_stopper)(None);
        self.join_pending();
        eprintln!("[play] next stage");
        let finish = self.r.finish.clone();
        let work = crate::browse::retry_work(engine, move |e| finish(e, "stage"), move |c| next(c));
        self.spawn(work, script, now);
    }

    /// The license expired (DEF-PAUSE-EXPIRE 3.2): as `retry`, the old engine finished first
    /// (its license released once), then the title starts again at the position of the expiry
    /// (whole seconds) with the same audio track and subtitles. Once per play.
    fn reopen(&mut self, now: Instant) {
        let Stage::Playing(mut p, engine) = std::mem::replace(&mut self.stage, Stage::Done) else { return };
        let start_s = f64::from(crate::browse::reopen_start_s(p.reopen_at()));
        let track = p.audio_track();
        let tracks = same_tracks(&p);
        let script = p.take_script();
        drop(p);
        (self.r.set_stopper)(None);
        self.join_pending();
        self.reopened = true;
        self.reopen_start = Some(tracks);
        eprintln!("[play] reopen after expiry id={} start_s={start_s}", self.r.id);
        let (finish, restart) = (self.r.finish.clone(), self.r.restart.clone());
        let work = crate::browse::retry_work(engine, move |e| finish(e, "expired"), move |c| {
            let mut s = restart(c)?;
            s.view.seek(start_s);
            if track > 0 {
                s.view.set_audio_track(track);
            }
            Ok(s)
        });
        self.spawn(work, script, now);
    }

    fn spawn(&mut self, work: impl FnOnce(&AtomicBool) -> std::result::Result<Session, String> + Send + 'static, script: ScriptState, now: Instant) {
        let finish = self.r.finish.clone();
        let orphan = move |s: Session| {
            drop(s.view);
            finish(s.engine, "cancel");
        };
        let wake = self.ctx.clone();
        let key = crate::service::TitleKey::netflix(self.r.id);
        let req = crate::browse::PlayReq { id: key.clone(), title: key, trailer: false };
        match Starter::spawn(req, now, work, orphan, Arc::new(move || wake.request_repaint())) {
            Ok(s) => {
                loading_log("show kind=play");
                self.stage = Stage::Starting(s, script);
            }
            Err(m) => self.fail(m, script),
        }
    }

    fn fail(&mut self, m: String, script: ScriptState) {
        let m = match self.reopen_start.take() {
            Some(_) => {
                eprintln!("[play] reopen failed (start)");
                crate::engine::EXPIRED_MESSAGE.to_string()
            }
            None => m,
        };
        eprintln!("[play] retry start failed: {m}");
        (self.r.failed)(&m);
        self.stage = Stage::Failed(m, script);
    }

    /// Esc, Ctrl-C or the window closing while a retry starts: cancel it. A started engine is
    /// finished by the worker (`orphan`) or here.
    fn cancel_start(&mut self, via: &str) {
        if !matches!(self.stage, Stage::Starting(..)) {
            return;
        }
        let Stage::Starting(s, _) = std::mem::replace(&mut self.stage, Stage::Done) else { unreachable!() };
        eprintln!("[play] retry cancel via={via}");
        loading_log("hide reason=cancel");
        let (arrived, thread) = s.cancel();
        if let Some(st) = arrived {
            drop(st.view);
            (self.r.finish)(st.engine, "cancel");
        }
        self.pending.extend(thread);
    }

    /// Sets up the player of the start that arrived: an ad, or the video with the subtitle choice
    /// of the video before it (a reopen, or the stage before the ads of a mid-roll break).
    fn set_stage(&mut self, p: &mut Player, ad_stage: Option<(usize, usize)>, ad_run: Option<Arc<crate::youtube_ads::AdRun>>) {
        let reopen = self.reopen_start.take();
        if let Some((n, m)) = ad_stage {
            p.set_ad_stage(n, m);
            p.set_ad_run(ad_run);
            return;
        }
        match &reopen {
            Some(_) => p.after_reopen(true),
            None if self.reopened => p.after_reopen(false),
            None => p.enable_reopen(),
        }
        let stage = self.stage_tracks.take();
        if let Some(t) = reopen.or(stage) {
            p.carry_tracks(t);
        }
    }

    fn poll_start(&mut self, frame: &eframe::Frame) {
        let Stage::Starting(s, _) = &mut self.stage else { return };
        let Some(r) = s.poll() else { return };
        let (since, ms) = (s.since, s.since.elapsed().as_millis());
        let Stage::Starting(_, script) = std::mem::replace(&mut self.stage, Stage::Done) else { unreachable!() };
        match (r, frame.wgpu_render_state()) {
            (Ok(st), Some(rs)) => {
                // As browse (B3-PLAY review F1): a Ctrl-C whose handler ran before the stopper
                // was set stopped nothing; it is seen here, and no screen opens.
                let stopper = st.engine.stopper();
                if !crate::browse::open_after_start(|| (self.r.set_stopper)(Some(stopper)), self.r.interrupted) {
                    drop(st.view);
                    (self.r.finish)(st.engine, "Ctrl-C");
                    (self.r.set_stopper)(None);
                    eprintln!("[play] quit via=Ctrl-C");
                    self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                eprintln!("[play] playing after retry (attempt {}) start_ms={ms}", self.attempt);
                let (intro, recap) = (st.cfg.intro, st.cfg.recap);
                let mut p = Player::new(st.view, st.cfg, rs, self.ctx.clone(), self.x11, false);
                p.set_skips(intro, recap);
                p.set_speeds(st.speeds);
                p.set_loading();
                p.resume_script(script);
                p.enable_retry(since);
                self.set_stage(&mut p, st.ad_stage, st.ad_run);
                if let Some(o) = st.stage_over {
                    p.set_stage_over(o);
                }
                p.report = st.report;
                if std::mem::take(&mut self.start_paused) {
                    p.view.pause(true);
                }
                self.stage = Stage::Playing(Box::new(p), st.engine);
            }
            (Ok(st), None) => {
                loading_log("hide reason=error");
                drop(st.view);
                (self.r.finish)(st.engine, "error");
                self.fail("wgpu not available".into(), script);
            }
            (Err(m), _) => {
                loading_log("hide reason=error");
                self.fail(m, script);
            }
        }
    }

    /// The loading screen (REQ-UX-070) or the start error. `Esc` or `Q` (also from the test
    /// script) or Ctrl-C cancels the start and closes the window. The start error closes it after
    /// `ERROR_EXIT_AFTER` with `Config::exit_on_error`, as an error of the engine does. Repaints at the next script
    /// action and every `START_POLL` (Ctrl-C and SIGTERM cannot wake the window).
    fn wait_screen(&mut self, ui: &mut egui::Ui, now: Instant) {
        let (msg, script) = match &mut self.stage {
            Stage::Starting(_, script) => (None, script),
            Stage::Failed(m, script) => (Some(format!("無法播放：{m}\nEsc：關閉")), script),
            _ => return,
        };
        while script.items.front().is_some_and(|(at, _)| now - script.t0 >= *at) {
            let (_, a) = script.items.pop_front().unwrap();
            eprintln!("[ui] t={:.3} script {a}", (now - script.t0).as_secs_f64());
            match a.strip_prefix("key=").and_then(key_arg) {
                Some((key, modifiers)) => self.ctx.input_mut(|i| i.events.push(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers })),
                None => eprintln!("[ui] script: {a} ignored (no player)"),
            }
        }
        let next = script.items.front().map(|(at, _)| (script.t0 + *at).saturating_duration_since(now));
        self.ctx.request_repaint_after(next.map_or(START_POLL, |d| d.min(START_POLL)));
        let area = ui.max_rect();
        match msg {
            None => paint_loading(ui, area, true),
            Some(msg) => {
                let galley = ui.painter().layout(msg, FontId::proportional(FONT_WAIT), Color32::WHITE, area.width() * 0.8);
                let rect = Rect::from_center_size(area.center(), galley.size() + Vec2::new(32.0, 24.0));
                ui.painter().rect_filled(rect, RADIUS_WAIT, WAIT_BG);
                ui.painter().galley(rect.min + Vec2::new(16.0, 12.0), galley, Color32::WHITE);
            }
        }
        let esc = self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape) || i.consume_key(Modifiers::NONE, Key::Q));
        let error = matches!(self.stage, Stage::Failed(..)) && self.error_exit.poll(now) == ErrorExitStep::Close;
        if esc || error || (self.r.interrupted)() {
            let via = if esc { "Esc" } else if error { "error (exit_on_error)" } else { "Ctrl-C" };
            self.cancel_start(via);
            self.stage = Stage::Done;
            eprintln!("[play] quit via={via}");
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for Retrying {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        CLEAR
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        crate::theme::log_window_inner(ui.ctx());
        let now = Instant::now();
        self.poll_start(frame);
        if let Stage::Playing(p, _) = &mut self.stage {
            match p.update(ui, frame) {
                PlayerState::Retry => self.retry(now),
                PlayerState::Reopen => self.reopen(now),
                PlayerState::NextStage => self.next_stage(now),
                _ => {}
            }
        }
        self.wait_screen(ui, now);
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        if let Stage::Playing(p, _) = &mut self.stage {
            p.raw_input(raw);
        }
    }

    /// The window closes: no engine may be left running.
    fn on_exit(&mut self) {
        self.end();
    }
}

impl Retrying {
    /// Finish the engine that plays, cancel a start, join the start workers. Runs once more
    /// from `drop` (eframe may end without `on_exit`); the second run finds nothing to do.
    fn end(&mut self) {
        self.cancel_start("exit");
        if let Stage::Playing(p, engine) = std::mem::replace(&mut self.stage, Stage::Done) {
            drop(p);
            (self.r.set_stopper)(None);
            (self.r.finish)(engine, "exit");
        }
        self.join_pending();
    }
}

impl Drop for Retrying {
    fn drop(&mut self) {
        self.end();
    }
}

/// X11: the window left fullscreen after the embedded player closed. The caller runs `poll`
/// on each pass until it returns false: once the window rectangle has not changed for
/// `SETTLE`, the client area goes back to its size, then to its place from before fullscreen
/// (as `Player::watch_geometry` does for the player itself).
pub struct FsRestore {
    saved: Rect,
    entry: Pos2,
    since: Instant,
    /// Last seen inner rectangle and fullscreen state, and when they changed.
    last: Option<(Option<Rect>, bool, Instant)>,
    /// The size was asked for once.
    sized: bool,
}

impl FsRestore {
    /// The window goes to fullscreen from the client area `cur`: what `leave` needs later.
    /// `pending`: the restore of the exit before, not done yet (`fs_save`).
    pub fn enter(pending: Option<&FsRestore>, cur: Option<Rect>) -> Option<(Rect, Pos2)> {
        fs_save(pending.is_some(), pending.map(|r| (r.saved, r.entry)), cur)
    }

    /// The window leaves the fullscreen of `enter`.
    pub fn leave((saved, entry): (Rect, Pos2)) -> FsRestore {
        FsRestore { saved, entry, since: Instant::now(), last: None, sized: false }
    }

    /// The window changes to `s`, whose state and size were asked for (DEF-WINDOW-FS-SIZE). Only
    /// the position is left to do here, in the size of `s`; None when `s` has a position too, or
    /// is not a normal window.
    pub fn for_screen(mut self, s: &crate::window_state::Screen) -> Option<FsRestore> {
        if s.state != crate::window_state::State::Normal || s.x.is_some() {
            return None;
        }
        self.saved = Rect::from_min_size(self.saved.min, Vec2::new(s.w as f32, s.h as f32));
        Some(self)
    }

    /// One pass. Returns false when done (also after `GEOMETRY_LOG` without a settled window).
    pub fn poll(&mut self, ctx: &egui::Context, now: Instant) -> bool {
        let (fs, inner) = ctx.input(|i| (i.viewport().fullscreen.unwrap_or(false), i.viewport().inner_rect));
        if now - self.since > GEOMETRY_LOG {
            eprintln!("[ui] restore after close: window not settled (inner={} fs={fs})", rect_str(inner));
            return false;
        }
        if self.last.is_none_or(|(i, f, _)| (i, f) != (inner, fs)) {
            self.last = Some((inner, fs, now));
            ctx.request_repaint_after(SETTLE);
            return true;
        }
        let settled = self.last.is_some_and(|(.., at)| now - at >= SETTLE);
        let Some(inner) = inner.filter(|_| settled && !fs) else {
            ctx.request_repaint_after(SETTLE);
            return true;
        };
        if !self.sized && (inner.size() - self.saved.size()).length() > 1.0 {
            self.sized = true;
            eprintln!("[ui] restore size after close via=x11 saved={} now={}", rect_str(Some(self.saved)), rect_str(Some(inner)));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(self.saved.size()));
            ctx.request_repaint_after(SETTLE);
            return true;
        }
        match restore_target(self.saved.min, self.entry, inner.min) {
            Some(to) => {
                eprintln!("[ui] restore position after close via=x11 saved={} now={} request={},{}", rect_str(Some(self.saved)), rect_str(Some(inner)), to.x, to.y);
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(to));
            }
            None => eprintln!("[ui] restore after close done inner={} saved={}", rect_str(Some(inner)), rect_str(Some(self.saved))),
        }
        false
    }
}

/// Check a subtitle file before it is listed: a regular file of at most `SUB_FILE_MAX` bytes.
pub fn check_sub_file(p: &Path) -> Result<()> {
    let m = std::fs::metadata(p).map_err(|e| anyhow!("{}: {e}", p.display()))?;
    if !m.is_file() {
        return Err(anyhow!("not a file: {}", p.display()));
    }
    if m.len() > SUB_FILE_MAX {
        return Err(anyhow!("{}: {} bytes; the limit is {} bytes (10 MiB)", p.display(), m.len(), SUB_FILE_MAX));
    }
    Ok(())
}

/// Read a subtitle file, at most `SUB_FILE_MAX` bytes (the file can change after the check).
fn read_sub_file(p: &Path) -> Result<String> {
    check_sub_file(p)?;
    let f = std::fs::File::open(p).map_err(|e| anyhow!("read {}: {e}", p.display()))?;
    let mut text = String::new();
    f.take(SUB_FILE_MAX + 1).read_to_string(&mut text).map_err(|e| anyhow!("read {}: {e}", p.display()))?;
    if text.len() as u64 > SUB_FILE_MAX {
        return Err(anyhow!("{}: larger than {} bytes (10 MiB)", p.display(), SUB_FILE_MAX));
    }
    Ok(text)
}

/// Download or read, parse, and convert Traditional Chinese to Taiwan terms
/// (`subs_twterms::apply`, REQ-PLAY-057). `lang`: the track language.
fn load_sub(src: &SubSrc, lang: &str) -> Result<subs::Track> {
    let text = match src {
        SubSrc::Url(u) => ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(10))
            .timeout_read(Duration::from_secs(10))
            .build()
            .get(u)
            .call()
            .map_err(crate::seek_index::http_error)?
            .into_string()
            .map_err(|e| anyhow!("{}", crate::seek_index::read_error(&e)))?,
        SubSrc::File(p) => read_sub_file(p)?,
        SubSrc::Segments(u) => crate::hls::subtitle_text(u)?,
        SubSrc::Text(t) => t.get().map_err(|e| anyhow!("{e}"))?,
    };
    let mut track = subs::parse(&text)?;
    // Not for HLS: the merged document has no header and its times are already moved.
    if !matches!(src, SubSrc::Segments(_)) {
        subs::log_timing(&text, &track);
    }
    crate::subs_twterms::apply(&mut track, lang);
    Ok(track)
}

/// Program-internal screenshot of the next frame of `ctx` to the PNG file `path` (no desktop
/// capture). The frame has the decoded picture, so it is taken only when `allowed` (public test
/// content, `Config::test_content`); otherwise it logs `shot refused: not test content`, writes
/// nothing and returns false. `tag`, `t0`: log prefix and time base.
pub fn shot(ctx: &egui::Context, path: &str, allowed: bool, tag: &'static str, t0: Instant) -> bool {
    let t = t0.elapsed().as_secs_f64();
    if !allowed {
        eprintln!("[{tag}] t={t:.3} shot refused: not test content");
        return false;
    }
    let path = std::path::PathBuf::from(path);
    ctx.request_screenshot(move |img| {
        let [w, h] = img.resolution();
        let rgba: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
        let r = image::RgbaImage::from_raw(w as u32, h as u32, rgba)
            .ok_or_else(|| "bad image size".to_string())
            .and_then(|im| im.save(&path).map_err(|e| e.to_string()));
        let t = t0.elapsed().as_secs_f64();
        match r {
            Ok(()) => eprintln!("[{tag}] t={t:.3} shot saved {} {w}x{h}", path.display()),
            Err(e) => eprintln!("[{tag}] t={t:.3} shot {}: {e}", path.display()),
        }
    });
    // The capture is of the next frame: make sure there is one.
    ctx.request_repaint();
    true
}

/// Latest `NFVIEW_UI_SCRIPT` time (one day), so `t0 + secs` cannot overflow.
const SCRIPT_MAX_SECS: f64 = 86400.0;

/// `NFVIEW_UI_SCRIPT`: `<secs>:<action>` items separated by `;` (time since the window
/// opened, in seconds, 0 to 86400). A malformed item is logged as `bad item` and skipped. Actions:
/// - `key=<name>`: press a key (egui key name, any case: `space`, `k`, `c`, `m`, `f`, `q`,
///   `escape`, `arrowup`, `arrowdown`, `enter`, `comma`, `period`, ...), after `shift+` with
///   Shift (`key=shift+period`). Same handling as a real key.
/// - `menu=subs` / `menu=audio`: open the audio and subtitle panel on that column (or close it,
///   when it is open on that column). `menu=panel`: open or close it, like its button.
///   `menu=speed`: open or close the speed menu, like its button (UX-SPEED).
///   `menu=quality`: open or close the quality menu, like its button (Y-QUALITY-MENU).
/// - `sub=<lang>` / `sub=off`: pick that subtitle menu item (the last match), like a click.
/// - `seek=<secs>`: seek there, like a click on the progress bar (logged `via=click`).
/// - `track=<lang>`: pick that audio menu item, like a click (logged `via=script`).
/// - `shot=<file.png>`: save the next frame as PNG (program-internal, not a desktop capture).
///   Public test content only (`shot`).
/// - `move=<x>,<y>`: move the mouse there (points). `tap=<x>,<y>`: move there, press and release
///   the left button, one step per frame. Real input events (the window's `raw_input_hook`).
///   `rtap=<x>,<y>`: the same with the right button (right-click menu, lead decision 121).
/// - `window-focus=on` / `window-focus=off`: the window gets or loses the keyboard focus.
/// - `wheel=<x>,<y>,<dy>`: move the mouse there, then turn the wheel by `dy` points (egui sign:
///   negative moves the content up, to show what is below). One step per frame, like `tap=`.
/// - `drag=<x>,<y>,<dx>,<dy>`: move the mouse to `x,y`, press the left button, move by
///   `dx,dy` points in 10 steps, release. One step per frame, like `tap=` (REQ-PLAY-044).
/// - `maximize=on` / `maximize=off`: maximize or restore the window (DEF-BACK-SHRINK).
fn parse_script(s: &str) -> std::collections::VecDeque<(Duration, String)> {
    let mut v: Vec<(Duration, String)> = s
        .split(';')
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .filter_map(|x| {
            let item = x
                .split_once(':')
                .and_then(|(t, a)| Some((t.parse::<f64>().ok().filter(|t| *t <= SCRIPT_MAX_SECS)?, a)))
                .and_then(|(t, a)| Some((Duration::try_from_secs_f64(t).ok()?, a.to_string())));
            if item.is_none() {
                eprintln!("[ui] NFVIEW_UI_SCRIPT: bad item {x}");
            }
            item
        })
        .collect();
    v.sort_by_key(|(t, _)| *t);
    v.into()
}

/// Point of `move=` and `tap=`: `<x>,<y>`, two finite numbers.
fn point_arg(arg: &str) -> Option<Pos2> {
    let (x, y) = arg.split_once(',')?;
    let (x, y): (f32, f32) = (x.trim().parse().ok()?, y.trim().parse().ok()?);
    (x.is_finite() && y.is_finite()).then(|| Pos2::new(x, y))
}

/// The input of `tap=` (primary button) and `rtap=` (secondary, lead decision 121) at `pos`,
/// one group per frame: move there (so the widgets under the mouse are known, and a hidden
/// control bar shows), press, release.
fn tap_events(pos: Pos2, button: egui::PointerButton) -> [Vec<Event>; 3] {
    let button = |pressed| Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
    [vec![Event::PointerMoved(pos)], vec![button(true)], vec![button(false)]]
}

/// Argument of `wheel=`: `<x>,<y>,<dy>`, three finite numbers.
fn wheel_arg(arg: &str) -> Option<(Pos2, f32)> {
    let (point, dy) = arg.rsplit_once(',')?;
    let dy = dy.trim().parse::<f32>().ok().filter(|d| d.is_finite())?;
    Some((point_arg(point)?, dy))
}

/// Argument of `drag=`: `<x>,<y>,<dx>,<dy>`, four finite numbers.
fn drag_arg(arg: &str) -> Option<(Pos2, Vec2)> {
    let (rest, dy) = arg.rsplit_once(',')?;
    let (pos, dx) = wheel_arg(rest)?;
    let dy = dy.trim().parse::<f32>().ok().filter(|d| d.is_finite())?;
    Some((pos, Vec2::new(dx, dy)))
}

/// Steps of the mouse movement of `drag=`.
const DRAG_STEPS: usize = 10;

/// The input of `drag=`, one group per frame: move to `pos`, press the left button, move by
/// `d` in `DRAG_STEPS` equal steps, release.
fn drag_events(pos: Pos2, d: Vec2) -> Vec<Vec<Event>> {
    let button = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    let mut v = vec![vec![Event::PointerMoved(pos)], vec![button(pos, true)]];
    v.extend((1..=DRAG_STEPS).map(|i| vec![Event::PointerMoved(pos + d * (i as f32 / DRAG_STEPS as f32))]));
    v.push(vec![button(pos + d, false)]);
    v
}

/// The input of `wheel=`, one group per frame: move to `pos`, turn the wheel by `dy` points.
fn wheel_events(pos: Pos2, dy: f32) -> [Vec<Event>; 2] {
    let wheel = Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: Vec2::new(0.0, dy),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    };
    [vec![Event::PointerMoved(pos)], vec![wheel]]
}

/// How far to move the subtitles up (points, whole pixels) so their bottom `bottom` ends
/// `SUB_BAR_GAP` above the bar top `bar_top`; 0 when they are above it already (REQ-UX-026).
fn sub_lift(bottom: f32, bar_top: f32, ppp: f32) -> f32 {
    ((bottom - (bar_top - SUB_BAR_GAP)).max(0.0) * ppp).ceil() / ppp
}

/// X11, our request to enter fullscreen: the client area to restore after the exit and the
/// client area position now (`entry`, see `restore_target`), from the current client area `cur`.
/// If the restore after the last exit is still pending (`pending`, TD-X11-FS-RAPID), the window
/// is still one title bar too low: keep the client area saved before that fullscreen. If the
/// window is not placed yet (size differs from the saved one, e.g. still fullscreen-sized), `cur`
/// gives no usable `entry`: nothing to restore after this exit.
fn fs_save(pending: bool, saved: Option<(Rect, Pos2)>, cur: Option<Rect>) -> Option<(Rect, Pos2)> {
    match (pending, saved, cur) {
        (true, Some((saved, _)), Some(cur)) => ((cur.size() - saved.size()).length() <= 1.0).then_some((saved, cur.min)),
        _ => cur.map(|r| (r, r.min)),
    }
}

/// X11 exit from fullscreen: the window position to ask for so the client area goes back from
/// `now` to `saved`, or None when it is there (within 1 point). winit asked for `entry` (the
/// client area position at the fullscreen request), so `now - entry` is the frame extents.
/// See `Player::watch_geometry`.
fn restore_target(saved: Pos2, entry: Pos2, now: Pos2) -> Option<Pos2> {
    let err = now - saved;
    (err.x.abs() > 1.0 || err.y.abs() > 1.0).then(|| saved - (now - entry))
}

/// `WxH+X+Y` in points, `?` when unknown.
fn rect_str(r: Option<Rect>) -> String {
    r.map_or("?".into(), |r| format!("{}x{}+{}+{}", r.width(), r.height(), r.min.x, r.min.y))
}

/// The window uses the winit X11 backend (also under XWayland).
pub fn is_x11(w: &impl wgpu::rwh::HasWindowHandle) -> bool {
    use wgpu::rwh::RawWindowHandle;
    matches!(w.window_handle().map(|h| h.as_raw()), Ok(RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_)))
}

/// Run the `subs_later` fetch `f` in a background thread; its list arrives on the receiver.
fn spawn_list(ctx: egui::Context, f: Box<dyn FnOnce() -> Vec<SubSource> + Send>) -> Option<Receiver<Vec<SubSource>>> {
    let (tx, rx) = mpsc::channel();
    let r = std::thread::Builder::new().name("subs-list".into()).spawn(move || {
        // Repaint on every exit, a panic included, after `tx` is dropped (locals drop in
        // reverse order), so a paused player sees the result or the disconnect.
        let _wake = RepaintOnDrop(ctx);
        let tx = tx;
        let _ = tx.send(f());
    });
    match r {
        Ok(_) => Some(rx),
        Err(e) => {
            eprintln!("[ui] subtitles: cannot start the track list thread: {e}");
            None
        }
    }
}

/// Asks for a repaint when dropped (also while a thread unwinds from a panic).
struct RepaintOnDrop(egui::Context);

impl Drop for RepaintOnDrop {
    fn drop(&mut self) {
        self.0.request_repaint();
    }
}

/// `NFVIEW_UI_LAYOUT=1`: one `[ui] loading <what>` line of the loading screen (REQ-UX-070).
fn loading_log(what: &str) {
    if std::env::var("NFVIEW_UI_LAYOUT").is_ok_and(|v| v == "1") {
        eprintln!("[ui] loading {what} epoch={:.3}", epoch());
    }
}

/// The loading screen while a title starts (REQ-UX-070, `docs/design/UX-LOADING.md`): `rect`
/// filled black when `fill`, and the spinner in its centre, one clockwise turn per
/// `SPINNER_TURN`. No text. Asks for the next animation frame.
pub(crate) fn paint_loading(ui: &egui::Ui, rect: Rect, fill: bool) {
    use crate::theme::loading::{BG, FRAME, SPINNER, SPINNER_D, SPINNER_STROKE, SPINNER_SWEEP, SPINNER_TURN};
    const STEPS: usize = 48;
    let p = ui.painter();
    if fill {
        p.rect_filled(rect, 0.0, BG);
    }
    let turn = (ui.input(|i| i.time) / SPINNER_TURN.as_secs_f64()).fract() as f32;
    let (start, sweep) = (turn * std::f32::consts::TAU, SPINNER_SWEEP.to_radians());
    let (c, r) = (rect.center(), (SPINNER_D - SPINNER_STROKE) / 2.0);
    let points = (0..=STEPS).map(|k| c + r * Vec2::angled(start + sweep * k as f32 / STEPS as f32)).collect();
    p.add(egui::Shape::line(points, Stroke::new(SPINNER_STROKE, SPINNER)));
    ui.ctx().request_repaint_after(FRAME);
}

/// Wall clock in Unix seconds, to line up log lines with an outside test driver.
pub(crate) fn epoch() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

/// Notice while a picked subtitle track downloads.
fn loading_msg(lang: &str) -> String {
    format!("字幕 {lang} 載入中…")
}

/// The loading notice of a picked track: which track (by index; languages can repeat) and
/// when the notice was shown.
#[derive(Clone, Copy, Debug)]
struct LoadingNotice {
    track: usize,
    since: Instant,
}

impl LoadingNotice {
    /// Time to store with the notice text: the notice is hidden `NOTICE_FOR` after it, so
    /// it stays up to `LOADING_MAX` (and the repaint timer wakes the player then).
    fn notice_at(&self) -> Instant {
        self.since + LOADING_MAX.saturating_sub(NOTICE_FOR)
    }

    /// The notice belongs to track `i` (not to another track with the same language).
    fn is_for(&self, i: usize) -> bool {
        self.track == i
    }

    fn timed_out(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= LOADING_MAX
    }
}

/// Track `i` did not load. When it is the selected track and not cached (a second download
/// may have loaded it), return the selection to go back to: the track on screen.
fn failed_pick(sel: Option<usize>, cached: bool, i: usize, shown: Option<usize>) -> Option<Option<usize>> {
    (sel == Some(i) && !cached).then_some(shown)
}

/// Tracks to prefetch: the default and the regular tracks just before and after it in menu
/// order (`regular` is the menu order without forced tracks). No default: none.
fn prefetch_list(regular: &[usize], default: Option<usize>) -> Vec<usize> {
    let Some(p) = default.and_then(|d| regular.iter().position(|&i| i == d)) else { return Vec::new() };
    regular[p.saturating_sub(1)..(p + 2).min(regular.len())].to_vec()
}

/// `prefetch_list` without the tracks of the service's own download (`SubSrc::Text`): of those only
/// the one picked is downloaded (REQ-PLAY-125 (e)).
fn prefetch_picks(subs: &[SubSource], regular: &[usize], default: Option<usize>) -> Vec<usize> {
    prefetch_list(regular, default).into_iter().filter(|&i| !matches!(subs[i].src, SubSrc::Text(_))).collect()
}

/// Subtitle tracks in memory, at most `SUB_CACHE_MAX`. When full, the least recently used
/// track that is not kept (shown, selected, forced, default) goes.
struct SubCache<T> {
    map: HashMap<usize, (T, u64)>,
    /// Use counter: a larger value is a more recent use.
    tick: u64,
}

impl<T> Default for SubCache<T> {
    fn default() -> Self {
        SubCache { map: HashMap::new(), tick: 0 }
    }
}

impl<T: Clone> SubCache<T> {
    fn contains(&self, i: usize) -> bool {
        self.map.contains_key(&i)
    }

    /// Get without marking it used (drawing the forced track every frame).
    fn peek(&self, i: usize) -> Option<&T> {
        self.map.get(&i).map(|(t, _)| t)
    }

    /// Get and mark it used.
    fn get(&mut self, i: usize) -> Option<T> {
        self.tick += 1;
        let tick = self.tick;
        self.map.get_mut(&i).map(|(t, used)| {
            *used = tick;
            t.clone()
        })
    }

    /// Add track `i` and return the evicted tracks, least recently used first.
    fn insert(&mut self, i: usize, t: T, keep: &[usize]) -> Vec<usize> {
        self.tick += 1;
        self.map.insert(i, (t, self.tick));
        let mut old: Vec<(u64, usize)> = self.map.iter().filter(|(j, _)| **j != i && !keep.contains(j)).map(|(j, (_, used))| (*used, *j)).collect();
        old.sort_unstable();
        let n = self.map.len().saturating_sub(SUB_CACHE_MAX).min(old.len());
        let out: Vec<usize> = old[..n].iter().map(|&(_, j)| j).collect();
        for j in &out {
            self.map.remove(j);
        }
        out
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::app_window::{WinButton, button_rect, draw_buttons};
    use crate::player_next::{SubKind, SubPick};

    /// A track named as its code, downloaded when picked; its text is at 50 s.
    pub(crate) fn text_track(lang: &str, kind: SubKind) -> SubSource {
        let text = || Ok("WEBVTT\n\n00:00:50.000 --> 00:00:51.000\nhi\n".to_string());
        SubSource { lang: lang.into(), name: lang.into(), forced: false, kind, src: SubSrc::Text(SubText::new(text)) }
    }

    /// Settings of a player with `subs` that wants the subtitle language `want`.
    pub(crate) fn config(subs: Vec<SubSource>, want: &str) -> Config {
        Config {
            title: String::new(),
            bar_title: BarTitle::default(),
            subs,
            subs_later: None,
            sub_lang: want.into(),
            sub_memory: None,
            audio: Vec::new(),
            sub_bg_opacity: 0,
            test_content: false,
            exit_on_error: false,
            episodes: None,
            intro: None,
            recap: None,
        }
    }

    /// The remembered subtitle choice (REQ-PLAY-125 (a), (g)), in a settings file of the test.
    mod sub_memory {
        use super::*;
        use crate::player_next::NextTracks;
        use crate::service::ServiceId;
        use std::sync::atomic::{AtomicU32, Ordering};

        struct Dir(std::path::PathBuf);

        impl Dir {
            fn new() -> Dir {
                static SEQ: AtomicU32 = AtomicU32::new(0);
                let d = std::env::temp_dir().join(format!("sub-memory-{}-{}", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
                let _ = std::fs::remove_dir_all(&d);
                std::fs::create_dir_all(&d).unwrap();
                Dir(d)
            }
            fn file(&self) -> std::path::PathBuf {
                self.0.join("settings.json")
            }
            fn write(&self, text: &str) {
                std::fs::write(self.file(), text).unwrap();
            }
            /// None: no file.
            fn text(&self) -> Option<String> {
                std::fs::read_to_string(self.file()).ok()
            }
            fn memory(&self, service: ServiceId) -> SubMemory {
                SubMemory { service, file: self.file() }
            }
            /// A new player of a Netflix video with the regular tracks `langs`.
            fn play(&self, langs: &[&str]) -> Player {
                self.play_of(ServiceId::Netflix, langs.iter().map(|l| text_track(l, SubKind::Regular)).collect())
            }
            fn play_of(&self, service: ServiceId, subs: Vec<SubSource>) -> Player {
                open(config(subs, "zh-Hant").with_memory(self.memory(service)))
            }
        }

        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        fn open(cfg: Config) -> Player {
            Player::over(Box::new(FakeMedia::default()), cfg, egui::Context::default())
        }

        fn on(p: &Player) -> Option<&str> {
            p.sel.map(|i| p.subs[i].lang.as_str())
        }

        /// Pick `lang` in the subtitle menu (`off`: "關閉").
        fn pick(p: &mut Player, lang: &str) {
            let item = if lang == "off" { 0 } else { p.order.iter().position(|&i| p.subs[i].lang == lang).unwrap() + 1 };
            p.menu_pick(MenuKind::Subs, item, "menu-key");
        }

        #[test]
        fn a_picked_language_is_on_after_a_restart() {
            let d = Dir::new();
            let mut p = d.play(&["en", "zh-Hant"]);
            assert_eq!(on(&p), Some("zh-Hant"));
            pick(&mut p, "en");
            drop(p);
            assert_eq!(on(&d.play(&["en", "zh-Hant"])), Some("en"));
        }

        /// "關閉" stays, downloads nothing, and carries to the next video as the user's choice.
        #[test]
        fn off_is_off_after_a_restart() {
            let d = Dir::new();
            pick(&mut d.play(&["en", "zh-Hant"]), "off");
            let asked: Arc<AtomicU32> = Arc::default();
            let n = asked.clone();
            let text = move || {
                n.fetch_add(1, Ordering::SeqCst);
                Ok("WEBVTT\n".to_string())
            };
            let track = SubSource { src: SubSrc::Text(SubText::new(text)), ..text_track("zh-Hant", SubKind::Regular) };
            let mut p = d.play_of(ServiceId::Netflix, vec![track]);
            let end = Instant::now() + Duration::from_millis(200);
            pass_until(&mut p, |_| Instant::now() > end);
            assert_eq!((on(&p), asked.load(Ordering::SeqCst)), (None, 0));
            assert_eq!(p.carry(&[]).subs, SubPick::Off);
        }

        #[test]
        fn services_do_not_share_the_choice() {
            let d = Dir::new();
            d.write(r#"{"volume":40,"other":[1],"sub_pref_youtube":"en","sub_pref_disney":"off"}"#);
            let mut p = d.play(&["en", "ja", "zh-Hant"]);
            assert_eq!(on(&p), Some("zh-Hant"));
            pick(&mut p, "ja");
            let got: serde_json::Value = serde_json::from_str(&d.text().unwrap()).unwrap();
            assert_eq!(got, serde_json::json!({"volume": 40, "other": [1], "sub_pref_youtube": "en", "sub_pref_disney": "off", "sub_pref_netflix": "ja"}));
            let of = |s| d.play_of(s, ["en", "ja", "zh-Hant"].map(|l| text_track(l, SubKind::Regular)).into());
            assert_eq!(on(&of(ServiceId::YouTube)), Some("en"));
            assert_eq!(on(&of(ServiceId::Disney)), None);
        }

        #[test]
        fn sources_in_order() {
            let s = |v: &str| Some(v.to_string());
            assert_eq!(start_sub_lang(s("en"), s("ja"), s("ko")), "en");
            assert_eq!(start_sub_lang(None, s("ja"), s("ko")), "ja");
            assert_eq!(start_sub_lang(None, None, s("ko")), "ko");
            assert_eq!(start_sub_lang(None, None, None), "zh-Hant");
        }

        /// (g5): no file, no field: no value and no warning.
        #[test]
        fn no_choice_is_no_warning() {
            let d = Dir::new();
            assert_eq!(d.memory(ServiceId::Netflix).load(), (None, None));
            d.write(r#"{"volume":40,"sub_pref_youtube":"en"}"#);
            assert_eq!(d.memory(ServiceId::Netflix).load(), (None, None));
            assert_eq!(on(&d.play(&["en", "zh-Hant"])), Some("zh-Hant"));
        }

        /// (g5): a bad value or file: a warning without the value, the default, the file stays.
        #[test]
        fn a_bad_value_is_no_choice() {
            let d = Dir::new();
            let long = format!(r#"{{"sub_pref_netflix":"{}"}}"#, "a".repeat(36));
            for text in [r#"{"sub_pref_netflix":"xx xx"}"#, r#"{"sub_pref_netflix":""}"#, &long, r#"{"sub_pref_netflix":7}"#, "{xx xx"] {
                d.write(text);
                let (v, warning) = d.memory(ServiceId::Netflix).load();
                let warning = warning.expect(text);
                assert!(v.is_none() && !warning.contains("xx") && !warning.contains('\n'), "{warning}");
                assert_eq!(on(&d.play(&["en", "zh-Hant"])), Some("zh-Hant"), "{text}");
                assert_eq!(d.text().as_deref(), Some(text));
            }
        }

        /// (g1): the default rule, a carried choice (next episode, after an ad) and `C` save nothing.
        #[test]
        fn only_the_menu_saves() {
            let d = Dir::new();
            assert_eq!(on(&d.play(&["zh-Hant"])), Some("zh-Hant"));
            assert_eq!(on(&d.play(&["en"])), None);
            for subs in [SubPick::On { lang: "en".into(), kind: SubKind::Regular }, SubPick::Off, SubPick::Missing { want: "ja".into() }] {
                let mut p = d.play(&["en", "zh-Hant"]);
                p.carry_tracks(NextTracks { audio: "-".into(), audio_match: true, subs });
                assert_ne!(on(&p), Some("zh-Hant"));
            }
            let mut p = d.play(&["en", "zh-Hant"]);
            p.toggle_subs("key");
            assert_eq!(on(&p), None);
            assert_eq!(d.text(), None);
            assert_eq!(on(&d.play(&["en", "zh-Hant"])), Some("zh-Hant"));
        }

        #[test]
        fn a_video_without_the_language_keeps_the_choice() {
            let d = Dir::new();
            pick(&mut d.play(&["zh-TW"]), "zh-TW");
            let saved = d.text();
            assert!(saved.is_some());
            assert_eq!(on(&d.play(&["en"])), None);
            assert_eq!(d.text(), saved);
            assert_eq!(on(&d.play(&["en", "zh-TW"])), Some("zh-TW"));
        }

        /// "關閉" as the only item, and a player that remembers nothing (an ad): nothing is saved.
        #[test]
        fn off_without_tracks_is_no_choice() {
            let d = Dir::new();
            pick(&mut d.play(&[]), "off");
            let forced = SubSource { forced: true, ..text_track("en", SubKind::Regular) };
            pick(&mut d.play_of(ServiceId::Netflix, vec![forced]), "off");
            let mut ad = open(config(vec![text_track("en", SubKind::Regular)], "zh-Hant"));
            pick(&mut ad, "off");
            assert_eq!(d.text(), None);
        }

        /// A language code that cannot be saved: the pick works in this play.
        #[test]
        fn a_code_of_another_format_is_not_saved() {
            let d = Dir::new();
            let mut p = d.play(&["a_b"]);
            pick(&mut p, "a_b");
            assert_eq!((on(&p), d.text()), (Some("a_b"), None));
        }
    }

    /// Passes of `p` until `done`, at most 30 s.
    pub(crate) fn pass_until(p: &mut Player, done: impl Fn(&Player) -> bool) {
        let (ctx, end) = (p.ctx.clone(), Instant::now() + Duration::from_secs(30));
        while !done(p) {
            assert!(Instant::now() < end, "it does not come");
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| {
                p.update_over(ui);
            });
            out.textures_delta.clear();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The errors that come while a `FakeMedia` plays, and `Stopper::stop`.
    #[derive(Default)]
    pub(crate) struct Fails {
        pub fatal: Option<String>,
        pub net: Option<String>,
        pub stopped: bool,
    }

    /// A movie of 100 s that plays; each tick goes on 0.1 s.
    #[derive(Default)]
    pub(crate) struct FakeMedia {
        pos: f64,
        error: Option<String>,
        pub fails: Arc<std::sync::Mutex<Fails>>,
        /// Its `Weak` tells that the player was dropped.
        pub alive: Arc<()>,
        paused: bool,
        /// None: 1x.
        speed: Option<f64>,
        /// Why it cannot step a frame.
        no_step: Option<&'static str>,
        step: Option<Result<i64, &'static str>>,
    }

    impl Media for FakeMedia {
        fn tick(&mut self) -> crate::engine::Tick {
            if !self.paused {
                self.pos += 0.1;
            }
            let stopped = self.fails.lock().unwrap().stopped;
            crate::engine::Tick { frame: None, wait: (!stopped).then_some(Duration::from_millis(100)) }
        }
        fn picture(&self) -> Option<(u32, u32)> {
            Some((1280, 720))
        }
        fn display_size(&self) -> Option<(u32, u32)> {
            Some((1280, 720))
        }
        fn set_waker(&self, _f: Box<dyn Fn() + Send + Sync>) {}
        fn error(&self) -> Option<String> {
            let f = self.fails.lock().unwrap();
            // As `View::error`: None after a stop.
            self.error.clone().or_else(|| f.fatal.clone()).or_else(|| f.net.clone()).filter(|_| !f.stopped)
        }
        fn net_error(&self) -> Option<String> {
            self.fails.lock().unwrap().net.clone()
        }
        fn ended(&self) -> bool {
            self.pos >= 100.0
        }
        fn pause(&mut self, on: bool) {
            if !on {
                self.fails.lock().unwrap().net = None;
            }
            self.paused = on;
        }
        fn is_paused(&self) -> bool {
            self.paused
        }
        fn expired(&self) -> Option<(&'static str, f64)> {
            None
        }
        fn fail_expired(&self) {}
        fn set_volume(&self, _v: f32) {}
        fn set_speed(&mut self, speed: f64) {
            self.speed = Some(speed);
        }
        fn speed(&self) -> f64 {
            self.speed.unwrap_or(1.0)
        }
        fn has_audio(&self) -> bool {
            true
        }
        fn position(&self) -> Option<f64> {
            Some(self.pos)
        }
        fn buffered_end(&self) -> Option<f64> {
            None
        }
        fn duration(&self) -> Option<f64> {
            Some(100.0)
        }
        fn audio_tracks(&self) -> Vec<String> {
            vec!["a".into()]
        }
        fn audio_track(&self) -> usize {
            0
        }
        fn seek(&mut self, t: f64) {
            self.pos = t.clamp(0.0, 99.5);
        }
        fn step_frame(&mut self, next: bool) -> Result<(), &'static str> {
            if let Some(why) = self.no_step {
                return Err(why);
            }
            self.pos += if next { 0.04 } else { -0.04 };
            self.step = Some(Ok((self.pos * 1e6) as i64));
            Ok(())
        }
        fn take_step(&mut self) -> Option<Result<i64, &'static str>> {
            self.step.take()
        }
        fn set_audio_track(&mut self, _i: usize) {}
        fn take_event(&mut self) -> Option<crate::engine::EventReport> {
            None
        }
    }

    /// The embedded player in a window, or a play overlay, that follows what it asks for.
    struct Win {
        ctx: egui::Context,
        p: Player,
        fullscreen: bool,
        maximized: bool,
        /// The window system was asked to move the window.
        moves: u32,
        /// `Maximized` commands.
        max_cmds: u32,
        t: f64,
        /// A focused text field next to the player.
        text: Option<String>,
        state: PlayerState,
        /// Size when not in fullscreen.
        size: Vec2,
    }

    const WIN: Vec2 = Vec2::new(1000.0, 700.0);

    impl Win {
        fn new(youtube: bool) -> Win {
            Win::with(youtube, FakeMedia::default())
        }

        fn with(youtube: bool, media: FakeMedia) -> Win {
            let ctx = egui::Context::default();
            let cfg = Config {
                title: String::new(),
                bar_title: BarTitle::default(),
                subs: Vec::new(),
                subs_later: None,
                sub_lang: String::new(),
                sub_memory: None,
                audio: Vec::new(),
                sub_bg_opacity: 0,
                test_content: false,
                exit_on_error: false,
                episodes: None,
                intro: None,
                recap: None,
            };
            let mut p = Player::over(Box::new(media), cfg, ctx.clone());
            p.layout_log = true;
            if youtube {
                p.set_windowed();
            }
            let mut w = Win { ctx, p, fullscreen: false, maximized: false, moves: 0, max_cmds: 0, t: 0.0, text: None, state: PlayerState::Running, size: WIN };
            w.frame(vec![Event::PointerMoved(Pos2::new(500.0, 300.0))]);
            w
        }

        fn size(&self) -> Vec2 {
            if self.fullscreen { Vec2::new(1920.0, 1080.0) } else { self.size }
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.t += 0.05;
            let mut raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size())), time: Some(self.t), events, ..Default::default() };
            let v = raw.viewports.entry(egui::ViewportId::ROOT).or_default();
            (v.fullscreen, v.maximized) = (Some(self.fullscreen), Some(self.maximized));
            self.p.raw_input(&mut raw);
            if self.p.windowed {
                self.p.set_overlay(self.fullscreen, self.maximized, self.size());
            }
            let (p, state, text) = (&mut self.p, &mut self.state, &mut self.text);
            let mut out = self.ctx.run_ui(raw, |ui| {
                *state = p.update_over(ui);
                if let Some(t) = text {
                    ui.put(Rect::from_min_size(Pos2::new(300.0, 100.0), Vec2::new(200.0, 30.0)), egui::TextEdit::singleline(t)).request_focus();
                }
            });
            out.textures_delta.clear();
            match self.p.take_overlay_ask() {
                Some(OverlayAsk::Fullscreen(on)) => self.fullscreen = on,
                Some(OverlayAsk::Card) => self.maximized = false,
                Some(OverlayAsk::Drag) => self.moves += 1,
                None => {}
            }
            for c in &out.viewport_output[&egui::ViewportId::ROOT].commands {
                assert!(!self.p.windowed || matches!(c, egui::ViewportCommand::SetTheme(_)), "the overlay sends no window command: {c:?}");
                match c {
                    egui::ViewportCommand::Fullscreen(on) => self.fullscreen = *on,
                    egui::ViewportCommand::Maximized(on) => {
                        self.maximized = *on;
                        self.max_cmds += 1;
                    }
                    egui::ViewportCommand::StartDrag => {
                        assert!(!self.fullscreen, "out of fullscreen first");
                        self.moves += 1;
                    }
                    _ => {}
                }
            }
        }

        fn key(&mut self, key: Key) {
            self.press(key, Modifiers::NONE);
        }

        fn shift(&mut self, key: Key) {
            self.press(key, Modifiers::SHIFT);
        }

        fn press(&mut self, key: Key, modifiers: Modifiers) {
            self.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
            self.frame(Vec::new());
        }

        fn pos(&self) -> f64 {
            self.p.view.position().unwrap()
        }

        /// Paused at `t`, so the position only moves by keys.
        fn paused_at(&mut self, t: f64) {
            self.p.view.pause(true);
            self.p.view.seek(t);
        }

        fn click(&mut self, pos: Pos2) {
            let b = |pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            self.frame(vec![Event::PointerMoved(pos)]);
            self.frame(vec![b(true)]);
            self.frame(vec![b(false)]);
        }

        /// Press on the picture, move by `dx`, release, and wait for a click to count.
        fn drag(&mut self, dx: f32) {
            let at = Pos2::new(300.0, 300.0);
            let b = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            let to = at + Vec2::new(dx, 0.0);
            self.frame(vec![Event::PointerMoved(at)]);
            self.frame(vec![b(at, true)]);
            self.frame(vec![Event::PointerMoved(to)]);
            self.frame(vec![b(to, false)]);
            std::thread::sleep(DOUBLE_CLICK);
            self.frame(Vec::new());
        }

        /// The center of a control in the last `[ui] layout` line.
        fn control(&self, name: &str) -> Pos2 {
            let l = &self.p.last_layout;
            let r = l.split(' ').find_map(|w| w.strip_prefix(&format!("{name}="))).unwrap_or_else(|| panic!("no {name} in {l}"));
            let n: Vec<f32> = r.split("..").flat_map(|p| p.split(',')).map(|v| v.parse().unwrap()).collect();
            Pos2::new((n[0] + n[2]) / 2.0, (n[1] + n[3]) / 2.0)
        }

        fn playing(&self) -> bool {
            self.state == PlayerState::Running
        }
    }

    /// REQ-PLAY-072 (1) to (3): the seek keys, for YouTube and the other services.
    #[test]
    fn hotkeys_seek_targets() {
        for youtube in [true, false] {
            let mut w = Win::new(youtube);
            w.paused_at(50.0);
            for (key, want) in [
                (Key::J, 40.0),
                (Key::ArrowLeft, 30.0),
                (Key::L, 40.0),
                (Key::ArrowRight, 50.0),
                (Key::Num0, 0.0),
                (Key::Num1, 10.0),
                (Key::Num2, 20.0),
                (Key::Num3, 30.0),
                (Key::Num4, 40.0),
                (Key::Num5, 50.0),
                (Key::Num6, 60.0),
                (Key::Num7, 70.0),
                (Key::Num8, 80.0),
                (Key::Num9, 90.0),
                (Key::Home, 0.0),
                // The engine stops short of the end and plays the rest.
                (Key::End, 99.5),
            ] {
                w.key(key);
                assert!((w.pos() - want).abs() < 1e-6, "youtube={youtube} {key:?}: {}", w.pos());
            }
            assert!(w.p.view.is_paused() && w.playing());
        }
    }

    /// UX-SEEK-FEEDBACK, in the 800×513 window of `docs/qa/UX-SEEK-OBS.md`: the hint of the keys
    /// and the bar buttons, paused, with and without the control bar (REQ-UX-103, 105).
    #[test]
    fn seek_hint_of_keys_and_buttons() {
        for youtube in [true, false] {
            let mut w = Win::new(youtube);
            w.size = Vec2::new(800.0, 513.0);
            w.paused_at(20.0);
            w.key(Key::ArrowRight);
            assert_eq!(w.p.seekfx.line(), "[ui] seekfx rect=680,227,60x60 text=+10 秒");
            assert!(w.p.view.is_paused() && (w.pos() - 30.0).abs() < 1e-6);
            w.key(Key::ArrowLeft);
            assert_eq!(w.p.seekfx.line(), "[ui] seekfx rect=60,227,60x60 text=−10 秒");
            for name in ["fwd10", "back10"] {
                w.p.seekfx.age(2000);
                w.frame(Vec::new());
                assert_eq!(w.p.seekfx.shown(), None, "gone");
                w.click(w.control(name));
                assert_eq!(w.p.seekfx.shown(), Some(if name == "fwd10" { "+10 秒" } else { "−10 秒" }));
            }
            // Playing, the mouse still for long: the bar is hidden. A key shows it again, so the
            // second press has the bar.
            w.p.view.pause(false);
            w.p.seekfx.age(2000);
            w.p.last_move = Instant::now() - Duration::from_secs(60);
            w.frame(Vec::new());
            assert!(!w.p.bar_shown);
            w.p.seek_to(w.pos() + 10.0, "right");
            w.p.last_move = Instant::now() - Duration::from_secs(60);
            w.frame(Vec::new());
            assert!(!w.p.bar_shown);
            let hidden = w.p.seekfx.line().to_string();
            assert!(hidden.contains("rect=680,227,60x60"), "{hidden}");
            w.p.seekfx.age(2000);
            w.frame(Vec::new());
            w.key(Key::L);
            assert!(w.p.bar_shown);
            assert_eq!(w.p.seekfx.line(), hidden);
        }
    }

    /// REQ-UX-105 (2) to (4): the jumps, and no hint for a drag of the progress bar and in an ad.
    #[test]
    fn seek_hint_of_jumps_drag_and_ad() {
        let mut w = Win::new(true);
        for (from, key, want) in [(20.0, Key::Num5, "+30 秒"), (80.0, Key::Home, "−1:20"), (50.0, Key::Home, "−50 秒")] {
            w.paused_at(from);
            w.key(key);
            assert_eq!(w.p.seekfx.shown(), Some(want));
        }
        w.p.seekfx.age(2000);
        w.frame(Vec::new());

        w.paused_at(20.0);
        let from = w.control("track");
        let b = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        let to = from + Vec2::new(100.0, 0.0);
        w.frame(vec![Event::PointerMoved(from)]);
        w.frame(vec![b(from, true)]);
        w.frame(vec![Event::PointerMoved(to)]);
        assert!(w.p.drag.is_some() && w.p.seekfx.shown().is_none());
        w.frame(vec![b(to, false)]);
        assert!(w.pos() > 50.0 && w.p.seekfx.shown().is_none(), "{}", w.pos());

        w.p.set_ad_stage(1, 1);
        w.paused_at(20.0);
        for k in [Key::ArrowRight, Key::L, Key::Num5] {
            w.key(k);
            assert!((w.pos() - 20.0).abs() < 1e-6 && w.p.seekfx.shown().is_none(), "{k:?}");
        }
        w.p.seek_to(50.0, "timestamp");
        w.frame(Vec::new());
        assert!(w.p.seekfx.shown().is_none());
    }

    /// REQ-PLAY-072 (4): with a menu open, and with the focus in a text field, no key seeks,
    /// steps a frame or changes the video.
    #[test]
    fn hotkeys_leave_menus_and_text_fields_alone() {
        let keys = [Key::J, Key::L, Key::Num5, Key::Home, Key::End, Key::Period, Key::Comma];
        for menu in [Key::A, Key::S] {
            let mut w = Win::new(true);
            w.paused_at(42.0);
            w.key(menu);
            for k in keys {
                w.key(k);
            }
            w.shift(Key::N);
            assert!((w.pos() - 42.0).abs() < 1e-6 && w.p.menu.is_some(), "{menu:?}: {}", w.pos());
            assert_eq!(w.p.take_video_step(), None);
        }
        let mut w = Win::new(true);
        w.paused_at(42.0);
        w.text = Some(String::new());
        w.frame(Vec::new());
        for k in keys.into_iter().chain([Key::M, Key::Q, Key::Space]) {
            w.key(k);
        }
        w.shift(Key::Period);
        assert!((w.pos() - 42.0).abs() < 1e-6 && w.playing() && w.p.view.is_paused() && !w.p.muted);
        assert_eq!(w.p.view.speed(), 1.0);
    }

    /// REQ-PLAY-073: `.` and `,` step while paused, do nothing while playing, and change nothing
    /// when the media cannot step.
    #[test]
    fn hotkeys_frame_step() {
        let mut w = Win::new(false);
        w.paused_at(10.0);
        w.key(Key::Period);
        w.key(Key::Period);
        assert!((w.pos() - 10.08).abs() < 1e-6, "{}", w.pos());
        w.key(Key::Comma);
        assert!((w.pos() - 10.04).abs() < 1e-6 && w.p.view.is_paused());

        w.p.view.pause(false);
        let mut same = Win::new(false);
        same.p.view.seek(w.pos());
        w.key(Key::Period);
        same.frame(Vec::new());
        same.frame(Vec::new());
        assert!((w.pos() - same.pos()).abs() < 1e-6, "playing: only the clock moves");

        let mut w = Win::with(false, FakeMedia { no_step: Some("test"), ..Default::default() });
        w.paused_at(10.0);
        w.key(Key::Period);
        w.key(Key::Comma);
        assert_eq!((w.pos(), w.p.view.is_paused()), (10.0, true));
    }

    /// REQ-PLAY-074: the steps of each service, both ends, the text in the middle, and the
    /// highlight of the open speed menu.
    #[test]
    fn hotkeys_speed_steps() {
        let mut w = Win::new(false);
        let run = |w: &mut Win, key: Key, want: &[f64]| {
            for s in want {
                w.shift(key);
                assert_eq!(w.p.view.speed(), *s);
                assert_eq!(w.p.speed_note.map(|n| n.0), Some(*s));
            }
        };
        run(&mut w, Key::Period, &[1.25, 1.5, 1.5]);
        run(&mut w, Key::Comma, &[1.25, 1.0, 0.75, 0.5, 0.5]);
        let mut w = Win::new(true);
        run(&mut w, Key::Period, &[1.25, 1.5, 1.75, 2.0, 2.0]);
        run(&mut w, Key::Comma, &[1.75, 1.5, 1.25, 1.0, 0.75, 0.5, 0.25, 0.25]);
        // The plain keys do not change the speed.
        w.key(Key::Period);
        assert_eq!(w.p.view.speed(), 0.25);

        w.key(Key::S);
        assert_eq!(w.p.menu.as_ref().unwrap().hi, 0);
        run(&mut w, Key::Period, &[0.5]);
        assert_eq!(w.p.menu.as_ref().unwrap().hi, 1);
        // The text goes away after 1 s.
        w.p.speed_note = Some((0.5, Instant::now() - Duration::from_millis(1001)));
        w.frame(Vec::new());
        assert!(w.p.speed_note.is_none());
    }

    /// REQ-PLAY-075: `Shift`+`N` and `Shift`+`P` ask for another video of YouTube only; with
    /// the episodes of another service `Shift`+`N` does not play the next one, `N` does.
    #[test]
    fn hotkeys_video_step_is_youtube_only() {
        let mut w = Win::new(true);
        w.shift(Key::N);
        assert_eq!(w.p.take_video_step(), Some(true));
        w.shift(Key::P);
        assert_eq!(w.p.take_video_step(), Some(false));
        w.key(Key::N);
        w.key(Key::P);
        assert_eq!((w.p.take_video_step(), w.playing()), (None, true));

        let mut w = Win::new(false);
        let item = |n| crate::player_next::EpisodeItem { number: n, title: String::new(), runtime_s: None, unreleased: None };
        w.p.next = Some(crate::player_next::NextState::new(crate::player_next::Episodes {
            season: String::new(),
            list: vec![item(1), item(2)],
            current: 0,
            next_season: None,
            credits_s: None,
            late_credits: Default::default(),
            unattended: 0,
        }));
        w.shift(Key::N);
        w.shift(Key::P);
        assert_eq!((w.p.take_video_step(), w.playing()), (None, true));
        w.key(Key::N);
        assert_eq!(w.state, PlayerState::Closed("next"));
    }

    /// Design `Y-ADS-PLAY.md` section 2: with a subtitle to pick, `C` picks it outside an ad and
    /// does nothing in an ad; `A` and the right-click menu open no panel in an ad.
    #[test]
    fn c_and_a_do_nothing_in_an_ad_even_with_a_subtitle() {
        let mut w = Win::new(true);
        w.p.subs.push(SubSource { lang: "en".into(), name: "en".into(), forced: false, kind: crate::player_next::SubKind::Regular, src: SubSrc::Text(SubText::new(|| Ok("WEBVTT\n".into()))) });
        w.p.order = vec![0];
        w.key(Key::C);
        assert_eq!(w.p.sel, Some(0), "outside an ad C picks the subtitle");
        w.key(Key::C);
        assert_eq!(w.p.sel, None);
        w.p.set_ad_stage(1, 1);
        w.key(Key::C);
        assert_eq!(w.p.sel, None, "C does nothing in an ad");
        w.key(Key::A);
        assert!(w.p.menu.is_none(), "A opens no panel in an ad");
        w.p.context_pick("tracks", Instant::now());
        assert!(w.p.menu.is_none() && w.p.sel.is_none());
        assert!(w.p.context_items().iter().all(|i| i.code != "tracks"));
    }

    /// Y-ADS-MIDROLL: the caller ends the stage of the video. The player asks for the next stage, shows
    /// no error, and is paused; before that the video is no ad (a seek works).
    #[test]
    fn stage_over_gives_the_next_stage_and_no_error() {
        let mut w = Win::new(true);
        let over = Arc::new(AtomicBool::new(false));
        w.p.set_stage_over(over.clone());
        w.frame(Vec::new());
        let at = w.pos();
        w.key(Key::L);
        assert!(w.playing() && w.pos() > at && w.p.ad_stage.is_none());
        over.store(true, std::sync::atomic::Ordering::SeqCst);
        w.frame(Vec::new());
        assert_eq!(w.state, PlayerState::NextStage);
        assert!(w.p.view.is_paused());
    }

    struct NoHttp;
    impl crate::youtube_play::Http for NoHttp {
        fn request(&self, _: &str, _: &str, _: &[(String, String)], _: Option<&str>) -> Result<String, crate::youtube_play::Error> {
            Ok(String::new())
        }
    }

    /// Ad 1 of 1 past its skip time of 5 s, and the errors of its engine.
    fn ad_past_its_skip_time() -> (Win, Arc<crate::youtube_ads::AdRun>, Arc<std::sync::Mutex<Fails>>) {
        use crate::youtube_ads::{Ad, AdRun, PingSender};
        let client = crate::youtube_play::Client::new("UA", &[], &serde_json::json!({"client": {"clientName": "WEB", "clientVersion": "2.0"}})).unwrap();
        let ad = Ad { video_id: "ad1".into(), length_ms: Some(10_000), skip_ms: Some(5000), pings: Default::default(), stream: None };
        let run = Arc::new(AdRun::new(vec![ad], "N", PingSender::start(Arc::new(NoHttp), client, |_| {}), |_| {}));
        let media = FakeMedia::default();
        let fails = media.fails.clone();
        let mut w = Win::with(true, media);
        w.p.set_ad_stage(1, 1);
        w.p.set_ad_run(Some(run.clone()));
        for s in [0.0, 5.0] {
            run.observe(&Snapshot { position_s: Some(s), paused: false, ended: false, audio_track: 0, seeks: 0 });
        }
        w.frame(Vec::new());
        assert!(w.playing() && w.p.ad_view().unwrap().skip == crate::youtube_ads::SkipUi::Ready);
        (w, run, fails)
    }

    /// REQ-YT-084, lead decision 240: past the skip time the ad fails to decode, or its segments
    /// do not arrive (the watch thread of the caller has not seen it yet). `Enter`, the place of the skip
    /// button, the play keys and the end of the streams start no next stage; the message is `AD_FAILED_MSG`.
    /// The same for the ads before the video and in the middle: both are ad stages here.
    #[test]
    fn an_ad_that_failed_cannot_be_skipped() {
        use crate::youtube_ads::Phase;
        // Without an error, `Enter` and the button skip.
        let button = Rect::from_min_size(Pos2::ZERO, WIN);
        let button = Pos2::new(button.right() - crate::theme::player_skip::MARGIN_RIGHT, bar_rect(button).top() - crate::theme::player_skip::MARGIN_BOTTOM) - crate::theme::player_skip::SIZE_AD / 2.0;
        for click in [false, true] {
            let (mut w, run, _) = ad_past_its_skip_time();
            if click { w.click(button) } else { w.key(Key::Enter) }
            assert_eq!((w.state, run.phase()), (PlayerState::NextStage, Phase::Content), "click={click}");
        }
        for net in [false, true] {
            let (mut w, run, fails) = ad_past_its_skip_time();
            let e = Some("x".to_string());
            *fails.lock().unwrap() = if net { Fails { net: e, ..Default::default() } } else { Fails { fatal: e, ..Default::default() } };
            for k in [Key::Enter, Key::Space, Key::K, Key::Enter] {
                w.key(k);
            }
            w.click(button);
            w.p.view.seek(200.0);
            w.p.view.tick();
            w.p.toggle_pause("test", Instant::now());
            w.key(Key::Enter);
            assert_eq!((w.state, run.phase()), (PlayerState::Running, Phase::Ad), "net={net}");
            assert_eq!(w.p.ad_error(), Some(crate::youtube_ads::AD_FAILED_MSG), "net={net}: the error stays for the caller");
        }
    }

    /// `docs/design/Y-ADS-PLAY.md` section 4, point 5: a skip while the ad is paused starts the video
    /// paused, a skip while it plays does not. The pause of the player at a mid-roll break is not the user's.
    #[test]
    fn a_skip_keeps_the_pause() {
        for paused in [true, false] {
            let (mut w, _, _) = ad_past_its_skip_time();
            if paused {
                w.key(Key::K);
            }
            assert!(!w.p.skipped_paused(), "the ad is not over");
            w.key(Key::Enter);
            assert_eq!((w.state, w.p.skipped_paused()), (PlayerState::NextStage, paused));
        }
        let mut w = Win::new(true);
        w.p.set_stage_over(Arc::new(AtomicBool::new(true)));
        w.frame(Vec::new());
        assert!(w.state == PlayerState::NextStage && w.p.view.is_paused() && !w.p.skipped_paused());
    }

    /// REQ-PLAY-076: during an ad, the position, the speed and the video stay; pause, volume,
    /// fullscreen and `Q` work.
    #[test]
    fn hotkeys_during_an_ad() {
        let mut w = Win::new(true);
        assert_eq!((w.p.net_text(), w.p.error_text("x".into())), (NET_MSG, "x".to_string()));
        w.p.set_ad_stage(1, 2);
        let (failed, unplayable) = (crate::youtube_ads::AD_FAILED_MSG, crate::youtube_play::ADS_MSG);
        assert_eq!((w.p.net_text(), w.p.error_text("x".into())), (failed, failed.to_string()));
        assert_eq!(w.p.error_text(unplayable.into()), unplayable, "an ad that cannot be played");
        w.key(Key::K);
        assert!(w.p.view.is_paused());
        let at = w.pos();
        for k in [Key::J, Key::L, Key::ArrowLeft, Key::ArrowRight, Key::Num0, Key::Num5, Key::Num9, Key::Home, Key::End, Key::Comma, Key::Period, Key::S] {
            w.key(k);
        }
        for k in [Key::Comma, Key::Period, Key::N, Key::P] {
            w.shift(k);
        }
        let speed_button = w.control("speed");
        w.click(speed_button);
        assert_eq!((w.pos(), w.p.view.speed(), w.p.take_video_step()), (at, 1.0, None));
        assert!(w.p.menu.is_none() && w.p.speed_note.is_none());
        // `C` and `A`, and the right-click menu: no panel, so the skip button keeps `Enter`.
        let sel = w.p.sel;
        w.key(Key::C);
        w.key(Key::A);
        assert!(w.p.menu.is_none() && w.p.sel == sel, "C and A do nothing in an ad");
        assert!(w.p.context_items().iter().all(|i| i.code != "tracks"), "the menu has no tracks item");
        w.p.context_pick("tracks", Instant::now());
        assert!(w.p.menu.is_none(), "a picked tracks item does nothing in an ad");
        w.key(Key::Space);
        assert!(!w.p.view.is_paused());
        let volume = w.p.volume;
        w.key(Key::ArrowDown);
        assert_eq!(w.p.volume, volume - 10);
        w.key(Key::M);
        assert!(w.p.muted);
        w.key(Key::F);
        assert!(w.fullscreen);
        w.key(Key::Escape);
        assert!(!w.fullscreen && w.playing());
        w.key(Key::Q);
        assert_eq!(w.state, PlayerState::Closed("Q"));
    }

    /// REQ-YT-151 (d): `F`, the button and a double click go to fullscreen and back; `Esc`
    /// only leaves fullscreen.
    #[test]
    fn youtube_fullscreen_and_esc() {
        let mut w = Win::new(true);
        for on in [true, false] {
            w.key(Key::F);
            assert_eq!(w.fullscreen, on, "F");
        }
        for on in [true, false] {
            w.frame(Vec::new());
            w.click(w.control("fullscreen"));
            w.frame(Vec::new());
            assert_eq!(w.fullscreen, on, "button");
        }
        for on in [true, false] {
            let at = Pos2::new(500.0, 300.0);
            w.click(at);
            w.click(at);
            w.frame(Vec::new());
            assert_eq!(w.fullscreen, on, "double click");
            // Not one more click of the same series.
            w.t += 2.0;
            std::thread::sleep(DOUBLE_CLICK);
        }
        w.key(Key::F);
        w.key(Key::Escape);
        assert!(!w.fullscreen && w.playing());
        assert_eq!(w.size(), WIN);
    }

    /// REQ-YT-152 (d): one step for each `Esc`: fullscreen, maximized, then the card closes.
    #[test]
    fn youtube_esc_goes_back_one_step() {
        let mut w = Win::new(true);
        w.maximized = true;
        w.key(Key::F);
        w.key(Key::Escape);
        assert!(!w.fullscreen && w.maximized && w.playing());
        w.key(Key::Escape);
        assert!(!w.maximized && w.playing());
        w.key(Key::Escape);
        assert_eq!(w.state, PlayerState::Closed("Esc"));
    }

    /// REQ-YT-152 (d): `Esc` closes an open menu first, also in fullscreen.
    #[test]
    fn youtube_esc_closes_the_menu_first() {
        for (open, full) in [(Key::A, false), (Key::S, false), (Key::A, true), (Key::S, true)] {
            let mut w = Win::new(true);
            if full {
                w.key(Key::F);
            }
            w.key(open);
            assert!(w.p.menu.is_some());
            w.key(Key::Escape);
            assert!(w.p.menu.is_none() && w.playing());
            assert_eq!(w.fullscreen, full);
        }
    }

    /// The player as the overlay in the middle of a page. The page is 1 widget that counts its clicks
    /// and the button events that it sees.
    struct OnPage {
        w: Win,
        over: Rect,
        clicks: u32,
        buttons: u32,
        /// The window button that was clicked.
        window: Option<WinButton>,
    }

    /// The top bar of the page.
    const TOP: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(1400.0, 80.0));

    impl OnPage {
        fn new(over: Rect) -> OnPage {
            let mut t = OnPage { w: Win::new(true), over, clicks: 0, buttons: 0, window: None };
            t.frame(Vec::new());
            t
        }

        fn frame(&mut self, events: Vec<Event>) {
            let OnPage { w, over, clicks, buttons, window } = self;
            w.t += 0.05;
            let mut raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))), time: Some(w.t), events, ..Default::default() };
            w.p.raw_input(&mut raw);
            w.p.set_overlay(false, false, over.size());
            let (p, state) = (&mut w.p, &mut w.state);
            let mut out = w.ctx.run_ui(raw, |ui| {
                let page = ui.interact(ui.max_rect(), Id::unique("page"), Sense::click());
                *clicks += u32::from(page.clicked() || page.secondary_clicked());
                *buttons += ui.input(|i| i.events.iter().filter(|e| matches!(e, Event::PointerButton { .. })).count() as u32);
                *state = p.update_over(&mut ui.new_child(egui::UiBuilder::new().max_rect(*over)));
                *window = draw_buttons(ui.ctx(), TOP, 36.0, false, None, None).or(*window);
            });
            out.textures_delta.clear();
        }

        /// A click. Gives the clicks and the button events that the page saw.
        fn click(&mut self, pos: Pos2, button: egui::PointerButton) -> (u32, u32) {
            (self.clicks, self.buttons) = (0, 0);
            let b = |pressed| Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
            for e in [vec![Event::PointerMoved(pos)], vec![b(true)], vec![b(false)]] {
                self.frame(e);
            }
            (self.clicks, self.buttons)
        }

        /// Paused, after the wait of a single click on the picture.
        fn paused(&mut self) -> bool {
            std::thread::sleep(DOUBLE_CLICK);
            self.frame(Vec::new());
            self.w.p.view.is_paused()
        }
    }

    /// REQ-YT-152 (k), (5b): with a menu open, a press outside it only closes it: on the page, on
    /// the picture and on the control bar. With no menu open, the page and the player get it.
    #[test]
    fn a_press_outside_the_menu_only_closes_it() {
        use egui::PointerButton::{Primary, Secondary};
        let over = Rect::from_min_size(Pos2::new(300.0, 100.0), Vec2::new(800.0, 450.0));
        let (page, picture) = (Pos2::new(60.0, 700.0), over.min + Vec2::new(40.0, 60.0));
        for kind in [MenuKind::Subs, MenuKind::Speed] {
            let mut t = OnPage::new(over);
            let play = t.w.control("play");
            assert!(over.contains(play));
            for (at, button) in [(page, Primary), (page, Secondary), (picture, Primary), (play, Primary)] {
                t.w.p.open_menu(kind);
                t.frame(Vec::new());
                t.frame(Vec::new());
                let menu = t.w.p.menu_rect.unwrap();
                assert!(!menu.contains(at), "{menu} {at}");
                // In the menu: it stays open.
                assert_eq!(t.click(menu.min + Vec2::splat(2.0), Primary), (0, 2));
                assert!(t.w.p.menu.is_some(), "{kind:?}");
                assert_eq!(t.click(at, button), (0, 0), "{kind:?} {at} {button:?}");
                assert!(t.w.p.menu.is_none() && t.w.playing(), "{kind:?} {at} {button:?}");
                assert!(!t.paused() && !t.w.p.ctxmenu.is_open());
            }
            assert_eq!(t.click(page, Primary), (1, 2));
            assert!(t.w.playing() && !t.paused());
            t.click(picture, Primary);
            assert!(t.paused());
            t.click(play, Primary);
            assert!(!t.paused());
        }
    }

    /// REQ-YT-152 (i): the window buttons work at the first press with a menu open. The top bar
    /// next to them is the page: only the menu closes.
    #[test]
    fn the_window_buttons_work_under_a_menu() {
        use egui::PointerButton::Primary;
        let mut t = OnPage::new(Rect::from_min_size(Pos2::new(300.0, 100.0), Vec2::new(800.0, 450.0)));
        for b in WinButton::ALL {
            t.w.p.open_menu(MenuKind::Subs);
            t.frame(Vec::new());
            t.window = None;
            t.click(button_rect(TOP, 36.0, b).center(), Primary);
            assert_eq!(t.window, Some(b));
            assert!(t.w.p.menu.is_some(), "not a press outside the menu");
            t.window = None;
            assert_eq!(t.click(button_rect(TOP, 36.0, WinButton::Minimize).left_center() - Vec2::new(20.0, 0.0), Primary), (0, 0));
            assert!(t.window.is_none() && t.w.p.menu.is_none());
        }
    }

    /// In fullscreen the control bar works with a menu open, as in the other services. Maximized is
    /// as the card (REQ-YT-152 (k)).
    #[test]
    fn the_bar_works_under_a_menu_in_fullscreen_only() {
        for (youtube, full, max) in [(true, true, false), (true, true, true), (false, true, false), (false, false, false), (true, false, true), (true, false, false)] {
            let mut w = Win::new(youtube);
            w.maximized = max;
            if full {
                w.key(Key::F);
            }
            w.p.open_menu(MenuKind::Subs);
            w.frame(Vec::new());
            assert_eq!(w.fullscreen, full);
            w.click(w.control("play"));
            let works = full || !youtube;
            assert_eq!((w.p.view.is_paused(), w.p.menu.is_some()), (works, works), "youtube={youtube} full={full} max={max}");
        }
    }

    /// The overlay goes to fullscreen between the press that closed the menu and its release: the
    /// release goes to no one, and the next click works.
    #[test]
    fn fullscreen_between_the_press_and_the_release() {
        let mut w = Win::new(true);
        let at = Pos2::new(60.0, 60.0);
        let b = |pressed| Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        w.p.open_menu(MenuKind::Subs);
        w.frame(Vec::new());
        w.frame(vec![Event::PointerMoved(at)]);
        w.frame(vec![b(true)]);
        assert!(w.p.menu.is_none() && w.p.menu_swallow.is_some());
        w.key(Key::F);
        assert!(w.fullscreen);
        w.frame(vec![b(false)]);
        assert!(w.p.menu_swallow.is_none());
        std::thread::sleep(DOUBLE_CLICK);
        w.frame(Vec::new());
        assert!(!w.p.view.is_paused());
        w.click(w.control("play"));
        assert!(w.p.view.is_paused());
    }

    fn chapters(v: &[(u64, &str)]) -> Vec<Chapter> {
        v.iter().map(|(s, t)| Chapter { title: t.to_string(), start_secs: *s, thumbnail: None }).collect()
    }

    /// The texts of the control bar in the next frame.
    fn bar_texts(w: &mut Win) -> Vec<String> {
        fn texts(s: &egui::Shape, out: &mut Vec<String>) {
            match s {
                egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
                egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                _ => {}
            }
        }
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, w.size())), time: Some(w.t), ..Default::default() };
        let p = &mut w.p;
        let mut out = w.ctx.run_ui(raw, |ui| {
            p.update_over(ui);
        });
        out.textures_delta.clear();
        let mut v = Vec::new();
        out.shapes.iter().for_each(|s| texts(&s.shape, &mut v));
        v
    }

    /// REQ-YT-067 (a), (b): the chapters come after the start; the title follows the position,
    /// the track keeps its length; none in an ad and for a video without chapters.
    #[test]
    fn chapters_on_the_control_bar() {
        let mut w = Win::new(true);
        w.paused_at(10.0);
        let title = |w: &mut Win| bar_texts(w).into_iter().filter(|t| t.starts_with('•')).collect::<Vec<_>>();
        let word = |w: &Win, name: &str| w.p.last_layout.split(' ').find(|x| x.starts_with(name)).map(String::from);
        assert!(title(&mut w).is_empty());
        assert_eq!((word(&w, "chapter="), word(&w, "segments=")), (None, None));
        let plain = word(&w, "track=");
        w.p.set_chapters(&chapters(&[(0, "開場"), (25, "準備"), (60, "完成與心得")]));
        assert_eq!(title(&mut w), ["• 開場"]);
        let track = word(&w, "track=");
        assert!(track != plain && word(&w, "chapter=").is_some());
        assert_eq!(word(&w, "segments=").as_deref(), Some("segments=3"));
        for (t, want) in [(24.9, "• 開場"), (25.0, "• 準備"), (99.0, "• 完成與心得")] {
            w.paused_at(t);
            assert_eq!(title(&mut w), [want]);
            assert_eq!(word(&w, "track="), track);
        }
        w.p.set_ad_stage(1, 1);
        assert!(title(&mut w).is_empty() && word(&w, "segments=").is_none());
        w.p.ad_stage = None;
        w.p.set_chapters(&[]);
        assert!(title(&mut w).is_empty());
        assert_eq!(word(&w, "track="), plain);
    }

    /// The chapters' part of the bar is made once and kept: not again while the video plays or the
    /// same chapters come, but for other chapters, another size and an ad.
    #[test]
    fn chapters_are_not_laid_out_on_each_frame() {
        let mut w = Win::new(true);
        let ch = chapters(&[(0, "開場"), (25, "準備")]);
        w.p.set_chapters(&ch);
        w.frame(Vec::new());
        let n = w.p.chapter_builds;
        for _ in 0..5 {
            w.p.set_chapters(&ch);
            w.frame(Vec::new());
        }
        w.paused_at(30.0);
        assert_eq!(bar_texts(&mut w).iter().filter(|t| *t == "• 準備").count(), 1);
        assert_eq!(w.p.chapter_builds, n);
        w.p.set_chapters(&ch[..1]);
        w.frame(Vec::new());
        assert_eq!(w.p.chapter_builds, n + 1);
        w.key(Key::F);
        w.frame(Vec::new());
        assert_eq!(w.p.chapter_builds, n + 2);
        w.p.set_ad_stage(1, 1);
        w.frame(Vec::new());
        assert_eq!(w.p.chapter_builds, n + 3);
    }

    /// REQ-YT-151 (h): a press that moves on the picture of the overlay asks the browse window for
    /// the move, once, and is no click.
    #[test]
    fn a_drag_in_the_overlay_asks_for_a_move() {
        for full in [false, true] {
            let mut w = Win::new(true);
            w.fullscreen = full;
            w.frame(Vec::new());
            w.drag(40.0);
            assert!(w.moves == 1 && !w.p.view.is_paused(), "full={full}");
            assert_eq!(w.fullscreen, full, "the browse window leaves it");
        }
    }

    /// REQ-PLAY-044 (1) (e), (e2), (g): a drag leaves fullscreen first, then asks for one move; the
    /// window system un-maximizes. The video plays on.
    #[test]
    fn windrag_window_commands() {
        for (full, max) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut w = Win::new(false);
            (w.fullscreen, w.maximized) = (full, max);
            w.frame(Vec::new());
            w.p.fs_saved = Some((Rect::ZERO, Pos2::ZERO));
            w.drag(7.0);
            assert_eq!((w.fullscreen, w.moves, w.max_cmds), (false, 1, 0), "full={full} max={max}");
            assert_eq!(w.size(), WIN);
            assert!(!w.p.view.is_paused());
            assert!(!full || w.p.fs_saved.is_none(), "X11: not moved back");
        }
    }

    /// REQ-YT-152 (e): `Q` and `Backspace` end the play, in the card and in
    /// fullscreen. There is no back button.
    #[test]
    fn youtube_back_ways() {
        for full in [false, true] {
            for (key, via) in [(Key::Q, "Q"), (Key::Backspace, "Backspace")] {
                let mut w = Win::new(true);
                if full {
                    w.key(Key::F);
                }
                w.frame(Vec::new());
                assert!(w.p.last_layout.contains(" play=") && !w.p.last_layout.contains(" back="));
                w.key(key);
                assert_eq!(w.state, PlayerState::Closed(via));
                assert_eq!(w.fullscreen, full, "the overlay goes, or the next video keeps it");
            }
        }
    }

    /// REQ-YT-152 (g): a focused text field gets `Backspace`; the play goes on.
    #[test]
    fn youtube_backspace_in_a_text_field() {
        let mut w = Win::new(true);
        w.text = Some("ab".into());
        w.frame(Vec::new());
        w.frame(Vec::new());
        w.key(Key::Backspace);
        assert_eq!(w.text.as_deref(), Some("a"));
        // `Q` is typed.
        w.frame(vec![Event::Key { key: Key::Q, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }, Event::Text("q".into())]);
        assert_eq!(w.text.as_deref(), Some("aq"));
        assert!(w.playing());
    }

    /// Nothing plays on the loading screen and on the error screen: `Esc` goes back there.
    #[test]
    fn youtube_esc_leaves_loading_and_error() {
        let mut w = Win::new(true);
        w.p.set_loading();
        w.frame(vec![Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
        assert_eq!(w.state, PlayerState::Closed("Esc"));
        let mut w = Win::with(true, FakeMedia { error: Some("x".into()), ..Default::default() });
        w.key(Key::Escape);
        assert_eq!(w.state, PlayerState::Closed("Esc"));
    }

    /// REQ-YT-121 (7): Netflix and Disney+ as before: `Esc` ends the play, leaves fullscreen
    /// before a menu, and `Backspace` does nothing.
    #[test]
    fn other_services_keep_esc() {
        let mut w = Win::new(false);
        w.key(Key::Backspace);
        assert!(w.playing());
        w.key(Key::F);
        w.key(Key::A);
        w.key(Key::Escape);
        assert!(!w.fullscreen && w.p.menu.is_some() && w.playing());
        w.key(Key::Escape);
        assert!(w.p.menu.is_none() && w.playing());
        w.key(Key::Escape);
        assert_eq!(w.state, PlayerState::Closed("Esc"));
        // They keep the back button: their window has no ×.
        let mut w = Win::new(false);
        w.frame(Vec::new());
        w.click(w.control("back"));
        assert_eq!(w.state, PlayerState::Closed("button"));
    }

    /// DEF-PAUSE-EXPIRE 6.1 (e): after a reopen, a manifest or license failure shows the expiry
    /// message; E123 keeps its screen; before a reopen and after a frame the message stays.
    #[test]
    fn reopen_failure_message() {
        let e123 = crate::netflix::E123_MESSAGE.to_string();
        let other = "無法取得播放授權。請檢查網路後重新播放。".to_string();
        assert_eq!(reopen_error_text(true, false, other.clone()), crate::engine::EXPIRED_MESSAGE);
        assert_eq!(reopen_error_text(true, false, e123.clone()), e123);
        assert_eq!(reopen_error_text(false, false, other.clone()), other);
        assert_eq!(reopen_error_text(true, true, other.clone()), other);
    }

    /// DEF-PLAY-END-MOVIE: a movie in the browse window gets the post-play screen at the end;
    /// an episode with a next one stays for `player_next` (it plays the next episode); the last
    /// episode goes back to the details page; the standalone player keeps the last frame.
    #[test]
    fn end_of_title() {
        assert!(ad_blocks_seek(Some((1, 2))) && ad_blocks_seek(Some((2, 2))), "no seek in an ad");
        assert!(!ad_blocks_seek(None), "the video seeks as before");
        assert_eq!(end_step(true, false, None, false), EndStep::Stay, "not at the end");
        assert_eq!(end_step(true, true, None, false), EndStep::PostPlay, "movie");
        assert_eq!(end_step(true, true, Some(true), false), EndStep::Stay, "episode with a next one");
        assert_eq!(end_step(true, true, Some(false), false), EndStep::Close, "last episode");
        assert_eq!(end_step(false, true, None, false), EndStep::Stay, "standalone movie");
        assert_eq!(end_step(false, true, Some(false), false), EndStep::Stay, "standalone episode");
        assert_eq!(end_step(true, true, None, true), EndStep::PlayOn, "a playlist video with a next one");
        assert_eq!(end_step(true, false, None, true), EndStep::Stay, "not at the end");
        assert_eq!(end_step(false, true, None, true), EndStep::Stay, "standalone");
        assert_eq!(end_step(true, true, Some(false), true), EndStep::Close, "a trailer or the last episode");
    }

    /// REQ-YT-092: at the end a playlist video with a next one closes as `ended`, with no
    /// post-play screen, and the window keeps its fullscreen state. Without a next one (the
    /// last video, or no playlist) and for a movie the post-play screen comes, as before.
    #[test]
    fn a_playlist_video_ends_for_the_next_one() {
        for full in [false, true] {
            let mut w = Win::new(true);
            w.p.set_plays_on(true);
            if full {
                w.key(Key::F);
            }
            w.key(Key::End);
            for _ in 0..10 {
                if w.playing() {
                    w.frame(Vec::new());
                }
            }
            assert_eq!(w.state, PlayerState::Closed("ended"));
            assert!(w.p.post_play.is_none());
            assert_eq!(w.fullscreen, full);
        }
        for youtube in [true, false] {
            let mut w = Win::new(youtube);
            w.key(Key::End);
            for _ in 0..10 {
                w.frame(Vec::new());
            }
            assert!(w.playing() && w.p.post_play.is_some());
        }
    }

    /// Keys of the post-play screen: `Esc` and `Enter` go back, `Q` ends the program, the
    /// playback keys do nothing (no replay, no seek).
    #[test]
    fn post_play_keys() {
        assert_eq!(post_play_key(Key::Escape), Some("Esc"));
        assert_eq!(post_play_key(Key::Enter), Some("post-play-Enter"));
        assert_eq!(post_play_key(Key::Q), Some(QUIT));
        for k in [Key::Space, Key::K, Key::ArrowLeft, Key::ArrowRight, Key::F, Key::N] {
            assert_eq!(post_play_key(k), None, "{k:?}");
        }
    }

    /// UX-WINDRAG: real mouse events through egui, the same `pointer_frame` and
    /// `VideoPointer::step` as the player. The video fills an 800x450 window; the control bar
    /// is a button at the bottom (drawn on top, as in the player).
    struct Mouse {
        ctx: egui::Context,
        vp: VideoPointer,
        t0: Instant,
        /// egui time (seconds).
        t: f64,
        pos: Pos2,
        menu: Option<Rect>,
        outer: Option<Rect>,
        bar_clicks: usize,
        acts: Vec<VideoAction>,
    }

    const AREA: Rect = Rect { min: Pos2::new(0.0, 0.0), max: Pos2::new(800.0, 450.0) };
    const BAR: Rect = Rect { min: Pos2::new(0.0, 400.0), max: Pos2::new(800.0, 450.0) };
    const BACK: Rect = Rect { min: Pos2::new(10.0, 10.0), max: Pos2::new(50.0, 50.0) };

    impl Mouse {
        fn new() -> Self {
            let mut m = Mouse { ctx: egui::Context::default(), vp: VideoPointer::default(), t0: Instant::now(), t: 0.0, pos: Pos2::new(400.0, 200.0), menu: None, outer: None, bar_clicks: 0, acts: Vec::new() };
            m.frame(vec![Event::PointerMoved(m.pos)], 0);
            m
        }

        /// One pass after `ms` milliseconds with these events.
        fn frame(&mut self, events: Vec<Event>, ms: u64) {
            self.t += ms as f64 / 1000.0;
            let now = self.t0 + Duration::from_secs_f64(self.t);
            let mut raw = egui::RawInput { screen_rect: Some(AREA), time: Some(self.t), events, ..Default::default() };
            let info = raw.viewports.entry(egui::ViewportId::ROOT).or_default();
            info.outer_rect = self.outer;
            let (vp, acts, clicks) = (&mut self.vp, &mut self.acts, &mut self.bar_clicks);
            let menu = self.menu;
            let mut out = self.ctx.run_ui(raw, |ui| {
                let resp = ui.interact(AREA, Id::unique("video"), Sense::click());
                let f = pointer_frame(ui.ctx(), &resp, now, &[BAR, BACK], menu, menu.is_some());
                acts.extend(vp.step(&f));
                for r in [BAR, BACK] {
                    if ui.put(r, egui::Button::new("x")).clicked() {
                        *clicks += 1;
                    }
                }
            });
            out.textures_delta.clear();
        }

        fn button(&mut self, pressed: bool, ms: u64) {
            let e = Event::PointerButton { pos: self.pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            self.frame(vec![e], ms);
        }

        fn go(&mut self, to: Pos2) -> &mut Self {
            self.pos = to;
            self.frame(vec![Event::PointerMoved(to)], 16);
            self
        }

        fn press(&mut self) -> &mut Self {
            self.button(true, 16);
            self
        }

        /// Move right by `dx` points in 1-point steps (button held or not).
        fn drag_by(&mut self, dx: f32) -> &mut Self {
            for _ in 0..dx as usize {
                self.go(self.pos + Vec2::new(1.0, 0.0));
            }
            self
        }

        fn release(&mut self) -> &mut Self {
            self.button(false, 16);
            self
        }

        /// Press, move `dx`, release (REQ-PLAY-044 (a) with 5, (b) with 7).
        fn gesture(&mut self, dx: f32) -> &mut Self {
            self.press().drag_by(dx).release()
        }

        /// Past the double-click wait, so a pending single click fires.
        fn settle(&mut self) -> Vec<VideoAction> {
            self.frame(Vec::new(), 300);
            std::mem::take(&mut self.acts)
        }
    }

    /// REQ-UX-076 (7), REQ-UX-073: right clicks on the video are no left-click actions: two
    /// within the double-click time do not toggle fullscreen, none pauses, a right press that
    /// moves past `DRAG_START` drags no window.
    #[test]
    fn right_clicks_no_video_action() {
        let mut m = Mouse::new();
        let right = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: Modifiers::NONE };
        for _ in 0..2 {
            m.frame(vec![right(m.pos, true)], 16);
            m.frame(vec![right(m.pos, false)], 16);
        }
        m.frame(vec![right(m.pos, true)], 16);
        m.drag_by(20.0);
        m.frame(vec![right(m.pos, false)], 16);
        assert_eq!(m.settle(), Vec::new());
        assert_eq!(m.bar_clicks, 0);
    }

    fn pauses(a: &[VideoAction]) -> usize {
        a.iter().filter(|x| matches!(x, VideoAction::Pause(_))).count()
    }

    /// Clicks and drags agree: egui's click limit is the drag threshold (REQ-PLAY-044).
    #[test]
    fn windrag_threshold_is_egui_click_limit() {
        assert_eq!(egui::Context::default().options(|o| o.input_options.max_click_dist), DRAG_START);
    }

    /// `drag=` script action: move, press, 10 steps, release at the end point.
    #[test]
    fn windrag_script_action() {
        assert_eq!(drag_arg("400,200,100,0"), Some((Pos2::new(400.0, 200.0), Vec2::new(100.0, 0.0))));
        for bad in ["400,200,100", "400,200,x,0", "400,200,100,inf", ""] {
            assert_eq!(drag_arg(bad), None, "{bad}");
        }
        let ev = drag_events(Pos2::new(400.0, 200.0), Vec2::new(100.0, 0.0));
        assert_eq!(ev.len(), DRAG_STEPS + 3);
        assert_eq!(ev[2], vec![Event::PointerMoved(Pos2::new(410.0, 200.0))]);
        assert!(matches!(ev.last().unwrap()[..], [Event::PointerButton { pos, pressed: false, .. }] if pos == Pos2::new(500.0, 200.0)));
        // Through egui and `VideoPointer`: one drag, no click.
        let mut m = Mouse::new();
        for g in ev {
            m.frame(g, 16);
        }
        assert_eq!(m.settle(), vec![VideoAction::StartDrag]);
    }

    /// REQ-PLAY-044 (1)(a): press, move 5 px, release = one click (pause), no drag.
    #[test]
    fn windrag_a_small_move_is_click() {
        let mut m = Mouse::new();
        m.gesture(5.0);
        let a = m.settle();
        assert_eq!(pauses(&a), 1, "{a:?}");
        assert_eq!(a.len(), 1, "{a:?}");
    }

    /// REQ-PLAY-044 (1)(b): press, move 7 px = one drag; after the release no click.
    #[test]
    fn windrag_b_move_past_threshold_drags_once() {
        let mut m = Mouse::new();
        m.press().drag_by(7.0);
        assert_eq!(m.acts, vec![VideoAction::StartDrag]);
        m.drag_by(50.0).release();
        assert_eq!(m.settle(), vec![VideoAction::StartDrag]);
    }

    /// REQ-PLAY-044 (1)(c): two (a) within the double-click time = fullscreen, no pause.
    #[test]
    fn windrag_c_double_click_fullscreen() {
        let mut m = Mouse::new();
        m.gesture(0.0).gesture(5.0);
        assert_eq!(m.settle(), vec![VideoAction::Fullscreen]);
        // Decided at the second release, not at the second press.
        let mut m = Mouse::new();
        m.gesture(0.0).press();
        assert!(m.acts.is_empty(), "{:?}", m.acts);
        m.release();
        assert_eq!(m.settle(), vec![VideoAction::Fullscreen]);
    }

    /// REQ-PLAY-044 (1)(d): (b), then (a) within the double-click time = single click only.
    /// Also a drag as the second press of a double click: no fullscreen, no pause.
    #[test]
    fn windrag_d_drag_is_no_double_click_half() {
        let mut m = Mouse::new();
        m.gesture(7.0).gesture(0.0);
        let a = m.settle();
        assert_eq!(a.iter().filter(|x| **x == VideoAction::Fullscreen).count(), 0, "{a:?}");
        assert_eq!(pauses(&a), 1, "{a:?}");
        let mut m = Mouse::new();
        m.gesture(0.0).gesture(7.0);
        assert_eq!(m.settle(), vec![VideoAction::DragSkipped]);
    }

    /// REQ-PLAY-044 (1)(f): (b) on the control bar, the back button, in the menu, or outside
    /// the open menu = no drag. The controls still work: a click on the bar or back button
    /// clicks it, a press outside the menu closes it.
    #[test]
    fn windrag_f_no_drag_on_controls_and_menus() {
        for at in [BAR.center(), BACK.center()] {
            let mut m = Mouse::new();
            m.go(at).gesture(7.0);
            assert_eq!(m.settle(), vec![], "{at:?}");
            assert_eq!(m.bar_clicks, 0);
            m.go(at).gesture(0.0);
            assert_eq!(m.settle(), vec![], "{at:?}");
            assert_eq!(m.bar_clicks, 1, "{at:?}");
        }
        let menu = Rect::from_min_size(Pos2::new(500.0, 100.0), Vec2::new(200.0, 200.0));
        let mut m = Mouse::new();
        m.menu = Some(menu);
        m.go(menu.center()).gesture(7.0);
        assert_eq!(m.settle(), vec![]);
        m.go(Pos2::new(100.0, 200.0)).gesture(7.0);
        assert_eq!(m.settle(), vec![VideoAction::CloseMenu]);
        // Closed by a click: that click does not pause, the next one does.
        m.go(Pos2::new(100.0, 200.0)).gesture(0.0);
        assert_eq!(m.settle(), vec![VideoAction::CloseMenu]);
        m.menu = None;
        m.gesture(0.0);
        assert_eq!(pauses(&m.settle()), 1);
    }

    /// REQ-PLAY-044 (1)(h), DEF-BACK-SHRINK: a press within the double-click time after a release,
    /// (b) = no drag, no click, no half of a double click, one log action per press. Also after a
    /// double click. After that time (b) drags.
    #[test]
    fn windrag_h_no_drag_right_after_a_click() {
        let mut m = Mouse::new();
        m.gesture(0.0).gesture(0.0).press().drag_by(7.0);
        assert_eq!(m.acts, vec![VideoAction::Fullscreen, VideoAction::DragSkipped]);
        m.drag_by(50.0).release();
        assert_eq!(m.acts.len(), 2, "one log per press");
        m.gesture(0.0);
        let a = m.settle();
        assert_eq!((a.len(), pauses(&a)), (3, 1), "a single click: {a:?}");
        m.gesture(7.0);
        assert_eq!(m.settle(), vec![VideoAction::StartDrag]);
    }

    /// Lead decision 97 item 5: after a drag the release may never come (the window manager
    /// has the pointer). The next press, the mouse leaving, a focus change, or the first
    /// pointer event after the window moved ends the drag, with no click action.
    #[test]
    fn windrag_lost_release() {
        // Next press: a normal single click; the lost release is no first half of a double click.
        let mut m = Mouse::new();
        m.press().drag_by(7.0);
        assert_eq!(m.settle(), vec![VideoAction::StartDrag]);
        m.gesture(0.0);
        assert_eq!(pauses(&m.settle()), 1);
        // Mouse left, focus changed, window moved: back to idle, nothing happens.
        let end: [fn(&mut Mouse); 3] = [
            |m| m.frame(vec![Event::PointerGone], 16),
            |m| m.frame(vec![Event::WindowFocused(false)], 16),
            |m| {
                m.outer = Some(Rect::from_min_size(Pos2::new(100.0, 0.0), Vec2::new(800.0, 450.0)));
                m.go(m.pos);
            },
        ];
        for (i, f) in end.into_iter().enumerate() {
            let mut m = Mouse::new();
            m.outer = Some(AREA);
            m.press().drag_by(7.0);
            m.acts.clear();
            f(&mut m);
            assert_eq!(m.vp.gesture, Gesture::Idle, "case {i}");
            assert_eq!(m.settle(), vec![], "case {i}");
            m.gesture(0.0);
            assert_eq!(pauses(&m.settle()), 1, "case {i}");
        }
    }

    /// Screenshot commands that one pass sending `shot(.., allowed, ..)` gives.
    fn shot_commands(allowed: bool) -> (bool, usize) {
        let ctx = egui::Context::default();
        let mut sent = false;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| sent = shot(ui.ctx(), "/nonexistent/x.png", allowed, "test", Instant::now()));
        // The first pass uploads the font atlas. No renderer applies it here; epaint's debug
        // assert fails when an unapplied TexturesDelta is dropped.
        out.textures_delta.clear();
        let n = out.viewport_output.values().flat_map(|v| &v.commands).filter(|c| matches!(c, egui::ViewportCommand::Screenshot(_))).count();
        (sent, n)
    }

    /// DEF-SUB-BG: a screenshot has the decoded picture, so it is taken only of public test
    /// content. For a Netflix title nothing is asked from the renderer (no file can be written).
    #[test]
    fn shot_only_for_test_content() {
        assert_eq!(shot_commands(false), (false, 0));
        assert_eq!(shot_commands(true), (true, 1));
    }

    /// G7-PLAY review N1: a failed subtitle download names no URL query (token).
    #[test]
    fn load_sub_error_hides_url_query() {
        let e = format!("{:#}", load_sub(&SubSrc::Url("http://127.0.0.1:9/s.vtt?t=SECRET".into()), "en").err().unwrap());
        assert!(!e.contains("SECRET") && !e.contains("127.0.0.1"), "{e}");
    }

    #[test]
    fn x11_restore_target() {
        let saved = Pos2::new(320.0, 194.0);
        // Moved down by a 28 px title bar: ask for 28 px above the saved client position.
        assert_eq!(restore_target(saved, saved, Pos2::new(320.0, 222.0)), Some(Pos2::new(320.0, 166.0)));
        assert_eq!(restore_target(saved, saved, Pos2::new(324.0, 222.0)), Some(Pos2::new(316.0, 166.0)));
        // Already in place (within 1 point): nothing to do.
        assert_eq!(restore_target(saved, saved, saved), None);
        assert_eq!(restore_target(saved, saved, Pos2::new(320.5, 195.0)), None);
        // TD-X11-FS-RAPID: entered again at 222 before the restore, left at 250. The frame
        // extents are still 28 px (250 - 222): ask for 166, not 138.
        assert_eq!(restore_target(saved, Pos2::new(320.0, 222.0), Pos2::new(320.0, 250.0)), Some(Pos2::new(320.0, 166.0)));
    }

    /// DEF-WINDOW-FS-SIZE: the restore of a closed player does not ask for its own size when the
    /// browse screen asked for another one.
    #[test]
    fn restore_after_close_takes_the_new_screen() {
        use crate::window_state::{Screen, State};
        let (min, entry) = (Pos2::new(320.0, 194.0), Pos2::new(320.0, 166.0));
        let new = || FsRestore { saved: Rect::from_min_size(min, Vec2::new(900.0, 600.0)), entry, since: Instant::now(), last: None, sized: false };
        let browse = Screen { state: State::Normal, w: 1280, h: 720, x: None, y: None };
        // No remembered position: the place from before fullscreen, in the size of the screen.
        let r = new().for_screen(&browse).expect("the position is left to restore");
        assert_eq!((r.saved, r.entry), (Rect::from_min_size(min, Vec2::new(1280.0, 720.0)), entry));
        assert!(new().for_screen(&Screen { x: Some(10), y: Some(20), ..browse }).is_none());
        for state in [State::Maximized, State::Fullscreen] {
            assert!(new().for_screen(&Screen { state, ..browse }).is_none());
        }
    }

    #[test]
    fn x11_fs_save() {
        let win = |y: f32| Rect::from_min_size(Pos2::new(320.0, y), Vec2::new(1280.0, 720.0));
        let saved = Some((win(194.0), Pos2::new(320.0, 194.0)));
        // No restore pending: save the current client area.
        assert_eq!(fs_save(false, None, Some(win(194.0))), saved);
        assert_eq!(fs_save(false, Some((win(100.0), Pos2::ZERO)), Some(win(194.0))), saved);
        assert_eq!(fs_save(false, None, None), None);
        // Restore pending, window placed one title bar lower: keep saved, entry is now.
        assert_eq!(fs_save(true, saved, Some(win(222.0))), Some((win(194.0), Pos2::new(320.0, 222.0))));
        // Restore pending, window not placed yet (still fullscreen-sized): nothing to restore.
        let full = Rect::from_min_size(Pos2::ZERO, Vec2::new(1920.0, 1080.0));
        assert_eq!(fs_save(true, saved, Some(full)), None);
        assert_eq!(fs_save(true, saved, None), None);
    }

    #[test]
    fn prefetch_tracks() {
        let regular = [4, 0, 1, 2, 3];
        // Default in the middle: it and one track on each side, in menu order.
        assert_eq!(prefetch_list(&regular, Some(1)), vec![0, 1, 2]);
        // No default (or not a regular track): nothing.
        assert_eq!(prefetch_list(&regular, None), Vec::<usize>::new());
        assert_eq!(prefetch_list(&regular, Some(9)), Vec::<usize>::new());
        // Default first: no track before it.
        assert_eq!(prefetch_list(&regular, Some(4)), vec![4, 0]);
        // Default last: no track after it.
        assert_eq!(prefetch_list(&regular, Some(3)), vec![2, 3]);
        // Only track.
        assert_eq!(prefetch_list(&[7], Some(7)), vec![7]);
    }

    #[test]
    fn sub_cache_evicts_lru() {
        let mut c = SubCache::default();
        for i in 0..SUB_CACHE_MAX {
            assert!(c.insert(i, i, &[]).is_empty());
        }
        // Use 0 again: 1 is now the least recently used.
        assert_eq!(c.get(0), Some(0));
        assert_eq!(c.insert(8, 8, &[]), vec![1]);
        assert!(!c.contains(1) && c.contains(0) && c.contains(8));
        // peek does not mark use: 2 goes next.
        assert_eq!(c.peek(2), Some(&2));
        assert_eq!(c.insert(9, 9, &[]), vec![2]);
        assert_eq!(c.map.len(), SUB_CACHE_MAX);
    }

    #[test]
    fn sub_cache_keeps_shown_forced_default() {
        let mut c = SubCache::default();
        for i in 0..SUB_CACHE_MAX {
            c.insert(i, i, &[]);
        }
        // 0 shown, 1 forced, 2 default: the oldest others go instead.
        let keep = [0, 1, 2];
        assert_eq!(c.insert(10, 10, &keep), vec![3]);
        assert_eq!(c.insert(11, 11, &keep), vec![4]);
        for i in 12..30 {
            c.insert(i, i, &keep);
            assert_eq!(c.map.len(), SUB_CACHE_MAX);
            assert!(keep.iter().all(|&k| c.contains(k)), "kept tracks stay");
            assert!(c.contains(i), "the new track stays");
        }
    }

    /// A stage that cannot start (`yt-play` at a mid-roll break that stops the play): the message, then
    /// the window closes by itself after `ERROR_EXIT_AFTER`. Without `exit_on_error` (`play`) it stays.
    #[test]
    fn a_failed_start_closes_the_window_only_with_exit_on_error() {
        for on in [true, false] {
            let ctx = egui::Context::default();
            let told: Arc<std::sync::Mutex<Vec<String>>> = Arc::default();
            let t2 = told.clone();
            let r = Retry {
                id: 0,
                restart: Arc::new(|_| Err("test".into())),
                finish: Arc::new(|_, _| {}),
                set_stopper: Box::new(|_| {}),
                interrupted: || false,
                failed: Box::new(move |m| t2.lock().unwrap().push(m.into())),
                next_stage: None,
            };
            let mut app = Retrying { stage: Stage::Done, r, attempt: 1, pending: Vec::new(), x11: false, ctx: ctx.clone(), reopened: false, reopen_start: None, stage_tracks: None, start_paused: false, error_exit: ErrorExit::new(on) };
            let t = Instant::now();
            app.fail("stop".into(), ScriptState { t0: t, items: Default::default() });
            assert_eq!(*told.lock().unwrap(), ["stop"], "the exit status of the command");
            let mut closes = |after: Duration| {
                let mut out = ctx.run_ui(egui::RawInput::default(), |ui| app.wait_screen(ui, t + after));
                out.textures_delta.clear();
                out.viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::Close)
            };
            assert!(!closes(Duration::ZERO) && !closes(ERROR_EXIT_AFTER - Duration::from_millis(1)), "the message shows");
            assert_eq!(closes(ERROR_EXIT_AFTER), on);
            assert_eq!(matches!(app.stage, Stage::Done), on);
        }
    }

    type StageMedia = Arc<std::sync::Mutex<Option<FakeMedia>>>;

    /// The player in its own window (`run_retry`) without a GPU.
    struct StageWin {
        app: Retrying,
        /// What the player of the stage that starts shows.
        media: StageMedia,
    }

    impl StageWin {
        /// Plays the first of the stages `list` (`Some`: an ad). The video has `en` and `zh-TW`.
        fn new(list: &[Option<(usize, usize)>]) -> StageWin {
            let media = StageMedia::default();
            let (m, list) = (media.clone(), std::sync::Mutex::new(list.iter().copied().collect::<VecDeque<_>>()));
            let next: Restart = Arc::new(move |_| {
                let ad = list.lock().unwrap().pop_front().ok_or("no more stages")?;
                let fake = FakeMedia::default();
                let stage = crate::browse::tests::no_segments_stage(ad, Some(Arc::downgrade(&fake.alive)));
                *m.lock().unwrap() = Some(fake);
                let content = (stage.source)().map_err(|_| "no source")?;
                let opts = crate::engine::Options { limit_secs: f64::INFINITY, no_audio: true, inject_decode_err: Vec::new(), content };
                let (engine, view) = Engine::start(opts).map_err(|e| format!("{e:#}"))?;
                let subs = if ad.is_some() { Vec::new() } else { vec![text_track("en", SubKind::Regular), text_track("zh-TW", SubKind::Regular)] };
                Ok(Session { engine, view, cfg: config(subs, "zh-Hant"), report: None, ad_stage: ad, ad_run: None, stage_over: None, speeds: &[] })
            });
            let r = Retry {
                id: 0,
                restart: Arc::new(|_| Err("test".into())),
                finish: Arc::new(|e, _| drop(e.finish())),
                set_stopper: Box::new(|_| {}),
                interrupted: || false,
                failed: Box::new(|m| panic!("{m}")),
                next_stage: Some(next.clone()),
            };
            let app = Retrying { stage: Stage::Done, r, attempt: 1, pending: Vec::new(), x11: false, ctx: egui::Context::default(), reopened: false, reopen_start: None, stage_tracks: None, start_paused: false, error_exit: ErrorExit::new(false) };
            let mut w = StageWin { app, media };
            let now = Instant::now();
            w.app.spawn(move |c| next(c), ScriptState { t0: now, items: Default::default() }, now);
            w.started();
            w
        }

        /// The stage that plays is over: the next one plays.
        fn next(&mut self) {
            self.app.next_stage(Instant::now());
            self.started();
        }

        /// As `poll_start`, with a player over `media`.
        fn started(&mut self) {
            let end = Instant::now() + Duration::from_secs(30);
            let st = loop {
                let Stage::Starting(s, _) = &mut self.app.stage else { panic!("nothing starts") };
                if let Some(r) = s.poll() {
                    break r.unwrap_or_else(|m| panic!("{m}"));
                }
                assert!(Instant::now() < end, "the stage does not start");
                std::thread::sleep(Duration::from_millis(5));
            };
            drop(st.view);
            let fake = self.media.lock().unwrap().take().unwrap();
            let mut p = Player::over(Box::new(fake), st.cfg, self.app.ctx.clone());
            self.app.set_stage(&mut p, st.ad_stage, st.ad_run);
            self.app.stage = Stage::Playing(Box::new(p), st.engine);
        }

        fn player(&mut self) -> &mut Player {
            let Stage::Playing(p, _) = &mut self.app.stage else { panic!("not playing") };
            p
        }

        /// In an ad, and the subtitle that is on.
        fn state(&mut self) -> (bool, SubPick) {
            let p = self.player();
            (p.in_ad(), p.carry(&[]).subs)
        }

        fn end(mut self) {
            let Stage::Playing(p, e) = std::mem::replace(&mut self.app.stage, Stage::Done) else { panic!("not playing") };
            drop(p);
            e.finish();
        }
    }

    fn regular(lang: &str) -> SubPick {
        SubPick::On { lang: lang.into(), kind: SubKind::Regular }
    }

    /// An ad has no subtitles: off, not by the user.
    fn no_track() -> SubPick {
        SubPick::Missing { want: "zh-Hant".into() }
    }

    /// REQ-YT-210 (c), (d), the video in its own window: the video, an ad, the video. The subtitle
    /// choice before the ad is there after it, a track and "off"; not the default `zh-TW`.
    #[test]
    fn the_subtitle_choice_stays_over_a_midroll_ad_in_its_own_window() {
        for (pick, want) in [(Some(0), regular("en")), (None, SubPick::Off)] {
            let mut w = StageWin::new(&[None, Some((1, 1)), None]);
            assert_eq!(w.state(), (false, regular("zh-TW")), "the default");
            w.player().select_sub(pick, "menu");
            w.next();
            assert_eq!(w.state(), (true, no_track()));
            w.next();
            assert_eq!(w.state(), (false, want));
            w.end();
        }
    }

    /// REQ-YT-210: the "off" of a pre-roll ad, which has no subtitles, is no choice for the video.
    #[test]
    fn a_pre_roll_ad_leaves_the_default_subtitle_of_the_video() {
        let mut w = StageWin::new(&[Some((1, 1)), None]);
        assert_eq!(w.state(), (true, no_track()));
        w.next();
        assert_eq!(w.state(), (false, regular("zh-TW")));
        w.end();
    }

    /// `exit_on_error` true: wait `ERROR_EXIT_AFTER` from the first poll, then close
    /// (REQ-PLAY-087). False: never close (`play`, `browse`).
    #[test]
    fn error_exit_closes_after_three_seconds_only_when_on() {
        let t = Instant::now();
        let mut on = ErrorExit::new(true);
        assert_eq!(on.poll(t), ErrorExitStep::Wait(ERROR_EXIT_AFTER));
        assert_eq!(on.poll(t + Duration::from_secs(1)), ErrorExitStep::Wait(Duration::from_secs(2)));
        assert_eq!(on.poll(t + ERROR_EXIT_AFTER), ErrorExitStep::Close);
        assert_eq!(on.poll(t + Duration::from_secs(10)), ErrorExitStep::Close);
        assert!(on.first_close());
        assert!(!on.first_close());
        assert!(ERROR_EXIT_AFTER <= Duration::from_secs(5), "REQ-PLAY-087: exit within 5 s");

        let mut off = ErrorExit::new(false);
        for s in [0, 3, 30, 3600] {
            assert_eq!(off.poll(t + Duration::from_secs(s)), ErrorExitStep::Stay);
        }
    }

    /// AC1: no second start within 10 s of the failed attempt's start; a press in the gap arms
    /// the button, and the retry runs when the countdown ends.
    #[test]
    fn retry_gate_waits_ten_seconds() {
        let since = Instant::now();
        let at = |s: f64| since + Duration::from_secs_f64(s);
        let mut g = RetryGate::new(since);
        assert!(!g.due(at(11.0)), "not armed: nothing runs by itself");
        assert_eq!(g.left(at(2.5)), Some(Duration::from_secs_f64(7.5)));
        assert!(!g.press(at(5.0)), "a press in the gap sends nothing");
        assert!(g.armed());
        assert!(!g.due(at(9.999)));
        assert!(g.due(at(10.0)));
        assert_eq!(g.left(at(10.0)), None);
        let mut g = RetryGate::new(since);
        assert!(g.press(at(10.0)), "after the gap a press retries at once");
        assert!(!g.armed());
    }

    /// REQ-PLAY-125 (c) 1, 3, 4 at the player: the default track of the wanted language is chosen
    /// when the player opens, with its menu name; no match: off.
    #[test]
    fn default_track_follows_the_wanted_language() {
        use crate::player_next::SubKind::{Auto, Regular};
        let track = |lang: &str, name: &str, kind| SubSource { name: name.into(), ..text_track(lang, kind) };
        let open = |subs: Vec<SubSource>, want: &str| Player::over(Box::new(FakeMedia::default()), config(subs, want), egui::Context::default());
        // (1): `zh-TW` is the same group as `zh-Hant`.
        let p = open(vec![track("en", "English", Regular), track("zh-TW", "繁體中文", Regular)], "zh-Hant");
        assert_eq!(p.sel, Some(1));
        // (3): only an automatic `zh-Hant`: it, with the name that says so.
        let p = open(vec![track("zh-Hant", "中文（自動產生）", Auto)], "zh-Hant");
        assert_eq!((p.sel, p.subs[0].name.as_str()), (Some(0), "中文（自動產生）"));
        // (4): only `en`: off.
        let p = open(vec![track("en", "English", Regular)], "zh-Hant");
        assert_eq!(p.sel, None);
    }

    /// REQ-PLAY-125 (6), REQ-PLAY-052: a `--subs` file wins over the title's track of the same code,
    /// also when the title's list comes later (it goes first in the menu).
    #[test]
    fn a_subs_file_wins_over_the_track_of_the_same_code() {
        let title = || vec![text_track("en", SubKind::Regular), text_track("zh-Hant", SubKind::Regular)];
        let file = text_track("zh-Hant", SubKind::Regular);
        let open = |cfg| Player::over(Box::new(FakeMedia::default()), cfg, egui::Context::default());
        let p = open(config([title(), vec![file.clone()]].concat(), "zh-Hant"));
        assert_eq!(p.sel, Some(2));
        let mut p = open(Config { subs_later: Some(Box::new(title)), ..config(vec![file], "zh-Hant") });
        pass_until(&mut p, |p| p.subs.len() == 3);
        assert_eq!((p.sel, p.order.as_slice()), (Some(0), &[1, 2, 0][..]));
    }

    /// REQ-PLAY-125 (e): the neighbours of the default are prefetched, but not tracks of the
    /// service's own download (YouTube).
    #[test]
    fn text_tracks_are_not_prefetched() {
        let text = ["en", "zh-TW", "ja"].map(|l| text_track(l, SubKind::Regular));
        let url = text.clone().map(|s| SubSource { src: SubSrc::Url(String::new()), ..s });
        assert_eq!(prefetch_picks(&url, &[0, 1, 2], Some(1)), [0, 1, 2]);
        assert!(prefetch_picks(&text, &[0, 1, 2], Some(1)).is_empty());
        // Of a mixed list only the text tracks are left out.
        assert_eq!(prefetch_picks(&[url[0].clone(), text[1].clone(), url[2].clone()], &[0, 1, 2], Some(1)), [0, 2]);
    }

    #[test]
    fn failed_prefetch_of_the_pick_restores() {
        // N2: track 3 is selected, track 1 on screen. Any failed load of 3 (prefetch or
        // request) goes back to 1; with nothing on screen, back to off.
        assert_eq!(failed_pick(Some(3), false, 3, Some(1)), Some(Some(1)));
        assert_eq!(failed_pick(Some(3), false, 3, None), Some(None));
        // Another track failed, or a second download already loaded 3: no change.
        assert_eq!(failed_pick(Some(3), false, 2, Some(1)), None);
        assert_eq!(failed_pick(Some(3), true, 3, Some(1)), None);
        assert_eq!(failed_pick(None, false, 3, Some(1)), None);
    }

    #[test]
    fn loading_notice_lasts_until_the_cap() {
        // N1: the frame hides a notice `NOTICE_FOR` after its time (`Player::ui`).
        let hidden = |at: Instant, now: Instant| now.saturating_duration_since(at) >= NOTICE_FOR;
        let t0 = Instant::now();
        let n = LoadingNotice { track: 0, since: t0 };
        let at = n.notice_at();
        for s in [0, 3, 10, 29] {
            let now = t0 + Duration::from_secs(s);
            assert!(!hidden(at, now) && !n.timed_out(now), "{s}s");
        }
        let cap = t0 + LOADING_MAX;
        assert!(hidden(at, cap) && n.timed_out(cap));
        // The repaint timer wakes the player at the cap.
        assert_eq!(at + NOTICE_FOR, cap);
    }

    #[test]
    fn loading_notice_matches_the_track_index() {
        // N4: tracks 2 and 5 are both "en"; the notice of 5 is not the notice of 2.
        let n = LoadingNotice { track: 5, since: Instant::now() };
        let langs = ["ja", "zh", "en", "fr", "de", "en"];
        assert_eq!(loading_msg(langs[2]), loading_msg(langs[5]));
        assert!(n.is_for(5));
        assert!(!n.is_for(2));
    }

    /// G7-RETRY review F1: the standalone retry uses `browse::open_after_start` as browse does:
    /// the stopper of the new engine is set before the Ctrl-C check, for both results.
    #[test]
    fn retry_start_sets_stopper_before_ctrl_c_check() {
        for ctrl_c in [false, true] {
            let log = std::cell::RefCell::new(Vec::new());
            let open = crate::browse::open_after_start(|| log.borrow_mut().push("stopper"), || {
                log.borrow_mut().push("check");
                ctrl_c
            });
            assert_eq!(open, !ctrl_c);
            assert_eq!(*log.borrow(), ["stopper", "check"]);
        }
    }

    #[test]
    fn script_parse() {
        let v: Vec<(Duration, String)> = parse_script(" 6.0:key=space; 1:key=space;;x;-1:key=q; 8.5:sub=en ").into();
        assert_eq!(
            v,
            vec![
                (Duration::from_secs(1), "key=space".to_string()),
                (Duration::from_secs(6), "key=space".to_string()),
                (Duration::from_millis(8500), "sub=en".to_string()),
            ]
        );
        assert!(parse_script("").is_empty());
    }

    #[test]
    fn script_parse_bounds() {
        // Too large (would panic in from_secs_f64 or overflow t0 + at), no ':', NaN, inf: skipped.
        let v: Vec<(Duration, String)> = parse_script("1e30:key=q;x;3.0:key=q;86400.5:key=q;NaN:key=q;inf:key=q;1e19:key=q").into();
        assert_eq!(v, vec![(Duration::from_secs(3), "key=q".to_string())]);
        let v: Vec<(Duration, String)> = parse_script("86400:key=q;0:key=space").into();
        assert_eq!(v, vec![(Duration::ZERO, "key=space".to_string()), (Duration::from_secs(86400), "key=q".to_string())]);
    }

    #[test]
    fn subtitles_lift_above_the_bar() {
        // Bottom at 700, bar top at 656: up to 648 (gap 8).
        assert_eq!(sub_lift(700.0, 656.0, 1.0), 52.0);
        // Already above: no move.
        assert_eq!(sub_lift(600.0, 656.0, 1.0), 0.0);
        assert_eq!(sub_lift(648.0, 656.0, 1.0), 0.0);
        // Whole pixels at 1.5 points per pixel: 0.3 pt is 0.45 px, one pixel.
        assert!((sub_lift(648.3, 656.0, 1.5) - 1.0 / 1.5).abs() < 1e-6);
    }

    #[test]
    fn script_points() {
        assert_eq!(point_arg("10, 20.5"), Some(Pos2::new(10.0, 20.5)));
        assert_eq!(point_arg("10"), None);
        assert_eq!(point_arg("x,1"), None);
        assert_eq!(point_arg("inf,1"), None);
        assert_eq!(wheel_arg("10, 20.5, -300"), Some((Pos2::new(10.0, 20.5), -300.0)));
        assert_eq!(wheel_arg("10,20"), None);
        assert_eq!(wheel_arg("10,-300"), None);
        assert_eq!(wheel_arg("10,20,x"), None);
        assert_eq!(wheel_arg("x,20,5"), None);
        assert_eq!(wheel_arg("10,20,NaN"), None);
        let [m, w] = wheel_events(Pos2::new(1.0, 2.0), -5.0);
        assert!(matches!(m[..], [Event::PointerMoved(q)] if q == Pos2::new(1.0, 2.0)));
        assert!(matches!(w[..], [Event::MouseWheel { delta, .. }] if delta == Vec2::new(0.0, -5.0)));
        let [m, p, r] = tap_events(Pos2::new(1.0, 2.0), egui::PointerButton::Primary);
        assert!(matches!(m[..], [Event::PointerMoved(q)] if q == Pos2::new(1.0, 2.0)));
        assert!(matches!(p[..], [Event::PointerButton { pressed: true, button: egui::PointerButton::Primary, .. }]));
        assert!(matches!(r[..], [Event::PointerButton { pressed: false, .. }]));
        // `rtap=` (lead decision 121): the same with the secondary button.
        let [_, p, r] = tap_events(Pos2::new(1.0, 2.0), egui::PointerButton::Secondary);
        assert!(matches!(p[..], [Event::PointerButton { pressed: true, button: egui::PointerButton::Secondary, .. }]));
        assert!(matches!(r[..], [Event::PointerButton { pressed: false, button: egui::PointerButton::Secondary, .. }]));
    }

    #[test]
    fn script_key_names() {
        for (arg, key) in [("arrowdown", Key::ArrowDown), ("Down", Key::ArrowDown), ("ArrowUp", Key::ArrowUp), ("space", Key::Space), ("escape", Key::Escape), ("f", Key::F)] {
            assert_eq!(key_arg(arg), Some((key, Modifiers::NONE)), "{arg}");
        }
        assert_eq!(key_arg("shift+period"), Some((Key::Period, Modifiers::SHIFT)));
        assert_eq!(key_arg("nokey"), None);
    }

    #[test]
    fn list_thread_panic_is_seen() {
        // `spawn_list` with a fetch that panics: the thread asks for a repaint, and at that
        // repaint the receiver already sees Disconnected (`tx` dropped before the repaint).
        type Slot = Arc<std::sync::Mutex<Option<Receiver<Vec<SubSource>>>>>;
        let slot: Slot = Arc::default();
        let (seen_tx, seen_rx) = mpsc::channel::<bool>();
        let ctx = egui::Context::default();
        let s = slot.clone();
        ctx.set_request_repaint_callback(move |_| {
            let disconnected = s.lock().unwrap().as_ref().is_some_and(|rx| matches!(rx.try_recv(), Err(TryRecvError::Disconnected)));
            let _ = seen_tx.send(disconnected);
        });
        let (go_tx, go_rx) = mpsc::channel::<()>();
        let f: Box<dyn FnOnce() -> Vec<SubSource> + Send> = Box::new(move || {
            let _ = go_rx.recv();
            panic!("test panic");
        });
        let rx = spawn_list(ctx, f).expect("thread starts");
        *slot.lock().unwrap() = Some(rx);
        go_tx.send(()).unwrap();
        let seen = seen_rx.recv_timeout(Duration::from_secs(5)).expect("repaint requested");
        assert!(seen, "tx must be dropped before the repaint");
    }
}
