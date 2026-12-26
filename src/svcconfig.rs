//! Service settings file `services.json` (P1, REQ-PRF-031). Path: `userenv::services_file()`.
//!
//! Format: one object per service id, for example `{"netflix":{"profile":"<id>"}}`. Only the
//! profile id is stored: no profile name, no PIN. M6 adds `enabled` (`false`: the service was
//! removed from the browse window). Fields this module does not know are kept on read and write. The directory is 0700 and the file 0600; the
//! permissions are set before the content is written.
//!
//! Errors never contain the file content (a profile id is in it, REQ-PRF-017).

use crate::service::{Profile, ServiceId};
use serde_json::{Map, Value};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// The content of `services.json`. `Debug` shows the keys only, not the values (profile ids).
#[derive(Clone, Default, PartialEq)]
pub struct ServicesConfig {
    root: Map<String, Value>,
}

impl std::fmt::Debug for ServicesConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServicesConfig").field("keys", &self.root.keys().collect::<Vec<_>>()).finish()
    }
}

/// The remembered profile of a service, checked against the account's profile list.
#[derive(Clone, Debug, PartialEq)]
pub enum Remembered {
    /// No profile is remembered: show the profile menu.
    NotSet,
    /// The remembered profile is in the list (index into the list).
    Use(usize),
    /// The remembered profile is no longer in the list: show the profile menu again (REQ-PRF-012).
    Reselect,
}

impl ServicesConfig {
    /// Read `path`. A missing file gives an empty config.
    pub fn load(path: &Path) -> io::Result<ServicesConfig> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(ServicesConfig::default()),
            Err(e) => return Err(e),
        };
        match serde_json::from_str(&text) {
            Ok(Value::Object(root)) => Ok(ServicesConfig { root }),
            _ => Err(io::Error::new(io::ErrorKind::InvalidData, "services.json: not a JSON object")),
        }
    }

    /// Write to `path`: create the directory (0700), write a 0600 temporary file next to it,
    /// then rename it over `path`.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let dir = path.parent().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "services.json: no directory"))?;
        crate::fsperm::dir(std::fs::DirBuilder::new().recursive(true), 0o700).create(dir)?;
        // An existing directory keeps its mode on create: set it.
        crate::fsperm::set(dir, 0o700)?;
        // One temporary file per process and call: two writers never share or delete one.
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let tmp = dir.join(format!(".services.json.{}.{}.tmp", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
        let r = Self::write_new(&tmp, &Value::Object(self.root.clone())).and_then(|()| std::fs::rename(&tmp, path));
        if r.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        r?;
        crate::platform::sync_dir(dir)
    }

    /// Create `tmp` (0600, must not exist), write `v`, flush to disk.
    fn write_new(tmp: &Path, v: &Value) -> io::Result<()> {
        let mut f = crate::fsperm::open(std::fs::OpenOptions::new().write(true).create_new(true), 0o600).open(tmp)?;
        crate::fsperm::set_file(&f, 0o600)?;
        let text = serde_json::to_string_pretty(v).map_err(io::Error::other)?;
        f.write_all(text.as_bytes())?;
        f.write_all(b"\n")?;
        f.sync_all()
    }

    /// The remembered profile id of `svc`.
    pub fn profile(&self, svc: ServiceId) -> Option<&str> {
        self.root.get(svc.name())?.get("profile")?.as_str().filter(|s| !s.is_empty())
    }

    /// The region the user set for `svc` without a login (Apple TV, REQ-ATV-011 (c)): the `region`
    /// field, 2 letters, in lower case.
    pub fn region(&self, svc: ServiceId) -> Option<String> {
        let r = self.root.get(svc.name())?.get("region")?.as_str()?;
        (r.len() == 2 && r.bytes().all(|b| b.is_ascii_alphabetic())).then(|| r.to_ascii_lowercase())
    }

    /// Remember `id` as the profile of `svc`. Other fields of the service object stay.
    pub fn set_profile(&mut self, svc: ServiceId, id: &str) {
        self.entry(svc).insert("profile".into(), Value::String(id.into()));
    }

    /// `svc` is in the browse window (M6, REQ-MSV-050, 054): true unless its `enabled` field is
    /// `false`. No file, no service object or no `enabled` field: true.
    pub fn enabled(&self, svc: ServiceId) -> bool {
        self.root.get(svc.name()).and_then(|v| v.get("enabled")).and_then(Value::as_bool) != Some(false)
    }

    /// Set the `enabled` field of `svc`. Other fields of the service object stay.
    pub fn set_enabled(&mut self, svc: ServiceId, on: bool) {
        self.entry(svc).insert("enabled".into(), Value::Bool(on));
    }

    /// The object of `svc`, made (or replaced when it is not an object).
    fn entry(&mut self, svc: ServiceId) -> &mut Map<String, Value> {
        let entry = self.root.entry(svc.name()).or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }
        entry.as_object_mut().unwrap()
    }

    /// The remembered profile of `svc` checked against `list` (the account's profiles).
    pub fn remembered(&self, svc: ServiceId, list: &[Profile]) -> Remembered {
        match self.profile(svc) {
            None => Remembered::NotSet,
            Some(id) => list.iter().position(|p| p.id == id).map_or(Remembered::Reselect, Remembered::Use),
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const IDS: [&str; 3] = ["FAKEPRF-AAAA-0001", "FAKEPRF-BBBB-0002", "FAKEPRF-CCCC-0003"];

    fn tmpdir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("svcconfig-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn list() -> Vec<Profile> {
        IDS.iter()
            .map(|id| Profile { id: id.to_string(), name: format!("name {id}"), kids: false, pin: false, avatar: None })
            .collect()
    }

    #[test]
    fn svcconfig_missing_file_is_empty() {
        let d = tmpdir("missing");
        let c = ServicesConfig::load(&d.join("services.json")).unwrap();
        assert_eq!(c, ServicesConfig::default());
        assert_eq!(c.profile(ServiceId::Netflix), None);
        assert_eq!(c.remembered(ServiceId::Netflix, &list()), Remembered::NotSet);
        assert!(!d.exists(), "load creates nothing");
    }

    #[test]
    fn svcconfig_round_trip_mode_and_content() {
        let d = tmpdir("rt");
        let p = d.join("omniplay/services.json");
        let mut c = ServicesConfig::default();
        c.set_profile(ServiceId::Netflix, IDS[1]);
        assert_eq!(format!("{c:?}"), r#"ServicesConfig { keys: ["netflix"] }"#, "Debug without the id");
        c.save(&p).unwrap();
        let back = ServicesConfig::load(&p).unwrap();
        assert_eq!(back.profile(ServiceId::Netflix), Some(IDS[1]));
        assert_eq!(back, c);
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::metadata(p.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
        // Only the profile id: no name, no PIN, no other field.
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(v, serde_json::json!({"netflix": {"profile": IDS[1]}}));
        let names: Vec<_> = std::fs::read_dir(p.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, vec![std::ffi::OsString::from("services.json")], "no temporary file left");
        // Overwrite: still 0600, the new id.
        let mut c2 = back;
        c2.set_profile(ServiceId::Netflix, IDS[2]);
        c2.save(&p).unwrap();
        assert_eq!(ServicesConfig::load(&p).unwrap().profile(ServiceId::Netflix), Some(IDS[2]));
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn svcconfig_keeps_unknown_fields() {
        let d = tmpdir("unknown");
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("services.json");
        std::fs::write(&p, r#"{"version":1,"netflix":{"enabled":false,"profile":"OLD"},"disney":{"enabled":true}}"#).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        let mut c = ServicesConfig::load(&p).unwrap();
        c.set_profile(ServiceId::Netflix, IDS[0]);
        c.save(&p).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(
            v,
            serde_json::json!({"version": 1, "netflix": {"enabled": false, "profile": IDS[0]}, "disney": {"enabled": true}})
        );
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn svcconfig_concurrent_saves_and_existing_dir_mode() {
        let d = tmpdir("concurrent");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
        let p = d.join("services.json");
        std::thread::scope(|s| {
            for i in 0..8 {
                let p = &p;
                s.spawn(move || {
                    let mut c = ServicesConfig::default();
                    c.set_profile(ServiceId::Netflix, IDS[i % 3]);
                    c.save(p).unwrap();
                });
            }
        });
        let id = ServicesConfig::load(&p).unwrap().profile(ServiceId::Netflix).unwrap().to_string();
        assert!(IDS.contains(&id.as_str()));
        assert_eq!(std::fs::metadata(&d).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "no temporary file left");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn svcconfig_remembered_in_list_or_reselect() {
        let mut c = ServicesConfig::default();
        c.set_profile(ServiceId::Netflix, IDS[2]);
        assert_eq!(c.remembered(ServiceId::Netflix, &list()), Remembered::Use(2));
        c.set_profile(ServiceId::Netflix, "FAKEPRF-GONE-9999");
        assert_eq!(c.remembered(ServiceId::Netflix, &list()), Remembered::Reselect);
        assert_eq!(c.remembered(ServiceId::Netflix, &[]), Remembered::Reselect);
    }

    /// REQ-ATV-011 (c): 2 letters only.
    #[test]
    fn svcconfig_region() {
        let c = |v: Value| ServicesConfig { root: serde_json::json!({"appletv": v}).as_object().unwrap().clone() };
        assert_eq!(c(serde_json::json!({"region": "TW"})).region(ServiceId::AppleTv).as_deref(), Some("tw"));
        for v in [serde_json::json!({}), serde_json::json!({"region": "../x"}), serde_json::json!({"region": "t/"}), serde_json::json!({"region": 1})] {
            assert_eq!(c(v).region(ServiceId::AppleTv), None);
        }
    }

    #[test]
    fn svcconfig_bad_file_is_error_without_content() {
        let d = tmpdir("bad");
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("services.json");
        for text in [format!("[\"{}\"]", IDS[0]), format!("{{\"netflix\":\"{}\"", IDS[0])] {
            std::fs::write(&p, &text).unwrap();
            let e = ServicesConfig::load(&p).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::InvalidData);
            assert!(!format!("{e} {e:?}").contains(IDS[0]));
        }
        // A service entry that is not an object is replaced on set.
        std::fs::write(&p, r#"{"netflix":"x"}"#).unwrap();
        let mut c = ServicesConfig::load(&p).unwrap();
        assert_eq!(c.profile(ServiceId::Netflix), None);
        c.set_profile(ServiceId::Netflix, IDS[0]);
        assert_eq!(c.profile(ServiceId::Netflix), Some(IDS[0]));
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// M6, REQ-MSV-054: no file, no service object or no `enabled` field: enabled.
    #[test]
    fn svcconfig_enabled_default_true() {
        let d = tmpdir("enabled-default");
        let c = ServicesConfig::load(&d.join("services.json")).unwrap();
        assert!(c.enabled(ServiceId::Netflix) && c.enabled(ServiceId::Disney));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("services.json");
        std::fs::write(&p, r#"{"netflix":{"profile":"P"},"disney":"x"}"#).unwrap();
        let c = ServicesConfig::load(&p).unwrap();
        assert!(c.enabled(ServiceId::Netflix) && c.enabled(ServiceId::Disney));
        // Only a JSON `false` removes: other values count as enabled.
        std::fs::write(&p, r#"{"netflix":{"enabled":"false"},"disney":{"enabled":null}}"#).unwrap();
        let c = ServicesConfig::load(&p).unwrap();
        assert!(c.enabled(ServiceId::Netflix) && c.enabled(ServiceId::Disney));
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// M6, REQ-MSV-050, 051, 054: `enabled` round trip, other fields kept, 0600.
    #[test]
    fn svcconfig_enabled_round_trip_keeps_fields() {
        let d = tmpdir("enabled-rt");
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("services.json");
        std::fs::write(&p, format!(r#"{{"version":1,"netflix":{{"profile":"{}"}}}}"#, IDS[0])).unwrap();
        let mut c = ServicesConfig::load(&p).unwrap();
        c.set_enabled(ServiceId::Disney, false);
        c.save(&p).unwrap();
        let back = ServicesConfig::load(&p).unwrap();
        assert!(!back.enabled(ServiceId::Disney) && back.enabled(ServiceId::Netflix));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(v, serde_json::json!({"version": 1, "netflix": {"profile": IDS[0]}, "disney": {"enabled": false}}));
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        let mut c = back;
        c.set_enabled(ServiceId::Netflix, false);
        c.set_enabled(ServiceId::Disney, true);
        c.save(&p).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(v, serde_json::json!({"version": 1, "netflix": {"profile": IDS[0], "enabled": false}, "disney": {"enabled": true}}));
        let c = ServicesConfig::load(&p).unwrap();
        assert_eq!(c.profile(ServiceId::Netflix), Some(IDS[0]));
        assert!(!c.enabled(ServiceId::Netflix) && c.enabled(ServiceId::Disney));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
