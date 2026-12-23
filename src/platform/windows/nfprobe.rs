//! Portable part of the Netflix probe (X1-WIN-T3P-PROBE, REQ-XPL-033): the config file, the
//! order of the steps (at most 1 license request, then the release), the log lines and the
//! offline `--fake` steps. No COM and no request here: it builds on every platform and its unit
//! tests run on Linux. `mfnetflix` (Windows only) does the real steps.
//!
//! `tools/nflease.py run` reads the log: `license ok` means a license is held, `license
//! released` that it is not. No other line may hold these words.

use crate::msl::Client;
use anyhow::{anyhow, bail, Context, Result};
use regex::Regex;
use serde_json::Value;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// What goes into the license request as `challengeBase64`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Challenge {
    /// The EME key message as it is.
    Message,
    /// The request inside the `PlayReadyKeyMessage` envelope.
    Soap,
}

/// The config file: every value of the identity, from the T1-E record. None has a default.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub client: Client,
    /// The first 2 parts of the ESN with the last `-`, as the site gives it to this client.
    pub esn_prefix: String,
    pub challenge: Challenge,
}

const KEYS: [&str; 7] = ["drmType", "drmVersion", "profiles", "esnPrefix", "userAgent", "browserName", "challenge"];

impl Config {
    pub fn load(path: &Path) -> Result<Config> {
        let text = std::fs::read_to_string(path).with_context(|| format!("config file {}", path.display()))?;
        // PowerShell 5.1 writes UTF-8 with a BOM.
        Config::parse(text.trim_start_matches('\u{feff}'))
    }

    pub fn parse(text: &str) -> Result<Config> {
        let v: Value = serde_json::from_str(text).context("config file: not JSON")?;
        let o = v.as_object().context("config file: not a JSON object")?;
        if let Some(k) = o.keys().find(|k| !KEYS.contains(&k.as_str())) {
            bail!("config file: unknown key {k:?}");
        }
        let empty = |v: &Value| v.is_null() || v.as_str() == Some("") || v.as_array().is_some_and(Vec::is_empty);
        let missing: Vec<&str> = KEYS.iter().copied().filter(|k| o.get(*k).is_none_or(&empty)).collect();
        if !missing.is_empty() {
            bail!("config file: missing {}", missing.join(", "));
        }
        let text = |k: &str| -> Result<String> {
            let s = o[k].as_str().with_context(|| format!("config file: {k} is not a string"))?;
            if s.chars().any(char::is_control) {
                bail!("config file: {k} has a control character");
            }
            Ok(s.to_string())
        };
        // Path B is PlayReady: another system's values would use up the 1 license request.
        let drm_type = text("drmType")?;
        if drm_type != "playready" {
            bail!("config file: drmType must be playready (path B)");
        }
        let drm_version = o["drmVersion"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n > 0)
            .context("config file: drmVersion is not a positive integer")?;
        let profiles = o["profiles"].as_array().context("config file: profiles is not an array")?;
        let profiles: Vec<String> = profiles
            .iter()
            .map(|p| p.as_str().filter(|p| !p.is_empty()).map(str::to_string).context("config file: a profile is not a string"))
            .collect::<Result<_>>()?;
        // REQ-XPL-033: HDR and 4K (levels 5.x) are not declared.
        let high = Regex::new(r"(?i)hdr|-dv[0-9]|-L5[0-9]").unwrap();
        if let Some(p) = profiles.iter().find(|p| high.is_match(p)) {
            bail!("config file: HDR or 4K profile {p:?} is not allowed");
        }
        let user_agent = text("userAgent")?;
        if !user_agent.contains("Windows NT") || !user_agent.contains("Edg/") {
            bail!("config file: userAgent must say Edge on Windows (REQ-XPL-025)");
        }
        let browser_name = text("browserName")?;
        if !browser_name.chars().all(|c| c.is_ascii_alphanumeric()) {
            bail!("config file: browserName must be letters and digits");
        }
        let esn_prefix = text("esnPrefix")?;
        if !Regex::new(r"^[A-Z0-9]+-[A-Z0-9]+-$").unwrap().is_match(&esn_prefix) {
            bail!("config file: esnPrefix is the first 2 parts of the ESN with the last '-'");
        }
        let challenge = match text("challenge")?.as_str() {
            "message" => Challenge::Message,
            "soap" => Challenge::Soap,
            _ => bail!("config file: challenge is \"message\" or \"soap\""),
        };
        Ok(Config { client: Client { user_agent, browser_name, drm_type, drm_version, profiles }, esn_prefix, challenge })
    }
}

/// The name of an `MF_MEDIAKEYSESSION_MESSAGETYPE` value (`None`: no type was given).
pub fn message_type(kind: Option<i32>) -> String {
    match kind {
        Some(0) => "LICENSE_REQUEST".into(),
        Some(1) => "LICENSE_RENEWAL".into(),
        Some(2) => "LICENSE_RELEASE".into(),
        Some(3) => "INDIVIDUALIZATION_REQUEST".into(),
        Some(n) => format!("unknown({n})"),
        None => "none".into(),
    }
}

/// Only a `LICENSE_REQUEST` message goes into the license request: the server gets 1 request.
pub fn license_request_only(kind: Option<i32>) -> Result<()> {
    if kind != Some(0) {
        bail!("key message type {}: only LICENSE_REQUEST is sent", message_type(kind));
    }
    Ok(())
}

/// The longest error text of the log, and of the license error line: it has to hold the code and
/// message of the server's answer (REQ-XPL-033 (2)).
const ERROR_MAX: usize = 400;
const LICENSE_ERROR_MAX: usize = 2000;

/// An error text for the log: no URL query, ESN, cookie or token (REQ-XPL-022). Error codes
/// (`E123`, `CONCURRENT_STREAM_QUOTA_EXCEEDED_FAULT`) stay.
pub fn safe_error(text: &str) -> String {
    redact(text, ERROR_MAX)
}

/// `safe_error` with its own length limit; the cut comes after the redaction.
fn redact(text: &str, max: usize) -> String {
    let text = crate::seek_index::redact_queries(text);
    let named = Regex::new(r#"(?i)(NetflixId|SecureNetflixId|nfvdid|authorization|bearer)([\\"':= ]+)[^\\"';,\s}]+"#).unwrap();
    let text = named.replace_all(&text, "$1$2<redacted>");
    let esn = Regex::new(r"NF[A-Z0-9]+-[0-9]{2}-[A-Z0-9=_-]+").unwrap();
    let text = esn.replace_all(&text, "<esn>");
    let long = Regex::new(r"[A-Za-z0-9+/=_%.-]{24,}|eyJ[A-Za-z0-9+/=_%.-]*").unwrap();
    let text = long.replace_all(&text, |c: &regex::Captures| {
        let s = &c[0];
        if s.starts_with("eyJ") || s.bytes().any(|b| b.is_ascii_digit()) { "<redacted>".to_string() } else { s.to_string() }
    });
    let text = text.replace("license ok", "license-ok").replace("license released", "license-released");
    text.chars().filter(|c| !c.is_control()).take(max).collect()
}

/// The steps of one probe run, in this order.
pub trait Steps {
    /// What the release needs.
    type Link;
    /// Everything before the license request; returns the challenge.
    fn prepare(&mut self, stop: &AtomicBool) -> Result<Vec<u8>>;
    /// The license request: the license and its release link.
    fn license(&mut self, challenge: &[u8]) -> Result<(Vec<u8>, Option<Self::Link>)>;
    /// Give the license to the DRM.
    fn apply(&mut self, license: &[u8]) -> Result<()>;
    /// Play until the run time is over, the window is closed or `stop` is set.
    fn play(&mut self, stop: &AtomicBool) -> Result<()>;
    fn release(&mut self, link: &Self::Link) -> Result<()>;
}

/// A license the server has issued: released by `release`, or on drop (a panic).
struct Held<'a, S: Steps> {
    steps: &'a mut S,
    link: Option<S::Link>,
    log: &'a mut dyn FnMut(String),
}

impl<S: Steps> Held<'_, S> {
    fn release(&mut self) -> Result<()> {
        let Some(link) = self.link.take() else { return Ok(()) };
        match self.steps.release(&link) {
            Ok(()) => (self.log)("[mfplay] license released".into()),
            Err(e) => {
                (self.log)(format!("[mfplay] license release failed: {}", safe_error(&format!("{e:#}"))));
                bail!("release failed");
            }
        }
        Ok(())
    }
}

impl<S: Steps> Drop for Held<'_, S> {
    fn drop(&mut self) {
        let _ = self.release();
    }
}

/// Run the probe once: 1 license request at most, never a retry (REQ-XPL-033). A license the
/// server issued is released however the run ends. `level`: the key system's level, for the log.
pub fn run<S: Steps>(s: &mut S, level: &str, stop: &AtomicBool, log: &mut dyn FnMut(String)) -> Result<()> {
    let stopped = || stop.load(Ordering::SeqCst);
    let challenge = s.prepare(stop)?;
    if stopped() {
        log("[mfplay] stopped before the license request".into());
        return Ok(());
    }
    log(format!("[mfplay] challenge len={}", challenge.len()));
    let (license, link) = match s.license(&challenge) {
        Ok(x) => x,
        Err(e) => {
            log(format!("[mfplay] license error code={}", redact(&format!("{e:#}"), LICENSE_ERROR_MAX)));
            bail!("license request failed; no retry (REQ-XPL-033)");
        }
    };
    log(format!("[mfplay] license len={}", license.len()));
    log(format!("[mfplay] license ok level={level}"));
    if link.is_none() {
        log("[mfplay] license has no release link".into());
    }
    let mut held = Held { steps: s, link, log };
    let played = if stopped() { Ok(()) } else { held.steps.apply(&license).and_then(|()| held.steps.play(stop)) };
    if let Err(e) = &played {
        (held.log)(format!("[mfplay] playback error: {}", safe_error(&format!("{e:#}"))));
    }
    let released = held.release();
    played.map_err(|_| anyhow!("playback failed"))?;
    released
}

/// `--fake`: no request, no window, no file. It waits `secs` seconds in place of playing.
pub struct Fake {
    pub secs: u64,
}

impl Steps for Fake {
    type Link = ();

    fn prepare(&mut self, _: &AtomicBool) -> Result<Vec<u8>> {
        Ok(vec![0; 16])
    }

    fn license(&mut self, _: &[u8]) -> Result<(Vec<u8>, Option<()>)> {
        Ok((vec![0; 32], Some(())))
    }

    fn apply(&mut self, _: &[u8]) -> Result<()> {
        Ok(())
    }

    fn play(&mut self, stop: &AtomicBool) -> Result<()> {
        eprintln!("[mfplay] fake playing for {} s", self.secs);
        let start = Instant::now();
        while !stop.load(Ordering::SeqCst) && start.elapsed() < Duration::from_secs(self.secs) {
            std::thread::sleep(Duration::from_millis(50));
        }
        if stop.load(Ordering::SeqCst) {
            eprintln!("[mfplay] interrupted");
        }
        Ok(())
    }

    fn release(&mut self, _: &()) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/1.0 Safari/537.36 Edg/1.0";

    fn json() -> Value {
        serde_json::json!({
            "drmType": "playready", "drmVersion": 7, "profiles": ["playready-h264mpl30-dash", "heaac-2-dash"],
            "esnPrefix": "AAAA-02-", "userAgent": UA, "browserName": "edge", "challenge": "soap"
        })
    }

    fn parse(v: &Value) -> Result<Config> {
        Config::parse(&v.to_string())
    }

    #[test]
    fn config_values() {
        let c = parse(&json()).unwrap();
        assert_eq!((c.client.drm_type.as_str(), c.client.drm_version, c.client.profiles.len()), ("playready", 7, 2));
        assert_eq!((c.esn_prefix.as_str(), c.challenge), ("AAAA-02-", Challenge::Soap));
    }

    /// Every value is required; without the config there are no steps, so no request.
    #[test]
    fn config_missing_values() {
        for k in KEYS {
            for bad in [None, Some(Value::Null), Some(Value::from(""))] {
                let mut v = json();
                match bad {
                    None => drop(v.as_object_mut().unwrap().remove(k)),
                    Some(x) => v[k] = x,
                }
                let e = parse(&v).unwrap_err().to_string();
                assert_eq!(e, format!("config file: missing {k}"));
            }
        }
        assert!(parse(&serde_json::json!({})).unwrap_err().to_string().contains("drmType, drmVersion, profiles"));
        assert!(Config::parse("x").is_err());
    }

    #[test]
    fn config_bad_values() {
        let linux = "Mozilla/5.0 (X11; Linux x86_64) Chrome/1.0";
        for (k, bad) in [
            ("drmType", Value::from("widevine")),
            ("drmVersion", Value::from("30")),
            ("drmVersion", Value::from(0)),
            ("profiles", serde_json::json!(["hevc-hdr-main10-L30-dash-cenc"])),
            ("profiles", serde_json::json!(["hevc-main10-L50-dash-cenc"])),
            ("profiles", serde_json::json!(["hevc-dv5-main10-L30-dash-cenc"])),
            ("profiles", serde_json::json!([1])),
            ("userAgent", Value::from(linux)),
            ("userAgent", Value::from(format!("{UA}\r\nX: y"))),
            ("browserName", Value::from("edge&x=1")),
            ("esnPrefix", Value::from("AAAA-02-SECRETTAIL")),
            ("challenge", Value::from("raw")),
            ("extra", Value::from(1)),
        ] {
            let mut v = json();
            v[k] = bad.clone();
            assert!(parse(&v).is_err(), "{k}={bad}");
        }
    }

    #[derive(Default)]
    struct Counted {
        license_error: Option<&'static str>,
        play_error: bool,
        release_error: bool,
        no_link: bool,
        stop_in_prepare: bool,
        stop_in_license: bool,
        /// The type of the key message, checked in `prepare` as `mfnetflix` does.
        message_type: Option<Option<i32>>,
        panic_in_play: bool,
        requests: u32,
        applied: u32,
        releases: u32,
        stop_flag: std::sync::Arc<AtomicBool>,
    }

    impl Steps for Counted {
        type Link = ();
        fn prepare(&mut self, _: &AtomicBool) -> Result<Vec<u8>> {
            self.stop_flag.fetch_or(self.stop_in_prepare, Ordering::SeqCst);
            if let Some(kind) = self.message_type {
                license_request_only(kind)?;
            }
            Ok(b"CHALLENGE-BYTES".to_vec())
        }
        fn license(&mut self, _: &[u8]) -> Result<(Vec<u8>, Option<()>)> {
            self.requests += 1;
            self.stop_flag.fetch_or(self.stop_in_license, Ordering::SeqCst);
            match self.license_error {
                Some(e) => Err(anyhow!(e)),
                None => Ok((b"LICENSE-BYTES".to_vec(), (!self.no_link).then_some(()))),
            }
        }
        fn apply(&mut self, _: &[u8]) -> Result<()> {
            self.applied += 1;
            Ok(())
        }
        fn play(&mut self, _: &AtomicBool) -> Result<()> {
            assert!(!self.panic_in_play, "panic in play");
            if self.play_error { bail!("engine error") }
            Ok(())
        }
        fn release(&mut self, _: &()) -> Result<()> {
            self.releases += 1;
            if self.release_error { bail!("HTTP 500") }
            Ok(())
        }
    }

    fn go(s: &mut Counted) -> (Result<()>, String) {
        let stop = s.stop_flag.clone();
        let mut log = Vec::new();
        let r = run(s, "SL2000", &stop, &mut |l| log.push(l));
        (r, log.join("\n"))
    }

    #[test]
    fn license_and_release() {
        let mut s = Counted::default();
        let (r, log) = go(&mut s);
        r.unwrap();
        assert_eq!((s.requests, s.applied, s.releases), (1, 1, 1));
        assert!(log.contains("license ok level=SL2000") && log.contains("license released"), "{log}");
        // Lengths only.
        assert!(log.contains("challenge len=15") && log.contains("license len=13"), "{log}");
        assert!(!log.contains("CHALLENGE-BYTES") && !log.contains("LICENSE-BYTES"), "{log}");
    }

    #[test]
    fn license_error_is_not_retried() {
        let mut s = Counted { license_error: Some("license request: HTTP 400"), ..Counted::default() };
        let (r, log) = go(&mut s);
        assert!(r.is_err());
        assert_eq!((s.requests, s.applied, s.releases), (1, 0, 0));
        assert!(log.contains("license error code=license request: HTTP 400"), "{log}");
        assert!(!log.contains("license ok") && !log.contains("license released"), "{log}");
    }

    #[test]
    fn released_after_playback_error() {
        let mut s = Counted { play_error: true, ..Counted::default() };
        let (r, log) = go(&mut s);
        assert!(r.is_err());
        assert_eq!((s.requests, s.releases), (1, 1));
        assert!(log.contains("license released"), "{log}");
    }

    #[test]
    fn released_after_panic() {
        let mut s = Counted { panic_in_play: true, ..Counted::default() };
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| go(&mut s))).is_err());
        assert_eq!(s.releases, 1);
    }

    #[test]
    fn no_released_line_without_a_release() {
        for s in [Counted { release_error: true, ..Counted::default() }, Counted { no_link: true, ..Counted::default() }] {
            let mut s = s;
            let (r, log) = go(&mut s);
            assert_eq!(r.is_err(), s.release_error);
            assert!(log.contains("license ok") && !log.contains("license released"), "{log}");
        }
    }

    #[test]
    fn stopped_before_the_request() {
        let mut s = Counted { stop_in_prepare: true, ..Counted::default() };
        let (r, log) = go(&mut s);
        r.unwrap();
        assert_eq!(s.requests, 0, "{log}");
    }

    #[test]
    fn stopped_during_the_request_releases() {
        let mut s = Counted { stop_in_license: true, ..Counted::default() };
        let (r, log) = go(&mut s);
        r.unwrap();
        assert_eq!((s.requests, s.applied, s.releases), (1, 0, 1), "{log}");
        assert!(log.contains("license released"), "{log}");
    }

    #[test]
    fn only_a_license_request_message_is_sent() {
        for (kind, name) in [(Some(1), "LICENSE_RENEWAL"), (Some(2), "LICENSE_RELEASE"), (Some(3), "INDIVIDUALIZATION_REQUEST"), (Some(9), "unknown(9)"), (None, "none")] {
            let mut s = Counted { message_type: Some(kind), ..Counted::default() };
            let (r, log) = go(&mut s);
            let e = safe_error(&r.unwrap_err().to_string());
            assert!(e.contains(&format!("key message type {name}:")), "{e}");
            assert_eq!((s.requests, s.releases), (0, 0), "{name}");
            assert!(!log.contains("license ok") && !log.contains("license released"), "{log}");
        }
        let mut s = Counted { message_type: Some(Some(0)), ..Counted::default() };
        go(&mut s).0.unwrap();
        assert_eq!(s.requests, 1);
    }

    #[test]
    fn license_error_line_is_long_and_redacted() {
        // A secret across the 2000th character: redacted first, then cut.
        let text: &'static str = format!("license request: {}NetflixId=SECRETVALUE {}END", "word ".repeat(300), "word ".repeat(200)).leak();
        let mut s = Counted { license_error: Some(text), ..Counted::default() };
        let (_, log) = go(&mut s);
        let line = log.lines().find(|l| l.contains("license error code=")).unwrap();
        let code = line.split_once("code=").unwrap().1;
        assert_eq!(code.chars().count(), 2000);
        assert!(code.contains("NetflixId=<redacted>") && !code.contains("SECRET"), "{code}");
        let cut: &'static str = format!("{}NetflixId=SECRETVALUE", "x ".repeat(994)).leak();
        let mut s = Counted { license_error: Some(cut), ..Counted::default() };
        assert!(!go(&mut s).1.contains("NetflixId=SE"));
        // A token across the 2000th character. A cut before the redaction would leave 20 of its
        // characters, too short for the token rule: this fails if the order is reversed.
        let token: &'static str = format!("{}A1B2C3D4E5F6G7H8I9J0K1L2M3N4", "x ".repeat(990)).leak();
        let mut s = Counted { license_error: Some(token), ..Counted::default() };
        let log = go(&mut s).1;
        assert!(log.contains("<redacted>") && !log.contains("A1B2"), "{log}");
    }

    #[test]
    fn errors_without_secrets() {
        let e = safe_error(concat!(
            r#"license request: Netflix error: {"code":"CONCURRENT_STREAM_QUOTA_EXCEEDED_FAULT","displayCode":"E123","#,
            r#""esn":"NFCDIE-03-ABCDEFGHIJ0123456789ABCDEFGHIJ","t":"eyJhbGciOi.abc","k":"Zm9vYmFyMTIzNDU2Nzg5MGFiY2RlZg==","#,
            r#""c":"NetflixId=v%3D2short; SecureNetflixId=abc"} at https://example.invalid/a?token=abc123 license ok license released"#,
        ));
        assert!(e.contains("CONCURRENT_STREAM_QUOTA_EXCEEDED_FAULT") && e.contains("E123"), "{e}");
        for bad in ["ABCDEFGHIJ0123", "eyJ", "Zm9vYmFy", "v%3D2short", "=abc", "token", "license ok", "license released"] {
            assert!(!e.contains(bad), "{bad}: {e}");
        }
        assert!(safe_error(&"x ".repeat(900)).len() <= 400);
    }
}
