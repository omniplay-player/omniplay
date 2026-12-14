//! login <service>: user types credentials in the terminal (TD-RENAME-CLI, REQ-CLI-052).
//! `netflix`: `netflix::login` (hidden prompts, writes only the login data file, REQ-CLI-001).
//! No service or an unknown one: the services on stderr, exit code 2.
use anyhow::Result;

/// Services that have a login.
const SERVICES: &[&str] = &["netflix"];
/// Exit code for no service or an unknown one.
const USAGE_EXIT: i32 = 2;

pub fn run(args: &[String]) -> Result<()> {
    match args {
        [s] if s == "netflix" => omniplay::netflix::login(),
        _ => {
            if let [s, ..] = args {
                eprintln!("unknown service: {s}");
            }
            eprintln!("usage: omniplay login <service>; services: {}", SERVICES.join(", "));
            std::process::exit(USAGE_EXIT);
        }
    }
}
