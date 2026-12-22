//! Windows (X1-windows-build, REQ-XPL-030). Every function reads the environment only through a
//! parameter, so this file builds on Linux too and its unit tests run there.
//! - config: `%APPDATA%` (roaming), else `%USERPROFILE%\AppData\Roaming`.
//! - data and cache: `%LOCALAPPDATA%`, else `%USERPROFILE%\AppData\Local`. Data (`cdm/`) and
//!   the caches (`catalog/`, `posters/`) have different names under `omniplay/`.
//! - An empty variable counts as not set. No `.config`, `.local` or `.cache` directory.

use super::Env;
use std::path::PathBuf;

fn var(get: Env, k: &str) -> Option<PathBuf> {
    get(k).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn profile(get: Env, sub: &str) -> PathBuf {
    var(get, "USERPROFILE").unwrap_or_default().join("AppData").join(sub)
}

pub fn config_home(get: Env) -> PathBuf {
    var(get, "APPDATA").unwrap_or_else(|| profile(get, "Roaming"))
}

pub fn data_home(get: Env) -> PathBuf {
    var(get, "LOCALAPPDATA").unwrap_or_else(|| profile(get, "Local"))
}

pub fn cache_home(get: Env) -> PathBuf {
    data_home(get)
}

/// The one error line for content that needs the Widevine CDM (REQ-XPL-030, decision 54).
pub const NO_CDM: &str = "error: 此平台沒有 Widevine CDM 的播放路徑，不能播放這個內容（REQ-XPL-030）";

/// Content needs the CDM: print [`NO_CDM`] and exit 1. No libav fallback (decision 54).
pub fn no_cdm() -> ! {
    eprintln!("{NO_CDM}");
    std::process::exit(1)
}

/// Commands of the Windows build until X1-windows-play: `--version`, the help, `browse --fake
/// <dir>` and the `test-*` commands (public test content). The other commands send requests to
/// the services with the Linux client identity, which would claim another operating system
/// (REQ-XPL-025): the build prints "此平台不支援" for them. `args`: the arguments after the
/// program name.
pub fn supported(args: &[String]) -> bool {
    match args.first().map(String::as_str) {
        Some("--version" | "--help" | "-h" | "help") => true,
        Some("browse") => args.iter().any(|a| a == "--fake"),
        Some(c) if c.starts_with("test-") => true,
        // No command: `browse`. Options only: `browse` with them.
        Some(c) if c.starts_with('-') => args.iter().any(|a| a == "--fake"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::path::Component;

    fn env(vars: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> {
        move |k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| OsString::from(v))
    }

    const WIN: &[(&str, &str)] = &[
        ("APPDATA", r"C:\Users\u\AppData\Roaming"),
        ("LOCALAPPDATA", r"C:\Users\u\AppData\Local"),
        ("USERPROFILE", r"C:\Users\u"),
        // Set by some Windows shells (Git Bash, MSYS2); never used here.
        ("HOME", "/home/u"),
    ];

    fn no_unix_dirs(p: &std::path::Path) {
        for c in p.components() {
            if let Component::Normal(n) = c {
                assert!(![".config", ".local", ".cache"].contains(&n.to_str().unwrap()), "{}", p.display());
            }
        }
        // On Linux the backslash is no separator: check the text too.
        for bad in [".config", ".local", ".cache", "/home/u"] {
            assert!(!p.to_string_lossy().contains(bad), "{}", p.display());
        }
    }

    #[test]
    fn dirs_appdata_localappdata() {
        let e = env(WIN);
        assert_eq!(config_home(&e), PathBuf::from(r"C:\Users\u\AppData\Roaming"));
        assert_eq!(data_home(&e), PathBuf::from(r"C:\Users\u\AppData\Local"));
        assert_eq!(cache_home(&e), PathBuf::from(r"C:\Users\u\AppData\Local"));
        for p in [config_home(&e), data_home(&e), cache_home(&e)] {
            no_unix_dirs(&p.join("omniplay"));
        }
    }

    #[test]
    fn dirs_profile_fallback() {
        let e = env(&[("APPDATA", ""), ("USERPROFILE", r"C:\Users\u"), ("HOME", "/home/u")]);
        assert_eq!(config_home(&e), PathBuf::from(r"C:\Users\u").join("AppData").join("Roaming"));
        assert_eq!(data_home(&e), PathBuf::from(r"C:\Users\u").join("AppData").join("Local"));
        no_unix_dirs(&config_home(&e));
        no_unix_dirs(&data_home(&e));
    }

    #[test]
    fn dirs_state_paths_under_appdata() {
        // The same joins as `migrate` and `userenv`: settings and services under %APPDATA%,
        // CDM data and caches under %LOCALAPPDATA%.
        let e = env(WIN);
        let b = crate::migrate::Bases { config_home: config_home(&e), data_home: data_home(&e) };
        let p = crate::migrate::lookup(&b);
        assert!(p.config.join("settings.json").starts_with(r"C:\Users\u\AppData\Roaming"));
        assert!(p.netflix.starts_with(r"C:\Users\u\AppData\Roaming"));
        assert!(p.data.join("cdm").starts_with(r"C:\Users\u\AppData\Local"));
        for d in [p.config, p.netflix, p.data, cache_home(&e).join("omniplay/posters")] {
            no_unix_dirs(&d);
        }
    }

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn supported_commands() {
        for a in [
            &["--version"][..],
            &["--help"],
            &["-h"],
            &["help"],
            &["browse", "--fake", r"tests\fixtures\browse"],
            &["--fake", r"tests\fixtures\browse"],
            &["test-play", "20"],
            &["test-hls", "cenc"],
        ] {
            assert!(supported(&args(a)), "{a:?}");
        }
    }

    #[test]
    fn service_commands_not_supported() {
        for a in [
            &[][..],
            &["browse"],
            &["login", "netflix"],
            &["play", "80000000"],
            &["play", "--fake", "80000000"],
            &["catalog", "home"],
            &["disney-open"],
            &["--sub-twterms", "on"],
        ] {
            assert!(!supported(&args(a)), "{a:?}");
        }
    }
}
