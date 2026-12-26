//! The settings screen and the display mode of the browse window (UX-MERGED-MODE, lead decision
//! 188, REQ-MSV-070). Design: `docs/design/UX-MERGED-MODE.md`.
//!
//! - `ViewMode` is saved in `settings.json` as `view_mode`: `"merged"` or `"split"`. No key:
//!   merged. A value that is not one of the two: merged, and one warning line (the value is not
//!   printed). A change is written at once; a failed write prints one warning and the screen
//!   still changes.
//! - The screen opens from the profile menu (設定檔) with the key `S` or its "設定（S）" button.
//!   It shows the choice only when two or more services are in the window.
//! - The row 會員專屬影片 (UX-MEMBERS-DIM, REQ-YT-191) shows when the window has the YouTube pages.
//! - A window too low for all the rows scrolls, and the keyboard focus goes to every button
//!   (UX-SETTINGS-SHORT).

use crate::service::ServiceId;
use crate::settings::{MembersOnly, Settings};
use crate::theme::services::{ACCENT, BG, DIM, FG, FONT_BODY, FONT_BUTTON, FONT_KEYS, FONT_TITLE, ITEM_BG, ITEM_RADIUS};
use eframe::egui::{self, Align2, FontId, Pos2, Rangef, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};

/// `settings.json` key of the display mode.
pub const KEY: &str = "view_mode";

/// How the content of the services is shown (REQ-MSV-070).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    /// One page for all services: no service sections, the rows of the services in turn.
    Merged,
    /// One section per service (the page before this feature).
    Split,
}

impl ViewMode {
    pub fn name(self) -> &'static str {
        match self {
            ViewMode::Merged => "merged",
            ViewMode::Split => "split",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ViewMode::Merged => "合併",
            ViewMode::Split => "拆開",
        }
    }
}

/// The mode of a `Settings::load` result, its source word for the log (`default` or
/// `settings`) and a warning line. No key: merged, `default`. A bad value or file: merged,
/// `default`, and a warning without the value.
pub fn read(loaded: io::Result<Settings>) -> (ViewMode, &'static str, Option<&'static str>) {
    let s = match loaded {
        Ok(s) => s,
        Err(_) => return (ViewMode::Merged, "default", Some("[ui] view mode not read from settings.json, use merged")),
    };
    if !s.has(KEY) {
        return (ViewMode::Merged, "default", None);
    }
    match s.str(KEY) {
        Some("merged") => (ViewMode::Merged, "settings", None),
        Some("split") => (ViewMode::Split, "settings", None),
        _ => (ViewMode::Merged, "default", Some("[ui] view mode invalid in settings.json, use merged")),
    }
}

/// The log line of the start and of each switch.
pub fn log_line(mode: ViewMode, source: &str) -> String {
    format!("[ui] view mode={} source={source}", mode.name())
}

/// Write `mode` into the file `path`, keeping the other keys. A file that cannot be read is not
/// replaced (it may hold the choices of the player screen).
pub fn save(path: &std::path::Path, mode: ViewMode) -> Result<(), &'static str> {
    let mut s = Settings::load(path).map_err(|_| "[ui] view mode not saved: settings.json cannot be read")?;
    s.set_str(KEY, mode.name());
    s.save(path).map_err(|_| "[ui] view mode not saved: settings.json cannot be written")
}

/// `save` for the members-only videos of YouTube (REQ-YT-191).
pub fn save_members(path: &std::path::Path, mode: MembersOnly) -> Result<(), &'static str> {
    let mut s = Settings::load(path).map_err(|_| "[ui] members-only not saved: settings.json cannot be read")?;
    s.set_members_only(mode);
    s.save(path).map_err(|_| "[ui] members-only not saved: settings.json cannot be written")
}

/// The text of an option of 會員專屬影片.
pub fn members_label(m: MembersOnly) -> &'static str {
    match m {
        MembersOnly::Hide => "隱藏",
        MembersOnly::Dim => "變暗顯示",
    }
}

/// A row of 2 options, which the arrow keys go to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    View,
    Members,
    /// The 檢查新版 switch.
    Update,
    /// The 帳號中心 button.
    Accounts,
    /// The 關閉 button.
    Close,
}

/// The row 會員專屬影片 (UX-MEMBERS-DIM, REQ-YT-191).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Members {
    /// The choice in use, and the one the keyboard focus is on.
    pub current: MembersOnly,
    pub focus: MembersOnly,
}

/// The open screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Screen {
    /// The row with the keyboard focus, always one that is on the screen.
    pub row: Row,
    /// The choice the keyboard focus is on.
    pub focus: ViewMode,
    /// Two or more services: the choice is shown.
    pub choice: bool,
    /// None: the window has no YouTube pages (no row).
    pub members: Option<Members>,
    /// The 檢查新版 switch (`update_check`, REQ-XPL-037): Some(on) on Windows, None elsewhere (no row).
    pub update_on: Option<bool>,
    /// Another number for each opening: the scroll position starts at the top.
    serial: u64,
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
    /// `U`: the 檢查新版 switch.
    Update,
    /// `A`: the account hub (UX-ACCOUNT-HUB).
    Accounts,
}

/// What a key or a click asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Choose(ViewMode),
    /// An option of 會員專屬影片 (REQ-YT-191).
    ChooseMembers(MembersOnly),
    Close,
    /// The 檢查新版 switch was pressed.
    ToggleUpdate,
    /// The 帳號中心 button was pressed (UX-ACCOUNT-HUB, REQ-MSV-086).
    OpenAccounts,
}

impl Screen {
    /// Open on `current`. `services`: the services in the window. `members`: the choice in use for
    /// the members-only videos, None without the YouTube pages.
    pub fn open(current: ViewMode, services: &[ServiceId], members: Option<MembersOnly>) -> Screen {
        static SERIAL: AtomicU64 = AtomicU64::new(0);
        let choice = services.len() >= 2;
        let row = match (choice, members) {
            (true, _) => Row::View,
            (_, Some(_)) => Row::Members,
            _ => Row::Close,
        };
        Screen { row, focus: current, choice, members: members.map(|m| Members { current: m, focus: m }), update_on: None, serial: SERIAL.fetch_add(1, Ordering::Relaxed) }
    }

    /// The rows on the screen, from the top.
    fn rows(&self) -> Vec<Row> {
        let all = [(Row::View, self.choice), (Row::Members, self.members.is_some()), (Row::Update, self.update_on.is_some()), (Row::Accounts, true), (Row::Close, true)];
        all.into_iter().filter(|(_, on)| *on).map(|(r, _)| r).collect()
    }

    pub fn key(&mut self, k: Key) -> Option<Action> {
        match k {
            Key::Esc => Some(Action::Close),
            Key::Update if self.update_on.is_some() => Some(Action::ToggleUpdate),
            Key::Accounts => Some(Action::OpenAccounts),
            Key::Up | Key::Down => {
                let rows = self.rows();
                let i = rows.iter().position(|r| *r == self.row).unwrap_or(0);
                self.row = rows[if k == Key::Up { i.saturating_sub(1) } else { (i + 1).min(rows.len() - 1) }];
                None
            }
            Key::Left | Key::Right => {
                let left = k == Key::Left;
                match (self.row, &mut self.members) {
                    (Row::View, _) => self.focus = if left { ViewMode::Merged } else { ViewMode::Split },
                    (Row::Members, Some(m)) => m.focus = if left { MembersOnly::Hide } else { MembersOnly::Dim },
                    _ => {}
                }
                None
            }
            Key::Enter => match self.row {
                Row::View => Some(Action::Choose(self.focus)),
                Row::Members => self.members.map(|m| Action::ChooseMembers(m.focus)),
                Row::Update => Some(Action::ToggleUpdate),
                Row::Accounts => Some(Action::OpenAccounts),
                Row::Close => Some(Action::Close),
            },
            _ => None,
        }
    }
}

const OPTION: Vec2 = Vec2::new(160.0, 56.0);
const OPTION_GAP: f32 = 16.0;
const CLOSE: Vec2 = Vec2::new(160.0, 44.0);
/// Under the title; between the name of a row and its buttons; the buttons and the hint; the hint
/// and the next row.
const GAP_TITLE: f32 = 64.0;
const GAP_NAME: f32 = 48.0;
const GAP_HINT: f32 = 20.0;
const GAP_ROW: f32 = 48.0;
/// The key hint: from the close button to its middle.
const GAP_KEYS: f32 = 36.0;
/// The least space over the middle of the title, and under the middle of the key hint.
const EDGE_TOP: f32 = 40.0;
const EDGE_BOTTOM: f32 = 26.0;
/// The least scale of the gaps: smaller, and the hint would touch its button.
const GAP_SCALE_MIN: f32 = 0.6;
/// Shown over the middle of a name and under the middle of a hint when the focus scrolls there.
const SHOW_PAD: f32 = 20.0;

/// The y of the title in a screen `h` high with `rows` rows, the scale of the gaps, and the height
/// of the content: a low window moves the title up first, then the gaps get smaller, then the
/// content is higher than the window and scrolls (UX-SETTINGS-SHORT).
fn fit(h: f32, rows: usize) -> (f32, f32, f32) {
    let n = rows as f32;
    let gaps = GAP_TITLE + n * (GAP_NAME + GAP_HINT + GAP_ROW);
    let fixed = n * OPTION.y + CLOSE.y + GAP_KEYS + EDGE_BOTTOM;
    let top = (h * 0.22).min((h - fixed - gaps).max(EDGE_TOP));
    let k = ((h - top - fixed) / gaps).clamp(GAP_SCALE_MIN, 1.0);
    // Exactly `h` when it fits, so no rounding makes a scroll bar.
    let need = top + fixed + gaps * k;
    (top, k, if need > h + 0.5 { need } else { h })
}

/// One button: its text, whether it has the keyboard focus. True: it was clicked.
fn button(ui: &egui::Ui, p: &egui::Painter, r: Rect, id: egui::Id, text: &str, focus: bool) -> bool {
    let resp = ui.interact(r, id, Sense::click());
    p.rect_filled(r, ITEM_RADIUS, if resp.hovered() { egui::Color32::from_gray(65) } else { ITEM_BG });
    if focus {
        p.rect_stroke(r, ITEM_RADIUS, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
    }
    p.text(r.center(), Align2::CENTER_CENTER, text, FontId::proportional(FONT_BUTTON), FG);
    resp.clicked()
}

/// Two option buttons side by side at `y`: each text, whether it is in use, whether it has the
/// keyboard focus. The one that was clicked.
fn options(ui: &egui::Ui, p: &egui::Painter, cx: f32, y: f32, id: &'static str, two: [(&str, bool, bool); 2]) -> Option<usize> {
    let mut hit = None;
    for (i, (label, current, focus)) in two.into_iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(if i == 0 { cx - OPTION_GAP / 2.0 - OPTION.x } else { cx + OPTION_GAP / 2.0 }, y), OPTION);
        let text = if current { format!("{label}（使用中）") } else { label.to_string() };
        if button(ui, p, r, egui::Id::unique((id, i)), &text, focus) {
            hit = Some(i);
        }
    }
    hit
}

/// Draw the full-screen settings screen. `current` is the mode in use. Neutral colours, plain
/// text only. A window too low for the content scrolls it, and shows the row with the keyboard
/// focus when the focus moves (UX-SETTINGS-SHORT).
pub fn draw(ui: &mut egui::Ui, area: Rect, s: &Screen, current: ViewMode) -> Option<Action> {
    ui.painter_at(area).rect_filled(area, 0.0, BG);
    // The rows with a name; the close button is not one.
    let fit = fit(area.height(), s.rows().len() - 1);
    let id = egui::Id::unique(("settings-focus", s.serial));
    let moved = ui.data_mut(|d| {
        let old = d.get_temp::<Row>(id);
        d.insert_temp(id, s.row);
        old.is_some_and(|r| r != s.row)
    });
    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
        // The bar shows without the mouse over it too: the only sign that there is more.
        ui.spacing_mut().scroll.dormant_handle_opacity = 0.6;
        egui::ScrollArea::vertical()
            .id_salt(("settings-scroll", s.serial))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let (content, _) = ui.allocate_exact_size(Vec2::new(area.width(), fit.2), Sense::hover());
                let (act, shown) = rows(ui, content, s, current, (fit.0, fit.1));
                if moved {
                    ui.scroll_to_rect(shown, None);
                }
                act
            })
            .inner
    })
    .inner
}

/// The title, the rows and the close button in `area`, with the title at `top` and the gaps scaled
/// by `k`. Also the part to show for the row with the keyboard focus: its name, buttons and hint.
fn rows(ui: &egui::Ui, area: Rect, s: &Screen, current: ViewMode, (top, k): (f32, f32)) -> (Option<Action>, Rect) {
    let p = ui.painter();
    let cx = area.center().x;
    let mut y = area.top() + top;
    p.text(Pos2::new(cx, y), Align2::CENTER_CENTER, "設定", FontId::proportional(FONT_TITLE), FG);
    y += GAP_TITLE * k;
    let mut act = None;
    let mut shown = area.y_range();
    // The name at `y` and the hint under the buttons; the y of the buttons and of the next row.
    let mut row = |row: Row, name: &str, hint: &str| {
        p.text(Pos2::new(cx, y), Align2::CENTER_CENTER, name, FontId::proportional(FONT_BODY), FG);
        let buttons = y + GAP_NAME * k;
        let under = buttons + OPTION.y + GAP_HINT * k;
        p.text(Pos2::new(cx, under), Align2::CENTER_CENTER, hint, FontId::proportional(FONT_KEYS), DIM);
        if row == s.row {
            // The first row: the title too.
            let from = if s.rows()[0] == row { area.top() } else { y - SHOW_PAD };
            shown = Rangef::new(from, under + SHOW_PAD);
        }
        y = under + GAP_ROW * k;
        buttons
    };
    let one = |y: f32| Rect::from_min_size(Pos2::new(cx - OPTION.x / 2.0, y), OPTION);
    if s.choice {
        let at = row(Row::View, "服務內容的顯示", "合併：各服務的內容混在同一頁。拆開：每個服務各自一區。");
        let modes = [ViewMode::Merged, ViewMode::Split];
        if let Some(i) = options(ui, p, cx, at, "view-mode", modes.map(|m| (m.label(), m == current, s.row == Row::View && m == s.focus))) {
            act = Some(Action::Choose(modes[i]));
        }
    }
    // The members-only videos of YouTube (UX-MEMBERS-DIM, REQ-YT-191).
    if let Some(m) = s.members {
        let at = row(Row::Members, "會員專屬影片", "YouTube 頻道會員專屬的影片。隱藏：不顯示。變暗顯示：顯示，但不能播放。");
        let modes = [MembersOnly::Hide, MembersOnly::Dim];
        if let Some(i) = options(ui, p, cx, at, "yt-members", modes.map(|o| (members_label(o), o == m.current, s.row == Row::Members && o == m.focus))) {
            act = Some(Action::ChooseMembers(modes[i]));
        }
    }
    // Windows only: the switch of the update check (X1-WIN-AUTOUPDATE, REQ-XPL-037).
    if let Some(on) = s.update_on {
        let at = row(Row::Update, "檢查新版", "開：啟動後每 24 小時查 1 次新版。U：開關");
        if button(ui, p, one(at), egui::Id::unique("update-check"), if on { "開" } else { "關" }, s.row == Row::Update) {
            act = Some(Action::ToggleUpdate);
        }
    }
    // The account hub (UX-ACCOUNT-HUB): always there, whatever the services in the window.
    let at = row(Row::Accounts, "登入與登出", "A：開啟");
    if button(ui, p, one(at), egui::Id::unique("accounts-open"), "帳號中心", s.row == Row::Accounts) {
        act = Some(Action::OpenAccounts);
    }
    let r = Rect::from_min_size(Pos2::new(cx - CLOSE.x / 2.0, y), CLOSE);
    if button(ui, p, r, egui::Id::unique("view-mode-close"), "關閉（Esc）", s.row == Row::Close) {
        act = Some(Action::Close);
    }
    if s.row == Row::Close {
        shown = Rangef::new(r.top() - SHOW_PAD, area.bottom());
    }
    let hint = if s.choice || s.members.is_some() { "↑↓：換列　←→：選擇　Enter：套用　Esc：關閉" } else { "↑↓：換列　Enter：確定　Esc：關閉" };
    p.text(Pos2::new(cx, r.bottom() + GAP_KEYS), Align2::CENTER_CENTER, hint, FontId::proportional(FONT_KEYS), DIM);
    (act, Rect::from_x_y_ranges(area.x_range(), shown))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(text: &str) -> io::Result<Settings> {
        let d = std::env::temp_dir().join(format!("browse-settings-{}-{}", std::process::id(), text.len()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("settings.json");
        std::fs::write(&p, text).unwrap();
        let r = Settings::load(&p);
        let _ = std::fs::remove_dir_all(&d);
        r
    }

    #[test]
    fn read_default_valid_and_bad() {
        assert_eq!(read(Ok(Settings::default())), (ViewMode::Merged, "default", None));
        assert_eq!(read(with(r#"{"view_mode":"split"}"#)), (ViewMode::Split, "settings", None));
        assert_eq!(read(with(r#"{"view_mode":"merged"}"#)), (ViewMode::Merged, "settings", None));
        for bad in [r#"{"view_mode":"SECRET"}"#, r#"{"view_mode":1}"#] {
            let (m, src, w) = read(with(bad));
            assert_eq!((m, src), (ViewMode::Merged, "default"));
            let w = w.unwrap();
            assert!(w.contains("invalid") && !w.contains("SECRET"));
        }
        assert!(read(with("[1]")).2.is_some());
    }

    #[test]
    fn save_keeps_other_keys_and_refuses_bad_file() {
        let d = std::env::temp_dir().join(format!("browse-settings-save-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("settings.json");
        save(&p, ViewMode::Split).unwrap();
        let mut s = Settings::load(&p).unwrap();
        assert_eq!(s.str(KEY), Some("split"));
        s.set_int("volume", 40);
        s.save(&p).unwrap();
        save(&p, ViewMode::Merged).unwrap();
        let s = Settings::load(&p).unwrap();
        assert_eq!((s.str(KEY), s.int("volume")), (Some("merged"), Ok(Some(40))));
        std::fs::write(&p, "not json").unwrap();
        assert!(save(&p, ViewMode::Split).is_err());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "not json");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn screen_keys() {
        let two = [ServiceId::Netflix, ServiceId::Disney];
        let mut s = Screen::open(ViewMode::Merged, &two, None);
        assert!(s.choice);
        assert_eq!(s.key(Key::Right), None);
        assert_eq!(s.key(Key::Enter), Some(Action::Choose(ViewMode::Split)));
        assert_eq!(s.key(Key::Left), None);
        assert_eq!(s.key(Key::Enter), Some(Action::Choose(ViewMode::Merged)));
        assert_eq!(s.key(Key::Esc), Some(Action::Close));
        let mut one = Screen::open(ViewMode::Merged, &two[..1], None);
        assert!(!one.choice);
        assert_eq!(one.key(Key::Right), None);
        assert_eq!(one.key(Key::Enter), Some(Action::Close));
        assert_eq!(one.key(Key::Accounts), Some(Action::OpenAccounts));
        // The update switch: only when the screen has the row.
        assert_eq!(one.key(Key::Update), None);
        one.update_on = Some(true);
        assert_eq!(one.key(Key::Update), Some(Action::ToggleUpdate));
    }

    /// REQ-YT-191 (3): the arrows go between the 2 rows, `Enter` applies the one with the focus.
    #[test]
    fn members_row_keys() {
        let two = [ServiceId::Netflix, ServiceId::Disney];
        let mut s = Screen::open(ViewMode::Split, &two, Some(MembersOnly::Hide));
        assert_eq!(s.key(Key::Enter), Some(Action::Choose(ViewMode::Split)));
        for k in [Key::Down, Key::Right] {
            assert_eq!(s.key(k), None);
        }
        assert_eq!(s.key(Key::Enter), Some(Action::ChooseMembers(MembersOnly::Dim)));
        assert_eq!(s.focus, ViewMode::Split, "the other row keeps its focus");
        assert_eq!(s.key(Key::Left), None);
        assert_eq!(s.key(Key::Enter), Some(Action::ChooseMembers(MembersOnly::Hide)));
        assert_eq!(s.key(Key::Up), None);
        assert_eq!(s.key(Key::Enter), Some(Action::Choose(ViewMode::Split)));
        // Without the YouTube pages: the next row is the account hub.
        let mut s = Screen::open(ViewMode::Split, &two, None);
        assert_eq!((s.key(Key::Down), s.key(Key::Enter)), (None, Some(Action::OpenAccounts)));
        // One service: only this row.
        let mut s = Screen::open(ViewMode::Merged, &two[..1], Some(MembersOnly::Dim));
        assert_eq!((s.key(Key::Up), s.key(Key::Enter)), (None, Some(Action::ChooseMembers(MembersOnly::Dim))));
    }

    #[test]
    fn save_members_keeps_other_keys() {
        let d = std::env::temp_dir().join(format!("browse-settings-members-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("settings.json");
        save(&p, ViewMode::Split).unwrap();
        save_members(&p, MembersOnly::Dim).unwrap();
        let s = Settings::load(&p).unwrap();
        assert_eq!((s.str(KEY), s.members_only()), (Some("split"), MembersOnly::Dim));
        std::fs::write(&p, "not json").unwrap();
        assert!(save_members(&p, MembersOnly::Hide).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// From 720 up all the rows are in the window with no scrolling, as before.
    #[test]
    fn the_rows_fit_the_window() {
        for rows in 1..=4 {
            for h in [720.0, 1080.0, 2160.0] {
                let (top, k, content) = fit(h, rows);
                let used = GAP_TITLE * k + rows as f32 * (OPTION.y + (GAP_NAME + GAP_HINT + GAP_ROW) * k) + CLOSE.y + GAP_KEYS;
                assert!(top >= EDGE_TOP && top + used <= h - 20.0 && k > GAP_SCALE_MIN, "{rows} {h} {top} {k}");
                assert_eq!(content, h);
            }
        }
        assert_eq!(fit(1080.0, 3), (1080.0 * 0.22, 1.0, 1080.0));
    }

    /// All the rows of the screen: the title, 4 rows with a name, the close button.
    fn all_rows() -> Screen {
        let mut s = Screen::open(ViewMode::Merged, &[ServiceId::Netflix, ServiceId::Disney], Some(MembersOnly::Hide));
        s.update_on = Some(true);
        s
    }

    /// UX-SETTINGS-SHORT: the arrows go to every button and stop at the ends; `Esc` closes from each.
    #[test]
    fn the_focus_goes_to_every_row() {
        let mut s = all_rows();
        let want = [Action::Choose(ViewMode::Merged), Action::ChooseMembers(MembersOnly::Hide), Action::ToggleUpdate, Action::OpenAccounts, Action::Close];
        for a in want {
            assert_eq!((s.key(Key::Enter), s.key(Key::Esc)), (Some(a), Some(Action::Close)));
            assert_eq!(s.key(Key::Down), None);
        }
        assert_eq!(s.row, Row::Close);
        for a in want.iter().rev() {
            assert_eq!(s.key(Key::Enter), Some(*a));
            assert_eq!(s.key(Key::Up), None);
        }
        assert_eq!(s.row, Row::View);
    }

    /// One frame at `t` seconds in 1280 x `h`: the texts that are wholly in the window.
    fn frame(ctx: &egui::Context, s: &Screen, h: f32, t: f64, events: Vec<egui::Event>) -> (Vec<String>, Option<Action>) {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, h));
        let mut act = None;
        let mut full = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(t), events, ..Default::default() }, |ui| act = draw(ui, screen, s, ViewMode::Merged));
        full.textures_delta.clear();
        let texts = full.shapes.iter().filter_map(|c| match &c.shape {
            egui::Shape::Text(x) if c.clip_rect.intersect(screen).contains_rect(x.galley.rect.translate(x.pos.to_vec2())) => Some(x.galley.text().to_string()),
            _ => None,
        });
        (texts.collect(), act)
    }

    /// UX-SETTINGS-SHORT: in a low window each row is seen when the focus goes there, the wheel
    /// goes to the end too, and the close button takes a click there.
    #[test]
    fn a_low_window_scrolls() {
        let has = |t: &[String], x: &str| t.iter().any(|s| s.starts_with(x));
        for h in [400.0, 450.0] {
            let ctx = egui::Context::default();
            let mut s = all_rows();
            let mut t = 0.0;
            let mut settle = |s: &Screen, events: Vec<egui::Event>| {
                let mut out = frame(&ctx, s, h, t, events);
                for _ in 0..60 {
                    t += 0.016;
                    out = frame(&ctx, s, h, t, vec![]);
                }
                out.0
            };
            let seen = settle(&s, vec![]);
            assert!(has(&seen, "設定") && !has(&seen, "關閉"), "{h} {seen:?}");
            for (name, button, hint) in [("服務內容", "合併（", "合併："), ("會員專屬影片", "變暗顯示", "YouTube 頻道"), ("檢查新版", "開", "開："), ("登入與登出", "帳號中心", "A：開啟"), ("關閉", "關閉", "↑↓")] {
                let seen = settle(&s, vec![]);
                assert!([name, button, hint].iter().all(|x| has(&seen, x)), "{h} {name} {seen:?}");
                s.key(Key::Down);
            }
            for _ in 0..4 {
                s.key(Key::Up);
            }
            assert!(has(&settle(&s, vec![]), "設定"), "{h}: the title with the first row");
            // The mouse only.
            let wheel = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0.0, -2000.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: egui::Modifiers::NONE };
            let seen = settle(&s, vec![egui::Event::PointerMoved(Pos2::new(640.0, 200.0)), wheel]);
            assert!(has(&seen, "關閉") && has(&seen, "↑↓"), "{h} {seen:?}");
            let at = Pos2::new(640.0, h - EDGE_BOTTOM - GAP_KEYS - CLOSE.y / 2.0);
            let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            settle(&s, vec![egui::Event::PointerMoved(at)]);
            frame(&ctx, &s, h, 100.0, vec![press(true)]);
            assert_eq!(frame(&ctx, &s, h, 100.02, vec![press(false)]).1, Some(Action::Close), "{h}");
        }
    }
}
