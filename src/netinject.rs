//! Test-only network fault injection: NFVIEW_INJECT_NET_ERR=<start s>:<duration s>[:<scope>] (G6-SEEK).
//!
//! Seconds count from `init()` (called at the start of `test-seek` and `test-play`). In the
//! window [start, start + duration) every `check` for a listed scope returns an error, so
//! the caller takes its normal network-error path. Scopes: `all` (default), `media`, `msl`,
//! `catalog`, comma separated. A value that does not parse prints one warning and is ignored.
//! Without `init()`, or without the variable, `check` never fails.

use anyhow::{bail, Result};
use std::sync::OnceLock;
use std::time::Instant;

pub const ENV: &str = "NFVIEW_INJECT_NET_ERR";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Video and audio downloads, Range reconnects included.
    Media,
    /// MSL requests (manifest, license).
    Msl,
    /// Catalog API.
    Catalog,
}

impl Scope {
    fn name(self) -> &'static str {
        match self {
            Scope::Media => "media",
            Scope::Msl => "msl",
            Scope::Catalog => "catalog",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Window {
    start: f64,
    dur: f64,
    scopes: Vec<Scope>,
}

impl Window {
    fn hits(&self, elapsed: f64, scope: Scope) -> bool {
        elapsed >= self.start && elapsed < self.start + self.dur && self.scopes.contains(&scope)
    }
}

static CFG: OnceLock<(Instant, Option<Window>)> = OnceLock::new();

fn parse(s: &str) -> Result<Window> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        bail!("expected <start>:<duration>[:<scope>]");
    }
    let num = |p: &str, what: &str| -> Result<f64> {
        match p.trim().parse::<f64>() {
            Ok(v) if v.is_finite() && v >= 0.0 => Ok(v),
            _ => bail!("bad {what} {p:?}"),
        }
    };
    let (start, dur) = (num(parts[0], "start")?, num(parts[1], "duration")?);
    let mut scopes = Vec::new();
    for name in parts.get(2).copied().unwrap_or("all").split(',') {
        match name.trim() {
            "all" => scopes.extend([Scope::Media, Scope::Msl, Scope::Catalog]),
            "media" => scopes.push(Scope::Media),
            "msl" => scopes.push(Scope::Msl),
            "catalog" => scopes.push(Scope::Catalog),
            x => bail!("unknown scope {x:?} (all, media, msl, catalog)"),
        }
    }
    Ok(Window { start, dur, scopes })
}

/// Start the clock and read `NFVIEW_INJECT_NET_ERR`. Later calls do nothing.
pub fn init() {
    CFG.get_or_init(|| {
        let w = std::env::var(ENV).ok().filter(|v| !v.trim().is_empty()).and_then(|v| match parse(&v) {
            Ok(w) => {
                let names: Vec<&str> = w.scopes.iter().map(|s| s.name()).collect();
                eprintln!("[netinject] network errors from {:.1} s for {:.1} s, scope {}", w.start, w.dur, names.join(","));
                Some(w)
            }
            Err(e) => {
                eprintln!("[netinject] warning: {ENV}={v:?} ignored: {e:#}");
                None
            }
        });
        (Instant::now(), w)
    });
}

/// Err(`injected network error (<scope>)`) inside the injection window for `scope`.
pub fn check(scope: Scope) -> Result<()> {
    if let Some((t0, Some(w))) = CFG.get()
        && w.hits(t0.elapsed().as_secs_f64(), scope)
    {
        bail!("injected network error ({})", scope.name());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_formats() {
        let all = vec![Scope::Media, Scope::Msl, Scope::Catalog];
        assert_eq!(parse("20:30").unwrap(), Window { start: 20.0, dur: 30.0, scopes: all.clone() });
        assert_eq!(parse(" 1.5:2:all ").unwrap().scopes, all);
        assert_eq!(parse("0:5:media").unwrap(), Window { start: 0.0, dur: 5.0, scopes: vec![Scope::Media] });
        assert_eq!(parse("3:4:msl,catalog").unwrap().scopes, vec![Scope::Msl, Scope::Catalog]);
    }

    #[test]
    fn parse_errors() {
        for bad in ["", "20", "20:", ":30", "a:30", "20:b", "-1:30", "20:-5", "20:30:disk", "20:30:media,", "1:2:3:4", "inf:3", "NaN:3"] {
            assert!(parse(bad).is_err(), "{bad:?} should not parse");
        }
    }

    #[test]
    fn window_and_scope() {
        let w = parse("10:20:media").unwrap();
        assert!(!w.hits(9.99, Scope::Media));
        assert!(w.hits(10.0, Scope::Media));
        assert!(w.hits(29.99, Scope::Media));
        assert!(!w.hits(30.0, Scope::Media));
        assert!(!w.hits(15.0, Scope::Msl));
        assert!(!w.hits(15.0, Scope::Catalog));
        let w = parse("10:20").unwrap();
        assert!(w.hits(15.0, Scope::Msl) && w.hits(15.0, Scope::Catalog) && w.hits(15.0, Scope::Media));
        // Zero duration never hits.
        assert!(!parse("10:0").unwrap().hits(10.0, Scope::Media));
    }

    #[test]
    fn check_without_init_passes() {
        // CFG is not set in this test process unless another test called init();
        // none does, so check never fails.
        assert!(check(Scope::Media).is_ok());
    }
}
