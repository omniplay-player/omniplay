//! What a Netflix playback of the Windows build holds and how it ends (X1-windows-play,
//! REQ-XPL-034). Portable and without a request: it builds on every platform and its unit
//! tests run on Linux. `mfcontent` and `mfbrowse` (Windows only) use it.
//!
//! - [`Held`]: the progress report and the license of 1 key session. They end once, in this
//!   order: `engage` + `stop` queued, then the release. The caller closes the CDM session
//!   after that.
//! - [`run_sessions`]: after a sleep or a hardware context reset the key session is made
//!   again, with a new license, at the same position.
//! - [`wait_end`]: dropping a playback waits for a license request and its release.

use super::nfprobe::safe_error;
use crate::playreport::{PlayReport, Snapshot};
use anyhow::{bail, Result};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Sends the release request of 1 license. It may be called again when it failed.
pub type Release = Box<dyn FnMut() -> Result<()> + Send>;

/// After a sleep the network may not be back: a release that did not reach the server is sent
/// again, this many times in all.
pub const WAKE_RELEASE_TRIES: u32 = 4;
pub const WAKE_PAUSE: Duration = Duration::from_secs(3);

/// The progress report and the license of 1 key session. Drop ends both.
#[derive(Default)]
pub struct Held {
    report: Option<PlayReport>,
    release: Option<Release>,
    /// Set from before the license request until the license is released ([`wait_end`]).
    busy: Arc<AtomicBool>,
}

impl Held {
    pub fn new(busy: Arc<AtomicBool>) -> Held {
        Held { report: None, release: None, busy }
    }

    /// Call before the license request, then read the stop flag: a drop of the playback that
    /// does not see this sets its stop flag first, so no request is sent.
    pub fn requesting(&self) {
        self.busy.store(true, Ordering::SeqCst);
    }

    /// The license is in. `release`: `None` when the answer had no release link.
    pub fn licensed(&mut self, release: Option<Release>) {
        if release.is_none() {
            eprintln!("[mfplay] license has no release link");
        }
        self.release = release;
    }

    pub fn reporting(&mut self, report: PlayReport) {
        self.report = Some(report);
    }

    pub fn tick(&self, s: Snapshot) {
        if let Some(r) = &self.report {
            r.tick(s);
        }
    }

    /// Stop and release. Only the first call does anything.
    pub fn end(&mut self) {
        self.end_with(1, Duration::ZERO);
    }

    /// `end` with up to `tries` release requests, while they fail to reach the server.
    pub fn end_with(&mut self, tries: u32, pause: Duration) {
        if let Some(r) = self.report.take() {
            r.end();
        }
        if let Some(mut release) = self.release.take() {
            for n in 1.. {
                let Err(e) = release() else {
                    // `tools/nflease.py` reads this line.
                    eprintln!("[mfplay] license released");
                    break;
                };
                let e = format!("{e:#}");
                eprintln!("[mfplay] license release failed: {}", safe_error(&e));
                if n >= tries || !e.contains("request failed") {
                    break;
                }
                std::thread::sleep(pause);
            }
        }
        self.busy.store(false, Ordering::SeqCst);
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.end();
    }
}

/// Wait for the thread of a playback that was told to stop. `grace` for a thread without a
/// license (it may be in a request and then ends by itself), up to `limit` while `busy`.
/// False: the thread is still running.
pub fn wait_end(t: JoinHandle<()>, busy: &AtomicBool, grace: Duration, limit: Duration) -> bool {
    let start = Instant::now();
    while !t.is_finished() {
        let max = if busy.load(Ordering::SeqCst) { limit } else { grace };
        if start.elapsed() >= max {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = t.join();
    true
}

/// The errors of a lost hardware context (after sleep, a display or an adapter change):
/// `DRM_E_TEE_INVALID_HWDRM_STATE` and the DXGI device removed, hung and reset codes.
const RESET_CODES: [&str; 4] = ["0x8004CD12", "0x887A0005", "0x887A0006", "0x887A0007"];

/// Whether `error` (as `mfplay` writes it, with `code=0x...`) says the session is lost.
pub fn hardware_reset(error: &str) -> bool {
    RESET_CODES.iter().any(|c| error.contains(c))
}

/// What follows a hardware context reset at position `at`: a new session, or, at the end of
/// the film (`ended`), the end of the playback: no new license for nothing to play.
pub fn after_reset(ended: bool, at: f64) -> Outcome {
    if ended {
        Outcome::Ended("ended")
    } else {
        Outcome::Rebuild { at }
    }
}

/// Finds a sleep of the computer: the time since start counts it, the awake time does not.
pub struct SleepWatch {
    asleep_ms: u64,
}

/// A difference below this is clock noise.
const SLEPT_MS: u64 = 2000;

impl SleepWatch {
    /// `total_ms`: time since start with sleep. `awake_ms`: without.
    pub fn new(total_ms: u64, awake_ms: u64) -> SleepWatch {
        SleepWatch { asleep_ms: total_ms.saturating_sub(awake_ms) }
    }

    /// The computer slept since the last call.
    pub fn slept(&mut self, total_ms: u64, awake_ms: u64) -> bool {
        let now = total_ms.saturating_sub(awake_ms);
        let slept = now > self.asleep_ms + SLEPT_MS;
        self.asleep_ms = self.asleep_ms.max(now);
        slept
    }
}

/// How 1 key session ended. It has released its license when this is returned.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// The playback is over (`ended`, `Esc`, `Q`, `window`, `stop`).
    Ended(&'static str),
    /// The session is lost: make it again and go on from `at` seconds.
    Rebuild { at: f64 },
}

/// Each rebuild takes a license: a session that is lost again and again stops.
pub const MAX_REBUILDS: u32 = 3;

/// Play from `start`; `session` runs 1 key session from the position it gets.
pub fn run_sessions(start: f64, mut session: impl FnMut(f64, bool) -> Result<Outcome>) -> Result<&'static str> {
    let (mut at, mut rebuilds) = (start, 0);
    loop {
        match session(at, rebuilds > 0)? {
            Outcome::Ended(via) => return Ok(via),
            Outcome::Rebuild { at: p } => {
                if rebuilds == MAX_REBUILDS {
                    bail!("the playback session was lost {} times", rebuilds + 1);
                }
                rebuilds += 1;
                at = p;
                eprintln!("[mfplay] rebuild {rebuilds} at t={at:.1}: new session and license");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playreport::{Link, Title};
    use anyhow::anyhow;
    use std::sync::Mutex;

    type Log = Arc<Mutex<Vec<String>>>;

    /// A fake session: fake reports and a release that records what was sent before it.
    fn held(log: &Log, busy: &Arc<AtomicBool>) -> (Held, PlayReport) {
        let report = PlayReport::new(Link::fake(), Title { video_id: 1, ..Title::default() });
        let mut h = Held::new(busy.clone());
        h.requesting();
        let (l, r) = (log.clone(), report.clone());
        h.licensed(Some(Box::new(move || {
            crate::events::wait_sent();
            let mut l = l.lock().unwrap();
            l.extend(r.fake_sent());
            l.push("release".into());
            Ok(())
        })));
        h.reporting(report.clone());
        (h, report)
    }

    fn snap(pos: f64) -> Snapshot {
        Snapshot { position_s: Some(pos), ..Snapshot::default() }
    }

    fn sent(log: &Log) -> Vec<String> {
        log.lock().unwrap().clone()
    }

    /// REQ-XPL-034: start, keepAlive, stop, release, once, for the ways a playback ends.
    #[test]
    fn start_keepalive_stop_release() {
        let _one = crate::events::WAIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // 0: `end` (Esc, Q, window, stop, exit). 1: the film ends. 2: drop (error, panic).
        for way in 0..3 {
            let (log, busy) = (Log::default(), Arc::new(AtomicBool::new(false)));
            let (mut h, report) = held(&log, &busy);
            assert!(busy.load(Ordering::SeqCst));
            let t0 = Instant::now();
            report.tick_at(snap(1.0), t0);
            report.tick_at(snap(62.0), t0 + Duration::from_secs(61));
            match way {
                0 => h.end(),
                1 => {
                    report.tick_at(Snapshot { ended: true, ..snap(120.0) }, t0 + Duration::from_secs(120));
                    h.end();
                }
                _ => {
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                        let _h = h;
                        panic!("in the playback");
                    }));
                    assert!(r.is_err());
                    h = Held::default();
                }
            }
            h.end();
            drop(h);
            assert_eq!(sent(&log), ["start", "keepAlive", "engage", "stop", "release"], "way {way}");
            assert!(!busy.load(Ordering::SeqCst));
        }
    }

    #[test]
    fn release_before_the_first_frame_and_without_a_link() {
        let _one = crate::events::WAIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (log, busy) = (Log::default(), Arc::new(AtomicBool::new(false)));
        let (h, _) = held(&log, &busy);
        drop(h);
        assert_eq!(sent(&log), ["release"], "no frame: no progress events");
        let mut h = Held::new(busy.clone());
        h.requesting();
        h.licensed(None);
        h.end();
        assert!(!busy.load(Ordering::SeqCst));
    }

    #[test]
    fn a_release_that_did_not_reach_the_server_is_sent_again() {
        for (error, tries, want) in [("release request failed: offline", 4, 3), ("release request: HTTP 500", 4, 1), ("release request failed: offline", 1, 1)] {
            let calls = Arc::new(Mutex::new(0));
            let c = calls.clone();
            let mut h = Held::default();
            h.licensed(Some(Box::new(move || {
                let mut n = c.lock().unwrap();
                *n += 1;
                if *n < 3 { Err(anyhow!(error)) } else { Ok(()) }
            })));
            h.end_with(tries, Duration::ZERO);
            drop(h);
            assert_eq!(*calls.lock().unwrap(), want, "{error} {tries}");
        }
    }

    #[test]
    fn drop_waits_for_a_license_only() {
        let ms = Duration::from_millis;
        let slow = |t: u64, busy: &Arc<AtomicBool>| {
            let b = busy.clone();
            std::thread::spawn(move || {
                std::thread::sleep(ms(t));
                b.store(false, Ordering::SeqCst);
            })
        };
        let busy = Arc::new(AtomicBool::new(false));
        assert!(!wait_end(slow(500, &busy), &busy, ms(20), ms(5000)), "no license: left alone");
        let busy = Arc::new(AtomicBool::new(true));
        assert!(wait_end(slow(100, &busy), &busy, ms(20), ms(5000)), "license: waited for");
    }

    #[test]
    fn rebuild_at_the_same_position_with_a_limit() {
        let mut seen = Vec::new();
        let via = run_sessions(30.0, |at, again| {
            seen.push((at, again));
            Ok(if again { Outcome::Ended("Q") } else { Outcome::Rebuild { at: 95.0 } })
        });
        assert_eq!((via.unwrap(), seen), ("Q", vec![(30.0, false), (95.0, true)]));
        let mut n = 0;
        let r = run_sessions(0.0, |_, _| {
            n += 1;
            Ok(Outcome::Rebuild { at: 1.0 })
        });
        assert!(r.is_err());
        assert_eq!(n, MAX_REBUILDS + 1);
        assert!(run_sessions(0.0, |_, _| Err(anyhow!("no"))).is_err());
    }

    #[test]
    fn no_new_session_at_the_end_of_the_film() {
        assert!(matches!(after_reset(true, 733.5), Outcome::Ended("ended")));
        assert!(matches!(after_reset(false, 95.0), Outcome::Rebuild { at } if at == 95.0));
    }

    #[test]
    fn sleep_and_reset_are_found() {
        let mut w = SleepWatch::new(10_000, 9_000);
        assert!(!w.slept(70_000, 69_000), "a busy loop is not a sleep");
        assert!(w.slept(100_000, 69_500));
        assert!(!w.slept(101_000, 70_500), "once per sleep");
        assert!(hardware_reset("key update failed code=0x8004CD12"));
        assert!(hardware_reset("Append track 0 code=0x887A0005"));
        assert!(!hardware_reset("engine error 4 code=0xC00D36C4"));
    }
}
