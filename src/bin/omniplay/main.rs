//! omniplay: native GUI player. Entry only dispatches; each command lives in commands/<name>.rs.
//! No arguments, or options only (`--fake <dir>`): the browse window, as `browse` (REQ-CLI-050).
mod commands;

fn main() -> anyhow::Result<()> {
    // Windows (REQ-XPL-030): only `--version`, the help, `browse --fake` and `test-*` run until
    // X1-windows-play; the other commands send requests to the services (REQ-XPL-025).
    #[cfg(windows)]
    if !omniplay::platform::windows::supported(&std::env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("此平台不支援");
        std::process::exit(1);
    }
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("omniplay {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    // First, while main is the only thread: it sets a Vulkan loader variable (TD-PSS-VULKAN).
    omniplay::gpu_select::init();
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // `--sub-twterms on|off` (REQ-PLAY-059) and `--sub-twterms-log` (REQ-PLAY-064) work with
    // every command.
    omniplay::subs_twterms::init(&mut args);
    match args.split_first() {
        None => commands::run("browse", &[]),
        Some((cmd, _)) if matches!(cmd.as_str(), "--help" | "-h" | "help") => commands::run("help", &[]),
        Some((cmd, _)) if cmd.starts_with('-') => commands::run("browse", &args),
        Some((cmd, rest)) => commands::run(cmd, rest),
    }
}
