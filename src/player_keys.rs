//! The keys of the playback screen (REQ-PLAY-070, 072 to 076, Y-HOTKEYS): one table for all
//! services, and what each key does. `docs/usage.md` section 6.1 lists the same keys (test).
//! The keys of the episode panel, the countdown and the prompt are in `player_next.rs`, the
//! keys inside an open menu in `player_menu.rs`.

use crate::atempo;
use crate::player_menu::MenuKind;
use crate::theme::player::{FONT_SPEED_NOTE, NOTICE_BG, RADIUS_NOTICE, SPEED_NOTE_PAD};
use crate::ui::Player;
use eframe::egui::{self, Color32, FontId, Key, Modifiers, Rect};
use std::time::{Duration, Instant};

/// Seek step in seconds of `J`, `L`, the left and right keys and the 10 s buttons of the control
/// bar (REQ-PLAY-021, REQ-UX-021).
pub(crate) const SEEK_STEP: f64 = 10.0;
/// Volume step of the up and down keys, in percent.
const VOLUME_STEP: i32 = 10;
/// The new speed shows in the middle of the video for this long (REQ-PLAY-074).
const SPEED_NOTE_FOR: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Act {
    Pause,
    Volume(i32),
    Mute,
    Fullscreen,
    /// Seek by seconds.
    Skip(f64),
    /// Seek to this many tenths of the title.
    Tenth(u8),
    End,
    /// The next (true) or previous frame, while paused.
    Frame(bool),
    /// One speed step faster (true) or slower.
    Speed(bool),
    /// The next (true) or previous video, YouTube only.
    Video(bool),
    Subs,
    Panel,
    SpeedMenu,
    QualityMenu,
    Escape,
    Enter,
    Quit,
    /// `Backspace`: back, YouTube only (REQ-YT-121).
    Back,
}

impl Act {
    /// Moves the playing position or picks another video: not while a menu is open.
    fn moves(self) -> bool {
        matches!(self, Act::Skip(_) | Act::Tenth(_) | Act::End | Act::Frame(_) | Act::Video(_))
    }

    /// Does nothing during an ad (REQ-PLAY-076).
    fn blocked_by_ad(self) -> bool {
        self.moves() || matches!(self, Act::Speed(_) | Act::SpeedMenu | Act::Subs | Act::Panel)
    }
}

pub(crate) struct Bind {
    pub key: Key,
    pub shift: bool,
    pub act: Act,
    /// Name in the log (`via=`).
    pub via: &'static str,
    /// Name in `docs/usage.md`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub label: &'static str,
}

const fn bind(key: Key, act: Act, via: &'static str, label: &'static str) -> Bind {
    Bind { key, shift: false, act, via, label }
}

const fn shift(key: Key, act: Act, via: &'static str, label: &'static str) -> Bind {
    Bind { key, shift: true, act, via, label }
}

/// With Shift first: a plain key also takes the event with Shift (`InputState::consume_key`).
pub(crate) const KEYS: [Bind; 34] = [
    shift(Key::Comma, Act::Speed(false), "<", "`<`"),
    shift(Key::Period, Act::Speed(true), ">", "`>`"),
    shift(Key::N, Act::Video(true), "Shift+N", "`Shift`＋`N`"),
    shift(Key::P, Act::Video(false), "Shift+P", "`Shift`＋`P`"),
    bind(Key::Space, Act::Pause, "space", "空白鍵"),
    bind(Key::K, Act::Pause, "K", "`K`"),
    bind(Key::ArrowUp, Act::Volume(VOLUME_STEP), "up", "上方向鍵"),
    bind(Key::ArrowDown, Act::Volume(-VOLUME_STEP), "down", "下方向鍵"),
    bind(Key::ArrowLeft, Act::Skip(-SEEK_STEP), "left", "左方向鍵"),
    bind(Key::ArrowRight, Act::Skip(SEEK_STEP), "right", "右方向鍵"),
    bind(Key::J, Act::Skip(-SEEK_STEP), "J", "`J`"),
    bind(Key::L, Act::Skip(SEEK_STEP), "L", "`L`"),
    bind(Key::Num0, Act::Tenth(0), "0", "`0`"),
    bind(Key::Num1, Act::Tenth(1), "1", "`1`"),
    bind(Key::Num2, Act::Tenth(2), "2", "`2`"),
    bind(Key::Num3, Act::Tenth(3), "3", "`3`"),
    bind(Key::Num4, Act::Tenth(4), "4", "`4`"),
    bind(Key::Num5, Act::Tenth(5), "5", "`5`"),
    bind(Key::Num6, Act::Tenth(6), "6", "`6`"),
    bind(Key::Num7, Act::Tenth(7), "7", "`7`"),
    bind(Key::Num8, Act::Tenth(8), "8", "`8`"),
    bind(Key::Num9, Act::Tenth(9), "9", "`9`"),
    bind(Key::Home, Act::Tenth(0), "Home", "`Home`"),
    bind(Key::End, Act::End, "End", "`End`"),
    bind(Key::Comma, Act::Frame(false), ",", "`,`"),
    bind(Key::Period, Act::Frame(true), ".", "`.`"),
    bind(Key::M, Act::Mute, "M", "`M`"),
    bind(Key::F, Act::Fullscreen, "F", "`F`"),
    bind(Key::Escape, Act::Escape, "Esc", "`Esc`"),
    bind(Key::C, Act::Subs, "C", "`C`"),
    bind(Key::Q, Act::Quit, "Q", "`Q`"),
    bind(Key::Enter, Act::Enter, "Enter", "Enter"),
    bind(Key::A, Act::Panel, "A", "`A`"),
    bind(Key::S, Act::SpeedMenu, "S", "`S`"),
];
/// Only with a choice of qualities (Y-QUALITY-MENU, REQ-YT-091).
const QUALITY: Bind = bind(Key::H, Act::QualityMenu, "H", "`H`");
/// Only for a YouTube video.
const BACK: Bind = bind(Key::Backspace, Act::Back, "Backspace", "`Backspace`");

/// Take a press of `key` with no modifier, Shift too (`consume_key` ignores an extra Shift).
pub(crate) fn press_plain(ctx: &egui::Context, key: Key) -> bool {
    ctx.input_mut(|i| {
        let n = i.events.len();
        i.events.retain(|e| !matches!(e, egui::Event::Key { key: k, pressed: true, modifiers, .. } if *k == key && !modifiers.any()));
        i.events.len() < n
    })
}

impl Player {
    /// Shortcuts (REQ-PLAY-070 to 076). Keys are consumed before the widgets run, so a focused
    /// slider or button does not act on them a second time. A key shows the control bar, as
    /// a mouse movement does (REQ-UX-022, keyboard only: REQ-UX-051).
    pub(crate) fn keys(&mut self) {
        let pass_start = Instant::now();
        // A text field with the focus keeps its keys; only `Esc` works the player.
        let typing = self.ctx.text_edit_focused();
        let quality = (self.quality_choices().len() >= 2).then_some(&QUALITY);
        let back = self.windowed.then_some(&BACK);
        let hit: Vec<&Bind> = KEYS
            .iter()
            .chain(quality)
            .chain(back)
            .filter(|b| !typing || b.act == Act::Escape)
            .filter(|b| self.ctx.input_mut(|i| i.consume_key(if b.shift { Modifiers::SHIFT } else { Modifiers::NONE }, b.key)))
            .collect();
        if hit.is_empty() {
            return;
        }
        self.last_move = pass_start;
        for b in hit {
            // Panel open: arrows, space and enter only work the panel (`menu_key`).
            if self.menu_key(b.key) {
                continue;
            }
            if self.in_ad() && b.act.blocked_by_ad() {
                eprintln!("[ui] t={:.3} key blocked via={} reason=ad", self.secs(pass_start), b.via);
                continue;
            }
            // A menu or the episode panel is open: the position stays (REQ-PLAY-071). The speed
            // keys work with the speed menu, whose highlight follows.
            let menu = self.menu.as_ref().map(|m| m.kind);
            if b.act.moves() && (menu.is_some() || self.next.as_ref().is_some_and(|n| n.panel_open())) {
                continue;
            }
            if matches!(b.act, Act::Speed(_)) && menu.is_some_and(|k| k != MenuKind::Speed) {
                continue;
            }
            self.key_act(b.act, b.via, pass_start);
        }
    }

    fn key_act(&mut self, act: Act, via: &'static str, pass_start: Instant) {
        match act {
            Act::Pause => self.toggle_pause(via, pass_start),
            Act::Volume(d) => self.step_volume(d, via),
            Act::Mute => self.toggle_mute(via),
            Act::Fullscreen => self.toggle_fullscreen(via),
            Act::Skip(d) => self.step_seek(d, via),
            Act::Tenth(n) => self.seek_part(f64::from(n) / 10.0, via),
            Act::End => self.seek_part(1.0, via),
            Act::Frame(next) => self.step_frame(next),
            Act::Speed(up) => {
                let speed = atempo::step(self.speeds, self.view.speed(), up);
                self.change_speed(speed, via);
            }
            Act::Video(next) => {
                if self.windowed {
                    self.video_step = Some(next);
                }
            }
            Act::Subs => self.toggle_subs(via),
            Act::Panel => self.toggle_panel(via),
            // Playback speed menu (UX-SPEED, REQ-UX-025, 051).
            Act::SpeedMenu => self.open_menu(MenuKind::Speed),
            Act::QualityMenu => self.open_menu(MenuKind::Quality),
            Act::Escape => self.escape_key(),
            Act::Enter => self.enter_key(),
            Act::Quit => self.quit_key(),
            Act::Back => self.close(via),
        }
    }

    /// Seek to `part` (0 to 1) of the title. The end: the engine stops short of it and plays
    /// the rest, so the title ends as usual (REQ-PLAY-022).
    fn seek_part(&mut self, part: f64, via: &str) {
        match self.view.duration().filter(|d| *d > 0.0) {
            Some(d) => self.seek_to(d * part, via),
            None if part == 0.0 => self.seek_to(0.0, via),
            None => eprintln!("[ui] t={:.3} seek ignored via={via} reason=no-duration", self.secs(Instant::now())),
        }
    }

    /// `,` and `.` (REQ-PLAY-073): only while paused. The result comes later (`log_step`).
    fn step_frame(&mut self, next: bool) {
        if !self.view.is_paused() || self.view.ended() {
            return;
        }
        match self.view.step_frame(next) {
            Ok(()) => {
                self.step_dir = next;
                self.kick = true;
            }
            Err(why) => eprintln!("[ui] frame step unavailable reason={why}"),
        }
    }

    /// Once per pass after the tick: the result of a frame step.
    pub(crate) fn log_step(&mut self) {
        let Some(r) = self.view.take_step() else { return };
        let t = self.secs(Instant::now());
        match r {
            Ok(us) => eprintln!("[ui] t={t:.3} frame step dir={} pts={:.1}", if self.step_dir { "next" } else { "prev" }, us as f64 / 1000.0),
            Err(why) => eprintln!("[ui] t={t:.3} frame step unavailable reason={why}"),
        }
    }

    /// Play at `speed` (keys and the speed menu) and show it in the middle of the video. The
    /// open speed menu highlights it. The engine logs `[player] speed=`.
    pub(crate) fn change_speed(&mut self, speed: f64, via: &str) {
        let now = Instant::now();
        eprintln!("[ui] t={:.3} speed pick {} via={via}", self.secs(now), atempo::speed_s(speed));
        self.view.set_speed(speed);
        self.speed_note = Some((speed, now));
        let item = atempo::index_of(self.speeds, speed);
        if let Some(m) = self.menu.as_mut().filter(|m| m.kind == MenuKind::Speed) {
            m.hi = item;
        }
    }

    /// The new speed in the middle of the video. Gives the time until it goes away.
    pub(crate) fn draw_speed_note(&mut self, ui: &egui::Ui, area: Rect, now: Instant) -> Option<Duration> {
        let (speed, at) = self.speed_note?;
        let left = (at + SPEED_NOTE_FOR).saturating_duration_since(now);
        if left.is_zero() {
            self.speed_note = None;
            return None;
        }
        let galley = ui.painter().layout_no_wrap(atempo::label(speed), FontId::proportional(FONT_SPEED_NOTE), Color32::WHITE);
        let rect = Rect::from_center_size(area.center(), galley.size() + SPEED_NOTE_PAD * 2.0);
        ui.painter().rect_filled(rect, RADIUS_NOTICE, NOTICE_BG);
        ui.painter().galley(rect.min + SPEED_NOTE_PAD, galley, Color32::WHITE);
        Some(left)
    }

    /// `Shift`+`N` (true) or `Shift`+`P` on a YouTube video, once: the browse window knows
    /// whether there is such a video and closes this player for it (REQ-PLAY-075).
    pub fn take_video_step(&mut self) -> Option<bool> {
        self.video_step.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// The first column of the first key table of `docs/usage.md` section 6.1 lists exactly the
    /// keys of the table here (`H` too; `Enter` and `Backspace` have their own tables).
    #[test]
    fn usage_lists_the_same_keys() {
        let doc = include_str!("../docs/usage.md");
        let sec = &doc[doc.find("### 6.1 ").unwrap()..doc.find("### 6.2 ").unwrap()];
        let table = &sec[sec.find("| 按鍵 | 動作 |").unwrap()..];
        let mut listed = BTreeSet::new();
        for row in table.lines().skip(2).take_while(|l| l.starts_with('|')) {
            let cell = row.split('|').nth(1).unwrap().trim();
            if cell == "`0`～`9`" {
                listed.extend((0..10).map(|n| format!("`{n}`")));
            } else {
                listed.extend(cell.split('、').map(str::to_string));
            }
        }
        let own: BTreeSet<String> = KEYS.iter().filter(|b| b.act != Act::Enter).chain([&QUALITY]).map(|b| b.label.to_string()).collect();
        assert_eq!(listed, own);
    }

    #[test]
    fn shift_binds_come_first_and_no_key_twice() {
        let first_plain = KEYS.iter().position(|b| !b.shift).unwrap();
        assert!(KEYS[first_plain..].iter().all(|b| !b.shift));
        for (i, a) in KEYS.iter().enumerate() {
            assert!(KEYS[i + 1..].iter().all(|b| (a.key, a.shift) != (b.key, b.shift)), "{}", a.via);
        }
    }
}
