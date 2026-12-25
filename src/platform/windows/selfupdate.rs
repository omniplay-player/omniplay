//! Replace the running executable (X1-WIN-AUTOUPDATE, REQ-XPL-039). Portable: it only renames and
//! copies files, so its unit tests run on Linux too. The file is called from `update.rs`.
//!
//! A running `omniplay.exe` cannot be overwritten, but it can be renamed. So: the current file
//! becomes `omniplay.exe.old`, the new file takes its place, and the next start deletes the
//! `.old` file (`cleanup_old`). No registry, no scheduled task, no service, no administrator
//! right: if the folder is not writable the rename fails and the caller shows `MANUAL_HELP`.

use std::path::{Path, PathBuf};

/// Shown when the files cannot be replaced (for example no write right on the folder).
pub const MANUAL_HELP: &str = "無法自動更新：請從 GitHub Release 下載新版 exe，關閉 omniplay 後手動取代。";

/// `<exe>.old`: the name is the file name plus `.old`.
pub fn old_path(exe: &Path) -> PathBuf {
    let mut s = exe.as_os_str().to_owned();
    s.push(".old");
    PathBuf::from(s)
}

/// Put `new` at the place of `exe`. The old file stays as `<exe>.old`. On any failure `exe` is
/// as before and the result is `Err` (the text for the screen, no path in it).
pub fn replace(exe: &Path, new: &Path) -> Result<(), String> {
    let old = old_path(exe);
    // A `.old` of an earlier update that could not be deleted (it was still running).
    if old.exists() {
        std::fs::remove_file(&old).map_err(|_| MANUAL_HELP.to_string())?;
    }
    std::fs::rename(exe, &old).map_err(|_| MANUAL_HELP.to_string())?;
    // Same volume: rename. Another volume: copy next to `exe`, then rename.
    let put = std::fs::rename(new, exe).or_else(|_| {
        let mut tmp = exe.as_os_str().to_owned();
        tmp.push(".new");
        let tmp = PathBuf::from(tmp);
        let r = std::fs::copy(new, &tmp).and_then(|_| std::fs::rename(&tmp, exe));
        if r.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        r
    });
    if put.is_err() {
        // Put the old file back: the program keeps its place.
        let _ = std::fs::rename(&old, exe);
        return Err(MANUAL_HELP.to_string());
    }
    // The copy case leaves the download behind.
    let _ = std::fs::remove_file(new);
    Ok(())
}

/// At start: delete `<exe>.old` of an earlier update. Returns true when a file was deleted.
pub fn cleanup_old(exe: &Path) -> bool {
    std::fs::remove_file(old_path(exe)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("selfupdate-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn replace_keeps_old_and_cleanup_deletes_it() {
        let d = dir("ok");
        let (exe, new) = (d.join("omniplay.exe"), d.join("new.exe"));
        std::fs::write(&exe, b"old").unwrap();
        std::fs::write(&new, b"new").unwrap();
        replace(&exe, &new).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert_eq!(std::fs::read(old_path(&exe)).unwrap(), b"old");
        assert!(!new.exists());
        assert!(cleanup_old(&exe));
        assert!(!old_path(&exe).exists());
        assert!(!cleanup_old(&exe), "nothing left to delete");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// REQ-XPL-039 (2): the rename fails, `omniplay.exe` is as before, the result is the help text.
    #[cfg(unix)]
    #[test]
    fn read_only_folder_keeps_exe() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("ro");
        let sub = d.join("app");
        std::fs::create_dir_all(&sub).unwrap();
        let (exe, new) = (sub.join("omniplay.exe"), d.join("new.exe"));
        std::fs::write(&exe, b"old").unwrap();
        std::fs::write(&new, b"new").unwrap();
        std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(0o555)).unwrap();
        let r = replace(&exe, &new);
        std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(0o755)).unwrap();
        // A root user ignores the mode: then the test says nothing.
        if r.is_ok() {
            let _ = std::fs::remove_dir_all(&d);
            return;
        }
        assert_eq!(r, Err(MANUAL_HELP.to_string()));
        assert_eq!(std::fs::read(&exe).unwrap(), b"old");
        assert!(!old_path(&exe).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Step 2 fails (the new file is missing): `exe` has its content, no `.old` and no `.new`.
    #[test]
    fn put_failure_restores_exe() {
        let d = dir("put-fail");
        let exe = d.join("omniplay.exe");
        std::fs::write(&exe, b"old").unwrap();
        assert_eq!(replace(&exe, &d.join("missing.exe")), Err(MANUAL_HELP.to_string()));
        assert_eq!(std::fs::read(&exe).unwrap(), b"old");
        assert!(!old_path(&exe).exists());
        assert!(!d.join("omniplay.exe.new").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn missing_exe_fails_with_help() {
        let d = dir("missing");
        let new = d.join("new.exe");
        std::fs::write(&new, b"new").unwrap();
        assert_eq!(replace(&d.join("omniplay.exe"), &new), Err(MANUAL_HELP.to_string()));
        assert!(new.exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
