//! Public Widevine test content (Shaka "Sintel") and its no-auth license proxy.
//! Use this for every GUI milestone test. Do not use Netflix content in tests.

use crate::cdm::Cdm;
use crate::nfsource::{AudioSource, LicenseProvider, Source, Track};
use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use regex::Regex;
use std::io::Read;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

pub const BASE: &str = "https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/";
pub const VIDEO_1080P: &str = "https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/v-1080p-4500k-libx264.mp4";
/// Sintel 480p, same keys as the other Sintel files: the first video fragment after a seek
/// (G6-SEEK-FIX2 plan A, lead decision 64). See `video_alternates`.
pub const VIDEO_480P: &str = "https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/v-0480p-1000k-libx264.mp4";
pub const AUDIO_EN: &str = "https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/a-eng-0128k-aac.mp4";
pub const DASH_MPD: &str = "https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/dash.mpd";
pub const PSSH: &str = "AAAAp3Bzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAAIcSEFF0U4YtQlb9i61PWEIgBNcSEPCTfpp3yFXwptQ4ZMXZ82USEE1LDKJawVjwucGYPFF+4rUSEJAqBRprNlaurBkm/A9dkjISECZHD0KW1F0Eqbq7RC4WmAAaDXdpZGV2aW5lX3Rlc3QiFnNoYWthX2NlYzViZmY1ZGM0MGRkYzlI49yVmwY=";
pub const LICENSE_URL: &str = "https://cwip-shaka-proxy.appspot.com/no_auth";

/// HTTP agent with 10 s connect and read timeouts, so a stalled network cannot block a
/// thread (and the join after the window closes) forever.
pub fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(10)).timeout_read(Duration::from_secs(10)).build()
}

/// Request and install the Sintel license on a freshly loaded CDM.
pub fn license(c: &mut Cdm) -> Result<()> {
    license_for(c, &B64.decode(PSSH)?)
}

/// Request and install a license for the Widevine PSSH box `pssh` from the no-auth proxy.
pub fn license_for(c: &mut Cdm, pssh: &[u8]) -> Result<()> {
    license_with_proxy(c, pssh, LICENSE_URL, None).map(|_| ())
}

/// Byte counts of one `license_with_proxy` exchange (no content).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exchange {
    /// Service certificate, when the CDM asked for one (privacy mode).
    pub cert: Option<usize>,
    pub challenge: usize,
    pub license: usize,
}

/// Request and install a license for `pssh` from the test license server `url`
/// (DEF-CDM-PRIVACY, lead decision 77). `header`: one extra request header, for example a
/// test token; never logged. CDM privacy mode: when the first message is the service
/// certificate request, it goes to the same server, the certificate is installed, and a new
/// session asks for the license. Error when the CDM reports no usable key after `update`.
pub fn license_with_proxy(c: &mut Cdm, pssh: &[u8], url: &str, header: Option<(&str, &str)>) -> Result<Exchange> {
    let mut ch = c.license_challenge(pssh)?;
    let mut cert = None;
    if ch == SERVICE_CERT_REQUEST {
        let resp = post(url, header, &ch)?;
        let signed = service_certificate(&resp)?;
        eprintln!("[testcontent] service certificate {} bytes (CDM privacy mode)", signed.len());
        c.set_server_certificate(signed)?;
        cert = Some(signed.len());
        ch = c.license_challenge(pssh)?;
    }
    let lic = post(url, header, &ch)?;
    c.update(&lic)?;
    usable(&c.keys(), lic.len())?;
    Ok(Exchange { cert, challenge: ch.len(), license: lic.len() })
}

/// Error when no key in `keys` is usable. `n`: license length, for the message.
fn usable(keys: &[(Vec<u8>, u32)], n: usize) -> Result<()> {
    if keys.iter().any(|(_, st)| *st == crate::cdm::KEY_USABLE) {
        return Ok(());
    }
    anyhow::bail!("license has no usable key ({n} bytes, {} keys)", keys.len())
}

/// POST one CDM message to a test license server; the response body.
/// Errors: the status or the transport error kind only (no URL, no header).
fn post(url: &str, header: Option<(&str, &str)>, msg: &[u8]) -> Result<Vec<u8>> {
    let mut req = agent().post(url).set("Content-Type", "application/octet-stream");
    if let Some((k, v)) = header {
        req = req.set(k, v);
    }
    let resp = req.send_bytes(msg).map_err(crate::seek_index::http_error)?;
    let mut body = Vec::new();
    resp.into_reader().read_to_end(&mut body).map_err(|e| anyhow::anyhow!("{}", crate::seek_index::read_error(&e)))?;
    Ok(body)
}

/// Shaka "Angel One" (60 s, 5 audio languages): for the audio track switch test (G6-SEEK).
/// Single files with a sidx (SegmentBase indexRange), like Sintel.
pub const ANGEL_BASE: &str = "https://storage.googleapis.com/shaka-demo-assets/angel-one-widevine/";
pub const ANGEL_MPD: &str = "https://storage.googleapis.com/shaka-demo-assets/angel-one-widevine/dash.mpd";

/// Public HLS test content (D1-HLS, lead decision 60): the master playlist and the license
/// server. `token`: a public test token sent as the `X-AxDRM-Message` header (never logged).
pub struct HlsTest {
    pub name: &'static str,
    pub master: &'static str,
    pub license: &'static str,
    pub token: Option<&'static str>,
}

/// Shaka "Angel One" in HLS: `SAMPLE-AES-CTR` (`cenc`), 2 clear lead segments, then
/// `EXT-X-DISCONTINUITY`; 6 audio playlists, 4 WebVTT subtitle playlists. Widevine's public
/// test license server (no token).
pub const HLS_CENC: HlsTest = HlsTest {
    name: "angel-hls",
    master: "https://storage.googleapis.com/shaka-demo-assets/angel-one-widevine-hls/hls.m3u8",
    license: "https://proxy.uat.widevine.com/proxy",
    token: None,
};

/// Axinom "Multi-DRM (CBCS), multi-key" in HLS: `SAMPLE-AES` with Widevine (`cbcs`),
/// `EXT-X-BYTERANGE`. Its license server needs the public test token from shaka-player
/// `demo/common/assets.js` (commit 052bd0cd8c43, `setExtraConfig` of this asset).
pub const HLS_CBCS: HlsTest = HlsTest {
    name: "axinom-cbcs",
    master: "https://media.axprod.net/TestVectors/MultiKey/Cmaf_h264_1080p_cbcs/manifest.m3u8",
    license: "https://drm-widevine-licensing.axprod.net/AcquireLicense",
    token: Some(AXINOM_TOKEN),
};

/// Axinom's public test token (a JWT). Do not log it.
const AXINOM_TOKEN: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.ewogICJ2ZXJzaW9uIjogMSwKICAiY29tX2tleV9pZCI6ICI2OWU1NDA4OC1lOWUwLTQ1MzAtOGMxYS0xZWI2ZGNkMGQxNGUiLAogICJtZXNzYWdlIjogewogICAgInR5cGUiOiAiZW50aXRsZW1lbnRfbWVzc2FnZSIsCiAgICAidmVyc2lvbiI6IDIsCiAgICAibGljZW5zZSI6IHsKICAgICAgImFsbG93X3BlcnNpc3RlbmNlIjogdHJ1ZQogICAgfSwKICAgICJjb250ZW50X2tleXNfc291cmNlIjogewogICAgICAiaW5saW5lIjogWwogICAgICAgIHsKICAgICAgICAgICJpZCI6ICJiNTRlYzkxNC0xOTJkLTRlYTEtYWMxOS1mNDI5ZWI0OTgyNjgiLAogICAgICAgICAgImVuY3J5cHRlZF9rZXkiOiAiR1ZERnJZUU9Bb1kzZmpxVVVtamswQT09IiwKICAgICAgICAgICJ1c2FnZV9wb2xpY3kiOiAiUG9saWN5IEEiCiAgICAgICAgfSwKICAgICAgICB7CiAgICAgICAgICAiaWQiOiAiYzgzYzRlYTgtMGYyYS00NTIzLTg1MWMtZmJlY2NkYzBmMjAyIiwKICAgICAgICAgICJlbmNyeXB0ZWRfa2V5IjogIlRKZGZsWmJLYmZXQXl5K1dta21UUEE9PSIsCiAgICAgICAgICAidXNhZ2VfcG9saWN5IjogIlBvbGljeSBBIgogICAgICAgIH0sCiAgICAgICAgewogICAgICAgICAgImlkIjogImM4NjhjNzAyLWM3MWItNDA2NC1hZTJiLWMyNGY3Y2MxMDc5MiIsCiAgICAgICAgICAiZW5jcnlwdGVkX2tleSI6ICJ4QXJpUkpOcUFTdXp6RExDRzNXSjdnPT0iLAogICAgICAgICAgInVzYWdlX3BvbGljeSI6ICJQb2xpY3kgQSIKICAgICAgICB9CiAgICAgIF0KICAgIH0sCiAgICAiY29udGVudF9rZXlfdXNhZ2VfcG9saWNpZXMiOiBbCiAgICAgIHsKICAgICAgICAibmFtZSI6ICJQb2xpY3kgQSIsCiAgICAgICAgInBsYXlyZWFkeSI6IHsKICAgICAgICAgICJtaW5fZGV2aWNlX3NlY3VyaXR5X2xldmVsIjogMTUwLAogICAgICAgICAgInBsYXlfZW5hYmxlcnMiOiBbCiAgICAgICAgICAgICI3ODY2MjdEOC1DMkE2LTQ0QkUtOEY4OC0wOEFFMjU1QjAxQTciCiAgICAgICAgICBdCiAgICAgICAgfQogICAgICB9CiAgICBdCiAgfQp9.XC0YIbZpKGFc3IZROklP4LvISc6cZGpE9UL-XcpcqWg";

/// License of an `HlsTest`: the challenge goes only to its license server. The test servers
/// have no release request: `release` only logs.
pub struct HlsLicense(pub &'static HlsTest);

/// The CDM's service certificate request (Widevine `SignedMessage` type 4, no body).
const SERVICE_CERT_REQUEST: [u8; 2] = [0x08, 0x04];

/// The signed service certificate in a license server's answer to `SERVICE_CERT_REQUEST`:
/// field 2 of a Widevine `SignedMessage` of type 5 (`SERVICE_CERTIFICATE`).
fn service_certificate(resp: &[u8]) -> Result<&[u8]> {
    fn varint(b: &[u8], i: &mut usize) -> Option<u64> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let x = *b.get(*i)?;
            *i += 1;
            v |= u64::from(x & 0x7f) << shift;
            if x & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }
    let (mut i, mut kind, mut msg) = (0, None, None);
    while i < resp.len() {
        let bad = || anyhow::anyhow!("service certificate: not a Widevine SignedMessage");
        let tag = varint(resp, &mut i).ok_or_else(bad)?;
        match tag & 7 {
            0 => {
                let v = varint(resp, &mut i).ok_or_else(bad)?;
                if tag >> 3 == 1 {
                    kind = Some(v);
                }
            }
            2 => {
                let n = usize::try_from(varint(resp, &mut i).ok_or_else(bad)?)?;
                let end = i.checked_add(n).filter(|e| *e <= resp.len()).ok_or_else(bad)?;
                if tag >> 3 == 2 {
                    msg = Some(&resp[i..end]);
                }
                i = end;
            }
            _ => return Err(bad()),
        }
    }
    match (kind, msg) {
        (Some(5), Some(m)) if !m.is_empty() => Ok(m),
        _ => anyhow::bail!("service certificate: answer is not a SERVICE_CERTIFICATE message (type {kind:?})"),
    }
}

impl LicenseProvider for HlsLicense {
    fn license(&mut self, c: &mut Cdm, pssh: &[u8]) -> Result<()> {
        let t = self.0;
        let header = t.token.map(|tok| ("X-AxDRM-Message", tok));
        let x = license_with_proxy(c, pssh, t.license, header).context("無法取得測試內容的授權，已停止播放。請檢查網路後重新播放")?;
        eprintln!("[testcontent] {}: license {} bytes", t.name, x.license);
        Ok(())
    }
    fn release(&mut self) -> bool {
        eprintln!("[testcontent] {}: license end (test server: no release request)", self.0.name);
        true
    }
}

/// One audio language of a test title.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioTrack {
    pub lang: String,
    pub url: String,
}

/// A test title for the engine: one H.264 video file, AAC audio files, the Widevine PSSH.
#[derive(Debug, Clone, PartialEq)]
pub struct Content {
    pub name: String,
    pub video: String,
    /// Never empty.
    pub audio: Vec<AudioTrack>,
    pub pssh: Vec<u8>,
}

/// License of the test titles from the no-auth proxy (`license_for`), as an engine
/// `LicenseProvider`. The proxy has no release request: `release` only logs.
pub struct ProxyLicense;

impl LicenseProvider for ProxyLicense {
    fn license(&mut self, c: &mut Cdm, pssh: &[u8]) -> Result<()> {
        if let Some(n) = fake_e123(&FAKE_E123_SEEN, std::env::var("NFVIEW_FAKE_E123").ok().as_deref()) {
            eprintln!("[testcontent] license request {n}: fake E123 (NFVIEW_FAKE_E123), no request sent");
            anyhow::bail!(crate::netflix::E123_MESSAGE);
        }
        license_for(c, pssh).context("無法取得測試內容的授權，已停止播放。請檢查網路後重新播放")
    }
    fn release(&mut self) -> bool {
        eprintln!("[testcontent] license end (no-auth proxy: no release request)");
        true
    }
}

/// License requests of test content in this program (`fake_e123`).
static FAKE_E123_SEEN: AtomicU32 = AtomicU32::new(0);

/// G7-RETRY test injection: with `NFVIEW_FAKE_E123=<n>` (`limit`), the first n license requests
/// of test content in this program fail with the E123 message, without a request. Returns the
/// request number (from 1) when this one fails. Only `ProxyLicense` (Sintel, `--fake`) checks it:
/// Netflix titles (`NetflixLicense`) are not affected.
fn fake_e123(seen: &AtomicU32, limit: Option<&str>) -> Option<u32> {
    let limit: u32 = limit?.trim().parse().ok().filter(|n| *n > 0)?;
    let n = seen.fetch_add(1, Ordering::SeqCst) + 1;
    (n <= limit).then_some(n)
}

impl Content {
    /// Engine source: the URLs (sidx found by the engine), the PSSH, `ProxyLicense`.
    pub fn source(self) -> Source {
        let audio = self
            .audio
            .into_iter()
            .map(|t| AudioSource { name: t.lang.clone(), lang: t.lang, track: Track { url: t.url, sidx: None } })
            .collect();
        Source { name: self.name, video: Track { url: self.video, sidx: None }, audio, pssh: self.pssh, license: Box::new(ProxyLicense) }
    }
}

/// Other video files of the same title as the test video `video_url`, as (height, URL):
/// the engine picks the one for the first fragment after a seek (G6-SEEK-FIX2 plan A).
/// Empty for any other URL (Netflix titles, Angel One).
pub fn video_alternates(video_url: &str) -> Vec<(u32, String)> {
    if video_url == VIDEO_1080P { vec![(480, VIDEO_480P.into())] } else { Vec::new() }
}

/// Sintel 1080p and its English audio (no download needed).
pub fn sintel() -> Content {
    Content {
        name: "sintel".into(),
        video: VIDEO_1080P.into(),
        audio: vec![AudioTrack { lang: "en".into(), url: AUDIO_EN.into() }],
        pssh: B64.decode(PSSH).expect("PSSH constant is base64"),
    }
}

/// Download the Angel One manifest and list its video, audio tracks and PSSH.
pub fn angel() -> Result<Content> {
    parse_content("angel", ANGEL_BASE, &agent().get(ANGEL_MPD).call()?.into_string()?)
}

/// Content of a DASH manifest: the highest-bandwidth `video/mp4` H.264 representation; per
/// `contentType="audio"` AdaptationSet with a `lang`, its first `audio/mp4` representation
/// with 2 channels (else its first `audio/mp4` one), in manifest order; the first `cenc:pssh`
/// in a Widevine `ContentProtection` (an error when there is none: no fallback to an other
/// DRM system's PSSH). WebM representations are skipped (the engine reads fMP4 only).
pub fn parse_content(name: &str, base: &str, mpd: &str) -> Result<Content> {
    let set = Regex::new(r#"(?s)<AdaptationSet\b([^>]*)>(.*?)</AdaptationSet>"#).unwrap();
    let rep = Regex::new(r#"(?s)<Representation\b([^>]*)>(.*?)</Representation>"#).unwrap();
    let attr = |a: &str, k: &str| Regex::new(&format!(r#"\b{k}="([^"]*)""#)).unwrap().captures(a).map(|c| c[1].to_string());
    let base_url = Regex::new(r"<BaseURL>([^<]+)</BaseURL>").unwrap();
    // Lazy attributes: a self-closing element ends at its own `/>`.
    let cp = Regex::new(r#"(?s)<ContentProtection\b([^>]*?)(?:/>|>(.*?)</ContentProtection>)"#).unwrap();
    let pssh = Regex::new(r"<cenc:pssh>([^<]+)</cenc:pssh>").unwrap();
    let mut video: Option<(u64, String)> = None;
    let mut audio = Vec::new();
    for s in set.captures_iter(mpd) {
        let kind = attr(&s[1], "contentType").unwrap_or_default();
        let reps: Vec<(String, String)> = rep
            .captures_iter(&s[2])
            .filter(|r| attr(&r[1], "mimeType").is_some_and(|m| m == format!("{kind}/mp4")))
            .filter_map(|r| Some((r[0].to_string(), format!("{base}{}", base_url.captures(&r[2])?[1].trim()))))
            .collect();
        match kind.as_str() {
            "video" => {
                for (r, url) in &reps {
                    let bw = attr(r, "bandwidth").and_then(|b| b.parse().ok()).unwrap_or(0);
                    if attr(r, "codecs").is_some_and(|c| c.starts_with("avc1")) && video.as_ref().is_none_or(|(b, _)| bw > *b) {
                        video = Some((bw, url.clone()));
                    }
                }
            }
            "audio" => {
                let Some(lang) = attr(&s[1], "lang") else { continue };
                let stereo = reps.iter().find(|(r, _)| r.contains(r#"<AudioChannelConfiguration"#) && r.contains(r#"value="2""#));
                if let Some((_, url)) = stereo.or(reps.first()) {
                    audio.push(AudioTrack { lang, url: url.clone() });
                }
            }
            _ => {}
        }
    }
    let video = video.ok_or_else(|| anyhow::anyhow!("{name}: no H.264 video/mp4 representation in the manifest"))?.1;
    if audio.is_empty() {
        anyhow::bail!("{name}: no audio/mp4 track in the manifest");
    }
    let pssh = cp
        .captures_iter(mpd)
        .filter(|c| attr(&c[1], "schemeIdUri").is_some_and(|u| u.eq_ignore_ascii_case(WIDEVINE_SCHEME)))
        .find_map(|c| Some(pssh.captures(c.get(2)?.as_str())?[1].to_string()))
        .ok_or_else(|| anyhow::anyhow!("{name}: no Widevine cenc:pssh in the manifest"))?;
    Ok(Content { name: name.into(), video, audio, pssh: B64.decode(pssh.trim())? })
}

/// DASH `ContentProtection` scheme of Widevine (compared without case).
const WIDEVINE_SCHEME: &str = "urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed";

/// One WebVTT text track of the DASH manifest.
#[derive(Debug, Clone, PartialEq)]
pub struct TextTrack {
    pub lang: String,
    /// Full URL of the WebVTT file.
    pub url: String,
    /// Forced narrative track (DASH role `forced-subtitle`). Sintel has none.
    pub forced: bool,
}

/// Download the Sintel manifest and list its text tracks, in manifest order.
pub fn text_tracks() -> Result<Vec<TextTrack>> {
    Ok(parse_text_tracks(&agent().get(DASH_MPD).call()?.into_string()?))
}

/// Text tracks of a DASH manifest: every `contentType="text"` AdaptationSet with a `lang`
/// and a `BaseURL` (relative to `BASE`).
pub fn parse_text_tracks(mpd: &str) -> Vec<TextTrack> {
    let set = Regex::new(r#"(?s)<AdaptationSet\b([^>]*)>(.*?)</AdaptationSet>"#).unwrap();
    let lang = Regex::new(r#"\blang="([^"]+)""#).unwrap();
    let base = Regex::new(r"<BaseURL>([^<]+)</BaseURL>").unwrap();
    set.captures_iter(mpd)
        .filter(|c| c[1].contains(r#"contentType="text""#))
        .filter_map(|c| {
            let l = lang.captures(&c[1])?[1].to_string();
            let b = base.captures(&c[2])?[1].trim().to_string();
            Some(TextTrack { lang: l, url: format!("{BASE}{b}"), forced: c[2].contains(r#"value="forced-subtitle""#) })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_alternates_only_for_sintel_1080p() {
        assert_eq!(video_alternates(VIDEO_1080P), vec![(480, VIDEO_480P.to_string())]);
        assert!(VIDEO_480P.starts_with(BASE));
        assert!(video_alternates(VIDEO_480P).is_empty());
        assert!(video_alternates("https://example.com/v.mp4").is_empty());
    }

    #[test]
    fn fake_e123_first_n_requests() {
        let seen = AtomicU32::new(0);
        // Not set, empty, 0 or bad: never, and not counted.
        for v in [None, Some(""), Some("0"), Some("x")] {
            assert_eq!(fake_e123(&seen, v), None, "{v:?}");
        }
        assert_eq!(seen.load(Ordering::SeqCst), 0);
        // 1: the first request fails, the second one goes to the proxy.
        assert_eq!(fake_e123(&seen, Some("1")), Some(1));
        assert_eq!(fake_e123(&seen, Some("1")), None);
        let seen = AtomicU32::new(0);
        assert_eq!([1, 2, 3].map(|_| fake_e123(&seen, Some("2"))), [Some(1), Some(2), None]);
    }

    #[test]
    fn content_from_mpd() {
        let mpd = r#"<MPD><Period>
<AdaptationSet id="0" contentType="text" lang="en"><Representation mimeType="text/vtt"><BaseURL>s-en.webvtt</BaseURL></Representation></AdaptationSet>
<AdaptationSet id="4" contentType="video"><ContentProtection schemeIdUri="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"><cenc:pssh>AAAA</cenc:pssh></ContentProtection>
<Representation id="4" bandwidth="438388" codecs="avc1.42c01e" mimeType="video/mp4"><BaseURL>v-0144p.mp4</BaseURL></Representation>
<Representation id="14" bandwidth="7673062" codecs="avc1.4d401f" mimeType="video/mp4"><BaseURL>v-0576p.mp4</BaseURL></Representation>
</AdaptationSet>
<AdaptationSet id="5" contentType="audio" lang="en">
<Representation id="5" mimeType="audio/mp4"><AudioChannelConfiguration schemeIdUri="x" value="6"/><BaseURL>a-eng-6c.mp4</BaseURL></Representation>
<Representation id="10" mimeType="audio/mp4"><AudioChannelConfiguration schemeIdUri="x" value="2"/><BaseURL>a-eng-2c.mp4</BaseURL></Representation>
</AdaptationSet>
<AdaptationSet id="6" contentType="audio" lang="es"><Representation id="6" mimeType="audio/mp4"><BaseURL>a-spa.mp4</BaseURL></Representation></AdaptationSet>
<AdaptationSet id="10" contentType="video"><Representation id="15" bandwidth="9999999" codecs="vp09" mimeType="video/webm"><BaseURL>v.webm</BaseURL></Representation></AdaptationSet>
<AdaptationSet id="11" contentType="audio" lang="it"><Representation id="7" mimeType="audio/webm"><BaseURL>a-ita.webm</BaseURL></Representation></AdaptationSet>
</Period></MPD>"#;
        let c = parse_content("t", "B/", mpd).unwrap();
        assert_eq!(c.video, "B/v-0576p.mp4");
        assert_eq!(
            c.audio,
            vec![AudioTrack { lang: "en".into(), url: "B/a-eng-2c.mp4".into() }, AudioTrack { lang: "es".into(), url: "B/a-spa.mp4".into() }]
        );
        assert_eq!(c.pssh, vec![0, 0, 0]);
        assert!(parse_content("t", "B/", "<MPD></MPD>").is_err());
    }

    #[test]
    fn service_certificate_from_signed_message() {
        // type 5, msg (field 2) of 3 bytes, signature (field 3) of 1 byte.
        let ok = [0x08, 0x05, 0x12, 0x03, 0x0a, 0x01, 0x00, 0x1a, 0x01, 0xff];
        assert_eq!(service_certificate(&ok).unwrap(), &[0x0a, 0x01, 0x00]);
        // A license (type 2), a cut message, an empty body: errors.
        assert!(service_certificate(&[0x08, 0x02, 0x12, 0x01, 0x00]).is_err());
        assert!(service_certificate(&[0x08, 0x05, 0x12, 0x05, 0x0a]).is_err());
        assert!(service_certificate(&[]).is_err());
    }

    #[test]
    fn license_without_a_usable_key_is_an_error() {
        use crate::cdm::KEY_USABLE;
        // A service certificate installed as a license: no keys at all.
        let e = usable(&[], 714).unwrap_err();
        assert_eq!(e.to_string(), "license has no usable key (714 bytes, 0 keys)");
        // Keys, none usable (for example output restricted).
        assert!(usable(&[(vec![1; 16], 1), (vec![2; 16], 2)], 900).is_err());
        assert!(usable(&[(vec![1; 16], 1), (vec![2; 16], KEY_USABLE)], 900).is_ok());
    }

    #[test]
    fn pssh_only_from_widevine() {
        let audio = r#"<AdaptationSet contentType="audio" lang="en"><Representation mimeType="audio/mp4"><BaseURL>a.mp4</BaseURL></Representation></AdaptationSet>"#;
        let video = |cp: &str| {
            format!(
                r#"<MPD><AdaptationSet contentType="video">{cp}<Representation bandwidth="1" codecs="avc1.4d401f" mimeType="video/mp4"><BaseURL>v.mp4</BaseURL></Representation></AdaptationSet>{audio}</MPD>"#
            )
        };
        let common = r#"<ContentProtection schemeIdUri="urn:mpeg:dash:mp4protection:2011" value="cenc"/>"#;
        let playready = r#"<ContentProtection schemeIdUri="urn:uuid:9a04f079-9840-4286-ab92-e65be0885f95" value="MSPR 2.0"><cenc:pssh>BBBB</cenc:pssh></ContentProtection>"#;
        let widevine = r#"<ContentProtection schemeIdUri="URN:UUID:EDEF8BA9-79D6-4ACE-A3C8-27DCD51D21ED"><cenc:pssh>AAAA</cenc:pssh></ContentProtection>"#;
        // PlayReady first: the Widevine PSSH is taken (scheme compared without case).
        let c = parse_content("t", "B/", &video(&format!("{common}{playready}{widevine}"))).unwrap();
        assert_eq!(c.pssh, vec![0, 0, 0]);
        // Only PlayReady: an error, not the PlayReady PSSH.
        let e = parse_content("t", "B/", &video(&format!("{common}{playready}"))).unwrap_err();
        assert!(e.to_string().contains("no Widevine cenc:pssh"), "{e}");
        // A Widevine element without a PSSH, then one with it.
        let empty = r#"<ContentProtection schemeIdUri="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"/>"#;
        let c = parse_content("t", "B/", &video(&format!("{empty}{playready}{widevine}"))).unwrap();
        assert_eq!(c.pssh, vec![0, 0, 0]);
    }

    #[test]
    fn text_tracks_from_mpd() {
        let mpd = r#"<MPD><Period>
<AdaptationSet id="0" contentType="text" lang="nl"><Representation><BaseURL>s-dut.webvtt</BaseURL></Representation></AdaptationSet>
<AdaptationSet id="1" contentType="text" lang="en"><Role schemeIdUri="urn:mpeg:dash:role:2011" value="forced-subtitle"/>
<Representation><BaseURL> s-eng.webvtt </BaseURL></Representation></AdaptationSet>
<AdaptationSet id="2" contentType="audio" lang="en"><Representation><BaseURL>a.mp4</BaseURL></Representation></AdaptationSet>
<AdaptationSet id="3" contentType="text"><Representation><BaseURL>nolang.vtt</BaseURL></Representation></AdaptationSet>
</Period></MPD>"#;
        let t = parse_text_tracks(mpd);
        assert_eq!(t.len(), 2);
        assert_eq!(t[0], TextTrack { lang: "nl".into(), url: format!("{BASE}s-dut.webvtt"), forced: false });
        assert_eq!(t[1].lang, "en");
        assert_eq!(t[1].url, format!("{BASE}s-eng.webvtt"));
        assert!(t[1].forced);
    }
}
