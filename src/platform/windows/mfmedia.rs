//! Portable part of the Windows UI layer (X1-windows-ui, REQ-XPL-035): the state of the Media
//! Engine as the playback screen sees it ([`Media`]), the window messages as egui input, and
//! the fake subtitle and audio tracks of the test content. No COM here: it builds on every
//! platform and its unit tests run on Linux. `mfbrowse` (Windows only) applies the [`Op`]s.
//!
//! Hard limits (REQ-XPL-032): this side has positions, sizes and names only. No picture and no
//! sound of the protected pipeline comes here.

use crate::engine::{EventReport, Tick};
use crate::media::Media;
use eframe::egui::{self, Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, TouchPhase};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Repaint of the UI layer while playing (subtitle cues, the time) and while paused.
const PLAYING_WAIT: Duration = Duration::from_millis(40);
const PAUSED_WAIT: Duration = Duration::from_millis(250);

/// What the playback screen asks of the engine, in order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Pause(bool),
    Seek(f64),
    /// 0.0 to 1.0.
    Volume(f32),
    Speed(f64),
    /// Index in [`State::tracks`].
    Audio(usize),
}

/// The engine as the screen sees it. `mfbrowse` writes the readings, [`Remote`] writes `ops`.
#[derive(Debug, Default)]
pub struct State {
    /// Size of the picture, once the video layer shows one.
    pub picture: Option<(u32, u32)>,
    pub position: f64,
    pub duration: f64,
    pub buffered_end: Option<f64>,
    pub paused: bool,
    pub ended: bool,
    pub speed: f64,
    pub tracks: Vec<String>,
    pub track: usize,
    pub ops: Vec<Op>,
}

pub type Shared = Rc<RefCell<State>>;

/// The [`Media`] of the playback screen over the Media Engine.
pub struct Remote(pub Shared);

impl Media for Remote {
    fn tick(&mut self) -> Tick {
        let s = self.0.borrow();
        Tick { frame: None, wait: Some(if s.paused || s.ended { PAUSED_WAIT } else { PLAYING_WAIT }) }
    }
    fn picture(&self) -> Option<(u32, u32)> {
        self.0.borrow().picture
    }
    fn display_size(&self) -> Option<(u32, u32)> {
        None
    }
    fn set_waker(&self, _f: Box<dyn Fn() + Send + Sync>) {}
    /// A failure of the engine ends the playback in `mfbrowse`; `browse` shows the message.
    fn error(&self) -> Option<String> {
        None
    }
    fn net_error(&self) -> Option<String> {
        None
    }
    fn ended(&self) -> bool {
        self.0.borrow().ended
    }
    /// Before the first picture there is nothing to pause.
    fn pause(&mut self, on: bool) {
        let mut s = self.0.borrow_mut();
        if s.picture.is_some() {
            s.paused = on;
            s.ops.push(Op::Pause(on));
        }
    }
    fn is_paused(&self) -> bool {
        self.0.borrow().paused
    }
    fn expired(&self) -> Option<(&'static str, f64)> {
        None
    }
    fn fail_expired(&self) {}
    fn set_volume(&self, v: f32) {
        self.0.borrow_mut().ops.push(Op::Volume(v.clamp(0.0, 1.0)));
    }
    fn set_speed(&mut self, speed: f64) {
        let mut s = self.0.borrow_mut();
        if speed.is_finite() && speed > 0.0 && speed != s.speed {
            s.speed = speed;
            s.ops.push(Op::Speed(speed));
        }
    }
    fn speed(&self) -> f64 {
        self.0.borrow().speed
    }
    fn has_audio(&self) -> bool {
        true
    }
    fn position(&self) -> Option<f64> {
        let s = self.0.borrow();
        s.picture.map(|_| s.position)
    }
    fn buffered_end(&self) -> Option<f64> {
        self.0.borrow().buffered_end
    }
    fn duration(&self) -> Option<f64> {
        Some(self.0.borrow().duration).filter(|d| *d > 0.0)
    }
    fn audio_tracks(&self) -> Vec<String> {
        self.0.borrow().tracks.clone()
    }
    fn audio_track(&self) -> usize {
        self.0.borrow().track
    }
    fn seek(&mut self, t: f64) {
        let mut s = self.0.borrow_mut();
        if s.picture.is_none() {
            return;
        }
        let to = super::mfdash::seek_target(t, 0.0, s.duration);
        s.position = to;
        s.ended = false;
        s.buffered_end = None;
        s.ops.push(Op::Seek(to));
    }
    fn set_audio_track(&mut self, i: usize) {
        let mut s = self.0.borrow_mut();
        if i < s.tracks.len() && i != s.track && s.picture.is_some() {
            s.track = i;
            s.buffered_end = None;
            s.ops.push(Op::Audio(i));
        }
    }
    fn take_event(&mut self) -> Option<EventReport> {
        None
    }
}

// ---------------------------------------------------------------- fake tracks of the test film

/// The test film has 1 audio stream and no subtitles (its manifest). The second audio entry is
/// the same stream under another name, so a switch runs the whole path of a real one.
pub const AUDIO_NAMES: [&str; 2] = ["測試音軌 1", "測試音軌 2"];

/// The fake subtitle languages.
pub const SUB_LANGS: [(&str, &str); 2] = [("zh-Hant", "測試字幕"), ("en", "Test subtitle")];

/// The fake entries of a playback. The default is none: a Netflix title lists its own audio
/// tracks (`mfcontent`) and has no subtitles yet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fakes {
    pub audio: &'static [&'static str],
    pub subs: &'static [(&'static str, &'static str)],
}

/// The entries of the test content (`browse --fake`) only.
pub const TEST_FAKES: Fakes = Fakes { audio: &AUDIO_NAMES, subs: &SUB_LANGS };

/// A WebVTT file of fake cues for a film of `duration` s: one 3 s cue every 4 s, which names
/// its own start time, so a picture of the screen shows whether it is in time.
pub fn fake_vtt(text: &str, duration: f64) -> String {
    let stamp = |s: u64| format!("{:02}:{:02}:{:02}.000", s / 3600, s / 60 % 60, s % 60);
    let mut out = String::from("WEBVTT\n");
    for start in (0..duration.max(0.0) as u64).step_by(4) {
        out.push_str(&format!("\n{} --> {}\n{text} {}\n", stamp(start), stamp(start + 3), stamp(start)));
    }
    out
}

// ---------------------------------------------------------------- audio switch

/// The longest `updating` a switch waits out: then it failed.
pub const UPDATE_LIMIT: Duration = Duration::from_secs(10);

/// The order of the work on 1 source buffer around an audio switch (TD-WIN-SWITCH-AUDIO). A
/// remove or an append runs for a while (`updating`): the next call waits for its end. The init
/// segment of the new stream is kept here, because a seek drops the queue of the buffer and can
/// abort the append under way.
#[derive(Debug, Default)]
pub struct Switch {
    clear: Clear,
    init: Option<Vec<u8>>,
    init_due: bool,
    /// The append of the init segment runs.
    appending_init: bool,
    /// Since when work of the switch waits for the end of an update.
    waiting: Option<Instant>,
}

/// The remove of the old stream.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Clear {
    #[default]
    No,
    Due,
    Running,
}

/// What the source buffer does now.
#[derive(Debug, PartialEq)]
pub enum Turn<'a> {
    Wait,
    /// [`Wait`](Turn::Wait) for [`UPDATE_LIMIT`]: a failure.
    Stuck,
    /// Remove all that it holds.
    Remove,
    /// Append the init segment of the new stream.
    Init(&'a [u8]),
    /// Append the next queued segment.
    Media,
}

impl Switch {
    /// Another stream from now on: the old media goes, and the init segment of the one before.
    pub fn start(&mut self) {
        *self = Switch { clear: Clear::Due, ..Switch::default() };
    }

    pub fn set_init(&mut self, init: Vec<u8>) {
        self.init = Some(init);
        self.init_due = true;
    }

    /// The init segment goes in again before the media of the new position.
    pub fn seek(&mut self) {
        self.init_due = self.init.is_some();
    }

    /// The old stream is still in the buffer.
    pub fn clearing(&self) -> bool {
        self.clear != Clear::No
    }

    /// The old stream or the init segment is still to be dealt with.
    pub fn pending(&self) -> bool {
        self.clearing() || self.init_due
    }

    pub fn turn(&mut self, updating: bool, now: Instant) -> Turn<'_> {
        if updating {
            if !self.pending() && !self.appending_init {
                return Turn::Wait;
            }
            let since = *self.waiting.get_or_insert(now);
            return if now.duration_since(since) < UPDATE_LIMIT { Turn::Wait } else { Turn::Stuck };
        }
        self.waiting = None;
        self.appending_init = false;
        if self.clear == Clear::Due {
            self.clear = Clear::Running;
            return Turn::Remove;
        }
        self.clear = Clear::No;
        match &self.init {
            Some(init) if self.init_due => {
                self.init_due = false;
                self.appending_init = true;
                Turn::Init(init)
            }
            _ => Turn::Media,
        }
    }
}

// ---------------------------------------------------------------- window messages

pub const WM_SETFOCUS: u32 = 0x0007;
pub const WM_KILLFOCUS: u32 = 0x0008;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_KEYUP: u32 = 0x0101;
pub const WM_SYSKEYDOWN: u32 = 0x0104;
pub const WM_SYSKEYUP: u32 = 0x0105;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_RBUTTONDOWN: u32 = 0x0204;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_MBUTTONDOWN: u32 = 0x0207;
pub const WM_MBUTTONUP: u32 = 0x0208;
pub const WM_MOUSEWHEEL: u32 = 0x020A;
pub const WM_MOUSELEAVE: u32 = 0x02A3;

/// One window message of the player window, with the modifier keys at that time.
#[derive(Clone, Copy, Debug)]
pub struct Msg {
    pub msg: u32,
    pub wparam: usize,
    pub lparam: isize,
    pub modifiers: Modifiers,
}

/// The egui key of a Windows virtual key code.
pub fn key(vk: usize) -> Option<Key> {
    Some(match vk {
        0x08 => Key::Backspace,
        0x09 => Key::Tab,
        0x0D => Key::Enter,
        0x1B => Key::Escape,
        0x20 => Key::Space,
        0x21 => Key::PageUp,
        0x22 => Key::PageDown,
        0x23 => Key::End,
        0x24 => Key::Home,
        0x25 => Key::ArrowLeft,
        0x26 => Key::ArrowUp,
        0x27 => Key::ArrowRight,
        0x28 => Key::ArrowDown,
        0x41..=0x5A => return Key::from_name(&char::from(vk as u8).to_string()),
        0x79 => Key::F10,
        _ => return None,
    })
}

/// The egui event of a window message. `ppp`: pixels per point. `at`: the last pointer
/// position (a wheel message has screen coordinates, so it does not give one).
pub fn event(m: Msg, ppp: f32) -> Option<Event> {
    let Msg { msg, wparam, lparam, modifiers } = m;
    // Signed: the pointer can be left of or above the client area while a button is down.
    let pos = || Pos2::new((lparam as u32 & 0xFFFF) as u16 as i16 as f32 / ppp, (lparam as u32 >> 16) as u16 as i16 as f32 / ppp);
    let button = |button, pressed| Event::PointerButton { pos: pos(), button, pressed, modifiers };
    Some(match msg {
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => Event::Key {
            key: key(wparam)?,
            physical_key: None,
            pressed: matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN),
            repeat: false,
            modifiers,
        },
        WM_MOUSEMOVE => Event::PointerMoved(pos()),
        WM_LBUTTONDOWN => button(PointerButton::Primary, true),
        WM_LBUTTONUP => button(PointerButton::Primary, false),
        WM_RBUTTONDOWN => button(PointerButton::Secondary, true),
        WM_RBUTTONUP => button(PointerButton::Secondary, false),
        WM_MBUTTONDOWN => button(PointerButton::Middle, true),
        WM_MBUTTONUP => button(PointerButton::Middle, false),
        WM_MOUSEWHEEL => Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: egui::vec2(0.0, f32::from((wparam >> 16) as u16 as i16) / 120.0),
            phase: TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers,
        },
        WM_MOUSELEAVE => Event::PointerGone,
        WM_SETFOCUS => Event::WindowFocused(true),
        WM_KILLFOCUS => Event::WindowFocused(false),
        _ => return None,
    })
}

/// The least client area of the player window, in logical pixels.
const MIN_CLIENT: (u32, u32) = (640, 360);

/// [`MIN_CLIENT`] in the pixels of a window at `dpi`.
pub fn min_client(dpi: u32) -> (i32, i32) {
    let px = |v: u32| (v * dpi.max(96) / 96) as i32;
    (px(MIN_CLIENT.0), px(MIN_CLIENT.1))
}

/// The window rectangle `[left, top, right, bottom]` inside `work`: moved, and shrunk only
/// when it is larger than `work`.
pub fn fit_into(window: [i32; 4], work: [i32; 4]) -> [i32; 4] {
    let axis = |from: i32, to: i32, low: i32, high: i32| {
        let len = (to - from).min(high - low);
        let from = from.clamp(low, high - len);
        (from, from + len)
    };
    let (left, right) = axis(window[0], window[2], work[0], work[2]);
    let (top, bottom) = axis(window[1], window[3], work[1], work[3]);
    [left, top, right, bottom]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_stays_in_the_work_area() {
        // 1920x1080 at 125 %, a taskbar of 60 px.
        let work = [0, 0, 1920, 1020];
        // The lower edge is off the screen: moved up, the size stays.
        assert_eq!(fit_into([130, 130, 1746, 1069], work), [130, 81, 1746, 1020]);
        assert_eq!(fit_into([100, 50, 900, 600], work), [100, 50, 900, 600]);
        // Larger than the work area: shrunk to it.
        assert_eq!(fit_into([-8, -8, 1928, 1048], work), work);
        // A second monitor left of the first one.
        assert_eq!(fit_into([-2000, 900, -1200, 1500], [-1920, 0, 0, 1040]), [-1920, 440, -1120, 1040]);
    }

    #[test]
    fn minimum_size_follows_the_dpi() {
        assert_eq!(min_client(96), (640, 360));
        assert_eq!(min_client(120), (800, 450));
        // `GetDpiForWindow` gives 0 for a window that is gone.
        assert_eq!(min_client(0), (640, 360));
    }

    fn msg(msg: u32, wparam: usize, lparam: isize) -> Msg {
        Msg { msg, wparam, lparam, modifiers: Modifiers::NONE }
    }

    #[test]
    fn keys_of_the_player_shortcuts() {
        for (vk, k) in [(0x20, Key::Space), (0x4B, Key::K), (0x25, Key::ArrowLeft), (0x28, Key::ArrowDown), (0x41, Key::A), (0x43, Key::C), (0x53, Key::S), (0x0D, Key::Enter), (0x1B, Key::Escape)] {
            assert_eq!(key(vk), Some(k), "{vk:#x}");
        }
        assert_eq!(key(0x5B), None);
        assert!(matches!(event(msg(WM_KEYDOWN, 0x4D, 0), 1.0), Some(Event::Key { key: Key::M, pressed: true, .. })));
        assert!(matches!(event(msg(WM_KEYUP, 0x4D, 0), 1.0), Some(Event::Key { pressed: false, .. })));
    }

    #[test]
    fn pointer_in_points() {
        // x 300, y 150 pixels at 150 %.
        let l = (150 << 16) | 300;
        assert_eq!(event(msg(WM_MOUSEMOVE, 0, l), 1.5), Some(Event::PointerMoved(Pos2::new(200.0, 100.0))));
        // Left of and above the client area: negative.
        let l = ((0xFFF6_u32 << 16) | 0xFFFB) as isize;
        assert_eq!(event(msg(WM_MOUSEMOVE, 0, l), 1.0), Some(Event::PointerMoved(Pos2::new(-5.0, -10.0))));
        let wheel = event(msg(WM_MOUSEWHEEL, (0xFF88_usize) << 16, 0), 1.0);
        assert!(matches!(wheel, Some(Event::MouseWheel { delta, .. }) if delta.y == -1.0), "{wheel:?}");
        assert_eq!(event(msg(0x0400, 0, 0), 1.0), None);
    }

    #[test]
    fn ops_need_a_picture() {
        let s: Shared = Rc::new(RefCell::new(State { duration: 100.0, speed: 1.0, tracks: AUDIO_NAMES.map(String::from).to_vec(), ..State::default() }));
        let mut r = Remote(s.clone());
        r.pause(true);
        r.seek(10.0);
        r.set_audio_track(1);
        assert_eq!((r.position(), r.is_paused(), r.audio_track()), (None, false, 0));
        assert!(s.borrow().ops.is_empty());
        s.borrow_mut().picture = Some((1920, 860));
        r.seek(500.0);
        r.pause(true);
        r.set_audio_track(1);
        r.set_audio_track(1);
        r.set_speed(1.5);
        r.set_volume(2.0);
        assert_eq!(s.borrow().ops, [Op::Seek(99.0), Op::Pause(true), Op::Audio(1), Op::Speed(1.5), Op::Volume(1.0)]);
        assert_eq!((r.position(), r.is_paused(), r.audio_track(), r.speed()), (Some(99.0), true, 1, 1.5));
    }

    #[test]
    fn switch_waits_for_the_update_under_way() {
        let mut s = Switch::default();
        let now = Instant::now();
        assert_eq!(s.turn(false, now), Turn::Media);
        s.start();
        assert_eq!(s.turn(true, now), Turn::Wait);
        assert!(s.clearing());
        assert_eq!(s.turn(false, now), Turn::Remove);
        s.set_init(vec![1]);
        // The remove runs: the old stream is still there.
        assert_eq!(s.turn(true, now), Turn::Wait);
        assert!(s.clearing());
        assert_eq!(s.turn(false, now), Turn::Init(&[1]));
        assert!(!s.clearing());
        assert_eq!(s.turn(false, now), Turn::Media);
    }

    #[test]
    fn init_stays_over_seeks_after_a_paused_switch() {
        let mut s = Switch::default();
        let now = Instant::now();
        s.start();
        s.set_init(vec![2]);
        s.seek();
        s.seek();
        assert_eq!(s.turn(false, now), Turn::Remove);
        assert_eq!(s.turn(false, now), Turn::Init(&[2]));
        // A seek aborts the append of the init segment: it goes in again, each time.
        s.seek();
        assert_eq!(s.turn(false, now), Turn::Init(&[2]));
        s.seek();
        assert_eq!(s.turn(false, now), Turn::Init(&[2]));
        assert_eq!(s.turn(false, now), Turn::Media);
        // The next switch drops it.
        s.start();
        s.seek();
        assert_eq!(s.turn(false, now), Turn::Remove);
        assert_eq!(s.turn(false, now), Turn::Media);
    }

    #[test]
    fn switch_fails_when_the_update_does_not_end() {
        let mut s = Switch::default();
        let t = Instant::now();
        let late = t + UPDATE_LIMIT;
        // A plain append has no limit here.
        assert_eq!(s.turn(true, t), Turn::Wait);
        assert_eq!(s.turn(true, late), Turn::Wait);
        s.start();
        assert_eq!(s.turn(true, t), Turn::Wait);
        assert_eq!(s.turn(true, late), Turn::Stuck);
        // An update that ended starts the time again.
        assert_eq!(s.turn(false, late), Turn::Remove);
        assert_eq!(s.turn(true, late), Turn::Wait);
        // The append of the init segment has the limit too.
        s.set_init(vec![3]);
        assert_eq!(s.turn(false, late), Turn::Init(&[3]));
        assert_eq!(s.turn(true, late), Turn::Wait);
        assert_eq!(s.turn(true, late + UPDATE_LIMIT), Turn::Stuck);
    }

    #[test]
    fn fake_subtitles_parse() {
        let t = crate::subs::parse(&fake_vtt(SUB_LANGS[0].1, 61.0)).unwrap();
        assert_eq!(t.cues().len(), 16);
        assert_eq!(t.at(9.0).len(), 1);
        assert!(t.at(11.5).is_empty());
    }
}
