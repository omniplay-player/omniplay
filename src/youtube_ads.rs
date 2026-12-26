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
//! - [`MidrollGate`]: asks `ad_break` before a mid-roll break, holds the video's fragments there,
//!   and tells when the video stops for the ads of the break (Y-ADS-MIDROLL, decision 239).
//!
//! Not sent, by decision: `log_event`, `activeView*` lists, `ad_status.js`, `pagead/id`.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::nfsource::{CLOCK_UNSET, Fatal, SegmentProvider, Track, close_provider, provider_of, register_provider};
use crate::seek_index::SegIndex;
use crate::youtube_play::{AdCounts, Client, Http, ad_audio_format, ad_video_format, count_ads, ustreamer_config};
use crate::youtube_sabr::FormatId;

/// Text for a mid-roll break whose ads cannot be played (REQ-YT-083).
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
    /// `externalVideoId`, or `video_id` of `playerVars`: the `video_id` of this ad's SABR segments.
    pub video_id: String,
    /// Length from `playerVars` (`length_seconds`), in ms.
    pub length_ms: Option<u64>,
    /// `skipOffsetMilliseconds`. None: the ad cannot be skipped.
    pub skip_ms: Option<u64>,
    pub pings: Pings,
    /// The ad's own SABR stream. None when `parse_placements` ran without `streams`.
    pub stream: Option<StreamData>,
}

/// The SABR stream of an ad, from the `player_response` of its `playerVars` (decision 230).
#[derive(Clone, PartialEq, Eq)]
pub struct StreamData {
    /// `serverAbrStreamingUrl`; `youtube_play` transforms its `n`.
    pub url: String,
    /// `videoPlaybackUstreamerConfig`, decoded.
    pub ustreamer_config: Vec<u8>,
    /// The audio format the player decodes (AAC 140).
    pub audio: FormatId,
    /// The video format, picked by the rules of the video itself (decision 233).
    pub video: FormatId,
}

impl std::fmt::Debug for StreamData {
    /// The URL and the configuration are not for logs.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "StreamData {{ ustreamer_config: <{} bytes>, audio itag: {:?}, video itag: {:?} }}", self.ustreamer_config.len(), self.audio.itag, self.video.itag)
    }
}

/// One break position (`adBreakServiceRenderer`): 3 parameters of its `getAdBreakUrl` (decision 234).
#[derive(Clone, PartialEq, Eq)]
pub struct AdBreak {
    /// `token`: the `params` of the `ad_break` request.
    pub token: String,
    /// `index`: the `breakIndex`.
    pub index: u32,
    /// `m_pos_ms`: the `breakPositionMs`, and the place of a mid-roll break.
    pub pos_ms: i64,
}

impl std::fmt::Debug for AdBreak {
    /// The token is not for logs.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AdBreak {{ token: <{} bytes>, index: {}, pos_ms: {} }}", self.token.len(), self.index, self.pos_ms)
    }
}

/// The break positions of a `player` response: `ad_break` tells whether an ad plays there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Breaks {
    /// Before the video.
    pub start: Vec<AdBreak>,
    pub mid: Vec<AdBreak>,
    /// After the video.
    pub end: Option<AdBreak>,
}

/// What `adPlacements` and `adSlots` of a `player` response give.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Placements {
    /// Ads at play position 0, in order.
    pub preroll: Vec<Ad>,
    /// Empty without `streams`.
    pub breaks: Breaks,
    /// The first break that cannot be asked for (`break has no <name> (keys: ...)`), for the log:
    /// parameter names only. It stops the play.
    pub bad_break: Option<String>,
    /// Mid-roll breaks whose 2 positions differ, for the log.
    pub moved: Vec<String>,
    /// Breaks whose position is not known (the kind) and items of an unknown type (the renderer
    /// names), for the log. They stop the play: a break is not left out.
    pub not_known: Vec<String>,
    /// Items that are an ad but not a pre-roll ad this version can play.
    pub unplayable: usize,
    /// What each unplayable item is (renderer type and why), for the log.
    pub unplayable_types: Vec<String>,
    /// Why a pre-roll ad has no stream (`ad<N> playerVars has no ...`), for the log: parameter
    /// names only, no value.
    pub no_stream: Vec<String>,
    /// Real ad items (`adSlotRenderer`) that hold no `instreamVideoAdRenderer`: no video id. The renderer names, the slot type and the trigger event of each, for the log.
    pub without_video: Vec<String>,
    /// Renderers beside the `instreamVideoAdRenderer` of an item that this version does not know
    /// (`<name> n=<count>`, one entry per item), for the log only: the ad of the item is read as before.
    pub beside_ad: Vec<String>,
}

impl Placements {
    /// Only items that are not a video of the player, for the log: no ad, no break, nothing unknown.
    pub fn only_without_video(&self) -> bool {
        !self.without_video.is_empty() && *self == Placements { without_video: self.without_video.clone(), ..Placements::default() }
    }

    /// Why the break has no playable pre-roll ad: some items cannot be played (with their types),
    /// or `preroll` is empty. None when the pre-roll ads can play.
    pub fn stop_reason(&self) -> Option<String> {
        if self.unplayable > 0 {
            Some(format!("{} ad item(s) cannot be played: {}", self.unplayable, self.unplayable_types.join(", ")))
        } else if self.preroll.is_empty() {
            Some("preroll is empty".to_string())
        } else {
            None
        }
    }
}

/// A name from the response for the log; text that is not a plain name shows as `?`.
fn plain_name(v: Option<&Value>) -> &str {
    match v.and_then(Value::as_str) {
        None => "-",
        Some(s) if (1..=80).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') => s,
        Some(_) => "?",
    }
}

/// A key for the log, or `?` when it is not a known structure name (decision 244): a key can be an
/// id, and an id can look like a plain name.
fn known_key(k: &str) -> &str {
    const ENDS: [&str; 5] = ["Renderer", "Endpoint", "Command", "ViewModel", "Metadata"];
    const NAMES: [&str; 15] = [
        "videoId",
        "externalVideoId",
        "playerVars",
        "player_response",
        "content",
        "contents",
        "items",
        "layout",
        "renderingContent",
        "fulfillmentContent",
        "fulfilledLayout",
        "adSlotMetadata",
        "commandMetadata",
        "onTap",
        "innertubeCommand",
    ];
    let letters = (3..=48).contains(&k.len()) && k.starts_with(|c: char| c.is_ascii_lowercase()) && k.bytes().all(|b| b.is_ascii_alphabetic());
    if NAMES.contains(&k) || letters && ENDS.iter().any(|e| k.ends_with(e)) { k } else { "?" }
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

/// The keys that end in `Renderer`, at any depth (names only, no value).
fn renderer_names<'a>(v: &'a Value, out: &mut std::collections::BTreeSet<&'a str>) {
    match v {
        Value::Object(m) => m.iter().for_each(|(k, x)| {
            if k.ends_with("Renderer") {
                out.insert(k);
            }
            renderer_names(x, out);
        }),
        Value::Array(a) => a.iter().for_each(|x| renderer_names(x, out)),
        _ => {}
    }
}

/// Counts the renderers of `v` that are not known and hold no `instreamVideoAdRenderer` (a layout
/// around the ad does). What is in an `instreamVideoAdRenderer` belongs to the ad.
fn unknown_beside_ad<'a>(v: &'a Value, out: &mut BTreeMap<&'a str, usize>) {
    /// The controls and the end screen of an ad (Y-ADS-OBS8, Y-ADS-OBS13).
    const KNOWN: [&str; 10] = [
        "aboutThisAdRenderer",
        "adActionInterstitialRenderer",
        "adBadgeRenderer",
        "adBreakServiceRenderer",
        "adDurationRemainingRenderer",
        "adHoverTextButtonRenderer",
        "adInfoRenderer",
        "buttonRenderer",
        "clientForecastingAdRenderer",
        "playerOverlayLayoutRenderer",
    ];
    match v {
        Value::Object(m) => m.iter().filter(|(k, _)| *k != "instreamVideoAdRenderer").for_each(|(k, x)| {
            if k.ends_with("Renderer") && !KNOWN.contains(&k.as_str()) && find_first(x, "instreamVideoAdRenderer").is_none() {
                *out.entry(known_key(k)).or_default() += 1;
            }
            unknown_beside_ad(x, out);
        }),
        Value::Array(a) => a.iter().for_each(|x| unknown_beside_ad(x, out)),
        _ => {}
    }
}

/// An item of a list in a path of keys.
const LIST: &str = "[i]";

/// A key whose value the player can play. The third one, `instreamVideoAdRenderer`, is looked for
/// before an item counts as one without a video.
fn is_player_key(k: &str) -> bool {
    k == "playerVars" || k == "player_response"
}

/// The path (key names) of each key at any depth that names a video: a player key, or a video id
/// (`videoId`, `externalVideoId`, `video_id`). `at` is the path of `v`; a list is [`LIST`].
fn video_key_paths<'a>(v: &'a Value, at: &mut Vec<&'a str>, out: &mut Vec<Vec<&'a str>>) {
    match v {
        Value::Object(m) => m.iter().for_each(|(k, x)| {
            at.push(k);
            if is_player_key(k) || k.replace('_', "").to_ascii_lowercase().ends_with("videoid") {
                out.push(at.clone());
            }
            video_key_paths(x, at, out);
            at.pop();
        }),
        Value::Array(a) => {
            at.push(LIST);
            a.iter().for_each(|x| video_key_paths(x, at, out));
            at.pop();
        }
        _ => {}
    }
}

/// If `it` is a slot of the web page above its feed. Only a key the player can play makes it a
/// video ad: a video id alone is the video that the banner is about (decision 246).
/// Ok: it is one, with the paths of its video ids for the log. Err: why it is not, for the log.
/// Both have key names only, no value (decision 244).
fn above_feed(it: &Value, slot_type: &str) -> Result<Option<String>, String> {
    const LAYOUT: &str = "aboveFeedAdLayoutRenderer";
    /// The end of a longer path is kept: it tells if the video is only a link.
    const MAX_KEYS: usize = 8;
    const MAX_PATHS: usize = 4;
    if slot_type != "SLOT_TYPE_ABOVE_FEED" {
        return Err("other slotType".to_string());
    }
    if find_first(it, LAYOUT).is_none() {
        return Err(format!("no {LAYOUT}"));
    }
    let mut found = Vec::new();
    video_key_paths(it, &mut Vec::new(), &mut found);
    if found.is_empty() {
        return Ok(None);
    }
    let is_player_path = |path: &[&str]| path.last().is_some_and(|k| is_player_key(k));
    let plays = found.iter().any(|path| is_player_path(path));
    // The player keys come first (false < true), so MAX_PATHS does not hide the reason of a stop.
    let paths: std::collections::BTreeSet<(bool, String)> = found
        .iter()
        .map(|path| {
            let is_id = !is_player_path(path);
            let path = &path[path.iter().position(|k| *k == LAYOUT).unwrap_or(0)..];
            let mut keys: Vec<String> = Vec::new();
            for k in path {
                match keys.last_mut() {
                    Some(list) if *k == LIST => list.push_str(LIST),
                    _ => keys.push(known_key(k).to_string()),
                }
            }
            let cut = keys.len().saturating_sub(MAX_KEYS);
            (is_id, format!("{}{}", if cut > 0 { "..." } else { "" }, keys[cut..].join(".")))
        })
        .collect();
    let more = if paths.len() > MAX_PATHS { format!(" (+{} more)", paths.len() - MAX_PATHS) } else { String::new() };
    let text = format!("video key {}{more}", paths.into_iter().take(MAX_PATHS).map(|(_, path)| path).collect::<Vec<_>>().join(" "));
    if plays { Err(text) } else { Ok(Some(text)) }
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

/// The parameters of `playerVars` (a query string), decoded.
fn player_vars(r: &Value) -> Vec<(String, String)> {
    let pv = r.get("playerVars").and_then(Value::as_str).unwrap_or("");
    url::form_urlencoded::parse(pv.as_bytes()).into_owned().collect()
}

fn var<'a>(vars: &'a [(String, String)], name: &str) -> Option<&'a str> {
    vars.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str()).filter(|v| !v.is_empty())
}

/// The names of the parameters for the log. Text that is not a plain name shows as `?`: a broken
/// query string could have a value there.
fn var_names(vars: &[(String, String)]) -> String {
    let plain = |k: &str| (1..=40).contains(&k.len()) && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    vars.iter().map(|(k, _)| if plain(k) { k.as_str() } else { "?" }).collect::<Vec<_>>().join(",")
}

fn length_of(vars: &[(String, String)]) -> Option<u64> {
    var(vars, "length_seconds")
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|s| s.is_finite() && *s > 0.0)
        .map(|s| (s * 1000.0).round() as u64)
}

/// The text for [`Placements::no_stream`] when `playerVars` has no `what`.
fn missing(vars: &[(String, String)], what: &str) -> String {
    format!("playerVars has no {what} (keys: {})", var_names(vars))
}

/// Reads an `adBreakServiceRenderer`. The error is the text for [`Placements::bad_break`].
fn parse_break(r: &Value) -> Result<AdBreak, String> {
    let url = r.get("getAdBreakUrl").and_then(Value::as_str).unwrap_or("");
    let query = url.split_once('?').map_or("", |(_, q)| q);
    let vars: Vec<(String, String)> = url::form_urlencoded::parse(query.as_bytes()).into_owned().collect();
    let no = |name: &str| format!("break has no {name} (keys: {})", var_names(&vars));
    Ok(AdBreak {
        token: var(&vars, "token").ok_or_else(|| no("token"))?.to_string(),
        index: var(&vars, "index").and_then(|v| v.parse().ok()).ok_or_else(|| no("index"))?,
        pos_ms: var(&vars, "m_pos_ms").and_then(|v| v.parse().ok()).ok_or_else(|| no("m_pos_ms"))?,
    })
}

/// The ad's stream from `playerVars` (decision 230), with a video format up to `max_height`. The
/// error is the text for [`Placements::no_stream`].
fn parse_stream(vars: &[(String, String)], max_height: u32) -> Result<StreamData, String> {
    let no = |what: &str| missing(vars, what);
    let v: Value = var(vars, "player_response").and_then(|t| serde_json::from_str(t).ok()).ok_or_else(|| no("player_response"))?;
    let ustreamer_config = ustreamer_config(&v).ok_or_else(|| no("config"))?;
    let url = v.pointer("/streamingData/serverAbrStreamingUrl").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(|| no("url"))?.to_string();
    let audio = ad_audio_format(&v).ok_or_else(|| no("audio 140"))?;
    let video = ad_video_format(&v, max_height).map_err(|itags| format!("playerVars has no video format (itags: {itags})"))?;
    Ok(StreamData { url, ustreamer_config, audio, video })
}

/// Why an ad cannot be played.
enum BadAd {
    /// No `externalVideoId` (without `streams`) or no `pings`.
    Fields,
    /// The text for [`Placements::no_stream`], without the number of the ad.
    Stream(String),
}

fn parse_ad(r: &Value, streams: Option<u32>) -> Result<Ad, BadAd> {
    let vars = player_vars(r);
    let external = r.get("externalVideoId").and_then(Value::as_str).filter(|s| !s.is_empty());
    let video_id = match (external, var(&vars, "video_id")) {
        (Some(a), Some(b)) if streams.is_some() && a != b => return Err(BadAd::Stream("externalVideoId is not the video_id of playerVars".into())),
        (Some(a), _) => a,
        (None, _) if streams.is_none() => return Err(BadAd::Fields),
        (None, Some(b)) => b,
        (None, None) => return Err(BadAd::Stream(missing(&vars, "video_id"))),
    };
    let pings = parse_pings(r.get("pings").ok_or(BadAd::Fields)?);
    let stream = streams.map(|h| parse_stream(&vars, h)).transpose().map_err(BadAd::Stream)?;
    let skip_ms = find_first(r, "skipOffsetMilliseconds").and_then(as_u64);
    Ok(Ad { video_id: video_id.to_string(), length_ms: length_of(&vars), skip_ms, pings, stream })
}

/// Reads `adPlacements` (old format) and `adSlots` (new format). A pre-roll item is
/// `AD_PLACEMENT_KIND_START` or a slot with `SLOT_TRIGGER_EVENT_BEFORE_CONTENT`. A
/// `clientForecastingAdRenderer` item is a forecast and gives nothing. A pre-roll item whose ad
/// lacks its video id or `pings` counts as `unplayable`. With `streams` (ads on;
/// the value is the height limit of the video format) the SABR stream of each ad is read too, and
/// an ad without one is `unplayable`.
pub fn parse_placements(player: &Value, streams: Option<u32>) -> Placements {
    parse_items(player, streams, false)
}

/// [`parse_placements`]. `one_break`: the response is about one break only, so every ad in it is an
/// ad of this break (in [`Placements::preroll`]), whatever its kind or trigger event says. An item
/// without a video is then not known, but for the controls of an ad and the slots of the page
/// above the feed.
fn parse_items(player: &Value, streams: Option<u32>, one_break: bool) -> Placements {
    let mut p = Placements::default();
    let mut items: Vec<&Value> = Vec::new();
    for key in ["adPlacements", "adSlots"] {
        if let Some(a) = player.get(key).and_then(Value::as_array) {
            items.extend(a);
        }
    }
    // The number of the pre-roll ad, playable or not.
    let mut n = 0;
    for it in items {
        let mut renderers = Vec::new();
        find_all(it, "instreamVideoAdRenderer", &mut renderers);
        let kind = it.pointer("/adPlacementRenderer/config/adPlacementConfig/kind").and_then(Value::as_str);
        let trigger = it.pointer("/adSlotRenderer/adSlotMetadata/triggerEvent").or_else(|| it.pointer("/adSlotRenderer/fulfillmentContent/fulfillmentTriggerEvent")).and_then(Value::as_str);
        let preroll = one_break || kind == Some("AD_PLACEMENT_KIND_START") || trigger == Some("SLOT_TRIGGER_EVENT_BEFORE_CONTENT");
        if renderers.is_empty() {
            // Forecast, break position or a slot without an ad now.
            let c = count_ads(std::slice::from_ref(it));
            let names = || {
                let mut names = std::collections::BTreeSet::new();
                renderer_names(it, &mut names);
                names.into_iter().collect::<Vec<_>>().join("+")
            };
            if c.real > 0 {
                let meta = find_first(it, "adSlotMetadata");
                let slot_type = plain_name(meta.and_then(|m| m.get("slotType")));
                let event = plain_name(meta.and_then(|m| m.get("triggerEvent")).or_else(|| find_first(it, "fulfillmentTriggerEvent")));
                let line = format!("{} slotType={slot_type} triggerEvent={event}", names());
                // The controls of an ad (decisions 231, 233). In a mid-roll response any other item
                // without a video may be an ad: the video does not go on without it.
                let controls = slot_type == "SLOT_TYPE_IN_PLAYER" && event == "SLOT_TRIGGER_EVENT_LAYOUT_ID_ENTERED";
                // A slot of the web page above its feed, outside the player (decisions 243, 246).
                match above_feed(it, slot_type) {
                    Err(why) if one_break && !controls => p.not_known.push(format!("item without a video ({line}; not above the feed: {why})")),
                    Ok(Some(paths)) => p.without_video.push(format!("{line} ({paths})")),
                    _ => p.without_video.push(line),
                }
            } else if c.unknown > 0 {
                p.not_known.push(format!("item ({})", names()));
            }
            if streams.is_none() {
                // Without the switch a break stops as an unknown item: its URL is not read.
                continue;
            }
            let mut found = Vec::new();
            find_all(it, "adBreakServiceRenderer", &mut found);
            let place = || format!("break ({})", plain_name(it.pointer("/adPlacementRenderer/config/adPlacementConfig/kind")));
            if found.is_empty() && c.real > 0 && kind == Some("AD_PLACEMENT_KIND_MILLISECONDS") {
                // An ad during the video that `ad_break` cannot be asked for.
                p.not_known.push(place());
            }
            for r in found {
                let b = match parse_break(r) {
                    Ok(b) => b,
                    Err(why) => {
                        p.bad_break.get_or_insert(why);
                        continue;
                    }
                };
                match kind {
                    Some("AD_PLACEMENT_KIND_START") => p.breaks.start.push(b),
                    Some("AD_PLACEMENT_KIND_MILLISECONDS") => {
                        let offset = it.pointer("/adPlacementRenderer/config/adPlacementConfig/adTimeOffset/offsetStartMilliseconds").and_then(as_u64);
                        if let Some(ms) = offset.filter(|ms| i64::try_from(*ms) != Ok(b.pos_ms)) {
                            p.moved.push(format!("ad break index={} m_pos_ms={} offsetStartMilliseconds={ms}", b.index, b.pos_ms));
                        }
                        p.breaks.mid.push(b);
                    }
                    Some("AD_PLACEMENT_KIND_END") => {
                        p.breaks.end.get_or_insert(b);
                    }
                    _ => p.not_known.push(place()),
                }
            }
            continue;
        }
        let mut beside = BTreeMap::new();
        unknown_beside_ad(it, &mut beside);
        if !beside.is_empty() {
            p.beside_ad.push(beside.iter().map(|(k, n)| format!("{k} n={n}")).collect::<Vec<_>>().join(", "));
        }
        if !preroll {
            p.unplayable += renderers.len();
            p.unplayable_types.extend(renderers.iter().map(|_| "instreamVideoAdRenderer (not a pre-roll)".to_string()));
            continue;
        }
        for r in renderers {
            n += 1;
            let why = match parse_ad(r, streams) {
                Ok(a) => {
                    p.preroll.push(a);
                    continue;
                }
                Err(BadAd::Fields) => "no externalVideoId or pings",
                Err(BadAd::Stream(why)) => {
                    p.no_stream.push(format!("ad{n} {why}"));
                    "no stream in playerVars"
                }
            };
            p.unplayable += 1;
            p.unplayable_types.push(format!("instreamVideoAdRenderer ({why})"));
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
    /// How many ads at the end of `ads` no list names ([`AdPlayer::add_unlisted`]).
    unlisted: usize,
}

impl AdPlayer {
    /// `ads` empty: the phase is [`Phase::Content`].
    pub fn new(ads: Vec<Ad>, cpn: &str) -> AdPlayer {
        let phase = if ads.is_empty() { Phase::Content } else { Phase::Ad };
        let mut p = AdPlayer { ads, idx: 0, phase, started: false, quartiles: 0, progress_done: Vec::new(), last_pos_ms: 0, cpn: cpn.to_string(), unlisted: 0 };
        p.reset_ad();
        p
    }

    /// One more ad after the others, that the server sends but no list names (decision 218). There is
    /// no data about it: no skip time, so no button, and no `pings`. Call it before the first ad plays.
    pub fn add_unlisted(&mut self, video_id: String, length_ms: Option<u64>) {
        self.ads.push(Ad { video_id, length_ms, skip_ms: None, pings: Pings::default(), stream: None });
        self.unlisted += 1;
        self.phase = Phase::Ad;
    }

    /// The ads of a new `player` response (decision 226): the same count; the ads that are over and
    /// one that already started keep their data, and so do the unlisted ones. False: they do not fit, nothing changes.
    pub fn replace(&mut self, new: Vec<Ad>) -> bool {
        if self.phase != Phase::Ad {
            return true;
        }
        let listed = self.ads.len() - self.unlisted;
        let keep = (self.idx + usize::from(self.started)).min(listed);
        if new.len() != listed || new.iter().zip(&self.ads).take(keep).any(|(n, o)| n.video_id != o.video_id) {
            return false;
        }
        self.ads.splice(keep..listed, new.into_iter().skip(keep));
        if !self.started {
            self.reset_ad();
        }
        true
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

    /// The user leaves during an ad: `closePings`. An ad that has not started (it loads) sends
    /// nothing: the user did not see it (lead, PR #970).
    pub fn close(&mut self) -> Vec<Fire> {
        let out = if self.started { self.event(AdEvent::Close) } else { Vec::new() };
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
        self.finish_within(FINISH_WAIT);
    }

    /// [`PingSender::finish`] with a time limit of the caller.
    pub fn finish_within(&self, wait: Duration) {
        self.tx.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(d) = self.done.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = d.recv_timeout(wait);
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
    skipped: Arc<AtomicBool>,
}

impl AdRun {
    pub fn new(ads: Vec<Ad>, cpn: &str, sender: PingSender, log: fn(&str)) -> AdRun {
        AdRun { st: Mutex::new(RunState { player: AdPlayer::new(ads, cpn), paused: false, ended: false }), sender, log, skipped: Arc::default() }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, RunState> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// See [`AdPlayer::add_unlisted`].
    pub fn add_unlisted(&self, video_id: String, length_ms: Option<u64>) {
        self.lock().player.add_unlisted(video_id, length_ms);
    }

    /// True once the user skipped an ad of this break.
    pub fn skipped(&self) -> Arc<AtomicBool> {
        self.skipped.clone()
    }

    /// See [`AdPlayer::replace`].
    pub fn replace(&self, ads: Vec<Ad>) -> bool {
        self.lock().player.replace(ads)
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
        self.skipped.store(true, Ordering::SeqCst);
        drop(st);
        self.sender.send(fires);
        true
    }

    /// A stage failed (REQ-YT-084): `errorPings`. The caller stops the whole play.
    pub fn fail(&self) {
        let fires = self.lock().player.fail();
        self.sender.send(fires);
    }

    /// The user left during an ad: `closePings`, when it has started.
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
        self.finish_within(FINISH_WAIT);
    }

    /// [`AdRun::finish`] with a time limit of the caller.
    pub fn finish_within(&self, wait: Duration) {
        (self.log)("ad run finish");
        self.sender.finish_within(wait);
    }
}

// ---------------------------------------------------------------------------
// Mid-roll (REQ-YT-083)
// ---------------------------------------------------------------------------

/// The body of `POST /youtubei/v1/player/ad_break` for the break `b`, sent at the play position
/// `now_ms` (decision 234). The web page also sends data of its browser (`adBlock`,
/// `adSignalsInfoString`, the player size, ...): the player has no real values for it and leaves it out.
pub fn ad_break_body(context: &Value, b: &AdBreak, cpn: &str, now_ms: u64, signature_timestamp: Option<u32>) -> Value {
    let mut body = json!({
        "context": context,
        "params": b.token,
        "breakIndex": b.index,
        "breakPositionMs": b.pos_ms.to_string(),
        "clientPlaybackNonce": cpn,
        "currentMediaTimeMs": now_ms,
        "getAdBreakContext": { "isSabr": true },
    });
    if let Some(sts) = signature_timestamp {
        body["overridePlaybackContext"] = json!({ "contentPlaybackContext": { "signatureTimestamp": sts } });
    }
    body
}

/// What an `ad_break` response says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BreakVerdict {
    /// No ad, or a forecast only: play on.
    PlayOn,
    /// Play these ads at the break, then go on from there. All of them have a stream.
    Ads(Vec<Ad>),
    /// A real or unknown ad that is not in [`BreakVerdict::Ads`]: stop.
    Stop,
}

/// The items of an `ad_break` response: `playerAds`, `adPlacements` and `adSlots`. None: the
/// response is not a JSON object, or one of the 3 has a value that is not a list.
fn ad_break_items(resp: &str) -> Option<Vec<Value>> {
    let v = serde_json::from_str::<Value>(resp).ok().filter(Value::is_object)?;
    let mut items = Vec::new();
    for list in ["playerAds", "adPlacements", "adSlots"].iter().filter_map(|k| v.get(k)) {
        items.extend(list.as_array()?.iter().cloned());
    }
    Some(items)
}

/// Reads an `ad_break` response with the rule of REQ-YT-028: only `clientForecastingAdRenderer`
/// items are a forecast. A response without items (`adThrottled: true`) means no ad; items count
/// also beside `adThrottled`. A response that cannot be read ([`ad_break_items`]) stops (better to
/// stop than to skip an ad). It never gives [`BreakVerdict::Ads`]: the caller reads the ads.
pub fn ad_break_verdict(resp: &str) -> BreakVerdict {
    let Some(items) = ad_break_items(resp) else { return BreakVerdict::Stop };
    let AdCounts { real, unknown, breaks, .. } = count_ads(&items);
    if real + unknown + breaks > 0 { BreakVerdict::Stop } else { BreakVerdict::PlayOn }
}

/// The ads of an `ad_break` response for the break before the video. `max_height`: see [`parse_placements`].
pub fn ad_break_placements(resp: &str, max_height: u32) -> Placements {
    parse_placements(&json!({"adPlacements": ad_break_items(resp)}), Some(max_height))
}

/// The ads of an `ad_break` response for a mid-roll break (decision 239): every ad of the response,
/// in [`Placements::preroll`]. `max_height`: see [`parse_placements`].
pub fn midroll_placements(resp: &str, max_height: u32) -> Placements {
    parse_items(&json!({"adPlacements": ad_break_items(resp)}), Some(max_height), true)
}

/// `ad_break` goes out when the play position is this close to the break (the web page: about 9.9 s,
/// Y-ADS-OBS11 and 12).
const ASK_AHEAD_US: i64 = 10_000_000;
/// How often the thread of the gate looks at the clock for [`ASK_AHEAD_US`].
const WATCH_POLL: Duration = Duration::from_millis(100);
/// A clock that stands still for [`STILL_TIME`] this close before a break is at the break when all
/// tracks wait at the gate: the last fragment before it can end a little earlier.
const STILL_NEAR_US: i64 = 500_000;
const STILL_TIME: Duration = Duration::from_millis(300);
/// The video goes on at the break itself unless it stopped this far after it (a seek past it).
const RESUME_EXACT_US: i64 = 1_000_000;
/// A break that was not asked for yet (a seek past it) is asked for when the play position is this
/// close to the first fragment it holds, and a stop shows its message then. The
/// engine needs data ahead of its clock: without the lead it would wait at each break, or its
/// clock could stop just before the fragment and never get there.
const BREAK_LEAD_US: i64 = 2_000_000;
/// How often a held fragment looks at the clock.
const GATE_POLL: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    /// Not asked yet.
    None,
    /// The request is out.
    Asked,
    /// No ad, or its ads were played.
    PlayOn,
    /// The receiver has the ads: the video stops at the break.
    Ads,
    Stop,
}

struct Midroll {
    ad_break: AdBreak,
    answer: Answer,
}

impl Midroll {
    fn at_us(&self) -> i64 {
        self.ad_break.pos_ms.saturating_mul(1000)
    }
}

/// Sends `ad_break` for the break at a play position (ms). Blocks until the answer.
pub type AskBreak = Box<dyn Fn(&AdBreak, u64) -> BreakVerdict + Send + Sync>;

/// Takes the ads of a break. False: they cannot be played.
pub type TakeAds = Box<dyn Fn(&AdBreak, Vec<Ad>) -> bool + Send + Sync>;

/// The mid-roll breaks of one playback (REQ-YT-083). It sits between the engine and the video's
/// tracks ([`MidrollGate::wrap`]): a fragment that goes past a break is given to the engine only
/// after `ad_break` answered. Fragments are whole, so the one that holds the break waits too. The
/// request goes out [`ASK_AHEAD_US`] before the break, or, after a seek past it, when its fragment
/// is needed. An answer is kept: each break is asked for once, also after a seek back.
///
/// - No ad: the fragments pass.
/// - Ads that the receiver took ([`MidrollGate::set_receiver`]): the fragment that holds the break
///   passes, so the video plays up to the break; the ones that start at or after it do not.
///   [`MidrollGate::reached`] tells when the clock is there. After [`MidrollGate::played`] all pass.
/// - Anything else, also ads without a receiver: the play ends with [`MIDROLL_MSG`]. The fragment
///   does not pass; an engine that already has it (the break was added later) is stopped with
///   [`MidrollGate::reached`] (decision 242).
///
/// [`MidrollGate::add`] adds the breaks of a repeated `player` response.
pub struct MidrollGate {
    /// In order of the position, each position once.
    breaks: Mutex<Vec<Midroll>>,
    cv: Condvar,
    ask: AskBreak,
    receiver: OnceLock<TakeAds>,
    /// The tracks behind the gate, for the play position.
    tracks: Mutex<Vec<Weak<GatedTrack>>>,
    /// The play position (µs) seen last by [`MidrollGate::reached`], and since when it stands there
    /// with all tracks at the gate.
    still: Mutex<Option<(i64, Instant)>>,
    watching: AtomicBool,
}

impl MidrollGate {
    pub fn new(breaks: &[AdBreak], ask: AskBreak) -> MidrollGate {
        let gate = MidrollGate { breaks: Mutex::default(), cv: Condvar::new(), ask, receiver: OnceLock::new(), tracks: Mutex::default(), still: Mutex::default(), watching: AtomicBool::new(false) };
        gate.add(breaks);
        gate
    }

    /// The caller plays the ads of a break with `r`. Only the first call counts. From now on an engine
    /// that ends does not close the video's stream: the video goes on after the ads
    /// (`SabrMedia::close_all` ends it).
    pub fn set_receiver(&self, r: TakeAds) {
        let _ = self.receiver.set(r);
    }

    /// The tracks behind the gate.
    fn live_tracks(&self) -> Vec<Arc<GatedTrack>> {
        let mut tracks = self.tracks.lock().unwrap_or_else(|e| e.into_inner());
        tracks.retain(|t| t.strong_count() > 0);
        tracks.iter().filter_map(Weak::upgrade).collect()
    }

    /// The play position (µs) of the engine that plays the video. None: no engine plays it.
    fn now_us(&self) -> Option<i64> {
        self.live_tracks().iter().find_map(|t| t.now_us())
    }

    /// Where the fragment starts (µs) that all tracks of the engine wait for at the gate, the
    /// earliest one. None: a track does not wait only here, so it may wait for the network.
    fn waiting_us(&self) -> Option<i64> {
        let playing = self.live_tracks().into_iter().filter(|t| t.now_us().is_some());
        playing.map(|t| t.waiting_us()).collect::<Option<Vec<_>>>()?.into_iter().min()
    }

    /// Is the video at a break whose ads the receiver has, or at one that stops the play
    /// ([`MidrollGate::stops_at`])? Then its position (ms) and where the video goes on after the ads
    /// (µs). Call it on each player pass.
    pub fn reached(&self, paused: bool) -> Option<(i64, i64)> {
        let now = self.now_us()?;
        let waiting = self.waiting_us();
        let mut still = self.still.lock().unwrap_or_else(|e| e.into_inner());
        if paused || waiting.is_none() {
            *still = None;
        } else if still.is_none_or(|(at, _)| at != now) {
            *still = Some((now, Instant::now()));
        }
        let stands = still.is_some_and(|(_, since)| since.elapsed() >= STILL_TIME);
        let st = self.breaks.lock().unwrap_or_else(|e| e.into_inner());
        let at_end = |at: i64| stands && at - now < STILL_NEAR_US && waiting.is_some_and(|w| w >= at);
        let b = st.iter().find(|b| matches!(b.answer, Answer::Ads | Answer::Stop) && (b.at_us() <= now || at_end(b.at_us())))?;
        let resume_us = if now < b.at_us() + RESUME_EXACT_US { b.at_us() } else { now };
        Some((b.ad_break.pos_ms, resume_us))
    }

    /// The play ends at the break at `pos_ms` with [`MIDROLL_MSG`]: its ads cannot be played.
    pub fn stops_at(&self, pos_ms: i64) -> bool {
        let st = self.breaks.lock().unwrap_or_else(|e| e.into_inner());
        st.iter().any(|b| b.ad_break.pos_ms == pos_ms && b.answer == Answer::Stop)
    }

    /// The ads of the break at `pos_ms` were played or skipped: the video passes it from now on.
    pub fn played(&self, pos_ms: i64) {
        let mut st = self.breaks.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(b) = st.iter_mut().find(|b| b.ad_break.pos_ms == pos_ms) {
            b.answer = Answer::PlayOn;
        }
        self.cv.notify_all();
    }

    /// Asks for `b` (its answer is [`Answer::Asked`]) and keeps the answer. Blocks.
    fn resolve(&self, b: &AdBreak, now_us: i64) {
        let answer = match (self.ask)(b, u64::try_from(now_us / 1000).unwrap_or(0)) {
            BreakVerdict::PlayOn => Answer::PlayOn,
            BreakVerdict::Stop => Answer::Stop,
            BreakVerdict::Ads(ads) => match self.receiver.get() {
                Some(take) if take(b, ads) => Answer::Ads,
                Some(_) => Answer::Stop,
                None => {
                    eprintln!("[youtube_ads] ad break index={}: nothing here plays its ads, stop", b.index);
                    Answer::Stop
                }
            },
        };
        let mut st = self.breaks.lock().unwrap_or_else(|e| e.into_inner());
        // `add` may have moved it.
        if let Some(m) = st.iter_mut().find(|m| m.ad_break.pos_ms == b.pos_ms) {
            m.answer = answer;
        }
        self.cv.notify_all();
    }

    /// Asks for the break that the play position comes near, if any, or for one that it has passed
    /// (a seek, or a break added behind it: the engine may need no more fragment, decision 242).
    /// One break at a time: the next one waits until the ads of the one before were played.
    fn ask_ahead(&self) {
        let mut st = self.breaks.lock().unwrap_or_else(|e| e.into_inner());
        let Some(now) = self.now_us() else { return };
        if st.iter().any(|b| matches!(b.answer, Answer::Asked | Answer::Ads)) {
            return;
        }
        let near = |b: &&mut Midroll| b.answer == Answer::None && b.at_us() - ASK_AHEAD_US <= now;
        let Some(b) = st.iter_mut().find(near) else { return };
        b.answer = Answer::Asked;
        let asked = b.ad_break.clone();
        drop(st);
        self.resolve(&asked, now);
    }

    /// The thread behind [`MidrollGate::ask_ahead`]. It ends with the gate.
    fn watch(self: &Arc<Self>) {
        if self.watching.swap(true, Ordering::SeqCst) {
            return;
        }
        let gate = Arc::downgrade(self);
        let spawned = std::thread::Builder::new().name("yt-midroll".into()).spawn(move || {
            while let Some(g) = gate.upgrade() {
                g.ask_ahead();
                drop(g);
                std::thread::sleep(WATCH_POLL);
            }
        });
        if let Err(e) = spawned {
            // The breaks are still asked for, when their fragment is needed (`pass`).
            eprintln!("[youtube_ads] no mid-roll thread: {:?}", e.kind());
        }
    }

    /// Adds the breaks at positions that are not there yet and gives their number. A break that is
    /// there keeps its answer; one not asked for yet takes the new token and index.
    pub fn add(&self, breaks: &[AdBreak]) -> usize {
        let mut st = self.breaks.lock().unwrap_or_else(|e| e.into_inner());
        let before = st.len();
        for b in breaks {
            match st.binary_search_by_key(&b.pos_ms, |m| m.ad_break.pos_ms) {
                Err(i) => st.insert(i, Midroll { ad_break: b.clone(), answer: Answer::None }),
                Ok(i) if st[i].answer == Answer::None => st[i].ad_break = b.clone(),
                Ok(_) => {}
            }
        }
        st.len() - before
    }

    /// `t` behind the gate. None: `t` has no provider.
    pub fn wrap(self: &Arc<Self>, t: &Track) -> Option<Track> {
        self.wrap_from(t, None)
    }

    /// [`MidrollGate::wrap`] for a video that goes on at `start_us` after a break. An engine always
    /// asks for the start of the video before its seek to the position: nothing is sent for that.
    pub fn wrap_from(self: &Arc<Self>, t: &Track, start_us: Option<i64>) -> Option<Track> {
        let inner = provider_of(&t.url)?;
        let track = Arc::new(GatedTrack { inner, inner_url: t.url.clone(), gate: self.clone(), st: Mutex::new(GatedState { index: None, job: 0, closed: false, target_us: 0, clock: None, stale_us: CLOCK_UNSET, start_us, held_job: None, requests: Vec::new(), next_request: 0 }) });
        self.tracks.lock().unwrap_or_else(|e| e.into_inner()).push(Arc::downgrade(&track));
        self.watch();
        Some(Track { url: register_provider(track), sidx: t.sidx })
    }

    /// Waits until the fragment `start_us..end_us` may go to the engine. `due`: may a request go out
    /// now, and the play position (µs). None: the caller's job is over, and `pass` gives false.
    /// Error: the play stops.
    fn pass(&self, start_us: i64, end_us: i64, due: impl Fn() -> Option<(bool, i64)>) -> anyhow::Result<bool> {
        let mut st = self.breaks.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            let Some((due, now_us)) = due() else { return Ok(false) };
            let Some(i) = st.iter().position(|b| b.at_us() < end_us && b.answer != Answer::PlayOn) else { return Ok(true) };
            match st[i].answer {
                // The video plays up to the break: the fragment that holds it is needed.
                Answer::Ads if start_us < st[i].at_us() => return Ok(true),
                Answer::Stop if due => return Err(Fatal(MIDROLL_MSG.into()).into()),
                Answer::None if due => {
                    st[i].answer = Answer::Asked;
                    let asked = st[i].ad_break.clone();
                    drop(st);
                    self.resolve(&asked, now_us);
                    st = self.breaks.lock().unwrap_or_else(|e| e.into_inner());
                }
                _ => st = self.cv.wait_timeout(st, GATE_POLL).unwrap_or_else(|e| e.into_inner()).0,
            }
        }
    }
}

struct GatedState {
    index: Option<SegIndex>,
    /// Counts the `begin` calls: a wait of an older job ends.
    job: u64,
    closed: bool,
    /// Where the job starts.
    target_us: i64,
    clock: Option<Arc<AtomicI64>>,
    /// The clock when the job began: the position before a seek, until the clock moves.
    stale_us: i64,
    /// Where the video goes on ([`MidrollGate::wrap_from`]), until the first job.
    start_us: Option<i64>,
    /// The engine's first job of a video that goes on: it gets no fragment, a seek follows.
    held_job: Option<u64>,
    /// The fragments asked for and not given yet. After a seek the engine may ask for 2 at once:
    /// the one it starts in and the next one.
    requests: Vec<Request>,
    next_request: u64,
}

/// A fragment that the engine waits for.
struct Request {
    id: u64,
    job: u64,
    /// Where the fragment starts (µs).
    start_us: i64,
    /// It waits at the gate, not for the network.
    at_gate: bool,
}

impl GatedState {
    /// The play position (µs): the clock once it moved, else where the job starts.
    fn now_us(&self) -> i64 {
        let clock = self.clock.as_ref().map(|c| c.load(Ordering::Relaxed)).filter(|c| *c != CLOCK_UNSET && *c != self.stale_us);
        clock.unwrap_or(self.target_us)
    }
}

/// A track of the video behind the [`MidrollGate`].
struct GatedTrack {
    inner: Arc<dyn SegmentProvider>,
    inner_url: String,
    gate: Arc<MidrollGate>,
    st: Mutex<GatedState>,
}

impl GatedTrack {
    fn lock(&self) -> std::sync::MutexGuard<'_, GatedState> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The play position (µs). None: no engine plays this track.
    fn now_us(&self) -> Option<i64> {
        let st = self.lock();
        (st.job > 0 && !st.closed).then(|| st.now_us())
    }

    /// Where the first fragment starts (µs) that waits at the gate now. None: none does, or
    /// another one of this job is on its way.
    fn waiting_us(&self) -> Option<i64> {
        let st = self.lock();
        let requests = st.requests.iter().filter(|r| r.job == st.job);
        requests.map(|r| r.at_gate.then_some(r.start_us)).collect::<Option<Vec<_>>>()?.into_iter().min()
    }

    /// [`SegmentProvider::segment`] for the request `id`, noted in [`GatedState::requests`].
    fn fetch(&self, i: usize, id: u64, start_us: i64, end_us: i64, due: impl Fn() -> Option<(bool, i64)>) -> anyhow::Result<Option<Arc<[u8]>>> {
        let pass = || {
            self.at_gate(id, true);
            let passed = self.gate.pass(start_us, end_us, &due);
            self.at_gate(id, false);
            passed
        };
        if !pass()? {
            return Ok(None);
        }
        let segment = self.inner.segment(i)?;
        // A repeated `player` request while the fragment was on its way may have added a break.
        Ok(if pass()? { segment } else { None })
    }

    fn at_gate(&self, id: u64, on: bool) {
        self.lock().requests.iter_mut().filter(|r| r.id == id).for_each(|r| r.at_gate = on);
    }
}

impl SegmentProvider for GatedTrack {
    fn service(&self) -> &'static str {
        self.inner.service()
    }

    fn load(&self) -> anyhow::Result<(Vec<u8>, SegIndex)> {
        let (init, index) = self.inner.load()?;
        self.lock().index = Some(index.clone());
        Ok((init, index))
    }

    fn begin(&self, target_us: Option<i64>) {
        let mut st = self.lock();
        st.job += 1;
        let start = st.start_us.take().filter(|_| target_us.is_none());
        st.held_job = start.map(|_| st.job);
        let target_us = target_us.or(start);
        st.target_us = target_us.unwrap_or(0);
        st.stale_us = st.clock.as_ref().map_or(CLOCK_UNSET, |c| c.load(Ordering::Relaxed));
        drop(st);
        self.inner.begin(target_us);
    }

    fn position(&self, us: i64) {
        self.inner.position(us);
    }

    fn set_clock(&self, clock: Arc<AtomicI64>) {
        self.lock().clock = Some(clock.clone());
        self.inner.set_clock(clock);
    }

    fn segment(&self, i: usize) -> anyhow::Result<Option<Arc<[u8]>>> {
        let (job, bounds) = {
            let st = self.lock();
            (st.job, st.index.as_ref().and_then(|x| x.bounds_us(i)))
        };
        let Some((start_us, end_us)) = bounds else { return Ok(None) };
        let due = || {
            let st = self.lock();
            if st.closed || st.job != job {
                return None;
            }
            let now_us = st.now_us();
            Some((start_us <= now_us.saturating_add(BREAK_LEAD_US), now_us))
        };
        while self.lock().held_job == Some(job) {
            if due().is_none() {
                return Ok(None);
            }
            std::thread::sleep(GATE_POLL);
        }
        let id = {
            let mut st = self.lock();
            let id = st.next_request;
            st.next_request += 1;
            st.requests.push(Request { id, job, start_us, at_gate: false });
            id
        };
        let segment = self.fetch(i, id, start_us, end_us, due);
        self.lock().requests.retain(|r| r.id != id);
        segment
    }

    fn close(&self) {
        let now_us = {
            let mut st = self.lock();
            st.closed = true;
            st.now_us()
        };
        if self.gate.receiver.get().is_some() {
            // The video may go on after the ads of a break: its stream stays, with nothing to do.
            self.inner.begin(Some(now_us));
        } else {
            close_provider(&self.inner_url);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::youtube_play::Error;
    use std::sync::Mutex;

    fn ping(u: &str) -> Value {
        json!({"baseUrl": u})
    }

    /// The `playerVars` of an ad, with the given `player_response`.
    fn vars(id: &str, len: u64, pr: &Value) -> String {
        url::form_urlencoded::Serializer::new(String::new()).extend_pairs([("video_id", id), ("length_seconds", &len.to_string()), ("x", "y"), ("player_response", &pr.to_string())]).finish()
    }

    fn vp9(itag: u32, height: u32) -> Value {
        json!({"itag": itag, "mimeType": "video/webm; codecs=\"vp9\"", "height": height, "bitrate": 9, "lastModified": "8"})
    }

    fn avc(itag: u32, height: u32) -> Value {
        json!({"itag": itag, "mimeType": "video/mp4; codecs=\"avc1.4d400c\"", "height": height, "bitrate": 5, "lastModified": "9"})
    }

    fn player_response(config: &str) -> Value {
        json!({
            "playerConfig": {"mediaCommonConfig": {"mediaUstreamerRequestConfig": {"videoPlaybackUstreamerConfig": config}}},
            "streamingData": {"serverAbrStreamingUrl": "https://rr1.example/videoplayback?sig=SECRETSIG", "adaptiveFormats": [{"itag": 140, "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 1, "lastModified": "7"}, vp9(278, 144), avc(160, 144)]},
        })
    }

    fn renderer(id: &str, skip: Option<u64>, len: u64, host: &str) -> Value {
        let mut pings = serde_json::Map::new();
        for n in ["impressionPings", "startPings", "firstQuartilePings", "secondQuartilePings", "thirdQuartilePings", "completePings", "skipPings", "closePings", "errorPings", "pausePings", "resumePings", "mutePings", "unmutePings", "activeViewMeasurablePings"] {
            pings.insert(n.into(), json!([ping(&format!("https://{host}/{id}/{n}?x=1")), ping(&format!("https://other.example/{id}/{n}"))]));
        }
        pings.insert("progressPings".into(), json!([{"baseUrl": format!("https://{host}/{id}/p5"), "offsetMilliseconds": "5000"}]));
        let mut r = json!({"externalVideoId": id, "playerVars": vars(id, len, &player_response("AQID")), "pings": Value::Object(pings)});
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
        parse_placements(&p, Some(1080)).preroll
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

    /// Decision 230: id, configuration, URL and AAC 140 from `playerVars`; both base64 alphabets.
    #[test]
    fn the_stream_of_an_ad_comes_from_its_player_vars() {
        let id = "adAAAAAAAA1";
        for config in ["+//+Bw==", "-__-Bw"] {
            let mut r = renderer(id, None, 8, "www.youtube.com");
            r["playerVars"] = json!(vars(id, 8, &player_response(config)));
            // Without `externalVideoId` the id is the `video_id` of `playerVars`.
            r.as_object_mut().unwrap().remove("externalVideoId");
            let pl = parse_placements(&json!({"adPlacements": [start_item(r)]}), Some(1080));
            assert_eq!((pl.stop_reason(), pl.preroll[0].video_id.as_str()), (None, id));
            let s = pl.preroll[0].stream.as_ref().unwrap();
            assert_eq!(s.ustreamer_config, [0xfb, 0xff, 0xfe, 7], "{config}");
            assert_eq!((s.url.as_str(), s.audio.itag, s.audio.last_modified), ("https://rr1.example/videoplayback?sig=SECRETSIG", Some(140), Some(7)));
            // Decision 233: H.264 160, not VP9 278.
            assert_eq!((s.video.itag, s.video.last_modified), (Some(160), Some(9)));
            assert!(!format!("{pl:?}").contains("SECRETSIG"));
        }
    }

    #[test]
    fn an_ad_without_a_stream_or_with_two_ids_is_unplayable() {
        let id = "adBBBBBBBB2";
        let check = |external: Option<&str>, player_vars: String, why: &str| {
            let mut r = renderer(id, None, 8, "www.youtube.com");
            r["externalVideoId"] = json!(external);
            r["playerVars"] = json!(player_vars);
            let pl = parse_placements(&json!({"adPlacements": [start_item(renderer("adAAAAAAAA1", None, 8, "www.youtube.com")), start_item(r)]}), Some(1080));
            assert_eq!((pl.preroll.len(), pl.unplayable, pl.no_stream.clone()), (1, 1, vec![format!("ad2 {why}")]));
            assert!(pl.stop_reason().is_some());
        };
        let keys = "(keys: video_id,length_seconds,x,player_response)";
        for (path, what) in [("/playerConfig", "config"), ("/streamingData/serverAbrStreamingUrl", "url"), ("/streamingData/adaptiveFormats", "audio 140")] {
            let mut pr = player_response("AQID");
            *pr.pointer_mut(path).unwrap() = Value::Null;
            check(Some(id), vars(id, 8, &pr), &format!("playerVars has no {what} {keys}"));
        }
        // Decision 233: no video format the player decodes, or none up to the height limit (1080).
        for video in [vp9(278, 144), avc(400, 1440)] {
            let mut pr = player_response("AQID");
            let formats = pr.pointer_mut("/streamingData/adaptiveFormats").unwrap().as_array_mut().unwrap();
            formats.truncate(1);
            formats.push(video.clone());
            check(Some(id), vars(id, 8, &pr), &format!("playerVars has no video format (itags: 140,{})", video["itag"]));
        }
        check(Some(id), format!("video_id={id}&a=SECRET"), "playerVars has no player_response (keys: video_id,a)");
        check(Some(id), "player_response=%7Bcut".into(), "playerVars has no player_response (keys: player_response)");
        // Text that is not a name is not printed.
        check(None, "%7B%22SECRET%22%7D&b=1".into(), "playerVars has no video_id (keys: ?,b)");
        check(Some(id), vars("adCCCCCCCC3", 8, &player_response("AQID")), "externalVideoId is not the video_id of playerVars");
    }

    /// A synthetic `getAdBreakUrl`; the token has characters that the URL escapes.
    fn break_url(index: u32, pos_ms: &str) -> String {
        format!("https://www.youtube.com/get_midroll_info?ei=x&m_pos=1&token=SECRET%2B{pos_ms}%3D&index={index}&cpn=[CPN]&m_pos_ms={pos_ms}")
    }

    fn brk(index: u32, pos_ms: i64) -> AdBreak {
        AdBreak { token: format!("SECRET+{pos_ms}="), index, pos_ms }
    }

    /// An `adPlacements` item with an `adBreakServiceRenderer`.
    fn break_item(kind: &str, offset: &str, url: &str) -> Value {
        json!({"adPlacementRenderer": {"config": {"adPlacementConfig": {"kind": kind, "adTimeOffset": {"offsetStartMilliseconds": offset}}}, "renderer": {"adBreakServiceRenderer": {"getAdBreakUrl": url}}}})
    }

    #[test]
    fn a_break_is_read_from_its_url_and_one_without_a_parameter_is_named() {
        let mid = |offset: &str, url: &str| parse_placements(&json!({"adPlacements": [break_item("AD_PLACEMENT_KIND_MILLISECONDS", offset, url)]}), Some(1080));
        let pl = mid("113566", &break_url(1, "113566"));
        assert_eq!((&pl.breaks.mid[..], &pl.bad_break, pl.moved.len()), (&[brk(1, 113_566)][..], &None, 0));
        assert!(!format!("{pl:?}").contains("SECRET"));
        // `m_pos_ms` wins over the offset.
        let pl = mid("113000", &break_url(1, "113566"));
        assert_eq!((&pl.breaks.mid[..], &pl.moved[..]), (&[brk(1, 113_566)][..], &["ad break index=1 m_pos_ms=113566 offsetStartMilliseconds=113000".to_string()][..]));
        for (query, want) in [
            ("?index=1&m_pos_ms=5", "break has no token (keys: index,m_pos_ms)"),
            ("?token=&index=1&m_pos_ms=5", "break has no token (keys: token,index,m_pos_ms)"),
            ("?token=SECRET&m_pos_ms=5", "break has no index (keys: token,m_pos_ms)"),
            ("?token=SECRET&index=SECRET&m_pos_ms=5", "break has no index (keys: token,index,m_pos_ms)"),
            ("?token=SECRET&index=1", "break has no m_pos_ms (keys: token,index)"),
            ("?token=SECRET&index=1&m_pos_ms=[SECRET]", "break has no m_pos_ms (keys: token,index,m_pos_ms)"),
            ("", "break has no token (keys: )"),
        ] {
            let pl = mid("5", &format!("https://www.youtube.com/get_midroll_info{query}"));
            assert_eq!((pl.bad_break.as_deref(), pl.breaks), (Some(want), Breaks::default()));
        }
    }

    /// Without ads on no `getAdBreakUrl` is read, whether it is complete or not.
    #[test]
    fn breaks_are_not_read_without_the_switch() {
        for url in [&break_url(1, "30000"), "https://www.youtube.com/get_midroll_info?index=1"] {
            let items: Vec<Value> = ["START", "MILLISECONDS", "END"].iter().map(|k| break_item(&format!("AD_PLACEMENT_KIND_{k}"), "5", url)).collect();
            let p = json!({"adPlacements": items});
            let pl = parse_placements(&p, None);
            assert_eq!((pl.breaks, pl.bad_break, pl.moved.len()), (Breaks::default(), None, 0));
            let pl = parse_placements(&p, Some(1080));
            assert!(pl.breaks != Breaks::default() || pl.bad_break.is_some());
        }
    }

    #[test]
    fn forecast_and_midroll_give_no_preroll() {
        let p = json!({"adPlacements": [
            break_item("AD_PLACEMENT_KIND_MILLISECONDS", "120000", &break_url(1, "120000")),
            {"adPlacementRenderer": {"renderer": {"clientForecastingAdRenderer": {}}}}
        ]});
        let pl = parse_placements(&p, Some(1080));
        assert!(pl.preroll.is_empty());
        assert_eq!((&pl.breaks.mid[..], pl.unplayable), (&[brk(1, 120_000)][..], 0));
    }

    /// PR #955: a renderer that is not known beside an ad goes to the log, with its count. The layouts
    /// around the ad, its own parts and its known controls do not. The ad plays as before.
    #[test]
    fn an_unknown_renderer_beside_an_ad_is_named_for_the_log() {
        let layout = |extra: Value| {
            let ad = renderer("ad1", Some(5000), 15, "h");
            json!({"playerBytesSequentialLayoutRenderer": {"sequentialLayouts": [{"playerBytesAdLayoutRenderer": {"renderingContent": {"instreamVideoAdRenderer": ad}}}, extra]}})
        };
        let known = slot("SLOT_TYPE_PLAYER_BYTES", layout(json!({"adActionInterstitialRenderer": {"x": {"buttonRenderer": {}}}})));
        let new = json!({"newAdRenderer": {"text": "SECRETTEXT", "a b/SECRETKEY Renderer": {}}});
        let unknown = slot("SLOT_TYPE_PLAYER_BYTES", layout(json!([new, new])));
        let pl = midroll(&[known, unknown]);
        assert_eq!((pl.preroll.len(), &pl.beside_ad[..]), (2, &["? n=2, newAdRenderer n=2".to_string()][..]));
        assert!(pl.not_known.is_empty() && pl.stop_reason().is_none());
    }

    #[test]
    fn a_slot_without_a_video_is_named_for_the_log() {
        let slot = json!({"adSlotRenderer": {"fulfillmentContent": {"fulfilledLayout": {"someLayoutRenderer": {"text": "secret"}}}}});
        let p = json!({"adPlacements": [start_item(renderer("adAAAAAAAA1", None, 8, "www.youtube.com"))], "adSlots": [slot]});
        let pl = parse_placements(&p, Some(1080));
        assert_eq!((pl.preroll.len(), pl.without_video), (1, vec!["adSlotRenderer+someLayoutRenderer slotType=- triggerEvent=-".to_string()]));
        let slot = json!({"adSlotRenderer": {"adSlotMetadata": {"slotType": "SLOT_TYPE_IN_PLAYER", "triggerEvent": "https://secret.example/?t=1"}}});
        let pl = parse_placements(&json!({"adSlots": [slot]}), Some(1080));
        assert_eq!(pl.without_video, ["adSlotRenderer slotType=SLOT_TYPE_IN_PLAYER triggerEvent=?"]);
    }

    #[test]
    fn new_ads_replace_only_the_ones_that_did_not_start() {
        let ids = |p: &AdPlayer| p.ads.iter().map(|a| a.video_id.clone()).collect::<Vec<_>>();
        let (old, mut new) = (two_ads(), two_ads());
        new[0].video_id = "adEEEEEEEE5".into();
        new[0].skip_ms = None;
        let mut p = AdPlayer::new(old.clone(), "c");
        assert!(!p.replace(new[..1].to_vec()), "another count");
        assert!(p.replace(new.clone()));
        assert_eq!(ids(&p), ["adEEEEEEEE5", "adBBBBBBBB2"]);
        // The skip time is the one of the new ad.
        p.on_position(6000);
        assert!(!p.can_skip());
        assert!(!p.replace(old), "the ad that plays is another one");
        assert_eq!(ids(&p), ["adEEEEEEEE5", "adBBBBBBBB2"]);
        new[1].video_id = "adFFFFFFFF6".into();
        assert!(p.replace(new));
        assert_eq!(ids(&p), ["adEEEEEEEE5", "adFFFFFFFF6"]);
    }

    /// Decision 218: an ad that no list names has no button and no pings, plays last, and stays when a
    /// new `player` response replaces the listed ads.
    #[test]
    fn an_unlisted_ad_has_no_button_and_no_pings_and_stays_after_a_reload() {
        let mut p = AdPlayer::new(two_ads(), "N");
        p.add_unlisted("adUUUUUUUU9".into(), Some(8000));
        assert_eq!(p.view().unwrap().m, 3);
        assert!(p.replace(two_ads()) && !p.replace(two_ads()[..1].to_vec()));
        p.on_position(0);
        p.complete();
        p.on_position(0);
        p.complete();
        assert_eq!(p.phase(), Phase::Ad);
        assert!(p.on_position(0).is_empty() && p.replace(two_ads()));
        assert!(p.on_position(7500).is_empty() && p.event(AdEvent::Pause).is_empty());
        assert_eq!(p.view(), Some(AdView { n: 3, m: 3, remaining_s: Some(1), skip: SkipUi::None }));
        assert!(!p.can_skip() && p.skip().is_none());
        assert!(p.complete().is_empty());
        assert_eq!(p.phase(), Phase::Content);
        // Alone, and without a known length.
        let mut p = AdPlayer::new(Vec::new(), "N");
        p.add_unlisted("adUUUUUUUU9".into(), None);
        assert_eq!(p.view(), Some(AdView { n: 1, m: 1, remaining_s: None, skip: SkipUi::None }));
    }

    #[test]
    fn new_format_slot_and_broken_ad() {
        let slot = json!({"adSlotRenderer": {"adSlotMetadata": {"triggerEvent": "SLOT_TRIGGER_EVENT_BEFORE_CONTENT"}, "fulfillmentContent": {"fulfilledLayout": {"playerBytesAdLayoutRenderer": {"renderingContent": {"instreamVideoAdRenderer": renderer("adCCCCCCCC3", None, 8, "www.youtube.com")}}}}}});
        let broken = start_item(json!({"externalVideoId": "adDDDDDDDD4"}));
        let pl = parse_placements(&json!({"adSlots": [slot], "adPlacements": [broken]}), Some(1080));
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

    /// Lead, PR #970: only an ad that has started sends `closePings`, each URL once.
    #[test]
    fn close_pings_go_out_only_for_an_ad_that_started() {
        // Ad 1 loads.
        let mut p = AdPlayer::new(two_ads(), "C");
        assert!(p.close().is_empty());
        assert_eq!(p.phase(), Phase::Content);
        // Ad 1 plays.
        let mut p = AdPlayer::new(two_ads(), "C");
        p.on_position(0);
        let f = p.close();
        let urls: std::collections::BTreeSet<&str> = f.iter().map(|f| f.url.as_str()).collect();
        assert!(f.iter().all(|f| f.list == "closePings"));
        assert_eq!((f.len(), urls.len()), (2, 2));
        assert_eq!(p.phase(), Phase::Content);
        assert!(p.close().is_empty(), "once");
        // Ad 1 is over, ad 2 loads.
        let mut p = AdPlayer::new(two_ads(), "C");
        p.on_position(0);
        assert!(!p.complete().is_empty());
        assert_eq!(p.phase(), Phase::Ad);
        assert!(p.close().is_empty());
        assert_eq!(p.phase(), Phase::Content);
    }

    #[test]
    fn the_stop_reason_is_an_empty_preroll_or_the_unplayable_types() {
        let empty = parse_placements(&json!({"adSlots": [{"adSlotRenderer": {}}]}), Some(1080));
        assert_eq!(empty.stop_reason().as_deref(), Some("preroll is empty"));
        // A renderer in a slot that is not a pre-roll, and one that lacks its pings.
        let mid = json!({"adSlotRenderer": {"adSlotMetadata": {"triggerEvent": "SLOT_TRIGGER_EVENT_AFTER_CONTENT"}, "fulfillmentContent": {"instreamVideoAdRenderer": {"externalVideoId": "x", "pings": {}}}}});
        let broken = json!({"adSlotRenderer": {"adSlotMetadata": {"triggerEvent": "SLOT_TRIGGER_EVENT_BEFORE_CONTENT"}, "fulfillmentContent": {"instreamVideoAdRenderer": {}}}});
        let r = parse_placements(&json!({"adSlots": [mid, broken]}), None).stop_reason().unwrap();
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
        let pl = parse_placements(&json!({"adPlacements": [start_item(json!({"externalVideoId": "adEEEEEEEE5", "playerVars": ""}))]}), None);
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
        assert_eq!(ad_break_verdict("[]"), BreakVerdict::Stop);
        assert_eq!(ad_break_verdict(r#"{"adSlots":{}}"#), BreakVerdict::Stop);
        assert_eq!(ad_break_verdict(r#"{"adPlacements":[{"adPlacementRenderer":{"renderer":{"instreamVideoAdRenderer":{}}}}]}"#), BreakVerdict::Stop);
        assert_eq!(ad_break_verdict(r#"{"adPlacements":[{"x":{"clientForecastingAdRenderer":{}}}]}"#), BreakVerdict::PlayOn);
        // A key with a value that is not a list stops, also beside a forecast.
        for key in ["playerAds", "adPlacements", "adSlots"] {
            for value in ["{}", "null", "\"x\""] {
                assert_eq!(ad_break_verdict(&format!(r#"{{"{key}":{value}}}"#)), BreakVerdict::Stop, "{key} {value}");
            }
        }
        assert_eq!(ad_break_verdict(r#"{"playerAds":[{"x":{"clientForecastingAdRenderer":{}}}],"adPlacements":{}}"#), BreakVerdict::Stop);
        // An ad beside `adThrottled` is not skipped.
        assert_eq!(ad_break_verdict(r#"{"adThrottled":true,"adSlots":[{"adSlotRenderer":{}}]}"#), BreakVerdict::Stop);
    }

    /// The ads of all 3 lists are read; with a list that cannot be read, none is.
    #[test]
    fn ad_break_placements_reads_the_3_lists() {
        let ad = |id| start_item(renderer(id, None, 10, "www.youtube.com"));
        let mut resp = json!({"playerAds": [ad("adAAAAAAAA1")], "adPlacements": [ad("adBBBBBBBB2")], "adSlots": []});
        let ids = |v: &Value| ad_break_placements(&v.to_string(), 1080).preroll.into_iter().map(|a| a.video_id).collect::<Vec<_>>();
        assert_eq!(ids(&resp), ["adAAAAAAAA1", "adBBBBBBBB2"]);
        resp["adSlots"] = json!({});
        assert!(ids(&resp).is_empty());
    }

    fn slot(slot_type: &str, layout: Value) -> Value {
        json!({"adSlotRenderer": {"adSlotMetadata": {"slotType": slot_type, "triggerEvent": "SLOT_TRIGGER_EVENT_LAYOUT_ID_ENTERED"}, "fulfillmentContent": {"fulfilledLayout": layout}}})
    }

    /// The items without a video that Y-ADS-MIDROLL saw at 204500: 3 above the feed, 4 in the player.
    pub(crate) fn slots_without_a_video() -> Vec<Value> {
        let above = slot("SLOT_TYPE_ABOVE_FEED", json!({"aboveFeedAdLayoutRenderer": {"x": {"aboutThisAdRenderer": {}}}}));
        let controls = slot("SLOT_TYPE_IN_PLAYER", json!({"inPlayerAdLayoutRenderer": {"x": {"aboutThisAdRenderer": {}}}}));
        [vec![above; 3], vec![controls; 4]].concat()
    }

    fn midroll(items: &[Value]) -> Placements {
        midroll_placements(&json!({"adSlots": items}).to_string(), 1080)
    }

    #[test]
    fn slots_above_the_feed_are_only_logged() {
        let pl = midroll(&slots_without_a_video());
        assert_eq!((pl.preroll.len(), pl.unplayable, pl.without_video.len()), (0, 0, 7));
        assert!(pl.not_known.is_empty() && pl.bad_break.is_none(), "{pl:?}");
        assert_eq!(pl.without_video[0], "aboutThisAdRenderer+aboveFeedAdLayoutRenderer+adSlotRenderer slotType=SLOT_TYPE_ABOVE_FEED triggerEvent=SLOT_TRIGGER_EVENT_LAYOUT_ID_ENTERED");
    }

    #[test]
    fn a_video_ad_beside_slots_above_the_feed_plays() {
        let mut items = slots_without_a_video();
        items.push(slot("SLOT_TYPE_PLAYER_BYTES", json!({"instreamVideoAdRenderer": renderer("adAAAAAAAA1", None, 10, "www.youtube.com")})));
        let pl = midroll(&items);
        assert_eq!((pl.stop_reason(), pl.not_known.len(), pl.without_video.len()), (None, 0, 7));
        assert_eq!(pl.preroll.iter().map(|a| a.video_id.as_str()).collect::<Vec<_>>(), ["adAAAAAAAA1"]);
    }

    #[test]
    fn a_slot_above_the_feed_with_a_video_is_not_only_logged() {
        let ad = |r: Value| midroll(&[slot("SLOT_TYPE_ABOVE_FEED", json!({"aboveFeedAdLayoutRenderer": {"instreamVideoAdRenderer": r}}))]);
        let pl = ad(renderer("adAAAAAAAA1", None, 10, "www.youtube.com"));
        assert_eq!((pl.preroll.len(), pl.without_video.len()), (1, 0));
        // An ad that cannot be played stops.
        assert_eq!(ad(json!({})).unplayable, 1);
        for key in ["playerVars", "player_response"] {
            let pl = midroll(&[slot("SLOT_TYPE_ABOVE_FEED", json!({"aboveFeedAdLayoutRenderer": {"newVideoRenderer": {key: "x"}}}))]);
            assert_eq!((pl.not_known.len(), pl.without_video.len()), (1, 0), "{key}");
            assert!(pl.not_known[0].ends_with(&format!("; not above the feed: video key aboveFeedAdLayoutRenderer.newVideoRenderer.{key})")), "{pl:?}");
        }
    }

    /// Decision 246: the video id of a banner is the video it is about, not one for the player. In
    /// another slot it still stops.
    #[test]
    fn a_video_id_in_a_banner_above_the_feed_is_only_logged() {
        for key in ["fooVideoId", "videoId", "externalVideoId", "video_id"] {
            let layout = json!({"aboveFeedAdLayoutRenderer": {"renderingContent": {"topBannerImageTextIconButtonedLayoutViewModel": {key: "SECRETVIDEO"}}}});
            let pl = midroll(&[slot("SLOT_TYPE_ABOVE_FEED", layout.clone())]);
            assert_eq!((pl.not_known.len(), pl.without_video.len(), pl.unplayable), (0, 1, 0), "{key}");
            assert!(pl.only_without_video(), "{pl:?}");
            let pl = midroll(&[slot("SLOT_TYPE_X", layout)]);
            assert_eq!((pl.not_known.len(), pl.without_video.len()), (1, 0), "{key}");
        }
    }

    /// Decision 244: the log tells which key names a video, without its value.
    #[test]
    fn a_slot_above_the_feed_logs_the_path_of_the_video_key() {
        let why = |layout: Value| {
            let pl = midroll(&[slot("SLOT_TYPE_ABOVE_FEED", layout)]);
            assert_eq!(pl.not_known.len() + pl.without_video.len(), 1, "{pl:?}");
            assert!(!format!("{pl:?}").contains("SECRETVIDEO"), "{pl:?}");
            match pl.not_known.first() {
                Some(line) => line.split_once("; not above the feed: ").unwrap().1.trim_end_matches(')').to_string(),
                None => pl.without_video[0].split_once(" (").unwrap().1.trim_end_matches(')').to_string(),
            }
        };
        let link = json!({"watchEndpoint": {"videoId": "SECRETVIDEO"}});
        assert_eq!(why(json!({"aboveFeedAdLayoutRenderer": {"content": link}})), "video key aboveFeedAdLayoutRenderer.content.watchEndpoint.videoId");
        // Each path once, also from a list. The key that stops is first.
        assert_eq!(
            why(json!({"aboveFeedAdLayoutRenderer": {"items": [link, link], "newVideoRenderer": {"playerVars": "video_id=SECRETVIDEO"}}})),
            "video key aboveFeedAdLayoutRenderer.newVideoRenderer.playerVars aboveFeedAdLayoutRenderer.items[i].watchEndpoint.videoId"
        );
        // The last 8 keys of a longer path.
        assert_eq!(
            why(json!({"aboveFeedAdLayoutRenderer": {"layout": {"renderingContent": {"content": {"xViewModel": {"items": [{"onTap": {"innertubeCommand": link}}]}}}}}})),
            "video key ...renderingContent.content.xViewModel.items[i].onTap.innertubeCommand.watchEndpoint.videoId"
        );
        let many = why(json!({"aboveFeedAdLayoutRenderer": {"aCommand": link, "bCommand": link, "cCommand": link, "dCommand": link, "eCommand": link, "fCommand": link}}));
        assert!(many.ends_with(".dCommand.watchEndpoint.videoId (+2 more"), "{many}");
        assert_eq!(why(json!({"newAdLayoutRenderer": {"x": link}})), "no aboveFeedAdLayoutRenderer");
        let pl = midroll(&[slot("SLOT_TYPE_X", json!({"aboveFeedAdLayoutRenderer": {}}))]);
        assert!(pl.not_known[0].ends_with("; not above the feed: other slotType)"), "{pl:?}");
    }

    /// A key that can be an id is not logged, also when it has only letters.
    #[test]
    fn the_path_of_the_video_key_has_no_key_that_can_be_an_id() {
        let long = "a".repeat(41) + "Renderer";
        for key in ["dQw4w9WgXcQ", "abcdefghijk", "dQw4w9WgXcQRenderer", "AbcRenderer", "https://x.test/Renderer", &"Ab3".repeat(20), &long] {
            for link in ["watchEndpoint", "navigationEndpoint", "urlEndpoint"] {
                let pl = midroll(&[slot("SLOT_TYPE_ABOVE_FEED", json!({"aboveFeedAdLayoutRenderer": {key: {link: {"videoId": "SECRETVIDEO"}}}}))]);
                assert_eq!((pl.not_known.len(), pl.without_video.len()), (0, 1), "{pl:?}");
                assert!(pl.without_video[0].ends_with(&format!(" (video key aboveFeedAdLayoutRenderer.?.{link}.videoId)")), "{pl:?}");
            }
        }
        // The video id right below the key.
        let pl = midroll(&[slot("SLOT_TYPE_ABOVE_FEED", json!({"aboveFeedAdLayoutRenderer": {"dQw4w9WgXcQ": {"videoId": "SECRETVIDEO"}}}))]);
        assert!(pl.without_video[0].ends_with("(video key aboveFeedAdLayoutRenderer.?.videoId)"), "{pl:?}");
    }

    #[test]
    fn other_slots_without_a_video_are_still_not_known() {
        for (slot_type, layout) in [("SLOT_TYPE_X", "aboveFeedAdLayoutRenderer"), ("SLOT_TYPE_X", "newAdLayoutRenderer"), ("SLOT_TYPE_ABOVE_FEED", "newAdLayoutRenderer")] {
            let mut items = slots_without_a_video();
            items.push(slot(slot_type, json!({layout: {}})));
            let pl = midroll(&items);
            assert_eq!((pl.not_known.len(), pl.without_video.len()), (1, 7), "{slot_type} {layout}");
        }
    }

    #[test]
    fn ad_break_body_has_the_documented_fields() {
        let context = json!({"client": {"clientName": "WEB"}});
        let mut want = json!({
            "context": context, "params": "SECRET+120000=", "breakIndex": 1, "breakPositionMs": "120000", "clientPlaybackNonce": "N", "currentMediaTimeMs": 118_000,
            "getAdBreakContext": {"isSabr": true}, "overridePlaybackContext": {"contentPlaybackContext": {"signatureTimestamp": 20_000}},
        });
        assert_eq!(ad_break_body(&context, &brk(1, 120_000), "N", 118_000, Some(20_000)), want);
        want.as_object_mut().unwrap().remove("overridePlaybackContext");
        assert_eq!(ad_break_body(&context, &brk(1, 120_000), "N", 118_000, None), want);
    }

    /// Fragments of 5 s; notes the ones the engine side got.
    struct Five(Mutex<Vec<usize>>);
    impl SegmentProvider for Five {
        fn service(&self) -> &'static str {
            "test"
        }
        fn load(&self) -> anyhow::Result<(Vec<u8>, SegIndex)> {
            let fragments = (0..20).map(|i| crate::seek_index::Fragment { start: i * 5, dur: 5, offset: 0, size: 1 }).collect();
            Ok((Vec::new(), SegIndex { timescale: 1, fragments }))
        }
        fn begin(&self, _: Option<i64>) {}
        fn position(&self, _: i64) {}
        fn segment(&self, i: usize) -> anyhow::Result<Option<Arc<[u8]>>> {
            self.0.lock().unwrap().push(i);
            Ok(Some(Arc::from([0u8])))
        }
        fn close(&self) {}
    }

    /// Index, position and play position (ms) of each request.
    type Asked = Arc<Mutex<Vec<(u32, i64, u64)>>>;

    /// Breaks at these positions, with the indexes 1, 2, ...
    fn at(at_ms: &[i64]) -> Vec<AdBreak> {
        at_ms.iter().zip(1..).map(|(ms, i)| brk(i, *ms)).collect()
    }

    #[allow(clippy::type_complexity)]
    fn gated(at_ms: &[i64], verdict: BreakVerdict) -> (Arc<Five>, Arc<dyn SegmentProvider>, String, Asked, Arc<AtomicI64>, Arc<MidrollGate>) {
        let (five, asked) = (Arc::new(Five(Mutex::default())), Asked::default());
        let a = asked.clone();
        let gate = Arc::new(MidrollGate::new(&at(at_ms), Box::new(move |b, now| {
            a.lock().unwrap().push((b.index, b.pos_ms, now));
            verdict.clone()
        })));
        let t = gate.wrap(&Track { url: register_provider(five.clone()), sidx: None }).unwrap();
        let p = provider_of(&t.url).unwrap();
        let clock = Arc::new(AtomicI64::new(CLOCK_UNSET));
        p.load().unwrap();
        p.set_clock(clock.clone());
        p.begin(None);
        (five, p, t.url, asked, clock, gate)
    }

    /// Fragment `i` in a thread of its own, once this thread waits for it in `gate`. A slow thread
    /// is waited for: it must not start after the `begin` or `close` of the test that ends its job.
    fn held(gate: &MidrollGate, p: &Arc<dyn SegmentProvider>, i: usize) -> std::thread::JoinHandle<anyhow::Result<Option<Arc<[u8]>>>> {
        let track = gate.live_tracks().into_iter().find(|t| std::ptr::addr_eq(Arc::as_ptr(t), Arc::as_ptr(p))).unwrap();
        let start_us = track.lock().index.as_ref().unwrap().bounds_us(i).unwrap().0;
        let (tx, rx) = mpsc::channel();
        let p = p.clone();
        let h = std::thread::spawn(move || {
            tx.send(()).unwrap();
            p.segment(i)
        });
        rx.recv().unwrap();
        // The first job of a video that goes on waits before the gate and is not in `waiting`.
        let waits = || {
            let st = track.lock();
            st.held_job == Some(st.job) || st.requests.iter().any(|r| r.at_gate && (r.job, r.start_us) == (st.job, start_us))
        };
        while !waits() {
            assert!(!h.is_finished(), "fragment {i} was not held");
            std::thread::sleep(Duration::from_millis(1));
        }
        // It waits on when the gate looks again. A slow machine cannot fail this check.
        std::thread::sleep(GATE_POLL * 4);
        assert!(waits() && !h.is_finished(), "fragment {i} was not held");
        h
    }

    /// Decision 239: the request goes out 10 s before the break; its fragment waits for the answer.
    #[test]
    fn a_break_is_asked_once_10_s_before_it_and_not_again_after_a_seek_back() {
        let (five, p, url, asked, clock, gate) = gated(&[30_000], BreakVerdict::PlayOn);
        for i in 0..6 {
            assert!(p.segment(i).unwrap().is_some());
        }
        clock.store(19_900_000, Ordering::Relaxed);
        let h = held(&gate, &p, 6);
        assert!(asked.lock().unwrap().is_empty() && !five.0.lock().unwrap().contains(&6));
        clock.store(20_000_000, Ordering::Relaxed);
        assert!(h.join().unwrap().unwrap().is_some());
        assert_eq!(*asked.lock().unwrap(), [(1, 30_000, 20_000)]);
        p.begin(Some(20_000_000));
        for i in 4..9 {
            assert!(p.segment(i).unwrap().is_some());
        }
        assert_eq!(asked.lock().unwrap().len(), 1);
        close_provider(&url);
    }

    /// The fragment 30 to 35 s holds a break at 32 s: it waits whole, and nothing after it passes.
    #[test]
    fn a_real_ad_stops_and_no_fragment_past_the_break_is_given() {
        let (five, p, url, asked, clock, _) = gated(&[32_000], BreakVerdict::Stop);
        assert!(p.segment(5).unwrap().is_some());
        clock.store(29_000_000, Ordering::Relaxed);
        for i in [6, 6] {
            let e = p.segment(i).unwrap_err();
            assert_eq!(e.downcast_ref::<Fatal>().unwrap().0, MIDROLL_MSG);
        }
        assert_eq!((five.0.lock().unwrap().clone(), asked.lock().unwrap().len()), (vec![5], 1));
        close_provider(&url);
    }

    #[test]
    fn a_seek_past_breaks_asks_for_each_and_a_seek_back_does_not_use_the_old_clock() {
        let (_, p, url, asked, clock, gate) = gated(&[30_000, 60_000, 90_000], BreakVerdict::PlayOn);
        clock.store(1_000_000, Ordering::Relaxed);
        p.begin(Some(71_000_000));
        assert!(p.segment(14).unwrap().is_some());
        assert_eq!(*asked.lock().unwrap(), [(1, 30_000, 71_000), (2, 60_000, 71_000)]);
        // The clock still has the position before the seek: the break at 90 s is not due. With the
        // lock the thread of the gate does not ask for the break between the 2 lines.
        {
            let _breaks = gate.breaks.lock().unwrap();
            clock.store(91_000_000, Ordering::Relaxed);
            p.begin(Some(20_000_000));
        }
        assert_eq!(gate.now_us(), Some(20_000_000));
        let h = held(&gate, &p, 18);
        assert_eq!(asked.lock().unwrap().len(), 2);
        // A new job, or the end of the track, ends the wait.
        p.begin(Some(20_000_000));
        assert!(h.join().unwrap().unwrap().is_none());
        let h = held(&gate, &p, 18);
        close_provider(&url);
        assert!(h.join().unwrap().unwrap().is_none());
    }

    /// Decision 232: the union of the positions. An answer stays; a new position is asked for once,
    /// also when it is before the play position.
    #[test]
    fn added_breaks_are_asked_for_once_and_answers_stay() {
        let (_, p, url, asked, clock, gate) = gated(&[30_000], BreakVerdict::PlayOn);
        clock.store(31_000_000, Ordering::Relaxed);
        assert!(p.segment(6).unwrap().is_some());
        assert_eq!(gate.add(&at(&[30_000])), 0);
        assert!(p.segment(6).unwrap().is_some());
        assert_eq!(*asked.lock().unwrap(), [(1, 30_000, 31_000)]);
        assert_eq!(gate.add(&[brk(8, 60_000), brk(2, 30_000), brk(1, 10_000)]), 2);
        // Not asked for yet: the newer index and token are used.
        assert_eq!(gate.add(&[brk(3, 60_000)]), 0);
        // 10 s is behind the play position: it is asked for at once, also when the engine asks for
        // no fragment.
        let t0 = Instant::now();
        while asked.lock().unwrap().len() < 2 {
            assert!(t0.elapsed() < Duration::from_secs(30), "the break is not asked for");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(asked.lock().unwrap()[1..], [(1, 10_000, 31_000)]);
        assert!(p.segment(7).unwrap().is_some());
        clock.store(59_000_000, Ordering::Relaxed);
        for i in [12, 13, 7] {
            assert!(p.segment(i).unwrap().is_some());
        }
        assert_eq!(asked.lock().unwrap()[2..], [(3, 60_000, 59_000)]);
        close_provider(&url);
    }

    /// A break that comes while its fragment is on the way still holds this fragment.
    #[test]
    fn a_break_added_during_a_fragment_request_holds_the_fragment() {
        struct AddsBreak(Five, Mutex<Option<Arc<MidrollGate>>>);
        impl SegmentProvider for AddsBreak {
            fn service(&self) -> &'static str {
                "test"
            }
            fn load(&self) -> anyhow::Result<(Vec<u8>, SegIndex)> {
                self.0.load()
            }
            fn begin(&self, _: Option<i64>) {}
            fn position(&self, _: i64) {}
            fn segment(&self, i: usize) -> anyhow::Result<Option<Arc<[u8]>>> {
                if let Some(g) = self.1.lock().unwrap().take() {
                    g.add(&at(&[2_000]));
                }
                self.0.segment(i)
            }
            fn close(&self) {}
        }
        let gate = Arc::new(MidrollGate::new(&[], Box::new(|_, _| BreakVerdict::Stop)));
        let inner = Arc::new(AddsBreak(Five(Mutex::default()), Mutex::new(Some(gate.clone()))));
        let t = gate.wrap(&Track { url: register_provider(inner), sidx: None }).unwrap();
        let p = provider_of(&t.url).unwrap();
        p.load().unwrap();
        p.begin(None);
        assert_eq!(p.segment(0).unwrap_err().downcast_ref::<Fatal>().unwrap().0, MIDROLL_MSG);
        close_provider(&t.url);
    }

    /// The breaks come while an answer is awaited: the answer goes to its own break.
    #[test]
    fn a_break_added_during_a_request_does_not_take_its_answer() {
        let (go, wait) = mpsc::channel::<()>();
        let (asked, wait) = (Asked::default(), Mutex::new(wait));
        let a = asked.clone();
        let gate = Arc::new(MidrollGate::new(&at(&[30_000]), Box::new(move |b, now| {
            a.lock().unwrap().push((b.index, b.pos_ms, now));
            wait.lock().unwrap().recv().unwrap();
            if b.pos_ms == 30_000 { BreakVerdict::PlayOn } else { BreakVerdict::Stop }
        })));
        let g = gate.clone();
        let h = std::thread::spawn(move || g.pass(30_000_000, 35_000_000, || Some((true, 0))));
        while asked.lock().unwrap().is_empty() {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(gate.add(&at(&[10_000])), 1);
        go.send(()).unwrap();
        go.send(()).unwrap();
        assert_eq!(h.join().unwrap().unwrap_err().downcast_ref::<Fatal>().unwrap().0, MIDROLL_MSG);
        assert_eq!(*asked.lock().unwrap(), [(1, 30_000, 0), (1, 10_000, 0)]);
        let answers: Vec<_> = gate.breaks.lock().unwrap().iter().map(|b| (b.ad_break.pos_ms, b.answer)).collect();
        assert_eq!(answers, [(10_000, Answer::Stop), (30_000, Answer::PlayOn)]);
    }

    /// Fragments of 4 s behind a gate with a break at 30 s, inside the fragment 28 to 32 s, and an
    /// ad for it. `takes`: the answer of the receiver.
    fn four_s_gate(takes: Option<bool>) -> (Arc<MidrollGate>, Track, Arc<AtomicI64>, Asked) {
        struct Four(Five);
        impl SegmentProvider for Four {
            fn service(&self) -> &'static str {
                "test"
            }
            fn load(&self) -> anyhow::Result<(Vec<u8>, SegIndex)> {
                let fragments = (0..30).map(|i| crate::seek_index::Fragment { start: i * 4, dur: 4, offset: 0, size: 1 }).collect();
                Ok((Vec::new(), SegIndex { timescale: 1, fragments }))
            }
            fn begin(&self, _: Option<i64>) {}
            fn position(&self, _: i64) {}
            fn segment(&self, i: usize) -> anyhow::Result<Option<Arc<[u8]>>> {
                self.0.segment(i)
            }
            fn close(&self) {}
        }
        let asked = Asked::default();
        let a = asked.clone();
        let gate = Arc::new(MidrollGate::new(&at(&[30_000]), Box::new(move |b, now| {
            a.lock().unwrap().push((b.index, b.pos_ms, now));
            BreakVerdict::Ads(two_ads())
        })));
        if let Some(t) = takes {
            gate.set_receiver(Box::new(move |b, ads| {
                assert_eq!((b.pos_ms, ads.len()), (30_000, 2));
                t
            }));
        }
        let inner = Track { url: register_provider(Arc::new(Four(Five(Mutex::default())))), sidx: None };
        (gate, inner, Arc::new(AtomicI64::new(CLOCK_UNSET)), asked)
    }

    fn started(t: &Track, clock: &Arc<AtomicI64>) -> Arc<dyn SegmentProvider> {
        let p = provider_of(&t.url).unwrap();
        p.load().unwrap();
        p.set_clock(clock.clone());
        p.begin(None);
        p
    }

    /// Lead's conditions for a break inside a fragment (#864): the fragment that holds it waits for
    /// the answer, then the video plays up to the break and no later fragment is given; after the
    /// ads the video goes on from the break, and the break counts as played.
    #[test]
    fn a_break_inside_a_fragment_ends_the_stage_at_the_break() {
        let (gate, inner, clock, asked) = four_s_gate(Some(true));
        let t = gate.wrap(&inner).unwrap();
        let p = started(&t, &clock);
        clock.store(19_000_000, Ordering::Relaxed);
        assert!(p.segment(6).unwrap().is_some());
        let h = held(&gate, &p, 7);
        clock.store(20_000_000, Ordering::Relaxed);
        assert!(h.join().unwrap().unwrap().is_some(), "28 to 32 s, after the answer");
        let h = held(&gate, &p, 8);
        // One frame before the break the stage goes on, at the break it is over.
        clock.store(29_958_000, Ordering::Relaxed);
        assert_eq!(gate.reached(false), None);
        clock.store(30_000_000, Ordering::Relaxed);
        assert_eq!(gate.reached(false), Some((30_000, 30_000_000)));
        clock.store(30_041_000, Ordering::Relaxed);
        assert_eq!(gate.reached(false), Some((30_000, 30_000_000)));
        close_provider(&t.url);
        assert!(h.join().unwrap().unwrap().is_none(), "nothing from 32 s on");
        assert_eq!(gate.reached(false), None, "no engine plays the video during the ads");

        gate.played(30_000);
        let t = gate.wrap_from(&inner, Some(30_000_000)).unwrap();
        let clock = Arc::new(AtomicI64::new(CLOCK_UNSET));
        let p = started(&t, &clock);
        // The engine asks for the start of the video first: it gets nothing before its seek.
        let h = held(&gate, &p, 0);
        p.begin(Some(30_000_000));
        assert!(h.join().unwrap().unwrap().is_none());
        for i in 7..12 {
            assert!(p.segment(i).unwrap().is_some());
        }
        // Back to 20 s and over the break again.
        p.begin(Some(20_000_000));
        for i in 5..12 {
            clock.store(i as i64 * 4_000_000 + 1, Ordering::Relaxed);
            assert!(p.segment(i).unwrap().is_some());
            assert_eq!(gate.reached(false), None);
        }
        std::thread::sleep(WATCH_POLL * 2);
        assert_eq!(*asked.lock().unwrap(), [(1, 30_000, 20_000)]);
        close_provider(&t.url);
    }

    /// A clock that stands still just before the break is at the break only when every track waits at
    /// the gate: not in a pause, and not while a fragment before the break is on its way. The video
    /// goes on at the break. After a seek far past the break it goes on where the user went.
    #[test]
    fn a_standing_clock_and_a_seek_past_the_break_reach_it() {
        let (gate, inner, clock, asked) = four_s_gate(Some(true));
        let (t, t2) = (gate.wrap(&inner).unwrap(), gate.wrap(&inner).unwrap());
        let (p, p2) = (started(&t, &clock), started(&t2, &clock));
        clock.store(29_800_000, Ordering::Relaxed);
        while asked.lock().unwrap().is_empty() {
            std::thread::sleep(Duration::from_millis(5));
        }
        let stands = |paused: bool| {
            let first = gate.reached(paused);
            std::thread::sleep(STILL_TIME * 2);
            (first, gate.reached(paused))
        };
        assert_eq!(stands(false), (None, None), "the fragment 28 to 32 s was not given yet");
        assert!(p.segment(7).unwrap().is_some());
        let h = held(&gate, &p, 8);
        assert_eq!(stands(false), (None, None), "the other track may wait for the network");
        assert!(p2.segment(7).unwrap().is_some());
        let h2 = held(&gate, &p2, 8);
        assert_eq!(stands(true), (None, None), "paused");
        assert_eq!(stands(false), (None, Some((30_000, 30_000_000))));
        // A seek to just before the break: its fragment is not given yet.
        for p in [&p, &p2] {
            p.begin(Some(29_700_000));
        }
        assert!(h.join().unwrap().unwrap().is_none() && h2.join().unwrap().unwrap().is_none());
        assert_eq!(stands(false), (None, None), "a seek that loads");
        for p in [&p, &p2] {
            p.begin(Some(50_000_000));
        }
        assert_eq!(gate.reached(false), Some((30_000, 50_000_000)));
        close_provider(&t.url);
        close_provider(&t2.url);
    }

    /// PR #955: a seek to less than 1 s before the end of a fragment asks for this one and the next one at
    /// once. The next one waits at the gate; the first one passes and does not end that wait. Without
    /// it the clock stands before the break for ever.
    #[test]
    fn a_seek_close_to_the_end_of_a_fragment_does_not_hang_at_the_break() {
        let (gate, inner, clock, _) = four_s_gate(Some(true));
        let t = gate.wrap(&inner).unwrap();
        let p = started(&t, &clock);
        p.begin(Some(29_700_000));
        let h = held(&gate, &p, 8);
        // Fragment 7 on its way: the track does not wait at the gate only.
        let track = gate.live_tracks().remove(0);
        track.lock().requests.push(Request { id: u64::MAX, job: 2, start_us: 28_000_000, at_gate: false });
        assert_eq!(gate.waiting_us(), None);
        track.lock().requests.retain(|r| r.id != u64::MAX);
        assert!(p.segment(7).unwrap().is_some());
        assert_eq!(gate.waiting_us(), Some(32_000_000), "fragment 8 still waits");
        clock.store(29_800_000, Ordering::Relaxed);
        assert_eq!(gate.reached(false), None);
        std::thread::sleep(STILL_TIME * 2);
        assert_eq!(gate.reached(false), Some((30_000, 30_000_000)));
        drop(track);
        close_provider(&t.url);
        assert!(h.join().unwrap().unwrap().is_none());
    }

    /// Decision 242: a break comes at or behind the play position when the engine has all its fragments
    /// and asks for no more. The gate asks for it. Ads: they are due, then the video goes on where it
    /// is. No answer that plays: the play stops there.
    #[test]
    fn an_added_break_is_reached_without_a_fragment_request() {
        for verdict in [BreakVerdict::Stop, BreakVerdict::Ads(two_ads())] {
            for (at_ms, resume_us) in [(30_000, 30_000_000), (12_000, 29_900_000)] {
                let (_, p, url, asked, clock, gate) = gated(&[], verdict.clone());
                gate.set_receiver(Box::new(|_, _| true));
                for i in 0..20 {
                    assert!(p.segment(i).unwrap().is_some());
                }
                clock.store(29_900_000, Ordering::Relaxed);
                gate.add(&at(&[at_ms]));
                let t0 = Instant::now();
                while gate.breaks.lock().unwrap().iter().any(|b| matches!(b.answer, Answer::None | Answer::Asked)) {
                    assert!(t0.elapsed() < Duration::from_secs(30), "the break is not asked for");
                    std::thread::sleep(Duration::from_millis(5));
                }
                assert_eq!(asked.lock().unwrap().len(), 1);
                if at_ms == 30_000 {
                    assert_eq!(gate.reached(false), None, "before the break");
                    clock.store(30_000_000, Ordering::Relaxed);
                }
                assert_eq!(gate.reached(false), Some((at_ms, resume_us)));
                assert_eq!(gate.stops_at(at_ms), verdict == BreakVerdict::Stop);
                close_provider(&url);
            }
        }
    }

    /// The engine has all fragments of a video when a break at 30 s is added whose answer is a stop
    /// (decision 242). The gate, the clock of the engine (at 28 s) and the URL of the track.
    #[cfg(not(windows))]
    pub(crate) fn late_stop() -> (Arc<MidrollGate>, Arc<AtomicI64>, String) {
        let (_, p, url, _, clock, gate) = gated(&[], BreakVerdict::Stop);
        clock.store(28_000_000, Ordering::Relaxed);
        for i in 0..20 {
            assert!(p.segment(i).unwrap().is_some());
        }
        gate.add(&at(&[30_000]));
        let t0 = Instant::now();
        while !gate.stops_at(30_000) {
            assert!(t0.elapsed() < Duration::from_secs(30), "the break is not asked for");
            std::thread::sleep(Duration::from_millis(5));
        }
        (gate, clock, url)
    }

    /// Ads that nobody plays, or that the receiver cannot play, stop the video before the
    /// fragment that holds the break.
    #[test]
    fn ads_without_a_receiver_stop() {
        for takes in [None, Some(false)] {
            let (gate, inner, clock, _) = four_s_gate(takes);
            let t = gate.wrap(&inner).unwrap();
            let p = started(&t, &clock);
            clock.store(27_000_000, Ordering::Relaxed);
            assert_eq!(p.segment(7).unwrap_err().downcast_ref::<Fatal>().unwrap().0, MIDROLL_MSG, "{takes:?}");
            assert_eq!(gate.reached(false), None);
            close_provider(&t.url);
        }
    }

    #[test]
    fn break_positions_are_sorted_by_kind() {
        let item = |kind: &str, ms: &str| break_item(kind, ms, &break_url(1, ms));
        let p = json!({"adPlacements": [item("AD_PLACEMENT_KIND_START", "0"), item("AD_PLACEMENT_KIND_MILLISECONDS", "30000"), item("AD_PLACEMENT_KIND_END", "-1")]});
        let pl = parse_placements(&p, Some(1080));
        assert_eq!((pl.breaks, pl.not_known.len()), (Breaks { start: vec![brk(1, 0)], mid: vec![brk(1, 30_000)], end: Some(brk(1, -1)) }, 0));
        // A break without a known place is not left out.
        let p = json!({"adPlacements": [item("AD_PLACEMENT_KIND_NEW", "5"), {"adPlacementRenderer": {"config": {"adPlacementConfig": {"kind": "AD_PLACEMENT_KIND_MILLISECONDS"}}, "renderer": {"adSlotRenderer": {}}}}, {"newRenderer": {}}]});
        assert_eq!(parse_placements(&p, Some(1080)).not_known, ["break (AD_PLACEMENT_KIND_NEW)", "break (AD_PLACEMENT_KIND_MILLISECONDS)", "item (newRenderer)"]);
    }
}
