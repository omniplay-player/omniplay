//! browse: home, details, seasons and episodes, search in a window (B3), and playback from the
//! details page in the same window (B3-PLAY).
//! `--fake <dir>` reads a fake catalog (tests/fixtures/browse) and sends nothing to Netflix;
//! every fake title plays the public Sintel test content with its subtitle tracks.
//! Without `--fake`, the real catalog with the logged-in account (qa only). Playback then uses
//! one `Msl` for the whole program (handshake at the first playback, on the catalog's `Site`).
//! `--sub-bg-opacity <0-100>`: subtitle box opacity in percent (default OMNIPLAY_SUB_BG_OPACITY, else 0).
//! Env: OMNIPLAY_SUB_LANG, OMNIPLAY_SUB_BG_OPACITY, OMNIPLAY_NO_AUDIO=1 (the old NFVIEW_ names
//! still work, see `userenv`); development: NFVIEW_UI_SCRIPT (see `browse::parse_script`),
//! NFVIEW_INJECT_NET_ERR (see `netinject`).
//! Exit code: 0 after the window closes, 1 on an error, 130 after Ctrl-C or SIGTERM.
use super::play::{fake_config, ui_config, user_error};
use anyhow::{anyhow, bail, Context, Result};
use omniplay::browse::{self, FakeFail, FakeSource, Opened, Opener, Options, Service, Services, Source};
use omniplay::catalog::Catalog;
use omniplay::msl::{self, Cookies, Msl, Site};
use omniplay::service::{ServiceId, TitleKey};
use omniplay::{netflix, playreport, poster, testcontent};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

const USAGE: &str = "usage: omniplay browse [--fake <dir> [--fake-delay-ms <n>] [--fake-fail <op>:<from_s>:<to_s>]...] [--cache-dir <dir>] [--sub-bg-opacity <0-100>]\n\
  --fake-fail ops: home row details seasons episodes search continue all";

pub fn run(args: &[String]) -> Result<()> {
    omniplay::netinject::init();
    let mut fake: Option<PathBuf> = None;
    let mut delay: Option<u64> = None;
    let mut fails = Vec::new();
    let mut cache_dir: Option<PathBuf> = None;
    let mut opacity: Option<String> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| anyhow!("{a} needs a value\n{USAGE}"));
        match a.as_str() {
            "--fake" => fake = Some(PathBuf::from(val()?)),
            "--fake-delay-ms" => delay = Some(val()?.parse().context("--fake-delay-ms")?),
            "--fake-fail" => fails.push(FakeFail::parse(val()?)?),
            "--cache-dir" => cache_dir = Some(PathBuf::from(val()?)),
            "--sub-bg-opacity" => opacity = Some(val()?.clone()),
            _ => bail!("unknown option {a}\n{USAGE}"),
        }
    }
    let opacity = omniplay::subs_render::bg_opacity(opacity.as_deref());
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
            (Arc::new(f), Arc::new(move |key: &TitleKey| fake_open(key, opacity)))
        }
        None => {
            if delay.is_some() || !fails.is_empty() {
                bail!("--fake-delay-ms and --fake-fail need --fake\n{USAGE}");
            }
            let cookies = Cookies::load()?;
            let site = msl::shared(Site::fetch(&cookies)?);
            (Arc::new(Catalog::new(cookies.clone(), site.clone())), netflix_opener(cookies, site, opacity))
        }
    };
    eprintln!("[browse] poster cache {}", posters.cache_dir.display());
    // One service now (TD-MULTISRC): the fake catalog stands in for Netflix.
    let services = Services::from([(ServiceId::Netflix, Service { source: src, opener })]);
    let res = browse::run(services, Options { posters, title: "omniplay 瀏覽".into() });
    if browse::interrupt::interrupted() {
        // The window has closed and every engine is finished (CDM threads joined), so exit() is safe.
        eprintln!("interrupted");
        std::process::exit(browse::interrupt::EXIT);
    }
    res
}

/// `--fake`: every title plays Sintel (public test content, no Netflix request) with its
/// subtitle tracks. Progress reports are only written to the log.
fn fake_open(key: &TitleKey, opacity: u8) -> Result<Opened> {
    let id = &key.id;
    eprintln!("[browse] fake play id={id}: sintel");
    let source = testcontent::sintel().source();
    let audio = source.audio.iter().map(|a| a.name.clone()).collect();
    let cfg = fake_config(format!("omniplay browse {id}"), audio, opacity);
    Ok(Opened { source, cfg, link: playreport::Link::fake() })
}

/// Real account: `netflix::open_title` with one `Msl` for the whole program, made at the
/// first playback on the catalog's shared `Site`. Errors as `omniplay play`.
fn netflix_opener(cookies: Cookies, site: Arc<RwLock<Site>>, opacity: u8) -> Opener {
    let shared: Mutex<Option<Arc<Msl>>> = Mutex::new(None);
    Arc::new(move |key: &TitleKey| {
        let id = key.netflix_id().ok_or_else(|| anyhow!("無法播放這部影片。"))?;
        let msl = {
            let mut g = shared.lock().unwrap_or_else(|e| e.into_inner());
            match &*g {
                Some(m) => m.clone(),
                None => {
                    eprintln!("site ok; MSL handshake...");
                    let m = Arc::new(Msl::handshake(cookies.clone(), site.clone()).map_err(|e| user_error(e, "無法建立播放連線。請檢查網路後重新播放。"))?);
                    eprintln!("handshake ok");
                    *g = Some(m.clone());
                    m
                }
            }
        };
        let (source, title, ids) = netflix::open_title(msl.clone(), id).map_err(|e| user_error(e.detail, e.message))?;
        let audio = source.audio.iter().map(|a| a.name.clone()).collect();
        let cfg = ui_config(&title, audio, opacity);
        let ui_version = msl::read_site(&site).ui_version.clone();
        Ok(Opened { source, cfg, link: playreport::Link::netflix(msl, ids, ui_version) })
    })
}
