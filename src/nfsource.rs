//! Netflix stream source: parse the MSL manifest into playable stream references (G7-NET).
//!
//! Field sources (read only, no code copied):
//! - `msl.md` = `docs/player/msl.md` (section 8.3, manifest layout).
//! - `converter.py` = plugin.video.netflix `resources/lib/services/nfsession/msl/converter.py`
//!   at commit 7accc24cfbf2bf798c037996119e08e6334d64cb (same commit as `msl.md`).
//!
//! Stream URLs stay inside these structs. Error messages name the field, never the URL.
//! No `Debug` derive on purpose: a `{:?}` would print the URLs.

use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;

/// One downloadable (fMP4 file on the CDN).
#[derive(Clone, PartialEq)]
pub struct NfStream {
    /// `urls[0].url`: first CDN in priority order (`msl.md:626`, `converter.py:262`, `:322`).
    pub url: String,
    /// `content_profile` (`msl.md:621`, `converter.py:257`, `:308`).
    pub profile: String,
    /// `bitrate`, kbps (`msl.md:623`; the add-on multiplies by 1024 in `converter.py:256`, `:315`).
    pub bitrate_kbps: u32,
    /// `sidx.offset`, `sidx.size`: byte offset and byte size of the sidx box
    /// (`msl.md:627`, `converter.py:129-146`). Same layout as `seek_index::load(sidx_range)`.
    /// `None` when the manifest has no `sidx` object.
    pub sidx: Option<(u64, u32)>,
}

#[derive(Clone, PartialEq)]
pub struct NfVideo {
    pub stream: NfStream,
    /// `res_w`, `res_h` (`msl.md:622`, `converter.py:254-255`).
    pub width: u32,
    pub height: u32,
    /// `framerate_value`, `framerate_scale` (`msl.md:624`, `converter.py:259-260`).
    /// Missing fields give 24000/1001 (the default `netflix::pick_streams` used before G7-NET).
    pub fps: (u32, u32),
}

#[derive(Clone, PartialEq)]
pub struct NfAudio {
    /// `audio_tracks[].language` (`msl.md:629`, `converter.py:289`).
    pub lang: String,
    /// `audio_tracks[].languageDescription` when present, else `lang`.
    /// [Not verified] the field is not in `msl.md` or the add-on source.
    pub name: String,
    pub stream: NfStream,
}

#[derive(Clone, PartialEq)]
pub struct NfText {
    /// `timedtexttracks[].language` (`msl.md:631`, `converter.py:340`).
    pub lang: String,
    /// `timedtexttracks[].languageDescription` when present, else `lang` (not verified, see `NfAudio::name`).
    pub name: String,
    /// `ttDownloadables["webvtt-lssdh-ios8"].urls[0].url` (`msl.md:631`, `converter.py:328-332`, `:357-359`).
    pub url: String,
    /// `isForcedNarrative` (`msl.md:631`, `converter.py:334`).
    pub forced: bool,
}

#[derive(Clone, PartialEq)]
pub struct NfTitle {
    /// `movieId` (`msl.md:594`, `converter.py:71`).
    pub movie_id: u64,
    /// `duration`, milliseconds (`msl.md:595`, `converter.py:70`).
    pub duration_ms: u64,
    pub video: NfVideo,
    /// One entry per non-ASSISTIVE audio track that has a `heaac*` stream.
    pub audio: Vec<NfAudio>,
    /// Index in `audio` of the `isNative` track, else 0.
    pub default_audio: usize,
    /// Non-`isNoneTrack` text tracks that have a `webvtt-lssdh-ios8` downloadable.
    pub texts: Vec<NfText>,
}

/// Subtitle profile requested in `msl::Msl::manifest` (`msl.md:565`).
const WEBVTT: &str = "webvtt-lssdh-ios8";

fn opt<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    v.get(k).filter(|x| !x.is_null())
}

fn req<'a>(v: &'a Value, k: &str, at: &str) -> Result<&'a Value> {
    opt(v, k).ok_or_else(|| anyhow!("{at}: {k} missing"))
}

fn as_u64(v: &Value, k: &str, at: &str) -> Result<u64> {
    v.as_u64().ok_or_else(|| anyhow!("{at}: {k} is not an unsigned integer"))
}

fn req_u64(v: &Value, k: &str, at: &str) -> Result<u64> {
    as_u64(req(v, k, at)?, k, at)
}

fn req_u32(v: &Value, k: &str, at: &str) -> Result<u32> {
    u32::try_from(req_u64(v, k, at)?).map_err(|_| anyhow!("{at}: {k} out of range"))
}

fn opt_u32(v: &Value, k: &str, at: &str) -> Result<Option<u32>> {
    opt(v, k)
        .map(|x| as_u64(x, k, at).and_then(|n| u32::try_from(n).map_err(|_| anyhow!("{at}: {k} out of range"))))
        .transpose()
}

fn opt_bool(v: &Value, k: &str, at: &str) -> Result<Option<bool>> {
    opt(v, k).map(|x| x.as_bool().ok_or_else(|| anyhow!("{at}: {k} is not a boolean"))).transpose()
}

fn opt_str<'a>(v: &'a Value, k: &str, at: &str) -> Result<Option<&'a str>> {
    opt(v, k).map(|x| x.as_str().ok_or_else(|| anyhow!("{at}: {k} is not a string"))).transpose()
}

fn req_str<'a>(v: &'a Value, k: &str, at: &str) -> Result<&'a str> {
    opt_str(v, k, at)?.ok_or_else(|| anyhow!("{at}: {k} missing"))
}

fn req_arr<'a>(v: &'a Value, k: &str, at: &str) -> Result<&'a [Value]> {
    req(v, k, at)?.as_array().map(Vec::as_slice).ok_or_else(|| anyhow!("{at}: {k} is not an array"))
}

/// `urls[0].url`; an empty `urls` array is an error.
fn first_url(v: &Value, at: &str) -> Result<String> {
    let urls = req_arr(v, "urls", at)?;
    let u = urls.first().ok_or_else(|| anyhow!("{at}: urls is empty"))?;
    Ok(req_str(u, "url", &format!("{at}.urls[0]"))?.to_string())
}

fn stream(s: &Value, at: &str) -> Result<NfStream> {
    let sidx = match opt(s, "sidx") {
        None => None,
        Some(x) => {
            let at = format!("{at}.sidx");
            Some((req_u64(x, "offset", &at)?, req_u32(x, "size", &at)?))
        }
    };
    Ok(NfStream {
        url: first_url(s, at)?,
        profile: req_str(s, "content_profile", at)?.to_string(),
        bitrate_kbps: req_u32(s, "bitrate", at)?,
        sidx,
    })
}

/// Same choice as `netflix::pick_streams` before G7-NET: `video_tracks[0]`, streams whose
/// `isDrm` equals the track's `hasDrmStreams` (`converter.py:85`, `:203-205`; a missing
/// `hasDrmStreams` counts as true, a missing `isDrm` as equal), `content_profile` containing
/// `h264`, `res_h <= max_height`, then the highest `(res_h, bitrate)` (last one on ties).
fn video(m: &Value, max_height: Option<u32>) -> Result<NfVideo> {
    let tracks = req_arr(m, "video_tracks", "manifest")?;
    let vt = tracks.first().ok_or_else(|| anyhow!("manifest: video_tracks is empty"))?;
    let drm = opt_bool(vt, "hasDrmStreams", "video_tracks[0]")?.unwrap_or(true);
    let mut best: Option<(u32, u32, usize)> = None;
    let streams = req_arr(vt, "streams", "video_tracks[0]")?;
    for (i, s) in streams.iter().enumerate() {
        let at = format!("video stream {i}");
        if opt_bool(s, "isDrm", &at)?.unwrap_or(drm) != drm || !req_str(s, "content_profile", &at)?.contains("h264") {
            continue;
        }
        let (h, b) = (req_u32(s, "res_h", &at)?, req_u32(s, "bitrate", &at)?);
        if max_height.is_some_and(|max| h > max) {
            continue;
        }
        if best.is_none_or(|(bh, bb, _)| (h, b) >= (bh, bb)) {
            best = Some((h, b, i));
        }
    }
    let (_, _, i) = best.ok_or_else(|| anyhow!("no H.264 video stream"))?;
    let (s, at) = (&streams[i], format!("video stream {i}"));
    Ok(NfVideo {
        stream: stream(s, &at)?,
        width: req_u32(s, "res_w", &at)?,
        height: req_u32(s, "res_h", &at)?,
        fps: (
            opt_u32(s, "framerate_value", &at)?.unwrap_or(24000),
            opt_u32(s, "framerate_scale", &at)?.unwrap_or(1001),
        ),
    })
}

/// Every audio track except `trackType == "ASSISTIVE"` (`msl.md:629`, `converter.py:281`):
/// its highest-bitrate `heaac*` stream (last one on ties). Tracks without one are skipped.
fn audio(m: &Value) -> Result<(Vec<NfAudio>, usize)> {
    let mut out = Vec::new();
    let mut native = None;
    for (ti, t) in req_arr(m, "audio_tracks", "manifest")?.iter().enumerate() {
        let at = format!("audio track {ti}");
        if opt_str(t, "trackType", &at)? == Some("ASSISTIVE") {
            continue;
        }
        let mut best: Option<(u32, &Value)> = None;
        for (si, s) in req_arr(t, "streams", &at)?.iter().enumerate() {
            let sat = format!("{at} stream {si}");
            if !req_str(s, "content_profile", &sat)?.starts_with("heaac") {
                continue;
            }
            let b = req_u32(s, "bitrate", &sat)?;
            if best.is_none_or(|(bb, _)| b >= bb) {
                best = Some((b, s));
            }
        }
        let Some((_, s)) = best else { continue };
        let lang = req_str(t, "language", &at)?.to_string();
        let name = opt_str(t, "languageDescription", &at)?.map_or_else(|| lang.clone(), str::to_string);
        // `isNative` (`msl.md:629`, `converter.py:282`, `:393-395`).
        if native.is_none() && opt_bool(t, "isNative", &at)? == Some(true) {
            native = Some(out.len());
        }
        out.push(NfAudio { lang, name, stream: stream(s, &format!("{at} heaac stream"))? });
    }
    if out.is_empty() {
        bail!("no usable audio track (heaac, not ASSISTIVE)");
    }
    Ok((out, native.unwrap_or(0)))
}

/// `timedtexttracks` (optional): skip `isNoneTrack` (`msl.md:631`, `converter.py:104-106`)
/// and tracks without a `webvtt-lssdh-ios8` downloadable.
fn texts(m: &Value) -> Result<Vec<NfText>> {
    let Some(tracks) = opt(m, "timedtexttracks") else { return Ok(Vec::new()) };
    let tracks = tracks.as_array().ok_or_else(|| anyhow!("manifest: timedtexttracks is not an array"))?;
    let mut out = Vec::new();
    for (i, t) in tracks.iter().enumerate() {
        let at = format!("text track {i}");
        if opt_bool(t, "isNoneTrack", &at)? == Some(true) {
            continue;
        }
        let Some(d) = opt(t, "ttDownloadables").and_then(|d| opt(d, WEBVTT)) else { continue };
        let lang = req_str(t, "language", &at)?.to_string();
        let name = opt_str(t, "languageDescription", &at)?.map_or_else(|| lang.clone(), str::to_string);
        out.push(NfText {
            url: first_url(d, &format!("{at}.{WEBVTT}"))?,
            forced: opt_bool(t, "isForcedNarrative", &at)?.unwrap_or(false),
            lang,
            name,
        });
    }
    Ok(out)
}

/// Parse a licensed manifest (the `result` of `msl::Msl::manifest`).
/// Missing or mistyped fields give an error, never a panic.
pub fn from_manifest(m: &Value, max_height: Option<u32>) -> Result<NfTitle> {
    if !m.is_object() {
        bail!("manifest is not an object");
    }
    let video = video(m, max_height).context("manifest video")?;
    let (audio, default_audio) = audio(m).context("manifest audio")?;
    Ok(NfTitle {
        movie_id: req_u64(m, "movieId", "manifest")?,
        duration_ms: req_u64(m, "duration", "manifest")?,
        video,
        audio,
        default_audio,
        texts: texts(m).context("manifest subtitles")?,
    })
}

/// Fake manifests for tests (made-up ids, `example.invalid` URLs).
#[cfg(test)]
pub(crate) mod fake {
    use serde_json::{json, Value};

    pub fn manifest() -> Value {
        let u = |n: &str| json!([{"url": format!("https://example.invalid/{n}")}, {"url": format!("https://example.invalid/b/{n}")}]);
        json!({
            "movieId": 90000001u64,
            "duration": 5_400_000u64,
            "links": {"license": {"href": "/license"}},
            "video_tracks": [{
                "hasDrmStreams": true,
                "streams": [
                    {"content_profile": "playready-h264mpl30-dash", "res_w": 960, "res_h": 540, "bitrate": 1000,
                     "framerate_value": 24000, "framerate_scale": 1001, "isDrm": true, "urls": u("v540"),
                     "sidx": {"offset": 1200, "size": 3400}},
                    {"content_profile": "playready-h264mpl31-dash", "res_w": 1280, "res_h": 720, "bitrate": 2500,
                     "framerate_value": 24000, "framerate_scale": 1001, "isDrm": true, "urls": u("v720"),
                     "sidx": {"offset": 1300, "size": 5600}},
                    {"content_profile": "playready-h264hpl40-dash", "res_w": 1920, "res_h": 1080, "bitrate": 4500,
                     "framerate_value": 25, "framerate_scale": 1, "isDrm": true, "urls": u("v1080")},
                    {"content_profile": "vp9-profile0-L40-dash-cenc", "res_w": 3840, "res_h": 2160, "bitrate": 9000,
                     "isDrm": true, "urls": u("vp9")},
                    {"content_profile": "playready-h264hpl40-dash", "res_w": 1920, "res_h": 1440, "bitrate": 9000,
                     "isDrm": false, "urls": u("clear")}
                ]
            }],
            "audio_tracks": [
                {"language": "en", "languageDescription": "English (Audio Description)", "trackType": "ASSISTIVE", "isNative": true,
                 "streams": [{"content_profile": "heaac-2-dash", "bitrate": 96, "urls": u("a-ad")}]},
                {"language": "ja", "trackType": "PRIMARY", "isNative": false,
                 "streams": [{"content_profile": "ddplus-5.1-dash", "bitrate": 640, "urls": u("a-ja")}]},
                {"language": "fr", "languageDescription": "French", "trackType": "PRIMARY", "isNative": false,
                 "streams": [{"content_profile": "heaac-2-dash", "bitrate": 96, "urls": u("a-fr")}]},
                {"language": "en", "languageDescription": "English [Original]", "trackType": "PRIMARY", "isNative": true,
                 "streams": [
                    {"content_profile": "heaac-2-dash", "bitrate": 64, "urls": u("a-en64")},
                    {"content_profile": "heaac-2hq-dash", "bitrate": 128, "urls": u("a-en128"), "sidx": {"offset": 800, "size": 2000}},
                    {"content_profile": "ddplus-2.0-dash", "bitrate": 256, "urls": u("a-endd")}
                 ]}
            ],
            "timedtexttracks": [
                {"isNoneTrack": true, "language": "", "isForcedNarrative": false, "ttDownloadables": {}},
                {"isNoneTrack": false, "language": "zh-Hant", "languageDescription": "Chinese (Traditional)", "isForcedNarrative": false,
                 "ttDownloadables": {"webvtt-lssdh-ios8": {"urls": u("t-zh")}}},
                {"isNoneTrack": false, "language": "zh-Hant", "isForcedNarrative": true,
                 "ttDownloadables": {"webvtt-lssdh-ios8": {"urls": u("t-zh-forced")}}},
                {"isNoneTrack": false, "language": "de", "isForcedNarrative": false,
                 "ttDownloadables": {"dfxp-ls-sdh": {"urls": u("t-de-dfxp")}}}
            ]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::fake::manifest;
    use super::*;
    use serde_json::json;

    fn err(m: &Value) -> String {
        match from_manifest(m, None) {
            Ok(_) => panic!("expected an error"),
            Err(e) => format!("{e:#}"),
        }
    }

    #[test]
    fn picks_highest_h264_matching_drm() {
        let t = from_manifest(&manifest(), None).unwrap();
        assert_eq!(t.movie_id, 90000001);
        assert_eq!(t.duration_ms, 5_400_000);
        assert_eq!((t.video.width, t.video.height, t.video.fps), (1920, 1080, (25, 1)));
        assert_eq!(t.video.stream.url, "https://example.invalid/v1080");
        assert_eq!(t.video.stream.profile, "playready-h264hpl40-dash");
        assert_eq!(t.video.stream.bitrate_kbps, 4500);
        assert_eq!(t.video.stream.sidx, None);
    }

    #[test]
    fn max_height_720() {
        let t = from_manifest(&manifest(), Some(720)).unwrap();
        assert_eq!((t.video.width, t.video.height, t.video.fps), (1280, 720, (24000, 1001)));
        assert_eq!(t.video.stream.url, "https://example.invalid/v720");
        assert_eq!(t.video.stream.sidx, Some((1300, 5600)));
    }

    #[test]
    fn audio_tracks_and_default() {
        let t = from_manifest(&manifest(), None).unwrap();
        // ASSISTIVE excluded, ja (no heaac) skipped: fr, en remain.
        let langs: Vec<_> = t.audio.iter().map(|a| (a.lang.as_str(), a.name.as_str())).collect();
        assert_eq!(langs, [("fr", "French"), ("en", "English [Original]")]);
        assert_eq!(t.default_audio, 1);
        let en = &t.audio[1].stream;
        assert_eq!((en.url.as_str(), en.profile.as_str(), en.bitrate_kbps), ("https://example.invalid/a-en128", "heaac-2hq-dash", 128));
        assert_eq!(en.sidx, Some((800, 2000)));
        assert_eq!(t.audio[0].stream.sidx, None);
    }

    #[test]
    fn default_audio_without_native_is_first() {
        let mut m = manifest();
        m["audio_tracks"][3]["isNative"] = json!(false);
        assert_eq!(from_manifest(&m, None).unwrap().default_audio, 0);
    }

    #[test]
    fn subtitles() {
        let t = from_manifest(&manifest(), None).unwrap();
        let s: Vec<_> = t.texts.iter().map(|x| (x.lang.as_str(), x.name.as_str(), x.url.as_str(), x.forced)).collect();
        assert_eq!(
            s,
            [
                ("zh-Hant", "Chinese (Traditional)", "https://example.invalid/t-zh", false),
                ("zh-Hant", "zh-Hant", "https://example.invalid/t-zh-forced", true),
            ]
        );
        let mut m = manifest();
        m.as_object_mut().unwrap().remove("timedtexttracks");
        assert!(from_manifest(&m, None).unwrap().texts.is_empty());
    }

    #[test]
    fn error_no_video_tracks() {
        let mut m = manifest();
        m.as_object_mut().unwrap().remove("video_tracks");
        assert!(err(&m).contains("video_tracks missing"), "{}", err(&m));
        m["video_tracks"] = json!([]);
        assert!(err(&m).contains("video_tracks is empty"));
    }

    #[test]
    fn error_no_h264() {
        let mut m = manifest();
        for s in m["video_tracks"][0]["streams"].as_array_mut().unwrap() {
            s["content_profile"] = json!("vp9-profile0-L31-dash-cenc");
        }
        assert!(err(&m).contains("no H.264 video stream"));
    }

    #[test]
    fn error_no_usable_audio() {
        let mut m = manifest();
        m["audio_tracks"] = json!([m["audio_tracks"][0].clone(), m["audio_tracks"][1].clone()]);
        assert!(err(&m).contains("no usable audio track"));
    }

    #[test]
    fn error_empty_urls() {
        let mut m = manifest();
        m["video_tracks"][0]["streams"][2]["urls"] = json!([]);
        let e = err(&m);
        assert!(e.contains("video stream 2: urls is empty"), "{e}");
        let mut m = manifest();
        m["audio_tracks"][3]["streams"][1]["urls"] = json!([]);
        assert!(err(&m).contains("urls is empty"));
        let mut m = manifest();
        m["timedtexttracks"][1]["ttDownloadables"]["webvtt-lssdh-ios8"]["urls"] = json!([]);
        assert!(err(&m).contains("urls is empty"));
    }

    #[test]
    fn error_number_as_string() {
        for (path, k) in [
            (&["video_tracks", "0", "streams", "2"][..], "res_h"),
            (&["video_tracks", "0", "streams", "2"][..], "bitrate"),
            (&["video_tracks", "0", "streams", "2"][..], "framerate_value"),
            (&["audio_tracks", "3", "streams", "1"][..], "bitrate"),
            (&[][..], "movieId"),
            (&[][..], "duration"),
        ] {
            let mut m = manifest();
            let mut v = &mut m;
            for p in path {
                v = match p.parse::<usize>() {
                    Ok(i) => &mut v[i],
                    Err(_) => &mut v[*p],
                };
            }
            v[k] = json!("123");
            let e = err(&m);
            assert!(e.contains(&format!("{k} is not an unsigned integer")), "{k}: {e}");
            assert!(!e.contains("example.invalid"), "url leaked: {e}");
        }
        let mut m = manifest();
        m["video_tracks"][0]["streams"][2]["sidx"] = json!({"offset": "1300", "size": 10});
        assert!(err(&m).contains("sidx: offset is not an unsigned integer"));
    }

    #[test]
    fn error_not_object() {
        assert!(from_manifest(&json!([]), None).is_err());
        assert!(from_manifest(&json!(null), None).is_err());
    }
}
