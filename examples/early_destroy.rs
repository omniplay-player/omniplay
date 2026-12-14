//! Regression test for DEF-CDM-EARLY-DESTROY.
//!
//! Widevine starts an internal thread during Initialize that runs for about
//! 1 s, also after `Destroy`. If the CDM library is unloaded (`dlclose`) in
//! that time, the thread crashes (SIGSEGV). This program drops a `Cdm` right
//! after it is created. Uses only the public Sintel test content; it sends no
//! license request.
//!
//! Build and run:
//!   cargo build --release --example early_destroy
//!   ./target/release/examples/early_destroy <mode> [delay_ms]
//!
//! Modes:
//!   load       Cdm::load (Initialize done), then drop.
//!   challenge  load + license_challenge (state after a failed license
//!              request), then drop. Default.
//!   pump       challenge, call pump() for delay_ms, then drop.
//! delay_ms: wait before the drop (load, challenge: sleep). Default 0.
//!
//! Environment:
//!   ROUNDS=N   create and drop the Cdm N times in one process. Default 1.
//!   NOWAIT=1   exit right after the last drop. Without it, the program
//!              waits 2 s after the last drop and prints the thread list.
//!
//! Expected result: exit 0 for every mode, delay and environment setting,
//! and no new entry in `coredumpctl list early_destroy`.
//! Before the fix, `load` and `challenge` with delay 0 exited with 139.

use base64::Engine;
use omniplay::{cdm::Cdm, storage_dir, testcontent, DEFAULT_CDM};
use std::time::{Duration, Instant};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("challenge");
    if !matches!(mode, "load" | "challenge" | "pump") {
        anyhow::bail!("unknown mode {mode} (load, challenge, pump)");
    }
    let delay = Duration::from_millis(args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0));
    let rounds: u32 = std::env::var("ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(1);

    for round in 0..rounds {
        let mut c = Cdm::load(DEFAULT_CDM, &storage_dir())?;
        if mode != "load" {
            let pssh = base64::engine::general_purpose::STANDARD.decode(testcontent::PSSH)?;
            let ch = c.license_challenge(&pssh)?;
            eprintln!("[early_destroy] challenge {} bytes", ch.len());
        }
        if mode == "pump" {
            let end = Instant::now() + delay;
            while Instant::now() < end {
                c.pump();
                std::thread::sleep(Duration::from_millis(5));
            }
        } else {
            std::thread::sleep(delay);
        }
        drop(c);
        eprintln!("[early_destroy] round {round} dropped; threads={:?}", threads());
    }

    if std::env::var_os("NOWAIT").is_none() {
        for _ in 0..4 {
            std::thread::sleep(Duration::from_millis(500));
            eprintln!("[early_destroy] +500ms threads={:?}", threads());
        }
    }
    eprintln!("[early_destroy] ok");
    Ok(())
}

/// Names of this process's threads (to see the CDM thread outlive Destroy).
fn threads() -> Vec<String> {
    let Ok(dir) = std::fs::read_dir("/proc/self/task") else { return Vec::new() };
    dir.filter_map(|e| std::fs::read_to_string(e.ok()?.path().join("comm")).ok())
        .map(|s| s.trim().to_string())
        .collect()
}
