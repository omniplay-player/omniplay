//! Vulkan driver selection before any thread starts (TD-PSS-VULKAN, lead decision 70).
//!
//! wgpu enumerates every Vulkan driver the loader finds and also starts the GL backend. On a
//! machine with 2 GPUs this maps the driver of the GPU that does not show the picture (NVIDIA:
//! about 79 MiB PSS) and GL (about 16 MiB), `docs/perf/memory.md` sections 5 and 6.2.
//!
//! [`init`] limits the Vulkan loader to the driver of the GPU that shows the picture
//! (`boot_vga`) with `VK_LOADER_DRIVERS_SELECT`, checks that Vulkan then has an adapter, and
//! records the result. The UI uses [`backends`]: Vulkan only, or GL when Vulkan has no adapter.
//!
//! - The user set `VK_ICD_FILENAMES`, `VK_DRIVER_FILES` or `VK_LOADER_DRIVERS_SELECT`: no change.
//! - No `boot_vga` GPU, or no driver name for its vendor: all drivers.
//! - The selected driver gives no adapter: the selection is removed, all drivers.

use eframe::egui_wgpu::wgpu;
use std::path::Path;
use std::sync::OnceLock;

/// The loader variable this module sets.
const SELECT: &str = "VK_LOADER_DRIVERS_SELECT";
/// Variables that, when set by the user, stop this module from changing anything.
const USER_VARS: [&str; 3] = ["VK_ICD_FILENAMES", "VK_DRIVER_FILES", SELECT];

/// Result of [`init`]: Vulkan has an adapter (`Some(true)`), has none (`Some(false)`),
/// or `init` did not run (`None`).
static VULKAN_OK: OnceLock<bool> = OnceLock::new();

/// What [`choose`] decided.
#[derive(Debug, PartialEq, Eq)]
pub struct Choice {
    /// Driver name for the log: a manifest name such as `radeon`, `all`, or `user`.
    pub drivers: String,
    /// Reason for the log, one word.
    pub reason: String,
    /// The Vulkan loader gives at least 1 adapter with the final setting.
    pub vulkan: bool,
}

/// Vulkan driver manifest name (`<name>_icd.json`) of a PCI vendor id from sysfs (`0x1002`).
pub fn driver_of(vendor: &str) -> Option<&'static str> {
    match vendor.trim().to_ascii_lowercase().as_str() {
        "0x1002" => Some("radeon"),
        "0x8086" => Some("intel"),
        "0x10de" => Some("nvidia"),
        _ => None,
    }
}

/// PCI vendor id of the GPU that shows the picture: `<drm>/card<N>/device/boot_vga` is `1`.
/// `drm` is `/sys/class/drm` (a temporary directory in the tests). Connector entries such as
/// `card1-DP-1` are skipped. With more than 1 such card, the lowest card number wins.
pub fn boot_vga_vendor(drm: &Path) -> Option<String> {
    let mut cards: Vec<(u32, std::path::PathBuf)> = std::fs::read_dir(drm)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let n = name.strip_prefix("card")?.parse::<u32>().ok()?;
            Some((n, e.path().join("device")))
        })
        .collect();
    cards.sort();
    cards.into_iter().find_map(|(_, dev)| {
        let boot = std::fs::read_to_string(dev.join("boot_vga")).ok()?;
        (boot.trim() == "1").then(|| std::fs::read_to_string(dev.join("vendor")).ok())?
    })
}

/// Decide the driver selection. No access to the process: `user_set` tells whether a variable
/// in [`USER_VARS`] is set, `set` sets (`Some(pattern)`) or removes (`None`)
/// `VK_LOADER_DRIVERS_SELECT`, and `probe` tells whether Vulkan has an adapter now.
pub fn choose(
    user_set: &dyn Fn(&str) -> bool,
    drm: &Path,
    set: &mut dyn FnMut(Option<&str>),
    probe: &mut dyn FnMut() -> bool,
) -> Choice {
    let done = |drivers: &str, reason: &str, vulkan| Choice { drivers: drivers.into(), reason: reason.into(), vulkan };
    if let Some(var) = USER_VARS.iter().find(|v| user_set(v)) {
        return done("user", &format!("user-set-{var}"), probe());
    }
    let reason = match boot_vga_vendor(drm) {
        None => "no-boot-vga".to_string(),
        Some(vendor) => match driver_of(&vendor) {
            None => format!("unknown-vendor-{}", vendor.trim()),
            Some(name) => {
                set(Some(&format!("*{name}*")));
                if probe() {
                    return done(name, &format!("boot-vga-{}", vendor.trim()), true);
                }
                set(None);
                format!("no-adapter-{name}")
            }
        },
    };
    done("all", &reason, probe())
}

/// True when a Vulkan instance limited to the Vulkan backend lists at least 1 adapter.
/// Loads only the drivers the loader selects; they are unloaded with the instance.
fn vulkan_probe() -> bool {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::VULKAN;
    let instance = wgpu::Instance::new(desc);
    let mut fut = std::pin::pin!(instance.enumerate_adapters(wgpu::Backends::VULKAN));
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    // Native wgpu finishes the enumeration in the first poll; the loop only guards against Pending.
    loop {
        if let std::task::Poll::Ready(list) = fut.as_mut().poll(&mut cx) {
            return !list.is_empty();
        }
        std::thread::yield_now();
    }
}

/// Select the Vulkan driver of the display GPU and log 1 line `gpu drivers=<name|all|user> reason=<why>`.
///
/// Call once at the start of `main`, before any thread starts: it changes the process
/// environment, and `std::env::set_var` is only sound while no other thread reads the
/// environment (the Vulkan loader reads it in `vkCreateInstance`).
pub fn init() {
    let mut set = |v: Option<&str>| {
        // SAFETY: `init` runs at the start of `main`, before any other thread exists, so no
        // thread reads or writes the environment at the same time. The second call (`None`,
        // after a probe found no adapter) also relies on this: the probe loads Vulkan drivers,
        // and the current drivers (RADV, NVIDIA) start no thread while the instance is created
        // and its adapters are listed; the instance is dropped before this call.
        unsafe {
            match v {
                Some(p) => std::env::set_var(SELECT, p),
                None => std::env::remove_var(SELECT),
            }
        }
    };
    let user_set = |v: &str| std::env::var_os(v).is_some();
    let c = choose(&user_set, Path::new("/sys/class/drm"), &mut set, &mut vulkan_probe);
    let _ = VULKAN_OK.set(c.vulkan);
    eprintln!("gpu drivers={} reason={} vulkan={}", c.drivers, c.reason, c.vulkan);
}

/// wgpu backends for the window: `WGPU_BACKEND` when set; otherwise Vulkan when [`init`] found
/// a Vulkan adapter, GL when it found none, and the wgpu default (Vulkan and GL) without `init`.
pub fn backends() -> wgpu::Backends {
    wgpu::Backends::from_env().unwrap_or(match VULKAN_OK.get() {
        Some(true) => wgpu::Backends::VULKAN,
        Some(false) => wgpu::Backends::GL,
        None => wgpu::Backends::PRIMARY | wgpu::Backends::GL,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::path::PathBuf;

    /// Temporary sysfs `drm` directory: `cards` is (name, boot_vga, vendor); `None` leaves the file out.
    fn drm(tag: &str, cards: &[(&str, Option<&str>, Option<&str>)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gpu_select-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (name, boot, vendor) in cards {
            let dev = dir.join(name).join("device");
            std::fs::create_dir_all(&dev).unwrap();
            if let Some(b) = boot {
                std::fs::write(dev.join("boot_vga"), format!("{b}\n")).unwrap();
            }
            if let Some(v) = vendor {
                std::fs::write(dev.join("vendor"), format!("{v}\n")).unwrap();
            }
        }
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Run `choose` with a fake environment; `probes` are the answers of the probe in order.
    fn run(user: &[&str], dir: &Path, probes: &[bool]) -> (Choice, Vec<Option<String>>, usize) {
        let sets = RefCell::new(Vec::new());
        let mut answers = probes.iter().copied();
        let mut n = 0;
        let c = choose(
            &|v| user.contains(&v),
            dir,
            &mut |v| sets.borrow_mut().push(v.map(String::from)),
            &mut || {
                n += 1;
                answers.next().expect("unexpected probe")
            },
        );
        (c, sets.into_inner(), n)
    }

    fn laptop(tag: &str) -> PathBuf {
        drm(
            tag,
            &[
                ("card1", Some("0"), Some("0x10de")),
                ("card1-DP-1", None, None),
                ("card2", Some("1"), Some("0x1002")),
                ("card2-eDP-1", None, None),
                ("renderD128", None, None),
            ],
        )
    }

    #[test]
    fn selects_the_boot_vga_driver() {
        let dir = laptop("ok");
        let (c, sets, n) = run(&[], &dir, &[true]);
        assert_eq!(c, Choice { drivers: "radeon".into(), reason: "boot-vga-0x1002".into(), vulkan: true });
        assert_eq!(sets, vec![Some("*radeon*".to_string())]);
        assert_eq!(n, 1);
    }

    #[test]
    fn user_setting_is_kept() {
        let dir = laptop("user");
        for var in USER_VARS {
            let (c, sets, _) = run(&[var], &dir, &[true]);
            assert_eq!(c.drivers, "user");
            assert_eq!(c.reason, format!("user-set-{var}"));
            assert!(sets.is_empty(), "{var}: the environment must not change");
        }
        // A user value that gives no adapter is kept too; the UI then uses GL.
        let (c, sets, _) = run(&[SELECT], &dir, &[false]);
        assert!(!c.vulkan);
        assert!(sets.is_empty());
    }

    #[test]
    fn no_boot_vga_loads_all() {
        let dir = drm("noboot", &[("card0", None, Some("0x1002")), ("card1", Some("0"), Some("0x10de"))]);
        let (c, sets, _) = run(&[], &dir, &[true]);
        assert_eq!(c, Choice { drivers: "all".into(), reason: "no-boot-vga".into(), vulkan: true });
        assert!(sets.is_empty());
        let missing = std::env::temp_dir().join("gpu_select-no-such-dir");
        assert_eq!(run(&[], &missing, &[true]).0.reason, "no-boot-vga");
    }

    #[test]
    fn unknown_vendor_loads_all() {
        let dir = drm("vendor", &[("card0", Some("1"), Some("0x1af4"))]);
        let (c, sets, _) = run(&[], &dir, &[true]);
        assert_eq!(c, Choice { drivers: "all".into(), reason: "unknown-vendor-0x1af4".into(), vulkan: true });
        assert!(sets.is_empty());
    }

    #[test]
    fn no_adapter_removes_the_selection() {
        let dir = laptop("noadapter");
        let (c, sets, n) = run(&[], &dir, &[false, true]);
        assert_eq!(c, Choice { drivers: "all".into(), reason: "no-adapter-radeon".into(), vulkan: true });
        assert_eq!(sets, vec![Some("*radeon*".to_string()), None]);
        assert_eq!(n, 2);
        // No Vulkan adapter at all: the UI uses GL.
        assert!(!run(&[], &dir, &[false, false]).0.vulkan);
    }

    #[test]
    fn vendor_names() {
        assert_eq!(driver_of("0x1002\n"), Some("radeon"));
        assert_eq!(driver_of("0x8086"), Some("intel"));
        assert_eq!(driver_of("0x10DE"), Some("nvidia"));
        assert_eq!(driver_of("0x1af4"), None);
    }
}
