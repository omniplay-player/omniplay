//! Windows (X1-windows-build, REQ-XPL-030). Every function reads the environment only through a
//! parameter, so this file builds on Linux too and its unit tests run there.
//! - config: `%APPDATA%` (roaming), else `%USERPROFILE%\AppData\Roaming`.
//! - data and cache: `%LOCALAPPDATA%`, else `%USERPROFILE%\AppData\Local`. Data (`cdm/`) and
//!   the caches (`catalog/`, `posters/`) have different names under `omniplay/`.
//! - An empty variable counts as not set. No `.config`, `.local` or `.cache` directory.
//! - Neither variable nor `%USERPROFILE%`: panic with the names (no relative path), as Linux
//!   without `HOME`.
//! - CJK font: from `%WINDIR%\Fonts` (`cjk_font`); no fontconfig on Windows.
//!   Characters it does not have: `fallback_fonts` (X1-WIN-UI-FAKE).
//! - Output of the exe (GUI subsystem, DEF-WIN-CONSOLE): `console`, else the file `log_file`.
//! - Path B (X1-windows-mfprobe, REQ-XPL-031): `mfdash` (portable: test content, MPD, log lines)
//!   and `mfplay` (Windows only: Media Engine, MSE, EME, DirectComposition).
//! - `browse --fake` playback (X1-WIN-PLAY-TEST): `mfbrowse` plays the test content with
//!   `mfplay` in a window of its own.
//! - UI layer of that window (X1-windows-ui, REQ-XPL-035): `mfmedia` (portable: the engine as
//!   the playback screen sees it, window messages, fake tracks) and `mfoverlay`.
//! - Netflix probe (X1-WIN-T3P-PROBE, REQ-XPL-033): `nfprobe` (portable) and `mfnetflix`.
//! - Netflix playback of `browse` (X1-windows-play, REQ-XPL-034): `nfsession` (portable: what
//!   a playback holds and how it ends) and `mfcontent` (Windows only).

use super::Env;

#[cfg(windows)]
pub mod console {
    //! The exe has the GUI subsystem, so Windows gives it no console (DEF-WIN-CONSOLE).
    use std::ffi::c_void;
    use std::fs::{File, OpenOptions};
    use std::os::windows::io::IntoRawHandle;

    type Handle = *mut c_void;
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const STD_ERROR_HANDLE: u32 = -12i32 as u32;
    const FILE_TYPE_UNKNOWN: u32 = 0;

    // Declared here: the `windows` features of Cargo.toml do not have these.
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
        fn GetStdHandle(which: u32) -> Handle;
        fn SetStdHandle(which: u32, handle: Handle) -> i32;
        fn GetFileType(handle: Handle) -> u32;
    }

    /// The handle of `which` when it goes somewhere (a pipe or file of the caller).
    fn usable(which: u32) -> Option<Handle> {
        // SAFETY: both only read; a bad handle value gives FILE_TYPE_UNKNOWN.
        let h = unsafe { GetStdHandle(which) };
        let ok = !h.is_null() && h as isize != -1 && unsafe { GetFileType(h) } != FILE_TYPE_UNKNOWN;
        ok.then_some(h)
    }

    /// `file` becomes the handle of `which` and stays open until the process ends.
    fn set(which: u32, file: std::io::Result<File>) {
        if let Ok(f) = file {
            // SAFETY: the handle is owned by nothing else and is never closed.
            unsafe { SetStdHandle(which, f.into_raw_handle()) };
        }
    }

    /// Call before the first output. stdout and stderr that the caller redirected stay. The
    /// others go to the console of the parent process. Without one (double click), stderr goes
    /// to [`super::log_file`], written new at each start.
    pub fn attach() {
        let redirected = [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE].map(|w| (w, usable(w)));
        // SAFETY: no pointer arguments; it fails when the parent has no console.
        let attached = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) } != 0;
        for (which, handle) in redirected {
            match handle {
                // `AttachConsole` may have replaced it.
                // SAFETY: the handle the process started with.
                Some(h) => unsafe {
                    SetStdHandle(which, h);
                },
                None if attached => set(which, OpenOptions::new().read(true).write(true).open("CONOUT$")),
                None if which == STD_ERROR_HANDLE => set(which, log()),
                None => {}
            }
        }
    }

    /// The empty log file. Append mode: a second omniplay empties it too, and then both write
    /// at its end, not over each other.
    fn log() -> std::io::Result<File> {
        // No panic without the variables: nothing could show it.
        let get = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
        if get("LOCALAPPDATA").or_else(|| get("USERPROFILE")).is_none() {
            return Err(std::io::ErrorKind::NotFound.into());
        }
        let path = super::log_file(&get);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, b"")?;
        OpenOptions::new().append(true).open(path)
    }
}

#[cfg(windows)]
pub mod mfbrowse;
#[cfg(windows)]
pub mod mfcontent;
pub mod mfdash;
pub mod mfmedia;
#[cfg(windows)]
pub mod mfnetflix;
#[cfg(windows)]
pub mod mfoverlay;
#[cfg(windows)]
pub mod mfplay;
pub mod nfprobe;
pub mod nfsession;
pub mod selfupdate;
use std::path::{Path, PathBuf};

fn var(get: Env, k: &str) -> Option<PathBuf> {
    get(k).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn profile(get: Env, k: &str, sub: &str) -> PathBuf {
    var(get, "USERPROFILE")
        .unwrap_or_else(|| panic!("{k} and USERPROFILE are not set"))
        .join("AppData")
        .join(sub)
}

pub fn config_home(get: Env) -> PathBuf {
    var(get, "APPDATA").unwrap_or_else(|| profile(get, "APPDATA", "Roaming"))
}

pub fn data_home(get: Env) -> PathBuf {
    var(get, "LOCALAPPDATA").unwrap_or_else(|| profile(get, "LOCALAPPDATA", "Local"))
}

pub fn cache_home(get: Env) -> PathBuf {
    data_home(get)
}

/// The log of a start without a console: `%LOCALAPPDATA%\omniplay\logs\omniplay.log`.
pub fn log_file(get: Env) -> PathBuf {
    data_home(get).join("omniplay").join("logs").join("omniplay.log")
}

/// The one error line for content that needs the Widevine CDM (REQ-XPL-030, decision 54).
pub const NO_CDM: &str = "error: 此平台沒有 Widevine CDM 的播放路徑，不能播放這個內容（REQ-XPL-030）";

/// The message of the playback error screen in `browse` (UX-WIN-CDM-ERROR, REQ-XPL-030 (7a)):
/// the program does not end, `Esc` goes back to the screen before the play.
pub const NO_CDM_SCREEN: &str = "此平台不能播放這個內容：Windows 版沒有 Widevine CDM 的播放路徑。按 Esc 返回。";

/// The error of `cdm::Cdm::load` in a build without the CDM path (Windows). `browse` shows
/// [`NO_CDM_SCREEN`] and goes on; the other commands end with [`no_cdm`] (`cdm::load_or_exit`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoCdm;

impl std::fmt::Display for NoCdm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(NO_CDM.trim_start_matches("error: "))
    }
}

impl std::error::Error for NoCdm {}

/// Whether `e` is [`NoCdm`] (also with context added).
pub fn is_no_cdm(e: &anyhow::Error) -> bool {
    e.chain().any(|c| c.is::<NoCdm>())
}

/// Content needs the CDM, in a command other than `browse`: print [`NO_CDM`] and exit 1.
/// No libav fallback (decision 54).
pub fn no_cdm() -> ! {
    eprintln!("{NO_CDM}");
    std::process::exit(1)
}

/// The line for a command the Windows build does not run.
pub const NOT_SUPPORTED: &str = "此平台不支援";

/// Command gate of the Windows build (REQ-XPL-025): the other commands
/// send requests to the services with the Linux client identity, which would claim another
/// operating system. `args`: the arguments main dispatches, after `subs_twterms::init` took
/// its options. Only the command name counts here:
/// - run: `--version`, the help, `browse`, options only (`browse` with them), no command
///   (`browse`), `test-*` except `test-poster` (it downloads any URL, not needed on Windows),
///   `mfprobe` (the Microsoft PlayReady test server, REQ-XPL-031; `--netflix` asks Netflix as
///   Edge on Windows, REQ-XPL-033).
/// - `browse` with the real account says Edge on Windows (`msl::Client::windows_edge`) and
///   has Netflix only.
/// - `login netflix` and `login --help` run (X1-WIN-LOGIN). `login disney [--cdp <addr>]`
///   runs and only says that it is not supported. Other `login` forms do not run.
pub fn supported(args: &[String]) -> bool {
    match args.first().map(String::as_str) {
        None | Some("--version" | "--help" | "-h" | "help" | "browse" | "mfprobe") => true,
        Some("test-poster") => false,
        // `login netflix` and the help (X1-WIN-LOGIN): the cookie goes in a hidden prompt; the
        // check asks as Edge on Windows. `login disney [--cdp <addr>]` runs only to say that
        // Disney+ is not supported (`disney_login_browser::login`, DEF-DSN-WIN-ENTRY).
        Some("login") => match args.get(1..) {
            Some([s]) => matches!(s.as_str(), "netflix" | "disney" | "--help" | "-h"),
            Some([s, o, _]) => s == "disney" && o == "--cdp",
            _ => false,
        },
        Some(c) => c.starts_with("test-") || c.starts_with('-'),
    }
}

/// CJK font files in `%WINDIR%\Fonts`, in order: regular file, its face index, bold file.
/// Face index 0 of `msjh.ttc` is 微軟正黑體 (1: its UI variant); index 1 of `mingliu.ttc` is
/// 新細明體 (PMingLiU, proportional; 0 is the fixed-width 細明體); index 0 of `msyh.ttc` is
/// 微軟雅黑. `msjhbd.ttc` and `msyhbd.ttc` are only the bold faces. `mingliu.ttc` has no bold.
const CJK_FONTS: [(&str, u32, Option<&str>); 3] =
    [("msjh.ttc", 0, Some("msjhbd.ttc")), ("mingliu.ttc", 1, None), ("msyh.ttc", 0, Some("msyhbd.ttc"))];

/// Fonts for what [`CJK_FONTS`] lack and the Linux font (Noto Sans CJK) has: Hangul
/// (`malgun.ttf`) and symbols such as `♪ ✓` (`seguisym.ttf`). Regular faces only.
const FALLBACK_FONTS: [&str; 2] = ["malgun.ttf", "seguisym.ttf"];

/// The files of [`FALLBACK_FONTS`] in `dir` that are TrueType files, in order. A missing or
/// other file is left out, so the font parser does not fail on it.
pub fn fallback_fonts(dir: &Path) -> Vec<PathBuf> {
    let truetype = |p: &PathBuf| {
        let mut h = [0u8; 4];
        let read = std::fs::File::open(p).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut h));
        read.is_ok() && h == [0, 1, 0, 0]
    };
    FALLBACK_FONTS.iter().map(|f| dir.join(f)).filter(truetype).collect()
}

/// The system font directory: `%WINDIR%\Fonts`, else `%SystemRoot%\Fonts`, else
/// `C:\Windows\Fonts`.
pub fn fonts_dir(get: Env) -> PathBuf {
    var(get, "WINDIR").or_else(|| var(get, "SystemRoot")).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("Fonts")
}

/// The CJK face in `dir` (file and face index): the first regular file of [`CJK_FONTS`] that
/// has that face. `bold`: the bold file of that same font (index 0), `None` when it has none or
/// the file is missing.
pub fn cjk_font(dir: &Path, bold: bool) -> Option<(PathBuf, u32)> {
    let (file, index, bold_file) = CJK_FONTS.iter().find(|(f, i, _)| has_face(&dir.join(f), *i))?;
    if !bold {
        return Some((dir.join(file), *index));
    }
    let b = dir.join((*bold_file)?);
    has_face(&b, 0).then_some((b, 0))
}

/// The file is a font collection (`ttcf` header) with more than `index` faces, so the font
/// parser does not fail on the face index. Only the 12-byte header is read.
fn has_face(path: &Path, index: u32) -> bool {
    let mut h = [0u8; 12];
    let read = std::fs::File::open(path).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut h));
    read.is_ok() && &h[..4] == b"ttcf" && u32::from_be_bytes([h[8], h[9], h[10], h[11]]) > index
}

/// The monitors with their work area (`rcWork`, without the task bar) for the window state
/// check (REQ-UX-098). The primary one has `MONITORINFOF_PRIMARY`. The values are in pixels of
/// the monitor: at a scale above 100 % they are larger than logical pixels, so the check shows
/// a window less often as off screen, never more often.
#[cfg(windows)]
pub fn monitors() -> Vec<crate::window_state::Monitor> {
    use crate::window_state::{Monitor, Rect};
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
    use windows::core::BOOL;

    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the address of the Vec of `monitors`, alive during the call.
        let out = unsafe { &mut *(data.0 as *mut Vec<Monitor>) };
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        // SAFETY: `mi` has its size set.
        if unsafe { GetMonitorInfoW(m, &mut mi) }.as_bool() {
            let w = mi.rcWork;
            out.push(Monitor { work: Rect { x: w.left, y: w.top, w: w.right - w.left, h: w.bottom - w.top }, primary: mi.dwFlags & 1 != 0 });
        }
        true.into()
    }

    let mut out: Vec<Monitor> = Vec::new();
    // SAFETY: the callback runs inside this call only.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut out as *mut Vec<Monitor> as isize)) };
    out
}

/// The maximize button of the app's own title bar (UX-CSD-TITLEBAR, REQ-UX-100): Windows 11
/// shows the snap layouts when the hit test of the window says `HTMAXBUTTON` under the mouse.
/// Windows sends the mouse there as messages of the frame, which winit does not pass on, so the
/// hover and the click of this one button are handled here. The rest of the top bar needs
/// nothing: `StartDrag` of egui is a press on `HTCAPTION`.
#[cfg(windows)]
pub mod snap {
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
    use std::sync::{Mutex, OnceLock};

    use eframe::egui;
    use eframe::egui_wgpu::wgpu::rwh::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::Graphics::Gdi::ScreenToClient;
    use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent};
    use windows::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, DefWindowProcW, GWLP_WNDPROC, HTMAXBUTTON, IsZoomed, PostMessageW, SC_MAXIMIZE, SC_RESTORE, SetWindowLongPtrW, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP,
        WM_NCMOUSEMOVE, WM_SYSCOMMAND, WNDPROC,
    };

    const WM_NCMOUSELEAVE: u32 = 0x02A2;

    /// The window procedure of winit.
    static OLD: AtomicIsize = AtomicIsize::new(0);
    /// The button in pixels of the client area: left, top, right, bottom. None: not shown.
    static BUTTON: Mutex<Option<[i32; 4]>> = Mutex::new(None);
    static HOVER: AtomicBool = AtomicBool::new(false);
    static PRESSED: AtomicBool = AtomicBool::new(false);
    static CTX: OnceLock<egui::Context> = OnceLock::new();

    /// Put the hit test in front of the window procedure of `window`. Once per process.
    pub fn install(window: &impl HasWindowHandle, ctx: &egui::Context) {
        let Ok(RawWindowHandle::Win32(h)) = window.window_handle().map(|h| h.as_raw()) else { return };
        if CTX.set(ctx.clone()).is_err() {
            return;
        }
        // SAFETY: a window of this process and thread; `proc` passes every other message to the
        // procedure it replaces.
        let old = unsafe { SetWindowLongPtrW(HWND(h.hwnd.get() as *mut _), GWLP_WNDPROC, proc as *const () as isize) };
        OLD.store(old, Relaxed);
    }

    /// Where the button is now. True: the mouse is on it.
    pub fn set(button: Option<[i32; 4]>) -> bool {
        *BUTTON.lock().unwrap_or_else(|e| e.into_inner()) = button;
        button.is_some() && HOVER.load(Relaxed)
    }

    fn hover(on: bool) {
        if !on {
            PRESSED.store(false, Relaxed);
        }
        if HOVER.swap(on, Relaxed) != on
            && let Some(c) = CTX.get()
        {
            c.request_repaint();
        }
    }

    /// The screen position in `lp` is on the button.
    fn on_button(hwnd: HWND, lp: LPARAM) -> bool {
        let Some([l, t, r, b]) = *BUTTON.lock().unwrap_or_else(|e| e.into_inner()) else { return false };
        let mut p = POINT { x: i32::from(lp.0 as i16), y: i32::from((lp.0 >> 16) as i16) };
        // SAFETY: `p` is alive during the call.
        unsafe { ScreenToClient(hwnd, &mut p) }.as_bool() && (l..r).contains(&p.x) && (t..b).contains(&p.y)
    }

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        let max = wp.0 == HTMAXBUTTON as usize;
        match msg {
            WM_NCHITTEST if on_button(hwnd, lp) => return LRESULT(HTMAXBUTTON as isize),
            WM_NCMOUSEMOVE => {
                hover(max);
                if max {
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: hwnd, dwHoverTime: 0 };
                    // SAFETY: `t` has its size set.
                    let _ = unsafe { TrackMouseEvent(&mut t) };
                }
            }
            WM_NCMOUSELEAVE => hover(false),
            // Not to `DefWindowProcW`: it draws the old button of the system.
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if max => {
                PRESSED.store(true, Relaxed);
                return LRESULT(0);
            }
            WM_NCLBUTTONUP if max => {
                if PRESSED.swap(false, Relaxed) {
                    // SAFETY: messages to this window.
                    unsafe {
                        let c = if IsZoomed(hwnd).as_bool() { SC_RESTORE } else { SC_MAXIMIZE };
                        let _ = PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(c as usize), LPARAM(0));
                    }
                }
                return LRESULT(0);
            }
            _ => {}
        }
        // SAFETY: `OLD` is the procedure `SetWindowLongPtrW` gave back; 0 only during `install`.
        unsafe {
            match OLD.load(Relaxed) {
                0 => DefWindowProcW(hwnd, msg, wp, lp),
                old => CallWindowProcW(std::mem::transmute::<isize, WNDPROC>(old), hwnd, msg, wp, lp),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::path::Component;

    #[test]
    fn fallback_fonts_truetype_only() {
        let d = std::env::temp_dir().join(format!("omniplay-fallbackfonts-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert!(fallback_fonts(&d).is_empty(), "no files");
        std::fs::write(d.join("seguisym.ttf"), [0, 1, 0, 0, 0]).unwrap();
        std::fs::write(d.join("malgun.ttf"), b"not a font").unwrap();
        assert_eq!(fallback_fonts(&d), [d.join("seguisym.ttf")]);
        std::fs::write(d.join("malgun.ttf"), [0, 1, 0, 0]).unwrap();
        assert_eq!(fallback_fonts(&d), [d.join("malgun.ttf"), d.join("seguisym.ttf")]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// UX-WIN-CDM-ERROR: the error type, its text and the screen text.
    #[test]
    fn no_cdm_error() {
        let e = anyhow::Error::new(NoCdm);
        assert!(is_no_cdm(&e));
        assert!(is_no_cdm(&e.context("play")), "found under a context");
        assert!(!is_no_cdm(&anyhow::anyhow!("{NO_CDM}")), "the text alone is not the error");
        assert_eq!(format!("error: {NoCdm}"), NO_CDM, "the same text as the 1 error line");
        assert!(NO_CDM_SCREEN.contains("此平台不能播放這個內容"));
        assert!(NO_CDM_SCREEN.contains("Esc"));
    }

    fn env(vars: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> {
        move |k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| OsString::from(v))
    }

    const WIN: &[(&str, &str)] = &[
        ("APPDATA", r"C:\Users\u\AppData\Roaming"),
        ("LOCALAPPDATA", r"C:\Users\u\AppData\Local"),
        ("USERPROFILE", r"C:\Users\u"),
        // Set by some Windows shells (Git Bash, MSYS2); never used here.
        ("HOME", "/home/u"),
    ];

    fn no_unix_dirs(p: &std::path::Path) {
        for c in p.components() {
            if let Component::Normal(n) = c {
                assert!(![".config", ".local", ".cache"].contains(&n.to_str().unwrap()), "{}", p.display());
            }
        }
        // On Linux the backslash is no separator: check the text too.
        for bad in [".config", ".local", ".cache", "/home/u"] {
            assert!(!p.to_string_lossy().contains(bad), "{}", p.display());
        }
    }

    #[test]
    fn dirs_appdata_localappdata() {
        let e = env(WIN);
        assert_eq!(config_home(&e), PathBuf::from(r"C:\Users\u\AppData\Roaming"));
        assert_eq!(data_home(&e), PathBuf::from(r"C:\Users\u\AppData\Local"));
        assert_eq!(cache_home(&e), PathBuf::from(r"C:\Users\u\AppData\Local"));
        for p in [config_home(&e), data_home(&e), cache_home(&e)] {
            no_unix_dirs(&p.join("omniplay"));
        }
    }

    #[test]
    fn log_file_under_localappdata() {
        let p = log_file(&env(WIN));
        assert_eq!(p, PathBuf::from(r"C:\Users\u\AppData\Local").join("omniplay").join("logs").join("omniplay.log"));
        no_unix_dirs(&p);
    }

    #[test]
    fn dirs_profile_fallback() {
        let e = env(&[("APPDATA", ""), ("USERPROFILE", r"C:\Users\u"), ("HOME", "/home/u")]);
        assert_eq!(config_home(&e), PathBuf::from(r"C:\Users\u").join("AppData").join("Roaming"));
        assert_eq!(data_home(&e), PathBuf::from(r"C:\Users\u").join("AppData").join("Local"));
        no_unix_dirs(&config_home(&e));
        no_unix_dirs(&data_home(&e));
    }

    #[test]
    #[should_panic(expected = "APPDATA and USERPROFILE are not set")]
    fn dirs_no_profile_panics() {
        config_home(&env(&[("APPDATA", ""), ("HOME", "/home/u")]));
    }

    #[test]
    #[should_panic(expected = "LOCALAPPDATA and USERPROFILE are not set")]
    fn dirs_no_profile_panics_data() {
        data_home(&env(&[("HOME", "/home/u")]));
    }

    #[test]
    fn dirs_state_paths_under_appdata() {
        // The same joins as `migrate` and `userenv`: settings and services under %APPDATA%,
        // CDM data and caches under %LOCALAPPDATA%.
        let e = env(WIN);
        let b = crate::migrate::Bases { config_home: config_home(&e), data_home: data_home(&e) };
        let p = crate::migrate::lookup(&b);
        assert!(p.config.join("settings.json").starts_with(r"C:\Users\u\AppData\Roaming"));
        assert!(p.netflix.starts_with(r"C:\Users\u\AppData\Roaming"));
        assert!(p.data.join("cdm").starts_with(r"C:\Users\u\AppData\Local"));
        for d in [p.config, p.netflix, p.data, cache_home(&e).join("omniplay/posters")] {
            no_unix_dirs(&d);
        }
    }

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn supported_commands() {
        for a in [
            &["--version"][..],
            &["--help"],
            &["-h"],
            &["help"],
            &["browse", "--fake", r"tests\fixtures\browse"],
            &["--fake", r"tests\fixtures\browse"],
            // With the real account: Netflix only, as Edge on Windows.
            &["browse"],
            &[],
            &["test-play", "20"],
            &["test-hls", "cenc"],
            &["mfprobe"],
            &["mfprobe", "60", "--sl", "3000"],
            &["login", "netflix"],
            &["login", "--help"],
            &["login", "-h"],
            // They only say "not supported" (DEF-DSN-WIN-ENTRY).
            &["login", "disney"],
            &["login", "disney", "--cdp", "127.0.0.1:1"],
        ] {
            assert!(supported(&args(a)), "{a:?}");
        }
    }

    /// A temporary font directory with `files`: each one only a collection header with
    /// `faces` faces (only the header is read).
    fn fonts(name: &str, files: &[&str], faces: u32) -> PathBuf {
        let d = std::env::temp_dir().join(format!("omniplay-winfonts-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for f in files {
            let mut h = b"ttcf\0\x01\0\0".to_vec();
            h.extend(faces.to_be_bytes());
            std::fs::write(d.join(f), h).unwrap();
        }
        d
    }

    #[test]
    fn cjk_font_order_and_index() {
        let all = ["msjh.ttc", "msjhbd.ttc", "mingliu.ttc", "msyh.ttc", "msyhbd.ttc"];
        // Name, files, expected regular face (file, index), expected bold file.
        type Case<'a> = (&'a str, &'a [&'a str], Option<(&'a str, u32)>, Option<&'a str>);
        let cases: [Case; 6] = [
            ("all", &all, Some(("msjh.ttc", 0)), Some("msjhbd.ttc")),
            ("jh-no-bold", &["msjh.ttc", "mingliu.ttc"], Some(("msjh.ttc", 0)), None),
            // The bold file alone is not a regular face.
            ("bold-only", &["msjhbd.ttc", "mingliu.ttc", "msyh.ttc"], Some(("mingliu.ttc", 1)), None),
            ("yahei", &["msyh.ttc", "msyhbd.ttc"], Some(("msyh.ttc", 0)), Some("msyhbd.ttc")),
            ("none", &["msjhbd.ttc", "arial.ttf"], None, None),
            ("empty", &[], None, None),
        ];
        for (name, files, regular, bold) in cases {
            let d = fonts(name, files, 3);
            assert_eq!(cjk_font(&d, false), regular.map(|(f, i)| (d.join(f), i)), "{name}");
            assert_eq!(cjk_font(&d, true), bold.map(|f| (d.join(f), 0)), "{name}");
            std::fs::remove_dir_all(&d).unwrap();
        }
    }

    #[test]
    fn cjk_font_needs_the_face() {
        // 1 face only: index 1 of mingliu.ttc is missing, so msyh.ttc (index 0) is used.
        let d = fonts("one-face", &["mingliu.ttc", "msyh.ttc"], 1);
        assert_eq!(cjk_font(&d, false), Some((d.join("msyh.ttc"), 0)));
        // Not a collection (empty or short file): not used.
        std::fs::write(d.join("msyh.ttc"), b"").unwrap();
        std::fs::write(d.join("msjh.ttc"), b"OTTO").unwrap();
        assert_eq!(cjk_font(&d, false), None);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn fonts_dir_from_windir() {
        assert_eq!(fonts_dir(&env(&[("WINDIR", r"D:\Win")])), PathBuf::from(r"D:\Win").join("Fonts"));
        assert_eq!(fonts_dir(&env(&[("WINDIR", ""), ("SystemRoot", r"E:\Win")])), PathBuf::from(r"E:\Win").join("Fonts"));
        assert_eq!(fonts_dir(&env(&[])), PathBuf::from(r"C:\Windows").join("Fonts"));
    }

    #[test]
    fn service_commands_not_supported() {
        for a in [
            &["login", "youtube"][..],
            &["login", "disney", "--from-browser"],
            &["login", "disney", "--cdp"],
            &["login", "youtube", "--cdp", "127.0.0.1:1"],
            &["login"],
            &["play", "80000000"],
            &["play", "--fake", "80000000"],
            &["catalog", "home"],
            &["disney-open"],
            &["test-poster", "https://example.com/a.jpg"],
        ] {
            assert!(!supported(&args(a)), "{a:?}");
        }
    }
}
