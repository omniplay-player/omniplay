//! Player settings file `settings.json` (TD-SUB-TWTERMS, REQ-PLAY-059): choices made on the
//! player screen that the next play uses. Path: `$XDG_CONFIG_HOME/omniplay/settings.json`.
//!
//! Format: one JSON object, for example `{"sub_twterms":false}`. Fields this module does not
//! know are kept on read and write. Written like `svcconfig`: directory 0700, a 0600 temporary
//! file next to it, then `rename`. Errors never contain the file content.

use serde_json::{Map, Value};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// `$XDG_CONFIG_HOME/omniplay/settings.json`; fake data mode (`--fake`, `test-*`):
/// `$XDG_CONFIG_HOME/omniplay/fake/settings.json` (REQ-CLI-063).
pub fn file() -> PathBuf {
    crate::userenv::state_dirs().config.join("settings.json")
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
        crate::fsperm::dir(std::fs::DirBuilder::new().recursive(true), 0o700).create(dir)?;
        // An existing directory keeps its mode on create: set it.
        crate::fsperm::set(dir, 0o700)?;
        // One temporary file per process and call: two writers never share or delete one.
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let tmp = dir.join(format!(".settings.json.{}.{}.tmp", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
        let r = write_new(&tmp, &Value::Object(self.root.clone())).and_then(|()| std::fs::rename(&tmp, path));
        if r.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        r?;
        crate::platform::sync_dir(dir)
    }

    /// The boolean field `key`. Missing or not a boolean: None.
    pub fn bool(&self, key: &str) -> Option<bool> {
        self.root.get(key).and_then(Value::as_bool)
    }

    pub fn set_bool(&mut self, key: &str, v: bool) {
        self.root.insert(key.to_string(), Value::Bool(v));
    }

    /// The string field `key`. Missing or not a string: None.
    pub fn str(&self, key: &str) -> Option<&str> {
        self.root.get(key).and_then(Value::as_str)
    }

    pub fn set_str(&mut self, key: &str, v: &str) {
        self.root.insert(key.to_string(), Value::String(v.to_string()));
    }

    /// The integer field `key`. Missing: Ok(None). Not an integer: Err (the error has no value).
    pub fn int(&self, key: &str) -> Result<Option<i64>, String> {
        match self.root.get(key) {
            None => Ok(None),
            Some(v) => v.as_i64().map(Some).ok_or_else(|| format!("{key}: not an integer")),
        }
    }

    pub fn set_int(&mut self, key: &str, v: i64) {
        self.root.insert(key.to_string(), Value::from(v));
    }

    /// The raw value of `key` (the window state, `window_state.rs`).
    pub fn value(&self, key: &str) -> Option<&Value> {
        self.root.get(key)
    }

    pub fn set_value(&mut self, key: &str, v: Value) {
        self.root.insert(key.to_string(), v);
    }

    /// The field `key` exists (of any type).
    pub fn has(&self, key: &str) -> bool {
        self.root.contains_key(key)
    }
}

/// `settings.json` fields of the saved volume (REQ-PLAY-034): 0 to 100, and the mute switch.
pub const VOLUME: &str = "volume";
pub const MUTED: &str = "muted";

/// The saved volume and mute (REQ-PLAY-034) from the result of `Settings::load`. Not saved, a
/// bad file, a value out of 0 to 100 or of the wrong type: the default (100, not muted) for
/// that value, and a warning (no file content).
pub fn saved_volume(loaded: io::Result<Settings>) -> (i32, bool, Option<String>) {
    let s = match loaded {
        Ok(s) => s,
        Err(e) => return (100, false, Some(format!("settings.json not used: {e}"))),
    };
    let mut warn = Vec::new();
    let volume = match s.int(VOLUME) {
        Ok(Some(v)) if (0..=100).contains(&v) => v as i32,
        Ok(Some(v)) => {
            warn.push(format!("{VOLUME} {v} is not 0 to 100"));
            100
        }
        Ok(None) => {
            warn.push(format!("no saved {VOLUME}"));
            100
        }
        Err(e) => {
            warn.push(e);
            100
        }
    };
    let muted = match s.root.get(MUTED) {
        None => false,
        Some(v) => v.as_bool().unwrap_or_else(|| {
            warn.push(format!("{MUTED}: not true or false"));
            false
        }),
    };
    (volume, muted, (!warn.is_empty()).then(|| warn.join("; ")))
}

/// `settings.json` field of the members-only videos of YouTube (REQ-YT-191): `"hide"` or `"dim"`.
pub const YT_MEMBERS_ONLY: &str = "yt_members_only";

/// How the pages show a video that is for members of its channel only (REQ-YT-191).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MembersOnly {
    /// The card is not shown.
    #[default]
    Hide,
    /// The card is shown dimmed.
    Dim,
}

impl MembersOnly {
    /// The value in the file.
    pub fn name(self) -> &'static str {
        match self {
            MembersOnly::Hide => "hide",
            MembersOnly::Dim => "dim",
        }
    }
}

impl Settings {
    /// `YT_MEMBERS_ONLY`. Missing, another value or not a string: `Hide`.
    pub fn members_only(&self) -> MembersOnly {
        if self.str(YT_MEMBERS_ONLY) == Some(MembersOnly::Dim.name()) { MembersOnly::Dim } else { MembersOnly::Hide }
    }

    pub fn set_members_only(&mut self, v: MembersOnly) {
        self.set_str(YT_MEMBERS_ONLY, v.name());
    }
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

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
    fn settings_int_round_trip_and_types() {
        let d = tmpdir("int");
        let p = d.join("settings.json");
        let mut s = Settings::default();
        assert_eq!(s.int("volume"), Ok(None));
        s.set_bool("sub_twterms", false);
        s.set_int("volume", 70);
        s.save(&p).unwrap();
        let mut back = Settings::load(&p).unwrap();
        assert_eq!(back.int("volume"), Ok(Some(70)));
        assert_eq!(back.bool("sub_twterms"), Some(false));
        back.set_int("volume", 30);
        assert_eq!(back.int("volume"), Ok(Some(30)));
        assert_eq!(back.bool("sub_twterms"), Some(false));
        std::fs::write(&p, r#"{"volume":"loud","a":1.5,"b":150}"#).unwrap();
        let t = Settings::load(&p).unwrap();
        assert!(t.int("volume").unwrap_err().contains("volume"));
        assert!(!t.int("volume").unwrap_err().contains("loud"));
        assert!(t.int("a").is_err());
        assert_eq!(t.int("b"), Ok(Some(150)));
        assert!(t.has("volume") && !t.has("muted"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn settings_str_round_trip() {
        let d = tmpdir("str");
        let p = d.join("settings.json");
        let mut s = Settings::default();
        assert_eq!(s.str("view_mode"), None);
        s.set_int("volume", 70);
        s.set_str("view_mode", "split");
        s.save(&p).unwrap();
        let mut back = Settings::load(&p).unwrap();
        assert_eq!(back.str("view_mode"), Some("split"));
        assert_eq!(back.int("volume"), Ok(Some(70)));
        back.set_str("view_mode", "merged");
        assert_eq!(back.str("view_mode"), Some("merged"));
        std::fs::write(&p, r#"{"view_mode":3}"#).unwrap();
        assert_eq!(Settings::load(&p).unwrap().str("view_mode"), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// REQ-YT-191 (1), (2), (4).
    #[test]
    fn settings_members_only() {
        let d = tmpdir("members");
        let p = d.join("settings.json");
        assert_eq!(Settings::load(&p).unwrap().members_only(), MembersOnly::Hide);
        for v in [MembersOnly::Dim, MembersOnly::Hide] {
            let mut s = Settings::load(&p).unwrap();
            s.set_members_only(v);
            s.save(&p).unwrap();
            assert_eq!(Settings::load(&p).unwrap().members_only(), v);
        }
        for bad in [r#"{"yt_members_only":"abc"}"#, r#"{"yt_members_only":true}"#] {
            std::fs::write(&p, bad).unwrap();
            assert_eq!(Settings::load(&p).unwrap().members_only(), MembersOnly::Hide, "{bad}");
            assert_eq!(std::fs::read_to_string(&p).unwrap(), bad, "not written again");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn settings_saved_volume_defaults() {
        let with = |text: &str| Settings { root: serde_json::from_str(text).unwrap() };
        assert_eq!(saved_volume(Ok(with(r#"{"volume":70,"muted":true}"#))), (70, true, None));
        assert_eq!(saved_volume(Ok(with(r#"{"volume":0}"#))), (0, false, None));
        assert_eq!(saved_volume(Ok(with(r#"{"volume":100,"muted":false}"#))), (100, false, None));
        let (v, m, w) = saved_volume(Ok(Settings::default()));
        assert_eq!((v, m), (100, false));
        assert!(w.unwrap().contains("no saved volume"));
        for bad in [r#"{"volume":150}"#, r#"{"volume":-1}"#, r#"{"volume":"SECRET"}"#, r#"{"volume":50.5}"#] {
            let (v, m, w) = saved_volume(Ok(with(bad)));
            assert_eq!((v, m), (100, false), "{bad}");
            let w = w.unwrap();
            assert!(!w.contains("SECRET"), "{w}");
        }
        let (v, m, w) = saved_volume(Ok(with(r#"{"volume":40,"muted":"yes"}"#)));
        assert_eq!((v, m), (40, false));
        assert!(w.unwrap().contains("muted"));
        // A bad file.
        let d = tmpdir("vol");
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("settings.json");
        std::fs::write(&p, "{SECRET").unwrap();
        let (v, m, w) = saved_volume(Settings::load(&p));
        assert_eq!((v, m), (100, false));
        assert!(!w.unwrap().contains("SECRET"));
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
