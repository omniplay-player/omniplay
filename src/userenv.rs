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

/// Disney+ login data directory: `$XDG_CONFIG_HOME/omniplay/disney` (D1-LOGIN, REQ-DSN-030).
/// Directory 0700; the login data file in it is 0600 (`disney_auth::save_tokens`).
pub fn disney_dir() -> std::path::PathBuf {
    crate::migrate::paths().config.join("disney")
}

/// Service settings file: `$XDG_CONFIG_HOME/omniplay/services.json` (P1, REQ-PRF-031).
/// Read and written by `svcconfig`; directory 0700, file 0600.
pub fn services_file() -> std::path::PathBuf {
    crate::migrate::paths().config.join("services.json")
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

    #[test]
    fn empty_is_not_set() {
        assert_eq!(with(&[("OMNIPLAY_SUB_BG_OPACITY", ""), ("NFVIEW_SUB_BG_OPACITY", "60")]), got("NFVIEW_SUB_BG_OPACITY", "60"));
        assert_eq!(with(&[("OMNIPLAY_SUB_BG_OPACITY", "")]), None);
    }
}
