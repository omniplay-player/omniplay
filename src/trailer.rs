//! Trailer of the details page (UX-TRAILER-BTN, REQ-UX-072, lead decisions 119, 125, 126).
//!
//! - Trailer id: Netflix GraphQL `DetailModal` `unifiedEntities[0].promoVideo.id` (lead decision
//!   138), sent after the details (`Source::detail_more`), into `DetailsState::trailer_id` (kept
//!   when the details are read again after a play; review B1).
//!   The id and the title name are never logged.
//! - Netflix manifest (decisions 125, 127): the web client's plain JSON
//!   `POST /playapi/cadmium/manifest/1` (no `licensed`, no MSL). Keys of the body, `common`,
//!   `params` and the query string: only the recorded ones (`docs/qa/NF-OBS-1219.md`); values of
//!   the existing manifest code, else the recorded ones; a key with neither is not sent
//!   (`PARAMS_NOT_SENT`, `QUERY_NOT_SENT`). `params.viewableId` is the trailer id. The challenge
//!   comes from a CDM made for this request only; no license request on the clear path.
//! - Path (decisions 119, 126): no encryption signal in the manifest and in the init segments:
//!   libav decodes in this process, no license request, no release. Any one signal: the CDM path
//!   (`DecryptAndDecodeFrame`, license, release at the end); never libav then (decision 54).
//!   The manifest part is `LicenseProvider::clear_manifest` (only `TrailerLicense` says true);
//!   the engine checks the init segments itself (`decide`).
//! - Fake data (`browse --fake`): a title with `"trailer": {"id": .., "content": "clear" |
//!   "encrypted"}`. `clear` plays the clear Angel One of the public Shaka test content (60 s),
//!   `encrypted` plays Sintel (Widevine, `testcontent`).
//! - Disney+ (UX-TRAILER-DSN, REQ-UX-086, lead decision 146): the `resourceId` of the page's
//!   `trailer` action (`disney_catalog::page_trailer`), played as a title (`disney_open`):
//!   always the encrypted path (CDM `DecryptAndDecodeFrame`, one license); the clear rule above
//!   is not for Disney+. Fake data: a Disney+ title with `trailer` plays as the Netflix fake.
//! - No progress reports (`playreport::Link::observer` with no sink), no next episode, no
//!   episode list, no skip button; the player closes at the end (`ui::Player::close_at_end`).

use crate::browse::{Model, Opened, PlayReq};
use crate::catalog::{CatalogError, DetailMore};
use crate::service::TitleKey;
use std::time::Instant;
use crate::cdm::Cdm;
use crate::nfsource::{AudioSource, LicenseProvider, Source, Track};
use crate::{playreport, testcontent, ui};
use anyhow::{anyhow, bail, Result};
use crate::msl::Msl;
use serde_json::{json, Map, Value};
use std::sync::Arc;

// ---------------------------------------------------------------------------------------------
// Netflix manifest request (decisions 125, 126, 127)

/// Top level keys of the web client's trailer manifest body (`docs/qa/NF-OBS-1219.md` item 31).
pub const BODY_KEYS: [&str; 6] = ["version", "url", "id", "languages", "params", "common"];
/// Keys of `common` (`docs/qa/NF-OBS-1219.md`, 預告 manifest 的值 3).
pub const COMMON_KEYS: [&str; 2] = ["drmType", "challenge"];
/// The 38 `params` keys the web client sends (`docs/qa/NF-OBS-1219.md`, 預告 manifest 的值 4).
pub const PARAMS_RECORDED: [&str; 38] = [
    "clientVersion", "contentPlaygraph", "desiredSegmentVmaf", "desiredVmaf", "drmType", "drmVersion", "flavor", "imageSubtitleHeight",
    "isBranching", "isNonMember", "isUIAutoPlay", "liveAdsCapability", "liveMetadataFormat", "manifestVersion", "maxSupportedLanguages",
    "osName", "osVersion", "platform", "preferAssistiveAudio", "profiles", "requestSegmentVmaf", "scheduleEntryDirectivesCapability",
    "supportsAdBreakHydration", "supportsNetflixMediaEvents", "supportsPartialHydration", "supportsPreReleasePin",
    "supportsUnequalizedDownloadables", "supportsWatermark", "titleSpecificData", "type", "uiContext", "uiPlatform", "uiVersion",
    "useBetterTextUrls", "useHttpsStreams", "usePsshBox", "videoOutputInfo", "viewableId",
];
/// Of `PARAMS_RECORDED`, the keys with no value in the existing manifest code and none in the
/// record: not sent (decision 127, listed in the PR).
pub const PARAMS_NOT_SENT: [&str; 4] = ["liveAdsCapability", "maxSupportedLanguages", "scheduleEntryDirectivesCapability", "supportsNetflixMediaEvents"];
/// `uiContext` as recorded.
pub const UI_CONTEXT: &str = r#"{"uiFlavor":"akira","adCanvasUICapabilities":["SlotBasedUI","CAN_SKIP_AD","CAN_SKIP_AD_BREAK"]}"#;
/// Query string keys of the web client, in its order (`docs/qa/NF-OBS-1219.md`, 預告 manifest 的值 1).
pub const QUERY_KEYS: [&str; 10] = ["reqAttempt", "reqName", "reqId", "mainContentViewableId", "clienttype", "uiversion", "browsername", "browserversion", "osname", "osversion"];
/// Of `QUERY_KEYS`, not sent: no value in the existing code, none in the record.
pub const QUERY_NOT_SENT: [&str; 1] = ["reqId"];
/// Top level keys of the reply (`docs/qa/NF-OBS-1219.md`, 預告 manifest 的值 6); `result` is read.
pub const REPLY_KEYS: [&str; 6] = ["id", "version", "serverTime", "result", "common", "from"];

/// The body of the trailer manifest request for trailer `id` (decision 127). `base`: the `params`
/// of the existing manifest code (`Msl::base_params`), kept only for the recorded keys; then
/// `manifestVersion` `v4`, `drmVersion` `0` (recorded; DEF-TRAILER-MANIFEST), `isUIAutoPlay`
/// false (lead), `uiContext` as recorded, `viewableId` the trailer id. `locale`: the site
/// locale, `id_value`: the request id (as the existing code),
/// `challenge`: base64 of the CDM challenge (never logged).
pub fn manifest_body(base: &Value, id: u64, locale: &str, id_value: u64, challenge: &str) -> Value {
    let mut params = Map::new();
    for k in PARAMS_RECORDED.iter().filter(|k| !PARAMS_NOT_SENT.contains(k)) {
        if let Some(v) = base.get(*k) {
            params.insert(k.to_string(), v.clone());
        }
    }
    params.insert("manifestVersion".into(), json!("v4"));
    params.insert("drmVersion".into(), json!(0));
    params.insert("isUIAutoPlay".into(), json!(false));
    params.insert("uiContext".into(), serde_json::from_str(UI_CONTEXT).expect("UI_CONTEXT is JSON"));
    params.insert("viewableId".into(), json!(id));
    json!({
        "version": 2,
        "url": "manifest",
        "id": id_value,
        "languages": [locale],
        "params": Value::Object(params),
        "common": {"drmType": "widevine", "challenge": challenge},
    })
}

/// The query string of the trailer manifest (decision 127): `QUERY_KEYS` without
/// `QUERY_NOT_SENT`, values of the existing code (`Msl::query`); `reqName` is the existing
/// manifest's, `mainContentViewableId` the title of the details page.
pub fn query(main_id: u64, ui_version: &str, browser_version: &str, os_name: &str, os_version: &str) -> String {
    let enc = |s: &str| s.replace('/', "%2F");
    let pairs = [
        ("reqAttempt", "1".to_string()),
        ("reqName", enc("prefetch/licensedManifest")),
        ("mainContentViewableId", main_id.to_string()),
        ("clienttype", "akira".into()),
        ("uiversion", ui_version.to_string()),
        ("browsername", "chrome".into()),
        ("browserversion", browser_version.to_lowercase()),
        ("osname", os_name.to_lowercase()),
        ("osversion", os_version.to_string()),
    ];
    let q: Vec<String> = pairs.iter().map(|(k, v)| format!("{k}={v}")).collect();
    format!("?{}", q.join("&"))
}

/// The `result` of a trailer manifest reply. An error names the top keys only (no values).
pub fn read_reply(body: &str) -> Result<Value> {
    let v: Value = serde_json::from_str(body).map_err(|_| anyhow!("trailer manifest reply is not JSON ({} bytes)", body.len()))?;
    let keys = || v.as_object().map_or_else(String::new, |o| o.keys().cloned().collect::<Vec<_>>().join(","));
    if v.get("error").is_some() {
        bail!("trailer manifest reply has an error (keys {})", keys());
    }
    match v.get("result") {
        Some(r) if r.is_object() => Ok(r.clone()),
        _ => bail!("trailer manifest reply has no result (keys {})", keys()),
    }
}

/// Keys of a v4 manifest stream copied to v2: (v4, v2) (DEF-TRAILER-MANIFEST, triage fix 2.1).
const V4_VIDEO_STREAM: [(&str, &str); 9] = [
    ("contentProfile", "content_profile"), ("resH", "res_h"), ("resW", "res_w"), ("framerateValue", "framerate_value"),
    ("framerateScale", "framerate_scale"), ("bitrate", "bitrate"), ("isDrm", "isDrm"), ("sidx", "sidx"), ("urls", "urls"),
];
const V4_AUDIO_STREAM: [(&str, &str); 5] = [("contentProfile", "content_profile"), ("bitrate", "bitrate"), ("isDrm", "isDrm"), ("sidx", "sidx"), ("urls", "urls")];
const V4_AUDIO_TRACK: [&str; 4] = ["trackType", "language", "languageDescription", "isNative"];

/// A v4 manifest `result` (camelCase, the trailer manifest) as the v2 one `nfsource` reads
/// (DEF-TRAILER-MANIFEST, triage fix 2.1). A reply with `video_tracks` (v2) is returned as it
/// is. Only the listed keys are copied: `movieId`, `duration`, `videoTracks` (`hasDrmStreams`,
/// `streams`), `audioTracks` (`trackType`, `language`, `languageDescription`, `isNative`,
/// `streams`); in a stream the keys of `V4_VIDEO_STREAM` / `V4_AUDIO_STREAM`, of `sidx` only
/// `offset`, `size`, of `urls[]` only `cdnId`, `url`. No text tracks (the trailer's have no
/// URL), no `drmHeaderId`. Nothing is logged.
pub fn v4_to_v2(m: &Value) -> Value {
    if m.get("video_tracks").is_some() {
        return m.clone();
    }
    fn pick(v: &Value, keys: &[(&str, &str)]) -> Value {
        let mut o = Map::new();
        for (from, to) in keys {
            let Some(x) = v.get(*from) else { continue };
            let x = match *from {
                "sidx" => pick(x, &[("offset", "offset"), ("size", "size")]),
                "urls" => match x.as_array() {
                    Some(a) => Value::Array(a.iter().map(|u| pick(u, &[("cdnId", "cdnId"), ("url", "url")])).collect()),
                    None => x.clone(),
                },
                _ => x.clone(),
            };
            o.insert(to.to_string(), x);
        }
        Value::Object(o)
    }
    fn tracks(m: &Value, key: &str, track_keys: &[(&str, &str)], stream_keys: &[(&str, &str)]) -> Option<Value> {
        let a = m.get(key)?.as_array()?;
        Some(Value::Array(a.iter().map(|t| {
            let mut o = match pick(t, track_keys) { Value::Object(o) => o, _ => Map::new() };
            if let Some(s) = t.get("streams") {
                let s = s.as_array().map_or_else(|| s.clone(), |a| Value::Array(a.iter().map(|x| pick(x, stream_keys)).collect()));
                o.insert("streams".into(), s);
            }
            Value::Object(o)
        }).collect()))
    }
    let audio_track: Vec<(&str, &str)> = V4_AUDIO_TRACK.iter().map(|k| (*k, *k)).collect();
    let mut o = Map::new();
    for k in ["movieId", "duration"] {
        if let Some(x) = m.get(k) {
            o.insert(k.into(), x.clone());
        }
    }
    if let Some(v) = tracks(m, "videoTracks", &[("hasDrmStreams", "hasDrmStreams")], &V4_VIDEO_STREAM) {
        o.insert("video_tracks".into(), v);
    }
    if let Some(a) = tracks(m, "audioTracks", &audio_track, &V4_AUDIO_STREAM) {
        o.insert("audio_tracks".into(), a);
    }
    Value::Object(o)
}

/// The Netflix trailer source (decision 127): a CDM made only for the challenge (closed after
/// the request, no license request), the trailer manifest (v4, read as v2: `v4_to_v2`), then
/// `nfsource` (H.264 up to
/// `netflix::MAX_HEIGHT`). The engine decides the path (`decide`); the encrypted path asks for
/// the license with `NetflixLicense` and releases it at the end.
pub fn netflix_source(msl: Arc<Msl>, trailer_id: u64, main_id: u64) -> Result<(Source, Vec<String>)> {
    let m = crate::netflix::fetch_trailer_manifest(msl.clone(), trailer_id, main_id)?;
    let clear_manifest = !manifest_drm(&m);
    let m = v4_to_v2(&m);
    let title = crate::nfsource::from_manifest(&m, Some(crate::netflix::MAX_HEIGHT))?;
    let audio = title.audio.iter().map(|a| a.name.clone()).collect();
    let license = Box::new(TrailerLicense { clear_manifest, inner: Some(Box::new(crate::netflix::NetflixLicense::new(msl, trailer_id))) });
    let mut source = Source::from_title(&title, crate::netflix::title_pssh(&m), license);
    source.name = "trailer".into();
    Ok((source, audio))
}

/// The Netflix trailer opener: `netflix_source`. Errors: logged without ids, a short message.
pub fn netflix_open(msl: Arc<Msl>, trailer: &str, title: &str, opacity: u8) -> Result<Opened> {
    let (Some(t), Some(m)) = (crate::service::netflix_id(trailer), crate::service::netflix_id(title)) else { bail!("無法播放這段預告。") };
    let (source, audio) = netflix_source(msl, t, m).map_err(|e| {
        eprintln!("[trailer] open failed: {}", crate::seek_index::redact_queries(&format!("{e:#}")));
        anyhow!("無法開始播放預告。請檢查網路後重新播放。")
    })?;
    Ok(Opened { source, cfg: config(audio, opacity, false), link: no_reports(), audio_source: None, quality: None, ads: None })
}

/// The Disney+ trailer opener (UX-TRAILER-DSN, REQ-UX-086, lead decision 146): `trailer` is the
/// `resourceId` of the page's `trailer` action (`disney_catalog::page_trailer`).
/// `disney_play::open_trailer_with`: the encrypted path of a title (CDM `DecryptAndDecodeFrame`,
/// one license, `DisneyLicense`); a playlist without an encryption signal is an error, never
/// libav and never another stream (decision 54). The playback screen of a trailer (`config`), no
/// progress reports (`no_reports`). Errors: a `PlayError` and a "這部片…" message as they are;
/// anything else logged without ids (`[trailer] open failed`), a short message.
pub fn disney_open(account: &Arc<crate::disney_play::Account>, trailer: &str, opacity: u8, playlists: impl FnOnce(&str) -> Result<crate::hls::Title>) -> Result<Opened> {
    let o = crate::disney_play::open_trailer_with(account, trailer, playlists).map_err(disney_error)?;
    let audio = o.source.audio.iter().map(|a| a.name.clone()).collect();
    Ok(Opened { source: o.source, cfg: config(audio, opacity, false), link: no_reports(), audio_source: None, quality: None, ads: None })
}

/// The message of a Disney+ trailer start error (`disney_open`).
fn disney_error(e: anyhow::Error) -> anyhow::Error {
    if let Some(p) = e.downcast_ref::<crate::disney_play::PlayError>() {
        return anyhow!("{p}");
    }
    let msg = format!("{e:#}");
    if msg.starts_with("這部片") {
        return anyhow!("{msg}");
    }
    eprintln!("[trailer] open failed: {}", crate::seek_index::redact_queries(&msg));
    anyhow!("無法開始播放預告。請檢查網路後重新播放。")
}

// ---------------------------------------------------------------------------------------------
// Encryption signals (decisions 119, 126)

/// Encryption signals of a trailer. Any one: the CDM path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Signals {
    /// The manifest has a DRM header, `ContentProtection`, `isDrm` or `hasDrmStreams`
    /// (`mpd_drm`, `manifest_drm`), or a PSSH was given (`Source::pssh`).
    pub manifest: bool,
    /// Boxes of an init segment (`init_signals`).
    pub tenc: bool,
    pub pssh: bool,
    pub encv: bool,
    pub enca: bool,
}

impl Signals {
    pub fn any(&self) -> bool {
        self.manifest || self.init()
    }

    /// A signal in an init segment.
    pub fn init(&self) -> bool {
        self.tenc || self.pssh || self.encv || self.enca
    }

    fn or(self, o: Signals) -> Signals {
        Signals { manifest: self.manifest || o.manifest, tenc: self.tenc || o.tenc, pssh: self.pssh || o.pssh, encv: self.encv || o.encv, enca: self.enca || o.enca }
    }

    /// The init signals for a log line: `tenc,pssh` (`-` for none).
    pub fn init_names(&self) -> String {
        let n: Vec<&str> = [(self.tenc, "tenc"), (self.pssh, "pssh"), (self.encv, "encv"), (self.enca, "enca")].into_iter().filter(|(b, _)| *b).map(|(_, n)| n).collect();
        if n.is_empty() { "-".into() } else { n.join(",") }
    }
}

/// The decode path of a title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    /// libav in this process, no license (decision 59 supplements 3, 4).
    Clear,
    /// The CDM (`DecryptAndDecodeFrame`, license).
    Encrypted,
}

impl Path {
    /// The `[trailer]` log word.
    pub fn word(self) -> &'static str {
        match self {
            Path::Clear => "clear",
            Path::Encrypted => "encrypted",
        }
    }
}

/// The path of a title (decision 126): `Clear` only when the manifest has no signal
/// (`clear_manifest`: `LicenseProvider::clear_manifest` and an empty PSSH) and no init segment
/// of `inits` (moov boxes) has one. Also returns the signals found.
pub fn decide(clear_manifest: bool, inits: &[&[u8]]) -> (Path, Signals) {
    let s = inits.iter().fold(Signals { manifest: !clear_manifest, ..Signals::default() }, |a, m| a.or(init_signals(m)));
    (if s.any() { Path::Encrypted } else { Path::Clear }, s)
}

/// The encryption boxes in `buf` (a moov box, or an init segment): `tenc`, `pssh`, `encv`,
/// `enca`, at any depth of the boxes that hold them. A box that cannot be read ends its level.
pub fn init_signals(buf: &[u8]) -> Signals {
    let mut s = Signals::default();
    scan(buf, &mut s, 0);
    s
}

/// Child boxes start this far into the box (header 8, plus the fields before the children).
fn children_at(t: &[u8; 4]) -> Option<usize> {
    match t {
        b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" | b"sinf" | b"schi" | b"mvex" | b"moof" | b"traf" | b"edts" | b"udta" => Some(8),
        // Full box (4) and entry count (4).
        b"stsd" => Some(16),
        // Visual sample entry: 8 + 70 bytes of fields.
        b"encv" | b"avc1" | b"avc3" | b"hvc1" | b"hev1" => Some(86),
        // Audio sample entry: 8 + 20 bytes of fields.
        b"enca" | b"mp4a" => Some(36),
        _ => None,
    }
}

fn scan(b: &[u8], s: &mut Signals, depth: u32) {
    if depth > 16 {
        return;
    }
    let mut o = 0usize;
    while o + 8 <= b.len() {
        let size = u32::from_be_bytes(b[o..o + 4].try_into().unwrap()) as usize;
        let t: [u8; 4] = b[o + 4..o + 8].try_into().unwrap();
        let (hl, size) = match size {
            0 => (8, b.len() - o),
            1 if o + 16 <= b.len() => match usize::try_from(u64::from_be_bytes(b[o + 8..o + 16].try_into().unwrap())) {
                Ok(n) => (16, n),
                Err(_) => return,
            },
            1 => return,
            n => (8, n),
        };
        let Some(end) = o.checked_add(size).filter(|&e| size >= hl && e <= b.len()) else { return };
        match &t {
            b"tenc" => s.tenc = true,
            b"pssh" => s.pssh = true,
            b"encv" => s.encv = true,
            b"enca" => s.enca = true,
            _ => {}
        }
        if let Some(at) = children_at(&t) {
            let from = o + at + (hl - 8);
            if from <= end {
                scan(&b[from..end], s, depth + 1);
            }
        }
        o = end;
    }
}

/// A DASH manifest with an encryption signal: a `ContentProtection` element or a `pssh`.
pub fn mpd_drm(mpd: &str) -> bool {
    mpd.contains("<ContentProtection") || mpd.contains(":pssh>") || mpd.contains("<pssh>")
}

/// A Netflix manifest with an encryption signal (any one), or no track (nothing to say it is
/// clear; v4: no video track). `links.license` is no signal: the web client's clear trailer has
/// one too (`docs/qa/NF-OBS-1219.md`, 預告 manifest 的值 7).
/// - Top `hasDrmStreams` true (both versions).
/// - v2 (`video_tracks` or `audio_tracks`): a track's `hasDrmStreams` not false (a missing one
///   counts as true, as in `nfsource`) or its `drmHeader`; a stream's `isDrm` true or its
///   `drmHeaderId`.
/// - v4 (`videoTracks`, `audioTracks`; lead decision 142): a video track's `hasDrmStreams` not
///   false (missing counts); a stream's `isDrm` not false (missing counts, so a stream with no
///   `isDrm` and a `drmHeaderId` is one too). No signal: the `drmHeaderId` of a stream whose
///   `isDrm` is false, an audio track with no `hasDrmStreams`, `hasDrmProfile`. Kept as signals
///   (conservative, not in decision 142): a track's `drmHeader`, an audio track's
///   `hasDrmStreams` true.
pub fn manifest_drm(m: &Value) -> bool {
    if m.get("hasDrmStreams").and_then(Value::as_bool) == Some(true) {
        return true;
    }
    let arr = |k: &str| m.get(k).and_then(Value::as_array);
    let header = |t: &Value| t.get("drmHeader").is_some_and(|h| !h.is_null());
    fn streams(t: &Value) -> impl Iterator<Item = &Value> {
        t.get("streams").and_then(Value::as_array).into_iter().flatten()
    }
    let track_drm = |t: &Value| t.get("hasDrmStreams").and_then(Value::as_bool);
    if m.get("video_tracks").is_some() || m.get("audio_tracks").is_some() {
        let tracks: Vec<&Value> = ["video_tracks", "audio_tracks"].into_iter().flat_map(|k| arr(k).into_iter().flatten()).collect();
        return tracks.is_empty()
            || tracks.into_iter().any(|t| {
                track_drm(t) != Some(false)
                    || header(t)
                    || streams(t).any(|s| s.get("isDrm").and_then(Value::as_bool) == Some(true) || s.get("drmHeaderId").is_some_and(|h| !h.is_null()))
            });
    }
    let video: Vec<&Value> = arr("videoTracks").into_iter().flatten().collect();
    let audio: Vec<&Value> = arr("audioTracks").into_iter().flatten().collect();
    let stream_drm = |t: &Value| header(t) || streams(t).any(|s| s.get("isDrm").and_then(Value::as_bool) != Some(false));
    video.is_empty()
        || video.iter().any(|t| track_drm(t) != Some(false) || stream_drm(t))
        || audio.iter().any(|t| track_drm(t) == Some(true) || stream_drm(t))
}

// ---------------------------------------------------------------------------------------------
// License of a trailer

/// The license of a trailer. `clear_manifest`: the manifest has no encryption signal
/// (`LicenseProvider::clear_manifest`). `inner`: the license of an encrypted trailer; None: no
/// license source (a clear manifest whose init segment turns out to be encrypted fails).
pub struct TrailerLicense {
    pub clear_manifest: bool,
    pub inner: Option<Box<dyn LicenseProvider>>,
}

impl LicenseProvider for TrailerLicense {
    fn license(&mut self, cdm: &mut Cdm, pssh: &[u8]) -> Result<()> {
        match &mut self.inner {
            Some(l) => l.license(cdm, pssh),
            None => {
                eprintln!("[trailer] encrypted init segment, no license source: stopped (no other stream is tried, lead decision 54)");
                bail!("這段預告有加密，無法播放。")
            }
        }
    }
    fn release(&mut self) -> bool {
        self.inner.as_mut().is_none_or(|l| l.release())
    }
    fn clear_manifest(&self) -> bool {
        self.clear_manifest
    }
}

// ---------------------------------------------------------------------------------------------
// Fake trailers (public test content)

/// Clear Angel One of the Shaka demo assets (no `ContentProtection`, 60 s, H.264 and AAC fMP4).
pub const CLEAR_BASE: &str = "https://storage.googleapis.com/shaka-demo-assets/angel-one/";
pub const CLEAR_MPD: &str = "https://storage.googleapis.com/shaka-demo-assets/angel-one/dash.mpd";
const CLEAR_VIDEO: &str = "video_576p_1.5M_h264.mp4";
const CLEAR_AUDIO: &str = "audio_en_2c_128k_aac.mp4";

/// The source of a fake trailer: `clear` (Angel One without encryption; its manifest is read
/// for the signals) or `encrypted` (Sintel, with its license).
pub fn fake_source(content: &str) -> Result<Source> {
    match content {
        "clear" => {
            let mpd = testcontent::agent().get(CLEAR_MPD).call()?.into_string()?;
            if !mpd.contains(&format!("<BaseURL>{CLEAR_VIDEO}</BaseURL>")) || !mpd.contains(&format!("<BaseURL>{CLEAR_AUDIO}</BaseURL>")) {
                bail!("the clear test manifest has no {CLEAR_VIDEO} or {CLEAR_AUDIO}");
            }
            let clear_manifest = !mpd_drm(&mpd);
            let audio = vec![AudioSource { lang: "en".into(), name: "en".into(), track: Track { url: format!("{CLEAR_BASE}{CLEAR_AUDIO}"), sidx: None } }];
            let license = Box::new(TrailerLicense { clear_manifest, inner: None });
            Ok(Source { name: "trailer".into(), video: Track { url: format!("{CLEAR_BASE}{CLEAR_VIDEO}"), sidx: None }, video_alternates: Vec::new(), audio, pssh: Vec::new(), license })
        }
        "encrypted" => {
            let mut s = testcontent::sintel().source();
            s.name = "trailer".into();
            s.video_alternates = Vec::new();
            s.license = Box::new(TrailerLicense { clear_manifest: false, inner: Some(s.license) });
            Ok(s)
        }
        other => Err(anyhow!("unknown fake trailer content {other:?}")),
    }
}

/// The fake trailer opener (`browse --fake`): `content` of `FakeSource::trailer_content`.
pub fn fake_open(content: Option<&str>, opacity: u8) -> Result<Opened> {
    let content = content.ok_or_else(|| anyhow!("無法播放這段預告。"))?;
    eprintln!("[browse] fake trailer: {content}");
    let source = fake_source(content).map_err(|e| {
        eprintln!("[trailer] {}", crate::seek_index::redact_queries(&format!("{e:#}")));
        anyhow!("無法開始播放預告。請檢查網路後重新播放。")
    })?;
    let audio = source.audio.iter().map(|a| a.name.clone()).collect();
    Ok(Opened { source, cfg: config(audio, opacity, true), link: no_reports(), audio_source: None, quality: None, ads: None })
}

/// The playback screen of a trailer: no subtitles, no episodes (no next episode, no list).
pub fn config(audio: Vec<String>, opacity: u8, test_content: bool) -> ui::Config {
    ui::Config {
        title: "omniplay 預告".into(),
        bar_title: ui::BarTitle::default(),
        subs: Vec::new(),
        subs_later: None,
        sub_lang: String::new(),
        sub_memory: None,
        audio,
        sub_bg_opacity: opacity,
        test_content,
        exit_on_error: false,
        episodes: None,
        intro: None,
        recap: None,
    }
}

/// No progress reports (REQ-UX-072, REQ-BRW-050): the snapshots go nowhere.
pub fn no_reports() -> playreport::Link {
    playreport::Link::observer(std::sync::Arc::new(|_| {}))
}

// ---------------------------------------------------------------------------------------------
// Browse window: the trailer item of the details page (REQ-UX-072)

/// Opens a trailer: (trailer key, key of the details page's title). The error text is the
/// message for the user.
pub type TrailerOpener = Arc<dyn Fn(&TitleKey, &TitleKey) -> Result<Opened> + Send + Sync>;

/// The `browse::Opener` of one trailer play: `t` with the title `title`.
pub fn opener(t: TrailerOpener, title: TitleKey) -> crate::browse::Opener {
    Arc::new(move |k: &TitleKey| t(k, &title))
}

/// The `[trailer] clear` or `[trailer] encrypted` line, once the engine has started
/// (`engine::View::clear`). No id, no name.
pub fn log_path(clear: bool) {
    eprintln!("[trailer] {}", if clear { Path::Clear.word() } else { Path::Encrypted.word() });
}

/// The `reason` of `[ui] trailer end` for the `via` of the player's close.
pub fn end_reason(via: &str) -> &'static str {
    match via {
        "ended" => "eof",
        "error" => "error",
        "Q" | "exit" | "Ctrl-C" => "quit",
        v if v == ui::QUIT => "quit",
        _ => "back",
    }
}

impl Model {
    /// The trailer id of the current item of the open details page (from its `DetailModal`).
    /// None: the page has no trailer.
    pub fn trailer_id(&self) -> Option<&str> {
        let d = self.details.as_ref()?;
        d.trailers.get(d.trailer_at).map(|t| t.id.as_str())
    }

    fn ui_line(&mut self, msg: impl AsRef<str>) {
        let t = self.t0.elapsed().as_secs_f64();
        self.logs.push(format!("[ui] t={t:.3} {}", msg.as_ref()));
    }

    /// `[ui] detail trailer=<yes|no>` once the trailer id is known (`detail_more_done`).
    pub(crate) fn trailer_detail_log(&mut self) {
        let yes = self.trailer_id().is_some();
        self.ui_line(format!("detail trailer={}", if yes { "yes" } else { "no" }));
    }

    /// The reply of `Source::detail_more` for the page of `key` (DEF-TRAILER-NOID,
    /// DEF-SIMILAR-IDS): the trailers go into the page's state (the section appears; UX-TRAILER-LIST:
    /// `DetailModal::trailers`, else the `promoVideo` item), the
    /// `DetailModal` is kept, `[ui] detail trailer=<yes|no>`, then the cards
    /// (`similars_done`). An error (the `DetailModal` failed): no trailer, no cards, one log line
    /// (no title). A reply for another page is dropped.
    pub(crate) fn detail_more_done(&mut self, key: TitleKey, r: Result<DetailMore, CatalogError>, now: Instant) {
        let Some(d) = self.details.as_mut().filter(|d| d.key == key) else { return };
        if !matches!(d.similar, crate::browse_similar::Similars::Loading(_)) {
            return;
        }
        match r {
            Ok(m) => {
                let list = m.modal.as_ref().map(|x| x.trailers.clone()).unwrap_or_default();
                d.trailers = if list.is_empty() { m.trailer_id.map(crate::catalog::Trailer::id_only).into_iter().collect() } else { list };
                d.trailer_at = 0;
                d.modal = m.modal;
                let up = d.modal.as_ref().and_then(|x| x.thumb_rating.as_deref()).map(|r| r == crate::catalog::THUMB_UP);
                self.thumb_seen(&key, up);
                self.trailer_detail_log();
                self.similars_done(key, m.similars, now);
            }
            Err(e) => {
                d.similar = crate::browse_similar::Similars::Failed;
                if matches!(e, crate::catalog::CatalogError::NotLoggedIn(_)) {
                    self.mark_expired(key.service, "details", now);
                }
                self.log(now, format!("error page=details detailmodal ({e})"));
                self.trailer_detail_log();
            }
        }
    }

    /// Play the current trailer item of the details page (`Enter` on it): `trailer_press_at`.
    pub fn trailer_press(&mut self, now: Instant) {
        let Some(i) = self.details.as_ref().map(|d| d.trailer_at) else { return };
        self.trailer_press_at(i, now);
    }

    /// Play trailer item `i` of the details page (a click, or `Enter` on it): it becomes the
    /// current item, `[ui] trailer start`, a play request with `PlayReq::trailer`. The focus
    /// goes to the item. Log `play request trailer title=<title id> index=<i>` (no trailer id).
    pub fn trailer_press_at(&mut self, i: usize, now: Instant) {
        let Some(d) = self.details.as_mut() else { return };
        let Some(id) = d.trailers.get(i).map(|t| t.id.clone()) else { return };
        let service = d.key.service;
        if self.play_refused(service, now) {
            return;
        }
        let Some(d) = self.details.as_mut() else { return };
        d.trailer_at = i;
        d.trailer_focus = true;
        d.list_focus = false;
        let title = d.key.clone();
        self.play_unattended = 0;
        self.ui_line("trailer start");
        self.log(now, format!("play request trailer title={} index={i}", title.id));
        self.play = Some(PlayReq { id: TitleKey::new(title.service, id), title, trailer: true });
    }

    /// `[ui] trailer end reason=<eof|back|quit|error>`.
    pub(crate) fn trailer_end(&mut self, reason: &str) {
        self.ui_line(format!("trailer end reason={reason}"));
    }

    /// Back on the details page after a trailer: the page as it was, the focus on the trailer
    /// item just played (UX-TRAILER-LIST). No request (the trailer changed no progress).
    pub(crate) fn trailer_back(&mut self, now: Instant) {
        let Some(d) = self.details.as_mut() else { return };
        d.trailer_focus = d.trailer_at < d.trailers.len();
        let line = format!("page=details back from trailer id={} focus={}", d.key.id, if d.trailer_focus { "trailer" } else { "play" });
        self.log(now, line);
    }

    /// `Tab` on the details page: play, 我的清單 (when the service has it), each trailer item
    /// in order (UX-TRAILER-LIST), then play again (`details_tab` for the first two).
    pub fn details_tab_trailer(&mut self, now: Instant) {
        let Some(key) = self.details.as_ref().map(|d| d.key.clone()) else { return };
        let has_list = self.list_button(&key).is_some();
        let Some(d) = self.details.as_mut() else { return };
        let n = d.trailers.len();
        if d.trailer_focus && d.trailer_at + 1 < n {
            d.trailer_at += 1;
            let i = d.trailer_at;
            self.log(now, format!("details focus=trailer index={i}"));
        } else if d.trailer_focus {
            d.trailer_focus = false;
            self.log(now, "details focus=play");
        } else if n > 0 && (d.list_focus || !has_list) {
            d.list_focus = false;
            self.trailer_focus_first(now);
        } else {
            self.details_tab(now);
        }
    }

    /// The keyboard focus to the first trailer item (`Tab` into the section). Log
    /// `details focus=trailer` (as UX-TRAILER-BTN).
    pub(crate) fn trailer_focus_first(&mut self, now: Instant) {
        let Some(d) = self.details.as_mut().filter(|d| !d.trailers.is_empty()) else { return };
        d.trailer_focus = true;
        d.trailer_at = 0;
        self.log(now, "details focus=trailer");
    }

    /// `←` `→` on a trailer item (UX-TRAILER-LIST): the item before or after it; the ends stay.
    /// Log `details focus=trailer index=<i>`, then the page shows the item (`details_reveal`).
    pub(crate) fn trailer_step(&mut self, next: bool, now: Instant) {
        let Some(d) = self.details.as_mut().filter(|d| d.trailer_focus) else { return };
        let i = if next { (d.trailer_at + 1).min(d.trailers.len().saturating_sub(1)) } else { d.trailer_at.saturating_sub(1) };
        if i == d.trailer_at {
            return;
        }
        d.trailer_at = i;
        self.log(now, format!("details focus=trailer index={i}"));
        self.details_reveal(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UX-TRAILER-DSN: Disney+ trailer start errors for the user: a `PlayError` and a "這部片…"
    /// message as they are; anything else a short message without the detail.
    #[test]
    fn disney_errors_for_the_user() {
        let p = crate::disney_play::PlayError::Quota;
        assert_eq!(disney_error(p.clone().into()).to_string(), p.to_string());
        let m = disney_error(anyhow!("這部片沒有可用的加密資訊，目前不支援，已停止播放。")).to_string();
        assert!(m.starts_with("這部片"), "{m}");
        let m = disney_error(anyhow!("Disney+ mediaPayload: no playlist URL https://h/x?sig=abc")).to_string();
        assert_eq!(m, "無法開始播放預告。請檢查網路後重新播放。");
    }

    /// A box of type `t` with `body`.
    fn bx(t: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(t);
        v.extend_from_slice(body);
        v
    }

    /// A moov with one track whose sample entry is `entry` (with its fixed fields, `fields`
    /// bytes) holding `inner`, and `extra` boxes in the moov.
    fn moov(entry: &[u8; 4], fields: usize, inner: &[u8], extra: &[u8]) -> Vec<u8> {
        let mut e = vec![0u8; fields];
        e.extend_from_slice(inner);
        let mut stsd = vec![0, 0, 0, 0, 0, 0, 0, 1];
        stsd.extend(bx(entry, &e));
        let stbl = bx(b"stbl", &bx(b"stsd", &stsd));
        let trak = bx(b"trak", &bx(b"mdia", &bx(b"minf", &stbl)));
        let mut m = bx(b"mvhd", &[0; 100]);
        m.extend(trak);
        m.extend_from_slice(extra);
        bx(b"moov", &m)
    }

    fn sinf() -> Vec<u8> {
        let mut b = bx(b"frma", b"avc1");
        b.extend(bx(b"schm", &[0; 12]));
        b.extend(bx(b"schi", &bx(b"tenc", &[0; 24])));
        bx(b"sinf", &b)
    }

    fn sorted<'a>(it: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
        let mut v: Vec<&str> = it.into_iter().collect();
        v.sort();
        v
    }

    /// A base like `Msl::base_params`: the existing keys, also ones the trailer does not send.
    fn base() -> Value {
        json!({
            "type": "standard", "manifestVersion": "v2", "viewableId": 1, "profiles": ["p"], "drmVersion": 25, "uiVersion": "u",
            "isUIAutoPlay": true, "showAllSubDubTracks": false, "profileGroups": [], "challenge": "old", "licenseType": "standard",
            "liveAdsCapability": "x"
        })
    }

    /// Acceptance 2 (decisions 126, 127): the key lists equal the record; `params.viewableId` is
    /// the trailer id; the recorded and the lead's values.
    #[test]
    fn manifest_body_keys() {
        let b = manifest_body(&base(), 81000001, "zh-TW", 7, "Q0hBTEw=");
        assert_eq!(sorted(b.as_object().unwrap().keys().map(String::as_str)), sorted(BODY_KEYS));
        assert_eq!(sorted(b["common"].as_object().unwrap().keys().map(String::as_str)), sorted(COMMON_KEYS));
        let p = b["params"].as_object().unwrap();
        let sent: Vec<&str> = p.keys().map(String::as_str).collect();
        for k in &sent {
            assert!(PARAMS_RECORDED.contains(k) && !PARAMS_NOT_SENT.contains(k), "{k} is not a recorded key to send");
        }
        for k in ["showAllSubDubTracks", "profileGroups", "challenge", "licenseType", "liveAdsCapability"] {
            assert!(!p.contains_key(k), "{k}");
        }
        assert_eq!(p["viewableId"], json!(81000001u64));
        assert_eq!((&p["manifestVersion"], &p["isUIAutoPlay"], &p["drmVersion"], &p["uiVersion"]), (&json!("v4"), &json!(false), &json!(0), &json!("u")));
        assert_eq!(p["uiContext"]["uiFlavor"], json!("akira"));
        assert_eq!((&b["url"], &b["version"], &b["languages"], &b["common"]["drmType"], &b["common"]["challenge"]), (&json!("manifest"), &json!(2), &json!(["zh-TW"]), &json!("widevine"), &json!("Q0hBTEw=")));
        assert_eq!(PARAMS_RECORDED.len() - PARAMS_NOT_SENT.len(), 34);
    }

    /// The lists are the recorded ones (docs/qa/NF-OBS-1219.md): every name is in the record.
    #[test]
    fn key_lists_match_the_record() {
        let rec = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/qa/NF-OBS-1219.md")).unwrap();
        let part = &rec[rec.find("## 預告 manifest 的值").expect("the trailer manifest section")..];
        let part = &part[..part[3..].find("\n## ").map_or(part.len(), |i| i + 3)];
        for k in BODY_KEYS.iter().chain(&COMMON_KEYS).chain(&PARAMS_RECORDED).chain(&QUERY_KEYS).chain(&REPLY_KEYS) {
            assert!(part.contains(&format!("`{k}`")) || rec.contains(&format!("`{k}`")), "{k} is not in the qa record");
        }
        assert!(part.contains(UI_CONTEXT), "uiContext as recorded");
        assert!(part.contains("有 38 個鍵"));
    }

    /// Decision 127: the query string keys are the recorded ones in their order, without `reqId`.
    #[test]
    fn query_keys() {
        let q = query(80000001, "shakti-v1", "108.0.0.0", "Linux", "0.0.0");
        let keys: Vec<&str> = q.trim_start_matches('?').split('&').map(|p| p.split('=').next().unwrap()).collect();
        let want: Vec<&str> = QUERY_KEYS.iter().copied().filter(|k| !QUERY_NOT_SENT.contains(k)).collect();
        assert_eq!(keys, want);
        assert!(q.contains("mainContentViewableId=80000001") && q.contains("reqName=prefetch%2FlicensedManifest") && q.contains("osname=linux"));
    }

    /// The reply: `result` is read; errors name the keys, not the values.
    #[test]
    fn reply() {
        let r = json!({"id": 1, "version": 2, "serverTime": 3, "result": {"movieId": 9}, "common": {}, "from": "x"});
        assert_eq!(read_reply(&r.to_string()).unwrap(), json!({"movieId": 9}));
        let e = read_reply(r#"{"error": {"code": "SECRET-VALUE"}, "id": 1}"#).unwrap_err().to_string();
        assert!(e.contains("error,id") && !e.contains("SECRET"), "{e}");
        assert!(read_reply("not json").is_err());
        assert!(read_reply(r#"{"result": 5}"#).is_err());
    }

    /// Decision 126: one case per signal; no signal: clear.
    #[test]
    fn signals_each_kind() {
        let clear_v = moov(b"avc1", 78, &bx(b"avcC", &[1, 2, 3]), &[]);
        let clear_a = moov(b"mp4a", 28, &bx(b"esds", &[0; 20]), &[]);
        assert_eq!(init_signals(&clear_v), Signals::default());
        assert_eq!(decide(true, &[&clear_v, &clear_a]).0, Path::Clear, "no signal: libav");
        // The manifest signal alone.
        let (p, s) = decide(false, &[&clear_v, &clear_a]);
        assert_eq!((p, s.manifest, s.init()), (Path::Encrypted, true, false));
        // encv with its tenc.
        let v = moov(b"encv", 78, &sinf(), &[]);
        let s = init_signals(&v);
        assert!(s.encv && s.tenc && !s.pssh && !s.enca, "{s:?}");
        // enca alone (no sinf).
        let a = moov(b"enca", 28, &bx(b"esds", &[0; 20]), &[]);
        let s = init_signals(&a);
        assert!(s.enca && !s.tenc && !s.encv, "{s:?}");
        // pssh in the moov.
        let p = moov(b"avc1", 78, &[], &bx(b"pssh", &[0; 32]));
        let s = init_signals(&p);
        assert!(s.pssh && !s.tenc, "{s:?}");
        // tenc alone, under sinf of a clear sample entry name.
        let t = moov(b"avc1", 78, &sinf(), &[]);
        let s = init_signals(&t);
        assert!(s.tenc && !s.encv, "{s:?}");
        // Decision 126: a clear manifest (provider true) with any init signal: the CDM path.
        for m in [&v, &a, &p, &t] {
            let (path, s) = decide(true, &[&clear_v, m]);
            assert_eq!((path, s.manifest, s.init()), (Path::Encrypted, false, true));
        }
        assert_eq!(decide(true, &[&clear_a, &v]).1.init_names(), "tenc,encv");
    }

    /// Broken box sizes end the scan, no panic; a 64-bit size is read.
    #[test]
    fn signals_bad_boxes() {
        assert_eq!(init_signals(&[0, 0, 0, 3, b'm', b'o', b'o', b'v']), Signals::default());
        assert_eq!(init_signals(&[0, 0, 0, 1, b'p', b's', b's', b'h']), Signals::default());
        let mut b = 1u32.to_be_bytes().to_vec();
        b.extend_from_slice(b"pssh");
        b.extend_from_slice(&24u64.to_be_bytes());
        b.extend_from_slice(&[0; 8]);
        assert!(init_signals(&b).pssh);
        let mut huge = bx(b"pssh", &[]);
        huge[..4].copy_from_slice(&u32::MAX.to_be_bytes());
        assert_eq!(init_signals(&huge), Signals::default());
    }

    #[test]
    fn manifest_signals() {
        assert!(mpd_drm("<AdaptationSet><ContentProtection schemeIdUri=\"x\"/></AdaptationSet>"));
        assert!(mpd_drm("<cenc:pssh>AAAA</cenc:pssh>"));
        assert!(!mpd_drm("<MPD><Period><AdaptationSet contentType=\"video\"/></Period></MPD>"));
        let clear = json!({"video_tracks": [{"hasDrmStreams": false, "streams": [{"isDrm": false}]}], "audio_tracks": [{"hasDrmStreams": false, "streams": []}]});
        assert!(!manifest_drm(&clear));
        let mut m = clear.clone();
        m["video_tracks"][0]["hasDrmStreams"] = json!(true);
        assert!(manifest_drm(&m), "hasDrmStreams");
        let mut m = clear.clone();
        m["audio_tracks"][0]["hasDrmStreams"] = Value::Null;
        assert!(manifest_drm(&m), "a missing hasDrmStreams counts as true");
        let mut m = clear.clone();
        m["video_tracks"][0]["streams"][0]["isDrm"] = json!(true);
        assert!(manifest_drm(&m), "isDrm");
        let mut m = clear.clone();
        m["video_tracks"][0]["drmHeader"] = json!({"bytes": "AAAA"});
        assert!(manifest_drm(&m), "drmHeader");
        assert!(manifest_drm(&json!({})), "no track");
    }

    /// A v4 reply shaped as the qa diagnosis of 83162991 (key names as recorded, values made
    /// up): 1 video track with 3 streams, 2 audio tracks with 3 streams each, text tracks with
    /// no URL, all `isDrm` false, `drmHeaderId` on the video streams, no `hasDrmStreams` on the
    /// audio tracks.
    fn v4_reply() -> Value {
        let url = |n: u32| json!([{"cdnId": n, "url": format!("https://cdn.example/{n}")}, {"cdnId": n + 1, "url": "https://cdn2.example/x"}]);
        let v = |h: u32, w: u32, b: u32| json!({
            "bitrate": b, "contentProfile": "playready-h264mpl40-dash", "cropH": h, "cropW": w, "downloadableId": "d", "drmHeaderId": "hdr1",
            "framerateScale": 1000, "framerateValue": 25000, "isDrm": false, "moov": {"offset": 0, "size": 9}, "newStreamId": "n",
            "peakBitrate": b * 2, "pixH": h, "pixW": w, "resH": h, "resW": w, "sidx": {"offset": 1200, "size": 300}, "size": 1,
            "trackType": "PRIMARY", "type": 1, "urls": url(h), "vmaf": 90
        });
        let a = |lang: &str, native: bool| json!({
            "bitrates": [64, 96], "codecName": "AAC", "id": "a", "isNative": native, "language": lang, "languageDescription": format!("{lang} desc"),
            "profile": "heaac-2-dash", "trackType": "PRIMARY", "type": 0,
            "streams": ([64u32, 96, 128].iter().map(|b| json!({
                "bitrate": b, "contentProfile": if *b == 128 { "ddplus-2.0-dash" } else { "heaac-2-dash" }, "isDrm": false, "language": lang,
                "moov": {"offset": 0, "size": 9}, "sidx": {"offset": 800, "size": 200}, "size": 1, "trackType": "PRIMARY", "type": 0, "urls": url(*b)
            })).collect::<Vec<_>>())
        });
        json!({
            "movieId": 81000002u64, "duration": 151_000u64, "manifestVersion": "v4", "drmType": "widevine", "drmVersion": 0,
            "hasDrmStreams": false, "hasClearStreams": true, "hasDrmProfile": true, "hasClearProfile": false,
            "links": {"license": {"href": "/license", "rel": "license"}},
            "videoTracks": [{"hasDrmStreams": false, "hasClearStreams": true, "hasDrmProfile": true, "maxHeight": 1080, "streams": [v(480, 854, 900), v(720, 1280, 2100), v(1080, 1920, 4300)]}],
            "audioTracks": [a("en", true), a("fr", false)],
            "textTracks": [{"downloadables": {}, "downloadableIds": {}, "isNoneTrack": false, "language": null, "languageDescription": "x"}],
        })
    }

    /// DEF-TRAILER-MANIFEST acceptance 1 (fix 4.1): a v4 reply after `v4_to_v2` parses; the
    /// height, audio tracks, `movieId` and `duration` are right; only the listed keys are copied.
    #[test]
    fn v4_reply_parses() {
        let m = v4_to_v2(&v4_reply());
        let t = crate::nfsource::from_manifest(&m, Some(1080)).unwrap();
        assert_eq!((t.movie_id, t.duration_ms), (81000002, 151_000));
        assert_eq!((t.video.height, t.video.width, t.video.fps), (1080, 1920, (25000, 1000)));
        assert_eq!(t.video_heights, vec![480, 720, 1080]);
        assert_eq!(t.video.stream.bitrate_kbps, 4300);
        assert_eq!(t.video.stream.sidx, Some((1200, 300)));
        assert_eq!(t.video.stream.url, "https://cdn.example/1080");
        let langs: Vec<&str> = t.audio.iter().map(|a| a.lang.as_str()).collect();
        assert_eq!(langs, ["en", "fr"]);
        assert_eq!((t.audio[0].name.as_str(), t.audio[0].stream.bitrate_kbps, t.default_audio_at), ("en desc", 96, (0, true)));
        assert!(t.texts.is_empty());
        let mut top: Vec<&str> = m.as_object().unwrap().keys().map(String::as_str).collect();
        top.sort_unstable();
        assert_eq!(top, ["audio_tracks", "duration", "movieId", "video_tracks"]);
        let vt = m["video_tracks"][0].as_object().unwrap();
        assert_eq!(sorted(vt.keys().map(String::as_str)), ["hasDrmStreams", "streams"]);
        let vs = m["video_tracks"][0]["streams"][0].as_object().unwrap();
        assert_eq!(sorted(vs.keys().map(String::as_str)), sorted(V4_VIDEO_STREAM.iter().map(|k| k.1)));
        assert_eq!(sorted(m["audio_tracks"][1].as_object().unwrap().keys().map(String::as_str)), sorted(V4_AUDIO_TRACK.into_iter().chain(["streams"])));
        assert_eq!(m["video_tracks"][0]["streams"][0]["urls"][0], json!({"cdnId": 480, "url": "https://cdn.example/480"}));
        assert_eq!(crate::netflix::title_pssh(&m), Vec::<u8>::new(), "no DRM header in v4");
    }

    /// DEF-TRAILER-MANIFEST acceptance 1 (fix 4.2): a v2 reply is not changed.
    #[test]
    fn v2_reply_unchanged() {
        let v2 = json!({"movieId": 1, "duration": 2, "video_tracks": [{"streams": [], "drmHeader": {"bytes": "AAAA"}}], "audio_tracks": [], "timedtexttracks": [], "other": {"x": 1}});
        assert_eq!(v4_to_v2(&v2), v2);
    }

    /// DEF-TRAILER-MANIFEST acceptance 1 (fix 4.3, lead decision 142): the v4 signal rules.
    #[test]
    fn v4_signals() {
        let clear = v4_reply();
        assert!(!manifest_drm(&clear), "all isDrm false, no audio hasDrmStreams, drmHeaderId on streams, hasDrmProfile");
        let mut m = clear.clone();
        m["videoTracks"][0]["streams"][1]["isDrm"] = json!(true);
        assert!(manifest_drm(&m), "a video stream isDrm true");
        let mut m = clear.clone();
        m["audioTracks"][1]["streams"][0]["isDrm"] = json!(true);
        assert!(manifest_drm(&m), "an audio stream isDrm true");
        let mut m = clear.clone();
        m["videoTracks"][0].as_object_mut().unwrap().remove("hasDrmStreams");
        assert!(manifest_drm(&m), "no hasDrmStreams on the video track");
        let mut m = clear.clone();
        m["hasDrmStreams"] = json!(true);
        assert!(manifest_drm(&m), "top hasDrmStreams");
        let mut m = clear.clone();
        m["audioTracks"][0]["streams"][2].as_object_mut().unwrap().remove("isDrm");
        assert!(manifest_drm(&m), "a stream with no isDrm");
        // Decision 142 item 1: no isDrm, a non-empty drmHeaderId: a signal.
        let mut m = clear.clone();
        m["videoTracks"][0]["streams"][0].as_object_mut().unwrap().remove("isDrm");
        assert_eq!(m["videoTracks"][0]["streams"][0]["drmHeaderId"], json!("hdr1"));
        assert!(manifest_drm(&m), "no isDrm, drmHeaderId");
        // Decision 142 item 2: isDrm false, a non-empty drmHeaderId: no signal.
        assert_eq!((&clear["videoTracks"][0]["streams"][0]["isDrm"], &clear["videoTracks"][0]["streams"][0]["drmHeaderId"]), (&json!(false), &json!("hdr1")));
        let mut m = clear.clone();
        m["audioTracks"][0]["streams"][0]["drmHeaderId"] = json!("hdr2");
        assert!(!manifest_drm(&m), "isDrm false, drmHeaderId");
        let mut m = clear.clone();
        m["videoTracks"] = json!([]);
        assert!(manifest_drm(&m), "no video track");
        // The v2 rules are not changed: a v2 audio track with no hasDrmStreams is a signal.
        let v2 = v4_to_v2(&clear);
        assert!(manifest_drm(&v2), "v2: the converted audio tracks have no hasDrmStreams");
    }

    /// DEF-TRAILER-MANIFEST acceptance 1 (fix 4.4): the trailer sends `drmVersion` 0; the main
    /// manifest (`Msl::base_params`, private in `msl.rs`) keeps 25.
    #[test]
    fn drm_version() {
        assert_eq!(manifest_body(&base(), 1, "en", 1, "")["params"]["drmVersion"], json!(0));
        let msl = include_str!("msl.rs");
        let at = msl.find("fn base_params").expect("Msl::base_params");
        let body = &msl[at..at + msl[at..].find("\n    }\n").unwrap()];
        assert!(body.contains("\"drmVersion\": self.client.drm_version,"), "Msl::base_params drmVersion");
        assert_eq!(crate::msl::Client::linux().drm_version, 25);
    }

    /// The license of a clear trailer: `clear_manifest`, no license source; release needs nothing.
    #[test]
    fn trailer_license() {
        let mut l = TrailerLicense { clear_manifest: true, inner: None };
        assert!(l.clear_manifest() && l.release());
        assert!(!testcontent::ProxyLicense.clear_manifest(), "default: false");
    }

    // ---- browse window (REQ-UX-072 acceptance (1), (5), (6), (7) on the model) ----

    use crate::browse::{run_job, Done, FakeSource, PageKind, Source as _};
    use crate::service::ServiceId;

    fn fake() -> FakeSource {
        let mut f = FakeSource::load(&std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse")).unwrap();
        f.delay = std::time::Duration::ZERO;
        f.fail.clear();
        f
    }

    fn settle(m: &mut Model, src: &FakeSource, now: Instant) {
        while !m.out.is_empty() {
            for (job, pgen) in std::mem::take(&mut m.out) {
                let reply = run_job(src, &job);
                m.apply(Done { job, pgen, reply }, now);
            }
        }
    }

    fn open(m: &mut Model, f: &FakeSource, id: &str, t: Instant) {
        let item = f.search("預告測試", 0).unwrap().items.into_iter().find(|x| x.id == id).unwrap();
        m.open_details(ServiceId::Netflix, item, t);
        settle(m, f, t);
    }

    /// (1): `detail trailer=yes` with a trailer id, `no` without; the fake gives the content.
    /// (2) on the model: opening the details page sends the same jobs as before (one details
    /// request, no trailer request).
    #[test]
    fn details_line_and_fake_content() {
        let f = fake();
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t);
        settle(&mut m, &f, t);
        let item = f.search("預告測試", 0).unwrap().items.into_iter().find(|x| x.id == "89401").unwrap();
        m.open_details(ServiceId::Netflix, item, t);
        let jobs: Vec<String> = m.out.iter().map(|(j, _)| format!("{j:?}")).collect();
        assert_eq!(jobs.len(), 1, "{jobs:?}");
        assert!(jobs[0].starts_with("Details"), "{jobs:?}");
        settle(&mut m, &f, t);
        assert!(m.logs.iter().any(|l| l.starts_with("[ui] ") && l.ends_with("detail trailer=yes")), "{:?}", m.logs);
        assert_eq!(m.trailer_id(), Some("90089401"));
        assert!(!m.logs.iter().any(|l| l.contains("90089401")), "no trailer id in the log");
        m.back(t);
        open(&mut m, &f, "89403", t);
        assert!(m.logs.iter().any(|l| l.ends_with("detail trailer=no")));
        assert_eq!(m.trailer_id(), None);
        assert_eq!((f.trailer_content("90089401"), f.trailer_content("90089402"), f.trailer_content("89403")), (Some("clear"), Some("encrypted"), None));
        // Disney+ fake: no trailer section (lead decision 125), except the one series that
        // carries a trailer so the order of 類似影片 and the trailer section can be seen
        // (UX-DETAIL-DSN).
        let d = FakeSource::load_disney(&std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse")).unwrap().unwrap();
        let (_, home) = (0, d.home(20, 20).unwrap());
        for r in home.rows {
            for it in r.items {
                let want = it.id.ends_with("0003").then(|| "fake-trailer-resource-0003".to_string());
                assert_eq!(d.detail_more(&it.id).unwrap().trailer_id, want, "{}", it.id);
            }
        }
    }

    /// Review B1 (PR #421): the details are read again after a play; the trailer id of the
    /// `DetailModal` stays and no second `DetailModal` (`Job::Similars`) goes out. The 3 ends
    /// of a play: the end and a cancel on the loading screen (`after_play`), the next episode
    /// or the transition (`after_play_next`), a failed start (`after_direct`: no new read).
    #[test]
    fn trailer_kept_after_play() {
        type End = fn(&mut Model, Instant);
        let ends: [(&str, End); 3] = [("end or cancel", Model::after_play), ("next", Model::after_play_next), ("start failed", Model::after_direct)];
        for (name, end) in ends {
            let f = fake();
            let t = Instant::now();
            let mut m = Model::new(&[ServiceId::Netflix], t);
            settle(&mut m, &f, t);
            open(&mut m, &f, "89401", t);
            assert_eq!(m.trailer_id(), Some("90089401"), "{name}");
            end(&mut m, t);
            let mut ran = Vec::new();
            while !m.out.is_empty() {
                for (job, pgen) in std::mem::take(&mut m.out) {
                    let reply = run_job(&f, &job);
                    ran.push(format!("{job:?}"));
                    m.apply(Done { job, pgen, reply }, t);
                }
            }
            if name != "start failed" {
                assert!(ran.iter().any(|j| j.starts_with("Details")), "{name}: the details read again: {ran:?}");
            }
            assert!(!ran.iter().any(|j| j.starts_with("Similars")), "{name}: no second DetailModal: {ran:?}");
            assert_eq!(m.trailer_id(), Some("90089401"), "{name}");
            assert!(m.details.as_ref().unwrap().modal.is_none(), "{name}: the fake has no DetailModal entity");
        }
    }

    /// DEF-TRAILER-NOID: a failed `DetailModal` (the fake's "similars" gate): the page is
    /// ready, no trailer section, no cards, one error line without the title or the trailer id.
    #[test]
    fn detail_modal_failure_no_section() {
        let mut f = fake();
        f.fail = vec![crate::browse::FakeFail { op: "similars".into(), from: std::time::Duration::ZERO, to: std::time::Duration::from_secs(600) }];
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t);
        settle(&mut m, &f, t);
        open(&mut m, &f, "89401", t);
        let d = m.details.as_ref().unwrap();
        assert_eq!((d.load.clone(), d.similar.clone()), (crate::browse::Load::Ready, crate::browse_similar::Similars::Failed));
        assert_eq!(m.trailer_id(), None);
        assert!(m.logs.iter().any(|l| l.ends_with("detail trailer=no")), "{:?}", m.logs);
        let errs: Vec<&String> = m.logs.iter().filter(|l| l.contains("error")).collect();
        assert_eq!(errs.len(), 1, "{:?}", m.logs);
        assert!(errs[0].contains("page=details detailmodal"), "{errs:?}");
        assert!(!m.logs.iter().any(|l| l.contains("90089401") || l.contains("預告測試")), "{:?}", m.logs);
    }

    /// (5): `Tab` to the trailer item and `Enter` is the same as a click: `trailer start`, a
    /// trailer play request of this title; the focus stays on the item. Back: no request.
    #[test]
    fn keys_and_press() {
        let f = fake();
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t);
        settle(&mut m, &f, t);
        open(&mut m, &f, "89401", t);
        // No my list: play -> trailer -> play.
        m.details_tab_trailer(t);
        assert!(m.details.as_ref().unwrap().trailer_focus);
        m.enter(t);
        let req = m.play.take().expect("Enter plays the trailer");
        assert_eq!((req.id.id.as_str(), req.title.id.as_str(), req.trailer), ("90089401", "89401", true));
        assert!(m.logs.iter().any(|l| l.starts_with("[ui] ") && l.ends_with("trailer start")));
        let start_lines = m.logs.len();
        m.trailer_end("eof");
        m.trailer_back(t);
        assert!(m.out.is_empty(), "back from a trailer: no request");
        assert!(m.logs[start_lines..].iter().any(|l| l.ends_with("trailer end reason=eof")));
        assert!(m.logs.iter().any(|l| l.ends_with("focus=trailer")));
        assert_eq!(m.page(), PageKind::Details);
        assert!(m.details.as_ref().unwrap().trailer_focus, "the focus on the trailer item");
        m.details_tab_trailer(t);
        assert!(!m.details.as_ref().unwrap().trailer_focus);
        m.enter(t);
        assert_eq!(m.play.take().map(|p| p.trailer), Some(false), "Enter on play plays the movie");
        // With a my list: play -> my list -> trailer -> play.
        m.lists.supported.insert(ServiceId::Netflix);
        for want in ["mylist", "trailer", "play"] {
            m.details_tab_trailer(t);
            let d = m.details.as_ref().unwrap();
            let got = if d.list_focus { "mylist" } else if d.trailer_focus { "trailer" } else { "play" };
            assert_eq!(got, want);
        }
        // A title without a trailer: Tab never reaches one; press does nothing.
        m.back(t);
        open(&mut m, &f, "89403", t);
        m.lists.supported.clear();
        m.details_tab_trailer(t);
        assert!(!m.details.as_ref().unwrap().trailer_focus);
        m.trailer_press(t);
        assert!(m.play.is_none());
    }

    /// DEF-LEASE-SVC-GUARD: a trailer of another service than OMNIPLAY_PLAY_ONLY is refused (no
    /// `trailer start`, no play request); the leased service plays it.
    #[test]
    fn play_only_guard() {
        let f = fake();
        let t = Instant::now();
        for (only, plays) in [(None, true), (Some("netflix"), true), (Some("disney"), false), (Some("x"), false)] {
            let mut m = Model::new(&[ServiceId::Netflix], t);
            m.play_only = only.map(String::from);
            settle(&mut m, &f, t);
            open(&mut m, &f, "89405", t);
            m.logs.clear();
            m.trailer_press_at(2, t);
            if plays {
                assert_eq!(m.play.take().map(|p| p.trailer), Some(true), "{only:?}");
                assert!(m.logs.iter().any(|l| l.ends_with("play request trailer title=89405 index=2")), "{:?}", m.logs);
                continue;
            }
            let o = only.unwrap();
            assert_eq!(m.play, None, "{only:?}");
            assert_eq!(m.logs, [format!("[play] refused service=netflix only={o}")]);
            assert!(m.notice.is_some());
            assert_eq!(m.details.as_ref().unwrap().trailer_at, 0, "the current item stays");
        }
    }

    /// UX-TRAILER-LIST acceptance 1 on the model: the show with 4 trailers has 4 items in the
    /// data order; a press on the 3rd plays the 3rd (`index=2`, its id), back puts the focus on
    /// the 3rd. `Tab` visits every item, `←` `→` move between them (the ends stay). The list
    /// stays after a play, with no second `DetailModal`.
    #[test]
    fn list_of_four() {
        let f = fake();
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t);
        settle(&mut m, &f, t);
        open(&mut m, &f, "89405", t);
        let ids = |m: &Model| m.details.as_ref().unwrap().trailers.iter().map(|x| x.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&m), ["90089451", "90089452", "90089453", "90089454"]);
        {
            let d = m.details.as_ref().unwrap();
            assert_eq!((d.trailers[0].title.as_deref(), d.trailers[0].image.is_none()), (None, true), "the promoVideo item: id only");
            assert_eq!((d.trailers[1].title.as_deref(), d.trailers[1].runtime_s), (Some("第 1 季預告"), Some(108)));
            assert!(d.trailers[3].image.is_none() && d.trailers[2].image.is_some());
        }
        // A click on the 3rd.
        m.trailer_press_at(2, t);
        let req = m.play.take().unwrap();
        assert_eq!((req.id.id.as_str(), req.title.id.as_str(), req.trailer), ("90089453", "89405", true));
        assert_eq!(f.trailer_content(&req.id.id), Some("clear"));
        assert!(m.logs.iter().any(|l| l.ends_with("play request trailer title=89405 index=2")), "{:?}", m.logs);
        assert!(!m.logs.iter().any(|l| l.contains("90089453")), "no trailer id in the model log");
        m.trailer_end("eof");
        m.trailer_back(t);
        let d = m.details.as_ref().unwrap();
        assert_eq!((d.trailer_focus, d.trailer_at), (true, 2), "the focus on the 3rd item");
        assert_eq!(m.trailer_id(), Some("90089453"));
        // The end of the play reads the details again: the list stays, no DetailModal.
        m.after_play(t);
        let mut ran = Vec::new();
        while !m.out.is_empty() {
            for (job, pgen) in std::mem::take(&mut m.out) {
                let reply = run_job(&f, &job);
                ran.push(format!("{job:?}"));
                m.apply(Done { job, pgen, reply }, t);
            }
        }
        assert!(!ran.iter().any(|j| j.starts_with("Similars")), "no second DetailModal: {ran:?}");
        assert_eq!(ids(&m).len(), 4);
        // `←` `→` on the items; the ends stay.
        m.details.as_mut().unwrap().trailer_focus = true;
        for (next, want) in [(true, 3), (true, 3), (false, 2), (false, 1), (false, 0), (false, 0)] {
            m.trailer_step(next, t);
            assert_eq!(m.details.as_ref().unwrap().trailer_at, want);
        }
        // `Tab` from play: each item, then play (no my list).
        m.details.as_mut().unwrap().trailer_focus = false;
        let mut seen = Vec::new();
        for _ in 0..5 {
            m.details_tab_trailer(t);
            let d = m.details.as_ref().unwrap();
            seen.push(if d.trailer_focus { d.trailer_at as i32 } else { -1 });
        }
        assert_eq!(seen, [0, 1, 2, 3, -1]);
        // Enter on the 2nd plays the 2nd (encrypted).
        m.details_tab_trailer(t);
        m.details_tab_trailer(t);
        m.enter(t);
        let req = m.play.take().unwrap();
        assert_eq!(req.id.id, "90089452");
        assert_eq!(f.trailer_content(&req.id.id), Some("encrypted"));
    }

    /// UX-TRAILER-LIST acceptance 2: one trailer (`trailer`, no list) is the one id item of
    /// UX-TRAILER-BTN; none: no item.
    #[test]
    fn one_and_none() {
        let f = fake();
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t);
        settle(&mut m, &f, t);
        open(&mut m, &f, "89401", t);
        assert_eq!(m.details.as_ref().unwrap().trailers, [crate::catalog::Trailer::id_only("90089401".into())]);
        m.back(t);
        open(&mut m, &f, "89403", t);
        assert!(m.details.as_ref().unwrap().trailers.is_empty());
    }

    /// (6), (7) on the request: the trailer plays with no progress data (start 0, no episode
    /// list, no intro), as its own key.
    #[test]
    fn trailer_request_has_no_episodes() {
        let f = fake();
        let t = Instant::now();
        let mut m = Model::new(&[ServiceId::Netflix], t);
        settle(&mut m, &f, t);
        open(&mut m, &f, "89404", t);
        m.trailer_press(t);
        let req = m.play.take().unwrap();
        assert_eq!(m.play_title(&req).start_s, 0);
        assert!(m.play_episodes(&req, 0).is_none(), "no episode list, no next episode");
        assert!(m.play_intro(&req).is_none(), "no skip button");
    }

    #[test]
    fn end_reasons() {
        assert_eq!(end_reason("ended"), "eof");
        assert_eq!(end_reason("Esc"), "back");
        assert_eq!(end_reason("button"), "back");
        assert_eq!(end_reason("Q"), "quit");
        assert_eq!(end_reason(ui::QUIT), "quit");
        assert_eq!(end_reason("error"), "error");
    }

    /// The `[browse]` play lines of a trailer have no trailer id (REQ-UX-072).
    #[test]
    fn play_lines_have_no_trailer_id() {
        let k = |id: &str| TitleKey::new(ServiceId::Netflix, id.to_string());
        let mut req = crate::browse::PlayReq { id: k("90089401"), title: k("89401"), trailer: true };
        assert_eq!(req.log_id(), "trailer");
        req.trailer = false;
        assert_eq!(req.log_id(), "90089401");
    }
}
