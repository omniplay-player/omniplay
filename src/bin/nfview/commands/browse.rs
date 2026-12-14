//! browse: home, details, seasons and episodes, search in a window (B3).
//! `--fake <dir>` reads a fake catalog (tests/fixtures/browse) and sends nothing to Netflix.
//! Without `--fake`, the real catalog with the logged-in account (qa only).
use anyhow::{anyhow, bail, Context, Result};
use nfplay::browse::{self, FakeFail, FakeSource, Options, Source};
use nfplay::catalog::Catalog;
use nfplay::msl::{self, Cookies, Site};
use nfplay::poster;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const USAGE: &str = "usage: nfview browse [--fake <dir> [--fake-delay-ms <n>] [--fake-fail <op>:<from_s>:<to_s>]...] [--cache-dir <dir>]\n\
  --fake-fail ops: home row details seasons episodes search continue all";

pub fn run(args: &[String]) -> Result<()> {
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
    let src: Arc<dyn Source> = match fake {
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
            Arc::new(f)
        }
        None => {
            if delay.is_some() || !fails.is_empty() {
                bail!("--fake-delay-ms and --fake-fail need --fake\n{USAGE}");
            }
            let cookies = Cookies::load()?;
            let site = Site::fetch(&cookies)?;
            Arc::new(Catalog::new(cookies, msl::shared(site)))
        }
    };
    eprintln!("[browse] poster cache {}", posters.cache_dir.display());
    browse::run(src, Options { posters, title: "nfview 瀏覽".into() })
}
