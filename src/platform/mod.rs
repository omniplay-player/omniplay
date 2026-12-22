//! Platform-specific code (REQ-XPL-024, REQ-XPL-030). Shared code calls the functions of this
//! file; the platform files hold the rules.
//! - Linux (unix): `xdg`, the XDG base directories.
//! - Windows: `windows`, `%APPDATA%` and `%LOCALAPPDATA%`. Its functions only read the
//!   environment through a parameter, so it builds on every platform and its unit tests run on
//!   Linux.

use std::ffi::OsString;
use std::path::PathBuf;

pub mod windows;
#[cfg(unix)]
pub mod xdg;

#[cfg(windows)]
use windows as imp;
#[cfg(unix)]
use xdg as imp;

/// Reads one environment variable. The platform files take it as a parameter (tests inject one).
pub type Env<'a> = &'a dyn Fn(&str) -> Option<OsString>;

fn env(k: &str) -> Option<OsString> {
    std::env::var_os(k)
}

/// Base of the config directory `omniplay/` (settings, login data).
pub fn config_home() -> PathBuf {
    imp::config_home(&env)
}

/// Base of the data directory `omniplay/` (player data, CDM state).
pub fn data_home() -> PathBuf {
    imp::data_home(&env)
}

/// Base of the cache directories `omniplay/catalog` and `omniplay/posters`.
pub fn cache_home() -> PathBuf {
    imp::cache_home(&env)
}

/// Exit at once with `code`. Linux: `_exit`, which skips static destructors that would crash a
/// CDM still in use (DEF-EXIT-SEGV). Windows has no CDM (REQ-XPL-030): `std::process::exit`.
pub fn exit_now(code: i32) -> ! {
    #[cfg(unix)]
    // SAFETY: `_exit` ends the process; nothing runs after it.
    unsafe {
        libc::_exit(code)
    }
    #[cfg(not(unix))]
    std::process::exit(code)
}
