//! Re-login screen and login file change check (M5, REQ-MSV-041, 042, 043).
//!
//! - The screen (`draw`) has a login prompt with the plain service name, the command to run in
//!   a terminal (`login_command`), and the buttons "重新檢查" (Enter) and "取消" (Esc). No text
//!   field: the user types the login data in the terminal only (docs/multiservice/plan.md 9).
//! - While the screen is open, `Watch` checks the modification time of the service's login data
//!   file every `CHECK_EVERY` (2 s) on its own thread. Only `metadata` is called: the file is
//!   never opened or read. A change wakes the UI; the browse window then reloads the login data
//!   (`Auth::reload`) and asks for the home page once (`browse::Job::Relogin`).
//! - Log lines name the service only (`service=<id>`), never the file path.

use crate::catalog::CatalogError;
use crate::service::ServiceId;
use crate::theme::relogin::{
    CANCEL_BUTTON_SIZE, CHECK_BUTTON_SIZE, FONT_BODY, FONT_BUTTON, FONT_COMMAND, FONT_STATUS, FONT_TITLE, LINE_GAP, OVERLAY_BG,
    PANEL_BG, PANEL_H, PANEL_MAX_W, PANEL_PAD_TOP, PANEL_PAD_X, PANEL_RADIUS, STEP_PITCH, TEXT_BODY, TEXT_STATUS,
};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Vec2};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

/// Time between two checks of the login data file.
pub const CHECK_EVERY: Duration = Duration::from_secs(2);

/// Login hooks of one service.
#[derive(Clone)]
pub struct Auth {
    /// The login data file. Only its modification time is read.
    pub file: PathBuf,
    /// Load the login data of the service again (runs on a request thread, before the retry).
    pub reload: Arc<dyn Fn() + Send + Sync>,
    /// The catalog cache directory to read when the login expired: the profile remembered in
    /// `services.json` (`catalog_cache::remembered_dir`). None: no remembered profile, no cache.
    pub cache_dir: Arc<dyn Fn() -> Option<PathBuf> + Send + Sync>,
}

/// The login hooks of each service (a service without them has no re-login screen).
pub type Auths = BTreeMap<ServiceId, Auth>;

/// Modification time of `file` (`metadata` only; the file is not opened). None: no file.
pub fn mtime(file: &Path) -> Option<SystemTime> {
    std::fs::metadata(file).ok()?.modified().ok()
}

/// The login command of `service`, taken from the not-logged-in message of the catalog
/// (`CatalogError::NotLoggedIn`): the text between the backquotes, for example
/// `omniplay login disney` (REQ-CLI-002).
fn catalog_command(service: ServiceId) -> String {
    let msg = CatalogError::NotLoggedIn(service.name()).to_string();
    msg.split('`').nth(1).unwrap_or_default().to_string()
}

/// One way to log in again, as the screen lists it (REQ-MSV-041, lead decision 181 point 3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Method {
    /// The line above the command.
    pub intro: &'static str,
    pub command: String,
    /// Numbered steps under the command (none for a plain command).
    pub steps: &'static [&'static str],
    /// A note under the command: the method may fail.
    pub note: Option<&'static str>,
}

/// The steps of the browser-assisted login `omniplay login disney` (REQ-DSN-030).
const BROWSER_LOGIN_STEPS: &[&str] = &["1. 在終端機執行上面的指令。", "2. 在開出的瀏覽器視窗登入。登入完成後，程式自己取得結果。", "3. 開不了瀏覽器或逾時時，把登入後的網址貼回終端機。"];

/// The steps of `omniplay login disney --from-browser` (`docs/usage.md`, 從瀏覽器帶入登入).
const FROM_BROWSER_STEPS: &[&str] = &["1. 先在 Chrome 登入 Disney+ 的網頁版。", "2. 在終端機執行上面的指令。", "3. 貼上網頁版的 refresh token。步驟見 docs/usage.md。"];

/// The steps of the dedicated-browser login (REQ-MSV-081): `omniplay login netflix`, `omniplay
/// login appletv`.
const OWN_BROWSER_STEPS: &[&str] = &["1. 在終端機執行上面的指令。", "2. 在開出的瀏覽器視窗登入。登入完成後，瀏覽器自己關閉。"];

#[cfg(test)]
thread_local! {
    /// Tests: the login directories `expired_lines` looks at on this thread (None: it looks at no
    /// directory, never at those of the user).
    static TEST_DIRS: std::cell::RefCell<Option<crate::browse_accounts::Dirs>> = const { std::cell::RefCell::new(None) };
}

fn login_dirs() -> Option<crate::browse_accounts::Dirs> {
    #[cfg(test)]
    return TEST_DIRS.with(|d| d.borrow().clone());
    #[cfg(not(test))]
    Some(crate::browse_accounts::Dirs::current())
}

/// The text of the expired-login bar (REQ-MSV-085). Line 1 is for the state of the login data.
pub fn expired_lines(service: ServiceId) -> [String; 2] {
    let state = login_dirs().map_or(REFRESH_FAILED, |d| bar_state(service, &d.login_file(service)));
    [format!("{} {state}", service.label()), "要再登入一次，才能看訂閱與推薦。".to_string()]
}

const REFRESH_FAILED: &str = "登入已失效。背景更新失敗。";

/// Line 1 without the service name. Netflix and Apple TV: a login data `file` that is gone is no
/// failed update. Its lock file (`msl::lock_login_file`) is made only when there is or was a
/// login. Neither file: never logged in, or both were removed. No file is opened.
fn bar_state(service: ServiceId, file: &Path) -> &'static str {
    if !matches!(service, ServiceId::Netflix | ServiceId::AppleTv) || file.exists() {
        return REFRESH_FAILED;
    }
    let mut lock = file.as_os_str().to_owned();
    lock.push(crate::msl::LOCK_SUFFIX);
    if Path::new(&lock).exists() { "已登出。" } else { "未登入。" }
}

/// The services with a background update of an expired login (REQ-MSV-084): their bar has the
/// 2 lines and the buttons 「重新登入」 and 「稍後」.
pub fn has_background_refresh(service: ServiceId) -> bool {
    matches!(service, ServiceId::Netflix | ServiceId::Disney | ServiceId::AppleTv)
}

/// The buttons of that bar.
pub const BAR_RELOGIN: &str = "重新登入";
pub const BAR_LATER: &str = "稍後";

/// The login methods of `service`, the one to use first at the top. Disney+: the browser-assisted
/// login first, then `--from-browser` (REQ-MSV-041, lead decision 182). No password login.
pub fn methods(service: ServiceId) -> Vec<Method> {
    let command = catalog_command(service);
    match service {
        ServiceId::Disney => vec![
            Method { intro: "方法 1（建議）：用瀏覽器視窗登入", command: command.clone(), steps: BROWSER_LOGIN_STEPS, note: None },
            Method { intro: "方法 2：用網頁版的登入狀態", command: format!("{command} --from-browser"), steps: FROM_BROWSER_STEPS, note: None },
        ],
        // The dedicated browser only; no paste method (REQ-MSV-085, REQ-ATV-001, decision 208).
        ServiceId::Netflix | ServiceId::AppleTv => vec![Method { intro: "在終端機執行下面的指令，在開出的瀏覽器視窗登入：", command, steps: OWN_BROWSER_STEPS, note: None }],
        ServiceId::YouTube => vec![Method { intro: "在終端機執行下面的指令，照提示登入：", command, steps: &[], note: None }],
    }
}

/// The first login command of `service` (the one the not-logged-in message of the start names).
pub fn login_command(service: ServiceId) -> String {
    methods(service).remove(0).command
}

/// Height of the panel of `service`: it grows with the lines of its methods.
fn panel_h(service: ServiceId) -> f32 {
    let lines: f32 = methods(service).iter().map(|m| 2.0 + m.steps.len() as f32 + u8::from(m.note.is_some()) as f32).sum();
    // The base panel has 3 lines (title, instruction, command) and fits 1 method of 2 lines.
    PANEL_H + (lines - 2.0).max(0.0) * STEP_PITCH
}

/// Checks the modification time of a login data file every `every` on its own thread, until
/// dropped. `wake` runs after each change found.
pub struct Watch {
    pub service: ServiceId,
    stop: Arc<AtomicBool>,
    changed: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Watch {
    pub fn start(service: ServiceId, file: PathBuf, every: Duration, wake: Arc<dyn Fn() + Send + Sync>) -> Watch {
        let stop = Arc::new(AtomicBool::new(false));
        let changed = Arc::new(AtomicBool::new(false));
        let (s, c) = (stop.clone(), changed.clone());
        let work = move || {
            let mut last = mtime(&file);
            loop {
                let until = Instant::now() + every;
                while !s.load(Ordering::SeqCst) && Instant::now() < until {
                    std::thread::park_timeout(until.saturating_duration_since(Instant::now()));
                }
                if s.load(Ordering::SeqCst) {
                    return;
                }
                let (now, external) = crate::disney_auth::external_change(&file, last);
                if now != last {
                    last = now;
                    if !external {
                        continue;
                    }
                    eprintln!("[relogin] service={} login file changed", service.name());
                    c.store(true, Ordering::SeqCst);
                    wake();
                }
            }
        };
        let thread = std::thread::Builder::new()
            .name("relogin-watch".into())
            .spawn(work)
            .map_err(|e| eprintln!("[relogin] service={} cannot start the check thread: {e}", service.name()))
            .ok();
        Watch { service, stop, changed, thread }
    }

    /// True once after each change found.
    pub fn take_changed(&self) -> bool {
        self.changed.swap(false, Ordering::SeqCst)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}

/// What the user did on the screen this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Check,
    Cancel,
}

/// The re-login screen of `service` over `area`. `status`: one line under the command
/// (checking, still not logged in, ...).
pub fn draw(ui: &mut egui::Ui, area: Rect, service: ServiceId, status: &str) -> Action {
    let p = ui.painter_at(area);
    p.rect_filled(area, 0.0, OVERLAY_BG);
    let r = Rect::from_center_size(area.center(), Vec2::new(area.width().min(PANEL_MAX_W), panel_h(service).min(area.height())));
    p.rect_filled(r, PANEL_RADIUS, PANEL_BG);
    let x = r.left() + PANEL_PAD_X;
    let mut y = r.top() + PANEL_PAD_TOP;
    let mut line = |text: String, size: f32, color: Color32, mono: bool| {
        let font = if mono { FontId::monospace(size) } else { FontId::proportional(size) };
        p.text(Pos2::new(x, y), Align2::LEFT_CENTER, text, font, color);
        y += size + LINE_GAP;
    };
    // The plain service name in the login prompt only (REQ-MSV-062).
    line(format!("請重新登入 {}", service.label()), FONT_TITLE, Color32::WHITE, false);
    for m in methods(service) {
        line(m.intro.into(), FONT_BODY, TEXT_BODY, false);
        line(m.command, FONT_COMMAND, Color32::WHITE, true);
        for s in m.steps {
            line((*s).into(), FONT_STATUS, TEXT_BODY, false);
        }
        if let Some(n) = m.note {
            line(n.into(), FONT_STATUS, TEXT_STATUS, false);
        }
    }
    line(status.to_string(), FONT_STATUS, TEXT_STATUS, false);
    let by = r.bottom() - 64.0;
    let check = Rect::from_min_size(Pos2::new(x, by), CHECK_BUTTON_SIZE);
    let cancel = Rect::from_min_size(Pos2::new(x + 196.0, by), CANCEL_BUTTON_SIZE);
    if ui.put(check, egui::Button::new(egui::RichText::new("重新檢查（Enter）").size(FONT_BUTTON))).clicked() {
        return Action::Check;
    }
    if ui.put(cancel, egui::Button::new(egui::RichText::new("取消（Esc）").size(FONT_BUTTON))).clicked() {
        return Action::Cancel;
    }
    Action::None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn login_commands() {
        assert_eq!(login_command(ServiceId::Netflix), "omniplay login netflix");
        // Disney+: the browser-assisted login first.
        assert_eq!(login_command(ServiceId::Disney), "omniplay login disney");
    }

    /// REQ-MSV-041: Disney+ lists `omniplay login disney` (3 steps, with the paste fallback), then
    /// `--from-browser` (3 steps); no password text; Netflix has its one command.
    #[test]
    fn login_methods() {
        let d = methods(ServiceId::Disney);
        assert_eq!(d.iter().map(|m| m.command.as_str()).collect::<Vec<_>>(), ["omniplay login disney", "omniplay login disney --from-browser"]);
        assert_eq!((d[0].steps.len(), d[0].note, d[1].steps.len(), d[1].note), (3, None, 3, None));
        assert!(d[0].steps.iter().any(|s| s.contains("貼")));
        assert!(d.iter().all(|m| !m.intro.contains("密碼") && m.steps.iter().all(|s| !s.contains("密碼"))));
        // REQ-MSV-085: Netflix lists the dedicated browser only, no paste method.
        let n = methods(ServiceId::Netflix);
        assert_eq!(n.len(), 1);
        assert_eq!((n[0].command.as_str(), n[0].steps.len(), n[0].note), ("omniplay login netflix", 2, None));
        assert!(n.iter().all(|m| !m.command.contains("--paste") && !m.steps.iter().any(|s| s.contains("貼"))));
        assert!(panel_h(ServiceId::Netflix) >= PANEL_H);
        // REQ-ATV-004 (b): the same for Apple TV.
        let a = methods(ServiceId::AppleTv);
        assert_eq!((a.len(), a[0].command.as_str(), a[0].steps), (1, "omniplay login appletv", OWN_BROWSER_STEPS));
        assert!(panel_h(ServiceId::Disney) > PANEL_H);
    }

    /// REQ-MSV-085: the bar text and the 2 buttons.
    #[test]
    fn expired_bar_text() {
        let l = expired_lines(ServiceId::Netflix);
        assert_eq!(l[0], "Netflix 登入已失效。背景更新失敗。");
        assert_eq!(l[1], "要再登入一次，才能看訂閱與推薦。");
        assert_eq!((BAR_RELOGIN, BAR_LATER), ("重新登入", "稍後"));
        // Disney+ has the same bar (DSN-LOGIN-REFRESH).
        assert!(has_background_refresh(ServiceId::Disney) && has_background_refresh(ServiceId::Netflix));
        assert_eq!(expired_lines(ServiceId::Disney)[0], "Disney+ 登入已失效。背景更新失敗。");
        // REQ-ATV-004 (b).
        assert!(has_background_refresh(ServiceId::AppleTv));
        assert_eq!(expired_lines(ServiceId::AppleTv)[0], "Apple TV 登入已失效。背景更新失敗。");
    }

    /// REQ-MSV-085: line 1 of the bar of `service` with no file (never logged in), with login
    /// data, after a logout of the user, and after a new login. Line 2 is the same each time. After
    /// the logout every service has the lock file here, so only the condition on the service keeps
    /// the text of Disney+.
    fn bar_states(service: ServiceId) -> [String; 4] {
        let base = std::env::temp_dir().join(format!("omniplay-relogin-skip-{}-{}", service.name(), std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let dirs = crate::browse_accounts::Dirs::under(&base);
        let file = dirs.login_file(service);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        TEST_DIRS.with(|d| *d.borrow_mut() = Some(dirs.clone()));
        let line = || {
            let [l1, l2] = expired_lines(service);
            assert_eq!(l2, "要再登入一次，才能看訂閱與推薦。");
            l1
        };
        let never = line();
        std::fs::write(&file, "{}").unwrap();
        let failed = line();
        crate::browse_accounts::logout(&dirs, service, &|_| {}, Duration::ZERO, &|| {}).unwrap();
        drop(crate::msl::lock_login_file(&file).unwrap());
        let out = line();
        std::fs::write(&file, "{}").unwrap();
        let again = line();
        TEST_DIRS.with(|d| *d.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&base);
        [never, failed, out, again]
    }

    #[test]
    fn bar_states_netflix() {
        let failed = "Netflix 登入已失效。背景更新失敗。";
        assert_eq!(bar_states(ServiceId::Netflix), ["Netflix 未登入。", failed, "Netflix 已登出。", failed]);
    }

    #[test]
    fn bar_states_appletv() {
        let failed = "Apple TV 登入已失效。背景更新失敗。";
        assert_eq!(bar_states(ServiceId::AppleTv), ["Apple TV 未登入。", failed, "Apple TV 已登出。", failed]);
    }

    /// Disney+ is not in the scope of the logged-out and not-logged-in texts.
    #[test]
    fn logged_out_bar_not_disney() {
        let failed = "Disney+ 登入已失效。背景更新失敗。";
        assert_eq!(bar_states(ServiceId::Disney), [failed; 4]);
    }

    /// A temporary login file: a change of its modification time is found within 2 checks; no
    /// change, nothing found. Dropping the watch ends its thread at once.
    #[test]
    fn watch_finds_mtime_change() {
        let dir = std::env::temp_dir().join(format!("omniplay-m5-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("login.json");
        std::fs::write(&file, b"{\"test\":true}").unwrap();
        let wakes = Arc::new(AtomicUsize::new(0));
        let w2 = wakes.clone();
        let every = Duration::from_millis(50);
        let watch = Watch::start(ServiceId::Disney, file.clone(), every, Arc::new(move || {
            w2.fetch_add(1, Ordering::SeqCst);
        }));
        std::thread::sleep(every * 3);
        assert!(!watch.take_changed());
        let t = SystemTime::now() + Duration::from_secs(5);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(t).unwrap();
        let until = Instant::now() + Duration::from_secs(2);
        while !watch.take_changed() {
            assert!(Instant::now() < until, "no change found");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        assert!(!watch.take_changed());
        // A file that is made later is a change too.
        let other = dir.join("new.json");
        let w = Watch::start(ServiceId::Netflix, other.clone(), every, Arc::new(|| {}));
        std::thread::sleep(every * 2);
        std::fs::write(&other, b"{}").unwrap();
        let until = Instant::now() + Duration::from_secs(2);
        while !w.take_changed() {
            assert!(Instant::now() < until, "new file not found");
            std::thread::sleep(Duration::from_millis(10));
        }
        let t0 = Instant::now();
        drop(watch);
        drop(w);
        assert!(t0.elapsed() < Duration::from_millis(500));
        assert_eq!(mtime(&dir.join("none")), None);
    }

    /// TD-DSN-TOKEN-SELFWRITE: a write by this program (`save_tokens`) sets no `changed` and
    /// does not wake; an external write does.
    #[test]
    fn watch_skips_own_write() {
        let dir = std::env::temp_dir().join(format!("omniplay-own-write-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("login.json");
        let tokens = |a: &str| crate::disney_auth::Tokens { access: crate::disney_auth::Secret::new(a), refresh: crate::disney_auth::Secret::new("r"), expires_at: 1 };
        crate::disney_auth::save_tokens(&file, &tokens("a1")).unwrap();
        let old = SystemTime::now() - Duration::from_secs(100);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(old).unwrap();
        let wakes = Arc::new(AtomicUsize::new(0));
        let w2 = wakes.clone();
        let every = Duration::from_millis(50);
        let watch = Watch::start(ServiceId::Disney, file.clone(), every, Arc::new(move || {
            w2.fetch_add(1, Ordering::SeqCst);
        }));
        std::thread::sleep(every * 2);
        crate::disney_auth::save_tokens(&file, &tokens("a2")).unwrap();
        std::thread::sleep(every * 5);
        assert!(!watch.take_changed(), "own write");
        assert_eq!(wakes.load(Ordering::SeqCst), 0);
        let t = SystemTime::now() + Duration::from_secs(5);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(t).unwrap();
        let until = Instant::now() + Duration::from_secs(2);
        while !watch.take_changed() {
            assert!(Instant::now() < until, "external write not found");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        drop(watch);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// DEF-TEST-RELOGIN-WATCH: many own writes against a 1 ms check never count as a change.
    #[test]
    fn watch_own_write_stress() {
        let dir = std::env::temp_dir().join(format!("omniplay-own-write-stress-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("login.json");
        let tokens = |a: &str| crate::disney_auth::Tokens { access: crate::disney_auth::Secret::new(a), refresh: crate::disney_auth::Secret::new("r"), expires_at: 1 };
        crate::disney_auth::save_tokens(&file, &tokens("a0")).unwrap();
        let wakes = Arc::new(AtomicUsize::new(0));
        let w2 = wakes.clone();
        let watch = Watch::start(ServiceId::Disney, file.clone(), Duration::from_millis(1), Arc::new(move || {
            w2.fetch_add(1, Ordering::SeqCst);
        }));
        for i in 0..200 {
            crate::disney_auth::save_tokens(&file, &tokens(&format!("a{i}"))).unwrap();
            assert!(!watch.take_changed(), "own write {i}");
        }
        std::thread::sleep(Duration::from_millis(20));
        assert!(!watch.take_changed(), "own write, after");
        assert_eq!(wakes.load(Ordering::SeqCst), 0);
        drop(watch);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
