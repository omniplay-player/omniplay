//! login <service>: user types credentials in the terminal (TD-RENAME-CLI, REQ-CLI-052).
//! `netflix`: `netflix::login` (hidden prompts, writes only the login data file, REQ-CLI-001).
//! `disney`: `disney_auth::login` (email, then hidden password or 6-digit code; D1-LOGIN). A failure
//! prints one line on stderr and exits 1 (human verification: `需要在網頁版登入`).
//! No service or an unknown one: the services on stderr, exit code 2.
use anyhow::Result;

/// Services that have a login.
const SERVICES: &[&str] = &["netflix", "disney"];
/// Exit code for no service or an unknown one.
const USAGE_EXIT: i32 = 2;

pub fn run(args: &[String]) -> Result<()> {
    match args {
        [s] if s == "netflix" => omniplay::netflix::login(),
        [s] if s == "disney" => {
            if let Err(e) = omniplay::disney_auth::login() {
                eprintln!("{e:#}");
                std::process::exit(1);
            }
            Ok(())
        }
        _ => {
            if let [s, ..] = args {
                eprintln!("unknown service: {s}");
            }
            eprintln!("usage: omniplay login <service>; services: {}", SERVICES.join(", "));
            std::process::exit(USAGE_EXIT);
        }
    }
}
