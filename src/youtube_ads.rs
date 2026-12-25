//! YouTube ads, first version (Y-ADS-PLAY, REQ-YT-080 to 084, lead decision 204).
//!
//! This module holds the parts that need no engine and no network:
//!
//! - [`parse_placements`]: reads the pre-roll ads (`externalVideoId`, length, skip time, `pings`)
//!   and the mid-roll times from a `player` response.
//! - [`AdPlayer`]: the schedule of one ad break. It turns the engine's real play position and
//!   the user's actions into the ping lists to send ([`Fire`]) and into what the control bar shows
//!   ([`AdView`]). Time is an argument; the module never estimates it.
//! - [`PingSender`]: sends the pings on a thread of its own. A failure goes to the log and never
//!   stops playback. Only `www.youtube.com` URLs carry the cookie. Logs hold the list name and
//!   the host, never the query.
//! - [`ad_break_verdict`]: reads a `player/ad_break` response (REQ-YT-083).
//!
//! Not sent, by decision: `log_event`, `activeView*` lists, `ad_status.js`, `pagead/id`.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use serde_json::{Value, json};

use crate::youtube_play::{AdCounts, Client, Http, count_ads};

/// Text for a mid-roll ad that is real (REQ-YT-083).
pub const MIDROLL_MSG: &str = "這部影片有片中廣告，播放器還不支援";
/// Text for an ad whose segments did not arrive or did not decode (REQ-YT-084).
pub const AD_FAILED_MSG: &str = "廣告播放失敗，已停止播放";

// ---------------------------------------------------------------------------
// Parsing the `player` response
// ---------------------------------------------------------------------------

/// One URL of a ping list. `offset_ms` is set for `progressPings`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PingUrl {
    pub url: String,
    pub offset_ms: Option<u64>,
}

/// The `pings` object of one ad: list name to URLs.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Pings(pub BTreeMap<String, Vec<PingUrl>>);

impl std::fmt::Debug for Pings {
    /// List names and counts only: the URLs are not for logs.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map().entries(self.0.iter().map(|(k, v)| (k, v.len()))).finish()
    }
}

/// One pre-roll ad.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ad {
    /// `externalVideoId`: the `video_id` of this ad's SABR segments.
    pub video_id: String,
    /// Length from `playerVars` (`length_seconds`), in ms.
    pub length_ms: Option<u64>,
    /// `skipOffsetMilliseconds`. None: the ad cannot be skipped.
    pub skip_ms: Option<u64>,
    pub pings: Pings,
}

/// What `adPlacements` and `adSlots` of a `player` response give.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Placements {
    /// Ads at play position 0, in order.
    pub preroll: Vec<Ad>,
    /// Positions (ms) of the mid-roll breaks.
    pub midroll_ms: Vec<u64>,
    /// Items that are an ad but not a pre-roll ad this version can play.
    pub unplayable: usize,
    /// What each unplayable item is (renderer type and why), for the log.
    pub unplayable_types: Vec<String>,
}

impl Placements {
    /// Why the video does not play: some items cannot be played (with their types), or there is
    /// no pre-roll ad and no mid-roll time to tell what the items are. None: the pre-roll ads
    /// (maybe none) play, then the video; a mid-roll break is read at its time (REQ-YT-083).
    pub fn stop_reason(&self) -> Option<String> {
        if self.unplayable > 0 {
            Some(format!("{} ad item(s) cannot be played: {}", self.unplayable, self.unplayable_types.join(", ")))
        } else if self.preroll.is_empty() && self.midroll_ms.is_empty() {
            // An ad item that is no pre-roll ad and has no mid-roll time: not known, not skipped.
            Some("preroll is empty".to_string())
        } else {
            None
        }
    }
}

fn find_all<'a>(v: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(m) => {
            if let Some(x) = m.get(key) {
                out.push(x);
            } else {
                m.values().for_each(|x| find_all(x, key, out));
            }
        }
        Value::Array(a) => a.iter().for_each(|x| find_all(x, key, out)),
        _ => {}
    }
}

fn find_first<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    let mut o = Vec::new();
    find_all(v, key, &mut o);
    o.into_iter().next()
}

fn as_u64(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

fn parse_pings(v: &Value) -> Pings {
    let mut out = BTreeMap::new();
    if let Some(m) = v.as_object() {
        for (name, list) in m {
            let Some(items) = list.as_array() else { continue };
            let urls: Vec<PingUrl> = items
                .iter()
                .filter_map(|i| {
                    let url = i.get("baseUrl")?.as_str()?.to_string();
                    Some(PingUrl { url, offset_ms: i.get("offsetMilliseconds").and_then(as_u64) })
                })
                .collect();
            out.insert(name.clone(), urls);
        }
    }
    Pings(out)
}

fn length_from_player_vars(pv: &str) -> Option<u64> {
    url::form_urlencoded::parse(pv.as_bytes())
        .find(|(k, _)| k == "length_seconds")
        .and_then(|(_, v)| v.parse::<f64>().ok())
        .filter(|s| s.is_finite() && *s > 0.0)
        .map(|s| (s * 1000.0).round() as u64)
}

fn parse_ad(r: &Value) -> Option<Ad> {
    let video_id = r.get("externalVideoId")?.as_str().filter(|s| !s.is_empty())?.to_string();
    let pings = parse_pings(r.get("pings")?);
    let skip_ms = find_first(r, "skipOffsetMilliseconds").and_then(as_u64);
    let length_ms = r.get("playerVars").and_then(Value::as_str).and_then(length_from_player_vars);
    Some(Ad { video_id, length_ms, skip_ms, pings })
}

/// Reads `adPlacements` (old format) and `adSlots` (new format). A pre-roll item is
/// `AD_PLACEMENT_KIND_START` or a slot with `SLOT_TRIGGER_EVENT_BEFORE_CONTENT`. A
/// `clientForecastingAdRenderer` item is a forecast and gives nothing. A pre-roll item whose ad
/// lacks `externalVideoId` or `pings` counts as `unplayable`.
pub fn parse_placements(player: &Value) -> Placements {
    let mut p = Placements::default();
    let mut items: Vec<&Value> = Vec::new();
    for key in ["adPlacements", "adSlots"] {
        if let Some(a) = player.get(key).and_then(Value::as_array) {
            items.extend(a);
        }
    }
    for it in items {
        let mut renderers = Vec::new();
        find_all(it, "instreamVideoAdRenderer", &mut renderers);
        let kind = it.pointer("/adPlacementRenderer/config/adPlacementConfig/kind").and_then(Value::as_str);
        let trigger = it.pointer("/adSlotRenderer/adSlotMetadata/triggerEvent").or_else(|| it.pointer("/adSlotRenderer/fulfillmentContent/fulfillmentTriggerEvent")).and_then(Value::as_str);
        let preroll = kind == Some("AD_PLACEMENT_KIND_START") || trigger == Some("SLOT_TRIGGER_EVENT_BEFORE_CONTENT");
        if renderers.is_empty() {
            // Forecast, mid-roll marker or a slot without an ad now.
            if let Some(ms) = it.pointer("/adPlacementRenderer/config/adPlacementConfig/adTimeOffset/offsetStartMilliseconds").and_then(as_u64)
                && kind != Some("AD_PLACEMENT_KIND_START")
            {
                p.midroll_ms.push(ms);
            }
            continue;
        }
        if !preroll {
            p.unplayable += renderers.len();
            p.unplayable_types.extend(renderers.iter().map(|_| "instreamVideoAdRenderer (not a pre-roll)".to_string()));
            continue;
        }
        for r in renderers {
            match parse_ad(r) {
                Some(a) => p.preroll.push(a),
                None => {
                    p.unplayable += 1;
                    p.unplayable_types.push("instreamVideoAdRenderer (no externalVideoId or pings)".to_string());
                }
            }
        }
    }
    p
}

// ---------------------------------------------------------------------------
// Ping events
// ---------------------------------------------------------------------------

/// What happened in an ad. Each maps to one list of `pings` (decision 204 point 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdEvent {
    Impression,
    Start,
    FirstQuartile,
    Midpoint,
    ThirdQuartile,
    Complete,
    Skip,
    Close,
    Error,
    Pause,
    Resume,
    Mute,
    Unmute,
}

impl AdEvent {
    pub fn list(self) -> &'static str {
        match self {
            AdEvent::Impression => "impressionPings",
            AdEvent::Start => "startPings",
            AdEvent::FirstQuartile => "firstQuartilePings",
            AdEvent::Midpoint => "secondQuartilePings",
            AdEvent::ThirdQuartile => "thirdQuartilePings",
            AdEvent::Complete => "completePings",
            AdEvent::Skip => "skipPings",
            AdEvent::Close => "closePings",
            AdEvent::Error => "errorPings",
            AdEvent::Pause => "pausePings",
            AdEvent::Resume => "resumePings",
            AdEvent::Mute => "mutePings",
            AdEvent::Unmute => "unmutePings",
        }
    }
}

/// One URL to send, with the list it came from (for the log).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fire {
    pub list: &'static str,
    pub url: String,
}

/// What the control bar shows for the ad now (design `Y-ADS-PLAY.md`, sections 3 and 4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdView {
    /// 1-based number of this ad and how many ads there are.
    pub n: usize,
    pub m: usize,
    /// Seconds left in this ad, rounded up. None: the length is not known.
    pub remaining_s: Option<u64>,
    pub skip: SkipUi,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkipUi {
    /// The ad has no skip time: no button, no countdown widget.
    None,
    /// Before the skip time: "n 秒後可略過".
    Countdown(u64),
    /// At or after the skip time: the button is shown.
    Ready,
}

/// How an ad ended in [`AdPlayer::next_ad`] and the like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// An ad plays.
    Ad,
    /// All ads are over (played or skipped): the video plays.
    Content,
}

/// The schedule of one pre-roll ad break. Pure state: the caller passes the real play position
/// of the ad (ms, from the engine) and sends the returned [`Fire`]s.
pub struct AdPlayer {
    ads: Vec<Ad>,
    idx: usize,
    phase: Phase,
    started: bool,
    quartiles: u8,
    progress_done: Vec<bool>,
    last_pos_ms: u64,
    cpn: String,
}

impl AdPlayer {
    /// `ads` empty: the phase is [`Phase::Content`].
    pub fn new(ads: Vec<Ad>, cpn: &str) -> AdPlayer {
        let phase = if ads.is_empty() { Phase::Content } else { Phase::Ad };
        let mut p = AdPlayer { ads, idx: 0, phase, started: false, quartiles: 0, progress_done: Vec::new(), last_pos_ms: 0, cpn: cpn.to_string() };
        p.reset_ad();
        p
    }

    fn reset_ad(&mut self) {
        self.started = false;
        self.quartiles = 0;
        self.last_pos_ms = 0;
        self.progress_done = self.ads.get(self.idx).map(|a| vec![false; a.pings.0.get("progressPings").map_or(0, Vec::len)]).unwrap_or_default();
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// The ad now (None in [`Phase::Content`]).
    pub fn current(&self) -> Option<&Ad> {
        (self.phase == Phase::Ad).then(|| self.ads.get(self.idx)).flatten()
    }

    fn fire(&self, ev_list: &'static str, pos_ms: u64, only: Option<usize>) -> Vec<Fire> {
        let Some(ad) = self.ads.get(self.idx) else { return Vec::new() };
        let Some(list) = ad.pings.0.get(ev_list) else { return Vec::new() };
        list.iter().enumerate().filter(|(i, _)| only.is_none_or(|o| o == *i)).map(|(_, p)| Fire { list: ev_list, url: fill_macros(&p.url, pos_ms, &self.cpn) }).collect()
    }

    /// The ad's real play position in ms. Sends impression and start at the first position, the
    /// quartiles and `progressPings` as the position passes them. The position never goes back.
    pub fn on_position(&mut self, pos_ms: u64) -> Vec<Fire> {
        if self.phase != Phase::Ad {
            return Vec::new();
        }
        let pos = pos_ms.max(self.last_pos_ms);
        self.last_pos_ms = pos;
        let mut out = Vec::new();
        if !self.started {
            self.started = true;
            out.extend(self.fire(AdEvent::Impression.list(), pos, None));
            out.extend(self.fire(AdEvent::Start.list(), pos, None));
        }
        if let Some(len) = self.ads[self.idx].length_ms.filter(|l| *l > 0) {
            for (q, ev) in [(1u8, AdEvent::FirstQuartile), (2, AdEvent::Midpoint), (3, AdEvent::ThirdQuartile)] {
                if self.quartiles < q && pos * 4 >= len * q as u64 {
                    self.quartiles = q;
                    out.extend(self.fire(ev.list(), pos, None));
                }
            }
        }
        let offsets: Vec<Option<u64>> = self.ads[self.idx].pings.0.get("progressPings").map(|l| l.iter().map(|p| p.offset_ms).collect()).unwrap_or_default();
        for (i, off) in offsets.into_iter().enumerate() {
            if let Some(off) = off
                && !self.progress_done[i]
                && pos >= off
            {
                self.progress_done[i] = true;
                out.extend(self.fire("progressPings", pos, Some(i)));
            }
        }
        out
    }

    /// A plain event of the user or the player (pause, resume, mute, unmute, error).
    pub fn event(&mut self, ev: AdEvent) -> Vec<Fire> {
        if self.phase != Phase::Ad {
            return Vec::new();
        }
        self.fire(ev.list(), self.last_pos_ms, None)
    }

    /// The ad played to its end: `completePings`, then the next ad or the video.
    pub fn complete(&mut self) -> Vec<Fire> {
        if self.phase != Phase::Ad {
            return Vec::new();
        }
        let out = self.fire(AdEvent::Complete.list(), self.last_pos_ms, None);
        self.idx += 1;
        if self.idx >= self.ads.len() {
            self.phase = Phase::Content;
        }
        self.reset_ad();
        out
    }

    /// Is the skip button on screen now? (The play position is at or past the skip time.)
    pub fn can_skip(&self) -> bool {
        self.current().and_then(|a| a.skip_ms).is_some_and(|s| self.last_pos_ms >= s)
    }

    /// The user pressed the skip button. Only when [`can_skip`](Self::can_skip): sends this ad's
    /// `skipPings` (not `completePings`) and goes straight to the video. The other ads of the
    /// break do not play (REQ-YT-081, T5). Returns None when the button was not on screen.
    pub fn skip(&mut self) -> Option<Vec<Fire>> {
        if !self.can_skip() {
            return None;
        }
        let out = self.fire(AdEvent::Skip.list(), self.last_pos_ms, None);
        self.phase = Phase::Content;
        Some(out)
    }

    /// An ad failed (REQ-YT-084): `errorPings` of this ad. The whole video stops; the caller
    /// does not start the video.
    pub fn fail(&mut self) -> Vec<Fire> {
        let out = self.event(AdEvent::Error);
        self.phase = Phase::Content;
        out
    }

    /// The user leaves during an ad: `closePings`.
    pub fn close(&mut self) -> Vec<Fire> {
        let out = self.event(AdEvent::Close);
        self.phase = Phase::Content;
        out
    }

    /// What the bar shows. None in [`Phase::Content`].
    pub fn view(&self) -> Option<AdView> {
        let ad = self.current()?;
        let remaining_s = ad.length_ms.map(|l| l.saturating_sub(self.last_pos_ms).div_ceil(1000));
        let skip = match ad.skip_ms {
            None => SkipUi::None,
            Some(s) if self.last_pos_ms >= s => SkipUi::Ready,
            Some(s) => SkipUi::Countdown((s - self.last_pos_ms).div_ceil(1000)),
        };
        Some(AdView { n: self.idx + 1, m: self.ads.len(), remaining_s, skip })
    }
}

/// Fills the macros the web client fills in a ping URL. The play position is the real one.
/// Other macros stay as they are.
fn fill_macros(url: &str, ad_pos_ms: u64, cpn: &str) -> String {
    let wt = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let mut s = url.to_string();
    for (name, val) in [("AD_MT", ad_pos_ms.to_string()), ("MT", "0".to_string()), ("CPN", cpn.to_string()), ("WT", wt.to_string()), ("FINAL", "1".into()), ("CONN", "0".into())] {
        s = s.replace(&format!("[{name}]"), &val).replace(&format!("%5B{name}%5D"), &val);
    }
    s
}

// ---------------------------------------------------------------------------
// Sending
// ---------------------------------------------------------------------------

fn host_of(url: &str) -> String {
    url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_else(|| "?".into())
}

/// Sends pings on a thread of its own. `GET`. The cookie goes only to `www.youtube.com`; other
/// hosts get the User-Agent alone.
///
/// A redirect does not carry the cookie to another host: `ureq` 2.12.1 has
/// `RedirectAuthHeaders::Never` as its default, and removes the `Cookie` and `Authorization`
/// headers from the request that follows a redirect (`unit.rs` of `ureq`, checked by lead on
/// Y-ADS-PLAY #759). The test `a_redirect_does_not_carry_the_cookie_to_another_host` stops a
/// change of the `ureq` version or of its `redirect_auth_headers` setting that would break this.
pub struct PingSender {
    tx: Mutex<Option<mpsc::Sender<Fire>>>,
    done: Mutex<Option<mpsc::Receiver<()>>>,
}

/// How long [`PingSender::finish`] waits for the queue.
const FINISH_WAIT: Duration = Duration::from_secs(3);

impl PingSender {
    pub fn start(http: Arc<dyn Http + Send + Sync>, client: Client, log: fn(&str)) -> PingSender {
        let (tx, rx) = mpsc::channel::<Fire>();
        let (done_tx, done_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("yt-ad-pings".into()).spawn(move || {
            for f in rx {
                let host = host_of(&f.url);
                // Only `https` URLs are sent: no request, no cookie for anything else.
                if !is_https(&f.url) {
                    log(&format!("ad ping {} skipped: not https host={host}", f.list));
                    continue;
                }
                let headers = ping_headers(&client, &f.url);
                match http.request("GET", &f.url, &headers, None) {
                    Ok(_) => log(&format!("ad ping {} host={host}", f.list)),
                    Err(e) => log(&format!("ad ping {} host={host} failed: {e}", f.list)),
                }
            }
            let _ = done_tx.send(());
        });
        let (tx, done) = if spawned.is_ok() { (Some(tx), Some(done_rx)) } else { (None, None) };
        PingSender { tx: Mutex::new(tx), done: Mutex::new(done) }
    }

    pub fn send(&self, fires: Vec<Fire>) {
        if let Some(tx) = &*self.tx.lock().unwrap_or_else(|e| e.into_inner()) {
            for f in fires {
                let _ = tx.send(f);
            }
        }
    }

    /// Waits for the queue, at most [`FINISH_WAIT`].
    pub fn finish(&self) {
        self.tx.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(d) = self.done.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = d.recv_timeout(FINISH_WAIT);
        }
    }
}

fn is_https(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| u.scheme() == "https")
}

/// Headers of one ping: the engine's User-Agent; the cookie only for `https://www.youtube.com`.
fn ping_headers(client: &Client, url: &str) -> Vec<(String, String)> {
    if is_https(url) && host_of(url) == "www.youtube.com" {
        client.request_headers(url)
    } else {
        vec![("User-Agent".to_string(), client.user_agent().to_string())]
    }
}

// ---------------------------------------------------------------------------
// The run of an ad break over several engines
// ---------------------------------------------------------------------------

struct RunState {
    player: AdPlayer,
    paused: bool,
    ended: bool,
}

/// The ad break of one playback, shared by the engines of its stages: each ad is one stage with
/// its own engine (Y-ADS-PLAY). The engine's snapshots feed it ([`AdRun::observe`]); the player
/// loop calls [`AdRun::stage_ended`] when a stage's engine reached its end. Pings go out on the
/// sender's thread.
pub struct AdRun {
    st: Mutex<RunState>,
    sender: PingSender,
    log: fn(&str),
}

impl AdRun {
    pub fn new(ads: Vec<Ad>, cpn: &str, sender: PingSender, log: fn(&str)) -> AdRun {
        AdRun { st: Mutex::new(RunState { player: AdPlayer::new(ads, cpn), paused: false, ended: false }), sender, log }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, RunState> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A snapshot of the playing stage: the real position (`position_s`) and the pause state.
    /// Sends what is due. No position yet: nothing.
    pub fn observe(&self, s: &crate::playreport::Snapshot) {
        let Some(pos) = s.position_s else { return };
        let mut st = self.lock();
        if st.player.phase() != Phase::Ad {
            return;
        }
        let mut fires = st.player.on_position((pos.max(0.0) * 1000.0) as u64);
        if s.paused != st.paused {
            st.paused = s.paused;
            fires.extend(st.player.event(if s.paused { AdEvent::Pause } else { AdEvent::Resume }));
        }
        st.ended = s.ended;
        drop(st);
        self.sender.send(fires);
    }

    /// The engine of the stage reached its end: `completePings`. Returns true when another ad
    /// follows, false when the video follows.
    pub fn stage_ended(&self) -> bool {
        let mut st = self.lock();
        let fires = st.player.complete();
        let more = st.player.phase() == Phase::Ad;
        st.paused = false;
        drop(st);
        self.sender.send(fires);
        more
    }

    /// The user pressed skip (only when the button is on screen): `skipPings`, then the video.
    pub fn skip(&self) -> bool {
        let mut st = self.lock();
        let Some(fires) = st.player.skip() else { return false };
        drop(st);
        self.sender.send(fires);
        true
    }

    /// A stage failed (REQ-YT-084): `errorPings`. The caller stops the whole play.
    pub fn fail(&self) {
        let fires = self.lock().player.fail();
        self.sender.send(fires);
    }

    /// The user left during an ad: `closePings`.
    pub fn close(&self) {
        let fires = self.lock().player.close();
        self.sender.send(fires);
    }

    pub fn view(&self) -> Option<AdView> {
        self.lock().player.view()
    }

    pub fn phase(&self) -> Phase {
        self.lock().player.phase()
    }

    /// Sends the queue, then ends (at most 3 s).
    pub fn finish(&self) {
        (self.log)("ad run finish");
        self.sender.finish();
    }
}

// ---------------------------------------------------------------------------
// Mid-roll (REQ-YT-083)
// ---------------------------------------------------------------------------

/// The body of `POST /youtubei/v1/player/ad_break` for a break at `position_ms`.
pub fn ad_break_body(context: &Value, video_id: &str, break_index: u32, position_ms: u64, cpn: &str) -> Value {
    json!({
        "context": context,
        "videoId": video_id,
        "breakIndex": break_index,
        "breakPositionMs": position_ms.to_string(),
        "clientPlaybackNonce": cpn,
    })
}

/// What an `ad_break` response says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakVerdict {
    /// No ad, or a forecast only: play on.
    PlayOn,
    /// A real or unknown ad: stop and show [`MIDROLL_MSG`] (version 1 does not play it).
    Stop,
}

/// Reads an `ad_break` response with the rule of REQ-YT-028: only `clientForecastingAdRenderer`
/// items are a forecast. `adThrottled: true` means no ad. A response that is not JSON stops
/// (better to stop than to skip an ad).
pub fn ad_break_verdict(resp: &str) -> BreakVerdict {
    let Ok(v) = serde_json::from_str::<Value>(resp) else { return BreakVerdict::Stop };
    if v.get("adThrottled").and_then(Value::as_bool) == Some(true) {
        return BreakVerdict::PlayOn;
    }
    let mut items: Vec<Value> = Vec::new();
    for key in ["adSlots", "playerAds"] {
        if let Some(a) = v.get(key).and_then(Value::as_array) {
            items.extend(a.iter().cloned());
        }
    }
    let AdCounts { real, unknown, .. } = count_ads(&items);
    if real + unknown > 0 { BreakVerdict::Stop } else { BreakVerdict::PlayOn }
}

/// The verdict of one `ad_break` request that is tried twice: `send` gives the response text, or
/// the error. The first failure is tried again once; a second failure stops (REQ-YT-028: stop
/// rather than skip an ad that was not checked). `log` gets the failures.
pub fn ad_break_with_retry(mut send: impl FnMut() -> Result<String, String>, log: fn(&str)) -> BreakVerdict {
    for attempt in 1..=2 {
        match send() {
            Ok(resp) => return ad_break_verdict(&resp),
            Err(e) => log(&format!("ad break request failed (try {attempt} of 2): {e}")),
        }
    }
    BreakVerdict::Stop
}

/// `POST` target of the mid-roll break request.
pub const AD_BREAK_URL: &str = "https://www.youtube.com/youtubei/v1/player/ad_break?prettyPrint=false";

/// Asks `ad_break` when the play position reaches a mid-roll time of the `player` response
/// (REQ-YT-083, version 1). Only a real ad stops the play: [`MIDROLL_MSG`] goes to the note
/// the player shows as an error (`ui::Config::stop_note`), and the video is not played on. A
/// forecast keeps the play going. The answer comes on a thread of its own.
pub struct MidrollWatch {
    times_ms: Vec<u64>,
    next: Mutex<usize>,
    note: Arc<Mutex<Option<String>>>,
    /// Break `i` at `ms`: the verdict. A request that failed is `PlayOn` (and logged by the checker).
    check: Arc<dyn Fn(usize, u64) -> BreakVerdict + Send + Sync>,
    log: fn(&str),
}

impl MidrollWatch {
    /// None when the video has no mid-roll time.
    pub fn new(mut times_ms: Vec<u64>, check: Arc<dyn Fn(usize, u64) -> BreakVerdict + Send + Sync>, log: fn(&str)) -> Option<MidrollWatch> {
        times_ms.sort_unstable();
        times_ms.dedup();
        (!times_ms.is_empty()).then(|| MidrollWatch { times_ms, next: Mutex::new(0), note: Arc::default(), check, log })
    }

    /// The text to show when the play stops (`ui::Config::stop_note`).
    pub fn note(&self) -> Arc<Mutex<Option<String>>> {
        self.note.clone()
    }

    /// The break due at `pos_ms`: its index and time, once.
    fn due(&self, pos_ms: u64) -> Option<(usize, u64)> {
        let mut n = self.next.lock().unwrap_or_else(|e| e.into_inner());
        let t = *self.times_ms.get(*n)?;
        if pos_ms < t {
            return None;
        }
        let i = *n;
        *n += 1;
        Some((i, t))
    }

    /// A snapshot of the video stage (seconds).
    pub fn observe(&self, pos_s: f64) {
        let Some((i, t)) = self.due((pos_s.max(0.0) * 1000.0) as u64) else { return };
        let (check, note, log) = (self.check.clone(), self.note.clone(), self.log);
        let r = std::thread::Builder::new().name("yt-ad-break".into()).spawn(move || {
            let v = check(i, t);
            log(&format!("ad break {i} at {t} ms: {}", if v == BreakVerdict::Stop { "ad: stop" } else { "play on" }));
            if v == BreakVerdict::Stop {
                *note.lock().unwrap_or_else(|e| e.into_inner()) = Some(MIDROLL_MSG.to_string());
            }
        });
        if let Err(e) = r {
            (self.log)(&format!("ad break {i}: no thread ({e})"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::youtube_play::Error;
    use std::sync::Mutex;

    fn ping(u: &str) -> Value {
        json!({"baseUrl": u})
    }

    fn renderer(id: &str, skip: Option<u64>, len: u64, host: &str) -> Value {
        let mut pings = serde_json::Map::new();
        for n in ["impressionPings", "startPings", "firstQuartilePings", "secondQuartilePings", "thirdQuartilePings", "completePings", "skipPings", "closePings", "errorPings", "pausePings", "resumePings", "mutePings", "unmutePings", "activeViewMeasurablePings"] {
            pings.insert(n.into(), json!([ping(&format!("https://{host}/{id}/{n}?x=1")), ping(&format!("https://other.example/{id}/{n}"))]));
        }
        pings.insert("progressPings".into(), json!([{"baseUrl": format!("https://{host}/{id}/p5"), "offsetMilliseconds": "5000"}]));
        let mut r = json!({"externalVideoId": id, "playerVars": format!("video_id={id}&length_seconds={len}&x=y"), "pings": Value::Object(pings)});
        if let Some(s) = skip {
            r["playerOverlay"] = json!({"instreamAdPlayerOverlayRenderer": {"skipOrPreviewRenderer": {"skipAdRenderer": {"skipOffsetMilliseconds": s.to_string()}}}});
        }
        r
    }

    fn start_item(r: Value) -> Value {
        json!({"adPlacementRenderer": {"config": {"adPlacementConfig": {"kind": "AD_PLACEMENT_KIND_START"}}, "renderer": {"adBreakServiceRenderer": {}, "instreamVideoAdRenderer": r}}})
    }

    fn two_ads() -> Vec<Ad> {
        let p = json!({"adPlacements": [start_item(renderer("adAAAAAAAA1", Some(5000), 20, "www.youtube.com")), start_item(renderer("adBBBBBBBB2", None, 10, "www.youtube.com"))]});
        parse_placements(&p).preroll
    }

    #[test]
    fn parses_two_preroll_ads_in_order() {
        let ads = two_ads();
        assert_eq!(ads.len(), 2);
        assert_eq!((ads[0].video_id.as_str(), ads[0].length_ms, ads[0].skip_ms), ("adAAAAAAAA1", Some(20_000), Some(5000)));
        assert_eq!((ads[1].video_id.as_str(), ads[1].length_ms, ads[1].skip_ms), ("adBBBBBBBB2", Some(10_000), None));
        assert_eq!(ads[0].pings.0["progressPings"][0].offset_ms, Some(5000));
        // `Debug` hides the URLs.
        assert!(!format!("{:?}", ads[0].pings).contains("https"));
    }

    #[test]
    fn forecast_and_midroll_give_no_preroll() {
        let p = json!({"adPlacements": [
            {"adPlacementRenderer": {"config": {"adPlacementConfig": {"kind": "AD_PLACEMENT_KIND_MILLISECONDS", "adTimeOffset": {"offsetStartMilliseconds": "120000"}}}, "renderer": {"adBreakServiceRenderer": {"getAdBreakUrl": "x"}}}},
            {"adPlacementRenderer": {"renderer": {"clientForecastingAdRenderer": {}}}}
        ]});
        let pl = parse_placements(&p);
        assert!(pl.preroll.is_empty());
        assert_eq!((pl.midroll_ms.clone(), pl.unplayable), (vec![120_000], 0));
    }

    #[test]
    fn new_format_slot_and_broken_ad() {
        let slot = json!({"adSlotRenderer": {"adSlotMetadata": {"triggerEvent": "SLOT_TRIGGER_EVENT_BEFORE_CONTENT"}, "fulfillmentContent": {"fulfilledLayout": {"playerBytesAdLayoutRenderer": {"renderingContent": {"instreamVideoAdRenderer": renderer("adCCCCCCCC3", None, 8, "www.youtube.com")}}}}}});
        let broken = start_item(json!({"externalVideoId": "adDDDDDDDD4"}));
        let pl = parse_placements(&json!({"adSlots": [slot], "adPlacements": [broken]}));
        assert_eq!(pl.preroll.len(), 1);
        assert_eq!(pl.preroll[0].video_id, "adCCCCCCCC3");
        assert_eq!(pl.unplayable, 1);
    }

    #[test]
    fn plays_two_ads_then_content_and_fires_each_event_once() {
        let mut p = AdPlayer::new(two_ads(), "CPN1");
        assert_eq!(p.phase(), Phase::Ad);
        let f = p.on_position(0);
        let lists: Vec<_> = f.iter().map(|x| x.list).collect();
        assert_eq!(lists, ["impressionPings", "impressionPings", "startPings", "startPings"]);
        assert!(p.on_position(100).is_empty(), "start is sent once");
        // 20 s ad: quartiles at 5, 10, 15 s. progress at 5 s.
        let f = p.on_position(5000);
        assert_eq!(f.iter().map(|x| x.list).collect::<Vec<_>>(), ["firstQuartilePings", "firstQuartilePings", "progressPings"]);
        assert!(p.on_position(5100).is_empty());
        assert_eq!(p.on_position(20_000).iter().filter(|x| x.list != "progressPings").count(), 4);
        let f = p.complete();
        assert_eq!(f.iter().map(|x| x.list).collect::<Vec<_>>(), ["completePings", "completePings"]);
        // Ad 2.
        assert_eq!(p.view().unwrap().n, 2);
        assert_eq!(p.phase(), Phase::Ad);
        assert!(!p.on_position(0).is_empty());
        let f = p.complete();
        assert!(f.iter().all(|x| x.list == "completePings") && f.len() == 2);
        assert_eq!(p.phase(), Phase::Content);
        assert!(p.view().is_none() && p.on_position(1).is_empty());
    }

    #[test]
    fn skip_button_waits_for_the_skip_time_and_sends_skip_pings_once() {
        let mut p = AdPlayer::new(two_ads(), "C");
        p.on_position(0);
        assert_eq!(p.view().unwrap().skip, SkipUi::Countdown(5));
        p.on_position(3200);
        assert_eq!(p.view().unwrap().skip, SkipUi::Countdown(2));
        assert!(!p.can_skip() && p.skip().is_none(), "no button before the skip time");
        p.on_position(5000);
        assert_eq!(p.view().unwrap().skip, SkipUi::Ready);
        let f = p.skip().expect("skip");
        assert_eq!(f.iter().map(|x| x.list).collect::<Vec<_>>(), ["skipPings", "skipPings"]);
        // Straight to the video: ad 2 does not play, and a second press sends nothing.
        assert_eq!(p.phase(), Phase::Content);
        assert!(p.skip().is_none());
        assert!(p.complete().is_empty());
    }

    #[test]
    fn an_ad_without_skip_time_never_has_a_button() {
        let mut p = AdPlayer::new(two_ads()[1..].to_vec(), "C");
        p.on_position(9_000);
        assert_eq!(p.view().unwrap().skip, SkipUi::None);
        assert!(p.skip().is_none());
        assert_eq!(p.view().unwrap().remaining_s, Some(1));
    }

    #[test]
    fn view_counts_ads_and_rounds_the_seconds_up() {
        let mut p = AdPlayer::new(two_ads(), "C");
        p.on_position(19_800);
        let v = p.view().unwrap();
        assert_eq!((v.n, v.m, v.remaining_s), (1, 2, Some(1)));
    }

    #[test]
    fn user_events_fire_their_lists_and_no_active_view() {
        let mut p = AdPlayer::new(two_ads(), "C");
        p.on_position(0);
        let mut all = Vec::new();
        for ev in [AdEvent::Pause, AdEvent::Resume, AdEvent::Mute, AdEvent::Unmute, AdEvent::Error] {
            let f = p.event(ev);
            assert_eq!(f.len(), 2, "{ev:?}");
            all.extend(f);
        }
        assert!(all.iter().all(|f| !f.list.starts_with("activeView") && !f.url.contains("activeView")));
        assert_eq!(p.close().len(), 2);
    }

    #[test]
    fn the_stop_reason_is_an_empty_preroll_or_the_unplayable_types() {
        let empty = parse_placements(&json!({"adSlots": [{"adSlotRenderer": {}}]}));
        assert_eq!(empty.stop_reason().as_deref(), Some("preroll is empty"));
        // A renderer in a slot that is not a pre-roll, and one that lacks its pings.
        let mid = json!({"adSlotRenderer": {"adSlotMetadata": {"triggerEvent": "SLOT_TRIGGER_EVENT_AFTER_CONTENT"}, "fulfillmentContent": {"instreamVideoAdRenderer": {"externalVideoId": "x", "pings": {}}}}});
        let broken = json!({"adSlotRenderer": {"adSlotMetadata": {"triggerEvent": "SLOT_TRIGGER_EVENT_BEFORE_CONTENT"}, "fulfillmentContent": {"instreamVideoAdRenderer": {}}}});
        let r = parse_placements(&json!({"adSlots": [mid, broken]})).stop_reason().unwrap();
        assert!(r.starts_with("2 ad item(s) cannot be played:"), "{r}");
        assert!(r.contains("not a pre-roll") && r.contains("no externalVideoId or pings"), "{r}");
    }

    #[test]
    fn a_failed_ad_sends_error_pings_and_ends_the_break() {
        let mut p = AdPlayer::new(two_ads(), "C");
        let f = p.fail();
        assert_eq!(f.iter().map(|x| x.list).collect::<Vec<_>>(), ["errorPings", "errorPings"]);
        assert_eq!(p.phase(), Phase::Content);
    }

    #[test]
    fn macros_are_filled_with_the_real_position() {
        let mut ad = two_ads()[0].clone();
        ad.pings.0.insert("startPings".into(), vec![PingUrl { url: "https://www.youtube.com/a?t=[AD_MT]&c=%5BCPN%5D&k=[OTHER]".into(), offset_ms: None }]);
        let mut p = AdPlayer::new(vec![ad], "NONCE");
        let f = p.on_position(1234);
        let s = f.iter().find(|x| x.list == "startPings").unwrap();
        assert_eq!(s.url, "https://www.youtube.com/a?t=1234&c=NONCE&k=[OTHER]");
    }

    // --- sending ---

    type Seen = Vec<(String, Vec<(String, String)>)>;
    struct Rec(Mutex<Seen>, bool);
    impl Http for Rec {
        fn request(&self, _: &str, url: &str, headers: &[(String, String)], _: Option<&str>) -> Result<String, Error> {
            self.0.lock().unwrap().push((url.to_string(), headers.to_vec()));
            if self.1 { Err(Error::Http("500".into())) } else { Ok(String::new()) }
        }
    }

    // One log per test: `log` is a plain `fn`, so each test that reads its log owns a static.
    static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
    fn capture(l: &str) {
        LOG.lock().unwrap().push(l.to_string());
    }
    static LOG_HOSTS: Mutex<Vec<String>> = Mutex::new(Vec::new());
    fn capture_hosts(l: &str) {
        LOG_HOSTS.lock().unwrap().push(l.to_string());
    }

    fn client() -> Client {
        let cookies = crate::youtube_play::parse_cookie_header("SID=FAKEcookieVALUE-ads; SAPISID=FAKEsapisid");
        Client::new("UA/1", &cookies, &json!({"client": {"clientName": "WEB", "clientVersion": "2.0"}})).unwrap()
    }

    #[test]
    fn only_www_youtube_com_gets_the_cookie_and_failures_do_not_stop() {
        for fail in [false, true] {
            LOG.lock().unwrap().clear();
            let http = Arc::new(Rec(Mutex::new(Vec::new()), fail));
            let s = PingSender::start(http.clone(), client(), capture);
            let mut p = AdPlayer::new(two_ads(), "C");
            s.send(p.on_position(0));
            s.finish();
            let rec = http.0.lock().unwrap().clone();
            assert_eq!(rec.len(), 4);
            for (url, h) in &rec {
                let cookie = h.iter().any(|(k, _)| k == "Cookie");
                assert_eq!(cookie, url.starts_with("https://www.youtube.com/"), "{url}");
                assert!(h.iter().any(|(k, v)| k == "User-Agent" && v == "UA/1"));
            }
            let log = LOG.lock().unwrap().join("\n");
            assert!(log.contains("ad ping impressionPings host=www.youtube.com"), "{log}");
            assert!(!log.contains("?x=1") && !log.contains("FAKEcookieVALUE") && !log.contains("/adAAAA"), "{log}");
            assert_eq!(log.contains("failed"), fail);
        }
    }

    /// A fake server answers with a redirect to another host; the second request has no `Cookie`
    /// (and no `Authorization`). The 2 hosts are `127.0.0.1` and `localhost`: 2 names, so 2 hosts
    /// for `ureq`. See the comment of [`PingSender`].
    #[test]
    fn a_redirect_does_not_carry_the_cookie_to_another_host() {
        use crate::youtube_play::{Http, UreqHttp};
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;
        let serve = |l: TcpListener, reply: Box<dyn Fn() -> String + Send>| {
            std::thread::spawn(move || {
                let (mut s, _) = l.accept().unwrap();
                let mut head = String::new();
                let mut r = BufReader::new(s.try_clone().unwrap());
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                        break;
                    }
                    head.push_str(&line);
                }
                s.write_all(reply().as_bytes()).unwrap();
                head.to_ascii_lowercase()
            })
        };
        let second = TcpListener::bind("127.0.0.1:0").unwrap();
        let port2 = second.local_addr().unwrap().port();
        let first = TcpListener::bind("127.0.0.1:0").unwrap();
        let port1 = first.local_addr().unwrap().port();
        let h2 = serve(second, Box::new(|| "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".to_string()));
        let h1 = serve(first, Box::new(move || format!("HTTP/1.1 302 Found\r\nLocation: http://localhost:{port2}/next\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")));
        let headers = vec![("Cookie".to_string(), "SID=FAKEcookieVALUE".to_string()), ("Authorization".to_string(), "SAPISIDHASH fake".to_string()), ("User-Agent".to_string(), "UA/1".to_string())];
        UreqHttp::new().request("GET", &format!("http://127.0.0.1:{port1}/start"), &headers, None).unwrap();
        let (first_head, second_head) = (h1.join().unwrap(), h2.join().unwrap());
        assert!(first_head.contains("cookie: sid=fakecookievalue"), "the first request has the cookie: {first_head}");
        assert!(second_head.starts_with("get /next "), "{second_head}");
        assert!(!second_head.contains("cookie") && !second_head.contains("authorization"), "{second_head}");
        assert!(second_head.contains("user-agent: ua/1"), "{second_head}");
    }

    fn wait_for(note: &Arc<Mutex<Option<String>>>) -> Option<String> {
        for _ in 0..200 {
            if let Some(m) = note.lock().unwrap().clone() {
                return Some(m);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        None
    }

    /// REQ-YT-083: the break is asked once when the position reaches its time; a real ad
    /// stops the play with the message, a forecast does not.
    #[test]
    fn a_mid_roll_break_is_asked_once_at_its_time_and_a_real_ad_stops() {
        static ASKED: Mutex<Vec<(usize, u64)>> = Mutex::new(Vec::new());
        for (resp, stops) in [(r#"{"adSlots":[{"adSlotRenderer":{}}]}"#, true), (r#"{"playerAds":[{"x":{"clientForecastingAdRenderer":{}}}]}"#, false)] {
            ASKED.lock().unwrap().clear();
            let w = MidrollWatch::new(
                vec![120_000, 60_000, 60_000],
                Arc::new(move |i, ms| {
                    ASKED.lock().unwrap().push((i, ms));
                    ad_break_verdict(resp)
                }),
                |_| {},
            )
            .unwrap();
            let note = w.note();
            w.observe(59.9);
            std::thread::sleep(Duration::from_millis(50));
            assert!(ASKED.lock().unwrap().is_empty(), "before the time: no request");
            w.observe(60.0);
            w.observe(61.0);
            let m = wait_for(&note);
            assert_eq!(m.as_deref(), stops.then_some(MIDROLL_MSG), "{resp}");
            std::thread::sleep(Duration::from_millis(50));
            assert_eq!(*ASKED.lock().unwrap(), [(0, 60_000)], "once, the duplicate time counts once");
            w.observe(130.0);
            std::thread::sleep(Duration::from_millis(50));
            assert_eq!(ASKED.lock().unwrap().len(), 2, "the next break at 120 s");
        }
        assert!(MidrollWatch::new(Vec::new(), Arc::new(|_, _| BreakVerdict::PlayOn), |_| {}).is_none());
    }

    /// REQ-YT-028: a failed `ad_break` request is tried once more; 2 failures stop.
    #[test]
    fn a_failed_ad_break_request_is_tried_twice_then_stops() {
        let tries = std::cell::Cell::new(0);
        let v = ad_break_with_retry(|| { tries.set(tries.get() + 1); Err("500".into()) }, |_| {});
        assert_eq!((v, tries.get()), (BreakVerdict::Stop, 2));
        tries.set(0);
        let v = ad_break_with_retry(|| { tries.set(tries.get() + 1); if tries.get() == 1 { Err("timeout".into()) } else { Ok("{}".into()) } }, |_| {});
        assert_eq!((v, tries.get()), (BreakVerdict::PlayOn, 2), "the second try answers");
        tries.set(0);
        let v = ad_break_with_retry(|| { tries.set(tries.get() + 1); Ok("{}".into()) }, |_| {});
        assert_eq!((v, tries.get()), (BreakVerdict::PlayOn, 1), "no retry after an answer");
    }

    #[test]
    fn look_alike_hosts_and_http_get_no_cookie_or_no_request() {
        let c = client();
        for url in [
            "https://www.youtube.com.example.com/a",
            "https://evilwww.youtube.com/a",
            "https://sub.www.youtube.com/a",
            "https://youtube.com/a",
            "https://www.youtube.com@evil.example/a",
            "http://www.youtube.com/a",
        ] {
            let h = ping_headers(&c, url);
            assert!(h.iter().all(|(k, _)| k != "Cookie" && k != "Authorization"), "{url}");
        }
        assert!(ping_headers(&c, "https://www.youtube.com/a").iter().any(|(k, _)| k == "Cookie"));
        // `http` is not sent at all; the log names the list and the host, no query.
        LOG_HOSTS.lock().unwrap().clear();
        let http = Arc::new(Rec(Mutex::new(Vec::new()), false));
        let s = PingSender::start(http.clone(), client(), capture_hosts);
        s.send(vec![
            Fire { list: "startPings", url: "http://www.youtube.com/a?q=SECRETQ".into() },
            Fire { list: "startPings", url: "https://www.youtube.com/b".into() },
        ]);
        s.finish();
        let rec = http.0.lock().unwrap().clone();
        assert_eq!(rec.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["https://www.youtube.com/b"]);
        let log = LOG_HOSTS.lock().unwrap().join("\n");
        assert!(log.contains("ad ping startPings skipped: not https host=www.youtube.com"), "{log}");
        assert!(!log.contains("SECRETQ"), "{log}");
    }

    #[test]
    fn urls_come_only_from_the_pings_lists() {
        // No ping list, no request: an ad with no `pings` is not an ad this module plays.
        let pl = parse_placements(&json!({"adPlacements": [start_item(json!({"externalVideoId": "adEEEEEEEE5", "playerVars": ""}))]}));
        assert!(pl.preroll.is_empty());
        assert!(AdPlayer::new(Vec::new(), "C").phase() == Phase::Content);
    }

    // --- mid-roll ---

    #[test]
    fn ad_break_forecast_plays_on_and_real_ad_stops() {
        assert_eq!(ad_break_verdict(r#"{"adThrottled": true}"#), BreakVerdict::PlayOn);
        assert_eq!(ad_break_verdict(r#"{}"#), BreakVerdict::PlayOn);
        assert_eq!(ad_break_verdict(r#"{"adSlots":[{"adSlotRenderer":{}}]}"#), BreakVerdict::Stop);
        assert_eq!(ad_break_verdict(r#"{"playerAds":[{"adPlacementRenderer":{"renderer":{"instreamVideoAdRenderer":{}}}}]}"#), BreakVerdict::Stop);
        assert_eq!(ad_break_verdict(r#"{"playerAds":[{"x":{"clientForecastingAdRenderer":{}}}]}"#), BreakVerdict::PlayOn);
        assert_eq!(ad_break_verdict("not json"), BreakVerdict::Stop);
    }

    #[test]
    fn ad_break_body_has_the_documented_fields() {
        let b = ad_break_body(&json!({"client": {}}), "vid", 1, 120_000, "N");
        assert_eq!((b["videoId"].as_str(), b["breakPositionMs"].as_str(), b["clientPlaybackNonce"].as_str()), (Some("vid"), Some("120000"), Some("N")));
    }
}
