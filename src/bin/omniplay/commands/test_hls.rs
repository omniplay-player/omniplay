//! test-hls <cenc|cbcs> [secs] [--max <W>x<H>] [--sub-lang <lang>]: public HLS test content
//! through the engine and the playback screen (D1-HLS, lead decision 60).
//! `cenc`: Shaka Angel One (`SAMPLE-AES-CTR`, clear lead, `EXT-X-DISCONTINUITY`, 4 WebVTT
//! subtitle playlists). `cbcs`: Axinom multi-key (`SAMPLE-AES` with Widevine,
//! `EXT-X-BYTERANGE`). Video only through the CDM `DecryptAndDecodeFrame`.
//! `--max`: resolution limit of the video variant (default 1920x1080).
//! The default subtitle language is `--sub-lang`, else `OMNIPLAY_SUB_LANG`, else off.
//! Env as `test-play`: NFVIEW_UI_SCRIPT="<secs>:<action>;..." (e.g. `5:sub=en;12:seek=20`),
//! OMNIPLAY_NO_AUDIO=1, NFVIEW_INJECT_DECODE_ERR=<fragment no.,...> (REQ-PLAY-083).
//! NFVIEW_HLS_RAW_CERT=1: give the license server's whole service certificate answer to the
//! CDM, which must fail with a format error (REQ-PLAY-086).
//! A playback error is shown for `ui::ERROR_EXIT_AFTER`, then the window closes: stderr gets
//! `playback stopped: <message>`, exit code 1 (REQ-PLAY-087).
//! The subtitle playlists are read in the ui's background thread; the segments of one
//! track are read when it is chosen, and merged in memory.

use anyhow::{anyhow, bail, Context, Result};
use omniplay::engine::{Engine, Options};
use omniplay::hls;
use omniplay::nfsource::{AudioSource, Source, Track};
use omniplay::testcontent::{self, HlsLicense};
use omniplay::ui::{self, SubSource, SubSrc};

pub fn run(args: &[String]) -> Result<()> {
    let mut secs = 60.0;
    let mut kind: Option<String> = None;
    let mut max = (1920, 1080);
    let mut sub_lang = omniplay::userenv::var(omniplay::userenv::SUB_LANG);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--max" => {
                let v = it.next().ok_or_else(|| anyhow!("--max needs <W>x<H>"))?;
                let (w, h) = v.split_once('x').ok_or_else(|| anyhow!("--max {v}: use <W>x<H>"))?;
                max = (w.parse().context("--max width")?, h.parse().context("--max height")?);
            }
            "--sub-lang" => sub_lang = Some(it.next().ok_or_else(|| anyhow!("--sub-lang needs a value"))?.clone()),
            _ if a.starts_with("--") => bail!("unknown option: {a}"),
            _ if kind.is_none() => kind = Some(a.clone()),
            _ => secs = a.parse().with_context(|| format!("bad secs: {a}"))?,
        }
    }
    let test = match kind.as_deref() {
        Some("cenc") => &testcontent::HLS_CENC,
        Some("cbcs") => &testcontent::HLS_CBCS,
        _ => bail!("usage: test-hls <cenc|cbcs> [secs] [--max <W>x<H>] [--sub-lang <lang>]"),
    };
    let agent = testcontent::agent();
    let title = hls::open(&agent, test.master, max)?;
    if title.protection == hls::Protection::Clear {
        bail!("{}: no encryption signal; the engine has no clear (libav) path yet", test.name);
    }
    if title.pssh.is_empty() {
        bail!("{}: no Widevine PSSH in the playlists", test.name);
    }
    let sel = &title.selection;
    let lang = |r: &hls::Rendition| r.lang.clone().unwrap_or_else(|| r.name.clone());
    let audio: Vec<AudioSource> = sel
        .audio
        .iter()
        .filter_map(|r| Some(AudioSource { lang: lang(r), name: lang(r), track: Track { url: r.uri.clone()?, sidx: None } }))
        .collect();
    let langs: Vec<String> = audio.iter().map(|a| a.lang.clone()).collect();
    let subs: Vec<(String, bool, String)> = sel.subtitles.iter().filter_map(|r| Some((lang(r), r.forced, r.uri.clone()?))).collect();
    eprintln!(
        "[test-hls] content={} encryption={} audio tracks: {}; subtitle tracks: {} ({})",
        test.name,
        title.protection.name(),
        langs.join(" "),
        subs.len(),
        subs.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join(" ")
    );
    let license = HlsLicense { test, raw_cert: std::env::var("NFVIEW_HLS_RAW_CERT").is_ok_and(|v| v == "1") };
    let content = Source { name: test.name.into(), video: Track { url: sel.video.uri.clone(), sidx: None }, video_alternates: Vec::new(), audio, pssh: title.pssh.clone(), license: Box::new(license) };
    let no_audio = omniplay::userenv::flag(omniplay::userenv::NO_AUDIO);
    let inject = match std::env::var("NFVIEW_INJECT_DECODE_ERR") {
        Ok(v) => v.split(',').filter(|s| !s.trim().is_empty()).map(|s| s.trim().parse()).collect::<Result<Vec<u32>, _>>()?,
        Err(_) => Vec::new(),
    };
    if !inject.is_empty() {
        eprintln!("[test-hls] injecting decode errors at video fragments {inject:?}");
    }
    // Without the CDM path (Windows): 1 error line, exit 1, as before (REQ-XPL-030).
    omniplay::cdm::check_or_exit(&content);
    let (engine, view) = Engine::start(Options { limit_secs: secs, no_audio, inject_decode_err: inject, content })?;

    // Subtitle playlists: read in the ui's background thread. A track whose playlist cannot
    // be read is left out of the menu.
    let list = move || -> Vec<SubSource> {
        let agent = testcontent::agent();
        let mut out = Vec::new();
        for (lang, forced, url) in subs {
            match hls::subtitle_segments(&agent, &url) {
                Ok(segs) => {
                    eprintln!("[test-hls] subtitle {lang}: {} segments", segs.len());
                    out.push(SubSource { name: lang.clone(), lang, forced, kind: omniplay::player_next::SubKind::Regular, src: SubSrc::Segments(segs) });
                }
                Err(e) => eprintln!("[test-hls] warning: subtitle playlist {lang} not read ({e:#})"),
            }
        }
        out
    };
    let cfg = ui::Config {
        title: "omniplay test-hls".into(),
        bar_title: ui::BarTitle::movie(if test.name == "angel-hls" { "Angel One" } else { test.name }),
        subs: Vec::new(),
        subs_later: Some(Box::new(list)),
        sub_lang: sub_lang.unwrap_or_default(),
        sub_memory: None,
        audio: langs,
        sub_bg_opacity: omniplay::subs_render::bg_opacity(None),
        test_content: true,
        // A failed play closes the window after the message (REQ-PLAY-087), exit code 1 below.
        exit_on_error: true,
        episodes: None,
        intro: None,
        recap: None,
    };
    let res = ui::run(view, cfg);
    // Stop the engine and wait until the CDM thread has dropped the Cdm (DEF-EXIT-SEGV).
    let report = engine.finish();
    print!("{report}");
    res?;
    if let Some(e) = report.error {
        bail!("playback stopped: {e}");
    }
    Ok(())
}
