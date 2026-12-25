//! YouTube login by pasted cookie (Y-LOGIN, REQ-YT-025, lead decision 72).
//!
//! `omniplay login youtube`: one hidden line from the terminal, the browser `Cookie` request
//! header. Kept in `$XDG_CONFIG_HOME/omniplay/youtube/cookies` (directory 0700, file 0600,
//! written to a temporary file and replaced by one `rename`). Only cookie names and their count
//! are printed. The cookie is never read from a command line argument or an environment variable.
//! `omniplay logout youtube` removes the file.
use anyhow::{anyhow, bail, Context, Result};
use std::path::{Path, PathBuf};

use crate::disney_auth::{Prompt, TermPrompt};

/// File name in the YouTube directory.
const COOKIES_FILE: &str = "cookies";
/// Names that exist only after a login (REQ-YT-025).
const LOGIN_NAMES: &[&str] = &["SAPISID", "__Secure-3PAPISID"];
/// Message for input without a login cookie.
pub const NOT_LOGGED_IN_MSG: &str = "這不是登入後的 cookie";
const EMPTY_MSG: &str = "沒有輸入 cookie";

/// `$XDG_CONFIG_HOME/omniplay/youtube`.
pub fn youtube_dir() -> PathBuf {
    crate::userenv::state_dirs().config.join("youtube")
}

/// `$XDG_CONFIG_HOME/omniplay/youtube/cookies`.
pub fn cookies_file() -> PathBuf {
    youtube_dir().join(COOKIES_FILE)
}

/// The cookie names of a `Cookie` header value, in order. Pairs are split at `;`.
fn names(header: &str) -> Vec<&str> {
    header.split(';').filter_map(|p| p.split_once('=')).map(|(n, _)| n.trim()).filter(|n| !n.is_empty()).collect()
}

/// The pasted line without a leading `Cookie:` label and without surrounding spaces.
fn clean(input: &str) -> &str {
    let t = input.trim();
    match t.get(..7) {
        Some(p) if p.eq_ignore_ascii_case("cookie:") => t[7..].trim(),
        _ => t,
    }
}

/// Check `input` and write it to `dir/cookies`. Returns the cookie names (never a value).
/// Input without `SAPISID` or `__Secure-3PAPISID`: nothing is written.
pub fn save(dir: &Path, input: &str) -> Result<Vec<String>> {
    let header = clean(input);
    if header.is_empty() {
        bail!(EMPTY_MSG);
    }
    if header.bytes().any(|b| !(0x20..=0x7e).contains(&b)) {
        bail!("cookie 有不能用的字元");
    }
    let found = names(header);
    if !found.iter().any(|n| LOGIN_NAMES.contains(n)) {
        bail!(NOT_LOGGED_IN_MSG);
    }
    crate::fsperm::dir(std::fs::DirBuilder::new().recursive(true), 0o700).create(dir).context("create the YouTube login directory")?;
    crate::fsperm::set(dir, 0o700)?;
    let tmp = dir.join(format!(".{COOKIES_FILE}.tmp"));
    let _ = std::fs::remove_file(&tmp);
    let r = write_tmp(&tmp, header).and_then(|()| std::fs::rename(&tmp, dir.join(COOKIES_FILE)).context("write the YouTube cookie file"));
    if let Err(e) = r {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(found.into_iter().map(str::to_string).collect())
}

fn write_tmp(tmp: &Path, header: &str) -> Result<()> {
    let mut f = crate::fsperm::open(std::fs::OpenOptions::new().write(true).create_new(true), 0o600).open(tmp).context("write the YouTube cookie file")?;
    std::io::Write::write_all(&mut f, header.as_bytes())?;
    f.sync_all()?;
    Ok(())
}

/// Remove `dir/cookies`. No file: not an error. Returns true when a file was removed.
pub fn remove(dir: &Path) -> Result<bool> {
    match std::fs::remove_file(dir.join(COOKIES_FILE)) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(anyhow!(e).context("remove the YouTube cookie file")),
    }
}

/// One line on stderr: the count and the names.
fn summary(n: &[String]) -> String {
    format!("YouTube: saved {} cookies: {}", n.len(), n.join(", "))
}

/// `omniplay login youtube`: hidden input from the terminal (or stdin without a terminal).
pub fn login() -> Result<()> {
    let input = TermPrompt.hidden("Cookie header (paste, no echo): ")?;
    let n = save(&youtube_dir(), input.expose())?;
    eprintln!("{}", summary(&n));
    Ok(())
}

/// `omniplay logout youtube`.
pub fn logout() -> Result<()> {
    let removed = remove(&youtube_dir())?;
    eprintln!("{}", if removed { "YouTube: logged out" } else { "YouTube: no login data" });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAKE: &str = "SID=fakesidvalue123; SAPISID=fakesapisidvalue456; HSID=fakehsid789";

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("omniplay-ytlogin-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d.join("omniplay/youtube")
    }

    fn cleanup(d: &Path) {
        let _ = std::fs::remove_dir_all(d.parent().and_then(Path::parent).unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn save_is_0600_and_same_content() {
        use std::os::unix::fs::PermissionsExt;
        let d = tmpdir("save");
        let n = save(&d, FAKE).unwrap();
        let f = d.join(COOKIES_FILE);
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::metadata(&d).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), FAKE);
        assert_eq!(n, ["SID", "SAPISID", "HSID"]);
        // Output has names and the count, no value.
        let s = summary(&n);
        assert!(s.contains("3 cookies") && s.contains("SAPISID"));
        for v in ["fakesidvalue123", "fakesapisidvalue456", "fakehsid789"] {
            assert!(!s.contains(v));
        }
        // No temporary file is left.
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        cleanup(&d);
    }

    #[test]
    fn error_text_has_no_value() {
        let d = tmpdir("err");
        let e = format!("{:#}", save(&d, "SID=fakesidvalue123; HSID=x").unwrap_err());
        assert!(!e.contains("fakesidvalue123"));
        cleanup(&d);
    }

    #[test]
    fn not_logged_in_is_refused_and_nothing_is_written() {
        let d = tmpdir("refuse");
        for bad in ["SID=a; HSID=b", "", "   ", "garbage", "SAPISIDX=1"] {
            assert!(save(&d, bad).is_err(), "{bad}");
        }
        let e = save(&d, "SID=a").unwrap_err().to_string();
        assert_eq!(e, NOT_LOGGED_IN_MSG);
        assert!(!d.exists());
        cleanup(&d);
    }

    #[test]
    fn secure_3papisid_and_cookie_label_accepted() {
        let d = tmpdir("alt");
        save(&d, "Cookie: __Secure-3PAPISID=v; X=y").unwrap();
        assert_eq!(std::fs::read_to_string(d.join(COOKIES_FILE)).unwrap(), "__Secure-3PAPISID=v; X=y");
        cleanup(&d);
    }

    #[test]
    fn control_characters_are_refused() {
        let d = tmpdir("ctl");
        assert!(save(&d, "SAPISID=a\nb=c").is_err());
        assert!(!d.exists());
        cleanup(&d);
    }

    #[test]
    fn failed_write_keeps_old_file_and_leaves_no_temp() {
        let d = tmpdir("fail");
        save(&d, FAKE).unwrap();
        // The target is a directory: rename of the file onto it fails.
        std::fs::remove_file(d.join(COOKIES_FILE)).unwrap();
        std::fs::create_dir(d.join(COOKIES_FILE)).unwrap();
        std::fs::write(d.join(COOKIES_FILE).join("x"), b"x").unwrap();
        assert!(save(&d, "SAPISID=new").is_err());
        let left: Vec<_> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, [std::ffi::OsString::from(COOKIES_FILE)]);
        cleanup(&d);
    }

    #[test]
    fn remove_deletes_and_missing_is_ok() {
        let d = tmpdir("rm");
        assert!(!remove(&d).unwrap());
        save(&d, FAKE).unwrap();
        assert!(remove(&d).unwrap());
        assert!(!d.join(COOKIES_FILE).exists());
        assert!(!remove(&d).unwrap());
        cleanup(&d);
    }
}
