//! The last time a request of a service worked (TD-LOGIN-LASTOK, REQ-MSV-086).
//!
//! One JSON file, `login_lastok.json` in the data directory (not in a login data directory):
//! `{"version": 1, "netflix": <unix seconds>, ...}`. The keys are `ServiceId::name()`. The file
//! has no cookie, token, account, URL or profile name. A write goes to a temporary file (mode
//! 600) and is renamed over the old file. A file in another format counts as no record and is
//! replaced by the next write. A write that fails only logs one line.
use crate::service::ServiceId;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The file name inside the data directory.
pub const FILE: &str = "login_lastok.json";
/// One process writes one service at most once in this time.
const EVERY: Duration = Duration::from_secs(60);

/// Last write of this process, by file and service.
static LAST: Mutex<Option<HashMap<(PathBuf, &'static str), Instant>>> = Mutex::new(None);

/// One read-modify-write of the file at a time in this process: two services writing at once
/// must not drop the key of the other.
static FILE_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
thread_local! {
    /// Tests: the file `record` and `forget` use on this thread (None: they do nothing).
    pub static TEST_PATH: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// The file of this process (fake data mode: under `omniplay/fake`).
pub fn default_path() -> PathBuf {
    crate::userenv::state_dirs().data.join(FILE)
}

fn target() -> Option<PathBuf> {
    #[cfg(test)]
    return TEST_PATH.with(|p| p.borrow().clone());
    #[cfg(not(test))]
    Some(default_path())
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The times in `path`, by service. A missing or bad file gives no record.
pub fn read_from(path: &Path) -> HashMap<ServiceId, u64> {
    let Ok(text) = std::fs::read_to_string(path) else { return HashMap::new() };
    let Ok(serde_json::Value::Object(o)) = serde_json::from_str::<serde_json::Value>(&text) else { return HashMap::new() };
    if o.get("version").and_then(|v| v.as_u64()) != Some(1) {
        return HashMap::new();
    }
    [ServiceId::Netflix, ServiceId::Disney, ServiceId::YouTube, ServiceId::AppleTv]
        .into_iter()
        .filter_map(|s| o.get(s.name()).and_then(|v| v.as_u64()).map(|t| (s, t)))
        .collect()
}

/// The times of this process.
pub fn read() -> HashMap<ServiceId, u64> {
    read_from(&default_path())
}

fn write_to(path: &Path, times: &HashMap<ServiceId, u64>) -> std::io::Result<()> {
    use std::io::Write;
    let mut o = serde_json::Map::new();
    o.insert("version".into(), 1.into());
    let mut keys: Vec<_> = times.iter().collect();
    keys.sort_by_key(|(s, _)| s.name());
    for (s, t) in keys {
        o.insert(s.name().into(), (*t).into());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    crate::fsperm::open(&mut opts, 0o600);
    let r = (|| {
        let mut f = opts.open(&tmp)?;
        crate::fsperm::set_file(&f, 0o600)?;
        f.write_all(serde_json::Value::Object(o).to_string().as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

/// Set the time of `service` in `path` to `at`.
pub fn record_to(path: &Path, service: ServiceId, at: u64) {
    let _g = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut times = read_from(path);
    times.insert(service, at);
    if write_to(path, &times).is_err() {
        eprintln!("[lastok] service={} ok=0", service.name());
    }
}

/// Remove the time of `service` from `path`.
pub fn forget_in(path: &Path, service: ServiceId) {
    let _g = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut times = read_from(path);
    if times.remove(&service).is_none() {
        return;
    }
    if write_to(path, &times).is_err() {
        eprintln!("[lastok] service={} ok=0", service.name());
    }
    if let Some(m) = LAST.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        m.remove(&(path.to_path_buf(), service.name()));
    }
}

/// A request of `service` worked now. Call it on a request thread, never on the UI thread.
/// One write in 60 s for each service.
pub fn record(service: ServiceId) {
    let Some(path) = target() else { return };
    {
        let mut g = LAST.lock().unwrap_or_else(|e| e.into_inner());
        let m = g.get_or_insert_with(HashMap::new);
        let key = (path.clone(), service.name());
        if m.get(&key).is_some_and(|t| t.elapsed() < EVERY) {
            return;
        }
        m.insert(key, Instant::now());
    }
    record_to(&path, service, now_secs());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lastok-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn record_writes_only_ids_and_times() {
        let d = tmp("rec");
        let p = d.join(FILE);
        record_to(&p, ServiceId::Netflix, 1767000000);
        record_to(&p, ServiceId::Disney, 1767000005);
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(v, serde_json::json!({"version": 1, "netflix": 1767000000u64, "disney": 1767000005u64}));
        let r = read_from(&p);
        assert_eq!((r.get(&ServiceId::Netflix), r.get(&ServiceId::YouTube)), (Some(&1767000000), None));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        }
        forget_in(&p, ServiceId::Netflix);
        assert_eq!(read_from(&p).len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn two_threads_recording_different_services_keep_both_keys() {
        let d = tmp("race");
        let p = d.join(FILE);
        for round in 0..20u64 {
            let _ = std::fs::remove_file(&p);
            let (a, b) = (p.clone(), p.clone());
            let t1 = std::thread::spawn(move || record_to(&a, ServiceId::Netflix, 10 + round));
            let t2 = std::thread::spawn(move || record_to(&b, ServiceId::Disney, 20 + round));
            t1.join().unwrap();
            t2.join().unwrap();
            let r = read_from(&p);
            assert_eq!((r.get(&ServiceId::Netflix), r.get(&ServiceId::Disney)), (Some(&(10 + round)), Some(&(20 + round))));
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn bad_file_is_no_record_and_is_replaced() {
        let d = tmp("bad");
        let p = d.join(FILE);
        for bad in ["not json", "[1]", r#"{"netflix": 5}"#, r#"{"version": 2, "netflix": 5}"#] {
            std::fs::write(&p, bad).unwrap();
            assert!(read_from(&p).is_empty(), "{bad}");
        }
        record_to(&p, ServiceId::Disney, 7);
        assert_eq!(read_from(&p).get(&ServiceId::Disney), Some(&7));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn record_writes_once_in_60_s() {
        let d = tmp("throttle");
        let p = d.join(FILE);
        TEST_PATH.with(|t| *t.borrow_mut() = Some(p.clone()));
        record(ServiceId::Netflix);
        let first = read_from(&p)[&ServiceId::Netflix];
        std::fs::write(&p, r#"{"version": 1, "netflix": 1}"#).unwrap();
        record(ServiceId::Netflix);
        assert_eq!(read_from(&p)[&ServiceId::Netflix], 1, "second call inside 60 s writes nothing");
        assert!(first > 1_700_000_000);
        TEST_PATH.with(|t| *t.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn write_failure_does_not_panic() {
        let d = tmp("fail");
        let p = d.join("a-file").join(FILE);
        std::fs::write(d.join("a-file"), "x").unwrap();
        record_to(&p, ServiceId::Netflix, 1);
        assert!(read_from(&p).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
