//! Local play history (TD-PLAY-HISTORY): which title a service last played, and when. The
//! merged "continue watching" row sorts by it. Only 4 fields are stored: service, title id,
//! played id, unix seconds. Never a title name, poster, progress, profile or login data.

use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::service::ServiceId;

/// The most items kept; the oldest go first.
pub const MAX_ITEMS: usize = 500;

/// Serializes read-modify-write of the file inside this process.
static WRITE: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub service: String,
    /// `PlayReq.title`: the details page id (the show of an episode).
    pub title: String,
    /// `PlayReq.id`: what played (the episode).
    pub item: String,
    pub at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct History {
    pub version: u32,
    pub items: Vec<Item>,
}

impl Default for History {
    fn default() -> Self {
        History { version: 1, items: Vec::new() }
    }
}

impl History {
    fn parse(text: &str) -> Option<History> {
        let v: Value = serde_json::from_str(text).ok()?;
        if v.get("version")?.as_u64()? != 1 {
            return None;
        }
        let mut items = Vec::new();
        for i in v.get("items")?.as_array()? {
            let s = |k: &str| i.get(k)?.as_str().map(str::to_string);
            items.push(Item { service: s("service")?, title: s("title")?, item: s("item")?, at: i.get("at")?.as_u64()? });
        }
        Some(History { version: 1, items })
    }

    fn to_json(&self) -> String {
        let items: Vec<Value> = self.items.iter().map(|i| json!({"service": i.service, "title": i.title, "item": i.item, "at": i.at})).collect();
        json!({"version": self.version, "items": items}).to_string()
    }

    fn put(&mut self, service: ServiceId, title: &str, item: &str, at: u64) {
        self.items.retain(|i| !(i.service == service.name() && i.title == title));
        self.items.push(Item { service: service.name().into(), title: title.into(), item: item.into(), at });
        if self.items.len() > MAX_ITEMS {
            // Drop the oldest by time (the stable sort keeps the insert order for equal times).
            self.items.sort_by_key(|i| i.at);
            let cut = self.items.len() - MAX_ITEMS;
            self.items.drain(..cut);
        }
    }
}

/// `play_history.json` in the data directory (the `fake/` one in fake data mode).
pub fn path() -> PathBuf {
    crate::userenv::state_dirs().data.join("play_history.json")
}

/// Read the file. Missing, unreadable or malformed: an empty history (the file stays).
pub fn load(path: &Path) -> History {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return History::default(),
        Err(_) => {
            eprintln!("[history] unreadable, start empty");
            return History::default();
        }
    };
    match History::parse(&text) {
        Some(h) => h,
        None => {
            eprintln!("[history] unreadable, start empty");
            History::default()
        }
    }
}

/// The last play time of `(service, title)`.
pub fn last_played(path: &Path, service: ServiceId, title: &str) -> Option<u64> {
    load(path).items.iter().find(|i| i.service == service.name() && i.title == title).map(|i| i.at)
}

/// Record a play: one item per `(service, title)`, the new one replaces the old.
pub fn record(path: &Path, service: ServiceId, title: &str, item: &str, at: u64) -> Result<()> {
    let _g = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = load(path);
    h.put(service, title, item, at);
    write(path, &h)
}

fn write(path: &Path, h: &History) -> Result<()> {
    let dir = path.parent().context("no parent directory")?;
    let mut b = std::fs::DirBuilder::new();
    b.recursive(true);
    crate::fsperm::dir(&mut b, 0o700);
    b.create(dir)?;
    let tmp = path.with_extension("json.tmp");
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    crate::fsperm::open(&mut o, 0o600);
    let mut f = o.open(&tmp)?;
    crate::fsperm::set_file(&f, 0o600)?;
    f.write_all(h.to_json().as_bytes())?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// browse: log and record on a worker thread (never blocks the UI). A failure only logs.
pub fn record_async(service: ServiceId, title: &str, item: &str) {
    eprintln!("[history] record service={} title={title}", service.name());
    let (title, item) = (title.to_string(), item.to_string());
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let spawned = std::thread::Builder::new().name("play-history".into()).spawn(move || {
        if record(&path(), service, &title, &item, at).is_err() {
            eprintln!("[history] write failed");
        }
    });
    if spawned.is_err() {
        eprintln!("[history] write failed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nf-history-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn record_then_last_played_and_overwrite() {
        let d = dir("rec");
        let p = d.join("play_history.json");
        record(&p, ServiceId::Netflix, "t1", "e1", 100).unwrap();
        assert_eq!(last_played(&p, ServiceId::Netflix, "t1"), Some(100));
        assert_eq!(last_played(&p, ServiceId::Disney, "t1"), None);
        record(&p, ServiceId::Netflix, "t1", "e2", 200).unwrap();
        let h = load(&p);
        assert_eq!(h.items.len(), 1);
        assert_eq!((h.items[0].item.as_str(), h.items[0].at), ("e2", 200));
        record(&p, ServiceId::Disney, "t1", "e1", 300).unwrap();
        assert_eq!(load(&p).items.len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn item_501_drops_the_oldest() {
        let d = dir("max");
        let p = d.join("play_history.json");
        for n in 0..=MAX_ITEMS as u64 {
            record(&p, ServiceId::Netflix, &format!("t{n}"), "i", 1000 + n).unwrap();
        }
        let h = load(&p);
        assert_eq!(h.items.len(), MAX_ITEMS);
        assert_eq!(last_played(&p, ServiceId::Netflix, "t0"), None);
        assert_eq!(last_played(&p, ServiceId::Netflix, "t1"), Some(1001));
        assert_eq!(last_played(&p, ServiceId::Netflix, "t500"), Some(1500));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn missing_or_corrupt_file_loads_empty_and_stays() {
        let d = dir("bad");
        let p = d.join("play_history.json");
        assert_eq!(load(&p), History::default());
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(&p, "{not json").unwrap();
        assert_eq!(load(&p), History::default());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{not json");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn file_is_600_and_dir_700() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("perm").join("sub");
        let p = d.join("play_history.json");
        record(&p, ServiceId::Netflix, "t", "i", 1).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::metadata(&d).unwrap().permissions().mode() & 0o777, 0o700);
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }

    #[test]
    fn stores_only_four_fields() {
        let d = dir("fields");
        let p = d.join("play_history.json");
        record(&p, ServiceId::Netflix, "t", "i", 7).unwrap();
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(v["version"], 1);
        assert_eq!(v["items"][0], serde_json::json!({"service":"netflix","title":"t","item":"i","at":7}));
        let _ = std::fs::remove_dir_all(&d);
    }
}
