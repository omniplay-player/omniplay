//! Unix permission bits for private files and directories (0600, 0700, ...).
//! The caller passes the bits. Windows: these calls do nothing (PUB-REPO, build only).

use std::fs::{DirBuilder, File, OpenOptions};
use std::io;
use std::path::Path;

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};

/// `DirBuilder::mode(mode)`.
pub fn dir(b: &mut DirBuilder, mode: u32) -> &mut DirBuilder {
    #[cfg(unix)]
    b.mode(mode);
    #[cfg(not(unix))]
    let _ = mode;
    b
}

/// `OpenOptions::mode(mode)`.
pub fn open(o: &mut OpenOptions, mode: u32) -> &mut OpenOptions {
    #[cfg(unix)]
    o.mode(mode);
    #[cfg(not(unix))]
    let _ = mode;
    o
}

/// `std::fs::set_permissions(path, Permissions::from_mode(mode))`.
pub fn set(path: &Path, mode: u32) -> io::Result<()> {
    #[cfg(unix)]
    return std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
    #[cfg(not(unix))]
    {
        let _ = (path, mode);
        Ok(())
    }
}

/// `file.set_permissions(Permissions::from_mode(mode))`.
pub fn set_file(file: &File, mode: u32) -> io::Result<()> {
    #[cfg(unix)]
    return file.set_permissions(std::fs::Permissions::from_mode(mode));
    #[cfg(not(unix))]
    {
        let _ = (file, mode);
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};

    fn bits(p: &Path) -> u32 {
        std::fs::metadata(p).unwrap().permissions().mode() & 0o777
    }

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("fsperm-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Each helper gives the same bits as the direct std call it replaces.
    #[test]
    fn fsperm_same_bits_as_std() {
        let d = tmp("bits");
        for mode in [0o700, 0o755, 0o555] {
            let (a, b) = (d.join(format!("dir-std-{mode:o}")), d.join(format!("dir-fsp-{mode:o}")));
            DirBuilder::new().recursive(true).mode(mode).create(&a).unwrap();
            dir(DirBuilder::new().recursive(true), mode).create(&b).unwrap();
            assert_eq!(bits(&b), bits(&a), "dir {mode:o}");
        }
        for mode in [0o600, 0o644] {
            let (a, b) = (d.join(format!("f-std-{mode:o}")), d.join(format!("f-fsp-{mode:o}")));
            OpenOptions::new().write(true).create_new(true).mode(mode).open(&a).unwrap();
            let f = open(OpenOptions::new().write(true).create_new(true), mode).open(&b).unwrap();
            assert_eq!(bits(&b), bits(&a), "open {mode:o}");
            set_file(&f, 0o600).unwrap();
            assert_eq!(bits(&b), 0o600, "set_file");
            set(&b, 0o640).unwrap();
            assert_eq!(bits(&b), 0o640, "set");
        }
        let p = d.join("dir-set");
        std::fs::create_dir(&p).unwrap();
        set(&p, 0o700).unwrap();
        assert_eq!(bits(&p), 0o700);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
