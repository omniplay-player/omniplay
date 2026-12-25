//! omniplay: native GUI player. Entry only dispatches; each command lives in commands/<name>.rs.
//! No arguments, or options only (`--fake <dir>`): the browse window, as `browse` (REQ-CLI-050).
// No console window on a double click (DEF-WIN-CONSOLE); `console::attach` gets the output of a
// command line back. Not in the test build: the test harness keeps its console.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
mod commands;

fn main() -> anyhow::Result<()> {
    // First: everything printed before it would be lost.
    #[cfg(windows)]
    omniplay::platform::windows::console::attach();
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // `--sub-twterms on|off` (REQ-PLAY-059) and `--sub-twterms-log` (REQ-PLAY-064) work with
    // every command. It only parses: no thread, no file.
    omniplay::subs_twterms::init(&mut args);
    // Windows (REQ-XPL-030, REQ-XPL-025): the command gate on the same `args` as the dispatch
    // below; `browse` checks its parsed `--fake` itself.
    #[cfg(windows)]
    if !omniplay::platform::windows::supported(&args) {
        eprintln!("{}", omniplay::platform::windows::NOT_SUPPORTED);
        std::process::exit(1);
    }
    if args.first().map(String::as_str) == Some("--version") {
        // The commit tells the artifacts apart (X1-WIN-M1).
        println!("omniplay {} ({})", env!("CARGO_PKG_VERSION"), env!("OMNIPLAY_COMMIT"));
        return Ok(());
    }
    // Before any thread starts: it sets a Vulkan loader variable (TD-PSS-VULKAN).
    omniplay::gpu_select::init();
    match args.split_first() {
        None => commands::run("browse", &[]),
        Some((cmd, _)) if matches!(cmd.as_str(), "--help" | "-h" | "help") => commands::run("help", &[]),
        Some((cmd, _)) if cmd.starts_with('-') => commands::run("browse", &args),
        Some((cmd, rest)) => commands::run(cmd, rest),
    }
}
