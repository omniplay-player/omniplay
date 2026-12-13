//! Public Widevine test content (Shaka "Sintel") and its no-auth license proxy.
//! Use this for every GUI milestone test. Do not use Netflix content in tests.

use crate::cdm::Cdm;
use anyhow::Result;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use std::io::Read;

pub const BASE: &str = "https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/";
pub const VIDEO_1080P: &str = "https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/v-1080p-4500k-libx264.mp4";
pub const AUDIO_EN: &str = "https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/a-eng-0128k-aac.mp4";
pub const DASH_MPD: &str = "https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/dash.mpd";
pub const PSSH: &str = "AAAAp3Bzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAAIcSEFF0U4YtQlb9i61PWEIgBNcSEPCTfpp3yFXwptQ4ZMXZ82USEE1LDKJawVjwucGYPFF+4rUSEJAqBRprNlaurBkm/A9dkjISECZHD0KW1F0Eqbq7RC4WmAAaDXdpZGV2aW5lX3Rlc3QiFnNoYWthX2NlYzViZmY1ZGM0MGRkYzlI49yVmwY=";
pub const LICENSE_URL: &str = "https://cwip-shaka-proxy.appspot.com/no_auth";

/// Request and install the Sintel license on a freshly loaded CDM.
pub fn license(c: &mut Cdm) -> Result<()> {
    let ch = c.license_challenge(&B64.decode(PSSH)?)?;
    let mut lic = Vec::new();
    ureq::post(LICENSE_URL).send_bytes(&ch)?.into_reader().read_to_end(&mut lic)?;
    c.update(&lic)
}
