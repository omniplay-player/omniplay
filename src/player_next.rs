//! Next episode: episode panel, next-episode button and countdown, still-watching prompt (UX-NEXT).
//!
//! - The browse window gives the episodes of the playing show in `ui::Config::episodes`
//!   (`None`: a movie, or `play` and the test commands). Only data the `Source` already gave.
//! - The player never changes the title itself (lead decision, UX-NEXT 2). A pick (panel, next
//!   button, `N`, countdown, natural end, "繼續播放" of the prompt) closes the player, but keeps
//!   the window and its fullscreen state (REQ-UX-035, lead decision 88). The browse window then
//!   finishes the engine (`license released`), reads `Player::take_next`, and starts that
//!   episode behind its opaque transition screen (no details page, no episode list).
//! - Countdown (REQ-UX-031): from the end credits position (`creditsOffset`) of the episode,
//!   `COUNTDOWN` long; it does not run while paused. No next episode: no countdown; at the end
//!   the player closes to the details page (`ui::end_step`, REQ-BRW-022). No credits position (or one after the end): no countdown; the
//!   next episode follows the natural end of this one (REQ-UX-035, `next_at_end`). "觀看片尾"
//!   keeps this episode to its end, and it stays there.
//! - Still watching (REQ-UX-033): `Episodes::unattended` counts the episodes before this one
//!   that played to the countdown end with no key or mouse input. When this episode also had
//!   none and makes it `ASK_AFTER`, the prompt shows instead of the countdown, and the video
//!   pauses. Any key or mouse input sets the count to 0.
//! - Neutral look only (REQ-UX-050): text, the greys of the menus, `ACCENT`.
//! - Keys (REQ-UX-051): `E` panel, `N` next episode; countdown: `Enter` next, `W` watch the
//!   credits; prompt: arrows, `Enter`, `Esc` (back). Taken before `Player::keys`.

use crate::player_bar::bar_rect;
use crate::theme::player::ACCENT;
use crate::theme::player_next::{
    BUTTON_BG, BUTTON_HOVER, COUNTDOWN_GAP, COUNTDOWN_H, COUNTDOWN_NEXT_W, COUNTDOWN_WATCH_W, DIM, FONT_EPISODE, FONT_FLAT_BUTTON, FONT_HINT, FONT_PANEL_HEAD, FONT_PANEL_NOTE, FONT_PROMPT_TEXT, FONT_PROMPT_TITLE, FONT_RUNTIME, HINT_GAP, LINE, PANEL_BG, PANEL_HEAD, PANEL_ITEM, PANEL_PAD, PROMPT_BG, PROMPT_BUTTON_H, PROMPT_BUTTON_W, PROMPT_SIZE, RADIUS_BUTTON, RADIUS_COUNTDOWN_FILL, RADIUS_ITEM, RADIUS_PANEL, RADIUS_PROMPT,
};
use crate::ui::Player;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Id, Key, Modifiers, Order, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::time::{Duration, Instant};

/// Countdown to the next episode (`docs/qa/R-UXDATA-obs.md` B2: about 5 s).
pub const COUNTDOWN: Duration = Duration::from_secs(5);
/// Episodes in a row with no input before the prompt (REQ-UX-033).
pub const ASK_AFTER: u32 = 3;
/// Repaint interval while the countdown runs (the fill and the seconds).
const TICK: Duration = Duration::from_millis(100);

/// One episode in the panel.
#[derive(Clone, Debug, PartialEq)]
pub struct EpisodeItem {
    pub number: u32,
    pub title: String,
    pub runtime_s: Option<u32>,
    /// Not playable yet (REQ-UX-071): the text where the length is (the service's, or 即將上線).
    /// None: it can be played.
    pub unreleased: Option<String>,
}

/// The episodes of the playing show (`ui::Config::episodes`).
#[derive(Clone, Debug, PartialEq)]
pub struct Episodes {
    /// Name of the season of `list` ("第 1 季").
    pub season: String,
    /// The episodes of that season, in order.
    pub list: Vec<EpisodeItem>,
    /// Index of the playing episode in `list`.
    pub current: usize,
    /// Name of the next season, when there is one: after the last episode of `list`, the next
    /// episode is its first one.
    pub next_season: Option<String>,
    /// End credits position of the playing episode, seconds (`creditsOffset`).
    pub credits_s: Option<u32>,
    /// The credits position read after the play started, when `credits_s` was not known
    /// (`LateCredits`, lead decision 166). Taken into `credits_s` by `watch_credits`.
    pub late_credits: LateCredits,
    /// Episodes before this one that played to the countdown end with no input (REQ-UX-033).
    pub unattended: u32,
}

/// A credits position that a worker thread fills in while the episode plays (lead decision 166:
/// the GraphQL episode list has no `creditsOffset`). Clones share the value. Two are always equal
/// (the value is not part of what `Episodes` compares).
#[derive(Clone, Debug, Default)]
pub struct LateCredits(std::sync::Arc<std::sync::Mutex<Option<u32>>>);

impl PartialEq for LateCredits {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl LateCredits {
    pub fn set(&self, s: u32) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
    }
    pub fn get(&self) -> Option<u32> {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Episodes {
    /// The episode after the playing one, if any. An unreleased one is no next episode: the
    /// playing one is the last (REQ-UX-071).
    pub fn next(&self) -> Option<NextPick> {
        if self.current + 1 < self.list.len() {
            self.list[self.current + 1].unreleased.is_none().then_some(NextPick::Episode(self.current + 1))
        } else {
            self.next_season.as_ref().map(|_| NextPick::NextSeason)
        }
    }
}

/// What to play after this player closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NextPick {
    /// Episode index in `Episodes::list`.
    Episode(usize),
    /// The first episode of the next season.
    NextSeason,
}

/// `Player::take_next`: the episode to play, and the count for its `Episodes::unattended`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NextPlay {
    pub pick: NextPick,
    pub unattended: u32,
    /// The user picked the episode in the episode panel (`Act::Pick`). False for the countdown
    /// end, "下一集", `N`, the natural end and "繼續播放". A panel pick starts without the
    /// seamless start (REQ-UX-036).
    pub picked: bool,
}

// ---- tracks of the next episode (REQ-PLAY-063) ---------------------------------------------
//
// A move to the next episode (countdown end, "下一集", `N`, the episode panel) carries the
// choice of this episode: the audio language and kind, the subtitle language and kind or
// "off". Never a list index (lead decision 1 of PLAY-NEXT-AUDIO). A play started on the
// details page carries nothing.

/// Kind of an audio track: regular, or audio description.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioKind {
    Regular,
    Described,
}

/// Kind of a subtitle track: regular, for the deaf and hard of hearing, or generated by speech
/// recognition (YouTube `kind: asr`, REQ-PLAY-125 (b)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubKind {
    Regular,
    Sdh,
    Auto,
}

impl SubKind {
    /// The kind in the `[ui] subtitles: default` log line.
    pub fn name(self) -> &'static str {
        match self {
            SubKind::Regular => "regular",
            SubKind::Sdh => "sdh",
            SubKind::Auto => "auto",
        }
    }
}

/// One audio track: its language code and kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioPick {
    pub lang: String,
    pub kind: AudioKind,
}

/// The subtitle setting: off, or one regular (not forced) track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubPick {
    /// The user turned the subtitles off (REQ-YT-212 (c1)).
    Off,
    On { lang: String, kind: SubKind },
    /// Off, but not by the user: no track for the wanted code `want` (REQ-YT-212 (c2)). The next
    /// video looks for `want` again.
    Missing { want: String },
}

impl SubPick {
    /// The language code the next video looks for with the default rule. None: off by the user.
    pub fn want(&self) -> Option<&str> {
        match self {
            SubPick::Off => None,
            SubPick::On { lang, .. } => Some(lang),
            SubPick::Missing { want } => Some(want),
        }
    }
}

/// What the episode before carries to the next one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Carry {
    /// None: the language of the playing track is not known (the default rule then).
    pub audio: Option<AudioPick>,
    pub subs: SubPick,
}

/// The carried choice after the audio step (`browse`), for the player: it picks the subtitle
/// track once its list is known and logs the `next tracks` line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NextTracks {
    /// Language of the audio track the engine starts with.
    pub audio: String,
    pub audio_match: bool,
    pub subs: SubPick,
}

fn same_lang(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// The audio track of the next episode: the track with the language and kind of `prev`, else
/// the default track `default` (index into `tracks`). Of several such tracks (formats) the
/// default one when it is one of them, else the first. Returns the index and whether it
/// matched `prev`.
pub fn pick_audio(prev: Option<&AudioPick>, tracks: &[AudioPick], default: usize) -> (usize, bool) {
    let Some(p) = prev else { return (default, false) };
    let ok = |t: &AudioPick| t.kind == p.kind && same_lang(&t.lang, &p.lang);
    if tracks.get(default).is_some_and(ok) {
        return (default, true);
    }
    match tracks.iter().position(ok) {
        Some(i) => (i, true),
        None => (default, false),
    }
}

/// The subtitle track of the next episode among the regular tracks `tracks` (forced tracks
/// are not in it; REQ-PLAY-051 shows them while subtitles are off): off by the user stays off; the
/// track with the language and kind of `prev`; else `default`, the result of the default rule
/// (REQ-PLAY-052; None: off). The carried choice wins over `--sub-lang`. Returns the index and
/// whether it matched `prev`.
pub fn pick_sub(prev: &SubPick, tracks: &[(String, SubKind)], default: Option<usize>) -> (Option<usize>, bool) {
    match prev {
        SubPick::Off => (None, true),
        SubPick::On { lang, kind } => match tracks.iter().position(|(l, k)| k == kind && same_lang(l, lang)) {
            Some(i) => (Some(i), true),
            None => (default, false),
        },
        SubPick::Missing { .. } => (default, false),
    }
}

/// The default subtitle track for the language `want` (REQ-PLAY-125 (c), REQ-PLAY-052). `tracks`:
/// the non-forced tracks in menu order. Language codes compare without case; the last match in
/// menu order wins, so a `--subs` file is preferred. The steps:
/// 1. a regular track with the code `want`;
/// 2. when `want` is Traditional Chinese (`subs_twterms::eligible`): a regular track of another
///    Traditional Chinese code;
/// 3. an automatic track with the code of step 1, then one with the code of step 2;
/// 4. none: off.
///
/// Returns the index in `tracks` (None for step 4) and the step (1 to 4).
pub fn pick_default(want: &str, tracks: &[(String, SubKind)]) -> (Option<usize>, u8) {
    let last = |f: &dyn Fn(&str, SubKind) -> bool| tracks.iter().rposition(|(l, k)| f(l.as_str(), *k));
    if let Some(i) = last(&|l, k| k == SubKind::Regular && same_lang(l, want)) {
        return (Some(i), 1);
    }
    let traditional = crate::subs_twterms::eligible(want);
    if traditional && let Some(i) = last(&|l, k| k == SubKind::Regular && crate::subs_twterms::eligible(l)) {
        return (Some(i), 2);
    }
    if let Some(i) = last(&|l, k| k == SubKind::Auto && same_lang(l, want)) {
        return (Some(i), 3);
    }
    if traditional && let Some(i) = last(&|l, k| k == SubKind::Auto && crate::subs_twterms::eligible(l)) {
        return (Some(i), 3);
    }
    (None, 4)
}

/// The log line of REQ-PLAY-063: `next tracks audio=<lang> audio_match=<yes|no>
/// subs=<lang|off> subs_match=<yes|no>`.
pub fn tracks_line(t: &NextTracks, subs: Option<&str>, subs_match: bool) -> String {
    let yn = |b: bool| if b { "yes" } else { "no" };
    format!("next tracks audio={} audio_match={} subs={} subs_match={}", t.audio, yn(t.audio_match), subs.unwrap_or("off"), yn(subs_match))
}

/// The count for the next episode: 0 after input in this one, else one more.
pub fn unattended_after(before: u32, touched: bool) -> u32 {
    if touched { 0 } else { before + 1 }
}

/// At the credits position: ask (REQ-UX-033) instead of the countdown.
pub fn ask_now(before: u32, touched: bool) -> bool {
    !touched && unattended_after(before, touched) >= ASK_AFTER
}

/// Time left of the countdown after `dt`. It stops while the video is paused and while the
/// episode panel is open (review N1: the panel hides the countdown), and goes on from there.
fn countdown_left(left: Duration, dt: Duration, paused: bool, panel_open: bool) -> Duration {
    if paused || panel_open { left } else { left.saturating_sub(dt) }
}

/// At the end of the streams with no countdown running: play the next episode (REQ-UX-035).
/// Only when the credits position was not reached ("觀看片尾" keeps the last frame).
fn next_at_end(ended: bool, counting: bool, credits_seen: bool) -> bool {
    ended && !counting && !credits_seen
}

/// The pick to play after the player closed as `closed`. Only a close by `play_pick` ("next")
/// plays it: a key that closed the player later in the same pass (`Esc`, `Q`) wins (review N6).
fn pick_after(closed: Option<&str>, pick: Option<NextPlay>) -> Option<NextPlay> {
    pick.filter(|_| closed == Some("next"))
}

/// The countdown: time left, and the last time it advanced (it does not advance while paused).
#[derive(Clone, Copy, Debug)]
struct Countdown {
    left: Duration,
    at: Instant,
}

/// Next-episode state of one player.
pub(crate) struct NextState {
    eps: Episodes,
    /// Panel open, with the highlighted episode; the highlight moved by a key (scroll to it).
    panel: Option<(usize, bool)>,
    countdown: Option<Countdown>,
    /// The credits position was reached (countdown or prompt shown once; "觀看片尾" keeps it).
    credits_seen: bool,
    /// The still-watching prompt, with the highlighted button (0 繼續播放, 1 返回).
    asking: Option<usize>,
    /// A key or mouse input was seen in this player.
    touched: bool,
    pick: Option<NextPlay>,
}

impl NextState {
    pub(crate) fn new(eps: Episodes) -> Self {
        NextState { eps, panel: None, countdown: None, credits_seen: false, asking: None, touched: false, pick: None }
    }

    /// The panel, the countdown or the prompt is open: it takes `Enter` and covers the bottom
    /// right corner (`player_skip` hides its button then).
    pub(crate) fn overlay_open(&self) -> bool {
        self.panel.is_some() || self.countdown.is_some() || self.asking.is_some()
    }

    /// The episode panel or the prompt is open: the seek keys do nothing (REQ-PLAY-071).
    pub(crate) fn panel_open(&self) -> bool {
        self.panel.is_some() || self.asking.is_some()
    }

    /// There is an episode after the playing one (`ui::end_step`: the last episode closes at
    /// the end).
    pub(crate) fn has_next(&self) -> bool {
        self.eps.next().is_some()
    }
}

/// Button pressed in this pass, from the bar, the panel, the countdown or the prompt.
enum Act {
    Toggle,
    Pick(usize, &'static str),
    Next(&'static str),
    WatchCredits(&'static str),
    Answer(usize, &'static str),
}

impl Player {
    /// The audio and subtitle choice of this player, carried to the next episode
    /// (REQ-PLAY-063). `langs`: language codes of the engine's audio tracks, in its order.
    /// Every track counts as regular: no source gives an audio description or SDH track as a
    /// track of its own (`nfsource` leaves out ASSISTIVE, `hls::select` keeps one per language).
    pub fn carry(&self, langs: &[String]) -> Carry {
        let audio = langs.get(self.view.audio_track()).map(|l| AudioPick { lang: l.clone(), kind: AudioKind::Regular });
        let subs = match self.sel {
            Some(i) => SubPick::On { lang: self.subs[i].lang.clone(), kind: self.subs[i].kind },
            None if self.sub_off => SubPick::Off,
            None => SubPick::Missing { want: self.sub_lang.clone() },
        };
        Carry { audio, subs }
    }

    /// The episode to play after the player closed (browse window).
    pub fn take_next(&mut self) -> Option<NextPlay> {
        let pick = self.next.as_mut().and_then(|n| n.pick.take());
        pick_after(self.closed, pick)
    }

    /// Once per pass, after the script and before `keys`: note input, take the keys of the
    /// panel, the countdown and the prompt, and run the countdown.
    pub(crate) fn next_pass(&mut self, now: Instant) {
        let Some(n) = &self.next else { return };
        if !n.touched && self.ctx.input(|i| i.events.iter().any(is_input)) {
            eprintln!("[ui] t={:.3} next: input seen (unattended count {} -> 0)", self.secs(now), n.eps.unattended);
            if let Some(n) = &mut self.next {
                n.touched = true;
            }
        }
        // The audio or subtitle menu opened over the panel: close the panel.
        if self.menu.is_some() && self.next.as_ref().is_some_and(|n| n.panel.is_some()) {
            self.next_act(Act::Toggle, "menu");
        }
        self.next_keys();
        self.watch_credits(now);
        let busy = self.next.as_ref().is_some_and(|n| n.panel.is_some() || n.asking.is_some());
        if busy {
            // Keep the control bar shown (fullscreen) while the panel or the prompt is open.
            self.last_move = now;
        }
    }

    fn next_keys(&mut self) {
        let Some(n) = &self.next else { return };
        let (panel, asking, counting, len) = (n.panel, n.asking, n.countdown.is_some(), n.eps.list.len());
        let ctx = self.ctx.clone();
        let press = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let mut acts = Vec::new();
        if let Some(hi) = asking {
            if press(Key::ArrowLeft) | press(Key::ArrowUp) {
                acts.push(Act::Answer(0, ""));
            }
            if press(Key::ArrowRight) | press(Key::ArrowDown) {
                acts.push(Act::Answer(1, ""));
            }
            if press(Key::Enter) | press(Key::Space) {
                acts.push(Act::Answer(hi, "key"));
            }
            if press(Key::Escape) {
                acts.push(Act::Answer(1, "Esc"));
            }
        } else {
            if let Some((hi, _)) = panel {
                let mut hi2 = hi;
                if press(Key::ArrowUp) {
                    hi2 = hi2.saturating_sub(1);
                }
                if press(Key::ArrowDown) {
                    hi2 = (hi2 + 1).min(len.saturating_sub(1));
                }
                if hi2 != hi
                    && let Some(p) = self.next.as_mut().and_then(|n| n.panel.as_mut())
                {
                    *p = (hi2, true);
                }
                if press(Key::Enter) {
                    acts.push(Act::Pick(hi2, "panel-key"));
                } else if press(Key::Escape) {
                    acts.push(Act::Toggle);
                }
            } else if counting {
                if press(Key::Enter) {
                    acts.push(Act::Next("countdown-key"));
                }
                if press(Key::W) {
                    acts.push(Act::WatchCredits("W"));
                }
            }
            if press(Key::E) {
                acts.push(Act::Toggle);
            }
            // `Shift`+`N` is the next video of YouTube only (REQ-PLAY-075).
            if crate::player_keys::press_plain(&ctx, Key::N) {
                acts.push(Act::Next("N"));
            }
        }
        for a in acts {
            self.next_act(a, "key");
        }
    }

    /// The countdown and the prompt at the credits position.
    fn watch_credits(&mut self, now: Instant) {
        let pos = self.view.position();
        let (paused, ended) = (self.view.is_paused(), self.view.ended());
        let secs = self.secs(now);
        let Some(n) = &mut self.next else { return };
        if n.eps.credits_s.is_none()
            && let Some(c) = n.eps.late_credits.get()
        {
            n.eps.credits_s = Some(c);
            eprintln!("[ui] t={secs:.3} next: credits position {c} s from the late read");
        }
        if n.eps.next().is_none() || n.pick.is_some() || n.asking.is_some() {
            return;
        }
        if next_at_end(ended, n.countdown.is_some(), n.credits_seen) {
            // No credits position, or one after the end: on at the natural end (REQ-UX-035).
            n.credits_seen = true;
            let pos = pos.unwrap_or(0.0);
            if ask_now(n.eps.unattended, n.touched) {
                n.asking = Some(0);
                let count = unattended_after(n.eps.unattended, n.touched);
                eprintln!("[ui] t={secs:.3} next: still watching? asked at the end pos={pos:.3} unattended={count} (the next episode waits)");
            } else {
                eprintln!("[ui] t={secs:.3} next: ended with no countdown pos={pos:.3} credits={:?}", n.eps.credits_s);
                self.next_act(Act::Next("ended"), "end");
            }
            return;
        }
        let (Some(credits), Some(pos)) = (n.eps.credits_s, pos) else { return };
        let credits = f64::from(credits);
        if let Some(c) = &mut n.countdown {
            if pos < credits {
                // Seeked back before the credits: the countdown starts again there.
                eprintln!("[ui] t={secs:.3} next: countdown cancelled via=seek pos={pos:.3}");
                n.countdown = None;
                n.credits_seen = false;
                return;
            }
            c.left = countdown_left(c.left, now - c.at, paused, n.panel.is_some());
            c.at = now;
            if c.left.is_zero() || ended {
                self.next_act(Act::Next(if ended { "countdown-ended" } else { "countdown" }), "countdown");
            }
            return;
        }
        if n.credits_seen {
            if pos < credits - 0.5 {
                n.credits_seen = false;
            }
            return;
        }
        if pos < credits {
            return;
        }
        n.credits_seen = true;
        if ask_now(n.eps.unattended, n.touched) {
            n.asking = Some(0);
            let count = unattended_after(n.eps.unattended, n.touched);
            eprintln!("[ui] t={secs:.3} next: still watching? asked pos={pos:.3} credits={credits:.0} unattended={count} (paused; the next episode waits)");
            self.view.pause(true);
        } else {
            n.countdown = Some(Countdown { left: COUNTDOWN, at: now });
            eprintln!("[ui] t={secs:.3} next: countdown start pos={pos:.3} credits={credits:.0} secs={}", COUNTDOWN.as_secs());
        }
    }

    /// Run one button or key action.
    fn next_act(&mut self, a: Act, src: &str) {
        let secs = self.secs(Instant::now());
        let Some(n) = &mut self.next else { return };
        match a {
            Act::Toggle => match n.panel.take() {
                Some(_) => eprintln!("[ui] t={secs:.3} next: panel closed via={src}"),
                None => {
                    n.panel = Some((n.eps.current, true));
                    let names: Vec<String> = n.eps.list.iter().map(|e| e.number.to_string()).collect();
                    eprintln!("[ui] t={secs:.3} next: panel open via={src} season={} episodes={} current={}", n.eps.season, names.join(","), n.eps.current + 1);
                    self.menu = None;
                }
            },
            Act::Pick(i, via) => {
                if i == n.eps.current {
                    eprintln!("[ui] t={secs:.3} next: panel pick episode={} via={via} (playing; panel closed)", i + 1);
                    n.panel = None;
                } else if n.eps.list.get(i).is_some_and(|e| e.unreleased.is_some()) {
                    eprintln!("[ui] t={secs:.3} next: panel pick episode={} via={via} (not out yet; no change)", i + 1);
                } else if i < n.eps.list.len() {
                    self.play_pick(NextPick::Episode(i), via, true);
                }
            }
            Act::Next(via) => {
                if let Some(p) = n.eps.next() {
                    self.play_pick(p, via, false);
                }
            }
            Act::WatchCredits(via) => {
                if n.countdown.take().is_some() {
                    eprintln!("[ui] t={secs:.3} next: countdown cancelled via={via} (watch the credits)");
                }
            }
            Act::Answer(i, "") => {
                n.asking = Some(i);
            }
            Act::Answer(0, via) => {
                eprintln!("[ui] t={secs:.3} next: still watching answer=continue via={via}");
                n.touched = true;
                if let Some(p) = n.eps.next() {
                    self.play_pick(p, "still-watching", false);
                }
            }
            Act::Answer(_, via) => {
                eprintln!("[ui] t={secs:.3} next: still watching answer=back via={via}");
                n.asking = None;
                self.close("still-watching");
            }
        }
    }

    /// Close the player; the browse window plays `p`.
    fn play_pick(&mut self, p: NextPick, via: &'static str, picked: bool) {
        let secs = self.secs(Instant::now());
        let Some(n) = &mut self.next else { return };
        // Only the countdown end and the natural end are plays with no input; every other way
        // is a user action.
        let touched = n.touched || !matches!(via, "countdown" | "countdown-ended" | "ended");
        let unattended = unattended_after(n.eps.unattended, touched);
        let what = match p {
            NextPick::Episode(i) => format!("episode={}", n.eps.list[i].number),
            NextPick::NextSeason => format!("season={} episode=1", n.eps.next_season.as_deref().unwrap_or("")),
        };
        eprintln!("[ui] t={secs:.3} next: play {what} via={via} unattended={unattended}");
        n.pick = Some(NextPlay { pick: p, unattended, picked });
        n.panel = None;
        n.countdown = None;
        n.asking = None;
        // Not `close`: the window keeps its fullscreen state for the transition (REQ-UX-035).
        eprintln!("[ui] t={secs:.3} back via=next fullscreen={} (kept)", self.fullscreen);
        self.closed = Some("next");
    }

    /// Which control bar buttons this play has: "下一集" (a next episode exists) and "選集"
    /// (an episode list exists). Both false for a movie (`player_bar` leaves them out).
    pub(crate) fn next_slots(&self) -> (bool, bool) {
        self.next.as_ref().map_or((false, false), |n| (n.eps.next().is_some(), true))
    }

    /// A click on the "下一集" (`next`) or "選集" control bar button.
    pub(crate) fn next_click(&mut self, next: bool) {
        let a = if next { Act::Next("button") } else { Act::Toggle };
        self.next_act(a, "button");
    }

    /// Panel, countdown and prompt over the video (after the control bar).
    pub(crate) fn draw_next(&mut self, area: Rect) {
        let Some(n) = &self.next else { return };
        let bar_top = bar_rect(area).top();
        let mut acts = Vec::new();
        if let Some((hi, scroll)) = n.panel {
            let (hi, act) = draw_panel(&self.ctx, &n.eps, hi, scroll, Pos2::new(area.right() - 16.0, bar_top - 8.0), area.height() * 0.6);
            if let Some(p) = self.next.as_mut().and_then(|n| n.panel.as_mut()) {
                *p = (hi, false);
            }
            acts.extend(act);
        } else if let Some(c) = n.countdown {
            acts.extend(draw_countdown(&self.ctx, c.left, Pos2::new(area.right() - 24.0, bar_top - 16.0)));
        }
        if let Some(n) = &self.next
            && let Some(hi) = n.asking
        {
            acts.extend(draw_prompt(&self.ctx, hi, area.center()));
        }
        for a in acts {
            self.next_act(a, "click");
        }
    }

    /// Repaint wait while the countdown runs.
    pub(crate) fn next_wake(&self) -> Option<Duration> {
        self.next.as_ref().and_then(|n| n.countdown).map(|c| c.left.min(TICK))
    }
}

/// Key, button, wheel and pointer movement events count as input (REQ-UX-033).
fn is_input(e: &egui::Event) -> bool {
    use egui::Event as E;
    matches!(e, E::Key { pressed: true, .. } | E::PointerMoved(_) | E::PointerButton { .. } | E::MouseWheel { .. } | E::Text(_))
}

/// A button painted at `r`: grey, lighter under the mouse, outlined when `hi` (keyboard).
fn flat_button(ui: &mut egui::Ui, r: Rect, id: &str, text: &str, hi: bool) -> egui::Response {
    let resp = ui.interact(r, Id::unique(("next", id)), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, RADIUS_BUTTON, if resp.hovered() { BUTTON_HOVER } else { BUTTON_BG });
    if hi {
        p.rect_stroke(r, RADIUS_BUTTON, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
    }
    p.text(r.center(), Align2::CENTER_CENTER, text, FontId::proportional(FONT_FLAT_BUTTON), Color32::WHITE);
    resp
}

fn fmt_minutes(s: Option<u32>) -> String {
    s.map_or(String::new(), |s| format!("{} 分", s.div_ceil(60)))
}

/// The episode panel, bottom right corner at `corner`. Returns the highlight and a pick.
fn draw_panel(ctx: &egui::Context, eps: &Episodes, mut hi: usize, scroll: bool, corner: Pos2, max_h: f32) -> (usize, Option<Act>) {
    let mut act = None;
    egui::Area::new(Id::unique("next-panel")).order(Order::Foreground).fixed_pos(corner).pivot(Align2::RIGHT_BOTTOM).show(ctx, |ui| {
        egui::Frame::new().fill(PANEL_BG).stroke(Stroke::new(1.0, LINE)).corner_radius(RADIUS_PANEL).inner_margin(PANEL_PAD).show(ui, |ui| {
            let (r, _) = ui.allocate_exact_size(PANEL_HEAD, Sense::hover());
            ui.painter().text(r.left_center(), Align2::LEFT_CENTER, format!("選集　{}", eps.season), FontId::proportional(FONT_PANEL_HEAD), Color32::WHITE);
            if let Some(s) = &eps.next_season {
                ui.painter().text(r.right_center(), Align2::RIGHT_CENTER, format!("之後：{s}"), FontId::proportional(FONT_PANEL_NOTE), DIM);
            }
            egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
                for (i, e) in eps.list.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(PANEL_ITEM, Sense::click());
                    if resp.hovered() {
                        hi = i;
                    }
                    if i == hi {
                        ui.painter().rect_filled(r, RADIUS_ITEM, LINE);
                        if scroll {
                            ui.scroll_to_rect(r, None);
                        }
                    }
                    let mark = if i == eps.current { "（播放中）" } else { "" };
                    let p = ui.painter();
                    p.text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, format!("{}　{}{mark}", e.number, e.title), FontId::proportional(FONT_EPISODE), Color32::WHITE);
                    p.text(r.right_center() - Vec2::new(8.0, 0.0), Align2::RIGHT_CENTER, e.unreleased.clone().unwrap_or_else(|| fmt_minutes(e.runtime_s)), FontId::proportional(FONT_RUNTIME), DIM);
                    if resp.clicked() {
                        act = Some(Act::Pick(i, "panel-click"));
                    }
                }
            });
            ui.add_space(HINT_GAP);
            ui.label(egui::RichText::new("↑↓ 選擇　Enter 播放　E、Esc 關閉").size(FONT_HINT).color(DIM));
        });
    });
    (hi, act)
}

/// The countdown: "觀看片尾" and "下一集" with the seconds left and a fill that drains,
/// bottom right corner at `corner`.
fn draw_countdown(ctx: &egui::Context, left: Duration, corner: Pos2) -> Option<Act> {
    let mut act = None;
    let (w1, w2, h, gap) = (COUNTDOWN_WATCH_W, COUNTDOWN_NEXT_W, COUNTDOWN_H, COUNTDOWN_GAP);
    let r = Rect::from_min_max(Pos2::new(corner.x - w1 - gap - w2, corner.y - h), corner);
    egui::Area::new(Id::unique("next-countdown")).order(Order::Foreground).fixed_pos(r.min).show(ctx, |ui| {
        let (all, _) = ui.allocate_exact_size(r.size(), Sense::hover());
        let watch = Rect::from_min_size(all.min, Vec2::new(w1, h));
        let next = Rect::from_min_size(Pos2::new(watch.right() + gap, all.top()), Vec2::new(w2, h));
        if flat_button(ui, watch, "watch", "觀看片尾（W）", false).clicked() {
            act = Some(Act::WatchCredits("button"));
        }
        let secs = left.as_secs_f64().ceil() as u64;
        let resp = flat_button(ui, next, "next", &format!("下一集 {secs}（Enter）"), true);
        // Drains from full to empty as the countdown runs.
        let frac = (left.as_secs_f32() / COUNTDOWN.as_secs_f32()).clamp(0.0, 1.0);
        let fill = Rect::from_min_max(Pos2::new(next.left() + 2.0, next.bottom() - 5.0), Pos2::new(next.left() + 2.0 + (next.width() - 4.0) * frac, next.bottom() - 2.0));
        ui.painter().rect_filled(fill, CornerRadius::same(RADIUS_COUNTDOWN_FILL), ACCENT);
        if resp.clicked() {
            act = Some(Act::Next("countdown-click"));
        }
    });
    act
}

/// The still-watching prompt in the middle of the video.
fn draw_prompt(ctx: &egui::Context, hi: usize, center: Pos2) -> Option<Act> {
    let mut act = None;
    let size = PROMPT_SIZE;
    egui::Area::new(Id::unique("next-prompt")).order(Order::Foreground).fixed_pos(center - size / 2.0).show(ctx, |ui| {
        let (r, _) = ui.allocate_exact_size(size, Sense::click());
        let p = ui.painter();
        p.rect_filled(r, RADIUS_PROMPT, PROMPT_BG);
        p.rect_stroke(r, RADIUS_PROMPT, Stroke::new(1.0, LINE), StrokeKind::Inside);
        p.text(r.center_top() + Vec2::new(0.0, 36.0), Align2::CENTER_CENTER, "還在觀看嗎？", FontId::proportional(FONT_PROMPT_TITLE), Color32::WHITE);
        p.text(r.center_top() + Vec2::new(0.0, 70.0), Align2::CENTER_CENTER, format!("已連續播放 {ASK_AFTER} 集"), FontId::proportional(FONT_PROMPT_TEXT), DIM);
        let (w, h) = (PROMPT_BUTTON_W, PROMPT_BUTTON_H);
        let y = r.bottom() - 24.0 - h;
        let go = Rect::from_min_size(Pos2::new(r.center().x - 8.0 - w, y), Vec2::new(w, h));
        let back = Rect::from_min_size(Pos2::new(r.center().x + 8.0, y), Vec2::new(w, h));
        if flat_button(ui, go, "continue", "繼續播放", hi == 0).clicked() {
            act = Some(Act::Answer(0, "click"));
        }
        if flat_button(ui, back, "back", "返回", hi == 1).clicked() {
            act = Some(Act::Answer(1, "click"));
        }
    });
    act
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eps(n: usize, current: usize, next_season: bool) -> Episodes {
        Episodes {
            season: "第 1 季".into(),
            list: (0..n).map(|i| EpisodeItem { number: i as u32 + 1, title: format!("第 {} 集", i + 1), runtime_s: Some(888), unreleased: None }).collect(),
            current,
            next_season: next_season.then(|| "第 2 季".into()),
            credits_s: Some(20),
            late_credits: LateCredits::default(),
            unattended: 0,
        }
    }

    #[test]
    fn next_episode() {
        assert_eq!(eps(4, 0, false).next(), Some(NextPick::Episode(1)));
        assert_eq!(eps(4, 2, true).next(), Some(NextPick::Episode(3)));
        // Last episode of the season: the next season, else none (no button, no countdown).
        assert_eq!(eps(4, 3, true).next(), Some(NextPick::NextSeason));
        assert_eq!(eps(4, 3, false).next(), None);
    }

    /// REQ-UX-071: an unreleased next episode is no next episode: the playing one is the last
    /// (no button, no countdown, `N` does nothing); the episode before it still has one.
    #[test]
    fn unreleased_next_is_last() {
        let mut e = eps(4, 1, true);
        e.list[2].unreleased = Some("即將上線".into());
        e.list[3].unreleased = Some("即將上線".into());
        assert_eq!(e.next(), None, "episode 3 is not out; the next season does not count");
        e.current = 0;
        assert_eq!(e.next(), Some(NextPick::Episode(1)));
        e.current = 3;
        assert_eq!(e.next(), Some(NextPick::NextSeason), "the last of the list: as before");
    }

    #[test]
    fn still_watching_rule() {
        // Episodes 1 and 2 play on; episode 3 (2 before it) asks before episode 4.
        assert!(!ask_now(0, false));
        assert!(!ask_now(1, false));
        assert!(ask_now(2, false));
        assert_eq!(unattended_after(0, false), 1);
        assert_eq!(unattended_after(1, false), 2);
        // Input in an episode: no prompt, and the count starts again.
        assert!(!ask_now(2, true));
        assert_eq!(unattended_after(5, true), 0);
        // REQ-UX-033 second run: input in episode 2, so episode 3 counts 1 and episode 4 plays.
        let after2 = unattended_after(1, true);
        assert!(!ask_now(after2, false));
        assert_eq!(unattended_after(after2, false), 1);
    }

    /// Review N1: the countdown stops while the panel is open or the video is paused.
    #[test]
    fn countdown_stops_with_the_panel() {
        let s = Duration::from_secs;
        assert_eq!(countdown_left(s(5), s(1), false, false), s(4));
        assert_eq!(countdown_left(s(4), s(3), false, true), s(4), "panel open");
        assert_eq!(countdown_left(s(4), s(3), true, false), s(4), "paused");
        // Panel closed again: on from the time left.
        assert_eq!(countdown_left(s(4), s(1), false, false), s(3));
        assert_eq!(countdown_left(s(1), s(3), false, false), Duration::ZERO);
    }

    /// Review N6: the countdown ended and `Esc` or `Q` closed the player in the same pass: the
    /// key wins, no next episode.
    #[test]
    fn key_close_wins_over_the_pick() {
        let p = Some(NextPlay { pick: NextPick::Episode(1), unattended: 1, picked: false });
        assert_eq!(pick_after(Some("next"), p), p);
        assert_eq!(pick_after(Some("Esc"), p), None);
        assert_eq!(pick_after(Some("Q"), p), None);
        assert_eq!(pick_after(Some("still-watching"), p), None);
        assert_eq!(pick_after(None, p), None);
        assert_eq!(pick_after(Some("next"), None), None);
    }

    /// REQ-UX-035: the natural end plays the next episode when no countdown ran; after
    /// "觀看片尾" (credits seen) the last frame stays.
    #[test]
    fn next_at_the_end() {
        assert!(next_at_end(true, false, false), "no credits position");
        assert!(!next_at_end(false, false, false), "still playing");
        assert!(!next_at_end(true, true, true), "countdown running: its own end");
        assert!(!next_at_end(true, false, true), "watch the credits");
    }

    fn a(lang: &str, kind: AudioKind) -> AudioPick {
        AudioPick { lang: lang.into(), kind }
    }

    fn reg(langs: &[&str]) -> Vec<AudioPick> {
        langs.iter().map(|l| a(l, AudioKind::Regular)).collect()
    }

    fn subs(langs: &[&str]) -> Vec<(String, SubKind)> {
        langs.iter().map(|l| (l.to_string(), SubKind::Regular)).collect()
    }

    fn on(lang: &str) -> SubPick {
        SubPick::On { lang: lang.into(), kind: SubKind::Regular }
    }

    /// REQ-PLAY-063 (1)(a): `ko` before, the next has `en` and `ko`, default `en`: `ko`.
    #[test]
    fn next_audio_same_language() {
        let ko = a("ko", AudioKind::Regular);
        assert_eq!(pick_audio(Some(&ko), &reg(&["en", "ko"]), 0), (1, true));
        // Nothing carried (a play from the details page): the default.
        assert_eq!(pick_audio(None, &reg(&["en", "ko"]), 0), (0, false));
    }

    /// (1)(b): no `ko` in the next episode: the default, no match.
    #[test]
    fn next_audio_missing_language() {
        assert_eq!(pick_audio(Some(&a("ko", AudioKind::Regular)), &reg(&["en", "ja"]), 0), (0, false));
        assert_eq!(pick_audio(Some(&a("ko", AudioKind::Regular)), &reg(&["en", "ja"]), 1), (1, false));
    }

    /// (1)(c): regular `en` before; the next has `en` audio description and regular `en`: the
    /// regular one. And the other way round.
    #[test]
    fn next_audio_same_kind() {
        let tracks = vec![a("en", AudioKind::Described), a("en", AudioKind::Regular)];
        assert_eq!(pick_audio(Some(&a("en", AudioKind::Regular)), &tracks, 0), (1, true));
        assert_eq!(pick_audio(Some(&a("en", AudioKind::Described)), &tracks, 1), (0, true));
        // Only the other kind: the default, no match.
        assert_eq!(pick_audio(Some(&a("en", AudioKind::Described)), &reg(&["en", "ko"]), 0), (0, false));
    }

    /// (1)(d): the lists of the 2 episodes have another order (`ko` 2nd, then 3rd): `ko`, by
    /// language, never by index.
    #[test]
    fn next_audio_other_order() {
        let ep1 = reg(&["en", "ko", "ja"]);
        let ep2 = reg(&["en", "ja", "ko"]);
        assert_eq!(ep1[1].lang, "ko");
        assert_eq!(pick_audio(Some(&ep1[1]), &ep2, 0), (2, true));
        // Language codes compare without case.
        assert_eq!(pick_audio(Some(&a("KO", AudioKind::Regular)), &ep2, 0), (2, true));
    }

    /// Several tracks of the language (formats): the default one when it is one of them.
    #[test]
    fn next_audio_default_format() {
        let tracks = reg(&["ko", "en", "ko"]);
        assert_eq!(pick_audio(Some(&a("ko", AudioKind::Regular)), &tracks, 2), (2, true));
        assert_eq!(pick_audio(Some(&a("ko", AudioKind::Regular)), &tracks, 1), (0, true));
    }

    /// (1)(e): subtitles off: off in the next episode (the default rule would turn them on).
    #[test]
    fn next_subs_off() {
        assert_eq!(pick_sub(&SubPick::Off, &subs(&["en", "zh-Hant"]), Some(1)), (None, true));
    }

    /// (1)(f): `zh-Hant` before: `zh-Hant` when the next has it, else the default rule
    /// (REQ-PLAY-052: `sub_lang` or off).
    #[test]
    fn next_subs_language() {
        assert_eq!(pick_sub(&on("zh-Hant"), &subs(&["en", "ja", "zh-Hant"]), Some(0)), (Some(2), true));
        assert_eq!(pick_sub(&on("zh-Hant"), &subs(&["en", "ja"]), Some(0)), (Some(0), false));
        assert_eq!(pick_sub(&on("zh-Hant"), &subs(&["en", "ja"]), None), (None, false));
        // The kind: an SDH track does not match a regular one.
        let t = vec![("en".to_string(), SubKind::Sdh), ("en".to_string(), SubKind::Regular)];
        assert_eq!(pick_sub(&on("en"), &t, None), (Some(1), true));
    }

    /// (1)(g): `--sub-lang en` (the default rule gives `en`), `zh-Hant` before: `zh-Hant`.
    #[test]
    fn next_subs_win_over_sub_lang() {
        assert_eq!(pick_sub(&on("zh-Hant"), &subs(&["en", "zh-Hant"]), Some(0)), (Some(1), true));
    }

    fn kinds(list: &[(&str, SubKind)]) -> Vec<(String, SubKind)> {
        list.iter().map(|(l, k)| (l.to_string(), *k)).collect()
    }

    /// REQ-PLAY-125 (c) 1: `zh-Hant` wanted, `en` and `zh-TW` regular: `zh-TW` at step 2.
    #[test]
    fn default_traditional_other_code() {
        let t = kinds(&[("en", SubKind::Regular), ("zh-TW", SubKind::Regular)]);
        assert_eq!(pick_default("zh-Hant", &t), (Some(1), 2));
    }

    /// (c) 1 and 2: same code as regular and automatic, either order: the regular one at step 1.
    #[test]
    fn default_regular_over_auto_either_order() {
        let a = kinds(&[("zh-Hant", SubKind::Auto), ("zh-Hant", SubKind::Regular)]);
        let b = kinds(&[("zh-Hant", SubKind::Regular), ("zh-Hant", SubKind::Auto)]);
        assert_eq!(pick_default("zh-Hant", &a), (Some(1), 1));
        assert_eq!(pick_default("zh-Hant", &b), (Some(0), 1));
    }

    /// (c) 3: only an automatic `zh-Hant`: it, at step 3.
    #[test]
    fn default_auto_only() {
        let t = kinds(&[("en", SubKind::Regular), ("zh-Hant", SubKind::Auto)]);
        assert_eq!(pick_default("zh-Hant", &t), (Some(1), 3));
    }

    /// (c) 4: only `en`, or only `zh-CN` (not Traditional): off at step 4.
    #[test]
    fn default_none_is_off() {
        assert_eq!(pick_default("zh-Hant", &kinds(&[("en", SubKind::Regular)])), (None, 4));
        assert_eq!(pick_default("zh-Hant", &kinds(&[("zh-CN", SubKind::Regular)])), (None, 4));
        assert_eq!(pick_default("zh-Hant", &kinds(&[("zh", SubKind::Regular), ("zh-Hans", SubKind::Auto)])), (None, 4));
    }

    /// Case does not matter; a non-Traditional wish does not take other Chinese codes (step 2 only for
    /// `zh-Hant`, `zh-TW`, `zh-HK` and their forms). `en` wanted: `EN` regular at step 1.
    #[test]
    fn default_case_and_scope() {
        assert_eq!(pick_default("zh-hant", &kinds(&[("ZH-TW", SubKind::Regular)])), (Some(0), 2));
        assert_eq!(pick_default("en", &kinds(&[("EN", SubKind::Regular)])), (Some(0), 1));
        // Wanted `en`, only `zh-TW`: no step 2 (it is for Traditional wishes only).
        assert_eq!(pick_default("en", &kinds(&[("zh-TW", SubKind::Regular)])), (None, 4));
    }

    /// `zh-TW` wanted (OMNIPLAY_SUB_LANG): `zh-Hant` is the same group: step 2.
    #[test]
    fn default_zh_tw_wish_finds_zh_hant() {
        assert_eq!(pick_default("zh-TW", &kinds(&[("en", SubKind::Regular), ("zh-Hant", SubKind::Regular)])), (Some(1), 2));
    }

    /// A kind is never a regular track for the rule: the carried `Auto` matches only `Auto`.
    #[test]
    fn carried_kind_matches_kind() {
        let t = kinds(&[("ko", SubKind::Regular), ("ko", SubKind::Auto)]);
        assert_eq!(pick_sub(&SubPick::On { lang: "ko".into(), kind: SubKind::Auto }, &t, Some(0)), (Some(1), true));
        assert_eq!(pick_sub(&SubPick::On { lang: "ko".into(), kind: SubKind::Regular }, &t[..1], None), (Some(0), true));
    }

    /// The subtitle of the next video of a playlist (REQ-YT-212): `pick_sub` with the default rule
    /// of that video for `zh-Hant` as the fallback.
    fn next_pick(prev: &SubPick, next: &[(&str, SubKind)]) -> (Option<usize>, bool) {
        let t = kinds(next);
        let default = pick_default("zh-Hant", &t).0;
        pick_sub(prev, &t, default)
    }

    /// REQ-YT-212 (a): the same language of the track carries on.
    #[test]
    fn playlist_carry_same_track_on_the_next_video() {
        assert_eq!(next_pick(&on("en"), &[("ja", SubKind::Regular), ("en", SubKind::Regular)]), (Some(1), true));
    }

    /// REQ-YT-212 (c): a choice of "off" by the user stays off.
    #[test]
    fn playlist_carry_off_stays_off() {
        assert_eq!(next_pick(&SubPick::Off, &[("zh-Hant", SubKind::Regular), ("en", SubKind::Regular)]), (None, true));
    }

    /// A player of a video whose track list `list` arrives after the start, as on YouTube. `prev`:
    /// the choice of the video before (`browse` gives its code as the wanted one).
    fn video(list: &[(&str, SubKind)], prev: Option<SubPick>) -> Player {
        use crate::ui::tests::{config, pass_until, text_track, FakeMedia};
        let list: Vec<_> = list.iter().map(|(l, k)| text_track(l, *k)).collect();
        let mut cfg = config(Vec::new(), prev.as_ref().and_then(|p| p.want()).unwrap_or("zh-Hant"));
        cfg.subs_later = Some(Box::new(move || list));
        let mut p = Player::over(Box::new(FakeMedia::default()), cfg, egui::Context::default());
        if let Some(subs) = prev {
            p.carry_tracks(NextTracks { audio: "-".into(), audio_match: false, subs });
        }
        pass_until(&mut p, |p| p.list_rx.is_none());
        p
    }

    fn subs_of(p: &Player) -> SubPick {
        p.carry(&[]).subs
    }

    fn missing(want: &str) -> SubPick {
        SubPick::Missing { want: want.into() }
    }

    /// REQ-YT-212 (c1): the user turned the subtitles off: off in the next videos, which have the
    /// wanted track.
    #[test]
    fn playlist_off_by_the_user_stays_off() {
        let mut p = video(&[("en", SubKind::Regular), ("zh-TW", SubKind::Regular)], None);
        assert_eq!(subs_of(&p), on("zh-TW"));
        p.select_sub(None, "menu");
        for _ in 0..2 {
            p = video(&[("en", SubKind::Regular), ("zh-Hant", SubKind::Regular)], Some(subs_of(&p)));
            assert_eq!(subs_of(&p), SubPick::Off);
        }
        // Also when the first video had no track that is wanted.
        let mut p = video(&[("en", SubKind::Regular)], None);
        p.select_sub(None, "menu");
        assert_eq!(subs_of(&video(&[("zh-Hant", SubKind::Regular)], Some(subs_of(&p)))), SubPick::Off);
    }

    /// REQ-YT-212 (c2): no `zh-Hant` in the first video, `zh-TW` in the second: `zh-TW` (step 2).
    #[test]
    fn playlist_off_by_the_default_rule_looks_again() {
        let p = video(&[("en", SubKind::Regular)], None);
        assert_eq!(subs_of(&p), missing("zh-Hant"));
        let next = [("en", SubKind::Regular), ("zh-TW", SubKind::Regular)];
        assert_eq!(subs_of(&video(&next, Some(subs_of(&p)))), on("zh-TW"));
        assert_eq!(pick_default("zh-Hant", &kinds(&next)), (Some(1), 2));
    }

    /// REQ-YT-212 (c2): the second video has no `zh-Hant` or `zh-TW` either: off, and the third
    /// video still looks for it.
    #[test]
    fn playlist_off_by_the_default_rule_twice() {
        let p = video(&[("en", SubKind::Regular)], None);
        let p = video(&[("en", SubKind::Regular), ("zh-CN", SubKind::Regular)], Some(subs_of(&p)));
        assert_eq!(subs_of(&p), missing("zh-Hant"));
        assert_eq!(subs_of(&video(&[("zh-Hant", SubKind::Regular)], Some(subs_of(&p)))), on("zh-Hant"));
    }

    /// REQ-YT-212 (c2) after a choice of the user: `ko` is not in the second video: off there, and
    /// on again in the third one. The setting `zh-Hant` does not come back.
    #[test]
    fn playlist_chosen_language_comes_back() {
        let mut p = video(&[("ko", SubKind::Regular), ("zh-Hant", SubKind::Regular)], None);
        let ko = p.subs.iter().position(|s| s.lang == "ko");
        p.select_sub(ko, "menu");
        let p = video(&[("zh-Hant", SubKind::Regular)], Some(subs_of(&p)));
        assert_eq!(subs_of(&p), missing("ko"));
        // The same video in a new player with the setting `zh-Hant` (after a mid-roll ad): still off.
        use crate::ui::tests::{config, text_track, FakeMedia};
        let mut again = Player::over(Box::new(FakeMedia::default()), config(vec![text_track("zh-Hant", SubKind::Regular)], "zh-Hant"), egui::Context::default());
        again.carry_tracks(NextTracks { audio: "-".into(), audio_match: true, subs: subs_of(&p) });
        assert_eq!(subs_of(&again), missing("ko"));
        assert_eq!(subs_of(&video(&[("zh-Hant", SubKind::Regular), ("ko", SubKind::Regular)], Some(subs_of(&p)))), on("ko"));
    }

    /// REQ-YT-212 (a) with the kind: an automatic track carries as automatic.
    #[test]
    fn playlist_carry_auto_kind_stays_auto() {
        let prev = SubPick::On { lang: "ko".into(), kind: SubKind::Auto };
        assert_eq!(next_pick(&prev, &[("ko", SubKind::Regular), ("ko", SubKind::Auto)]), (Some(1), true));
    }

    /// REQ-YT-212 (b): the carried track is not in the next video; the default rule answers
    /// (`matched` false).
    #[test]
    fn playlist_carry_without_the_track_takes_the_default_rule() {
        assert_eq!(next_pick(&on("zh-TW"), &[("zh-Hant", SubKind::Regular)]), (Some(0), false));
    }

    /// REQ-YT-212 (d): no carried choice (the video before was not a playlist step): the default
    /// rule alone, automatic track as step 3.
    #[test]
    fn playlist_without_carry_is_the_default_rule() {
        assert_eq!(pick_default("zh-Hant", &kinds(&[("en", SubKind::Regular), ("zh-Hant", SubKind::Auto)])), (Some(1), 3));
    }

    #[test]
    fn next_tracks_line() {
        let t = NextTracks { audio: "ko".into(), audio_match: true, subs: on("en") };
        assert_eq!(tracks_line(&t, Some("en"), true), "next tracks audio=ko audio_match=yes subs=en subs_match=yes");
        let t = NextTracks { audio: "en".into(), audio_match: false, subs: SubPick::Off };
        assert_eq!(tracks_line(&t, None, true), "next tracks audio=en audio_match=no subs=off subs_match=yes");
    }

    #[test]
    fn minutes() {
        assert_eq!(fmt_minutes(Some(888)), "15 分");
        assert_eq!(fmt_minutes(Some(60)), "1 分");
        assert_eq!(fmt_minutes(None), "");
    }

    /// UX-SKIP: the panel, the countdown or the prompt is open (the skip button hides).
    #[test]
    fn overlay_open_for_each_screen() {
        let mut n = NextState::new(eps(4, 0, false));
        assert!(!n.overlay_open(), "none open");
        n.panel = Some((1, false));
        assert!(n.overlay_open(), "panel");
        n.panel = None;
        n.countdown = Some(Countdown { left: Duration::from_secs(5), at: Instant::now() });
        assert!(n.overlay_open(), "countdown");
        n.countdown = None;
        n.asking = Some(0);
        assert!(n.overlay_open(), "prompt");
        n.asking = None;
        assert!(!n.overlay_open(), "all closed");
    }

    /// UX-SKIP: in the intro the button shows; with the panel open `Enter` does not skip and the
    /// state stays; with the panel closed `Enter` skips to the intro end (40 s).
    #[test]
    fn skip_waits_for_the_panel() {
        use crate::player_skip::{enter_skips, SkipChange, SkipKind, SkipState};
        let mut n = NextState::new(eps(4, 0, false));
        let mut s = SkipState::new(Some((10, 40)), None);
        assert_eq!(s.update(Some(12.0)), Some((SkipKind::Intro, SkipChange::Show)));
        n.panel = Some((0, false));
        assert!(!enter_skips(s.shown().is_some(), n.overlay_open()), "panel open: Enter goes to the panel");
        assert_eq!(s.update(Some(13.0)), None);
        assert!(s.shown().is_some(), "state unchanged");
        n.panel = None;
        assert!(enter_skips(s.shown().is_some(), n.overlay_open()), "panel closed: the button shows again");
        assert_eq!(s.skip(), Some((SkipKind::Intro, 40)));
        assert!(s.shown().is_none());
    }
}
