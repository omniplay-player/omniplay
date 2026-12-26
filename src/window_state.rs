//! Window state memory (UX-WINDOW-STATE, REQ-UX-096 to 098): the browse screen and the player
//! screen each remember state (normal, maximized, fullscreen) and, for the normal state, size
//! and position. Stored in `settings.json` under the key `window`; see `docs/usage.md`.
//!
//! The parts without a window are plain functions: read and write (`read`, `write`), the delayed
//! write (`Debounce`), the off screen check (`place`) and the change tracker (`Tracker::observe`).
//! `Tracker::frame` and `Tracker::switch` connect them to the egui viewport.

use crate::settings::Settings;
use serde_json::{Map, Value};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// `settings.json` key of the window state.
pub const KEY: &str = "window";

/// A change must stop for this long before it is written (REQ-UX-097).
pub const WRITE_DELAY: Duration = Duration::from_secs(1);

/// Largest side that is accepted from the file.
const SIDE_MAX: i64 = 16384;

/// The window must show at least this much (logical pixels) on one monitor (REQ-UX-098).
const MIN_VISIBLE: i32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Normal,
    Maximized,
    Fullscreen,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Normal => "normal",
            State::Maximized => "maximized",
            State::Fullscreen => "fullscreen",
        }
    }

    fn parse(s: &str) -> Option<State> {
        match s {
            "normal" => Some(State::Normal),
            "maximized" => Some(State::Maximized),
            "fullscreen" => Some(State::Fullscreen),
            _ => None,
        }
    }
}

/// The state of one screen. `w`, `h`, `x`, `y` are of the normal state; `x` and `y` are None
/// where the position is not known (Wayland).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Screen {
    pub state: State,
    pub w: u32,
    pub h: u32,
    pub x: Option<i32>,
    pub y: Option<i32>,
}

impl Default for Screen {
    /// The way the window opens without a memory.
    fn default() -> Screen {
        let [w, h] = crate::theme::WINDOW_SIZE_DEFAULT;
        Screen { state: State::Normal, w: w as u32, h: h as u32, x: None, y: None }
    }
}

impl Screen {
    fn pos_text(&self) -> String {
        match (self.x, self.y) {
            (Some(x), Some(y)) => format!("{x},{y}"),
            _ => "-".to_string(),
        }
    }

    fn to_value(self) -> Value {
        let mut m = Map::new();
        m.insert("state".into(), Value::from(self.state.as_str()));
        m.insert("w".into(), Value::from(self.w));
        m.insert("h".into(), Value::from(self.h));
        if let (Some(x), Some(y)) = (self.x, self.y) {
            m.insert("x".into(), Value::from(x));
            m.insert("y".into(), Value::from(y));
        }
        Value::Object(m)
    }

    fn from_value(v: &Value) -> Option<Screen> {
        let m = v.as_object()?;
        let side = |k: &str| m.get(k)?.as_i64().filter(|n| (1..=SIDE_MAX).contains(n)).map(|n| n as u32);
        let coord = |k: &str| match m.get(k) {
            None | Some(Value::Null) => Some(None),
            Some(v) => v.as_i64().and_then(|n| i32::try_from(n).ok()).map(Some),
        };
        let state = State::parse(m.get("state")?.as_str()?)?;
        let (x, y) = (coord("x")?, coord("y")?);
        // One coordinate alone is no position.
        let (x, y) = if x.is_some() && y.is_some() { (x, y) } else { (None, None) };
        Some(Screen { state, w: side("w")?, h: side("h")?, x, y })
    }
}

/// The window entry of `settings.json` is not valid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Invalid;

/// The 2 screens. The player has no entry until the user changes its window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowState {
    pub browse: Screen,
    pub player: Option<Screen>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Browse,
    Player,
    /// The player window of a YouTube video (Y-POPUP-PLAY, REQ-YT-141). It uses the player
    /// entry, but never opens in fullscreen and never records fullscreen.
    YouTube,
}

impl Which {
    pub fn as_str(self) -> &'static str {
        match self {
            Which::Browse => "browse",
            Which::Player | Which::YouTube => "player",
        }
    }
}

impl WindowState {
    pub fn get(&self, w: Which) -> Option<&Screen> {
        match w {
            Which::Browse => Some(&self.browse),
            Which::Player | Which::YouTube => self.player.as_ref(),
        }
    }

    fn slot(&mut self, w: Which) -> &mut Screen {
        match w {
            Which::Browse => &mut self.browse,
            // A new player entry starts from the browse one; the player window has its own size.
            Which::Player => self.player.get_or_insert(self.browse),
            Which::YouTube => self.player.get_or_insert_default(),
        }
    }

    /// The screen to open `w` with. None: leave the window as it is. YouTube: a normal window in
    /// the player's size (without a player entry: the default size), or maximized when the player
    /// entry is maximized (REQ-YT-141).
    fn open_with(&self, w: Which) -> Option<Screen> {
        if w != Which::YouTube {
            return self.get(w).copied();
        }
        let state = match self.player {
            Some(Screen { state: State::Maximized, .. }) => State::Maximized,
            _ => State::Normal,
        };
        Some(Screen { state, ..self.player.unwrap_or_default() })
    }

    /// Read from the `window` key. No key: Ok(None). Not valid: Err.
    pub fn from_settings(s: &Settings) -> Result<Option<WindowState>, Invalid> {
        let Some(v) = s.value(KEY) else { return Ok(None) };
        let m = v.as_object().ok_or(Invalid)?;
        let browse = Screen::from_value(m.get("browse").ok_or(Invalid)?).ok_or(Invalid)?;
        let player = match m.get("player") {
            None => None,
            Some(p) => Some(Screen::from_value(p).ok_or(Invalid)?),
        };
        Ok(Some(WindowState { browse, player }))
    }

    fn to_value(self) -> Value {
        let mut m = Map::new();
        m.insert("browse".into(), self.browse.to_value());
        if let Some(p) = self.player {
            m.insert("player".into(), p.to_value());
        }
        Value::Object(m)
    }
}

/// Where the state of a start came from (the `source=` of the restore line).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Settings,
    Default,
    Env,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Settings => "settings",
            Source::Default => "default",
            Source::Env => "env",
        }
    }
}

/// Read the state from `path`. A missing file or no window entry: the default, silently. A bad
/// file, or an entry that is not valid: the default, and one line `window state invalid`.
pub fn read(path: &Path) -> (WindowState, Source) {
    match Settings::load(path) {
        Ok(s) => match WindowState::from_settings(&s) {
            Ok(Some(ws)) => (ws, Source::Settings),
            Ok(None) => (WindowState::default(), Source::Default),
            Err(Invalid) => invalid(),
        },
        Err(e) if e.kind() == io::ErrorKind::InvalidData => invalid(),
        // Not readable (not an invalid state): the default, nothing logged about the content.
        Err(_) => (WindowState::default(), Source::Default),
    }
}

fn invalid() -> (WindowState, Source) {
    eprintln!("[ui] window state invalid, use default");
    (WindowState::default(), Source::Default)
}

/// Write `ws` to `path`: only the window key changes, other settings stay (temporary file and
/// `rename` in `Settings::save`). A `settings.json` that is not valid JSON is replaced.
pub fn write(path: &Path, ws: &WindowState) -> io::Result<()> {
    let mut s = match Settings::load(path) {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::InvalidData => Settings::default(),
        Err(e) => return Err(e),
    };
    s.set_value(KEY, ws.to_value());
    s.save(path)
}

/// `OMNIPLAY_WINDOW_SIZE` is set (REQ-UX-096): the window opens in that size and this run
/// does not write the window state.
pub fn env_size_set() -> bool {
    std::env::var_os("OMNIPLAY_WINDOW_SIZE").is_some()
}

/// The `window restore` line.
pub fn log_restore(which: Which, s: &Screen, source: Source) {
    let service = if which == Which::YouTube { " service=youtube" } else { "" };
    eprintln!("[ui] window restore screen={} state={}{service} size={}x{} pos={} source={}", which.as_str(), s.state.as_str(), s.w, s.h, s.pos_text(), source.as_str());
}

// ------------------------------------------------------------------ delayed write

/// Says when a change has stopped for `delay`. The caller gives the time, so a test needs no sleep.
#[derive(Clone, Copy, Debug)]
pub struct Debounce {
    delay: Duration,
    last: Option<Instant>,
}

impl Debounce {
    pub fn new(delay: Duration) -> Debounce {
        Debounce { delay, last: None }
    }

    /// A change at `now`.
    pub fn touch(&mut self, now: Instant) {
        self.last = Some(now);
    }

    /// True once when the last change is `delay` old.
    pub fn poll(&mut self, now: Instant) -> bool {
        match self.last {
            Some(t) if now.saturating_duration_since(t) >= self.delay => {
                self.last = None;
                true
            }
            _ => false,
        }
    }

    /// Time left until `poll` says true. None when nothing waits.
    pub fn remaining(&self, now: Instant) -> Option<Duration> {
        self.last.map(|t| self.delay.saturating_sub(now.saturating_duration_since(t)))
    }

    pub fn pending(&self) -> bool {
        self.last.is_some()
    }

    pub fn clear(&mut self) {
        self.last = None;
    }
}

// ------------------------------------------------------------------ off screen check

/// A rectangle in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    fn intersect(&self, o: &Rect) -> Rect {
        let (l, t) = (self.x.max(o.x), self.y.max(o.y));
        let r = (self.x + self.w).min(o.x + o.w);
        let b = (self.y + self.h).min(o.y + o.h);
        Rect { x: l, y: t, w: (r - l).max(0), h: (b - t).max(0) }
    }
}

/// A monitor: the work area (no task bar) and whether it is the primary one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Monitor {
    pub work: Rect,
    pub primary: bool,
}

/// The rectangle to use for the remembered `r` (REQ-UX-098). When no monitor shows at least
/// 100x100 of it, it moves to the center of the primary monitor, same size. A size larger than
/// the work area of its monitor shrinks to that area. No monitor list: no change.
pub fn place(r: Rect, monitors: &[Monitor]) -> Rect {
    let Some(primary) = monitors.iter().find(|m| m.primary).or(monitors.first()) else { return r };
    let best = monitors
        .iter()
        .map(|m| (m, r.intersect(&m.work)))
        .filter(|(_, i)| i.w >= MIN_VISIBLE && i.h >= MIN_VISIBLE)
        .max_by_key(|(_, i)| i.w as i64 * i.h as i64)
        .map(|(m, _)| m);
    let (target, moved) = match best {
        Some(m) => (m, false),
        None => {
            eprintln!("[ui] window offscreen, move to primary");
            (primary, true)
        }
    };
    let wa = target.work;
    let (w, h) = (r.w.min(wa.w), r.h.min(wa.h));
    let shrunk = (w, h) != (r.w, r.h);
    if moved {
        return Rect { x: wa.x + (wa.w - w) / 2, y: wa.y + (wa.h - h) / 2, w, h };
    }
    if shrunk {
        // Keep it inside the work area.
        return Rect { x: r.x.clamp(wa.x, wa.x + wa.w - w), y: r.y.clamp(wa.y, wa.y + wa.h - h), w, h };
    }
    r
}

/// The remembered screen after `place`. Without a position (Wayland) only the size is checked
/// against the primary monitor. Without a monitor list (Linux X11): no change, one log line.
pub fn place_screen(s: Screen, monitors: &[Monitor]) -> Screen {
    let (Some(x), Some(y)) = (s.x, s.y) else { return s };
    if monitors.is_empty() {
        eprintln!("[ui] window offscreen check skipped (no monitor list)");
        return s;
    }
    let r = place(Rect { x, y, w: s.w as i32, h: s.h as i32 }, monitors);
    Screen { x: Some(r.x), y: Some(r.y), w: r.w as u32, h: r.h as u32, ..s }
}

/// The monitors of this computer. Windows: `EnumDisplayMonitors`. Elsewhere there is no list.
pub fn monitors() -> Vec<Monitor> {
    #[cfg(windows)]
    {
        crate::platform::windows::monitors()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

// ------------------------------------------------------------------ start

/// What the program does at start: the state to open the browse window with, the source of it,
/// and whether this run writes.
pub struct Startup {
    pub state: WindowState,
    pub source: Source,
    pub off: bool,
}

impl Startup {
    /// Read `settings.json` (or use the environment size) and check the position.
    pub fn load() -> Startup {
        if env_size_set() {
            return Startup { state: WindowState::default(), source: Source::Env, off: true };
        }
        let (mut state, source) = read(&crate::settings::file());
        state.browse = place_screen(state.browse, &monitors());
        Startup { state, source, off: false }
    }

    /// The screen the browse window opens with: None for the environment size.
    pub fn browse_screen(&self) -> Option<Screen> {
        (!self.off).then_some(self.state.browse)
    }
}

// ------------------------------------------------------------------ tracking

/// What the viewport shows in one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snapshot {
    pub fullscreen: bool,
    pub maximized: bool,
    pub minimized: bool,
    /// Inner size in logical pixels.
    pub inner: Option<(f32, f32)>,
    /// Outer position; None where the window system does not tell (Wayland).
    pub outer: Option<(f32, f32)>,
}

impl Snapshot {
    fn state(&self) -> State {
        if self.fullscreen {
            State::Fullscreen
        } else if self.maximized {
            State::Maximized
        } else {
            State::Normal
        }
    }
}

/// The state of both screens and its delayed write. One per process (see `Tracker::register`):
/// the tracker and `record_player_fullscreen` change this one copy, and each write is of all of
/// it, so neither overwrites the change of the other.
struct Core {
    ws: WindowState,
    path: PathBuf,
    off: bool,
    debounce: Debounce,
    /// The screen of the last change, for the save line.
    dirty: Which,
}

impl Core {
    fn write_now(&mut self) -> bool {
        if self.off {
            return false;
        }
        if let Some(s) = self.ws.get(self.dirty) {
            eprintln!("[ui] window save screen={} state={} size={}x{} pos={}", self.dirty.as_str(), s.state.as_str(), s.w, s.h, s.pos_text());
        }
        match write(&self.path, &self.ws) {
            Ok(()) => true,
            Err(e) => {
                eprintln!("[ui] window save failed: {e}");
                false
            }
        }
    }

    /// Change the entry of `which`. True when it is different now (a write is waiting).
    fn change(&mut self, which: Which, now: Instant, f: impl FnOnce(&mut Screen)) -> bool {
        let slot = self.ws.slot(which);
        let before = *slot;
        f(slot);
        if *slot == before {
            return false;
        }
        self.dirty = which;
        self.debounce.touch(now);
        true
    }

    /// Record what the window shows.
    fn record(&mut self, which: Which, snap: &Snapshot, now: Instant) -> bool {
        self.change(which, now, |slot| {
            // YouTube: the fullscreen of the other services stays in the entry (REQ-YT-122).
            if which != Which::YouTube || slot.state != State::Fullscreen {
                slot.state = snap.state();
            }
            if snap.state() == State::Normal {
                if let Some((w, h)) = snap.inner {
                    slot.w = (w.round() as i64).clamp(1, SIDE_MAX) as u32;
                    slot.h = (h.round() as i64).clamp(1, SIDE_MAX) as u32;
                }
                (slot.x, slot.y) = match snap.outer {
                    Some((x, y)) => (Some(x.round() as i32), Some(y.round() as i32)),
                    None => (None, None),
                };
            }
        })
    }

    /// The player went to fullscreen or back: only its state changes. Written at once.
    #[cfg(any(windows, test))]
    fn record_player(&mut self, fullscreen: bool) {
        if self.off {
            return;
        }
        self.ws.slot(Which::Player).state = if fullscreen { State::Fullscreen } else { State::Normal };
        self.dirty = Which::Player;
        self.debounce.clear();
        self.write_now();
    }
}

/// The core of the tracker of the browse window, for `record_player_fullscreen`.
static ACTIVE: Mutex<Option<Arc<Mutex<Core>>>> = Mutex::new(None);

fn lock(c: &Mutex<Core>) -> MutexGuard<'_, Core> {
    c.lock().unwrap_or_else(|e| e.into_inner())
}

/// Keeps the state of both screens, says when to write.
pub struct Tracker {
    /// The one copy of the state of this process, shared with `record_player_fullscreen`.
    core: Arc<Mutex<Core>>,
    cur: Which,
    /// The first snapshot of the screen: a change is a difference from it.
    baseline: Option<Snapshot>,
    /// After a switch: the state to wait for, and since when.
    settling: Option<(Screen, Instant)>,
    /// While settling: the size was asked for again (`missed_size`).
    resized: bool,
    in_fullscreen: bool,
    /// The last snapshot of this screen out of fullscreen: what an exit goes back to.
    windowed: Option<Snapshot>,
    /// Size of the last fullscreen snapshot.
    fs_size: Option<(f32, f32)>,
    /// `settling` is an exit from fullscreen on the same screen.
    leaving: bool,
    monitors: Vec<Monitor>,
}

/// A switch that does not reach its state in this time is taken as it is.
const SETTLE_MAX: Duration = Duration::from_millis(1500);

impl Tracker {
    pub fn new(start: &Startup, path: PathBuf) -> Tracker {
        Tracker {
            core: Arc::new(Mutex::new(Core { ws: start.state, path, off: start.off, debounce: Debounce::new(WRITE_DELAY), dirty: Which::Browse })),
            cur: Which::Browse,
            baseline: None,
            settling: None,
            resized: false,
            in_fullscreen: false,
            windowed: None,
            fs_size: None,
            leaving: false,
            monitors: monitors(),
        }
    }

    /// Make this the tracker `record_player_fullscreen` changes. Call once for the browse window.
    pub fn register(&self) {
        *ACTIVE.lock().unwrap_or_else(|e| e.into_inner()) = Some(self.core.clone());
    }

    pub fn state(&self) -> WindowState {
        lock(&self.core).ws
    }

    /// The tracker of the player window, which is open next to the browse window, and the state to
    /// open it with (None: the environment size). Both trackers change the one copy of the state;
    /// a change that waits is written by either.
    pub fn popup(&self, now: Instant) -> (Tracker, Option<Screen>) {
        let mut t = Tracker {
            core: self.core.clone(),
            cur: Which::YouTube,
            baseline: None,
            settling: None,
            resized: false,
            in_fullscreen: false,
            windowed: None,
            fs_size: None,
            leaving: false,
            monitors: self.monitors.clone(),
        };
        let s = t.switch(Which::YouTube, now);
        (t, s)
    }

    /// Take the snapshot of a frame. True when the state changed (a write is waiting).
    /// Minimized frames are not recorded: the state before the minimize stays (REQ-UX-096).
    pub fn observe(&mut self, which: Which, snap: Snapshot, now: Instant) -> bool {
        let mut core = lock(&self.core);
        if core.off || snap.minimized || which != self.cur {
            return false;
        }
        if self.leaving && snap.fullscreen {
            // In fullscreen again before the exit was done: `windowed` stays.
            self.settling = None;
            self.leaving = false;
        }
        if self.settling.is_none() {
            if snap.fullscreen {
                self.in_fullscreen = true;
                self.fs_size = snap.inner;
                if which == Which::YouTube {
                    return false; // not recorded (REQ-YT-122)
                }
            } else if std::mem::take(&mut self.in_fullscreen) {
                // Out of fullscreen: only the state is recorded now. The window can keep its
                // fullscreen size for a moment, so the size waits for the one from before.
                let want = self.before_fullscreen(core.ws.get(which).unwrap_or(&core.ws.browse));
                self.settling = Some((want, now));
                self.resized = false;
                self.leaving = true;
                if !reached(&want, &snap) {
                    return which != Which::YouTube && core.change(which, now, |s| s.state = want.state);
                }
            }
        }
        if let Some((want, since)) = self.settling {
            let ok = reached(&want, &snap);
            if !ok && now.saturating_duration_since(since) < SETTLE_MAX {
                return false;
            }
            self.settling = None;
            self.in_fullscreen = snap.fullscreen;
            self.baseline = Some(snap);
            if !snap.fullscreen {
                self.windowed = Some(snap);
            }
            if !std::mem::take(&mut self.leaving) || which == Which::YouTube {
                return false;
            }
            if !ok {
                let (w, h) = snap.inner.unwrap_or_default();
                let keep = snap.state() == State::Normal && snap.inner == self.fs_size;
                eprintln!("[ui] window size after fullscreen: {w:.0}x{h:.0}, want {}x{}, {}", want.w, want.h, if keep { "fullscreen size not recorded" } else { "recorded as it is" });
                if keep {
                    return false;
                }
            }
            return core.record(which, &snap, now);
        }
        if !snap.fullscreen {
            self.windowed = Some(snap);
        }
        let base = self.baseline.replace(snap);
        if base.is_none_or(|b| b == snap) {
            return false;
        }
        core.record(which, &snap, now)
    }

    /// The window to go back to after fullscreen: as it was before, or (the screen opened in
    /// fullscreen) the size of its entry.
    fn before_fullscreen(&self, entry: &Screen) -> Screen {
        let (state, (w, h)) = match &self.windowed {
            Some(b) => (b.state(), b.inner.unwrap_or((entry.w as f32, entry.h as f32))),
            None => (State::Normal, (entry.w as f32, entry.h as f32)),
        };
        Screen { state, w: w.round() as u32, h: h.round() as u32, x: None, y: None }
    }

    /// Write when the changes have stopped. Returns true when it wrote.
    pub fn write_due(&mut self, now: Instant) -> bool {
        let mut core = lock(&self.core);
        if core.debounce.poll(now) { core.write_now() } else { false }
    }

    /// Write a waiting change now (the window closes).
    pub fn flush(&mut self) {
        let mut core = lock(&self.core);
        if core.debounce.pending() {
            core.debounce.clear();
            core.write_now();
        }
    }

    /// The screen changes (browse to player or back). With a remembered state for `to`, the
    /// state to send to the window; None to leave the window as it is.
    pub fn switch(&mut self, to: Which, now: Instant) -> Option<Screen> {
        self.cur = to;
        self.baseline = None;
        self.settling = None;
        self.in_fullscreen = false;
        self.windowed = None;
        self.leaving = false;
        let core = lock(&self.core);
        if core.off {
            return None;
        }
        let s = core.ws.open_with(to)?;
        drop(core);
        let s = place_screen(s, &self.monitors);
        log_restore(to, &s, Source::Settings);
        self.settle(s, now);
        Some(s)
    }

    fn settle(&mut self, want: Screen, now: Instant) {
        self.settling = Some((want, now));
        self.resized = false;
    }

    /// The window is back in the normal state after a switch, but not in the size asked for:
    /// that size, once. winit on Wayland drops a size request while the window is still in
    /// fullscreen or maximized, so the request of `apply` is lost then.
    fn missed_size(&mut self, snap: &Snapshot) -> Option<(u32, u32)> {
        let (want, _) = self.settling?;
        if self.resized || snap.minimized || want.state != State::Normal || snap.state() != State::Normal || reached(&want, snap) {
            return None;
        }
        self.resized = true;
        Some((want.w, want.h))
    }

    /// One frame: switch when the screen changed, then observe and write. Returns the state asked
    /// of the window for a new screen: no other size request may stay active then.
    pub fn frame(&mut self, ctx: &eframe::egui::Context, which: Which, now: Instant) -> Option<Screen> {
        if lock(&self.core).off {
            return None;
        }
        let asked = if which != self.cur { self.switch(which, now) } else { None };
        if let Some(s) = &asked {
            apply(ctx, s);
        }
        let snap = ctx.input(|i| {
            let v = i.viewport();
            Snapshot {
                fullscreen: v.fullscreen.unwrap_or(false),
                maximized: v.maximized.unwrap_or(false),
                minimized: v.minimized.unwrap_or(false),
                // Wayland gives no window rectangles, only the size of the content.
                inner: Some(v.inner_rect.unwrap_or(i.viewport_rect())).map(|r| (r.width(), r.height())),
                outer: v.outer_rect.map(|r| (r.min.x, r.min.y)),
            }
        });
        self.observe(which, snap, now);
        if let Some((w, h)) = self.missed_size(&snap) {
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::InnerSize(eframe::egui::Vec2::new(w as f32, h as f32)));
        }
        self.write_due(now);
        let left = lock(&self.core).debounce.remaining(now);
        if let Some(d) = left {
            ctx.request_repaint_after(d);
        }
        if let Some((_, since)) = self.settling {
            ctx.request_repaint_after(SETTLE_MAX.saturating_sub(now.saturating_duration_since(since)));
        }
        asked
    }
}

/// The window shows what `want` asks for.
fn reached(want: &Screen, snap: &Snapshot) -> bool {
    if snap.state() != want.state {
        return false;
    }
    match (want.state, snap.inner) {
        (State::Normal, Some((w, h))) => (w - want.w as f32).abs() <= 2.0 && (h - want.h as f32).abs() <= 2.0,
        _ => true,
    }
}

/// Send the state of `s` to the window. A state the window is not in is not taken away: on
/// Wayland the compositor answers that with the old size, after the size asked for here.
pub fn apply(ctx: &eframe::egui::Context, s: &Screen) {
    use eframe::egui::{ViewportCommand as C, Vec2, pos2};
    let (full, max) = ctx.input(|i| (i.viewport().fullscreen != Some(false), i.viewport().maximized != Some(false)));
    match s.state {
        State::Fullscreen => ctx.send_viewport_cmd(C::Fullscreen(true)),
        State::Maximized => {
            if full {
                ctx.send_viewport_cmd(C::Fullscreen(false));
            }
            ctx.send_viewport_cmd(C::Maximized(true));
        }
        State::Normal => {
            if full {
                ctx.send_viewport_cmd(C::Fullscreen(false));
            }
            if max {
                ctx.send_viewport_cmd(C::Maximized(false));
            }
            ctx.send_viewport_cmd(C::InnerSize(Vec2::new(s.w as f32, s.h as f32)));
            if let (Some(x), Some(y)) = (s.x, s.y) {
                ctx.send_viewport_cmd(C::OuterPosition(pos2(x as f32, y as f32)));
            }
        }
    }
}

/// The player (a window of the platform, not egui) went to `fullscreen` or back: record it for
/// the player screen in the state of the browse window. Only the state; the normal size and
/// position stay.
#[cfg(windows)]
pub fn record_player_fullscreen(on: bool) {
    let active = ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(core) = active {
        lock(&core).record_player(on);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("omniplay-ws-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.join("settings.json")
    }

    fn sample() -> WindowState {
        WindowState {
            browse: Screen { state: State::Maximized, w: 1000, h: 700, x: Some(10), y: Some(-20) },
            player: Some(Screen { state: State::Fullscreen, w: 800, h: 450, x: None, y: None }),
        }
    }

    fn snap(w: f32, h: f32) -> Snapshot {
        Snapshot { fullscreen: false, maximized: false, minimized: false, inner: Some((w, h)), outer: Some((5.0, 6.0)) }
    }

    /// REQ-UX-097 (1): write, read back; other settings stay.
    #[test]
    fn write_read_round_trip_keeps_other_fields() {
        let p = tmp("rt");
        let mut s = Settings::default();
        s.set_int(crate::settings::VOLUME, 42);
        s.set_bool("sub_twterms", false);
        s.set_value("future_field", serde_json::json!({"a": [1, 2]}));
        s.save(&p).unwrap();
        write(&p, &sample()).unwrap();
        assert_eq!(read(&p), (sample(), Source::Settings));
        let after = Settings::load(&p).unwrap();
        assert_eq!(after.int(crate::settings::VOLUME), Ok(Some(42)));
        assert_eq!(after.bool("sub_twterms"), Some(false));
        assert_eq!(after.value("future_field"), Some(&serde_json::json!({"a": [1, 2]})));
        // A second write with no player drops the player entry only.
        let mut ws = sample();
        ws.player = None;
        write(&p, &ws).unwrap();
        assert_eq!(read(&p).0, ws);
        assert_eq!(Settings::load(&p).unwrap().int(crate::settings::VOLUME), Ok(Some(42)));
    }

    /// No temporary file stays after a write.
    #[test]
    fn write_leaves_no_temporary_file() {
        let p = tmp("tmpfile");
        write(&p, &sample()).unwrap();
        let n = std::fs::read_dir(p.parent().unwrap()).unwrap().count();
        assert_eq!(n, 1);
    }

    /// REQ-UX-097 (2): bad input gives the default, no panic.
    #[test]
    fn invalid_input_gives_default() {
        let good = serde_json::to_value(serde_json::json!({"browse": {"state": "normal", "w": 1000, "h": 700}})).unwrap();
        assert!(WindowState::from_settings(&settings_with(good)).unwrap().is_some());
        let cases = [
            serde_json::json!("text"),
            serde_json::json!({}),
            serde_json::json!({"browse": {"state": "normal", "w": 1000}}),
            serde_json::json!({"browse": {"state": "weird", "w": 1000, "h": 700}}),
            serde_json::json!({"browse": {"state": "normal", "w": 0, "h": 700}}),
            serde_json::json!({"browse": {"state": "normal", "w": 1000, "h": -5}}),
            serde_json::json!({"browse": {"state": "normal", "w": "1000", "h": 700}}),
            serde_json::json!({"browse": {"state": "normal", "w": 1000, "h": 700, "x": "a"}}),
            serde_json::json!({"browse": {"state": "normal", "w": 1000, "h": 700}, "player": {"state": "x", "w": 1, "h": 1}}),
        ];
        for (i, c) in cases.into_iter().enumerate() {
            assert_eq!(WindowState::from_settings(&settings_with(c)), Err(Invalid), "case {i}");
        }
        let p = tmp("bad");
        std::fs::write(&p, "not json at all").unwrap();
        assert_eq!(read(&p), (WindowState::default(), Source::Default));
        std::fs::write(&p, r#"{"window":{"browse":{"state":"weird","w":1,"h":1}}}"#).unwrap();
        assert_eq!(read(&p), (WindowState::default(), Source::Default));
        // No file and no entry: the default without a complaint.
        assert_eq!(read(&p.with_file_name("none.json")), (WindowState::default(), Source::Default));
        // A write over a broken file works.
        std::fs::write(&p, "not json at all").unwrap();
        write(&p, &sample()).unwrap();
        assert_eq!(read(&p).0, sample());
    }

    fn settings_with(v: Value) -> Settings {
        let p = tmp("sw");
        let mut s = Settings::default();
        s.set_value(KEY, v);
        s.save(&p).unwrap();
        Settings::load(&p).unwrap()
    }

    #[test]
    fn default_is_the_current_open_size() {
        let d = Screen::default();
        assert_eq!((d.state, d.w, d.h, d.x, d.y), (State::Normal, 1280, 720, None, None));
    }

    fn tracker(path: PathBuf) -> Tracker {
        Tracker::new(&Startup { state: WindowState::default(), source: Source::Default, off: false }, path)
    }

    /// REQ-UX-097 (3): a minimized window is not recorded.
    #[test]
    fn minimized_is_not_recorded() {
        let t0 = Instant::now();
        let mut t = tracker(tmp("min"));
        t.observe(Which::Browse, snap(1000.0, 700.0), t0);
        assert!(t.observe(Which::Browse, snap(1100.0, 700.0), t0));
        let kept = t.state();
        let mut m = snap(160.0, 30.0);
        m.minimized = true;
        assert!(!t.observe(Which::Browse, m, t0));
        m.fullscreen = true;
        assert!(!t.observe(Which::Browse, m, t0));
        assert_eq!(t.state(), kept);
        assert_eq!(t.state().browse.state, State::Normal);
        assert_eq!((t.state().browse.w, t.state().browse.h), (1100, 700));
    }

    /// REQ-UX-097 (4): 10 resizes inside 1 s write once.
    #[test]
    fn ten_resizes_write_once() {
        let p = tmp("deb");
        let t0 = Instant::now();
        let mut t = tracker(p.clone());
        t.observe(Which::Browse, snap(1000.0, 700.0), t0);
        let mut writes = 0;
        for i in 1..=10u64 {
            let now = t0 + Duration::from_millis(i * 90);
            assert!(t.observe(Which::Browse, snap(1000.0 + i as f32 * 10.0, 700.0), now));
            writes += t.write_due(now) as u32;
        }
        assert_eq!(writes, 0);
        assert!(!p.exists());
        // 1 s after the last change.
        let last = t0 + Duration::from_millis(900);
        assert!(!t.write_due(last + Duration::from_millis(999)));
        assert!(t.write_due(last + Duration::from_millis(1000)));
        assert!(!t.write_due(last + Duration::from_secs(5)));
        assert_eq!(read(&p).0.browse.w, 1100);
    }

    #[test]
    fn debounce_remaining() {
        let t0 = Instant::now();
        let mut d = Debounce::new(Duration::from_secs(1));
        assert_eq!(d.remaining(t0), None);
        d.touch(t0);
        assert_eq!(d.remaining(t0 + Duration::from_millis(400)), Some(Duration::from_millis(600)));
        assert!(d.poll(t0 + Duration::from_secs(1)));
        assert_eq!(d.remaining(t0 + Duration::from_secs(2)), None);
    }

    /// Only the normal state sets size and position; maximized and fullscreen keep them.
    #[test]
    fn normal_geometry_survives_fullscreen() {
        let t0 = Instant::now();
        let mut t = tracker(tmp("fs"));
        t.observe(Which::Browse, snap(1000.0, 700.0), t0);
        t.observe(Which::Browse, snap(900.0, 600.0), t0);
        let mut f = snap(1920.0, 1080.0);
        f.fullscreen = true;
        assert!(t.observe(Which::Browse, f, t0));
        let b = t.state().browse;
        assert_eq!((b.state, b.w, b.h, b.x, b.y), (State::Fullscreen, 900, 600, Some(5), Some(6)));
    }

    /// Wayland: no outer position, none recorded.
    #[test]
    fn no_outer_position_records_none() {
        let t0 = Instant::now();
        let mut t = tracker(tmp("way"));
        let mut s = snap(1000.0, 700.0);
        s.outer = None;
        t.observe(Which::Browse, s, t0);
        s.inner = Some((1010.0, 700.0));
        assert!(t.observe(Which::Browse, s, t0));
        assert_eq!((t.state().browse.x, t.state().browse.y), (None, None));
    }

    /// A player without an entry is not given one until the user changes it.
    #[test]
    fn player_entry_starts_at_first_change() {
        let t0 = Instant::now();
        let mut t = tracker(tmp("pl"));
        assert_eq!(t.switch(Which::Player, t0), None);
        assert!(!t.observe(Which::Player, snap(1000.0, 700.0), t0));
        assert_eq!(t.state().player, None);
        let mut f = snap(1920.0, 1080.0);
        f.fullscreen = true;
        assert!(t.observe(Which::Player, f, t0));
        assert_eq!(t.state().player.unwrap().state, State::Fullscreen);
        assert_eq!(t.state().browse.state, State::Normal);
    }

    /// After a switch the old window state is not taken for the new screen.
    #[test]
    fn switch_waits_for_the_new_state() {
        let t0 = Instant::now();
        let mut t = Tracker::new(&Startup { state: sample(), source: Source::Settings, off: false }, tmp("sw2"));
        let want = t.switch(Which::Player, t0).unwrap();
        assert_eq!(want.state, State::Fullscreen);
        // Still the browse window: ignored.
        assert!(!t.observe(Which::Player, snap(1000.0, 700.0), t0));
        assert!(!t.observe(Which::Player, snap(1001.0, 700.0), t0));
        let mut f = snap(1920.0, 1080.0);
        f.fullscreen = true;
        assert!(!t.observe(Which::Player, f, t0));
        assert_eq!(t.state().player, sample().player);
        // Back to browse: normal wanted? The browse entry is maximized.
        let back = t.switch(Which::Browse, t0).unwrap();
        assert_eq!(back.state, State::Maximized);
    }

    // ---- Y-WINDOWED-PLAY (REQ-YT-120 to 122) ----

    /// A tracker with these entries, on the browse screen.
    fn yt_tracker(name: &str, browse: State, player: Option<Screen>) -> (Tracker, PathBuf) {
        let p = tmp(name);
        let state = WindowState { browse: Screen { state: browse, ..Screen::default() }, player };
        write(&p, &state).unwrap();
        (Tracker::new(&Startup { state, source: Source::Settings, off: false }, p.clone()), p)
    }

    fn player(state: State, w: u32, h: u32) -> Option<Screen> {
        Some(Screen { state, w, h, x: None, y: None })
    }

    fn full() -> Snapshot {
        Snapshot { fullscreen: true, ..snap(1920.0, 1080.0) }
    }

    /// REQ-YT-120: normal, whatever the browse screen and the fullscreen of the other services
    /// say; only a remembered maximized player opens maximized. The other services as before.
    #[test]
    fn youtube_opens_in_a_normal_window() {
        let t0 = Instant::now();
        for (browse, entry, want) in [
            (State::Normal, player(State::Normal, 900, 600), (State::Normal, 900, 600)),
            (State::Fullscreen, player(State::Normal, 900, 600), (State::Normal, 900, 600)),
            (State::Maximized, player(State::Fullscreen, 900, 600), (State::Normal, 900, 600)),
            (State::Normal, player(State::Maximized, 900, 600), (State::Maximized, 900, 600)),
            (State::Fullscreen, None, (State::Normal, 1280, 720)),
            (State::Maximized, None, (State::Normal, 1280, 720)),
        ] {
            let (mut t, _) = yt_tracker("yt-open", browse, entry);
            let s = t.switch(Which::YouTube, t0).expect("a state for YouTube");
            assert_eq!((s.state, s.w, s.h), want, "browse={browse:?} player={entry:?}");
            assert_eq!(t.switch(Which::Browse, t0).unwrap().state, browse, "back");
            assert_eq!(t.switch(Which::Player, t0), entry, "the other services");
        }
    }

    /// REQ-YT-122 (1): a resize to 900x600 is written once, and is the size of the next play.
    #[test]
    fn youtube_resize_is_remembered() {
        let t0 = Instant::now();
        let (mut t, p) = yt_tracker("yt-size", State::Normal, None);
        t.switch(Which::YouTube, t0);
        t.observe(Which::YouTube, snap(1280.0, 720.0), t0);
        assert_eq!(read(&p).0.player, None);
        assert!(t.observe(Which::YouTube, snap(1000.0, 650.0), t0));
        assert!(t.observe(Which::YouTube, snap(900.0, 600.0), t0));
        assert!(!t.write_due(t0 + Duration::from_millis(999)));
        assert!(t.write_due(t0 + WRITE_DELAY));
        assert!(!t.write_due(t0 + WRITE_DELAY * 3));
        let e = read(&p).0.player.unwrap();
        assert_eq!((e.state, e.w, e.h), (State::Normal, 900, 600));
        t.switch(Which::Browse, t0);
        let s = t.switch(Which::YouTube, t0).unwrap();
        assert_eq!((s.state, s.w, s.h), (State::Normal, 900, 600));
    }

    /// A resize while Netflix is remembered in fullscreen: the size changes, the state stays.
    /// Without that, a maximized YouTube window is remembered.
    #[test]
    fn youtube_keeps_the_fullscreen_of_the_other_services() {
        let t0 = Instant::now();
        let max = Snapshot { maximized: true, ..snap(1920.0, 1040.0) };
        for (entry, want) in [(State::Fullscreen, State::Fullscreen), (State::Normal, State::Maximized)] {
            let (mut t, _) = yt_tracker("yt-keep", State::Normal, player(entry, 1000, 700));
            t.switch(Which::YouTube, t0);
            t.observe(Which::YouTube, snap(1000.0, 700.0), t0);
            assert!(t.observe(Which::YouTube, snap(900.0, 600.0), t0));
            t.observe(Which::YouTube, max, t0);
            let e = t.state().player.unwrap();
            assert_eq!((e.state, e.w, e.h), (want, 900, 600));
        }
    }

    /// REQ-YT-122 (2): fullscreen on, off, and a close in fullscreen write nothing, also when the
    /// window has its fullscreen size for a moment after the exit.
    #[test]
    fn youtube_fullscreen_is_not_recorded() {
        let t0 = Instant::now();
        for entry in [None, player(State::Normal, 1280, 720), player(State::Fullscreen, 1280, 720)] {
            let (mut t, p) = yt_tracker("yt-fs", State::Normal, entry);
            let before = std::fs::read(&p).unwrap();
            t.switch(Which::YouTube, t0);
            for s in [snap(1280.0, 720.0), full(), full(), snap(1920.0, 1080.0), snap(1280.0, 720.0), full()] {
                assert!(!t.observe(Which::YouTube, s, t0), "{entry:?} {s:?}");
            }
            t.switch(Which::Browse, t0);
            t.flush();
            assert_eq!(t.state().player, entry);
            assert_eq!(std::fs::read(&p).unwrap(), before);
        }
    }

    /// REQ-YT-141 (1), (2): next to the browse window. Without an entry the default size, whatever
    /// the browse window has. The resize is written once, by the browse tracker when the player
    /// window is gone, and leaves the browse entry as it is.
    #[test]
    fn popup_records_next_to_the_browse_window() {
        let t0 = Instant::now();
        let p = tmp("popup");
        let browse = Screen { state: State::Maximized, w: 1000, h: 700, x: Some(10), y: Some(20) };
        let state = WindowState { browse, player: None };
        write(&p, &state).unwrap();
        let mut t = Tracker::new(&Startup { state, source: Source::Settings, off: false }, p.clone());
        let (mut pop, s) = t.popup(t0);
        assert_eq!(s, Some(Screen::default()));
        assert!(!pop.observe(Which::YouTube, snap(1280.0, 720.0), t0));
        assert!(pop.observe(Which::YouTube, snap(900.0, 600.0), t0));
        assert!(!pop.write_due(t0 + Duration::from_millis(999)));
        drop(pop);
        assert!(t.write_due(t0 + WRITE_DELAY));
        assert!(!t.write_due(t0 + WRITE_DELAY * 3));
        let ws = read(&p).0;
        assert_eq!((ws.browse, ws.player.map(|e| (e.state, e.w, e.h))), (browse, Some((State::Normal, 900, 600))));
        assert_eq!(t.popup(t0).1.map(|s| (s.state, s.w, s.h)), Some((State::Normal, 900, 600)));
    }

    /// After fullscreen a resize by the user is recorded again.
    #[test]
    fn youtube_resize_after_fullscreen_is_recorded() {
        let t0 = Instant::now();
        let (mut t, _) = yt_tracker("yt-after", State::Normal, None);
        t.switch(Which::YouTube, t0);
        for s in [snap(1280.0, 720.0), full(), snap(1280.0, 720.0)] {
            t.observe(Which::YouTube, s, t0);
        }
        assert!(t.observe(Which::YouTube, snap(900.0, 600.0), t0));
        assert_eq!(t.state().player.map(|e| (e.w, e.h)), Some((900, 600)));
    }

    // ---- DEF-WINDOW-FS-SIZE ----

    /// Netflix at 1000x650, fullscreen, `Esc`: the size from before, not the fullscreen one that
    /// the window still has for a moment. Opened in the window, and opened in fullscreen.
    #[test]
    fn player_size_after_fullscreen_is_the_one_from_before() {
        let t0 = Instant::now();
        for entry in [State::Normal, State::Fullscreen] {
            let (mut t, p) = yt_tracker("fs-esc", State::Normal, player(entry, 1000, 650));
            t.switch(Which::Player, t0);
            if entry == State::Normal {
                t.observe(Which::Player, snap(1000.0, 650.0), t0);
            }
            t.observe(Which::Player, full(), t0);
            t.observe(Which::Player, full(), t0);
            let size = |t: &Tracker| t.state().player.map(|e| (e.state, e.w, e.h)).unwrap();
            assert_eq!(size(&t), (State::Fullscreen, 1000, 650));
            assert!(t.observe(Which::Player, snap(1920.0, 1080.0), t0), "the state at once");
            assert_eq!(size(&t), (State::Normal, 1000, 650));
            assert_eq!(t.missed_size(&snap(1920.0, 1080.0)), Some((1000, 650)));
            t.observe(Which::Player, snap(1500.0, 900.0), t0);
            assert_eq!(size(&t), (State::Normal, 1000, 650));
            t.observe(Which::Player, snap(1000.0, 650.0), t0);
            t.flush();
            let e = read(&p).0.player.unwrap();
            assert_eq!((e.state, e.w, e.h), (State::Normal, 1000, 650));
            // Changes by the user are recorded again.
            assert!(t.observe(Which::Player, snap(900.0, 600.0), t0));
            assert_eq!(size(&t), (State::Normal, 900, 600));
        }
    }

    /// The window system does not give the size back: after `SETTLE_MAX` the size is taken as it
    /// is, but never the fullscreen size.
    #[test]
    fn exit_without_the_size_from_before() {
        let t0 = Instant::now();
        for (shown, want) in [((1920.0, 1080.0), (1000, 650)), ((1100.0, 700.0), (1100, 700))] {
            let (mut t, _) = yt_tracker("fs-late", State::Normal, player(State::Normal, 1000, 650));
            t.switch(Which::Player, t0);
            t.observe(Which::Player, snap(1000.0, 650.0), t0);
            t.observe(Which::Player, full(), t0);
            t.observe(Which::Player, snap(shown.0, shown.1), t0);
            t.observe(Which::Player, snap(shown.0, shown.1), t0 + SETTLE_MAX);
            let e = t.state().player.unwrap();
            assert_eq!((e.state, (e.w, e.h)), (State::Normal, want));
        }
    }

    /// Browse 1280x720, player 900x600, closed in fullscreen: browse is asked for and kept at
    /// 1280x720, also when the window has the size of the player first.
    #[test]
    fn browse_size_after_a_play_closed_in_fullscreen() {
        let t0 = Instant::now();
        for which in [Which::Player, Which::YouTube] {
            let (mut t, p) = yt_tracker("fs-close", State::Normal, player(State::Normal, 900, 600));
            t.switch(which, t0);
            t.observe(which, snap(900.0, 600.0), t0);
            t.observe(which, full(), t0);
            let s = t.switch(Which::Browse, t0).unwrap();
            assert_eq!((s.state, s.w, s.h), (State::Normal, 1280, 720));
            for s in [full(), snap(1920.0, 1080.0), snap(900.0, 600.0)] {
                assert!(!t.observe(Which::Browse, s, t0));
            }
            assert_eq!(t.missed_size(&snap(900.0, 600.0)), Some((1280, 720)));
            assert!(!t.observe(Which::Browse, snap(1280.0, 720.0), t0));
            t.flush();
            let b = read(&p).0.browse;
            assert_eq!((b.state, b.w, b.h), (State::Normal, 1280, 720));
        }
    }

    /// Wayland: the viewport has no rectangles. The size comes from the content, no position.
    #[test]
    fn frame_records_the_size_without_window_rectangles() {
        use eframe::egui;
        let t0 = Instant::now();
        let (mut t, _) = yt_tracker("yt-frame", State::Normal, None);
        let ctx = egui::Context::default();
        for w in [1280.0, 1280.0, 900.0, 900.0] {
            let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(w, 600.0 + (w - 900.0) * 120.0 / 380.0)));
            let mut out = ctx.run_ui(egui::RawInput { screen_rect, ..Default::default() }, |ui| {
                t.frame(ui.ctx(), Which::YouTube, t0);
            });
            out.textures_delta.clear();
        }
        let e = t.state().player.unwrap();
        assert_eq!((e.state, e.w, e.h, e.x, e.y), (State::Normal, 900, 600, None, None));
    }

    /// From a browse window in fullscreen: the size request that was lost while the window was
    /// still in fullscreen goes out again, once.
    #[test]
    fn size_is_asked_again_after_the_fullscreen_exit() {
        let t0 = Instant::now();
        let (mut t, _) = yt_tracker("yt-again", State::Fullscreen, player(State::Normal, 900, 600));
        t.switch(Which::YouTube, t0);
        assert_eq!(t.missed_size(&full()), None);
        assert_eq!(t.missed_size(&snap(1280.0, 720.0)), Some((900, 600)));
        assert_eq!(t.missed_size(&snap(1280.0, 720.0)), None);
        t.switch(Which::Browse, t0);
        t.switch(Which::YouTube, t0);
        assert_eq!(t.missed_size(&snap(900.0, 600.0)), None);
    }

    #[test]
    fn off_never_records_or_writes() {
        let p = tmp("off");
        let t0 = Instant::now();
        let mut t = Tracker::new(&Startup { state: WindowState::default(), source: Source::Env, off: true }, p.clone());
        t.observe(Which::Browse, snap(1000.0, 700.0), t0);
        assert!(!t.observe(Which::Browse, snap(900.0, 700.0), t0));
        assert_eq!(t.switch(Which::Player, t0), None);
        t.flush();
        assert!(!p.exists());
    }

    #[test]
    fn flush_writes_the_waiting_change() {
        let p = tmp("flush");
        let t0 = Instant::now();
        let mut t = tracker(p.clone());
        t.observe(Which::Browse, snap(1000.0, 700.0), t0);
        t.observe(Which::Browse, snap(1200.0, 700.0), t0);
        t.flush();
        assert_eq!(read(&p).0.browse.w, 1200);
        t.flush();
    }

    /// The player records fullscreen in the same state: a later write of the tracker keeps it.
    #[test]
    fn player_record_survives_tracker_write() {
        let p = tmp("rec");
        let t0 = Instant::now();
        let mut t = tracker(p.clone());
        lock(&t.core).record_player(true);
        assert_eq!(read(&p).0.player.unwrap().state, State::Fullscreen);
        t.observe(Which::Browse, snap(1000.0, 700.0), t0);
        assert!(t.observe(Which::Browse, snap(1100.0, 700.0), t0));
        assert!(t.write_due(t0 + Duration::from_secs(1)));
        let ws = read(&p).0;
        assert_eq!(ws.player.unwrap().state, State::Fullscreen);
        assert_eq!(ws.browse.w, 1100);
        lock(&t.core).record_player(false);
        t.flush();
        assert_eq!(read(&p).0.player.unwrap().state, State::Normal);
    }

    fn mon(x: i32, y: i32, w: i32, h: i32, primary: bool) -> Monitor {
        Monitor { work: Rect { x, y, w, h }, primary }
    }

    fn r(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    /// REQ-UX-098 (1)(a): the second monitor is gone: center of the primary, same size.
    #[test]
    fn place_second_monitor_removed() {
        let two = [mon(0, 0, 1920, 1040, true), mon(1920, 0, 1920, 1080, false)];
        let on_second = r(2200, 100, 1000, 700);
        assert_eq!(place(on_second, &two), on_second);
        let one = &two[..1];
        assert_eq!(place(on_second, one), r(460, 170, 1000, 700));
    }

    /// (b) 200x200 inside the primary: no change.
    #[test]
    fn place_visible_stays() {
        let m = [mon(0, 0, 1920, 1040, true)];
        assert_eq!(place(r(1820, 940, 1000, 700), &m), r(1820, 940, 1000, 700));
        assert_eq!(place(r(-800, -500, 1000, 700), &m), r(-800, -500, 1000, 700));
    }

    /// (c) only 50x50 inside the primary: to the center.
    #[test]
    fn place_barely_visible_moves() {
        let m = [mon(0, 0, 1920, 1080, true)];
        assert_eq!(place(r(1870, 1030, 800, 600), &m), r(560, 240, 800, 600));
        // 99 wide is not enough, 100x100 is.
        assert_eq!(place(r(1821, 0, 800, 600), &m), r(560, 240, 800, 600));
        assert_eq!(place(r(1820, 0, 800, 600), &m), r(1820, 0, 800, 600));
    }

    /// (d) larger than the work area: shrink to it.
    #[test]
    fn place_larger_than_primary_shrinks() {
        let m = [mon(0, 0, 1600, 860, true)];
        assert_eq!(place(r(100, 50, 2400, 1300), &m), r(0, 0, 1600, 860));
        assert_eq!(place(r(0, 0, 1700, 500), &m), r(0, 0, 1600, 500));
    }

    /// (e) a monitor on the left with negative coordinates: inside stays.
    #[test]
    fn place_negative_coordinates() {
        let m = [mon(-1920, 0, 1920, 1080, false), mon(0, 0, 2560, 1400, true)];
        assert_eq!(place(r(-1500, 200, 1000, 700), &m), r(-1500, 200, 1000, 700));
        // Off both: to the primary, which is not the first in the list.
        assert_eq!(place(r(-5000, 200, 1000, 700), &m), r(780, 350, 1000, 700));
    }

    #[test]
    fn place_without_monitors_or_position() {
        let s = Screen { state: State::Normal, w: 1000, h: 700, x: Some(99999), y: Some(0) };
        assert_eq!(place_screen(s, &[]), s);
        let nopos = Screen { x: None, y: None, ..s };
        assert_eq!(place_screen(nopos, &[mon(0, 0, 800, 600, true)]), nopos);
        let moved = place_screen(s, &[mon(0, 0, 1920, 1080, true)]);
        assert_eq!((moved.x, moved.y), (Some(460), Some(190)));
    }
}
