//! Where a YouTube video starts and how much of it is watched (REQ-YT-160, 161, 163, 164).
//!
//! `Positions` holds the stop positions of this run. It is in memory only: nothing here writes a
//! file or sends a request, and the values end with the process.

use std::collections::HashMap;

/// A position in the last seconds of a video starts from 0 (REQ-YT-093, REQ-YT-160 (d)).
const END_SECS: f64 = 5.0;

/// The progress fields the service gave for a video. The default (all empty) is a video that is
/// opened by id, without a card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Served {
    /// `startTimeSeconds` of the card.
    pub resume_secs: Option<u64>,
    /// `startPercent` or `percentDurationWatched` of the card, 0..=100.
    pub progress_pct: Option<u8>,
    /// The length of the video. 0: not known.
    pub length_secs: u64,
}

#[derive(Clone, Copy, Debug)]
struct Stop {
    pos: f64,
    length: f64,
}

/// The stop positions of the videos played in this run, by video id (REQ-YT-163).
#[derive(Debug, Default)]
pub struct Positions(HashMap<String, Stop>);

impl Positions {
    /// Keeps the stop position of a video, in seconds. Call it only when the video itself played:
    /// a start that failed must not hide the position of the service. A value that is not a
    /// position (no length, not finite, negative) is not kept.
    pub fn record(&mut self, id: &str, pos: f64, length: f64) {
        if pos.is_finite() && length.is_finite() && pos >= 0.0 && length > 0.0 {
            self.0.insert(id.to_string(), Stop { pos: pos.min(length), length });
        }
    }

    /// The second the video starts at. A video of this run uses only its stop position.
    pub fn start_secs(&self, id: &str, served: Served) -> f64 {
        let (pos, length) = match self.0.get(id) {
            Some(s) => (s.pos, s.length),
            None => {
                let length = served.length_secs as f64;
                let pos = match (served.resume_secs, served.progress_pct) {
                    (Some(s), _) => s as f64,
                    (None, Some(p)) => length * f64::from(p.min(100)) / 100.0,
                    (None, None) => 0.0,
                };
                (pos, length)
            }
        };
        if near_end(pos, length) { 0.0 } else { pos }
    }

    /// The watched share of the progress bar, 0..=1. None: no bar. A video of this run uses only
    /// its stop position; one that stopped in the last seconds has a full bar.
    pub fn progress(&self, id: &str, served: Served) -> Option<f32> {
        match self.0.get(id) {
            Some(s) if near_end(s.pos, s.length) => Some(1.0),
            Some(s) => Some((s.pos / s.length) as f32),
            None => served.progress_pct.map(|p| f32::from(p.min(100)) / 100.0),
        }
    }
}

/// Also true when the length is not known (0).
fn near_end(pos: f64, length: f64) -> bool {
    pos + END_SECS > length
}

#[cfg(test)]
mod tests {
    use super::*;

    fn served(resume_secs: Option<u64>, progress_pct: Option<u8>, length_secs: u64) -> Served {
        Served { resume_secs, progress_pct, length_secs }
    }

    /// REQ-YT-160 (1)..(6): the seconds of the service, then the percent, then 0.
    #[test]
    fn start_from_the_service_fields() {
        let p = Positions::default();
        let at = |r, pct, len| p.start_secs("a", served(r, pct, len));
        assert_eq!(at(Some(430), None, 797), 430.0);
        assert_eq!(at(Some(63), Some(50), 629), 63.0, "the seconds win over the percent");
        assert!((at(None, Some(10), 629) - 63.0).abs() < 1.0);
        assert_eq!(at(None, None, 797), 0.0);
        assert_eq!(at(Some(792), None, 797), 792.0);
        assert_eq!(at(Some(794), None, 797), 0.0);
        assert_eq!(at(None, Some(100), 797), 0.0);
        assert_eq!(at(Some(430), None, 0), 0.0, "length not known");
        assert_eq!(p.start_secs("a", Served::default()), 0.0, "opened by id");
    }

    /// REQ-YT-161: the bar is the percent of the service; no percent, no bar.
    #[test]
    fn progress_from_the_service_percent() {
        let p = Positions::default();
        assert_eq!(p.progress("a", served(None, Some(25), 600)), Some(0.25));
        assert_eq!(p.progress("a", served(Some(63), Some(10), 629)), Some(0.1));
        assert_eq!(p.progress("a", served(Some(63), None, 629)), None);
        assert_eq!(p.progress("a", Served::default()), None);
    }

    /// REQ-YT-163 (1)..(3): a video of this run uses the memory, not the card.
    #[test]
    fn memory_wins_over_the_service() {
        let mut p = Positions::default();
        p.record("a", 120.0, 600.0);
        for s in [Served::default(), served(None, None, 600), served(Some(30), Some(5), 600)] {
            assert_eq!(p.start_secs("a", s), 120.0);
            assert_eq!(p.progress("a", s), Some(0.2));
        }
        assert_eq!(p.start_secs("b", served(Some(30), None, 600)), 30.0, "another video");
        p.record("a", 60.0, 600.0);
        assert_eq!(p.start_secs("a", Served::default()), 60.0, "the last stop");
        p.record("a", 0.0, 600.0);
        assert_eq!(p.start_secs("a", served(Some(30), Some(5), 600)), 0.0, "stopped at 0");
    }

    /// REQ-YT-163 (3b): stopped in the last 5 s: from 0, with a full bar.
    #[test]
    fn stopped_near_the_end() {
        let mut p = Positions::default();
        for pos in [297.0, 300.0, 300.4] {
            p.record("a", pos, 300.0);
            assert_eq!(p.start_secs("a", served(Some(30), Some(10), 300)), 0.0);
            assert_eq!(p.progress("a", served(Some(30), Some(10), 300)), Some(1.0));
        }
    }

    /// REQ-YT-163 (4), REQ-YT-164: a new run starts empty.
    #[test]
    fn a_new_run_has_no_positions() {
        let mut p = Positions::default();
        p.record("a", 60.0, 600.0);
        assert_eq!(p.start_secs("a", Served::default()), 60.0);
        let p = Positions::default();
        assert_eq!((p.start_secs("a", Served::default()), p.progress("a", Served::default())), (0.0, None));
    }

    #[test]
    fn values_that_are_not_a_position_are_not_kept() {
        let mut p = Positions::default();
        for (pos, length) in [(f64::NAN, 600.0), (-1.0, 600.0), (10.0, 0.0), (10.0, f64::INFINITY)] {
            p.record("a", pos, length);
        }
        assert_eq!(p.start_secs("a", served(Some(30), None, 600)), 30.0);
    }
}
