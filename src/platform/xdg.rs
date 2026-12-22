//! Linux base directories: the XDG variables, else their `$HOME` defaults. An empty variable
//! counts as not set.
//! - config: `$XDG_CONFIG_HOME`, else `$HOME/.config` (no `HOME`: panic, as before).
//! - data: `$XDG_DATA_HOME`, else `$HOME/.local/share` (no `HOME`: panic, as before).
//! - cache: `$XDG_CACHE_HOME`, else `$HOME/.cache` (no `HOME`: `.cache`, as before).

use super::Env;
use std::path::PathBuf;

fn var(get: Env, k: &str) -> Option<PathBuf> {
    get(k).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn home(get: Env) -> PathBuf {
    get("HOME").map(PathBuf::from).expect("HOME is not set")
}

pub fn config_home(get: Env) -> PathBuf {
    var(get, "XDG_CONFIG_HOME").unwrap_or_else(|| home(get).join(".config"))
}

pub fn data_home(get: Env) -> PathBuf {
    var(get, "XDG_DATA_HOME").unwrap_or_else(|| home(get).join(".local/share"))
}

pub fn cache_home(get: Env) -> PathBuf {
    var(get, "XDG_CACHE_HOME").unwrap_or_else(|| PathBuf::from(get("HOME").unwrap_or_default()).join(".cache"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    fn env(vars: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> {
        move |k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| OsString::from(v))
    }

    #[test]
    fn xdg_set() {
        let e = env(&[("HOME", "/home/u"), ("XDG_CONFIG_HOME", "/c"), ("XDG_DATA_HOME", "/d"), ("XDG_CACHE_HOME", "/x")]);
        assert_eq!(config_home(&e), PathBuf::from("/c"));
        assert_eq!(data_home(&e), PathBuf::from("/d"));
        assert_eq!(cache_home(&e), PathBuf::from("/x"));
    }

    #[test]
    fn home_defaults_also_for_empty() {
        for e in [env(&[("HOME", "/home/u")]), env(&[("HOME", "/home/u"), ("XDG_CONFIG_HOME", ""), ("XDG_DATA_HOME", ""), ("XDG_CACHE_HOME", "")])] {
            assert_eq!(config_home(&e), PathBuf::from("/home/u/.config"));
            assert_eq!(data_home(&e), PathBuf::from("/home/u/.local/share"));
            assert_eq!(cache_home(&e), PathBuf::from("/home/u/.cache"));
        }
    }

    #[test]
    fn cache_without_home() {
        assert_eq!(cache_home(&env(&[])), PathBuf::from(".cache"));
    }
}
