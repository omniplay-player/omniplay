//! Public Widevine test content (Shaka "Sintel") and its no-auth license proxy.
//! Use this for every GUI milestone test. Do not use Netflix content in tests.

use crate::cdm::Cdm;
use anyhow::Result;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use regex::Regex;
use std::io::Read;
use std::time::Duration;

pub const BASE: &str = "https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/";
pub const VIDEO_1080P: &str = "https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/v-1080p-4500k-libx264.mp4";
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
    let ch = c.license_challenge(&B64.decode(PSSH)?)?;
    let mut lic = Vec::new();
    agent().post(LICENSE_URL).send_bytes(&ch)?.into_reader().read_to_end(&mut lic)?;
    c.update(&lic)
}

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
