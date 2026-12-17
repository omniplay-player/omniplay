//! Data directory names: omniplay paths, one-time rename from the old nfplay/nfview paths (TD-RENAME-DIRS, lead decision 58).
//!
//! | old | new |
//! |---|---|
//! | `$XDG_CONFIG_HOME/nfview` | `$XDG_CONFIG_HOME/omniplay` |
//! | `$XDG_CONFIG_HOME/nfplay` | `$XDG_CONFIG_HOME/omniplay/netflix` |
//! | `$XDG_DATA_HOME/nfplay`   | `$XDG_DATA_HOME/omniplay` |
//!
//! The first call to [`paths`] moves each old directory with `rename` (same file system, no copy, no
//! file reads, permissions kept) and leaves a symbolic link at the old path, so older binaries still
//! find their files (REQ-CLI-054, 055). `nfpoc` calls [`lookup_only`] first and never moves anything
//! (REQ-CLI-060). Log lines carry only the result, never file names or contents.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Resolved directories for this process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paths {
    /// Player settings (`$XDG_CONFIG_HOME/omniplay`).
    pub config: PathBuf,
    /// Netflix cookies and MSL session data (`$XDG_CONFIG_HOME/omniplay/netflix`).
    pub netflix: PathBuf,
    /// Player data, CDM state under `cdm/` (`$XDG_DATA_HOME/omniplay`).
    pub data: PathBuf,
}

/// Base directories: `$XDG_CONFIG_HOME` and `$XDG_DATA_HOME` with their `$HOME` defaults.
#[derive(Clone, Debug)]
pub struct Bases {
    pub config_home: PathBuf,
    pub data_home: PathBuf,
}

impl Bases {
    pub fn from_env() -> Self {
        let home = || PathBuf::from(std::env::var_os("HOME").expect("HOME is not set"));
        let xdg = |var: &str, dflt: &str| {
            std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(dflt))
        };
        Bases { config_home: xdg("XDG_CONFIG_HOME", ".config"), data_home: xdg("XDG_DATA_HOME", ".local/share") }
    }
}

/// One row of the table, in table order.
struct Row {
    name: &'static str,
    old: PathBuf,
    new: PathBuf,
}

fn rows(b: &Bases) -> [Row; 3] {
    let config = b.config_home.join("omniplay");
    [
        Row { name: "config", old: b.config_home.join("nfview"), new: config.clone() },
        Row { name: "netflix", old: b.config_home.join("nfplay"), new: config.join("netflix") },
        Row { name: "data", old: b.data_home.join("nfplay"), new: b.data_home.join("omniplay") },
    ]
}

fn paths_of(r: [PathBuf; 3]) -> Paths {
    let [config, netflix, data] = r;
    Paths { config, netflix, data }
}

fn is_real_dir(p: &Path) -> bool {
    std::fs::symlink_metadata(p).map(|m| m.is_dir()).unwrap_or(false)
}

fn exists_no_follow(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok()
}

/// Move the old directories to the new names (REQ-CLI-055). Returns the paths to use. Every
/// result line goes to `log` (stderr in the player).
pub fn migrate(b: &Bases, log: &mut dyn FnMut(String)) -> Paths {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut config_failed = false;
    for row in rows(b) {
        let Row { name, old, new } = row;
        if !is_real_dir(&old) {
            // Nothing to move: not there, or already a link from an earlier move.
            out.push(new);
            continue;
        }
        if exists_no_follow(&new) {
            log(format!("warning: migrate {name} skipped reason=both-exist; using the new directory, the old one is left as is"));
            out.push(new);
            continue;
        }
        if name == "netflix" && config_failed {
            // Keep the netflix data next to the config root that is in use.
            log(format!("warning: migrate {name} skipped reason=config-not-moved; using the old directory"));
            out.push(old);
            continue;
        }
        let moved = new
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::rename(&old, &new));
        match moved {
            Ok(()) => {
                #[cfg(unix)]
                let linked = std::os::unix::fs::symlink(&new, &old);
                #[cfg(not(unix))]
                let linked: std::io::Result<()> = Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "此平台不支援"));
                match linked {
                    Ok(()) => log(format!("migrate {name} ok")),
                    Err(e) => log(format!("warning: migrate {name} ok, old-path link failed reason={:?}", e.kind())),
                }
                out.push(new);
            }
            Err(e) => {
                log(format!("warning: migrate {name} skipped reason=rename-failed:{:?}; using the old directory", e.kind()));
                config_failed |= name == "config";
                out.push(old);
            }
        }
    }
    paths_of(out.try_into().expect("3 rows"))
}

/// `nfpoc` rule (REQ-CLI-060): the new path if it exists, else the old path if it exists, else the
/// new path. Never moves anything.
pub fn lookup(b: &Bases) -> Paths {
    let r = rows(b).map(|Row { old, new, .. }| if new.exists() || !old.exists() { new } else { old });
    paths_of(r)
}

static PATHS: OnceLock<Paths> = OnceLock::new();

/// Paths for this process. The first call moves the old directories (see [`migrate`]) unless
/// [`lookup_only`] ran first. Call it only when a command needs a config or data path, so that
/// `--help` and usage errors do not move anything.
pub fn paths() -> &'static Paths {
    PATHS.get_or_init(|| migrate(&Bases::from_env(), &mut |l| eprintln!("{l}")))
}

/// For `nfpoc`: resolve with [`lookup`] and never move. Call before any path is used.
pub fn lookup_only() {
    PATHS.get_or_init(|| lookup(&Bases::from_env()));
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// Temporary `HOME` with `XDG_CONFIG_HOME` and `XDG_DATA_HOME` under it.
    struct Tmp {
        home: PathBuf,
        b: Bases,
    }

    impl Tmp {
        fn new(tag: &str) -> Self {
            let home = std::env::temp_dir().join(format!("omniplay-migrate-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&home);
            let b = Bases { config_home: home.join("xdg-config"), data_home: home.join("xdg-data") };
            std::fs::create_dir_all(&b.config_home).unwrap();
            std::fs::create_dir_all(&b.data_home).unwrap();
            Tmp { home, b }
        }
        fn c(&self, p: &str) -> PathBuf {
            self.b.config_home.join(p)
        }
        fn d(&self, p: &str) -> PathBuf {
            self.b.data_home.join(p)
        }
        /// A directory (mode 700) with a fake file (mode 600).
        fn fake(&self, dir: &Path, file: &str, body: &str) {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).unwrap();
            let f = dir.join(file);
            std::fs::write(&f, body).unwrap();
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        fn run(&self) -> (Paths, Vec<String>) {
            let mut log = Vec::new();
            let p = migrate(&self.b, &mut |l| log.push(l));
            (p, log)
        }
        /// Old-layout user: nfview config, nfplay config, nfplay data (with cdm).
        fn old_layout(&self) {
            self.fake(&self.c("nfview"), "settings.json", "fake-settings");
            self.fake(&self.c("nfplay"), "cookies.json", "fake-cookies");
            self.fake(&self.d("nfplay/cdm"), "cert.bin", "fake-cert");
        }
    }

    impl Drop for Tmp {
        fn drop(&mut self) {
            for p in [&self.b.config_home, &self.b.data_home] {
                let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755));
            }
            let _ = std::fs::remove_dir_all(&self.home);
        }
    }

    fn mode(p: &Path) -> u32 {
        std::fs::metadata(p).unwrap().permissions().mode() & 0o777
    }

    fn is_link_to(old: &Path, new: &Path) -> bool {
        std::fs::read_link(old).map(|t| t == new).unwrap_or(false)
    }

    fn new_paths(t: &Tmp) -> Paths {
        Paths { config: t.c("omniplay"), netflix: t.c("omniplay/netflix"), data: t.d("omniplay") }
    }

    // REQ-CLI-055 (1): one move per row, permissions kept, old path is a link to the new path.
    #[test]
    fn migrate_moves_and_links() {
        let t = Tmp::new("move");
        t.old_layout();
        let (p, log) = t.run();
        assert_eq!(p, new_paths(&t));
        assert_eq!(log, ["migrate config ok", "migrate netflix ok", "migrate data ok"]);
        assert_eq!(std::fs::read_to_string(t.c("omniplay/settings.json")).unwrap(), "fake-settings");
        assert_eq!(std::fs::read_to_string(t.c("omniplay/netflix/cookies.json")).unwrap(), "fake-cookies");
        assert_eq!(std::fs::read_to_string(t.d("omniplay/cdm/cert.bin")).unwrap(), "fake-cert");
        assert_eq!(mode(&t.c("omniplay/netflix/cookies.json")), 0o600);
        assert_eq!(mode(&t.c("omniplay/netflix")), 0o700);
        assert_eq!(mode(&t.c("omniplay")), 0o700);
        assert_eq!(mode(&t.d("omniplay/cdm/cert.bin")), 0o600);
        assert!(is_link_to(&t.c("nfview"), &t.c("omniplay")));
        assert!(is_link_to(&t.c("nfplay"), &t.c("omniplay/netflix")));
        assert!(is_link_to(&t.d("nfplay"), &t.d("omniplay")));
        // REQ-CLI-055 (6): an older binary reads the moved fake files through the old paths.
        assert_eq!(std::fs::read_to_string(t.c("nfplay/cookies.json")).unwrap(), "fake-cookies");
        assert_eq!(std::fs::read_to_string(t.d("nfplay/cdm/cert.bin")).unwrap(), "fake-cert");
        assert_eq!(std::fs::read_to_string(t.c("nfview/settings.json")).unwrap(), "fake-settings");
    }

    // No nfview config dir (the usual case): netflix still moves under a new omniplay config dir.
    #[test]
    fn migrate_without_nfview_config() {
        let t = Tmp::new("no-nfview");
        t.fake(&t.c("nfplay"), "cookies.json", "fake-cookies");
        t.fake(&t.d("nfplay/cdm"), "cert.bin", "fake-cert");
        let (p, log) = t.run();
        assert_eq!(p, new_paths(&t));
        assert_eq!(log, ["migrate netflix ok", "migrate data ok"]);
        assert!(!exists_no_follow(&t.c("nfview")));
        assert_eq!(std::fs::read_to_string(t.c("nfplay/cookies.json")).unwrap(), "fake-cookies");
    }

    // REQ-CLI-055 (2): the second run moves nothing and logs no new `ok`.
    #[test]
    fn migrate_second_run_is_quiet() {
        let t = Tmp::new("again");
        t.old_layout();
        t.run();
        let (p, log) = t.run();
        assert_eq!(p, new_paths(&t));
        assert!(log.is_empty(), "{log:?}");
        assert!(is_link_to(&t.c("nfplay"), &t.c("omniplay/netflix")));
    }

    // REQ-CLI-055 (3): both exist -> new path, 1 warning line per row, both sides unchanged.
    #[test]
    fn migrate_both_exist_uses_new() {
        let t = Tmp::new("both");
        t.fake(&t.c("nfplay"), "cookies.json", "old-cookies");
        t.fake(&t.c("omniplay/netflix"), "cookies.json", "new-cookies");
        t.fake(&t.d("nfplay"), "x", "old-data");
        t.fake(&t.d("omniplay"), "x", "new-data");
        let (p, log) = t.run();
        assert_eq!(p, new_paths(&t));
        assert_eq!(log.len(), 2, "{log:?}");
        assert!(log[0].starts_with("warning: migrate netflix skipped reason=both-exist"));
        assert!(log[1].starts_with("warning: migrate data skipped reason=both-exist"));
        assert!(is_real_dir(&t.c("nfplay")) && is_real_dir(&t.d("nfplay")));
        assert_eq!(std::fs::read_to_string(t.c("nfplay/cookies.json")).unwrap(), "old-cookies");
        assert_eq!(std::fs::read_to_string(t.c("omniplay/netflix/cookies.json")).unwrap(), "new-cookies");
        assert_eq!(std::fs::read_to_string(t.d("nfplay/x")).unwrap(), "old-data");
        assert_eq!(std::fs::read_to_string(t.d("omniplay/x")).unwrap(), "new-data");
    }

    // REQ-CLI-055 (4): read-only parent -> rename fails, 1 warning line, old path used and still a real dir.
    #[test]
    fn migrate_rename_failure_keeps_old() {
        let t = Tmp::new("ro");
        t.old_layout();
        for p in [&t.b.config_home, &t.b.data_home] {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o555)).unwrap();
        }
        let (p, log) = t.run();
        assert_eq!(p, Paths { config: t.c("nfview"), netflix: t.c("nfplay"), data: t.d("nfplay") });
        assert_eq!(log.len(), 3, "{log:?}");
        assert!(log[0].starts_with("warning: migrate config skipped reason=rename-failed:"), "{log:?}");
        assert!(log[1].starts_with("warning: migrate netflix skipped reason=config-not-moved"), "{log:?}");
        assert!(log[2].starts_with("warning: migrate data skipped reason=rename-failed:"), "{log:?}");
        assert!(log.iter().all(|l| !l.contains(&*t.home.to_string_lossy())), "no paths in log");
        for d in [t.c("nfview"), t.c("nfplay"), t.d("nfplay")] {
            assert!(is_real_dir(&d));
        }
        assert!(!exists_no_follow(&t.c("omniplay")) && !exists_no_follow(&t.d("omniplay")));
        assert_eq!(std::fs::read_to_string(t.c("nfplay/cookies.json")).unwrap(), "fake-cookies");
    }

    // Rename failure for netflix alone (no nfview dir, config home read-only).
    #[test]
    fn migrate_netflix_rename_failure_keeps_old() {
        let t = Tmp::new("ro-netflix");
        t.fake(&t.c("nfplay"), "cookies.json", "fake-cookies");
        std::fs::set_permissions(&t.b.config_home, std::fs::Permissions::from_mode(0o555)).unwrap();
        let (p, log) = t.run();
        assert_eq!(p.netflix, t.c("nfplay"));
        assert_eq!(log.len(), 1, "{log:?}");
        assert!(log[0].starts_with("warning: migrate netflix skipped reason=rename-failed:"), "{log:?}");
        assert!(is_real_dir(&t.c("nfplay")));
    }

    // Fresh install: nothing to move, new paths, no log.
    #[test]
    fn migrate_fresh_install() {
        let t = Tmp::new("fresh");
        let (p, log) = t.run();
        assert_eq!(p, new_paths(&t));
        assert!(log.is_empty());
        assert!(!exists_no_follow(&t.c("omniplay")), "migrate itself creates nothing");
    }

    // REQ-CLI-060: nfpoc lookup, 3 cases, never moves or links.
    #[test]
    fn migrate_lookup_only_new() {
        let t = Tmp::new("lk-new");
        t.fake(&t.c("omniplay/netflix"), "cookies.json", "n");
        t.fake(&t.d("omniplay"), "x", "n");
        assert_eq!(lookup(&t.b), new_paths(&t));
    }

    #[test]
    fn migrate_lookup_only_old() {
        let t = Tmp::new("lk-old");
        t.old_layout();
        let p = lookup(&t.b);
        assert_eq!(p, Paths { config: t.c("nfview"), netflix: t.c("nfplay"), data: t.d("nfplay") });
        for d in [t.c("nfview"), t.c("nfplay"), t.d("nfplay")] {
            assert!(is_real_dir(&d), "old path must stay a real directory");
        }
        assert!(!exists_no_follow(&t.c("omniplay")) && !exists_no_follow(&t.d("omniplay")));
    }

    #[test]
    fn migrate_lookup_none() {
        let t = Tmp::new("lk-none");
        assert_eq!(lookup(&t.b), new_paths(&t));
        assert!(!exists_no_follow(&t.c("omniplay")) && !exists_no_follow(&t.d("omniplay")));
    }
}
