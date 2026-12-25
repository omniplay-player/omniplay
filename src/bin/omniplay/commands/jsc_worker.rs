//! jsc-worker (hidden): the sandboxed child process of the YouTube solver (Y-JSC-ISOLATE).
//!
//! Not in the help. The player starts it itself (`omniplay jsc-worker`, empty environment) and
//! speaks one JSON line per request on stdin and stdout. Linux: enters the sandbox first
//! (`platform::linux_sandbox`). Other platforms: prints that it is not supported, exit code 1
//! (YouTube is not open on Windows, REQ-YT-060).
use anyhow::Result;

#[cfg(target_os = "linux")]
pub fn run(_args: &[String]) -> Result<()> {
    // `_exit`: no destructors, and the pipes are already flushed by the loop.
    omniplay::platform::exit_now(omniplay::youtube_jsc_worker::run())
}

#[cfg(not(target_os = "linux"))]
pub fn run(_args: &[String]) -> Result<()> {
    eprintln!("jsc-worker: 此平台不支援");
    std::process::exit(1)
}
