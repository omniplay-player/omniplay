//! login <service>: log in from the terminal (TD-RENAME-CLI, REQ-CLI-052).
//! `netflix`: `netflix::login`, a dedicated browser window (REQ-MSV-081); no browser: the hidden
//! prompts. `netflix --paste`: `netflix::login_paste` (hidden prompts, writes only the login data
//! file, REQ-CLI-001). A Netflix failure prints one line on stderr and exits 1.
//! `disney [--cdp <host:port>]`: `disney_login_browser::login`, a browser-assisted login: the
//! user logs in at a browser window, the program reads the result over CDP (REQ-DSN-030, lead
//! decision 182). No browser or no result: the user pastes the URL after the login.
//! `disney --from-browser`: `disney_auth::login_from_browser` (hidden prompt for the web
//! `refreshToken` value; D1-LOGIN-BROWSER, REQ-DSN-032). A Disney+ failure prints one line on
//! stderr and exits 1 (human verification: `需要在網頁版登入`); Ctrl-C exits 130.
//! `--help`: the usage on stdout. No service, an unknown one or an unknown option: the usage on
//! stderr, exit code 2.
use anyhow::Result;
use omniplay::{disney_auth, disney_login_browser};

/// Services that have a login.
const SERVICES: &[&str] = &["netflix", "disney", "youtube"];
/// Exit code for no service or an unknown one.
const USAGE_EXIT: i32 = 2;

pub fn run(args: &[String]) -> Result<()> {
    match args {
        [s] if s == "netflix" => netflix(omniplay::netflix::login()),
        [s, o] if s == "netflix" && o == "--paste" => netflix(omniplay::netflix::login_paste()),
        [s] if s == "youtube" => youtube(omniplay::youtube_login::login()),
        [s, o] if s == "youtube" && o == "--paste" => youtube(omniplay::youtube_login::login_paste()),
        [s] if s == "disney" => disney(disney_login_browser::login(None)),
        [s, o, addr] if s == "disney" && o == "--cdp" => disney(disney_login_browser::login(Some(addr))),
        [s, o] if s == "disney" && o == "--from-browser" => disney(disney_auth::login_from_browser()),
        [h] if h == "--help" || h == "-h" => {
            println!("{}", usage());
            Ok(())
        }
        _ => {
            match args {
                [s] => eprintln!("unknown service: {s}"),
                [_, o, ..] => eprintln!("unknown option: {o}"),
                [] => {}
            }
            eprintln!("{}", usage());
            std::process::exit(USAGE_EXIT);
        }
    }
}

/// `omniplay logout <service>`: only `youtube` (Y-LOGIN).
pub fn run_logout(args: &[String]) -> Result<()> {
    match args {
        [s] if s == "youtube" => youtube(omniplay::youtube_login::logout()),
        _ => {
            eprintln!("usage: omniplay logout youtube");
            std::process::exit(USAGE_EXIT);
        }
    }
}

/// Netflix result: the error on stderr, exit 1 (REQ-MSV-081: no login in 5 minutes).
fn netflix(r: Result<()>) -> Result<()> {
    if let Err(e) = r {
        eprintln!("{e:#}");
        std::process::exit(1);
    }
    omniplay::login_lastok::record(omniplay::service::ServiceId::Netflix);
    Ok(())
}

/// YouTube result: the error on stderr, exit 1.
fn youtube(r: Result<()>) -> Result<()> {
    if let Err(e) = r {
        eprintln!("{e:#}");
        std::process::exit(if disney_auth::is_cancelled(&e) { disney_auth::CANCEL_EXIT } else { 1 });
    }
    Ok(())
}

/// Usage line: the services, then the Disney+ option (REQ-DSN-033).
fn usage() -> String {
    format!(
        "usage: omniplay login <service>; services: {}\n       omniplay login netflix  log in at a dedicated browser window\n       omniplay login netflix --paste  paste the cookie values (no echo)\n       omniplay login disney [--cdp <host:port>]  log in at a browser window (--cdp: use a Chrome that is already running)\n       omniplay login disney --from-browser  paste the web refreshToken value\n       omniplay login youtube  log in at a dedicated browser window\n       omniplay login youtube --paste  paste the browser Cookie header (no echo)\n       omniplay logout youtube  remove the YouTube login",
        SERVICES.join(", ")
    )
}

/// Disney+ result: the error on stderr, then exit with `exit_code`.
fn disney(r: Result<()>) -> Result<()> {
    if let Err(e) = r {
        eprintln!("{e:#}");
        std::process::exit(exit_code(&e));
    }
    omniplay::login_lastok::record(omniplay::service::ServiceId::Disney);
    Ok(())
}

/// `CANCEL_EXIT` (130) for Ctrl-C (`DisneyError::Cancelled`), 1 for other failures.
fn exit_code(e: &anyhow::Error) -> i32 {
    if disney_auth::is_cancelled(e) { disney_auth::CANCEL_EXIT } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use omniplay::disney_auth::DisneyError;

    #[test]
    fn usage_lists_from_browser() {
        let u = usage();
        assert!(u.starts_with("usage: omniplay login <service>; services: netflix, disney, youtube\n"));
        assert!(u.contains("omniplay login disney --from-browser"));
        assert!(u.contains("omniplay login disney [--cdp <host:port>]"));
        assert!(!u.contains("password"));
    }

    #[test]
    fn cancel_exits_130() {
        assert_eq!(exit_code(&DisneyError::Cancelled.into()), 130);
        assert_eq!(exit_code(&anyhow::Error::from(DisneyError::Cancelled).context("x")), 130);
        assert_eq!(exit_code(&DisneyError::InputRejected.into()), 1);
        assert_eq!(exit_code(&DisneyError::BrowserNotLoggedIn.into()), 1);
        assert_eq!(exit_code(&anyhow::anyhow!("other")), 1);
    }
}
