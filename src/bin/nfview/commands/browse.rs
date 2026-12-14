//! browse: home, details, seasons and episodes, search in a window (B3), and playback from the
//! details page in the same window (B3-PLAY).
//! `--fake <dir>` reads a fake catalog (tests/fixtures/browse) and sends nothing to Netflix;
//! every fake title plays the public Sintel test content.
//! Without `--fake`, the real catalog with the logged-in account (qa only). Playback then uses
//! one `Msl` for the whole program (handshake at the first playback, on the catalog's `Site`).
//! Env: NFVIEW_UI_SCRIPT (see `browse::parse_script`), NFVIEW_SUB_LANG, NFVIEW_NO_AUDIO=1,
//! NFVIEW_INJECT_NET_ERR (see `netinject`).
//! Exit code: 0 after the window closes, 1 on an error, 130 after Ctrl-C or SIGTERM.
use super::play::{ui_config, user_error};
use anyhow::{anyhow, bail, Context, Result};
use nfplay::browse::{self, FakeFail, FakeSource, Opened, Opener, Options, Source};
use nfplay::catalog::Catalog;
use nfplay::msl::{self, Cookies, Msl, Site};
use nfplay::{netflix, playreport, poster, testcontent, ui};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

const USAGE: &str = "usage: nfview browse [--fake <dir> [--fake-delay-ms <n>] [--fake-fail <op>:<from_s>:<to_s>]...] [--cache-dir <dir>]\n\
  --fake-fail ops: home row details seasons episodes search continue all";

pub fn run(args: &[String]) -> Result<()> {
    nfplay::netinject::init();
    let mut fake: Option<PathBuf> = None;
    let mut delay: Option<u64> = None;
    let mut fails = Vec::new();
    let mut cache_dir: Option<PathBuf> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| anyhow!("{a} needs a value\n{USAGE}"));
        match a.as_str() {
            "--fake" => fake = Some(PathBuf::from(val()?)),
            "--fake-delay-ms" => delay = Some(val()?.parse().context("--fake-delay-ms")?),
            "--fake-fail" => fails.push(FakeFail::parse(val()?)?),
            "--cache-dir" => cache_dir = Some(PathBuf::from(val()?)),
            _ => bail!("unknown option {a}\n{USAGE}"),
        }
    }
    let mut posters = poster::Config::default();
    if let Some(d) = cache_dir {
        posters.cache_dir = d;
    }
    let (src, opener): (Arc<dyn Source>, Opener) = match fake {
        Some(dir) => {
            let mut f = FakeSource::load(&dir)?;
            if let Some(ms) = delay {
                f.delay = Duration::from_millis(ms);
            }
            f.fail.extend(fails);
            eprintln!("[browse] fake catalog {} rows={} delay_ms={} fail={:?}", dir.display(), f.row_count(), f.delay.as_millis(), f.fail);
            // Fake posters are local files or a local test server.
            posters.allow_files = true;
            posters.allow_http = true;
            (Arc::new(f), Arc::new(fake_open))
        }
        None => {
            if delay.is_some() || !fails.is_empty() {
                bail!("--fake-delay-ms and --fake-fail need --fake\n{USAGE}");
            }
            let cookies = Cookies::load()?;
            let site = msl::shared(Site::fetch(&cookies)?);
            (Arc::new(Catalog::new(cookies.clone(), site.clone())), netflix_opener(cookies, site))
        }
    };
    eprintln!("[browse] poster cache {}", posters.cache_dir.display());
    let res = browse::run(src, Options { posters, title: "nfview 瀏覽".into(), opener });
    if browse::interrupt::interrupted() {
        // The window has closed and every engine is finished (CDM threads joined), so exit() is safe.
        eprintln!("interrupted");
        std::process::exit(browse::interrupt::EXIT);
    }
    res
}

/// `--fake`: every title plays Sintel (public test content, no Netflix request). Progress
/// reports are only written to the log.
fn fake_open(id: u64) -> Result<Opened> {
    eprintln!("[browse] fake play id={id}: sintel");
    let source = testcontent::sintel().source();
    let audio = source.audio.iter().map(|a| a.name.clone()).collect();
    let cfg = ui::Config { title: format!("nfview browse {id}"), subs: Vec::new(), subs_later: None, sub_lang: String::new(), audio };
    Ok(Opened { source, cfg, link: playreport::Link::fake() })
}

/// Real account: `netflix::open_title` with one `Msl` for the whole program, made at the
/// first playback on the catalog's shared `Site`. Errors as `nfview play`.
fn netflix_opener(cookies: Cookies, site: Arc<RwLock<Site>>) -> Opener {
    let shared: Mutex<Option<Arc<Msl>>> = Mutex::new(None);
    Arc::new(move |id| {
        let msl = {
            let mut g = shared.lock().unwrap_or_else(|e| e.into_inner());
            match &*g {
                Some(m) => m.clone(),
                None => {
                    eprintln!("site ok; MSL handshake...");
                    let m = Arc::new(Msl::handshake(cookies.clone(), site.clone()).map_err(|e| user_error(e, "無法和 Netflix 建立播放連線。請檢查網路後重新播放。"))?);
                    eprintln!("handshake ok");
                    *g = Some(m.clone());
                    m
                }
            }
        };
        let (source, title, ids) = netflix::open_title(msl.clone(), id).map_err(|e| user_error(e.detail, e.message))?;
        let audio = source.audio.iter().map(|a| a.name.clone()).collect();
        let cfg = ui_config(&title, audio);
        let ui_version = msl::read_site(&site).ui_version.clone();
        Ok(Opened { source, cfg, link: playreport::Link::netflix(msl, ids, ui_version) })
    })
}
