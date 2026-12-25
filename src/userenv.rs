//! User environment variables: OMNIPLAY_<NAME> first, then the old NFVIEW_<NAME> (TD-RENAME-CLI, REQ-CLI-059).
//! The old names work until TD-ONEBIN-RMSHELL. A variable counts as set when it is in the
//! environment and not empty. Development variables (`NFVIEW_UI_SCRIPT`, `NFVIEW_FAKE_*`,
//! `NFVIEW_INJECT_*` and others) keep their names and are not read here.

/// Subtitle box opacity in percent (REQ-PLAY-056).
pub const SUB_BG_OPACITY: &str = "SUB_BG_OPACITY";
/// Subtitle language at start.
pub const SUB_LANG: &str = "SUB_LANG";
/// `1`: no audio output (monotonic clock).
pub const NO_AUDIO: &str = "NO_AUDIO";
/// `1`: play the YouTube pre-roll ads (Y-ADS-PLAY 2a; goes away with 2b).
pub const YT_ADS: &str = "YT_ADS";
/// Experiment (decision 223): extra YouTube SABR request fields, separated by commas: `viewport`
/// (f18, f19), `f38`, `f72`. Not set: none (`youtube_media::AbrExtra`).
pub const YT_ABR: &str = "YT_ABR";

use std::path::PathBuf;
use std::sync::OnceLock;

/// Fake data mode (REQ-CLI-063): `--fake` or a `test-*` command. Set once at start
/// (`init_fake`); not set means the normal mode.
static FAKE: OnceLock<bool> = OnceLock::new();

/// Directories of the user's state files for this process. Every state file path comes from
/// here (lead decision 1 of DEF-FAKE-SERVICES-WRITE).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateDirs {
    /// `services.json`, `settings.json`, login data directories (`netflix/`, `disney/`).
    pub config: PathBuf,
    /// Player data; CDM state under `cdm/`.
    pub data: PathBuf,
    /// Fake data mode only: catalog cache (`catalog/`) and poster cache (`posters/`). None: the
    /// normal cache directories (`catalog::cache_base`, `poster::default_cache_dir`).
    pub cache: Option<PathBuf>,
}

/// Set the mode once, at start, before any state file is used. Fake data mode prints
/// `[fake] state dir=<dir>` on stderr.
pub fn init_fake(on: bool) {
    if FAKE.set(on).is_ok() && on {
        let d = state_dirs();
        let cache = d.cache.as_deref().unwrap_or(std::path::Path::new("")).display().to_string();
        eprintln!("[fake] state dir={} cdm={} cache={cache}", d.config.display(), d.data.join("cdm").display());
    }
}

/// True in fake data mode (REQ-CLI-063).
pub fn fake_mode() -> bool {
    FAKE.get().copied().unwrap_or(false)
}

/// The state directories of this process. Normal mode: `migrate::paths()`. Fake data mode:
/// `$XDG_CONFIG_HOME/omniplay/fake`, `$XDG_DATA_HOME/omniplay/fake`,
/// `$XDG_CACHE_HOME/omniplay/fake`; no old directory is moved.
pub fn state_dirs() -> StateDirs {
    if fake_mode() {
        fake_dirs(&crate::migrate::Bases::from_env(), &cache_home())
    } else {
        normal_dirs(crate::migrate::paths())
    }
}

fn normal_dirs(p: &crate::migrate::Paths) -> StateDirs {
    StateDirs { config: p.config.clone(), data: p.data.clone(), cache: None }
}

fn fake_dirs(b: &crate::migrate::Bases, cache_home: &std::path::Path) -> StateDirs {
    StateDirs {
        config: b.config_home.join("omniplay/fake"),
        data: b.data_home.join("omniplay/fake"),
        cache: Some(cache_home.join("omniplay/fake")),
    }
}

/// Linux `$XDG_CACHE_HOME`, else `$HOME/.cache`; Windows `%LOCALAPPDATA%` (`crate::platform`).
fn cache_home() -> PathBuf {
    crate::platform::cache_home()
}

/// Disney+ login data directory: `$XDG_CONFIG_HOME/omniplay/disney` (D1-LOGIN, REQ-DSN-030).
/// Directory 0700; the login data file in it is 0600 (`disney_auth::save_tokens`).
/// Fake data mode: `omniplay/fake/disney` (only its modification time is used there).
pub fn disney_dir() -> PathBuf {
    state_dirs().config.join("disney")
}

/// Netflix login data directory for the login file check of the browse window. Normal mode:
/// `msl::config_dir()`. Fake data mode: `omniplay/fake/netflix`.
pub fn netflix_dir() -> PathBuf {
    if fake_mode() {
        state_dirs().config.join("netflix")
    } else {
        crate::msl::config_dir()
    }
}

/// Service settings file: `$XDG_CONFIG_HOME/omniplay/services.json` (P1, REQ-PRF-031).
/// Read and written by `svcconfig`; directory 0700, file 0600. Fake data mode:
/// `omniplay/fake/services.json` (REQ-CLI-063).
pub fn services_file() -> PathBuf {
    state_dirs().config.join("services.json")
}

const PREFIXES: [&str; 2] = ["OMNIPLAY_", "NFVIEW_"];

/// The variable used for `name` and its value: `OMNIPLAY_<name>`, else `NFVIEW_<name>`.
pub fn lookup(name: &str) -> Option<(String, String)> {
    pick(name, |k| std::env::var(k).ok())
}

/// The value of `name` (see `lookup`).
pub fn var(name: &str) -> Option<String> {
    lookup(name).map(|(_, v)| v)
}

/// True when the value of `name` is `1`.
pub fn flag(name: &str) -> bool {
    var(name).is_some_and(|v| v == "1")
}

fn pick(name: &str, get: impl Fn(&str) -> Option<String>) -> Option<(String, String)> {
    PREFIXES.iter().find_map(|p| {
        let key = format!("{p}{name}");
        get(&key).filter(|v| !v.is_empty()).map(|v| (key, v))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(vars: &[(&str, &str)]) -> Option<(String, String)> {
        pick(SUB_BG_OPACITY, |k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string()))
    }

    fn got(k: &str, v: &str) -> Option<(String, String)> {
        Some((k.into(), v.into()))
    }

    #[test]
    fn new_name_only() {
        assert_eq!(with(&[("OMNIPLAY_SUB_BG_OPACITY", "60")]), got("OMNIPLAY_SUB_BG_OPACITY", "60"));
    }

    #[test]
    fn old_name_only() {
        assert_eq!(with(&[("NFVIEW_SUB_BG_OPACITY", "60")]), got("NFVIEW_SUB_BG_OPACITY", "60"));
    }

    #[test]
    fn both_set_new_wins() {
        let v = [("NFVIEW_SUB_BG_OPACITY", "60"), ("OMNIPLAY_SUB_BG_OPACITY", "0")];
        assert_eq!(with(&v), got("OMNIPLAY_SUB_BG_OPACITY", "0"));
    }

    #[test]
    fn none_set() {
        assert_eq!(with(&[]), None);
        assert_eq!(with(&[("OMNIPLAY_SUB_LANG", "en")]), None);
    }

    fn bases() -> crate::migrate::Bases {
        crate::migrate::Bases { config_home: "/h/.config".into(), data_home: "/h/.local/share".into() }
    }

    #[test]
    fn fake_mode_paths() {
        let d = fake_dirs(&bases(), std::path::Path::new("/h/.cache"));
        assert_eq!(d.config.join("services.json"), PathBuf::from("/h/.config/omniplay/fake/services.json"));
        assert_eq!(d.config.join("settings.json"), PathBuf::from("/h/.config/omniplay/fake/settings.json"));
        assert_eq!(d.data.join("cdm"), PathBuf::from("/h/.local/share/omniplay/fake/cdm"));
        assert_eq!(d.cache, Some(PathBuf::from("/h/.cache/omniplay/fake")));
    }

    #[test]
    fn normal_mode_paths_unchanged() {
        // The same directories as before REQ-CLI-063: `migrate::paths()` config and data.
        let p = crate::migrate::lookup(&bases());
        let d = normal_dirs(&p);
        assert_eq!(d.config.join("services.json"), PathBuf::from("/h/.config/omniplay/services.json"));
        assert_eq!(d.config.join("settings.json"), PathBuf::from("/h/.config/omniplay/settings.json"));
        assert_eq!(d.data.join("cdm"), PathBuf::from("/h/.local/share/omniplay/cdm"));
        assert_eq!(d.cache, None);
        assert!(!fake_mode());
    }

    #[test]
    fn empty_is_not_set() {
        assert_eq!(with(&[("OMNIPLAY_SUB_BG_OPACITY", ""), ("NFVIEW_SUB_BG_OPACITY", "60")]), got("NFVIEW_SUB_BG_OPACITY", "60"));
        assert_eq!(with(&[("OMNIPLAY_SUB_BG_OPACITY", "")]), None);
    }
}
