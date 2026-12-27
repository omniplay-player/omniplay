//! Apple TV viewing progress: the requests that keep "continue watching" right (APPLETV-PROGRESS,
//! REQ-ATV-030). Only the requests, fields and times of the web client.
//!
//! - Start: 1 `player-tabs` request when the first frame is shown (`Progress::observe`).
//! - Stop: `play-metadata/vod`, then `np/play/json` with the pass-through text of its answer
//!   (`Progress::stop`). Nothing goes out while playing, at a pause, at a seek or after a retry
//!   of the engine that showed no frame.
//! - The requests run on a thread of their own. The 2 of the stop have `STOP_LIMIT` together:
//!   `Report::wait` ends then, so a window can always close. A failure is 1 log line.
//! - Positions (`Timing`): "continue watching" has the position in the main content, not the one
//!   of the player. `EXT-X-SESSION-DATA` of the master playlist says where the main content is, and
//!   the numbers are made as the web client's public script makes them (`session_content`).
//! - Without that data: the main content is the longest part of the video playlist between
//!   `EXT-X-DISCONTINUITY` tags (`playlist_content`). 2 longest parts: no report, no guess. Then
//!   the 2 lengths are those of the playlists and `isDone` is always `Not_Done`, which is a known
//!   difference from the web client (REQ-ATV-030).
//! - `context.user.id` is the cookie `pldfltcid` of the login data, from memory. Without it there is
//!   no report; no other value is used.
//!
//! The log has HTTP statuses, positions and field names. No cookie, token, pass-through text, URL
//! query or body goes to the log or an error.
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use url::Url;

use crate::appletv_auth::Headers;
use crate::appletv_login::{Cookies, COOKIE_NAMES};
use crate::appletv_web::{agent, cookie_header, scalar, send, HeaderList};
use crate::disney_auth::Secret;
use crate::hls::MediaPlaylist;
use crate::playreport::Snapshot;
use crate::web_ua;

/// Limit of the 2 requests of the stop together, and of the one of the start.
const STOP_LIMIT: Duration = Duration::from_secs(5);
/// The cookie with the value of `context.user.id` (APPLETV-PROGRESS-OBS2 section 2).
const USER_COOKIE: &str = "pldfltcid";
/// Fixed values of the web client's own script (APPLETV-PROGRESS-OBS3 section 3). `BUNDLE_ID` is
/// what the web client sends for itself. Never the value of another app or platform (decision 56).
const KEYSPACE: &str = "cid";
const SOURCE: &str = "Client_Device";
const CADENCE: &str = "Contract";
const BUNDLE_ID: &str = "com.apple.tv";
/// `isDone`. The end is known only from the session data of the master playlist.
const DONE: &str = "Done";
const NOT_DONE: &str = "Not_Done";
/// The common parameters of the 2 `uts/v3/contents` requests: those of the page without `utsk`.
const PARAMS: [&str; 6] = ["caller", "locale", "pfm", "sf", "utscf", "v"];

// ---------------------------------------------------------------- positions

/// Where the main content is. All values of `Session` are seconds, of `Playlist` milliseconds.
#[derive(Debug, Clone, PartialEq)]
enum Content {
    /// From `EXT-X-SESSION-DATA` of the master playlist, as the web client's script has it.
    Session { starts: f64, ends: f64, length: f64, total: f64 },
    /// From the parts of the video playlist. `other`: the parts before and after the main
    /// content, each in whole seconds.
    Playlist { lead: u64, main: u64, other: u64 },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Timing {
    content: Content,
    /// The whole media in ms, for each audio track (`Snapshot::audio_track`); without audio the video.
    durations: Vec<u64>,
}

fn ms(seconds: f64) -> u64 {
    (seconds.max(0.0) * 1000.0).round() as u64
}

/// Milliseconds as the web client's script makes them.
fn floor_ms(seconds: f64) -> u64 {
    (seconds.max(0.0) * 1000.0).floor() as u64
}

/// The `EXT-X-SESSION-DATA` values of a master playlist by `DATA-ID`, without the prefix
/// `com.apple.hls.`. The last one of a name counts.
fn session_data(master: &str) -> HashMap<&str, &str> {
    const PREFIX: &str = "com.apple.hls.";
    let named = |l: &'_ str| -> Option<(usize, usize, usize, usize)> {
        let head = "#EXT-X-SESSION-DATA:DATA-ID=\"";
        let (name, rest) = l.strip_prefix(head)?.split_once('"')?;
        let (_, value) = rest.rsplit_once("VALUE=\"")?;
        let short = name.get(..PREFIX.len()).is_some_and(|p| p.eq_ignore_ascii_case(PREFIX));
        let from = head.len() + if short { PREFIX.len() } else { 0 };
        let at = l.len() - value.len();
        Some((from, head.len() + name.len(), at, at + value.find('"')?))
    };
    master.lines().filter_map(|l| named(l).map(|(a, b, c, d)| (&l[a..b], &l[c..d]))).collect()
}

/// The main content by the session data. `None`: the master playlist does not say where it ends,
/// or a value is not a number.
fn session_content(master: &str) -> Option<Content> {
    let data = session_data(master);
    let number = |name: &str| data.get(name)?.trim().parse::<f64>().ok().filter(|n| n.is_finite());
    // The parts of a kind: `<kind>.count`, then `<kind>.<n>.duration`, each in whole seconds.
    let parts = |kind: &str| -> Option<f64> {
        let Some(count) = data.get(format!("{kind}.count").as_str()) else { return Some(0.0) };
        (0..count.trim().parse::<u16>().ok()?).map(|n| number(&format!("{kind}.{n}.duration")).map(f64::round)).sum()
    };
    let end = ["up-next.start", "watched.time", "feature.duration"].into_iter().find(|n| data.contains_key(n))?;
    let (starts, ends, after) = (parts("pre-roll")?, number(end)?, parts("post-roll")?);
    Some(Content::Session { starts, ends, length: ends - starts, total: ends + after })
}

/// The main content by the video playlist: its longest part. `None`: 2 parts are the longest.
fn playlist_content(video: &MediaPlaylist) -> Option<Content> {
    let mut parts: Vec<f64> = Vec::new();
    for s in &video.segments {
        match parts.last_mut().filter(|_| !s.discontinuity) {
            Some(p) => *p += s.duration,
            None => parts.push(s.duration),
        }
    }
    let main = parts.iter().map(|p| ms(*p)).max()?;
    let at = parts.iter().position(|p| ms(*p) == main)?;
    if parts[at + 1..].iter().any(|p| ms(*p) == main) {
        return None;
    }
    let (lead, after) = (ms(parts[..at].iter().sum()), ms(parts[at + 1..].iter().sum()));
    Some(Content::Playlist { lead, main, other: (lead / 1000 + after / 1000) * 1000 })
}

impl Timing {
    /// `master`: the text of the master playlist. `None`: the main content is not known.
    pub(crate) fn new<'a>(master: &str, video: &MediaPlaylist, audio: impl Iterator<Item = &'a MediaPlaylist>) -> Option<Timing> {
        let content = session_content(master).or_else(|| playlist_content(video))?;
        let mut durations: Vec<u64> = audio.map(|p| ms(p.duration())).collect();
        if durations.is_empty() {
            durations.push(ms(video.duration()));
        }
        Some(Timing { content, durations })
    }

    /// Where the main content starts in the player's time, in seconds: a position of "continue
    /// watching" plus this is one of the player (DEF-ATV-RESUME-LEAD).
    pub(crate) fn content_start_s(&self) -> f64 {
        match self.content {
            Content::Session { starts, .. } => starts,
            Content::Playlist { lead, .. } => lead as f64 / 1000.0,
        }
    }

    /// The numbers of a stop at `s`.
    fn position(&self, s: Snapshot) -> Position {
        // Whole seconds, to the nearest one: the web client sent 59000 for 58.6 s (OBS2).
        let at = s.position_s.unwrap_or(0.0).max(0.0).round();
        let player = at as u64 * 1000;
        let duration = self.durations.get(s.audio_track).or(self.durations.first()).copied().unwrap_or(0);
        let hls_s = (duration + 500) / 1000;
        match self.content {
            Content::Session { starts, mut ends, mut length, mut total } => {
                // The script does not let the media be longer than what plays.
                let playing = hls_s as f64;
                if playing > 0.0 && playing < total {
                    (ends, length, total) = (playing, playing, playing);
                }
                // At the end the script gives the end, not the length.
                let main = if at <= starts {
                    0.0
                } else if at >= ends {
                    ends
                } else {
                    at - starts
                };
                Position { source: "session", player, media: floor_ms(total), hls_s, lead: floor_ms(starts), main: floor_ms(main), main_length: floor_ms(length), done: at >= ends }
            }
            Content::Playlist { lead, main, other } => {
                // Whole seconds too, not before the main content and not after it.
                let at = ((player.saturating_sub(lead) + 500) / 1000).min(main / 1000) * 1000;
                Position { source: "playlist", player, media: duration, hls_s, lead, main: at, main_length: duration.saturating_sub(other), done: false }
            }
        }
    }
}

/// The numbers of 1 stop, in milliseconds but `hls_s`.
#[derive(Debug, PartialEq)]
struct Position {
    /// Where the main content is known from: `session` or `playlist`.
    source: &'static str,
    player: u64,
    /// `mediaLengthInMilliseconds`.
    media: u64,
    /// `hlsAssetDuration`: whole seconds of the playlist, to the nearest one.
    hls_s: u64,
    lead: u64,
    main: u64,
    main_length: u64,
    done: bool,
}

// ---------------------------------------------------------------- the title

/// The fields of a `playables` entry for the requests. The names are those that the web client's
/// script reads. `None`: the entry has no such field. No `Debug`.
#[derive(Clone)]
pub(crate) struct Fields {
    external_id: Option<String>,
    channel_id: Option<String>,
    pass_through: Option<String>,
}

impl Fields {
    pub(crate) fn new(playable: &Value) -> Fields {
        let field = |name: &str| scalar(playable.get(name));
        Fields { external_id: field("externalId"), channel_id: field("channelId"), pass_through: field("playablePassThrough") }
    }
}

/// What 1 playback needs for its reports. No `Debug`: it has the login.
pub(crate) struct Setup {
    web: Url,
    id: String,
    fields: Fields,
    /// The page parameters with a name in `PARAMS`.
    params: Vec<(&'static str, String)>,
    /// The headers of the 2 `uts/v3/contents` requests, as of the other catalog requests.
    api: HeaderList,
    /// The headers of `np/play/json`: no cookie.
    post: HeaderList,
    user: Option<Secret>,
    timing: Option<Timing>,
}

impl Setup {
    /// `params`: the common parameters of the page (`appletv_web::page_params`).
    pub(crate) fn new(web: &Url, id: &str, fields: Fields, params: &[(&'static str, String)], headers: &Headers, c: &Cookies, timing: Option<Timing>) -> Setup {
        let mut api = headers.media();
        let mut post = api.clone();
        api.push(("cookie", cookie_header(c, COOKIE_NAMES)));
        post.push(("sec-ch-ua", web_ua::sec_ch_ua().to_string()));
        post.push(("content-type", "application/json".to_string()));
        Setup {
            web: web.clone(),
            id: id.to_string(),
            fields,
            params: params.iter().filter(|(n, _)| PARAMS.contains(n)).cloned().collect(),
            api,
            post,
            user: c.get(USER_COOKIE).map(Secret::new),
            timing,
        }
    }

    /// The `uts/v3/contents/<path>` address with the common parameters and `more`.
    fn contents(&self, path: &str, more: &[(&'static str, Option<&str>)]) -> Result<Url, Failed> {
        let common = PARAMS.iter().map(|n| (*n, self.params.iter().find(|(p, _)| p == n).map(|(_, v)| v.as_str())));
        let all: Vec<(&'static str, Option<&str>)> = common.chain(more.iter().copied()).collect();
        let missing: Vec<&'static str> = all.iter().filter(|(_, v)| v.is_none()).map(|(n, _)| *n).collect();
        if !missing.is_empty() {
            return Err(Failed::NoField(missing));
        }
        let mut url = self.web.join(&format!("/api/uts/v3/contents/{path}")).map_err(|_| Failed::Network)?;
        url.query_pairs_mut().extend_pairs(all.iter().filter_map(|(n, v)| Some((*n, (*v)?))));
        Ok(url)
    }

    /// The body of `np/play/json`.
    fn body(&self, user: &Secret, store_front: u64, pass_through: &str, at: &Position) -> Value {
        json!({
            "context": {
                "user": {"id": user.expose(), "keyspace": KEYSPACE},
                "userAgent": web_ua::user_agent(),
                "appleStoreFront": store_front,
                "source": SOURCE,
                "cadence": CADENCE,
                "bundleId": BUNDLE_ID,
                "millisecondsSinceEvent": 0,
            },
            "event": {"vodEvent": {
                "playHeadInMilliseconds": at.player,
                "mediaLengthInMilliseconds": at.media,
                "mainContentInfo": {
                    "isDone": if at.done { DONE } else { NOT_DONE },
                    "playHeadInMilliseconds": at.main,
                    "lengthInMilliseconds": at.main_length,
                    "passThrough": pass_through,
                },
            }},
        })
    }

    fn start(&self) -> Result<(), Failed> {
        let url = self.contents(&format!("{}/player-tabs", self.id), &[("playablePassThrough", self.fields.pass_through.as_deref())])?;
        request(&url, &self.api, None, Instant::now() + STOP_LIMIT).map(|_| ())
    }

    /// The 2 requests of the stop. `last`: the last snapshot with a position.
    fn stop(&self, last: Snapshot, deadline: Instant) -> Result<Sent, Failed> {
        let timing = self.timing.as_ref().ok_or(Failed::NoMain)?;
        let user = self.user.as_ref().ok_or(Failed::NoUser)?;
        let at = timing.position(last);
        let seconds = at.hls_s.to_string();
        let more = [
            ("externalId", self.fields.external_id.as_deref()),
            ("brandId", self.fields.channel_id.as_deref()),
            ("hlsAssetDuration", Some(seconds.as_str())),
            ("playablePassThrough", self.fields.pass_through.as_deref()),
        ];
        let url = self.contents("play-metadata/vod", &more)?;
        let store_front = self.params.iter().find(|(n, _)| *n == "sf").and_then(|(_, v)| v.parse().ok()).ok_or(Failed::NoField(vec!["sf"]))?;
        let post = self.web.join("/api/np/play/json").map_err(|_| Failed::Network)?;
        let (_, answer) = request(&url, &self.api, None, deadline)?;
        let answer: Value = serde_json::from_slice(&answer).unwrap_or_default();
        let pass_through = answer.pointer("/data/nowPlayingPassThrough").and_then(Value::as_str).ok_or(Failed::NoField(vec!["nowPlayingPassThrough"]))?;
        let body = self.body(user, store_front, pass_through, &at).to_string();
        let (status, _) = request(&post, &self.post, Some(body.as_bytes()), deadline)?;
        Ok(Sent { status, at })
    }
}

/// `np/play/json` was accepted.
struct Sent {
    status: u16,
    at: Position,
}

/// Why a report was not sent or not accepted. `Display` is the `status` of the log line.
enum Failed {
    Status(u16),
    Timeout,
    /// No answer.
    Network,
    NoMain,
    NoUser,
    /// The service did not give these.
    NoField(Vec<&'static str>),
}

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failed::Status(s) => write!(f, "{s}"),
            Failed::Timeout => f.write_str("timeout"),
            Failed::Network => f.write_str("network"),
            Failed::NoMain => f.write_str("nomain"),
            Failed::NoUser => f.write_str("nouser"),
            Failed::NoField(names) => write!(f, "nofield names={}", names.join(",")),
        }
    }
}

/// 1 request that ends by `deadline`: the status (2xx) and the body.
fn request(url: &Url, headers: &HeaderList, body: Option<&[u8]>, deadline: Instant) -> Result<(u16, Vec<u8>), Failed> {
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(Failed::Timeout);
    }
    // The error text is dropped: it says nothing that the status does not.
    let a = send(&agent(left).build(), url, headers, body).map_err(|_| if Instant::now() >= deadline { Failed::Timeout } else { Failed::Network })?;
    if !(200..=299).contains(&a.status) {
        return Err(Failed::Status(a.status));
    }
    Ok((a.status, a.body))
}

// ---------------------------------------------------------------- one playback

#[derive(Default)]
struct State {
    /// The last snapshot with a position. `None`: no frame was shown, so there is no report.
    last: Option<Snapshot>,
    stopped: bool,
}

/// The reports of 1 playback. No `Debug`: it has the login.
pub(crate) struct Progress {
    setup: Setup,
    state: Mutex<State>,
    #[cfg(test)]
    pub(crate) lines: Mutex<Vec<String>>,
}

impl Progress {
    pub(crate) fn new(setup: Setup) -> Arc<Progress> {
        Arc::new(Progress {
            setup,
            state: Mutex::default(),
            #[cfg(test)]
            lines: Mutex::default(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn log(&self, line: String) {
        eprintln!("{line}");
        #[cfg(test)]
        self.lines.lock().unwrap().push(line);
    }

    /// The state of the player on 1 pass. Does not block. The first one with a position sends the
    /// request of the start; every later one is only kept.
    pub(crate) fn observe(self: &Arc<Self>, s: Snapshot) {
        if s.position_s.is_none() {
            return;
        }
        let mut st = self.lock();
        if st.stopped {
            return;
        }
        let first = st.last.replace(s).is_none();
        drop(st);
        if first {
            let me = self.clone();
            std::thread::spawn(move || {
                if let Err(e) = me.setup.start() {
                    me.log(format!("[appletv] progress failed status={e} request=player-tabs"));
                }
            });
        }
    }

    /// Playback stopped: send its 2 requests on a thread. `None`: nothing to report (no frame was
    /// shown, or this ran before).
    pub(crate) fn stop(self: &Arc<Self>) -> Option<Report> {
        let last = {
            let mut st = self.lock();
            if std::mem::replace(&mut st.stopped, true) {
                return None;
            }
            st.last?
        };
        let deadline = Instant::now() + STOP_LIMIT;
        let (tx, result) = channel();
        let me = self.clone();
        std::thread::spawn(move || {
            let _ = tx.send(me.setup.stop(last, deadline));
        });
        Some(Report { progress: self.clone(), result, deadline })
    }
}

/// The requests of a stop that are on their way.
#[must_use]
pub(crate) struct Report {
    progress: Arc<Progress>,
    result: Receiver<Result<Sent, Failed>>,
    deadline: Instant,
}

impl Report {
    /// Wait for the result, at most until the limit, and log it. The wait has a limit of its own: the
    /// one of the HTTP client does not count the name lookup.
    pub(crate) fn wait(self) {
        let left = self.deadline.saturating_duration_since(Instant::now());
        let line = match self.result.recv_timeout(left).unwrap_or(Err(Failed::Timeout)) {
            Ok(Sent { status, at }) => format!(
                "[appletv] progress sent status={status} source={} play_head_ms={} lead_ms={} media_ms={} main_ms={} hls_s={}",
                at.source, at.main, at.lead, at.media, at.main_length, at.hls_s
            ),
            Err(e) => format!("[appletv] progress failed status={e}"),
        };
        self.progress.log(line);
    }
}

#[cfg(test)]
mod tests;
