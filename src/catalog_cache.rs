//! Catalog disk cache (M5, REQ-MSV-040, 044): title, id, rank, poster URL, fetch time.
//!
//! - One file per service and profile: `<catalog::cache_dir>/home.json` (P1 path, the profile id
//!   only as a hash). It is overwritten after each home page fetched with success.
//! - Content: a JSON array, one object per home title with exactly 5 fields: `title`, `id`,
//!   `rank` (`Row::rank` of its row), `poster` (URL without the query string, or null) and
//!   `fetched` (Unix seconds). No cookie, token, `authURL` or key; nothing else of the response.
//! - Write: a temporary file with the pid in its name, mode 0600, then `rename`. Directories 0700.
//! - Write: always to the directory of the profile the catalog uses now, also when it is not the
//!   profile remembered in `services.json`.
//! - Read: only when a service's login has expired, from the directory of the profile remembered
//!   in `services.json` (`remembered_dir`, lead #205 point 4). No remembered profile: no cache
//!   (never another profile's file, so a kids profile does not show an adult profile's titles).
//!   A cache older than `MAX_AGE_S` (7 days) is not used.
//! - Log lines name the service only (`service=<id>`), never a path (it holds the profile hash).

use crate::catalog::{self, Home, Image, Kind, Row, RowId, TitleRef};
use crate::service::ServiceId;
use crate::svcconfig::ServicesConfig;
use serde_json::{json, Value};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Cache file name in the profile directory.
pub const FILE: &str = "home.json";
/// Oldest cache that is still shown: 7 days.
pub const MAX_AGE_S: u64 = 7 * 24 * 3600;
/// `Row::context` of a row made from the cache.
pub const CONTEXT: &str = "cache";
/// Poster size of a cached title (the 16:9 tile of both services; the URL has no size).
const POSTER: (u32, u32) = (665, 375);

/// A home read from the cache, and its fetch time.
#[derive(Debug, Clone, PartialEq)]
pub struct Cached {
    /// Unix seconds.
    pub fetched: u64,
    pub home: Home,
}

pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The URL without its query string and fragment.
fn strip_query(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or("")
}

/// The cache content of `home`: one object per title, 5 fields each.
pub fn entries(home: &Home, fetched: u64) -> Value {
    let list: Vec<Value> = home
        .rows
        .iter()
        .flat_map(|r| r.items.iter().map(move |t| (r.rank, t)))
        .map(|(rank, t)| {
            json!({
                "title": t.title,
                "id": t.id,
                "rank": rank,
                "poster": t.poster.as_ref().map(|p| strip_query(&p.url)),
                "fetched": fetched,
            })
        })
        .collect();
    Value::Array(list)
}

/// Write the cache of `home` in `dir` (temporary file 0600, then rename; directories 0700).
pub fn write_at(dir: &Path, home: &Home, fetched: u64) -> std::io::Result<()> {
    crate::fsperm::dir(std::fs::DirBuilder::new().recursive(true), 0o700).create(dir)?;
    let data = serde_json::to_vec(&entries(home, fetched)).map_err(std::io::Error::other)?;
    let tmp = dir.join(format!(".{FILE}.{}.tmp", std::process::id()));
    let r = (|| {
        let mut f = crate::fsperm::open(std::fs::OpenOptions::new().write(true).create(true).truncate(true), 0o600).open(&tmp)?;
        f.write_all(&data)?;
        f.sync_all()?;
        std::fs::rename(&tmp, dir.join(FILE))
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

/// After a home page of `service` was fetched: overwrite the cache of the profile directory
/// `dir`. None: the profile is not known, nothing is written. Errors are logged only.
pub fn store(dir: Option<PathBuf>, service: ServiceId, home: &Home) {
    store_page(dir, service, "home", home);
}

/// `store` for a page of the browse window: `page` is `home` or a top bar page name
/// (`NavPage::name`, UX-NAV-DSN), in the log line only.
pub fn store_page(dir: Option<PathBuf>, service: ServiceId, page: &str, home: &Home) {
    let Some(dir) = dir else {
        eprintln!("[catalog_cache] service={} cache skipped: no profile id", service.name());
        return;
    };
    let n: usize = home.rows.iter().map(|r| r.items.len()).sum();
    match write_at(&dir, home, unix_now()) {
        Ok(()) => eprintln!("[catalog_cache] service={} page={page} wrote titles={n}", service.name()),
        Err(e) => eprintln!("[catalog_cache] service={} write failed: {}", service.name(), e.kind()),
    }
}

/// A home fetched while the profile changed (a switch between the start of the fetch and the
/// write): not written, so the cache of no profile gets the titles of another (#205 review).
pub fn skip_profile_changed(service: ServiceId) {
    eprintln!("[catalog_cache] service={} cache skipped: profile changed", service.name());
}

/// The cache file `file` as a home: rows grouped by `rank` (in rank order, titles in file
/// order), no row names. None: no file, not this format, or no title.
pub fn read(file: &Path) -> Option<Cached> {
    let v: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    let mut rows: Vec<Row> = Vec::new();
    let mut fetched = 0;
    for e in v.as_array()? {
        let id = e.get("id")?.as_str()?.to_string();
        let rank = usize::try_from(e.get("rank")?.as_u64()?).ok()?;
        fetched = fetched.max(e.get("fetched")?.as_u64()?);
        let poster = e.get("poster").and_then(Value::as_str).map(|u| Image { url: u.to_string(), width: POSTER.0, height: POSTER.1 });
        let t = TitleRef { id, kind: Kind::Unknown, title: e.get("title")?.as_str()?.to_string(), poster, runtime_s: None, bookmark_s: None, logo: None };
        match rows.iter_mut().find(|r| r.rank == rank) {
            Some(r) => r.items.push(t),
            None => rows.push(Row { rank, id: RowId { generation: 0, list_id: format!("cache-{rank}") }, context: CONTEXT.into(), name: String::new(), length: 0, items: vec![t] }),
        }
    }
    if rows.is_empty() {
        return None;
    }
    rows.sort_by_key(|r| r.rank);
    for r in &mut rows {
        r.length = r.items.len();
    }
    Some(Cached { fetched, home: Home { generation: 0, rows, billboard: None } })
}

/// The cache is new enough to show at `now`: at most `MAX_AGE_S` old (a time in the future
/// counts as new).
pub fn fresh(fetched: u64, now: u64) -> bool {
    now.saturating_sub(fetched) <= MAX_AGE_S
}

/// The cache directory of the profile of `service` remembered in the service settings file
/// `services` (`services.json`, P1). None: no remembered profile, or the file cannot be read.
pub fn remembered_dir(base: &Path, service: ServiceId, services: &Path) -> Option<PathBuf> {
    let cfg = ServicesConfig::load(services).ok()?;
    Some(catalog::cache_dir(base, service, cfg.profile(service)?))
}

/// The cache to show for `service` whose login expired, at `now`: the file of profile
/// directory `dir` (`remembered_dir`). None: no remembered profile, no cache, or older than
/// 7 days.
pub fn load(service: ServiceId, dir: Option<PathBuf>, now: u64) -> Option<Cached> {
    let Some(dir) = dir else {
        eprintln!("[catalog_cache] service={} read none: no remembered profile", service.name());
        return None;
    };
    let c = read(&dir.join(FILE));
    let line = match &c {
        Some(c) => format!("fetched={} age_s={} fresh={}", c.fetched, now.saturating_sub(c.fetched), fresh(c.fetched, now)),
        None => "none".into(),
    };
    eprintln!("[catalog_cache] service={} read {line}", service.name());
    c.filter(|c| fresh(c.fetched, now))
}

/// Local time of Unix seconds `t` as `YYYY-MM-DD HH:MM` (for the expired section).
#[cfg(unix)]
pub fn local_text(t: u64) -> String {
    let secs = libc::time_t::try_from(t).unwrap_or(0);
    // SAFETY: `localtime_r` writes only into `tm`; both pointers are valid for the call.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&secs, &mut tm) }.is_null() {
        return format!("{t}");
    }
    format!("{:04}-{:02}-{:02} {:02}:{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min)
}

/// Windows: build only (PUB-REPO). Same text as when `localtime_r` fails.
#[cfg(not(unix))]
pub fn local_text(t: u64) -> String {
    format!("{t}")
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn tdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("omniplay-m5-cache-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn title(id: &str, poster: Option<&str>) -> TitleRef {
        TitleRef {
            id: id.into(),
            kind: Kind::Show,
            title: format!("Title {id}"),
            poster: poster.map(|u| Image { url: u.into(), width: 665, height: 375 }),
            runtime_s: Some(100),
            bookmark_s: Some(10),
            logo: None,
        }
    }

    fn home() -> Home {
        let row = |rank: usize, items: Vec<TitleRef>| Row {
            rank,
            id: RowId { generation: 3, list_id: format!("L{rank}") },
            context: "queue".into(),
            name: "My row".into(),
            length: 40,
            items,
        };
        Home {
            generation: 3,
            rows: vec![
                row(5, vec![title("c", None)]),
                row(1, vec![title("a", Some("https://img.example/a.jpg?token=eyJabc&r=1")), title("b", Some("https://img.example/b.jpg#x"))]),
            ],
            billboard: None,
        }
    }

    /// Write, then read: 5 fields only, the poster URL without query string, 0600 and 0700.
    #[test]
    fn write_read_five_fields() {
        use std::os::unix::fs::PermissionsExt;
        let d = tdir("rw").join("netflix").join("0123456789abcdef");
        write_at(&d, &home(), 1_700_000_000).unwrap();
        let f = d.join(FILE);
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::metadata(&d).unwrap().permissions().mode() & 0o777, 0o700);
        let text = std::fs::read_to_string(&f).unwrap();
        for bad in ["eyJ", "token", "?", "#", "My row", "queue", "L1", "bookmark", "runtime"] {
            assert!(!text.contains(bad), "{bad} in {text}");
        }
        let v: Value = serde_json::from_str(&text).unwrap();
        let mut keys: Vec<String> = v.as_array().unwrap().iter().flat_map(|e| e.as_object().unwrap().keys().cloned()).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys, ["fetched", "id", "poster", "rank", "title"]);
        assert_eq!(v.as_array().unwrap().len(), 3);
        // No temporary file left.
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        let c = read(&f).unwrap();
        assert_eq!(c.fetched, 1_700_000_000);
        let ranks: Vec<usize> = c.home.rows.iter().map(|r| r.rank).collect();
        assert_eq!(ranks, [1, 5]);
        let ids: Vec<&str> = c.home.rows[0].items.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
        assert_eq!(c.home.rows[0].items[0].poster.as_ref().unwrap().url, "https://img.example/a.jpg");
        assert_eq!(c.home.rows[0].items[1].poster.as_ref().unwrap().url, "https://img.example/b.jpg");
        assert_eq!(c.home.rows[1].items[0].poster, None);
        assert_eq!(c.home.rows[0].length, 2);
        assert_eq!(c.home.rows[1].context, CONTEXT);
        // Overwrite: the new content only.
        let one = Home { generation: 1, rows: vec![home().rows[0].clone()], billboard: None };
        write_at(&d, &one, 1_700_000_100).unwrap();
        let c = read(&f).unwrap();
        assert_eq!((c.fetched, c.home.rows.len()), (1_700_000_100, 1));
        // Not this format, or empty: no cache.
        std::fs::write(&f, b"[]").unwrap();
        assert_eq!(read(&f), None);
        std::fs::write(&f, b"{\"test\":true}").unwrap();
        assert_eq!(read(&f), None);
        assert_eq!(read(&d.join("none.json")), None);
    }

    /// 7 days: fresh up to and including `MAX_AGE_S`, not after.
    #[test]
    fn seven_days() {
        let now = 1_800_000_000;
        assert!(fresh(now, now));
        assert!(fresh(now - MAX_AGE_S, now));
        assert!(!fresh(now - MAX_AGE_S - 1, now));
        assert!(!fresh(now - 8 * 24 * 3600, now));
        assert!(fresh(now + 60, now));
        let base = tdir("age");
        let d = base.join("disney").join("p1");
        write_at(&d, &home(), now - 6 * 24 * 3600).unwrap();
        assert!(load(ServiceId::Disney, Some(d.clone()), now).is_some());
        write_at(&d, &home(), now - 8 * 24 * 3600).unwrap();
        assert_eq!(load(ServiceId::Disney, Some(d.clone()), now), None);
        std::fs::remove_file(d.join(FILE)).unwrap();
        assert_eq!(load(ServiceId::Disney, Some(d), now), None);
    }

    /// lead #205 point 4: 2 profiles each have a cache; the remembered one is the older file:
    /// it is the one shown. No remembered profile (or no settings file): no cache at all.
    #[test]
    fn remembered_profile_only() {
        let base = tdir("remembered");
        let services = base.join("services.json");
        let now = unix_now();
        let kids = catalog::cache_dir(&base, ServiceId::Netflix, "PRF-KIDS");
        let adult = catalog::cache_dir(&base, ServiceId::Netflix, "PRF-ADULT");
        let one = Home { generation: 1, rows: vec![home().rows[0].clone()], billboard: None };
        write_at(&kids, &one, now - 3600).unwrap();
        write_at(&adult, &home(), now).unwrap();
        let t = SystemTime::now() - std::time::Duration::from_secs(3600);
        std::fs::File::options().write(true).open(kids.join(FILE)).unwrap().set_modified(t).unwrap();
        // No settings file, then no remembered profile of this service: no cache.
        assert_eq!(remembered_dir(&base, ServiceId::Netflix, &services), None);
        assert_eq!(load(ServiceId::Netflix, None, now), None);
        let mut cfg = ServicesConfig::default();
        cfg.set_profile(ServiceId::Disney, "PRF-ADULT");
        cfg.save(&services).unwrap();
        assert_eq!(remembered_dir(&base, ServiceId::Netflix, &services), None);
        // The remembered (older) profile.
        cfg.set_profile(ServiceId::Netflix, "PRF-KIDS");
        cfg.save(&services).unwrap();
        let dir = remembered_dir(&base, ServiceId::Netflix, &services);
        assert_eq!(dir, Some(kids.clone()));
        let c = load(ServiceId::Netflix, dir, now).unwrap();
        assert_eq!((c.fetched, c.home.rows.len()), (now - 3600, 1));
        // A remembered profile without a cache: no cache (not the other profile's).
        cfg.set_profile(ServiceId::Netflix, "PRF-NEW");
        cfg.save(&services).unwrap();
        assert_eq!(load(ServiceId::Netflix, remembered_dir(&base, ServiceId::Netflix, &services), now), None);
        // A settings file that is not JSON: no cache.
        std::fs::write(&services, b"not json").unwrap();
        assert_eq!(remembered_dir(&base, ServiceId::Netflix, &services), None);
    }

    #[test]
    fn local_time_text() {
        let s = local_text(1_700_000_000);
        assert_eq!(s.len(), 16, "{s}");
        assert!(s.starts_with("2023-11-1"), "{s}");
    }
}
