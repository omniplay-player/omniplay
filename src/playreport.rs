//! B4-WIRE: connects `events::Reporter` to the play paths (browse and the play command).
//!
//! - The opener gives a `Link` (where events go, the stream ids); the play path adds a
//!   `Title` (video id, catalog ids, start position) and makes one `PlayReport` per playback.
//! - The player calls `PlayReport::tick` on each pass with a `Snapshot`. It reaches the
//!   `Reporter` about once a second, and at once when pause, seek, end or audio track change.
//! - The `Reporter` is made at the first tick after the license is in: the xid and the events
//!   link come from the engine's license step (`netflix::LiveSlot`).
//! - The play path calls `PlayReport::end` once, on every way playback ends, before
//!   `Engine::finish`; it does not wait. `events::wait_sent` waits for the last events after
//!   the playback screen has closed (TD-NF-FINISH-WAIT).
//! - `--fake` uses a sender that only writes log lines (nothing goes to Netflix). With
//!   `NFVIEW_FAKE_PROGRESS_DELAY_MS=<ms>` each of its events takes that long (TD-NF-FINISH-WAIT).

use crate::events::{Input, MslSender, Reporter, Sender, Session, Streams, PAUSE_STOP_AFTER};
use crate::msl::Msl;
use crate::netflix::{EventIds, LiveIds, LiveSlot};
use anyhow::Result;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Player state reaches the `Reporter` at least this often while it changes nothing else.
pub const TICK_EVERY: Duration = Duration::from_secs(1);

/// Where the events go.
enum Target {
    Netflix(Arc<Msl>),
    /// Log only. Keeps the event names for the tests.
    Fake(Arc<Mutex<Vec<String>>>),
    /// Every snapshot goes to the function (another service's progress reports, D1-PLAY).
    Observer(Observer),
}

/// Gets each `Snapshot` on the thread that calls `tick`. Must not block (send to a channel).
pub type Observer = Arc<dyn Fn(Snapshot) + Send + Sync>;

/// The Netflix side of one playback, from the opener.
pub struct Link {
    live: LiveSlot,
    /// Per engine audio track (`View::audio_track` index).
    streams: Vec<Streams>,
    ui_version: Option<String>,
    target: Target,
    /// The player's position where the main content starts, in seconds. A bookmark is a position in
    /// the main content: a start adds this to it. None: not known, or the bookmarks of the service
    /// are positions of the player.
    pub(crate) content_start_s: Option<f64>,
}

impl Link {
    /// Real account: events go over `msl` once the license step has filled `ids.live`.
    /// `ui_version`: `msl::Site::ui_version`.
    pub fn netflix(msl: Arc<Msl>, ids: EventIds, ui_version: String) -> Link {
        let ui_version = Some(ui_version).filter(|v| !v.is_empty());
        Link { live: ids.live, streams: ids.streams, ui_version, target: Target::Netflix(msl), content_start_s: None }
    }

    /// `--fake`: events are only written to the log.
    pub fn fake() -> Link {
        let live = Arc::new(Mutex::new(Some(LiveIds { xid: "fake".into(), events_href: "fake".into() })));
        Link { live, streams: Vec::new(), ui_version: None, target: Target::Fake(Arc::default()), content_start_s: None }
    }

    /// No Netflix events: each snapshot goes to `f` (D1-PLAY).
    pub fn observer(f: Observer) -> Link {
        Link { live: Arc::default(), streams: Vec::new(), ui_version: None, target: Target::Observer(f), content_start_s: None }
    }

    /// The same link with `content_start_s` (Apple TV, DEF-ATV-RESUME-LEAD).
    pub fn with_content_start(self, content_start_s: Option<f64>) -> Link {
        Link { content_start_s, ..self }
    }
}

/// What is played and where it starts, from the catalog.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Title {
    pub video_id: u64,
    pub track_id: Option<u64>,
    pub request_id: Option<String>,
    pub in_my_list: bool,
    /// Start position, seconds (`start_position_s`).
    pub start_s: u32,
}

/// Start position of a title (REQ-BRW-023, B4-FIX N5): the bookmark, or 0 when there is none
/// or when the title counts as watched (B0 `docs/catalog/api.md` 2.6):
/// - `credits_offset_s` > 0: watched at `credits_offset_s` - `runtime_s` / 3000 * 50, or at
///   `credits_offset_s` when the runtime is not known.
/// - Else: watched at 90 % of `runtime_s`. Runtime not known: the bookmark.
///
/// Movies and episodes use the same rule. A runtime of 0 counts as not known.
pub fn start_position_s(bookmark_s: Option<u32>, credits_offset_s: Option<u32>, runtime_s: Option<u32>) -> u32 {
    let Some(bookmark) = bookmark_s else { return 0 };
    let b = u64::from(bookmark);
    let runtime = runtime_s.filter(|&r| r > 0).map(u64::from);
    let watched = match (credits_offset_s.filter(|&c| c > 0).map(u64::from), runtime) {
        // b >= c - r / 60, in whole numbers.
        (Some(c), Some(r)) => b * 60 + r >= c * 60,
        (Some(c), None) => b >= c,
        (None, Some(r)) => b * 10 >= r * 9,
        (None, None) => false,
    };
    if watched { 0 } else { bookmark }
}

/// Where a play of an episode starts, and why (DEF-NEXT-START-POS, REQ-UX-036).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartSource {
    Bookmark,
    Seamless,
    Zero,
}

impl StartSource {
    pub fn name(self) -> &'static str {
        match self {
            StartSource::Bookmark => "bookmark",
            StartSource::Seamless => "seamless",
            StartSource::Zero => "zero",
        }
    }
}

/// The start of an episode play (`next_start`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    pub s: u32,
    pub source: StartSource,
    /// The seamless start the service gave for this episode (ms), when it named this episode.
    pub seamless_ms: Option<u64>,
}

impl Start {
    /// The log line of a next-episode play: `play next start=<s> source=<..> seamless_ms=<ms or ->`.
    /// `seamless_ms` is a position in the content, not account data.
    pub fn line(&self) -> String {
        let ms = self.seamless_ms.map_or_else(|| "-".to_string(), |m| m.to_string());
        format!("play next start={} source={} seamless_ms={ms}", self.s, self.source.name())
    }
}

/// Start position of episode `id` (REQ-UX-036), in this order:
/// 1. A bookmark > 0 that is not `watched` (`start_position_s` gives 0 for it): the bookmark.
/// 2. A next-episode play (`next`; not a pick of the user on the page) and `seamless`
///    (`(next id, seamlessStartMillis)` of the episode before, `catalog::PostPlay`) names `id`
///    with a start > 0: that start, rounded up to whole seconds (5922 ms: 6 s), so no frame
///    before the seamless point plays.
/// 3. Else 0.
pub fn next_start(bookmark_s: Option<u32>, watched: bool, seamless: Option<(&str, u64)>, id: &str, next: bool) -> Start {
    let seamless_ms = seamless.filter(|(n, _)| *n == id).map(|(_, ms)| ms);
    if let Some(b) = bookmark_s.filter(|&b| b > 0 && !watched) {
        return Start { s: b, source: StartSource::Bookmark, seamless_ms };
    }
    match seamless_ms.filter(|&ms| next && ms > 0) {
        Some(ms) => Start { s: u32::try_from(ms.div_ceil(1000)).unwrap_or(u32::MAX), source: StartSource::Seamless, seamless_ms },
        None => Start { s: 0, source: StartSource::Zero, seamless_ms },
    }
}

/// `start_s` in ms, clamped to [0, duration - 0.5 s] as `View::seek` does. The duration is
/// unknown: not clamped.
pub fn clamp_start_ms(start_s: u32, duration_s: Option<f64>) -> u64 {
    let ms = u64::from(start_s) * 1000;
    match duration_s {
        Some(d) if d.is_finite() => ms.min(((d - 0.5).max(0.0) * 1000.0).round() as u64),
        _ => ms,
    }
}

/// Player state on one pass.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Snapshot {
    /// `View::position`: None before the first frame is shown.
    pub position_s: Option<f64>,
    pub paused: bool,
    pub ended: bool,
    /// `View::audio_track`.
    pub audio_track: usize,
    /// Seeks asked for by the user so far (not the start-position seek).
    pub seeks: u64,
}

/// Turns snapshots into `Input`s (no network, no clock of its own).
#[derive(Default)]
struct Feed {
    last: Option<(Snapshot, Instant)>,
    /// `Snapshot::seeks` of the last `Input`.
    seen_seeks: u64,
    /// When the delivered state became paused.
    paused_at: Option<Instant>,
}

impl Feed {
    /// The `Input` for this pass, or None: no clock yet, or nothing due (less than
    /// `TICK_EVERY` since the last one and no pause, seek, end or track change).
    fn next(&mut self, s: Snapshot, now: Instant, streams: &[Streams]) -> Option<Input> {
        let pos = s.position_s?;
        let due = match &self.last {
            None => true,
            Some((l, at)) => {
                now.duration_since(*at) >= TICK_EVERY
                    || l.paused != s.paused
                    || l.ended != s.ended
                    || l.audio_track != s.audio_track
                    || s.seeks != self.seen_seeks
            }
        };
        if !due {
            return None;
        }
        let input = Input {
            position_ms: (pos.max(0.0) * 1000.0).round() as u64,
            paused: s.paused,
            seeked: s.seeks != self.seen_seeks,
            ended: s.ended,
            streams: streams.get(s.audio_track).cloned().unwrap_or_default(),
        };
        if !s.paused {
            self.paused_at = None;
        } else if self.paused_at.is_none() {
            self.paused_at = Some(now);
        }
        self.seen_seeks = s.seeks;
        self.last = Some((s, now));
        Some(input)
    }

    /// While paused: time until the tick that ends a long pause (`engage` + `stop`).
    fn wake_in(&self, now: Instant) -> Option<Duration> {
        let deadline = self.paused_at? + PAUSE_STOP_AFTER + TICK_EVERY;
        (now < deadline).then(|| deadline - now)
    }
}

/// The sender of a `Link`.
enum AnySender {
    Msl(MslSender),
    /// Each event takes `Duration` (`NFVIEW_FAKE_PROGRESS_DELAY_MS`, TD-NF-FINISH-WAIT).
    Fake(Arc<Mutex<Vec<String>>>, Option<Duration>),
}

impl Sender for AnySender {
    fn send(&self, event: &str, params: &Value) -> Result<()> {
        match self {
            AnySender::Msl(s) => s.send(event, params),
            AnySender::Fake(seen, delay) => {
                if let Some(d) = delay {
                    std::thread::sleep(*d);
                }
                seen.lock().unwrap_or_else(|e| e.into_inner()).push(event.to_string());
                Ok(())
            }
        }
    }
}

struct State {
    link: Link,
    title: Title,
    /// `Session.start_position_ms`: the actual start (`clamp_start`).
    start_ms: u64,
    feed: Feed,
    reporter: Option<Reporter>,
    finished: bool,
    /// The last pass the player gave (`PlayReport::last`).
    last: Option<Snapshot>,
}

impl State {
    /// The `Reporter`, made once the license step has given the xid and the events link.
    fn reporter(&mut self) -> Option<&mut Reporter> {
        if self.reporter.is_none() {
            let ids = self.link.live.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
            let t = &self.title;
            let session = Session {
                xid: ids.xid,
                video_id: t.video_id,
                track_id: t.track_id,
                request_id: t.request_id.clone(),
                ui_version: self.link.ui_version.clone(),
                in_my_list: t.in_my_list,
                start_position_ms: self.start_ms,
            };
            let (sender, mode) = match &self.link.target {
                Target::Netflix(msl) => (AnySender::Msl(MslSender { msl: msl.clone(), href: ids.events_href }), "msl".to_string()),
                Target::Fake(seen) => {
                    let delay = crate::disney_play::fake_progress_delay();
                    let mode = match delay {
                        Some(d) => format!("fake, log only, {} ms each", d.as_millis()),
                        None => "fake, log only".into(),
                    };
                    (AnySender::Fake(seen.clone(), delay), mode)
                }
                Target::Observer(_) => return None,
            };
            eprintln!("[events] reporting video_id={} start_ms={} ({mode})", t.video_id, self.start_ms);
            self.reporter = Some(Reporter::new(session, sender));
        }
        self.reporter.as_mut()
    }
}

/// Progress reports of one playback. Clones share it: the player ticks it, the play path
/// ends it.
#[derive(Clone)]
pub struct PlayReport(Arc<Mutex<State>>);

impl PlayReport {
    pub fn new(link: Link, title: Title) -> PlayReport {
        let start_ms = u64::from(title.start_s) * 1000;
        PlayReport(Arc::new(Mutex::new(State { link, title, start_ms, feed: Feed::default(), reporter: None, finished: false, last: None })))
    }

    /// Set the start position to the actual one, once the movie duration is known
    /// (`clamp_start_ms`). Call before the first tick.
    pub fn clamp_start(&self, duration_s: Option<f64>) {
        let mut g = self.lock();
        g.start_ms = clamp_start_ms(g.title.start_s, duration_s);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The last state of the player with a position: where the play stopped (REQ-UX-089, the
    /// local progress of the home). Stays after `end`.
    pub fn last(&self) -> Option<Snapshot> {
        self.lock().last
    }

    /// Call on each player pass. Never waits on the network.
    pub fn tick(&self, s: Snapshot) {
        self.tick_at(s, Instant::now());
    }

    pub(crate) fn tick_at(&self, s: Snapshot, now: Instant) {
        let mut g = self.lock();
        if g.finished {
            return;
        }
        if s.position_s.is_some() {
            g.last = Some(s);
        }
        if let Target::Observer(f) = &g.link.target {
            return f(s);
        }
        let st = &mut *g;
        let Some(input) = st.feed.next(s, now, &st.link.streams) else { return };
        if let Some(r) = st.reporter() {
            r.tick_at(&input, now);
        }
    }

    /// While paused, the player repaints at the latest after this (it does not repaint on
    /// its own while paused), so a long pause sends `engage` + `stop`.
    pub fn wake_in(&self) -> Option<Duration> {
        let g = self.lock();
        if g.finished || g.reporter.is_none() {
            return None;
        }
        g.feed.wake_in(Instant::now())
    }

    /// Replay from 0 after the end (B4-FIX N4): the next tick makes a new `Reporter` (new
    /// sessionId, `start_position_ms` = 0), which sends `start` and the later events again.
    /// The old `Reporter` is ended (`Reporter::end`, no wait on the network; `events::wait_sent`
    /// waits for its events too); after the end it has no `start` open and sends nothing more.
    /// `seeks`: `Snapshot::seeks` after the replay seek (not a user seek).
    /// Does nothing after `end`. Same engine: no new license.
    pub fn replay(&self, seeks: u64) {
        let old = {
            let mut g = self.lock();
            if g.finished {
                return;
            }
            g.start_ms = 0;
            g.feed = Feed { seen_seeks: seeks, ..Feed::default() };
            g.reporter.take()
        };
        eprintln!("[events] replay from 0: new session at the next tick");
        if let Some(r) = old {
            r.end();
        }
    }

    /// Playback has stopped: queue `engage` + `stop` when a `start` is open; no wait
    /// (`events::wait_sent` waits). Only the first call does anything.
    pub fn end(&self) {
        let r = {
            let mut g = self.lock();
            if std::mem::replace(&mut g.finished, true) {
                return;
            }
            g.reporter.take()
        };
        if let Some(r) = r {
            r.end();
        }
    }

    /// Events the fake sender got, in order.
    #[cfg(test)]
    pub(crate) fn fake_sent(&self) -> Vec<String> {
        match &self.lock().link.target {
            Target::Fake(seen) => seen.lock().unwrap().clone(),
            Target::Netflix(_) | Target::Observer(_) => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(pos: f64) -> Snapshot {
        Snapshot { position_s: Some(pos), ..Snapshot::default() }
    }

    /// REQ-UX-036 (1): the 4 cases of the next-episode start.
    #[test]
    fn next_start_rule() {
        let pp = Some(("81697780", 5922));
        let ep = "81697780";
        // A valid bookmark: the bookmark, also with a seamless start.
        let s = next_start(Some(300), false, pp, ep, true);
        assert_eq!((s.s, s.source), (300, StartSource::Bookmark));
        // No bookmark (none, -1 read as None, 0) or watched; the id matches; 5922 ms: 6 s.
        for (b, watched) in [(None, false), (Some(0), false), (Some(3650), true)] {
            let s = next_start(b, watched, pp, ep, true);
            assert_eq!(s, Start { s: 6, source: StartSource::Seamless, seamless_ms: Some(5922) }, "{b:?} {watched}");
        }
        assert_eq!(next_start(None, false, pp, ep, true).line(), "play next start=6 source=seamless seamless_ms=5922");
        // Rounded up, never down: 1 ms is 1 s, 5000 ms is 5 s.
        assert_eq!(next_start(None, false, Some((ep, 1)), ep, true).s, 1);
        assert_eq!(next_start(None, false, Some((ep, 5000)), ep, true).s, 5);
        // Another next id, a start of 0, no postplay: 0.
        let s = next_start(None, false, Some(("81697781", 5922)), ep, true);
        assert_eq!(s, Start { s: 0, source: StartSource::Zero, seamless_ms: None });
        assert_eq!(s.line(), "play next start=0 source=zero seamless_ms=-");
        let s = next_start(None, false, Some((ep, 0)), ep, true);
        assert_eq!((s.s, s.source, s.seamless_ms), (0, StartSource::Zero, Some(0)));
        assert_eq!(next_start(None, false, None, ep, true), Start { s: 0, source: StartSource::Zero, seamless_ms: None });
        // A pick of the user on the page: no seamless start.
        assert_eq!(next_start(None, false, pp, ep, false).s, 0);
        assert_eq!(next_start(Some(300), false, pp, ep, false).s, 300);
    }

    #[test]
    fn start_position_rule() {
        // No bookmark: from 0.
        assert_eq!(start_position_s(None, None, None), 0);
        assert_eq!(start_position_s(None, Some(5000), Some(5400)), 0);
        // Credits and runtime: watched at credits - runtime / 3000 * 50 (5400 s: 5000 - 90 = 4910).
        assert_eq!(start_position_s(Some(60), Some(5000), Some(5400)), 60);
        assert_eq!(start_position_s(Some(4909), Some(5000), Some(5400)), 4909);
        assert_eq!(start_position_s(Some(4910), Some(5000), Some(5400)), 0);
        assert_eq!(start_position_s(Some(5300), Some(5000), Some(5400)), 0);
        // Not a whole number: 3330 - 3450 / 60 = 3272.5.
        assert_eq!(start_position_s(Some(3272), Some(3330), Some(3450)), 3272);
        assert_eq!(start_position_s(Some(3273), Some(3330), Some(3450)), 0);
        // No credits (or 0): watched at 90 % of the runtime (5400 s: 4860).
        assert_eq!(start_position_s(Some(4859), None, Some(5400)), 4859);
        assert_eq!(start_position_s(Some(4860), None, Some(5400)), 0);
        assert_eq!(start_position_s(Some(4860), Some(0), Some(5400)), 0);
        // Runtime not known (or 0): the credits only, else the bookmark.
        assert_eq!(start_position_s(Some(4999), Some(5000), None), 4999);
        assert_eq!(start_position_s(Some(5000), Some(5000), None), 0);
        assert_eq!(start_position_s(Some(5000), Some(5000), Some(0)), 0);
        assert_eq!(start_position_s(Some(60), None, None), 60);
        assert_eq!(start_position_s(Some(60), Some(0), None), 60);
        assert_eq!(start_position_s(Some(9000), None, None), 9000);
        // Credits before runtime / 60 (no underflow): watched from 0 s.
        assert_eq!(start_position_s(Some(0), Some(10), Some(6000)), 0);
        assert_eq!(start_position_s(Some(u32::MAX), Some(u32::MAX), Some(u32::MAX)), 0);
    }

    #[test]
    fn start_is_clamped_like_the_engine_seek() {
        assert_eq!(clamp_start_ms(60, Some(888.0)), 60_000);
        assert_eq!(clamp_start_ms(1140, Some(888.0)), 887_500);
        assert_eq!(clamp_start_ms(0, Some(888.0)), 0);
        assert_eq!(clamp_start_ms(60, Some(0.2)), 0);
        assert_eq!(clamp_start_ms(60, None), 60_000);
        assert_eq!(clamp_start_ms(60, Some(f64::NAN)), 60_000);
        let r = PlayReport::new(Link::fake(), Title { start_s: 1140, ..Title::default() });
        assert_eq!(r.lock().start_ms, 1_140_000);
        r.clamp_start(Some(888.0));
        assert_eq!(r.lock().start_ms, 887_500);
    }

    #[test]
    fn feed_throttles_and_detects_pause_seek_end() {
        let t = Instant::now();
        let streams = vec![Streams { audio_track_id: Some("a0".into()), ..Streams::default() }, Streams { audio_track_id: Some("a1".into()), ..Streams::default() }];
        let mut f = Feed::default();
        // No clock yet: nothing.
        assert!(f.next(Snapshot::default(), t, &streams).is_none());
        let i = f.next(snap(60.0), t, &streams).expect("first input");
        assert_eq!((i.position_ms, i.paused, i.seeked, i.ended), (60_000, false, false, false));
        assert_eq!(i.streams.audio_track_id.as_deref(), Some("a0"));
        // Within a second and nothing changed: nothing.
        assert!(f.next(snap(60.5), t + Duration::from_millis(500), &streams).is_none());
        assert!(f.next(snap(61.0), t + Duration::from_secs(1), &streams).is_some());
        // Pause: at once.
        let p = Snapshot { paused: true, ..snap(61.2) };
        let i = f.next(p, t + Duration::from_millis(1200), &streams).expect("pause");
        assert!(i.paused && !i.seeked);
        assert!(f.next(p, t + Duration::from_millis(1300), &streams).is_none());
        // Seek while paused: at once, flagged once.
        let s = Snapshot { paused: true, seeks: 1, ..snap(71.2) };
        let i = f.next(s, t + Duration::from_millis(1400), &streams).expect("seek");
        assert!(i.seeked && i.paused);
        assert_eq!(i.position_ms, 71_200);
        let i = f.next(s, t + Duration::from_millis(2400), &streams).expect("one second later");
        assert!(!i.seeked);
        // Audio track switch: at once, with that track's ids.
        let a = Snapshot { audio_track: 1, ..s };
        let i = f.next(a, t + Duration::from_millis(2500), &streams).expect("track");
        assert_eq!(i.streams.audio_track_id.as_deref(), Some("a1"));
        // End: at once.
        let e = Snapshot { ended: true, paused: false, ..a };
        assert!(f.next(e, t + Duration::from_millis(2600), &streams).expect("end").ended);
    }

    #[test]
    fn feed_wakes_for_a_long_pause() {
        let t = Instant::now();
        let mut f = Feed::default();
        f.next(snap(10.0), t, &[]);
        assert_eq!(f.wake_in(t), None, "playing: frames repaint");
        f.next(Snapshot { paused: true, ..snap(10.0) }, t, &[]);
        assert_eq!(f.wake_in(t), Some(PAUSE_STOP_AFTER + TICK_EVERY));
        assert_eq!(f.wake_in(t + PAUSE_STOP_AFTER + TICK_EVERY), None);
        f.next(snap(10.0), t + Duration::from_secs(5), &[]);
        assert_eq!(f.wake_in(t + Duration::from_secs(5)), None);
    }

    /// Waits for the fake sender to get `n` events.
    fn wait_sent(r: &PlayReport, n: usize) -> Vec<String> {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            let s = r.fake_sent();
            if s.len() >= n || Instant::now() > end {
                return s;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn fake_sender_pause_seek_end() {
        let r = PlayReport::new(Link::fake(), Title { video_id: 1, start_s: 60, ..Title::default() });
        let t = Instant::now();
        r.tick_at(snap(60.0), t);
        r.tick_at(Snapshot { paused: true, ..snap(62.0) }, t + Duration::from_millis(2000));
        r.tick_at(Snapshot { paused: true, seeks: 1, ..snap(72.0) }, t + Duration::from_millis(2100));
        assert_eq!(wait_sent(&r, 3), ["start", "engage", "engage"]);
        assert!(r.wake_in().is_some(), "paused");
        let clone = r.clone();
        r.end();
        assert_eq!(wait_sent(&r, 5), ["start", "engage", "engage", "engage", "stop"]);
        // Only the first end counts; ticks after it send nothing.
        clone.end();
        clone.tick_at(snap(80.0), t + Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(r.fake_sent().len(), 5);
        assert_eq!(r.wake_in(), None);
    }

    /// B4-FIX N4: after the end, replay makes a new `Reporter` (new session, start at 0). The
    /// old one sends no second `stop`.
    #[test]
    fn replay_after_the_end_makes_a_new_reporter() {
        let r = PlayReport::new(Link::fake(), Title { video_id: 1, start_s: 60, ..Title::default() });
        let t = Instant::now();
        r.tick_at(snap(60.0), t);
        r.tick_at(Snapshot { ended: true, ..snap(888.0) }, t + Duration::from_secs(2));
        assert_eq!(wait_sent(&r, 3), ["start", "engage", "stop"]);
        // The replay seek is user seek 1: not a seek of the new session.
        r.replay(1);
        assert!(r.lock().reporter.is_none());
        assert_eq!(r.lock().start_ms, 0);
        let t = t + Duration::from_secs(3);
        r.tick_at(Snapshot { seeks: 1, ..snap(0.0) }, t);
        // A second `start`: only a new `Reporter` (new sessionId) sends one after the end.
        assert_eq!(wait_sent(&r, 4), ["start", "engage", "stop", "start"]);
        assert!(r.lock().reporter.is_some());
        // Pause, seek, end: one report each.
        r.tick_at(Snapshot { paused: true, seeks: 1, ..snap(5.0) }, t + Duration::from_secs(5));
        r.tick_at(snap(5.0), t + Duration::from_millis(5500));
        r.tick_at(Snapshot { seeks: 2, ..snap(300.0) }, t + Duration::from_millis(5600));
        r.tick_at(Snapshot { ended: true, seeks: 2, ..snap(888.0) }, t + Duration::from_millis(5700));
        // pause: engage; seek: engage; end: engage + stop.
        let all = ["start", "engage", "stop", "start", "engage", "engage", "engage", "engage", "stop"];
        assert_eq!(wait_sent(&r, all.len()), all);
        r.end();
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(r.fake_sent(), all, "no second stop from either session");
        // After end, replay does nothing.
        r.replay(3);
        r.tick_at(snap(0.0), t + Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(r.fake_sent(), all);
    }

    /// TD-NF-FINISH-WAIT: the old `Reporter` of a replay is ended without a thread of its own;
    /// `events::wait_sent` waits for its events and for those of the new one.
    #[test]
    fn replay_then_wait_sent_sends_both_sessions() {
        let _g = crate::events::WAIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let r = PlayReport::new(Link::fake(), Title::default());
        let t = Instant::now();
        r.tick_at(snap(0.0), t);
        r.replay(0);
        r.tick_at(snap(0.0), t + Duration::from_secs(1));
        r.end();
        assert!(crate::events::wait_sent());
        let mut sent = r.fake_sent();
        sent.sort();
        assert_eq!(sent, ["engage", "engage", "start", "start", "stop", "stop"]);
    }

    /// Replay before the end tick reached the `Reporter`: the old session gets its one `stop`.
    #[test]
    fn replay_with_a_start_open_stops_the_old_session_once() {
        let r = PlayReport::new(Link::fake(), Title::default());
        let t = Instant::now();
        r.tick_at(snap(0.0), t);
        r.replay(0);
        r.tick_at(snap(0.0), t + Duration::from_secs(1));
        let mut sent = wait_sent(&r, 4);
        sent.sort();
        assert_eq!(sent, ["engage", "start", "start", "stop"]);
        r.end();
        let mut sent = wait_sent(&r, 6);
        sent.sort();
        assert_eq!(sent, ["engage", "engage", "start", "start", "stop", "stop"]);
    }

    #[test]
    fn no_reporter_before_the_license() {
        let live = LiveSlot::default();
        let link = Link { live: live.clone(), streams: Vec::new(), ui_version: None, target: Target::Fake(Arc::default()), content_start_s: None };
        let r = PlayReport::new(link, Title::default());
        let t = Instant::now();
        r.tick_at(snap(0.0), t);
        assert!(r.lock().reporter.is_none());
        *live.lock().unwrap() = Some(LiveIds { xid: "x".into(), events_href: "h".into() });
        r.tick_at(snap(1.0), t + TICK_EVERY);
        assert_eq!(wait_sent(&r, 1), ["start"]);
        r.end();
        assert_eq!(wait_sent(&r, 3), ["start", "engage", "stop"]);
    }

    #[test]
    fn end_without_playback_sends_nothing() {
        // E123 or a cancelled start: no license, no tick.
        let r = PlayReport::new(Link::fake(), Title::default());
        let t0 = Instant::now();
        r.end();
        assert!(t0.elapsed() < Duration::from_millis(100));
        assert!(r.fake_sent().is_empty());
    }

    #[test]
    fn observer_gets_start_pause_end() {
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = Mutex::new(tx);
        let r = PlayReport::new(Link::observer(Arc::new(move |s| { let _ = tx.lock().unwrap().send(s); })), Title::default());
        let paused = Snapshot { paused: true, ..snap(3.0) };
        let ended = Snapshot { ended: true, ..snap(9.0) };
        for s in [snap(0.0), paused, ended] {
            r.tick(s);
        }
        r.end();
        r.tick(snap(10.0));
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), [snap(0.0), paused, ended]);
        assert!(r.wake_in().is_none());
    }
}
