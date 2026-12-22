//! Test-only network fault injection: NFVIEW_INJECT_NET_ERR=<start s>:<duration s>[:<scope>] (G6-SEEK).
//!
//! Seconds count from `init()` (called at the start of `test-seek` and `test-play`). In the
//! window [start, start + duration) every `check` for a listed scope returns an error, so
//! the caller takes its normal network-error path. Scopes: `all` (default), `media`, `msl`,
//! `catalog`, `catalog.netflix`, `catalog.disney`, comma separated. A value that does not parse
//! (an unknown service id too) prints one warning and is ignored.
//! - `catalog`: the checks inside the Netflix catalog (`catalog::inject_check`, with its retries).
//! - `catalog.<service id>` (M2, `docs/multiservice/plan.md` 9): every catalog request of that
//!   service in the browse window (`check_catalog`, applied by `browse::inject`), fake catalogs too.
//!
//! Without `init()`, or without the variable, `check` never fails.
//!
//! `NFVIEW_INJECT_EXPIRED=<resume|no-key|http-403>` (DEF-PAUSE-EXPIRE): an expired license once
//! per process (`take_expired`).

use crate::service::ServiceId;
use anyhow::{bail, Result};
use std::sync::atomic::{AtomicBool, Ordering};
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
    /// Every catalog request of one service (`catalog.<service id>`).
    CatalogOf(ServiceId),
}

impl Scope {
    fn name(self) -> String {
        match self {
            Scope::Media => "media".into(),
            Scope::Msl => "msl".into(),
            Scope::Catalog => "catalog".into(),
            Scope::CatalogOf(s) => format!("catalog.{}", s.name()),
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
            "catalog.netflix" => scopes.push(Scope::CatalogOf(ServiceId::Netflix)),
            "catalog.disney" => scopes.push(Scope::CatalogOf(ServiceId::Disney)),
            x => bail!("unknown scope {x:?} (all, media, msl, catalog, catalog.netflix, catalog.disney)"),
        }
    }
    Ok(Window { start, dur, scopes })
}

/// Start the clock and read `NFVIEW_INJECT_NET_ERR`. Later calls do nothing.
pub fn init() {
    CFG.get_or_init(|| {
        let w = std::env::var(ENV).ok().filter(|v| !v.trim().is_empty()).and_then(|v| match parse(&v) {
            Ok(w) => {
                let names: Vec<String> = w.scopes.iter().map(|s| s.name()).collect();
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

/// Err(`injected network error (catalog.<service id>)`) inside the injection window for the
/// catalog of `service` (`catalog.<service id>` only; `catalog` keeps its meaning).
pub fn check_catalog(service: ServiceId) -> Result<()> {
    check(Scope::CatalogOf(service))
}

// ---- license expiry (DEF-PAUSE-EXPIRE) ----------------------------------------

/// Test-only: `NFVIEW_INJECT_EXPIRED=<kind>` makes the first playback of the process see an
/// expired license once (`take_expired`), so the reopen after expiry can be tested without
/// waiting hours. The playback after the reopen gets no injection.
pub const EXPIRED_ENV: &str = "NFVIEW_INJECT_EXPIRED";

/// The kinds of `NFVIEW_INJECT_EXPIRED`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expired {
    /// `resume`: the next resume after a pause finds the license expired (condition A).
    Resume,
    /// `no-key`: after the first decoded frame, the next video fragment fails with status 2.
    NoKey,
    /// `http-403`: after the first fragment downloaded in full, the next request gets 403.
    Http403,
}

fn parse_expired(s: &str) -> Result<Expired> {
    match s.trim() {
        "resume" => Ok(Expired::Resume),
        "no-key" => Ok(Expired::NoKey),
        "http-403" => Ok(Expired::Http403),
        x => bail!("unknown kind {x:?} (resume, no-key, http-403)"),
    }
}

/// The kind set in the environment (read once; a value that does not parse: one warning).
static EXPIRED: OnceLock<Option<Expired>> = OnceLock::new();
/// The injection was used (once per process).
static EXPIRED_USED: AtomicBool = AtomicBool::new(false);

fn expired_kind() -> Option<Expired> {
    *EXPIRED.get_or_init(|| {
        let v = std::env::var(EXPIRED_ENV).ok().filter(|v| !v.trim().is_empty())?;
        match parse_expired(&v) {
            Ok(k) => {
                eprintln!("[netinject] license expiry injection: {}", v.trim());
                Some(k)
            }
            Err(e) => {
                eprintln!("[netinject] warning: {EXPIRED_ENV}={v:?} ignored: {e:#}");
                None
            }
        }
    })
}

/// True when `NFVIEW_INJECT_EXPIRED` is `kind` and the injection was not used yet: it is used
/// now (true once per process).
pub fn take_expired(kind: Expired) -> bool {
    take_once(expired_kind(), kind, &EXPIRED_USED)
}

fn take_once(set: Option<Expired>, kind: Expired, used: &AtomicBool) -> bool {
    set == Some(kind) && !used.swap(true, Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expired_kinds() {
        assert_eq!(parse_expired("resume").unwrap(), Expired::Resume);
        assert_eq!(parse_expired(" no-key ").unwrap(), Expired::NoKey);
        assert_eq!(parse_expired("http-403").unwrap(), Expired::Http403);
        for bad in ["", "403", "nokey", "resume,no-key"] {
            assert!(parse_expired(bad).is_err(), "{bad:?} should not parse");
        }
        // Once per process, and only the kind that is set.
        let used = AtomicBool::new(false);
        assert!(!take_once(Some(Expired::Resume), Expired::NoKey, &used));
        assert!(take_once(Some(Expired::Resume), Expired::Resume, &used));
        assert!(!take_once(Some(Expired::Resume), Expired::Resume, &used));
        assert!(!take_once(None, Expired::Resume, &AtomicBool::new(false)));
    }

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
    fn catalog_of_service() {
        let w = parse("0:60:catalog.disney").unwrap();
        assert_eq!(w.scopes, vec![Scope::CatalogOf(ServiceId::Disney)]);
        assert!(w.hits(1.0, Scope::CatalogOf(ServiceId::Disney)));
        assert!(!w.hits(1.0, Scope::CatalogOf(ServiceId::Netflix)));
        // `catalog.<id>` does not reach the Netflix catalog's own check, and `catalog` keeps
        // its meaning: only that check, not the per-service one.
        assert!(!w.hits(1.0, Scope::Catalog));
        let w = parse("0:60:catalog").unwrap();
        assert!(w.hits(1.0, Scope::Catalog));
        assert!(!w.hits(1.0, Scope::CatalogOf(ServiceId::Netflix)) && !w.hits(1.0, Scope::CatalogOf(ServiceId::Disney)));
        // `all` stays media, msl and catalog.
        assert_eq!(parse("0:60").unwrap().scopes, vec![Scope::Media, Scope::Msl, Scope::Catalog]);
        assert_eq!(parse("0:60:catalog.netflix,msl").unwrap().scopes, vec![Scope::CatalogOf(ServiceId::Netflix), Scope::Msl]);
        assert_eq!(Scope::CatalogOf(ServiceId::Disney).name(), "catalog.disney");
        // An unknown service id: the whole value is refused (one warning at `init`).
        for bad in ["0:60:catalog.foo", "0:60:catalog.", "0:60:catalog.disney,catalog.hulu", "0:60:disney"] {
            assert!(parse(bad).is_err(), "{bad:?} should not parse");
        }
    }

    #[test]
    fn check_without_init_passes() {
        // CFG is not set in this test process unless another test called init();
        // none does, so check never fails.
        assert!(check(Scope::Media).is_ok());
    }
}
