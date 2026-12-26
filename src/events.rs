//! Playback progress events over MSL (B4): start, keepAlive, engage, stop.
//!
//! Protocol: B0 `docs/catalog/api.md` section 3 (timing 3.2, params 3.3). Wiring into the
//! play paths is B4-WIRE.
//!
//! - The caller builds one `Reporter` per playback, calls `tick` about once a second and
//!   `end` when playback stops. `wait_sent` waits for the last events after the playback
//!   screen has closed (TD-NF-FINISH-WAIT).
//! - Requests go out on one background thread with a queue of at most `QUEUE_CAP` events.
//!   When the queue is full the oldest event is dropped (one log line).
//! - A failed request writes one log line. No retry, playback goes on (REQ-BRW-052).
//! - Log lines name the event, the position and ok or a short reason. They never contain
//!   params, URLs, cookies or MSL fields (REQ-BRW-051, REQ-BRW-070).

use crate::msl::Msl;
use anyhow::Result;
use rand::Rng;
use serde_json::{json, Map, Value};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// `keepAlive` interval while playing.
pub const KEEPALIVE_EVERY: Duration = Duration::from_secs(60);
/// A pause longer than this sends `engage` + `stop`; playing again sends a new `start`.
pub const PAUSE_STOP_AFTER: Duration = Duration::from_secs(30 * 60);
/// Longest wait in `wait_sent` for queued events.
pub const FINISH_WAIT: Duration = Duration::from_secs(3);
/// Queue size (reference `msl/events_handler.py:42`).
pub const QUEUE_CAP: usize = 10;
/// From-start playback: a `start` before this position sends `position` 1 (B0 3.2).
const FROM_START_WINDOW_MS: u64 = 5000;

/// Sends one event. `Msl` in production (`MslSender`), a fake in tests.
pub trait Sender: Send + 'static {
    fn send(&self, event: &str, params: &Value) -> Result<()>;
}

/// Production sender: `Msl::event` to the manifest's `links.events.href`.
pub struct MslSender {
    pub msl: Arc<Msl>,
    /// Manifest `links.events.href`.
    pub href: String,
}

impl Sender for MslSender {
    fn send(&self, event: &str, params: &Value) -> Result<()> {
        self.msl.event(event, &self.href, params.clone())
    }
}

/// Fixed for one playback. Optional fields that are `None` are left out of the params.
#[derive(Clone, Default)]
pub struct Session {
    /// Same xid as the manifest and license requests.
    pub xid: String,
    /// Played video id (`uiplaycontext.video_id`).
    pub video_id: u64,
    /// `trackId_jaw` (movie) or `trackId_jawEpisode` (episode), from `catalog::Details::track_id`.
    pub track_id: Option<u64>,
    /// `requestId`, from `catalog::Details::request_id`.
    pub request_id: Option<String>,
    /// `/browse` `uiVersion` (`msl::Site::ui_version`).
    pub ui_version: Option<String>,
    /// The title is in My List (`uiplaycontext.location` = `MyListAsGallery`).
    pub in_my_list: bool,
    /// Position playback started at, ms. 0 = from the start (then the first `start` before
    /// 5 s sends `position` 1).
    pub start_position_ms: u64,
}

/// Current streams, from the manifest. `None` fields are left out of the params.
#[derive(Clone, Default, PartialEq)]
pub struct Streams {
    /// `video_tracks[].new_track_id`.
    pub video_track_id: Option<String>,
    /// `downloadable_id` of the playing video stream.
    pub video_downloadable_id: Option<String>,
    /// `audio_tracks[].new_track_id` of the playing audio track.
    pub audio_track_id: Option<String>,
    /// `downloadable_id` of the playing audio stream.
    pub audio_downloadable_id: Option<String>,
    /// `new_track_id` of the `isNoneTrack` text track.
    pub text_track_id: Option<String>,
}

/// One tick of player state.
#[derive(Clone, Default)]
pub struct Input {
    pub position_ms: u64,
    pub paused: bool,
    /// A seek happened since the previous tick.
    pub seeked: bool,
    /// Playback reached the end.
    pub ended: bool,
    pub streams: Streams,
}

type Log = Arc<dyn Fn(&str) + Send + Sync>;

struct Job {
    event: &'static str,
    position_s: u64,
    params: Value,
}

#[derive(Default)]
struct Queue {
    jobs: VecDeque<Job>,
    /// The worker is sending a job.
    busy: bool,
    /// No more jobs: the worker exits when the queue is empty.
    closed: bool,
}

struct Shared {
    q: Mutex<Queue>,
    cv: Condvar,
    log: Log,
}

impl Shared {
    fn lock(&self) -> std::sync::MutexGuard<'_, Queue> {
        self.q.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn worker(shared: Arc<Shared>, sender: impl Sender) {
    loop {
        let job = {
            let mut q = shared.lock();
            while q.jobs.is_empty() && !q.closed {
                q = shared.cv.wait(q).unwrap_or_else(|e| e.into_inner());
            }
            let Some(job) = q.jobs.pop_front() else { break };
            q.busy = true;
            job
        };
        let line = match sender.send(job.event, &job.params) {
            Ok(()) => format!("[events] {} position={} ok", job.event, job.position_s),
            Err(e) => format!("[events] {} position={} failed: {}", job.event, job.position_s, reason(&e)),
        };
        (shared.log)(&line);
        shared.lock().busy = false;
        shared.cv.notify_all();
    }
}

/// Short failure reason for the log. Never the error text itself: transport errors carry
/// the URL with its query, MSL and Netflix errors carry response fields.
fn reason(e: &anyhow::Error) -> String {
    let s = format!("{e:#}");
    if s.contains("injected network error") {
        return "injected network error".into();
    }
    if s.contains("timed out") {
        return "timeout".into();
    }
    if let Some(i) = s.find("HTTP ")
        && let Some(code) = s.get(i + 5..i + 8)
        && code.bytes().all(|b| b.is_ascii_digit())
    {
        return format!("HTTP {code}");
    }
    let r = if s.contains("MSL error") {
        "MSL error"
    } else if s.contains("Netflix error") {
        "Netflix error"
    } else if s.contains("request failed") {
        "network error"
    } else {
        "bad response"
    };
    r.into()
}

/// Decides the events for one playback and queues them. See the module doc.
pub struct Reporter {
    session: Session,
    /// `sessionId` and `appId`.
    session_id: String,
    shared: Arc<Shared>,
    /// `clientTime` = `unix0_ms` + time since `t0` (one clock for timing and params).
    t0: Instant,
    unix0_ms: u64,
    /// `start` sent and no `stop` since.
    started: bool,
    session_start_ms: Option<u64>,
    session_params: Option<Value>,
    /// The first `playTimes` (duration = position - 1) went out.
    play_times_init: bool,
    last_keepalive: Instant,
    paused_since: Option<Instant>,
    /// Ended or finished: no more events.
    done: bool,
    last: Input,
}

/// `sessionId`: unix seconds * 10000 + a random `r` in 1..=10001. `r` >= 10000 carries into
/// the next second.
fn session_id(secs: u64, r: u64) -> u64 {
    secs * 10000 + r
}

impl Reporter {
    /// Log lines go to stderr.
    pub fn new(session: Session, sender: impl Sender) -> Reporter {
        Self::with_log(session, sender, Arc::new(|l: &str| eprintln!("{l}")))
    }

    fn with_log(session: Session, sender: impl Sender, log: Log) -> Reporter {
        let shared = Arc::new(Shared { q: Mutex::new(Queue::default()), cv: Condvar::new(), log });
        let s2 = shared.clone();
        std::thread::Builder::new()
            .name("events".into())
            .spawn(move || worker(s2, sender))
            .expect("spawn events thread");
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let session_id = session_id(now.as_secs(), rand::thread_rng().gen_range(1..=10001u64));
        let t0 = Instant::now();
        Reporter {
            session,
            session_id: session_id.to_string(),
            shared,
            t0,
            unix0_ms: now.as_millis() as u64,
            started: false,
            session_start_ms: None,
            session_params: None,
            play_times_init: false,
            last_keepalive: t0,
            paused_since: None,
            done: false,
            last: Input::default(),
        }
    }

    /// Call about once a second with the current player state. Never blocks on the network.
    pub fn tick(&mut self, input: &Input) {
        self.tick_at(input, Instant::now());
    }

    /// Call when playback stops: queues `engage` + `stop` (when a `start` is open) at the last
    /// ticked position and closes the queue; no wait (TD-NF-FINISH-WAIT). `wait_sent` waits
    /// for the events to go out.
    pub fn end(mut self) {
        let shared = self.close();
        ENDED.lock().unwrap_or_else(|e| e.into_inner()).push(shared);
    }

    /// `end` without the program-wide list: the queue of this `Reporter`, closed.
    fn close(&mut self) -> Arc<Shared> {
        if !self.done {
            let last = self.last.clone();
            self.stop_pair(&last, Instant::now());
            self.done = true;
        }
        self.shared.lock().closed = true;
        self.shared.cv.notify_all();
        self.shared.clone()
    }

    pub(crate) fn tick_at(&mut self, input: &Input, now: Instant) {
        if self.done {
            return;
        }
        self.last = input.clone();
        if input.ended {
            self.stop_pair(input, now);
            self.done = true;
            return;
        }
        let mut engaged = false;
        if input.seeked && self.started {
            self.emit("engage", input, now);
            engaged = true;
        }
        if input.paused {
            match self.paused_since {
                None => {
                    self.paused_since = Some(now);
                    if self.started && !engaged {
                        self.emit("engage", input, now);
                    }
                }
                Some(t) if now.duration_since(t) > PAUSE_STOP_AFTER => self.stop_pair(input, now),
                Some(_) => {}
            }
            return;
        }
        // Resume sends nothing. keepAlive counts play time only: skip the pause.
        if let Some(t) = self.paused_since.take() {
            self.last_keepalive += now.duration_since(t);
        }
        if !self.started {
            self.emit("start", input, now);
            self.started = true;
            self.last_keepalive = now;
        } else if now.duration_since(self.last_keepalive) >= KEEPALIVE_EVERY {
            self.emit("keepAlive", input, now);
            self.last_keepalive = now;
        }
    }

    /// `engage` then `stop`, when a `start` is open.
    fn stop_pair(&mut self, input: &Input, now: Instant) {
        if self.started {
            self.emit("engage", input, now);
            self.emit("stop", input, now);
            self.started = false;
        }
    }

    fn emit(&mut self, event: &'static str, input: &Input, now: Instant) {
        let params = self.params(event, input, now);
        self.push(Job { event, position_s: input.position_ms / 1000, params });
    }

    fn push(&self, job: Job) {
        let mut q = self.shared.lock();
        if q.jobs.len() >= QUEUE_CAP
            && let Some(old) = q.jobs.pop_front()
        {
            (self.shared.log)(&format!("[events] queue full: dropped {} position={}", old.event, old.position_s));
        }
        q.jobs.push_back(job);
        self.shared.cv.notify_all();
    }

    /// Params per B0 3.3.
    fn params(&mut self, event: &str, input: &Input, now: Instant) -> Value {
        let s = &self.session;
        let client_ms = self.unix0_ms + now.duration_since(self.t0).as_millis() as u64;
        let start_ms = *self.session_start_ms.get_or_insert(client_ms);
        let position = if event == "start" && s.start_position_ms == 0 && input.position_ms < FROM_START_WINDOW_MS {
            1
        } else {
            input.position_ms
        };
        let played = if self.play_times_init {
            input.position_ms
        } else {
            self.play_times_init = true;
            position.saturating_sub(1)
        };
        let st = &input.streams;
        let dl = |id: &Option<String>| match id {
            Some(id) => json!([{"downloadableId": id, "duration": played}]),
            None => json!([]),
        };
        let session_params = self.session_params.get_or_insert_with(|| {
            let mut ctx = Map::new();
            ctx.insert("lolomo_id".into(), json!("unknown"));
            ctx.insert("location".into(), json!(if s.in_my_list { "MyListAsGallery" } else { "browseTitles" }));
            ctx.insert("rank".into(), json!(0));
            ctx.insert("row".into(), json!(0));
            if let Some(r) = &s.request_id {
                ctx.insert("request_id".into(), json!(r));
            }
            if let Some(t) = s.track_id {
                ctx.insert("track_id".into(), json!(t));
            }
            ctx.insert("video_id".into(), json!(s.video_id));
            let mut sp = json!({
                "isUIAutoPlay": false,
                "supportsPreReleasePin": true,
                "supportsWatermark": true,
                "preferUnletterboxed": false,
                "uiplaycontext": ctx,
            });
            if let Some(v) = &s.ui_version {
                sp["uiVersion"] = json!(v);
            }
            sp
        });
        let mut p = Map::new();
        p.insert("event".into(), json!(event));
        p.insert("xid".into(), json!(s.xid));
        p.insert("position".into(), json!(position));
        p.insert("clientTime".into(), json!(client_ms));
        p.insert("sessionStartTime".into(), json!(start_ms));
        for (k, v) in [("videoTrackId", &st.video_track_id), ("audioTrackId", &st.audio_track_id), ("timedTextTrackId", &st.text_track_id)] {
            if let Some(v) = v {
                p.insert(k.into(), json!(v));
            }
        }
        if let Some(t) = s.track_id {
            p.insert("trackId".into(), json!(t.to_string()));
        }
        p.insert("sessionId".into(), json!(self.session_id));
        p.insert("appId".into(), json!(self.session_id));
        p.insert(
            "playTimes".into(),
            json!({"total": played, "audio": dl(&st.audio_downloadable_id), "video": dl(&st.video_downloadable_id), "text": []}),
        );
        p.insert("sessionParams".into(), session_params.clone());
        if event == "engage" {
            p.insert("action".into(), json!("User_Interaction"));
        }
        Value::Object(p)
    }
}

/// The queues of the ended `Reporter`s (`Reporter::end`) that `wait_sent` has not waited for yet.
static ENDED: Mutex<Vec<Arc<Shared>>> = Mutex::new(Vec::new());

/// The tests that call `wait_sent`: one at a time (`ENDED` is one list for the program).
#[cfg(test)]
pub(crate) static WAIT_LOCK: Mutex<()> = Mutex::new(());

/// Wait at most `FINISH_WAIT` in all for the last events of every ended `Reporter`. Called after
/// the playback screen has closed: before the next playback starts and before the program ends
/// (`omniplay play`, `omniplay browse`), so `stop` goes out before the next `start`
/// (TD-NF-FINISH-WAIT, as `disney_play::wait_sent`). Returns false when events were still unsent
/// at the deadline (they may still go out). No ended `Reporter`: returns at once, no log line.
pub fn wait_sent() -> bool {
    let ended = std::mem::take(&mut *ENDED.lock().unwrap_or_else(|e| e.into_inner()));
    wait_all(&ended, FINISH_WAIT)
}

/// `wait_sent` for the queues `ended`, at most `wait` in all. Logs one `not sent` line per queue
/// with events left, then one `waited` line.
fn wait_all(ended: &[Arc<Shared>], wait: Duration) -> bool {
    let Some(first) = ended.first() else { return true };
    let t = Instant::now();
    let deadline = t + wait;
    let mut all_sent = true;
    for s in ended {
        let mut q = s.lock();
        while !q.jobs.is_empty() || q.busy {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                let n = q.jobs.len() + usize::from(q.busy);
                drop(q);
                (s.log)(&format!("[events] finish: {n} event(s) not sent after {} s", wait.as_secs()));
                all_sent = false;
                break;
            }
            q = s.cv.wait_timeout(q, left).unwrap_or_else(|e| e.into_inner()).0;
        }
    }
    (first.log)(&format!("[events] finish: waited {} ms for the last events", t.elapsed().as_millis()));
    all_sent
}

impl Drop for Reporter {
    /// Without `end`: stop the worker after the queued events, do not wait.
    fn drop(&mut self) {
        self.shared.lock().closed = true;
        self.shared.cv.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::bail;
    use std::sync::mpsc;

    type Sent = Arc<Mutex<Vec<(String, Value)>>>;

    /// Records events. `fail` lists events (by order, 0-based) that return an error.
    struct Fake {
        sent: Sent,
        fail: Vec<usize>,
        err: String,
    }

    impl Sender for Fake {
        fn send(&self, event: &str, params: &Value) -> Result<()> {
            let mut s = self.sent.lock().unwrap();
            let n = s.len();
            s.push((event.to_string(), params.clone()));
            if self.fail.contains(&n) {
                bail!("{}", self.err);
            }
            Ok(())
        }
    }

    /// Blocks every send until `release` gets a message (or is dropped). Signals `entered`.
    struct Stuck {
        entered: mpsc::Sender<String>,
        release: Mutex<mpsc::Receiver<()>>,
    }

    impl Sender for Stuck {
        fn send(&self, event: &str, _: &Value) -> Result<()> {
            let _ = self.entered.send(event.to_string());
            let _ = self.release.lock().unwrap().recv();
            Ok(())
        }
    }

    struct T {
        r: Reporter,
        sent: Sent,
        logs: Arc<Mutex<Vec<String>>>,
        now: Instant,
    }

    fn session() -> Session {
        Session {
            xid: "171234567890123456".into(),
            video_id: 80000001,
            track_id: Some(14170286),
            request_id: Some("req-1".into()),
            ui_version: Some("shakti-v1".into()),
            in_my_list: false,
            start_position_ms: 0,
        }
    }

    fn streams(n: u32) -> Streams {
        Streams {
            video_track_id: Some(format!("V{n}")),
            video_downloadable_id: Some(format!("vd{n}")),
            audio_track_id: Some(format!("A{n}")),
            audio_downloadable_id: Some(format!("ad{n}")),
            text_track_id: Some("T0".into()),
        }
    }

    fn logger() -> (Arc<Mutex<Vec<String>>>, Log) {
        let logs = Arc::new(Mutex::new(Vec::new()));
        let l2 = logs.clone();
        (logs, Arc::new(move |l: &str| l2.lock().unwrap().push(l.to_string())))
    }

    fn setup_with(s: Session, fail: Vec<usize>, err: &str) -> T {
        let sent: Sent = Arc::default();
        let (logs, log) = logger();
        let r = Reporter::with_log(s, Fake { sent: sent.clone(), fail, err: err.into() }, log);
        let now = r.t0;
        T { r, sent, logs, now }
    }

    fn setup() -> T {
        setup_with(session(), vec![], "")
    }

    fn play(pos_s: u64) -> Input {
        Input { position_ms: pos_s * 1000, streams: streams(1), ..Input::default() }
    }

    impl T {
        /// Tick at `at_s` seconds after the reporter was made.
        fn tick(&mut self, at_s: u64, i: Input) {
            self.r.tick_at(&i, self.now + Duration::from_secs(at_s));
        }
        /// Wait for the queue, then the event names sent so far.
        fn events(&mut self) -> Vec<String> {
            self.drain();
            self.sent.lock().unwrap().iter().map(|(e, _)| e.clone()).collect()
        }
        fn params(&mut self) -> Vec<Value> {
            self.drain();
            self.sent.lock().unwrap().iter().map(|(_, p)| p.clone()).collect()
        }
        /// `end` and `wait_sent` for this reporter only (not the program-wide list).
        fn end_wait(&mut self) -> bool {
            wait_all(&[self.r.close()], FINISH_WAIT)
        }
        fn drain(&self) {
            let mut q = self.r.shared.lock();
            while !q.jobs.is_empty() || q.busy {
                q = self.r.shared.cv.wait_timeout(q, Duration::from_millis(100)).unwrap().0;
            }
        }
    }

    // --- Timing table (B0 3.2), one test per row ---

    #[test]
    fn first_tick_sends_start() {
        let mut t = setup();
        t.tick(0, play(0));
        t.tick(1, play(1));
        assert_eq!(t.events(), ["start"]);
    }

    #[test]
    fn keepalive_every_60_s() {
        let mut t = setup();
        for s in 0..=125 {
            t.tick(s, play(s));
        }
        assert_eq!(t.events(), ["start", "keepAlive", "keepAlive"]);
        let p = t.params();
        assert_eq!((p[1]["position"].as_u64(), p[2]["position"].as_u64()), (Some(60_000), Some(120_000)));
    }

    #[test]
    fn pause_sends_one_engage_resume_sends_nothing() {
        let mut t = setup();
        t.tick(0, play(0));
        t.tick(10, Input { paused: true, ..play(10) });
        t.tick(11, Input { paused: true, ..play(10) });
        t.tick(20, play(10));
        t.tick(21, play(11));
        assert_eq!(t.events(), ["start", "engage"]);
        assert_eq!(t.params()[1]["action"], "User_Interaction");
        assert!(t.params()[0].get("action").is_none());
    }

    #[test]
    fn resume_after_long_pause_sends_nothing_and_keepalive_counts_play_time() {
        let mut t = setup();
        t.tick(0, play(0));
        t.tick(10, Input { paused: true, ..play(10) });
        t.tick(100, Input { paused: true, ..play(10) });
        // Paused 90 s (over 60 s, under 30 min). The resume tick sends nothing.
        t.tick(100, play(10));
        assert_eq!(t.events(), ["start", "engage"]);
        // Played 10 s before the pause: keepAlive after 50 s more play time (t=150), not before.
        for s in 101..150 {
            t.tick(s, play(s - 90));
        }
        assert_eq!(t.events(), ["start", "engage"]);
        t.tick(150, play(60));
        assert_eq!(t.events(), ["start", "engage", "keepAlive"]);
        assert_eq!(t.params()[2]["position"], 60_000);
        // Next keepAlive 60 s of play later.
        t.tick(209, play(119));
        assert_eq!(t.events().len(), 3);
        t.tick(210, play(120));
        assert_eq!(t.events(), ["start", "engage", "keepAlive", "keepAlive"]);
    }

    #[test]
    fn seek_sends_engage() {
        let mut t = setup();
        t.tick(0, play(0));
        t.tick(5, Input { seeked: true, ..play(300) });
        // Seek while paused: one engage for the pause, one for the seek.
        t.tick(6, Input { paused: true, ..play(300) });
        t.tick(7, Input { paused: true, seeked: true, ..play(400) });
        assert_eq!(t.events(), ["start", "engage", "engage", "engage"]);
        assert_eq!(t.params()[1]["position"], 300_000);
        assert_eq!(t.params()[3]["position"], 400_000);
    }

    #[test]
    fn end_sends_engage_then_stop_once() {
        let mut t = setup();
        t.tick(0, play(0));
        t.tick(30, Input { ended: true, ..play(30) });
        t.tick(31, play(31));
        assert_eq!(t.events(), ["start", "engage", "stop"]);
        assert!(t.end_wait());
        assert_eq!(t.events().len(), 3, "finish after end sends nothing more");
    }

    #[test]
    fn finish_sends_engage_then_stop() {
        let mut t = setup();
        t.tick(0, play(0));
        t.tick(42, play(42));
        assert!(t.end_wait());
        assert_eq!(t.events(), ["start", "engage", "stop"]);
        assert_eq!(t.params()[2]["position"], 42_000);
        assert_eq!(t.logs.lock().unwrap()[..3], [
            "[events] start position=0 ok",
            "[events] engage position=42 ok",
            "[events] stop position=42 ok"
        ]);
    }

    #[test]
    fn finish_without_start_sends_nothing() {
        let mut t = setup();
        t.tick(0, Input { paused: true, ..play(0) });
        assert!(t.end_wait());
        assert!(t.events().is_empty());
    }

    #[test]
    fn long_pause_stops_and_resume_restarts() {
        let mut t = setup();
        t.tick(0, play(0));
        t.tick(100, Input { paused: true, ..play(100) });
        t.tick(100 + 1800, Input { paused: true, ..play(100) });
        assert_eq!(t.events(), ["start", "engage"], "30 min exactly is not over");
        t.tick(100 + 1801, Input { paused: true, ..play(100) });
        t.tick(100 + 1900, Input { paused: true, ..play(100) });
        assert_eq!(t.events(), ["start", "engage", "engage", "stop"]);
        // Resume: new start (position is the real one, not 1).
        t.tick(2000, play(100));
        t.tick(2001, play(101));
        assert_eq!(t.events(), ["start", "engage", "engage", "stop", "start"]);
        assert_eq!(t.params()[4]["position"], 100_000);
        // Same session ids and start time after the restart.
        let p = t.params();
        assert_eq!(p[4]["sessionId"], p[0]["sessionId"]);
        assert_eq!(p[4]["sessionStartTime"], p[0]["sessionStartTime"]);
        // keepAlive counts from the new start.
        t.tick(2059, play(159));
        t.tick(2060, play(160));
        assert_eq!(t.events().last().unwrap(), "keepAlive");
        assert_eq!(t.events().len(), 6);
    }

    // --- position rule ---

    #[test]
    fn start_position_from_beginning_is_1() {
        let mut t = setup();
        t.tick(0, play(4));
        assert_eq!(t.params()[0]["position"], 1);
        let mut t = setup();
        t.tick(0, play(5));
        assert_eq!(t.params()[0]["position"], 5000, "5 s and later: real position");
    }

    #[test]
    fn start_position_from_bookmark_is_real() {
        let mut t = setup_with(Session { start_position_ms: 600_000, ..session() }, vec![], "");
        t.tick(0, Input { position_ms: 2000, ..play(0) });
        assert_eq!(t.params()[0]["position"], 2000);
    }

    // --- playTimes ---

    #[test]
    fn play_times_first_and_later() {
        let mut t = setup();
        t.tick(0, play(0));
        t.tick(60, play(60));
        let p = t.params();
        let first = &p[0]["playTimes"];
        assert_eq!(first["total"], 0, "first: position (1) - 1");
        assert_eq!(first["video"], json!([{"downloadableId": "vd1", "duration": 0}]));
        assert_eq!(first["audio"], json!([{"downloadableId": "ad1", "duration": 0}]));
        assert_eq!(first["text"], json!([]));
        let later = &p[1]["playTimes"];
        assert_eq!(later["total"], 60_000);
        assert_eq!(later["video"][0]["duration"], 60_000);
        assert_eq!(later["audio"][0]["duration"], 60_000);
        // From a bookmark: first is position - 1.
        let mut t = setup_with(Session { start_position_ms: 600_000, ..session() }, vec![], "");
        t.tick(0, play(600));
        assert_eq!(t.params()[0]["playTimes"]["total"], 599_999);
    }

    #[test]
    fn stream_change_updates_ids() {
        let mut t = setup();
        t.tick(0, play(0));
        t.tick(30, Input { streams: streams(2), ..play(30) });
        t.tick(60, Input { streams: streams(2), ..play(60) });
        let p = t.params();
        assert_eq!((p[0]["videoTrackId"].as_str(), p[0]["audioTrackId"].as_str()), (Some("V1"), Some("A1")));
        assert_eq!((p[1]["videoTrackId"].as_str(), p[1]["audioTrackId"].as_str()), (Some("V2"), Some("A2")));
        assert_eq!(p[1]["playTimes"]["video"][0]["downloadableId"], "vd2");
        assert_eq!(p[1]["playTimes"]["audio"][0]["downloadableId"], "ad2");
        assert_eq!(p[1]["timedTextTrackId"], "T0");
    }

    // --- params ---

    fn unix_secs() -> u64 {
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
    }

    #[test]
    fn session_id_range() {
        assert_eq!(session_id(1_798_304_839, 1), 17_983_048_390_001);
        assert_eq!(session_id(1_798_304_839, 10001), 17_983_048_400_001);
    }

    #[test]
    fn params_full() {
        let before = unix_secs();
        let mut t = setup_with(Session { in_my_list: true, ..session() }, vec![], "");
        t.tick(0, play(0));
        t.tick(10, Input { paused: true, ..play(10) });
        let p = t.params();
        let after = unix_secs();
        let keys: Vec<&str> = p[0].as_object().unwrap().keys().map(String::as_str).collect();
        let mut want = vec![
            "event", "xid", "position", "clientTime", "sessionStartTime", "videoTrackId", "audioTrackId",
            "timedTextTrackId", "trackId", "sessionId", "appId", "playTimes", "sessionParams",
        ];
        want.sort();
        let mut keys_sorted = keys.clone();
        keys_sorted.sort();
        assert_eq!(keys_sorted, want);
        assert_eq!(p[0]["xid"], "171234567890123456");
        assert_eq!(p[0]["trackId"], "14170286");
        assert_eq!(p[0]["sessionId"], p[0]["appId"]);
        let sid: u64 = p[0]["sessionId"].as_str().unwrap().parse().unwrap();
        assert!(before * 10000 < sid && sid <= after * 10000 + 10001, "sessionId {sid}, {before}..={after}");
        assert_eq!(p[0]["sessionStartTime"], p[0]["clientTime"]);
        assert_eq!(p[1]["sessionStartTime"], p[0]["clientTime"]);
        assert_eq!(p[1]["clientTime"].as_u64().unwrap() - p[0]["clientTime"].as_u64().unwrap(), 10_000);
        assert_eq!(
            p[0]["sessionParams"],
            json!({
                "isUIAutoPlay": false, "supportsPreReleasePin": true, "supportsWatermark": true,
                "preferUnletterboxed": false, "uiVersion": "shakti-v1",
                "uiplaycontext": {"lolomo_id": "unknown", "location": "MyListAsGallery", "rank": 0, "row": 0,
                                  "request_id": "req-1", "track_id": 14170286, "video_id": 80000001}
            })
        );
        assert_eq!(p[1]["sessionParams"], p[0]["sessionParams"]);
    }

    #[test]
    fn params_leave_out_what_the_caller_did_not_give() {
        let mut t = setup_with(Session { xid: "1".into(), video_id: 7, ..Session::default() }, vec![], "");
        t.tick(0, Input { position_ms: 0, ..Input::default() });
        let p = &t.params()[0];
        let mut keys: Vec<&str> = p.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort();
        assert_eq!(keys, ["appId", "clientTime", "event", "playTimes", "position", "sessionId", "sessionParams", "sessionStartTime", "xid"]);
        assert_eq!(p["playTimes"], json!({"total": 0, "audio": [], "video": [], "text": []}));
        assert_eq!(
            p["sessionParams"],
            json!({
                "isUIAutoPlay": false, "supportsPreReleasePin": true, "supportsWatermark": true, "preferUnletterboxed": false,
                "uiplaycontext": {"lolomo_id": "unknown", "location": "browseTitles", "rank": 0, "row": 0, "video_id": 7}
            })
        );
    }

    // --- queue and failures ---

    #[test]
    fn queue_full_drops_oldest() {
        let (entered_tx, entered) = mpsc::channel();
        let (release, release_rx) = mpsc::channel();
        let (logs, log) = logger();
        let mut r = Reporter::with_log(session(), Stuck { entered: entered_tx, release: Mutex::new(release_rx) }, log);
        let t0 = r.t0;
        r.tick_at(&play(0), t0);
        assert_eq!(entered.recv_timeout(Duration::from_secs(2)).unwrap(), "start");
        // Worker is stuck on start. 12 more events: the queue keeps the last 10.
        for k in 1..=12u64 {
            r.tick_at(&play(60 * k), t0 + Duration::from_secs(60 * k));
        }
        assert_eq!(r.shared.lock().jobs.len(), QUEUE_CAP);
        let first_kept = r.shared.lock().jobs.front().unwrap().position_s;
        assert_eq!(first_kept, 180);
        let dropped: Vec<String> = logs.lock().unwrap().iter().filter(|l| l.contains("queue full")).cloned().collect();
        assert_eq!(dropped, ["[events] queue full: dropped keepAlive position=60", "[events] queue full: dropped keepAlive position=120"]);
        for _ in 0..=QUEUE_CAP {
            release.send(()).unwrap();
        }
        let mut got = Vec::new();
        while let Ok(e) = entered.recv_timeout(Duration::from_secs(2)) {
            got.push(e);
            if got.len() == QUEUE_CAP {
                break;
            }
        }
        assert_eq!(got.len(), QUEUE_CAP);
        drop(release);
    }

    #[test]
    fn failure_does_not_stop_later_events() {
        let secret = "site request failed: https://www.netflix.com/msl/playapi/cadmium/event/1?reqAttempt=1&reqName=events%2Fstart&uiversion=vabc: \
                      Connection refused; Cookie NetflixId=abc; SecureNetflixId=def; nfvdid=ghi; mastertoken tokendata keyrequestdata userauthdata";
        let mut t = setup_with(session(), vec![0], secret);
        t.tick(0, play(0));
        t.tick(60, play(60));
        t.tick(70, Input { seeked: true, ..play(200) });
        assert_eq!(t.events(), ["start", "keepAlive", "engage"]);
        let logs = t.logs.lock().unwrap().clone();
        assert_eq!(logs, [
            "[events] start position=0 failed: network error",
            "[events] keepAlive position=60 ok",
            "[events] engage position=200 ok"
        ]);
        for l in &logs {
            for bad in ["NetflixId", "SecureNetflixId", "nfvdid", "mastertoken", "tokendata", "keyrequestdata", "userauthdata", "?", "reqName", "171234567890123456", "req-1"] {
                assert!(!l.contains(bad), "{l:?} contains {bad:?}");
            }
        }
    }

    #[test]
    fn failure_reasons() {
        let r = |s: &str| reason(&anyhow::anyhow!("{s}"));
        assert_eq!(r("event request failed: injected network error (msl)"), "injected network error");
        assert_eq!(r("event request timed out: https://x/?a=b: timed out reading response"), "timeout");
        assert_eq!(r("event request: HTTP 403: <html>NetflixId</html>"), "HTTP 403");
        assert_eq!(r("HTTP/1.1 garbage"), "bad response");
        assert_eq!(r("ends with HTTP 5"), "bad response");
        assert_eq!(r("MSL error: {\"errormsg\":\"x\",\"mastertoken\":1}"), "MSL error");
        assert_eq!(r("Netflix error: {\"code\":1}"), "Netflix error");
        assert_eq!(r("parse MSL payload: EOF"), "bad response");
    }

    #[test]
    fn wait_returns_in_3_s_when_sender_is_stuck() {
        let (entered_tx, entered) = mpsc::channel();
        let (release, release_rx) = mpsc::channel::<()>();
        let (logs, log) = logger();
        let mut r = Reporter::with_log(session(), Stuck { entered: entered_tx, release: Mutex::new(release_rx) }, log);
        r.tick(&play(0));
        entered.recv_timeout(Duration::from_secs(2)).unwrap();
        let t0 = Instant::now();
        let ok = wait_all(&[r.close()], FINISH_WAIT);
        let dt = t0.elapsed();
        eprintln!("wait returned after {dt:?}");
        assert!(!ok);
        assert!(dt >= Duration::from_millis(2900) && dt < Duration::from_millis(3500), "{dt:?}");
        let logs = logs.lock().unwrap();
        assert_eq!(logs[logs.len() - 2], "[events] finish: 3 event(s) not sent after 3 s");
        assert!(logs[logs.len() - 1].starts_with("[events] finish: waited 3"), "{logs:?}");
        drop(release);
    }

    /// Sends each event after `delay`.
    struct Slow {
        delay: Duration,
        sent: Arc<Mutex<Vec<String>>>,
    }

    impl Sender for Slow {
        fn send(&self, event: &str, _: &Value) -> Result<()> {
            std::thread::sleep(self.delay);
            self.sent.lock().unwrap().push(event.to_string());
            Ok(())
        }
    }

    /// TD-NF-FINISH-WAIT: `end` does not wait for a slow sender; `wait_sent` waits for the
    /// events, at most `FINISH_WAIT` in all, and they go out.
    #[test]
    fn end_does_not_wait_wait_sent_does() {
        let _g = WAIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let sent = Arc::new(Mutex::new(Vec::new()));
        let mut r = Reporter::with_log(session(), Slow { delay: Duration::from_millis(400), sent: sent.clone() }, logger().1);
        r.tick(&play(0));
        let t = Instant::now();
        r.end();
        assert!(t.elapsed() < Duration::from_millis(50), "end waited {:?}", t.elapsed());
        assert!(wait_sent());
        // start, engage, stop: 3 x 400 ms from the first tick.
        assert!(t.elapsed() >= Duration::from_millis(700) && t.elapsed() < FINISH_WAIT, "{:?}", t.elapsed());
        assert_eq!(*sent.lock().unwrap(), ["start", "engage", "stop"]);
        // Nothing ended: returns at once, no log line (other tests may end reporters at any
        // time, so not checked through `wait_sent`).
        let t = Instant::now();
        assert!(wait_all(&[], FINISH_WAIT));
        assert!(t.elapsed() < Duration::from_millis(50));
        // A sender slower than `FINISH_WAIT`: the wait stops at `FINISH_WAIT`.
        let mut r = Reporter::with_log(session(), Slow { delay: Duration::from_secs(5), sent: Arc::default() }, logger().1);
        r.tick(&play(0));
        let t = Instant::now();
        r.end();
        assert!(t.elapsed() < Duration::from_millis(50), "end waited {:?}", t.elapsed());
        assert!(!wait_sent());
        let e = t.elapsed();
        assert!(e >= FINISH_WAIT - Duration::from_millis(50) && e < FINISH_WAIT + Duration::from_secs(1), "{e:?}");
    }
}
