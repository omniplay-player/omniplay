//! Player settings file `settings.json` (TD-SUB-TWTERMS, REQ-PLAY-059): choices made on the
//! player screen that the next play uses. Path: `$XDG_CONFIG_HOME/omniplay/settings.json`.
//!
//! Format: one JSON object, for example `{"sub_twterms":false}`. Fields this module does not
//! know are kept on read and write. Written like `svcconfig`: directory 0700, a 0600 temporary
//! file next to it, then `rename`. Errors never contain the file content.

use serde_json::{Map, Value};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// `$XDG_CONFIG_HOME/omniplay/settings.json`.
pub fn file() -> PathBuf {
    crate::migrate::paths().config.join("settings.json")
}

/// The content of `settings.json`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    root: Map<String, Value>,
}

impl Settings {
    /// Read `path`. A missing file gives empty settings.
    pub fn load(path: &Path) -> io::Result<Settings> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Settings::default()),
            Err(e) => return Err(e),
        };
        match serde_json::from_str(&text) {
            Ok(Value::Object(root)) => Ok(Settings { root }),
            _ => Err(io::Error::new(io::ErrorKind::InvalidData, "settings.json: not a JSON object")),
        }
    }

    /// Write to `path`: create the directory (0700), write a 0600 temporary file next to it,
    /// then rename it over `path`.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let dir = path.parent().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "settings.json: no directory"))?;
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
        // An existing directory keeps its mode on create: set it.
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        // One temporary file per process and call: two writers never share or delete one.
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let tmp = dir.join(format!(".settings.json.{}.{}.tmp", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
        let r = write_new(&tmp, &Value::Object(self.root.clone())).and_then(|()| std::fs::rename(&tmp, path));
        if r.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        r?;
        std::fs::File::open(dir)?.sync_all()
    }

    /// The boolean field `key`. Missing or not a boolean: None.
    pub fn bool(&self, key: &str) -> Option<bool> {
        self.root.get(key).and_then(Value::as_bool)
    }

    pub fn set_bool(&mut self, key: &str, v: bool) {
        self.root.insert(key.to_string(), Value::Bool(v));
    }
}

/// Create `tmp` (0600, must not exist), write `v`, flush to disk.
fn write_new(tmp: &Path, v: &Value) -> io::Result<()> {
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(tmp)?;
    f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    let text = serde_json::to_string_pretty(v).map_err(io::Error::other)?;
    f.write_all(text.as_bytes())?;
    f.write_all(b"\n")?;
    f.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("settings-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn settings_missing_file_is_empty() {
        let d = tmpdir("missing");
        let s = Settings::load(&d.join("settings.json")).unwrap();
        assert_eq!(s, Settings::default());
        assert_eq!(s.bool("sub_twterms"), None);
    }

    #[test]
    fn settings_round_trip_mode_and_unknown_fields() {
        let d = tmpdir("rt");
        let p = d.join("omniplay").join("settings.json");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, r#"{"other":{"a":1}}"#).unwrap();
        let mut s = Settings::load(&p).unwrap();
        s.set_bool("sub_twterms", false);
        s.save(&p).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::metadata(p.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
        let back = Settings::load(&p).unwrap();
        assert_eq!(back.bool("sub_twterms"), Some(false));
        assert_eq!(back.root["other"]["a"], 1);
        // No temporary file is left.
        let names: Vec<_> = std::fs::read_dir(p.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, vec![std::ffi::OsString::from("settings.json")]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn settings_bad_file_is_error_without_content() {
        let d = tmpdir("bad");
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("settings.json");
        std::fs::write(&p, "[\"SECRET\"]").unwrap();
        let e = Settings::load(&p).unwrap_err().to_string();
        assert!(!e.contains("SECRET"), "{e}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
