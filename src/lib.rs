#![recursion_limit = "256"]
//! nfplay library: CDM host, Netflix MSL client, fMP4 handling, playback.

pub mod bench;
pub mod cdm;
pub mod ffdec;
pub mod mp4;
pub mod msl;
pub mod netflix;
pub mod player;

use std::path::PathBuf;

pub const DEFAULT_CDM: &str =
    "/opt/google/chrome/WidevineCdm/_platform_specific/linux_x64/libwidevinecdm.so";

/// CDM private state directory (device certificate).
pub fn storage_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap()).join(".local/share"));
    base.join("nfplay/cdm")
}
