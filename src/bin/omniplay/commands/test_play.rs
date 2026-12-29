//! test-play [secs] [--content sintel|angel] [--sub-lang <lang>] [--subs <file.vtt>]... [--sub-bg-opacity <0-100>]:
//! public test content with the full playback screen (`ui`), video synced to the audio clock.
//! `sintel` (default): Sintel 1080p + English audio. `angel`: Shaka Angel One, 5 audio
//! languages (audio track switch test, REQ-PLAY-060, 061).
//! Subtitles: the Sintel manifest tracks (sintel only), plus each `--subs` file (language = file stem).
//! The default language is `--sub-lang`, else `OMNIPLAY_SUB_LANG`, else `zh-Hant`.
//! Subtitle box opacity in percent: `--sub-bg-opacity`, else `OMNIPLAY_SUB_BG_OPACITY`, else 0.
//! Env: OMNIPLAY_NO_AUDIO=1 (monotonic clock), NFVIEW_INJECT_DECODE_ERR=<fragment no.,...>,
//! NFVIEW_UI_LAYOUT=1 (print control bar widget rectangles, for test automation),
//! NFVIEW_INJECT_NET_ERR=<start s>:<duration s>[:<scope>] (see `netinject`),
//! NFVIEW_UI_SCRIPT="<secs>:<action>;..." (test input: key=<name>, menu=subs|audio,
//! sub=<lang>|off, seek=<secs>, track=<lang>, shot=<file.png>; see `ui::parse_script`),
//! NFVIEW_SUBS_LIST_DELAY_MS=<ms> (wait before the manifest download of the subtitle list,
//! to test a slow network).
//! A playback error is shown for `ui::ERROR_EXIT_AFTER`, then the window closes: stderr gets
//! `playback stopped: <message>`, exit code 1 (REQ-PLAY-087).
//! The manifest is read in a background thread after the window opens; `--subs` files are
//! checked at start (at most 10 MiB).

use anyhow::{anyhow, bail, Context, Result};
use omniplay::engine::{Engine, Options};
use omniplay::testcontent;
use omniplay::ui::{self, SubSource, SubSrc};
use std::path::PathBuf;
use std::time::Duration;

pub fn run(args: &[String]) -> Result<()> {
    omniplay::netinject::init();
    let mut secs = 60.0;
    let mut sub_lang = omniplay::userenv::var(omniplay::userenv::SUB_LANG);
    let mut files: Vec<PathBuf> = Vec::new();
    let mut content_name = "sintel".to_string();
    let mut opacity: Option<String> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--sub-lang" => sub_lang = Some(it.next().ok_or_else(|| anyhow!("--sub-lang needs a value"))?.clone()),
            "--content" => content_name = it.next().ok_or_else(|| anyhow!("--content needs sintel or angel"))?.clone(),
            "--sub-bg-opacity" => opacity = Some(it.next().ok_or_else(|| anyhow!("--sub-bg-opacity needs a value"))?.clone()),
            "--subs" => files.push(it.next().ok_or_else(|| anyhow!("--subs needs a file"))?.into()),
            _ if !a.starts_with("--") => secs = a.parse().with_context(|| format!("bad secs: {a}"))?,
            _ => bail!("unknown option: {a}"),
        }
    }
    let opacity = omniplay::subs_render::bg_opacity(opacity.as_deref());
    let mut external = Vec::new();
    for f in &files {
        ui::check_sub_file(f).context("--subs")?;
        let lang = f.file_stem().and_then(|s| s.to_str()).ok_or_else(|| anyhow!("--subs: no file name: {}", f.display()))?;
        external.push(SubSource { lang: lang.to_string(), name: lang.to_string(), forced: false, kind: omniplay::player_next::SubKind::Regular, src: SubSrc::File(f.clone()) });
    }

    let inject = match std::env::var("NFVIEW_INJECT_DECODE_ERR") {
        Ok(v) => v.split(',').filter(|s| !s.trim().is_empty()).map(|s| s.trim().parse()).collect::<Result<Vec<u32>, _>>()?,
        Err(_) => Vec::new(),
    };
    if !inject.is_empty() {
        eprintln!("[test-play] injecting decode errors at video fragments {inject:?}");
    }
    let no_audio = omniplay::userenv::flag(omniplay::userenv::NO_AUDIO);
    let content = match content_name.as_str() {
        "sintel" => testcontent::sintel(),
        "angel" => testcontent::angel()?,
        x => bail!("--content {x}: use sintel or angel"),
    };
    let sintel = content.name == "sintel";
    let audio: Vec<String> = content.audio.iter().map(|t| t.lang.clone()).collect();
    eprintln!("[test-play] content={} audio tracks: {}", content.name, audio.join(" "));
    let source = content.source();
    // Without the CDM path (Windows): 1 error line, exit 1, as before (REQ-XPL-030).
    omniplay::cdm::check_or_exit(&source);
    let (engine, view) = Engine::start(Options { limit_secs: secs, no_audio, inject_decode_err: inject, content: source })?;

    // The engine threads are already downloading; the manifest only lists the subtitles.
    // It is read in the ui's background thread, so a slow network does not hold the window.
    let delay = std::env::var("NFVIEW_SUBS_LIST_DELAY_MS").ok().and_then(|v| v.parse().ok()).map(Duration::from_millis);
    let manifest_subs = move || -> Vec<SubSource> {
        let t0 = std::time::Instant::now();
        if let Some(d) = delay {
            eprintln!("[test-play] NFVIEW_SUBS_LIST_DELAY_MS: waiting {} ms before the manifest download", d.as_millis());
            std::thread::sleep(d);
        }
        let r = testcontent::text_tracks();
        eprintln!("[test-play] subtitle list read in {:.0} ms", t0.elapsed().as_secs_f64() * 1000.0);
        match r {
            Ok(t) => t.into_iter().map(|t| SubSource { name: t.lang.clone(), lang: t.lang, forced: t.forced, kind: omniplay::player_next::SubKind::Regular, src: SubSrc::Url(t.url) }).collect(),
            Err(e) => {
                eprintln!("[test-play] warning: cannot read the Sintel manifest ({e:#}); only --subs files are listed");
                Vec::new()
            }
        }
    };
    let cfg = ui::Config {
        title: "omniplay test-play".into(),
        bar_title: ui::BarTitle::movie(if sintel { "Sintel" } else { "Angel One" }),
        subs: external,
        subs_later: if sintel { Some(Box::new(manifest_subs)) } else { None },
        sub_lang: sub_lang.unwrap_or_else(omniplay::ui::sub_lang),
        sub_memory: None,
        audio,
        sub_bg_opacity: opacity,
        test_content: true,
        // A failed play closes the window after the message (REQ-PLAY-087), exit code 1 below.
        exit_on_error: true,
        episodes: None,
        intro: None,
        recap: None,
    };
    let res = ui::run(view, cfg);
    // Stop the engine and wait until the CDM thread has dropped the Cdm before main
    // returns (DEF-EXIT-SEGV). Runs on every path: end, window closed, error.
    let report = engine.finish();
    print!("{report}");
    res?;
    if let Some(e) = report.error {
        bail!("playback stopped: {e}");
    }
    Ok(())
}
