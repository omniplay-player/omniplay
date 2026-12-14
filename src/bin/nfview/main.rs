//! nfview: native GUI player. Entry only dispatches; each command lives in commands/<name>.rs.
mod commands;

fn main() -> anyhow::Result<()> {
    // First, while main is the only thread: it sets a Vulkan loader variable (TD-PSS-VULKAN).
    nfplay::gpu_select::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.split_first() {
        Some((cmd, rest)) => commands::run(cmd, rest),
        None => commands::run("help", &[]),
    }
}
