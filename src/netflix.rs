//! `nfplay login` and `nfplay play <id|url>`.

use crate::cdm::{self, Cdm};
use crate::msl::{self, Cookies, Msl, Site};
use crate::nfsource;
use crate::player;
use anyhow::{anyhow, bail, Context, Result};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde_json::{json, Value};

// Netflix Widevine service certificate (privacy mode), from plugin.video.netflix.
const SERVICE_CERT: &str = concat!(
    "Cr0CCAMSEOVEukALwQ8307Y2+LVP+0MYh/HPkwUijgIwggEKAoIBAQDm875btoWUbGqQD8eA",
    "GuBlGY+Pxo8YF1LQR+Ex0pDONMet8EHslcZRBKNQ/09RZFTP0vrYimyYiBmk9GG+S0wB3CRI",
    "TgweNE15cD33MQYyS3zpBd4z+sCJam2+jj1ZA4uijE2dxGC+gRBRnw9WoPyw7D8RuhGSJ95O",
    "Etzg3Ho+mEsxuE5xg9LM4+Zuro/9msz2bFgJUjQUVHo5j+k4qLWu4ObugFmc9DLIAohL58UR",
    "5k0XnvizulOHbMMxdzna9lwTw/4SALadEV/CZXBmswUtBgATDKNqjXwokohncpdsWSauH6vf",
    "S6FXwizQoZJ9TdjSGC60rUB2t+aYDm74cIuxAgMBAAE6EHRlc3QubmV0ZmxpeC5jb20SgAOE",
    "0y8yWw2Win6M2/bw7+aqVuQPwzS/YG5ySYvwCGQd0Dltr3hpik98WijUODUr6PxMn1ZYXOLo",
    "3eED6xYGM7Riza8XskRdCfF8xjj7L7/THPbixyn4mULsttSmWFhexzXnSeKqQHuoKmerqu0n",
    "u39iW3pcxDV/K7E6aaSr5ID0SCi7KRcL9BCUCz1g9c43sNj46BhMCWJSm0mx1XFDcoKZWhpj",
    "5FAgU4Q4e6f+S8eX39nf6D6SJRb4ap7Znzn7preIvmS93xWjm75I6UBVQGo6pn4qWNCgLYlG",
    "GCQCUm5tg566j+/g5jvYZkTJvbiZFwtjMW5njbSRwB3W4CrKoyxw4qsJNSaZRTKAvSjTKdqV",
    "DXV/U5HK7SaBA6iJ981/aforXbd2vZlRXO/2S+Maa2mHULzsD+S5l4/YGpSt7PnkCe25F+nA",
    "ovtl/ogZgjMeEdFyd/9YMYjOS4krYmwp3yJ7m9ZzYCQ6I8RQN4x/yLlHG5RH/+WNLNUs6JAZ",
    "0fFdCmw="
);
// Fixed pre-init PSSH (KID 0000000003d267490000000000000000) used before the manifest.
const PREINIT_PSSH: &str = "AAAANHBzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAABQIARIQAAAAAAPSZ0kAAAAAAAAAAA==";

pub fn login() -> Result<()> {
    eprintln!("Paste cookie values from Chrome (DevTools > Application > Cookies > https://www.netflix.com).");
    eprintln!("Input is hidden. Values are stored only in ~/.config/nfplay/cookies.json (mode 600).");
    let a = rpassword::prompt_password("NetflixId: ")?;
    let b = rpassword::prompt_password("SecureNetflixId: ")?;
    let c = rpassword::prompt_password("nfvdid (optional, Enter to skip): ")?;
    if a.trim().is_empty() || b.trim().is_empty() {
        bail!("NetflixId and SecureNetflixId are required");
    }
    let mut v = json!({"NetflixId": a.trim(), "SecureNetflixId": b.trim()});
    if !c.trim().is_empty() {
        v["nfvdid"] = json!(c.trim());
    }
    msl::write_private(&msl::config_dir().join("cookies.json"), v.to_string().as_bytes())?;
    // Verify the cookies against the website (no MSL yet).
    let site = Site::fetch(&Cookies::load()?)?;
    eprintln!("OK: cookies accepted by netflix.com (ESN prefix {}).", site.esn.split('-').take(2).collect::<Vec<_>>().join("-"));
    Ok(())
}

fn parse_id(arg: &str) -> Result<u64> {
    if let Some(c) = regex::Regex::new(r"/watch/(\d+)").unwrap().captures(arg) {
        return Ok(c[1].parse()?);
    }
    let digits: String = arg
        .rsplit(|c: char| c == '/' || c == '=')
        .find(|s| !s.is_empty() && s.chars().next().unwrap().is_ascii_digit())
        .unwrap_or(arg)
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().with_context(|| format!("no numeric title id in {arg:?}"))
}

#[cfg_attr(test, derive(Debug, PartialEq))]
struct Prepared {
    subs: Option<String>,
    video: String,
    fps: (u32, u32),
    audio: String,
    title: String,
}

/// Pick the streams for `play`/`probe` from the parsed manifest (`nfsource`), and the two
/// stderr lines qa compares: `video ... | audio ...` and `subtitles <lang>: found|not available`.
fn prepare(m: &Value, max_h: Option<u32>, want: &str) -> Result<(Prepared, [String; 2])> {
    let t = nfsource::from_manifest(m, max_h)?;
    let (v, a) = (&t.video, &t.audio[t.default_audio]);
    let l1 = format!(
        "video {} {}x{} {} kbps | audio {} {} {} kbps",
        v.stream.profile, v.width, v.height, v.stream.bitrate_kbps, a.lang, a.stream.profile, a.stream.bitrate_kbps
    );
    // Subtitles: WebVTT (not encrypted), first non-forced track in the wanted language.
    let subs = t.texts.iter().find(|x| !x.forced && x.lang == want).map(|x| x.url.clone());
    let l2 = format!("subtitles {want}: {}", if subs.is_some() { "found" } else { "not available" });
    let p = Prepared { subs, video: v.stream.url.clone(), fps: v.fps, audio: a.stream.url.clone(), title: t.movie_id.to_string() };
    Ok((p, [l1, l2]))
}

/// Highest-resolution H.264 video (decoded inside the CDM, at most NFPLAY_MAX_HEIGHT),
/// native audio, subtitles in NFPLAY_SUB_LANG (default zh-Hant).
fn pick_streams(m: &Value) -> Result<Prepared> {
    let max_h = std::env::var("NFPLAY_MAX_HEIGHT").ok().and_then(|v| v.parse().ok());
    let want = std::env::var("NFPLAY_SUB_LANG").unwrap_or_else(|_| "zh-Hant".into());
    let (p, lines) = prepare(m, max_h, &want)?;
    for l in lines {
        eprintln!("{l}");
    }
    Ok(p)
}

struct Release {
    href: String,
    sid: String,
}

/// Result of `negotiate`. `xid` is set even when the license has no release link
/// (B4 playback events use it).
struct Negotiated {
    manifest: Value,
    release: Option<Release>,
    xid: String,
}

/// License retry policy. `first` is the first license try with the manifest's session:
/// its release link and number of usable keys. With no usable key, the first license is
/// released (when it has a link) before `retry` asks again with the title PSSH, so it does
/// not hold a stream slot (E123). A failed first request has no license and no release.
fn license_flow(
    first: Result<(Option<Release>, usize)>,
    release: impl FnOnce(&Release) -> Result<()>,
    retry: impl FnOnce() -> Result<Option<Release>>,
) -> Result<Option<Release>> {
    match first {
        Ok((r, n)) if n > 0 => return Ok(r),
        Ok((r, _)) => match r.as_ref().map(release) {
            Some(Ok(())) => eprintln!("first license had no usable key; released before retry"),
            Some(Err(e)) => eprintln!("release before retry failed: {e:#}"),
            None => eprintln!("first license had no usable key and no release link"),
        },
        Err(e) => eprintln!("license with pre-init session failed ({e:#})"),
    }
    eprintln!("retrying with title PSSH");
    retry()
}

/// Runs on the CDM thread: challenge -> manifest -> license.
fn negotiate(c: &mut Cdm, msl: &Msl, id: u64) -> Result<Negotiated> {
    c.set_server_certificate(&B64.decode(SERVICE_CERT)?)?;
    let challenge = c.license_challenge(&B64.decode(PREINIT_PSSH)?)?;
    let sid = c.session_id().unwrap_or("session").to_string();
    let xid = msl::new_xid();
    let manifest = msl.manifest(id, &challenge, &sid, &xid).context("manifest request")?;
    eprintln!("manifest ok: movieId {} duration {} ms", manifest["movieId"], manifest["duration"]);
    let href = manifest["links"]["license"]["href"].as_str().ok_or_else(|| anyhow!("no license href"))?.to_string();

    // First try: same session/challenge as the manifest request.
    let rel = |h: Option<String>, sid: &str| h.map(|href| Release { href, sid: sid.to_string() });
    let usable = |c: &Cdm| c.keys().iter().filter(|(_, s)| *s == cdm::KEY_USABLE).count();
    let first = msl
        .license(&href, &challenge, &sid, &xid)
        .and_then(|(lic, r)| c.update(&lic).map(|_| (rel(r, &sid), usable(c))));
    if let Ok((_, n)) = &first
        && *n > 0
    {
        eprintln!("license ok: {n} usable key(s)");
        for (k, st) in c.keys() { eprintln!("  key {} status {st}", k.iter().map(|b| format!("{b:02x}")).collect::<String>()); }
        for t in manifest["video_tracks"].as_array().into_iter().flatten() {
            eprintln!("  video drmHeader keyId {}", t["drmHeader"]["keyId"].as_str().and_then(|k| B64.decode(k).ok()).map(|k| k.iter().map(|b| format!("{b:02x}")).collect::<String>()).unwrap_or_default());
        }
    }
    let release = license_flow(
        first,
        |r| msl.release(&r.href, &r.sid, &xid),
        || {
            let pssh = B64.decode(manifest["video_tracks"][0]["drmHeader"]["bytes"].as_str().ok_or_else(|| anyhow!("no drmHeader"))?)?;
            let ch2 = c.license_challenge(&pssh)?;
            let sid2 = c.session_id().unwrap_or("session").to_string();
            let (lic, r) = msl.license(&href, &ch2, &sid2, &xid).context("license request")?;
            c.update(&lic)?;
            if usable(c) == 0 {
                bail!("license applied but no usable keys");
            }
            eprintln!("license ok: {} usable key(s)", usable(c));
            Ok(rel(r, &sid2))
        },
    )?;
    Ok(Negotiated { manifest, release, xid })
}

pub fn play(arg: &str, cdm_path: &str, storage: std::path::PathBuf, mpv_opts: &[(&str, &str)]) -> Result<()> {
    // Before any license exists: Ctrl-C from here on is caught, so the license is
    // released (DEF-CTRLC-UAF review, suggestion 2).
    player::install_signal_handler();
    let id = parse_id(arg)?;
    let cookies = Cookies::load()?;
    let site = Site::fetch(&cookies)?;
    let started = until_license(
        player::interrupted,
        || {
            eprintln!("site ok; MSL handshake...");
            let msl = std::sync::Arc::new(Msl::handshake(cookies, site)?);
            eprintln!("handshake ok");
            Ok(msl)
        },
        |msl| {
            let m2 = msl.clone();
            let (h, n) = player::spawn_cdm(cdm_path.into(), storage, move |c| {
                let n = negotiate(c, &m2, id)?;
                player::set_license_held(true);
                Ok(n)
            })?;
            Ok((msl, h, n))
        },
    )?;
    let Some((msl, h, n)) = started else {
        // No license and no CDM thread yet, so exit() is safe.
        eprintln!("interrupted before license");
        std::process::exit(INTERRUPTED_EXIT);
    };
    let res = if player::interrupted() {
        Ok(())
    } else {
        pick_streams(&n.manifest).and_then(|p| {
            eprintln!("playing title {}", p.title);
            player::play(
                h.clone(),
                player::Source::CdmDecode { url: p.video, fps: p.fps },
                Some(player::Source::Decrypt(p.audio)),
                p.subs.as_deref(),
                mpv_opts,
            )
        })
    };
    // Also true when Ctrl-C came after this check but before mpv started (`player::play` returns early).
    let interrupted = player::interrupted();
    if interrupted {
        eprintln!("interrupted before playback");
    }
    if let Some(r) = &n.release {
        match msl.release(&r.href, &r.sid, &n.xid) {
            Ok(()) => eprintln!("license released"),
            Err(e) => eprintln!("license release failed: {e:#}"),
        }
    }
    player::set_license_held(false);
    h.shutdown();
    if interrupted {
        // The CDM thread has ended (`shutdown` joins it), so exit() is safe here (DEF-EXIT-SEGV).
        std::process::exit(INTERRUPTED_EXIT);
    }
    res
}

/// Exit code after Ctrl-C / SIGTERM (128 + SIGINT).
const INTERRUPTED_EXIT: i32 = 130;

/// The steps of `play` up to the license: check `interrupted` before `handshake` and again
/// before `license` (spawn the CDM, negotiate). `Ok(None)`: Ctrl-C came first, no license
/// was asked for; the caller exits with `INTERRUPTED_EXIT`.
fn until_license<H, T>(
    interrupted: impl Fn() -> bool,
    handshake: impl FnOnce() -> Result<H>,
    license: impl FnOnce(H) -> Result<T>,
) -> Result<Option<T>> {
    if interrupted() {
        return Ok(None);
    }
    let h = handshake()?;
    if interrupted() {
        return Ok(None);
    }
    license(h).map(Some)
}

/// Debug: manifest only (no license, no stream slot), then print the box layout
/// of the chosen video stream's first fragment.
pub fn probe(arg: &str, cdm_path: &str, storage: std::path::PathBuf) -> Result<()> {
    let id = parse_id(arg)?;
    let msl = Msl::handshake(Cookies::load()?, Site::fetch(&Cookies::load()?)?)?;
    let (h, manifest) = player::spawn_cdm(cdm_path.into(), storage, move |c| {
        c.set_server_certificate(&B64.decode(SERVICE_CERT)?)?;
        let ch = c.license_challenge(&B64.decode(PREINIT_PSSH)?)?;
        let sid = c.session_id().unwrap_or("session").to_string();
        msl.manifest(id, &ch, &sid, &msl::new_xid())
    })?;
    h.shutdown();
    eprintln!("movieId {} duration {}", manifest["movieId"], manifest["duration"]);
    let p = pick_streams(&manifest)?;
    let mut buf = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(ureq::get(&p.video).call()?.into_reader(), 4 << 20), &mut buf)?;
    crate::mp4::dump(&buf, 0, buf.len(), 0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `pick_streams` as of main 958706d (before G7-NET), with the two stderr lines
    /// returned instead of printed and the env vars passed in.
    fn old_pick_streams(m: &Value, max_h: u64, want: &str) -> Result<(Prepared, [String; 2])> {
        let vt = m["video_tracks"].get(0).ok_or_else(|| anyhow!("no video_tracks"))?;
        let drm = vt["hasDrmStreams"].as_bool().unwrap_or(true);
        let video = vt["streams"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|s| s["isDrm"].as_bool().unwrap_or(drm) == drm)
            .filter(|s| s["content_profile"].as_str().is_some_and(|p| p.contains("h264")))
            .filter(|s| s["res_h"].as_u64().unwrap_or(0) <= max_h)
            .max_by_key(|s| (s["res_h"].as_u64().unwrap_or(0), s["bitrate"].as_u64().unwrap_or(0)))
            .ok_or_else(|| anyhow!("no H.264 video stream"))?;
        let audio_tracks = m["audio_tracks"].as_array().ok_or_else(|| anyhow!("no audio_tracks"))?;
        let at = audio_tracks
            .iter()
            .find(|t| t["isNative"].as_bool() == Some(true) && t["trackType"].as_str() != Some("ASSISTIVE"))
            .or_else(|| audio_tracks.first())
            .ok_or_else(|| anyhow!("no audio track"))?;
        let audio = at["streams"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|s| s["content_profile"].as_str().is_some_and(|p| p.starts_with("heaac")))
            .max_by_key(|s| s["bitrate"].as_u64().unwrap_or(0))
            .ok_or_else(|| anyhow!("no heaac audio stream"))?;
        let url = |s: &Value| s["urls"][0]["url"].as_str().map(str::to_string).ok_or_else(|| anyhow!("stream without url"));
        let l1 = format!(
            "video {} {}x{} {} kbps | audio {} {} {} kbps",
            video["content_profile"].as_str().unwrap_or("?"),
            video["res_w"], video["res_h"], video["bitrate"],
            at["language"].as_str().unwrap_or("?"),
            audio["content_profile"].as_str().unwrap_or("?"),
            audio["bitrate"]
        );
        let fps = (
            video["framerate_value"].as_u64().unwrap_or(24000) as u32,
            video["framerate_scale"].as_u64().unwrap_or(1001) as u32,
        );
        let subs = m["timedtexttracks"].as_array().into_iter().flatten()
            .filter(|t| t["isNoneTrack"].as_bool() != Some(true) && t["isForcedNarrative"].as_bool() != Some(true))
            .find(|t| t["language"].as_str() == Some(want))
            .and_then(|t| t["ttDownloadables"]["webvtt-lssdh-ios8"]["urls"][0]["url"].as_str())
            .map(str::to_string);
        let l2 = format!("subtitles {want}: {}", if subs.is_some() { "found" } else { "not available" });
        Ok((Prepared { subs, video: url(video)?, fps, audio: url(audio)?, title: m["movieId"].to_string() }, [l1, l2]))
    }

    #[test]
    fn interrupted_before_handshake_or_license() {
        use std::cell::Cell;
        // (Ctrl-C before handshake, Ctrl-C after handshake) -> (handshake calls, license calls, licensed)
        for (pre, mid, want) in [(true, false, (0, 0, false)), (false, true, (1, 0, false)), (false, false, (1, 1, true))] {
            let (hs, lic, checks) = (Cell::new(0), Cell::new(0), Cell::new(0));
            let r = until_license(
                || {
                    checks.set(checks.get() + 1);
                    if checks.get() == 1 { pre } else { mid }
                },
                || {
                    hs.set(hs.get() + 1);
                    Ok("msl")
                },
                |m| {
                    lic.set(lic.get() + 1);
                    Ok(m)
                },
            )
            .unwrap();
            assert_eq!((hs.get(), lic.get(), r.is_some()), want, "pre {pre} mid {mid}");
        }
        assert_eq!(INTERRUPTED_EXIT, 130);
    }

    fn rel(href: &str) -> Option<Release> {
        Some(Release { href: href.into(), sid: "s1".into() })
    }

    /// Runs `license_flow`; returns (released hrefs, retry calls, chosen release href).
    fn flow(first: Result<(Option<Release>, usize)>, release_ok: bool) -> (Vec<String>, u32, Option<String>) {
        let mut released = Vec::new();
        let mut retries = 0;
        let r = license_flow(
            first,
            |r| {
                released.push(r.href.clone());
                if release_ok { Ok(()) } else { Err(anyhow!("HTTP 500")) }
            },
            || {
                retries += 1;
                Ok(rel("/release2"))
            },
        )
        .unwrap();
        (released, retries, r.map(|r| r.href))
    }

    #[test]
    fn first_license_without_key_is_released_before_retry() {
        // Usable key: no release, no retry.
        assert_eq!(flow(Ok((rel("/release1"), 2)), true), (vec![], 0, Some("/release1".into())));
        // No usable key: release the first, then retry.
        assert_eq!(flow(Ok((rel("/release1"), 0)), true), (vec!["/release1".into()], 1, Some("/release2".into())));
        // Release fails: still retry.
        assert_eq!(flow(Ok((rel("/release1"), 0)), false), (vec!["/release1".into()], 1, Some("/release2".into())));
        // No release link: nothing to release, retry.
        assert_eq!(flow(Ok((None, 0)), true), (vec![], 1, Some("/release2".into())));
        // First request failed (no license): no release, retry.
        assert_eq!(flow(Err(anyhow!("license request: HTTP 400")), true), (vec![], 1, Some("/release2".into())));
    }

    #[test]
    fn retry_error_is_returned() {
        let r = license_flow(Ok((rel("/release1"), 0)), |_| Ok(()), || bail!("license applied but no usable keys"));
        assert!(r.is_err());
    }

    #[test]
    fn pick_streams_regression() {
        let m = nfsource::fake::manifest();
        for (max_h, want) in [(None, "zh-Hant"), (Some(720), "zh-Hant"), (Some(540), "de"), (None, "fr")] {
            let old = old_pick_streams(&m, max_h.map_or(u64::MAX, u64::from), want).unwrap();
            let new = prepare(&m, max_h, want).unwrap();
            eprintln!("{max_h:?} {want}: {} / {}", new.1[0], new.1[1]);
            assert_eq!(new, old, "max_h {max_h:?} want {want}");
        }
    }
}
