//! test-poster: fetch, decode and cache poster images without a window (B2).
//! Calls `get` for each image in argument order, waits until each one is Ready or Failed,
//! then prints one line per image and the cache totals.
//! NFVIEW_INJECT_NET_ERR=<start s>:<duration s>:catalog fails http(s) downloads (see `netinject`).
use anyhow::{anyhow, bail, Context, Result};
use omniplay::poster::{Config, Key, Posters, State};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const USAGE: &str = "usage: omniplay test-poster [--cache-dir <dir>] [--disk-limit-mib <n>] [--mem-limit-mib <n>] \
[--allow-http] <video_id>:<w>x<h>=<https url|file>...";

fn parse_item(s: &str) -> Result<(Key, String)> {
    let bad = || anyhow!("bad image {s:?}\n{USAGE}");
    let (k, src) = s.split_once('=').ok_or_else(bad)?;
    let (id, wh) = k.split_once(':').ok_or_else(bad)?;
    let (w, h) = wh.split_once('x').ok_or_else(bad)?;
    let key = Key { video_id: id.parse().map_err(|_| bad())?, width: w.parse().map_err(|_| bad())?, height: h.parse().map_err(|_| bad())? };
    Ok((key, src.to_string()))
}

pub fn run(args: &[String]) -> Result<()> {
    omniplay::netinject::init();
    let mut cfg = Config { allow_files: true, ..Config::default() };
    // Fake data mode (REQ-CLI-063): not the real poster cache unless --cache-dir.
    if let Some(c) = omniplay::userenv::state_dirs().cache {
        cfg.cache_dir = c.join("posters");
    }
    let mut items = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| anyhow!("{a} needs a value\n{USAGE}"));
        match a.as_str() {
            "--cache-dir" => cfg.cache_dir = PathBuf::from(val()?),
            "--disk-limit-mib" => cfg.disk_limit = val()?.parse::<u64>().context("--disk-limit-mib")? << 20,
            "--mem-limit-mib" => cfg.mem_limit = val()?.parse::<u64>().context("--mem-limit-mib")? << 20,
            "--allow-http" => cfg.allow_http = true,
            _ if a.starts_with("--") => bail!("unknown option {a}\n{USAGE}"),
            _ => items.push(parse_item(a)?),
        }
    }
    if items.is_empty() {
        bail!("{USAGE}");
    }
    println!(
        "cache dir {} disk limit {} mem limit {}",
        cfg.cache_dir.display(),
        cfg.disk_limit,
        cfg.mem_limit
    );
    let posters = Posters::new(cfg);
    let t0 = Instant::now();
    let mut done: Vec<Option<String>> = vec![None; items.len()];
    while done.iter().any(Option::is_none) {
        for (i, (key, src)) in items.iter().enumerate() {
            if done[i].is_some() {
                continue;
            }
            done[i] = match posters.get(*key, src) {
                State::Loading => None,
                State::Ready(img) => Some(format!("ready {}x{} rgba {} bytes", img.width, img.height, img.rgba.len())),
                State::Failed => Some("failed".into()),
            };
        }
        if t0.elapsed() > Duration::from_secs(120) {
            bail!("timeout after 120 s");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    for ((key, _), r) in items.iter().zip(&done) {
        println!("{key} {}", r.as_deref().unwrap_or("-"));
    }
    let s = posters.stats();
    let ready = done.iter().filter(|r| r.as_deref().is_some_and(|r| r.starts_with("ready"))).count();
    println!(
        "result ready={ready} failed={} ms={} | mem bytes={} items={} disk bytes={} files={}",
        items.len() - ready,
        t0.elapsed().as_millis(),
        s.mem_bytes,
        s.mem_items,
        s.disk_bytes,
        s.disk_files
    );
    Ok(())
}
