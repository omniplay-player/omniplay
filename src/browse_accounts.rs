//! The account hub of the browse settings (UX-ACCOUNT-HUB, lead decision 208, REQ-MSV-086, 087).
//! Design: `docs/design/UX-ACCOUNT-HUB.md`.
//!
//! - One row per service: Netflix, Disney+, YouTube (not on Windows, REQ-YT-060), Apple TV (not on Windows). A row has the
//!   plain service name, the state, the last check time, the expiry time and one button.
//! - The state comes from the files of the service only: the login data file exists or not
//!   (`metadata`, the file is never read here), and the expired flag of the browse window.
//!   Last check time: the modification time of the login data file. Expiry time: not known for
//!   any service yet (the login tasks fill `rows_with`), so the row says 到期時間不明.
//! - 登入 and 重新登入 open the existing re-login screen of the service (`Action::Login`).
//! - 登出 asks first. `logout` removes the login data files and the `browser/` directory of this
//!   service only. A browser that holds the profile lock is closed first; after `LOGOUT_WAIT`
//!   without a close, nothing is deleted and the reason is shown.
//! - No file content, path or cookie value goes into a log line or a message.

use crate::login_browser;
use crate::service::ServiceId;
use crate::theme::services::{ACCENT, BG, DIM, FG, FONT_BODY, FONT_BUTTON, FONT_KEYS, FONT_TITLE, ITEM_BG, ITEM_RADIUS};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How long `logout` waits for the browser of the profile to close.
pub const LOGOUT_WAIT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(50);

/// The services of the hub, in the order of the rows.
pub fn services() -> Vec<ServiceId> {
    if cfg!(windows) {
        vec![ServiceId::Netflix, ServiceId::Disney]
    } else {
        vec![ServiceId::Netflix, ServiceId::Disney, ServiceId::YouTube, ServiceId::AppleTv]
    }
}

/// The login state of a service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    LoggedOut,
    LoggedIn,
    Expired,
}

impl State {
    pub fn text(self) -> &'static str {
        match self {
            State::LoggedOut => "未登入",
            State::LoggedIn => "已登入",
            State::Expired => "登入已失效",
        }
    }

    pub fn button(self) -> &'static str {
        match self {
            State::LoggedOut => "登入",
            State::LoggedIn => "登出",
            State::Expired => "重新登入",
        }
    }
}

/// The directory of each service: login data files and `browser/` are inside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dirs {
    pub netflix: PathBuf,
    pub disney: PathBuf,
    pub youtube: PathBuf,
    pub appletv: PathBuf,
    /// The file of the last good request times (`login_lastok`).
    pub lastok: PathBuf,
}

impl Dirs {
    /// The directories of this process (fake data mode: under `omniplay/fake`).
    pub fn current() -> Dirs {
        Dirs { netflix: crate::userenv::netflix_dir(), disney: crate::userenv::disney_dir(), youtube: crate::youtube_login::youtube_dir(), appletv: crate::appletv_login::login_dir(), lastok: crate::login_lastok::default_path() }
    }

    /// The directories under one base directory (tests).
    pub fn under(base: &Path) -> Dirs {
        Dirs { netflix: base.join("netflix"), disney: base.join("disney"), youtube: base.join("youtube"), appletv: base.join("appletv"), lastok: base.join(crate::login_lastok::FILE) }
    }

    fn dir(&self, s: ServiceId) -> &Path {
        match s {
            ServiceId::Netflix => &self.netflix,
            ServiceId::Disney => &self.disney,
            ServiceId::YouTube => &self.youtube,
            ServiceId::AppleTv => &self.appletv,
        }
    }

    /// The login data file of the service.
    pub fn login_file(&self, s: ServiceId) -> PathBuf {
        self.dir(s).join(match s {
            ServiceId::Netflix | ServiceId::AppleTv => "cookies.json",
            ServiceId::Disney => "login.json",
            ServiceId::YouTube => "cookies",
        })
    }

    /// The login browser profile directory of the service.
    pub fn browser(&self, s: ServiceId) -> PathBuf {
        self.dir(s).join("browser")
    }
}

/// One row of the hub.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub service: ServiceId,
    pub state: State,
    /// Unix seconds of the last check. None: never.
    pub checked: Option<u64>,
    /// Unix seconds of the expiry. None: not known.
    pub expires: Option<u64>,
}

impl Row {
    pub fn checked_text(&self, offset: i64) -> String {
        self.checked.map_or_else(|| "—".to_string(), |t| stamp(t, offset))
    }

    pub fn expires_text(&self, now: u64, offset: i64) -> String {
        match self.expires {
            None => "到期時間不明".to_string(),
            Some(t) if t <= now => "已過".to_string(),
            Some(t) => stamp(t, offset)[..10].to_string(),
        }
    }
}

fn unix(t: SystemTime) -> Option<u64> {
    t.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

/// `YYYY-MM-DD HH:MM` of Unix seconds `t` at the UTC offset `offset` (seconds).
fn stamp(t: u64, offset: i64) -> String {
    let s = t as i64 + offset;
    let (days, rem) = (s.div_euclid(86_400), s.rem_euclid(86_400));
    // Civil date from the day count (days since 1970-01-01).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", rem / 3600, rem % 3600 / 60)
}

/// The UTC offset of this machine now, in seconds (0 where it is not known).
pub fn local_offset() -> i64 {
    #[cfg(unix)]
    {
        // SAFETY: `localtime_r` writes only into `tm`.
        unsafe {
            let t = libc::time(std::ptr::null_mut());
            let mut tm: libc::tm = std::mem::zeroed();
            if libc::localtime_r(&t, &mut tm).is_null() {
                return 0;
            }
            tm.tm_gmtoff as i64
        }
    }
    #[cfg(not(unix))]
    0
}

/// Unix seconds now.
pub fn now() -> u64 {
    unix(SystemTime::now()).unwrap_or(0)
}

/// The rows. `expired`: the browse window found the login of the service expired. `expires`: the
/// expiry time of the service, when known.
pub fn rows_with(dirs: &Dirs, expired: impl Fn(ServiceId) -> bool, expires: impl Fn(ServiceId) -> Option<u64>) -> Vec<Row> {
    let lastok = crate::login_lastok::read_from(&dirs.lastok);
    services()
        .into_iter()
        .map(|service| {
            let meta = std::fs::metadata(dirs.login_file(service)).ok();
            let state = match (&meta, expired(service)) {
                (None, _) => State::LoggedOut,
                (Some(_), false) => State::LoggedIn,
                (Some(_), true) => State::Expired,
            };
            // The last good request, not the time of the login data file. No login data: none.
            let checked = meta.and_then(|_| lastok.get(&service).copied());
            Row { service, state, checked, expires: expires(service) }
        })
        .collect()
}

/// The rows with no known expiry time.
pub fn rows(dirs: &Dirs, expired: impl Fn(ServiceId) -> bool) -> Vec<Row> {
    rows_with(dirs, expired, |_| None)
}

/// The host name of this machine.
#[cfg(unix)]
fn this_host() -> Vec<u8> {
    let mut b = [0u8; 256];
    // SAFETY: `gethostname` writes at most `b.len()` bytes.
    if unsafe { libc::gethostname(b.as_mut_ptr().cast(), b.len()) } != 0 {
        return Vec::new();
    }
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    b[..n].to_vec()
}

/// `cmdline` (`/proc/<pid>/cmdline`, arguments split by NUL) has exactly 1 argument that is
/// `--user-data-dir=<profile>`: the process is a browser started on this profile.
#[cfg(unix)]
fn cmdline_matches(cmdline: &[u8], profile: &Path) -> bool {
    let want = format!("--user-data-dir={}", profile.display());
    cmdline.split(|&c| c == 0).filter(|a| *a == want.as_bytes()).count() == 1
}

/// Close the browser that holds the lock of `profile` (Unix: SIGTERM to the pid in
/// `SingletonLock`). The signal goes out only when the lock names this host and the command line
/// of that pid has `--user-data-dir=<profile>`: a crashed browser leaves its lock, and the pid may
/// belong to another program by now. Anything else: no signal, and `logout` fails after
/// `LOGOUT_WAIT`. Elsewhere it does nothing.
pub fn close_own_browser(profile: &Path) {
    #[cfg(unix)]
    {
        let Ok(target) = std::fs::read_link(profile.join("SingletonLock")) else { return };
        let target = target.to_string_lossy().into_owned();
        let Some((host, pid)) = target.rsplit_once('-') else { return };
        let Ok(pid) = pid.parse::<i32>() else { return };
        if pid <= 1 || host.as_bytes() != this_host().as_slice() {
            return;
        }
        let Ok(cmdline) = std::fs::read(format!("/proc/{pid}/cmdline")) else { return };
        if cmdline_matches(&cmdline, profile) {
            // SAFETY: a plain signal to the browser of this profile.
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
    }
    #[cfg(not(unix))]
    let _ = profile;
}

/// The lock of the writes of the login data file, for the services whose background writes take it
/// (Netflix: `msl::save_session_cookies`, Apple TV: `appletv_login`), so a write in progress does
/// not bring the file back. None: another service, or no directory (never logged in).
fn lock_login(service: ServiceId, file: &Path) -> std::io::Result<Option<std::fs::File>> {
    if !matches!(service, ServiceId::Netflix | ServiceId::AppleTv) {
        return Ok(None);
    }
    match crate::msl::lock_login_file(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        r => r.map(Some),
    }
}

/// REQ-MSV-087: remove the login data files and `browser/` of `service`. Other services are not
/// touched. While a browser holds the profile lock, `close` runs once and the lock is awaited for
/// at most `wait`; when it is still held, nothing is deleted. A path that is not absolute (a
/// relative `XDG_CONFIG_HOME`) is an error before anything is deleted. After a good logout,
/// `reload` runs: the service drops the login it holds in memory. The error text is shown.
pub fn logout(dirs: &Dirs, service: ServiceId, close: &dyn Fn(&Path), wait: Duration, reload: &dyn Fn()) -> Result<(), String> {
    let profile = dirs.browser(service);
    if !profile.is_absolute() || !dirs.login_file(service).is_absolute() {
        return Err("設定目錄不是絕對路徑。沒有刪除任何檔案。".to_string());
    }
    if login_browser::is_locked(&profile) {
        close(&profile);
        let start = std::time::Instant::now();
        while login_browser::is_locked(&profile) {
            if start.elapsed() >= wait {
                return Err("這個服務的登入瀏覽器沒有在 5 秒內關閉。沒有刪除任何檔案。請先關閉它再登出。".to_string());
            }
            std::thread::sleep(POLL);
        }
    }
    let file = dirs.login_file(service);
    let no_delete = |_| "登入資料刪不掉。請檢查檔案的權限後再試。".to_string();
    // Held until the login data and the profile are gone.
    let lock = lock_login(service, &file).map_err(no_delete)?;
    match std::fs::remove_file(&file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(no_delete(e)),
        _ => {}
    }
    match std::fs::remove_dir_all(&profile) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err("專用設定檔目錄刪不乾淨。登入資料已刪除，請關閉使用它的程式後再登出一次。".to_string()),
    }
    drop(lock);
    crate::login_lastok::forget_in(&dirs.lastok, service);
    reload();
    Ok(())
}

/// What the screen shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    List,
    /// The logout confirmation. `focus`: 0 登出並刪除設定檔, 1 取消.
    Confirm { service: ServiceId, focus: usize },
    /// The logout runs on its thread.
    Working(ServiceId),
    /// The logout failed. The reason is shown.
    Failed(ServiceId, String),
}

/// A key of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Esc,
}

/// What the browse window must do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Back to the settings screen.
    Back,
    /// Run the login of the service (the re-login screen).
    Login(ServiceId),
    /// Start `logout` on a thread.
    Logout(ServiceId),
}

/// The open screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hub {
    pub rows: Vec<Row>,
    /// The row whose button has the keyboard focus.
    pub focus: usize,
    pub stage: Stage,
    pub now: u64,
    pub offset: i64,
}

impl Hub {
    pub fn open(rows: Vec<Row>, now: u64, offset: i64) -> Hub {
        Hub { rows, focus: 0, stage: Stage::List, now, offset }
    }

    pub fn key(&mut self, k: Key) -> Option<Action> {
        match self.stage.clone() {
            Stage::List => match k {
                Key::Esc => Some(Action::Back),
                Key::Up => {
                    self.focus = self.focus.saturating_sub(1);
                    None
                }
                Key::Down => {
                    self.focus = (self.focus + 1).min(self.rows.len().saturating_sub(1));
                    None
                }
                Key::Enter => {
                    let row = self.rows.get(self.focus)?;
                    match row.state {
                        State::LoggedIn => {
                            self.stage = Stage::Confirm { service: row.service, focus: 1 };
                            None
                        }
                        State::LoggedOut | State::Expired => Some(Action::Login(row.service)),
                    }
                }
                _ => None,
            },
            Stage::Confirm { service, focus } => match k {
                Key::Esc => {
                    self.stage = Stage::List;
                    None
                }
                Key::Left | Key::Up => {
                    self.stage = Stage::Confirm { service, focus: 0 };
                    None
                }
                Key::Right | Key::Down => {
                    self.stage = Stage::Confirm { service, focus: 1 };
                    None
                }
                Key::Enter if focus == 0 => {
                    self.stage = Stage::Working(service);
                    Some(Action::Logout(service))
                }
                Key::Enter => {
                    self.stage = Stage::List;
                    None
                }
            },
            // The logout runs: keys do nothing.
            Stage::Working(_) => None,
            Stage::Failed(..) => match k {
                Key::Enter | Key::Esc => {
                    self.stage = Stage::List;
                    None
                }
                _ => None,
            },
        }
    }

    /// The logout of `service` ended. `rows`: the rows read again.
    pub fn done(&mut self, service: ServiceId, result: Result<(), String>, rows: Vec<Row>) {
        self.rows = rows;
        self.focus = self.focus.min(self.rows.len().saturating_sub(1));
        self.stage = match result {
            Ok(()) => Stage::List,
            Err(why) => Stage::Failed(service, why),
        };
    }

    /// A click: the same as moving the focus there and pressing Enter.
    pub fn hit(&mut self, h: Hit) -> Option<Action> {
        match h {
            Hit::Row(i) => {
                self.focus = i;
                self.key(Key::Enter)
            }
            Hit::Confirm(i) => {
                if let Stage::Confirm { service, .. } = self.stage {
                    self.stage = Stage::Confirm { service, focus: i };
                }
                self.key(Key::Enter)
            }
            Hit::Back => self.key(Key::Esc),
        }
    }
}

/// A click on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Row(usize),
    Confirm(usize),
    Back,
}

// Fixed sizes (design: docs/design/UX-ACCOUNT-HUB.md section 3).
const TABLE_W: f32 = 820.0;
const ROW_H: f32 = 64.0;
const ROW_GAP: f32 = 8.0;
const BTN: Vec2 = Vec2::new(130.0, 40.0);
const WIDE_BTN: Vec2 = Vec2::new(240.0, 48.0);
const BACK: Vec2 = Vec2::new(160.0, 44.0);
/// "登入已失效" in a plain amber: a status colour, not a service colour.
const EXPIRED: Color32 = Color32::from_rgb(232, 184, 96);

fn button(ui: &mut egui::Ui, id: egui::Id, r: Rect, text: &str, focused: bool) -> bool {
    let resp = ui.interact(r, id, Sense::click());
    let p = ui.painter();
    p.rect_filled(r, ITEM_RADIUS, if resp.hovered() { Color32::from_gray(65) } else { ITEM_BG });
    if focused {
        p.rect_stroke(r, ITEM_RADIUS, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
    }
    p.text(r.center(), Align2::CENTER_CENTER, text, FontId::proportional(FONT_BUTTON), FG);
    resp.clicked()
}

/// Draw the full-screen hub. Neutral colours, plain text only.
pub fn draw(ui: &mut egui::Ui, area: Rect, h: &Hub) -> Option<Hit> {
    ui.painter_at(area).rect_filled(area, 0.0, BG);
    let cx = area.center().x;
    let mut hit = None;
    let mut y = area.top() + area.height() * 0.16;
    let text = |ui: &egui::Ui, pos: Pos2, a: Align2, s: &str, size: f32, c: Color32| {
        ui.painter().text(pos, a, s, FontId::proportional(size), c);
    };
    match &h.stage {
        Stage::List => {
            text(ui, Pos2::new(cx, y), Align2::CENTER_CENTER, "帳號中心", FONT_TITLE, FG);
            y += 64.0;
            let left = cx - TABLE_W / 2.0;
            let cols = [left, left + 170.0, left + 330.0, left + 540.0];
            for (x, s) in cols.iter().zip(["服務", "狀態", "上次確認", "到期"]) {
                text(ui, Pos2::new(*x + 16.0, y), Align2::LEFT_CENTER, s, FONT_KEYS, DIM);
            }
            y += 28.0;
            for (i, row) in h.rows.iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(TABLE_W, ROW_H));
                ui.painter().rect_filled(r, ITEM_RADIUS, Color32::from_gray(30));
                let mid = r.center().y;
                text(ui, Pos2::new(cols[0] + 16.0, mid), Align2::LEFT_CENTER, row.service.label(), FONT_BODY, FG);
                let c = match row.state {
                    State::LoggedIn => FG,
                    State::LoggedOut => DIM,
                    State::Expired => EXPIRED,
                };
                text(ui, Pos2::new(cols[1] + 16.0, mid), Align2::LEFT_CENTER, row.state.text(), FONT_BODY, c);
                text(ui, Pos2::new(cols[2] + 16.0, mid), Align2::LEFT_CENTER, &row.checked_text(h.offset), FONT_KEYS, DIM);
                text(ui, Pos2::new(cols[3] + 16.0, mid), Align2::LEFT_CENTER, &row.expires_text(h.now, h.offset), FONT_KEYS, DIM);
                let b = Rect::from_center_size(Pos2::new(r.right() - 16.0 - BTN.x / 2.0, mid), BTN);
                if button(ui, egui::Id::unique(("hub-row", i)), b, row.state.button(), i == h.focus) {
                    hit = Some(Hit::Row(i));
                }
                y += ROW_H + ROW_GAP;
            }
            y += 16.0;
            let b = Rect::from_center_size(Pos2::new(cx, y + BACK.y / 2.0), BACK);
            if button(ui, egui::Id::unique("hub-back"), b, "返回（Esc）", false) {
                hit = Some(Hit::Back);
            }
            text(ui, Pos2::new(cx, b.bottom() + 36.0), Align2::CENTER_CENTER, "↑↓：選擇　Enter：登入、重新登入或登出　Esc：返回", FONT_KEYS, DIM);
        }
        Stage::Confirm { service, focus } => {
            text(ui, Pos2::new(cx, y), Align2::CENTER_CENTER, &format!("登出 {}", service.label()), FONT_TITLE, FG);
            y += 72.0;
            text(ui, Pos2::new(cx, y), Align2::CENTER_CENTER, "會刪除這個服務的登入狀態與專用設定檔目錄。", FONT_BODY, FG);
            y += 32.0;
            text(ui, Pos2::new(cx, y), Align2::CENTER_CENTER, "刪除後要重新登入才能播放。", FONT_BODY, FG);
            y += 56.0;
            for (i, label) in ["登出並刪除設定檔", "取消"].into_iter().enumerate() {
                let x = if i == 0 { cx - 8.0 - WIDE_BTN.x / 2.0 } else { cx + 8.0 + WIDE_BTN.x / 2.0 };
                let b = Rect::from_center_size(Pos2::new(x, y + WIDE_BTN.y / 2.0), WIDE_BTN);
                if button(ui, egui::Id::unique(("hub-confirm", i)), b, label, i == *focus) {
                    hit = Some(Hit::Confirm(i));
                }
            }
            text(ui, Pos2::new(cx, y + WIDE_BTN.y + 36.0), Align2::CENTER_CENTER, "←→：選擇　Enter：確定　Esc：取消", FONT_KEYS, DIM);
        }
        Stage::Working(service) => {
            text(ui, Pos2::new(cx, y), Align2::CENTER_CENTER, &format!("登出 {}", service.label()), FONT_TITLE, FG);
            text(ui, Pos2::new(cx, y + 72.0), Align2::CENTER_CENTER, "登出中⋯⋯", FONT_BODY, DIM);
        }
        Stage::Failed(service, why) => {
            text(ui, Pos2::new(cx, y), Align2::CENTER_CENTER, &format!("登出 {} 失敗", service.label()), FONT_TITLE, FG);
            y += 72.0;
            text(ui, Pos2::new(cx, y), Align2::CENTER_CENTER, why, FONT_BODY, EXPIRED);
            y += 56.0;
            let b = Rect::from_center_size(Pos2::new(cx, y + BACK.y / 2.0), BACK);
            if button(ui, egui::Id::unique("hub-failed-ok"), b, "返回（Esc）", true) {
                hit = Some(Hit::Back);
            }
        }
    }
    hit
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hub-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Fake login data and a `browser/` directory for every service.
    fn fill(dirs: &Dirs) {
        for s in services() {
            std::fs::create_dir_all(dirs.browser(s).join("Default")).unwrap();
            std::fs::write(dirs.browser(s).join("Default/Cookies"), "x").unwrap();
            std::fs::write(dirs.login_file(s), "fake").unwrap();
        }
    }

    #[test]
    fn checked_is_the_last_good_request_not_the_file_time() {
        let d = tmp("lastok");
        let dirs = Dirs::under(&d);
        fill(&dirs);
        // Login data and no record: none (shown as —).
        assert!(rows(&dirs, |_| false).iter().all(|r| r.checked.is_none()));
        crate::login_lastok::record_to(&dirs.lastok, ServiceId::Netflix, 1767000000);
        let r = rows(&dirs, |_| false);
        assert_eq!((r[0].checked, r[1].checked), (Some(1767000000), None));
        // Only the login data file changes: the time stays.
        std::fs::write(dirs.login_file(ServiceId::Netflix), "newer").unwrap();
        assert_eq!(rows(&dirs, |_| false)[0].checked, Some(1767000000));
        // No login data: the record is ignored.
        std::fs::remove_file(dirs.login_file(ServiceId::Netflix)).unwrap();
        assert_eq!(rows(&dirs, |_| false)[0].checked, None);
        // A good logout forgets the time.
        std::fs::write(dirs.login_file(ServiceId::Netflix), "x").unwrap();
        logout(&dirs, ServiceId::Netflix, &|_| (), Duration::from_millis(200), &|| ()).unwrap();
        assert!(!crate::login_lastok::read_from(&dirs.lastok).contains_key(&ServiceId::Netflix));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rows_for_the_three_states() {
        let d = tmp("rows");
        let dirs = Dirs::under(&d);
        // No file: 未登入.
        let r = rows(&dirs, |_| false);
        assert!(r.iter().all(|r| r.state == State::LoggedOut && r.checked.is_none()));
        assert_eq!((r[0].state.text(), r[0].state.button(), r[0].checked_text(0)), ("未登入", "登入", "—".to_string()));
        fill(&dirs);
        // Files and Disney+ expired: 已登入, 登入已失效, 已登入.
        let r = rows(&dirs, |s| s == ServiceId::Disney);
        let got: Vec<_> = r.iter().map(|r| (r.service, r.state.text(), r.state.button())).collect();
        let mut want = vec![(ServiceId::Netflix, "已登入", "登出"), (ServiceId::Disney, "登入已失效", "重新登入")];
        if !cfg!(windows) {
            want.push((ServiceId::YouTube, "已登入", "登出"));
            want.push((ServiceId::AppleTv, "已登入", "登出"));
        }
        assert_eq!(got, want);
        assert!(r.iter().all(|r| r.checked.is_none() && r.expires_text(now(), 0) == "到期時間不明"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn youtube_row_only_off_windows() {
        assert_eq!(services().contains(&ServiceId::YouTube), !cfg!(windows));
        assert_eq!(&services()[..2], &[ServiceId::Netflix, ServiceId::Disney]);
    }

    #[test]
    fn expiry_and_time_text() {
        let mut r = Row { service: ServiceId::Netflix, state: State::LoggedIn, checked: Some(1_767_225_600 + 3600 * 10 + 60 * 12), expires: None };
        assert_eq!(r.checked_text(0), "2026-01-01 10:12");
        assert_eq!(r.checked_text(8 * 3600), "2026-01-01 18:12");
        assert_eq!(r.expires_text(0, 0), "到期時間不明");
        r.expires = Some(1_769_731_200);
        assert_eq!(r.expires_text(1_767_225_600, 0), "2026-01-30");
        assert_eq!(r.expires_text(1_769_731_200, 0), "已過");
        assert_eq!(stamp(0, 0), "1970-01-01 00:00");
    }

    #[test]
    fn logout_netflix_keeps_other_services() {
        let d = tmp("logout");
        let dirs = Dirs::under(&d);
        fill(&dirs);
        let reloads = std::cell::Cell::new(0);
        logout(&dirs, ServiceId::Netflix, &|_| panic!("no lock: nothing to close"), Duration::from_millis(200), &|| reloads.set(reloads.get() + 1)).unwrap();
        assert_eq!(reloads.get(), 1);
        assert!(!dirs.login_file(ServiceId::Netflix).exists() && !dirs.browser(ServiceId::Netflix).exists());
        for s in services().into_iter().filter(|s| *s != ServiceId::Netflix) {
            assert!(dirs.login_file(s).exists() && dirs.browser(s).join("Default/Cookies").exists());
        }
        let r = rows(&dirs, |_| false);
        assert_eq!(r[0].state, State::LoggedOut);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Only the files of Apple TV go. The 4 services are named here: `services` (and so `fill`) has
    /// only 2 of them on Windows.
    #[test]
    fn logout_appletv_keeps_other_services() {
        let d = tmp("logout-atv");
        let dirs = Dirs::under(&d);
        let others = [ServiceId::Netflix, ServiceId::Disney, ServiceId::YouTube];
        for s in others.into_iter().chain([ServiceId::AppleTv]) {
            std::fs::create_dir_all(dirs.browser(s).join("Default")).unwrap();
            std::fs::write(dirs.browser(s).join("Default/Cookies"), "x").unwrap();
            std::fs::write(dirs.login_file(s), "fake").unwrap();
        }
        let (login, browser) = (d.join("appletv/cookies.json"), d.join("appletv/browser"));
        assert!(login.exists() && browser.exists());
        let reloads = std::cell::Cell::new(0);
        logout(&dirs, ServiceId::AppleTv, &|_| panic!("no lock: nothing to close"), Duration::from_millis(200), &|| reloads.set(reloads.get() + 1)).unwrap();
        assert_eq!(reloads.get(), 1);
        assert!(!login.exists() && !browser.exists());
        for s in others {
            assert!(dirs.login_file(s).exists() && dirs.browser(s).join("Default/Cookies").exists(), "{s:?}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A session cookie write has the lock: the logout waits, then deletes the file. A write after
    /// the logout does not make it again.
    #[test]
    fn logout_netflix_waits_for_the_cookie_lock() {
        let d = tmp("cookie-lock");
        let dirs = Dirs::under(&d);
        fill(&dirs);
        let file = dirs.login_file(ServiceId::Netflix);
        std::fs::write(&file, r#"{"NetflixId":"FAKE-1","SecureNetflixId":"FAKE-2"}"#).unwrap();
        let lock = crate::msl::lock_login_file(&file).unwrap();
        std::thread::scope(|s| {
            let t = s.spawn(|| logout(&dirs, ServiceId::Netflix, &|_| {}, Duration::from_millis(200), &|| {}));
            std::thread::sleep(Duration::from_millis(200));
            assert!(!t.is_finished() && file.exists(), "the logout waits for the lock");
            drop(lock);
            t.join().unwrap().unwrap();
        });
        assert!(!file.exists());
        assert_eq!(crate::msl::save_session_cookies(&file, ("FAKE-1", "FAKE-2"), ("FAKE-3", "FAKE-2")), Err("read"));
        assert!(!file.exists());
        // No directory (never logged in): a logout is not an error.
        std::fs::remove_dir_all(&dirs.netflix).unwrap();
        logout(&dirs, ServiceId::Netflix, &|_| {}, Duration::from_millis(200), &|| {}).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    /// An Apple TV login data write has the lock: the logout waits, then deletes the file and the
    /// profile.
    #[test]
    fn logout_appletv_waits_for_the_login_lock() {
        let d = tmp("atv-lock");
        let dirs = Dirs::under(&d);
        let (file, browser) = (dirs.login_file(ServiceId::AppleTv), dirs.browser(ServiceId::AppleTv));
        std::fs::create_dir_all(&browser).unwrap();
        std::fs::write(&file, "fake").unwrap();
        let lock = crate::msl::lock_login_file(&file).unwrap();
        std::thread::scope(|s| {
            let t = s.spawn(|| logout(&dirs, ServiceId::AppleTv, &|_| {}, Duration::from_millis(200), &|| {}));
            std::thread::sleep(Duration::from_millis(200));
            assert!(!t.is_finished() && file.exists() && browser.exists(), "the logout waits for the lock");
            drop(lock);
            t.join().unwrap().unwrap();
        });
        assert!(!file.exists() && !browser.exists());
        // No directory (never logged in): a logout is not an error.
        std::fs::remove_dir_all(&dirs.appletv).unwrap();
        logout(&dirs, ServiceId::AppleTv, &|_| {}, Duration::from_millis(200), &|| {}).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn logout_fails_while_the_browser_stays_open() {
        let d = tmp("locked");
        let dirs = Dirs::under(&d);
        fill(&dirs);
        // A lock of another host is never stale; the fake browser does not close.
        std::os::unix::fs::symlink("otherhost-4242", dirs.browser(ServiceId::Netflix).join("SingletonLock")).unwrap();
        let closed = std::cell::Cell::new(0);
        let err = logout(&dirs, ServiceId::Netflix, &|_| closed.set(closed.get() + 1), Duration::from_millis(200), &|| panic!("failed logout must not reload")).unwrap_err();
        assert!(err.contains("5 秒"));
        assert_eq!(closed.get(), 1);
        assert!(dirs.login_file(ServiceId::Netflix).exists() && dirs.browser(ServiceId::Netflix).join("Default/Cookies").exists());
        // The browser closes while `logout` waits: the lock goes, the files go.
        let lock = dirs.browser(ServiceId::Netflix).join("SingletonLock");
        logout(&dirs, ServiceId::Netflix, &|_| std::fs::remove_file(&lock).unwrap(), Duration::from_millis(500), &|| {}).unwrap();
        assert!(!dirs.browser(ServiceId::Netflix).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn cmdline_needs_exactly_the_profile_argument() {
        let p = Path::new("/c/omniplay/netflix/browser");
        assert!(cmdline_matches(b"chrome\0--user-data-dir=/c/omniplay/netflix/browser\0--no-first-run\0", p));
        assert!(!cmdline_matches(b"sleep\x0030\0", p));
        assert!(!cmdline_matches(b"chrome\0--user-data-dir=/c/omniplay/netflix/browser2\0", p));
        assert!(!cmdline_matches(b"chrome\0--user-data-dir=/c/omniplay/netflix/browser\0--user-data-dir=/c/omniplay/netflix/browser\0", p));
        assert!(!cmdline_matches(b"", p));
    }

    #[cfg(unix)]
    fn lock_to(profile: &Path, pid: u32) {
        std::fs::create_dir_all(profile).unwrap();
        let _ = std::fs::remove_file(profile.join("SingletonLock"));
        let host = String::from_utf8(this_host()).unwrap();
        std::os::unix::fs::symlink(format!("{host}-{pid}"), profile.join("SingletonLock")).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn close_own_browser_signals_only_a_browser_of_this_profile() {
        let d = tmp("close");
        let profile = d.join("browser");
        // No lock, a lock of another host: no signal (the test process would not survive).
        std::fs::create_dir_all(&profile).unwrap();
        close_own_browser(&profile);
        std::os::unix::fs::symlink(format!("otherhost-{}", std::process::id()), profile.join("SingletonLock")).unwrap();
        close_own_browser(&profile);
        // A stale lock whose pid is another program (its command line has no profile argument).
        let mut other = std::process::Command::new("sleep").arg("30").spawn().unwrap();
        lock_to(&profile, other.id());
        close_own_browser(&profile);
        std::thread::sleep(Duration::from_millis(200));
        assert!(other.try_wait().unwrap().is_none(), "an unrelated program got the signal");
        // The logout then fails after the wait, and every file is still there.
        let dirs = Dirs::under(&d);
        std::fs::create_dir_all(&dirs.netflix).unwrap();
        std::fs::write(dirs.login_file(ServiceId::Netflix), "x").unwrap();
        let profile = dirs.browser(ServiceId::Netflix);
        lock_to(&profile, other.id());
        let err = logout(&dirs, ServiceId::Netflix, &close_own_browser, Duration::from_millis(300), &|| {}).unwrap_err();
        assert!(err.contains("5 秒"));
        assert!(other.try_wait().unwrap().is_none() && dirs.login_file(ServiceId::Netflix).exists() && profile.exists());
        let _ = other.kill();
        let _ = other.wait();
        // A program that has the profile argument gets SIGTERM.
        let mut mine = std::process::Command::new("sh").arg("-c").arg("sleep 30; :").arg(format!("--user-data-dir={}", profile.display())).spawn().unwrap();
        lock_to(&profile, mine.id());
        std::thread::sleep(Duration::from_millis(200));
        close_own_browser(&profile);
        assert!(mine.wait().is_ok());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn logout_refuses_relative_paths() {
        let d = tmp("rel");
        let rel = Dirs::under(Path::new("rel-config-never-created"));
        // A relative directory that exists under the current directory must survive.
        let dirs = Dirs { netflix: PathBuf::from("target/hub-rel-test/netflix"), ..rel };
        std::fs::create_dir_all(dirs.browser(ServiceId::Netflix)).unwrap();
        std::fs::write(dirs.login_file(ServiceId::Netflix), "x").unwrap();
        let err = logout(&dirs, ServiceId::Netflix, &|_| {}, Duration::from_millis(50), &|| panic!("no reload")).unwrap_err();
        assert!(err.contains("絕對路徑"));
        assert!(dirs.login_file(ServiceId::Netflix).exists() && dirs.browser(ServiceId::Netflix).exists());
        let _ = std::fs::remove_dir_all("target/hub-rel-test");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn youtube_source_has_no_login_after_logout() {
        use crate::browse_youtube::{RealYt, YtSource};
        if cfg!(windows) {
            return;
        }
        let d = tmp("yt");
        let dirs = Dirs::under(&d);
        fill(&dirs);
        let src = RealYt::with(dirs.login_file(ServiceId::YouTube), d.join("no-helper"));
        logout(&dirs, ServiceId::YouTube, &|_| {}, Duration::from_millis(200), &|| {}).unwrap();
        // No cookie file: the anonymous mode (REQ-YT-095). The account pages say not logged in at
        // once with no helper run; the home asks the helper, which is missing here.
        assert!(matches!(src.subscriptions(), Err(crate::youtube_catalog::Error::NotLoggedIn)));
        assert!(matches!(src.home(), Err(crate::youtube_catalog::Error::NotInstalled)));
        let _ = std::fs::remove_dir_all(&d);
    }

    fn hub() -> Hub {
        let d = tmp("hub");
        let dirs = Dirs::under(&d);
        std::fs::create_dir_all(&dirs.netflix).unwrap();
        std::fs::write(dirs.login_file(ServiceId::Netflix), "x").unwrap();
        let h = Hub::open(rows(&dirs, |s| s == ServiceId::Disney), 0, 0);
        let _ = std::fs::remove_dir_all(&d);
        h
    }

    #[test]
    fn keys_confirm_cancel_and_login() {
        let mut h = hub();
        // Netflix (logged in): Enter asks first, the focus is on 取消.
        assert_eq!(h.key(Key::Enter), None);
        assert_eq!(h.stage, Stage::Confirm { service: ServiceId::Netflix, focus: 1 });
        assert_eq!(h.key(Key::Enter), None);
        assert_eq!(h.stage, Stage::List);
        h.key(Key::Enter);
        assert_eq!(h.key(Key::Esc), None);
        assert_eq!(h.stage, Stage::List);
        h.key(Key::Enter);
        assert_eq!(h.key(Key::Left), None);
        assert_eq!(h.key(Key::Enter), Some(Action::Logout(ServiceId::Netflix)));
        assert_eq!(h.stage, Stage::Working(ServiceId::Netflix));
        assert_eq!(h.key(Key::Esc), None);
        h.done(ServiceId::Netflix, Err("x".into()), h.rows.clone());
        assert!(matches!(h.stage, Stage::Failed(..)));
        assert_eq!(h.key(Key::Esc), None);
        assert_eq!(h.stage, Stage::List);
        // Disney+ (expired) and the rest: Enter runs the login.
        assert_eq!(h.key(Key::Down), None);
        assert_eq!(h.key(Key::Enter), Some(Action::Login(ServiceId::Disney)));
        assert_eq!(h.key(Key::Esc), Some(Action::Back));
        assert_eq!(h.hit(Hit::Back), Some(Action::Back));
    }
}
