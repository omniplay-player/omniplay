//! test-play [secs] [--sub-lang <lang>] [--subs <file.vtt>]...: Sintel 1080p video + English
//! audio, video synced to the audio clock, with the full playback screen (`ui`).
//! Subtitles: the Sintel manifest tracks, plus each `--subs` file (language = file stem).
//! The default language is `--sub-lang`, else `NFVIEW_SUB_LANG`, else `zh-Hant`.
//! Env: NFVIEW_NO_AUDIO=1 (monotonic clock), NFVIEW_INJECT_DECODE_ERR=<fragment no.,...>,
//! NFVIEW_UI_LAYOUT=1 (print control bar widget rectangles, for test automation).

use anyhow::{anyhow, bail, Context, Result};
use nfplay::engine::{Engine, Options};
use nfplay::testcontent;
use nfplay::ui::{self, SubSource, SubSrc};
use std::path::PathBuf;

const DEFAULT_SUB_LANG: &str = "zh-Hant";

pub fn run(args: &[String]) -> Result<()> {
    let mut secs = 60.0;
    let mut sub_lang = std::env::var("NFVIEW_SUB_LANG").ok().filter(|s| !s.is_empty());
    let mut files: Vec<PathBuf> = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--sub-lang" => sub_lang = Some(it.next().ok_or_else(|| anyhow!("--sub-lang needs a value"))?.clone()),
            "--subs" => files.push(it.next().ok_or_else(|| anyhow!("--subs needs a file"))?.into()),
            _ if !a.starts_with("--") => secs = a.parse().with_context(|| format!("bad secs: {a}"))?,
            _ => bail!("unknown option: {a}"),
        }
    }
    let mut external = Vec::new();
    for f in &files {
        if !f.is_file() {
            bail!("--subs: not a file: {}", f.display());
        }
        let lang = f.file_stem().and_then(|s| s.to_str()).ok_or_else(|| anyhow!("--subs: no file name: {}", f.display()))?;
        external.push(SubSource { lang: lang.to_string(), forced: false, src: SubSrc::File(f.clone()) });
    }

    let inject = match std::env::var("NFVIEW_INJECT_DECODE_ERR") {
        Ok(v) => v.split(',').filter(|s| !s.trim().is_empty()).map(|s| s.trim().parse()).collect::<Result<Vec<u32>, _>>()?,
        Err(_) => Vec::new(),
    };
    if !inject.is_empty() {
        eprintln!("[test-play] injecting decode errors at video fragments {inject:?}");
    }
    let no_audio = std::env::var("NFVIEW_NO_AUDIO").is_ok_and(|v| v == "1");
    let (engine, view) = Engine::start(Options { limit_secs: secs, no_audio, inject_decode_err: inject })?;

    // The engine threads are already downloading; the manifest only lists the subtitles.
    let mut subs: Vec<SubSource> = match testcontent::text_tracks() {
        Ok(t) => t.into_iter().map(|t| SubSource { lang: t.lang, forced: t.forced, src: SubSrc::Url(t.url) }).collect(),
        Err(e) => {
            eprintln!("[test-play] warning: cannot read the Sintel manifest ({e:#}); only --subs files are listed");
            Vec::new()
        }
    };
    subs.extend(external);
    let cfg = ui::Config {
        title: "nfview test-play".into(),
        subs,
        sub_lang: sub_lang.unwrap_or_else(|| DEFAULT_SUB_LANG.into()),
        audio: vec!["en".into()],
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
