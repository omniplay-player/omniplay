//! The settings screen and the display mode of the browse window (UX-MERGED-MODE, lead decision
//! 188, REQ-MSV-070). Design: `docs/design/UX-MERGED-MODE.md`.
//!
//! - `ViewMode` is saved in `settings.json` as `view_mode`: `"merged"` or `"split"`. No key:
//!   merged. A value that is not one of the two: merged, and one warning line (the value is not
//!   printed). A change is written at once; a failed write prints one warning and the screen
//!   still changes.
//! - The screen opens from the profile menu (設定檔) with the key `S` or its "設定（S）" button.
//!   It shows the choice only when two or more services are in the window.

use crate::service::ServiceId;
use crate::settings::Settings;
use crate::theme::services::{ACCENT, BG, DIM, FG, FONT_BODY, FONT_BUTTON, FONT_KEYS, FONT_TITLE, ITEM_BG, ITEM_RADIUS};
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::io;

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

/// The open screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Screen {
    /// The choice the keyboard focus is on.
    pub focus: ViewMode,
    /// Two or more services: the choice is shown.
    pub choice: bool,
    /// The 檢查新版 switch (`update_check`, REQ-XPL-037): Some(on) on Windows, None elsewhere (no row).
    pub update_on: Option<bool>,
}

/// A key of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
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
    Close,
    /// The 檢查新版 switch was pressed.
    ToggleUpdate,
    /// The 帳號中心 button was pressed (UX-ACCOUNT-HUB, REQ-MSV-086).
    OpenAccounts,
}

impl Screen {
    /// Open on `current`. `services`: the services in the window.
    pub fn open(current: ViewMode, services: &[ServiceId]) -> Screen {
        Screen { focus: current, choice: services.len() >= 2, update_on: None }
    }

    pub fn key(&mut self, k: Key) -> Option<Action> {
        match k {
            Key::Esc => Some(Action::Close),
            Key::Update if self.update_on.is_some() => Some(Action::ToggleUpdate),
            Key::Accounts => Some(Action::OpenAccounts),
            Key::Left if self.choice => {
                self.focus = ViewMode::Merged;
                None
            }
            Key::Right if self.choice => {
                self.focus = ViewMode::Split;
                None
            }
            Key::Enter if self.choice => Some(Action::Choose(self.focus)),
            Key::Enter => Some(Action::Close),
            _ => None,
        }
    }
}

const OPTION: Vec2 = Vec2::new(160.0, 56.0);
const OPTION_GAP: f32 = 16.0;
const CLOSE: Vec2 = Vec2::new(160.0, 44.0);

/// Draw the full-screen settings screen. `current` is the mode in use. Neutral colours, plain
/// text only.
pub fn draw(ui: &mut egui::Ui, area: Rect, s: &Screen, current: ViewMode) -> Option<Action> {
    let p = ui.painter_at(area);
    p.rect_filled(area, 0.0, BG);
    let cx = area.center().x;
    let mut y = area.top() + area.height() * 0.22;
    p.text(Pos2::new(cx, y), Align2::CENTER_CENTER, "設定", FontId::proportional(FONT_TITLE), FG);
    y += 64.0;
    let mut act = None;
    if s.choice {
        p.text(Pos2::new(cx, y), Align2::CENTER_CENTER, "服務內容的顯示", FontId::proportional(FONT_BODY), FG);
        y += 48.0;
        for (i, m) in [ViewMode::Merged, ViewMode::Split].into_iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(if i == 0 { cx - OPTION_GAP / 2.0 - OPTION.x } else { cx + OPTION_GAP / 2.0 }, y), OPTION);
            let resp = ui.interact(r, egui::Id::unique(("view-mode", i)), Sense::click());
            p.rect_filled(r, ITEM_RADIUS, if resp.hovered() { egui::Color32::from_gray(65) } else { ITEM_BG });
            if m == s.focus {
                p.rect_stroke(r, ITEM_RADIUS, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
            }
            let text = if m == current { format!("{}（使用中）", m.label()) } else { m.label().to_string() };
            p.text(r.center(), Align2::CENTER_CENTER, text, FontId::proportional(FONT_BUTTON), FG);
            if resp.clicked() {
                act = Some(Action::Choose(m));
            }
        }
        y += OPTION.y + 20.0;
        p.text(Pos2::new(cx, y), Align2::CENTER_CENTER, "合併：各服務的內容混在同一頁。拆開：每個服務各自一區。", FontId::proportional(FONT_KEYS), DIM);
        y += 48.0;
    }
    // Windows only: the switch of the update check (X1-WIN-AUTOUPDATE, REQ-XPL-037).
    if let Some(on) = s.update_on {
        p.text(Pos2::new(cx, y), Align2::CENTER_CENTER, "檢查新版", FontId::proportional(FONT_BODY), FG);
        y += 48.0;
        let r = Rect::from_center_size(Pos2::new(cx, y + OPTION.y / 2.0), OPTION);
        let resp = ui.interact(r, egui::Id::unique("update-check"), Sense::click());
        p.rect_filled(r, ITEM_RADIUS, if resp.hovered() { egui::Color32::from_gray(65) } else { ITEM_BG });
        p.text(r.center(), Align2::CENTER_CENTER, if on { "開" } else { "關" }, FontId::proportional(FONT_BUTTON), FG);
        if resp.clicked() {
            act = Some(Action::ToggleUpdate);
        }
        y += OPTION.y + 20.0;
        p.text(Pos2::new(cx, y), Align2::CENTER_CENTER, "開：啟動後每 24 小時查 1 次新版。U：開關", FontId::proportional(FONT_KEYS), DIM);
        y += 48.0;
    }
    // The account hub (UX-ACCOUNT-HUB): always there, whatever the services in the window.
    p.text(Pos2::new(cx, y), Align2::CENTER_CENTER, "登入與登出", FontId::proportional(FONT_BODY), FG);
    y += 48.0;
    let r = Rect::from_center_size(Pos2::new(cx, y + OPTION.y / 2.0), OPTION);
    let resp = ui.interact(r, egui::Id::unique("accounts-open"), Sense::click());
    p.rect_filled(r, ITEM_RADIUS, if resp.hovered() { egui::Color32::from_gray(65) } else { ITEM_BG });
    p.text(r.center(), Align2::CENTER_CENTER, "帳號中心", FontId::proportional(FONT_BUTTON), FG);
    if resp.clicked() {
        act = Some(Action::OpenAccounts);
    }
    y += OPTION.y + 20.0;
    p.text(Pos2::new(cx, y), Align2::CENTER_CENTER, "A：開啟", FontId::proportional(FONT_KEYS), DIM);
    y += 48.0;
    let r = Rect::from_center_size(Pos2::new(cx, y + CLOSE.y / 2.0), CLOSE);
    let resp = ui.interact(r, egui::Id::unique("view-mode-close"), Sense::click());
    p.rect_filled(r, ITEM_RADIUS, if resp.hovered() { egui::Color32::from_gray(65) } else { ITEM_BG });
    p.text(r.center(), Align2::CENTER_CENTER, "關閉（Esc）", FontId::proportional(FONT_BUTTON), FG);
    if resp.clicked() {
        act = Some(Action::Close);
    }
    let hint = if s.choice { "←→：選擇　Enter：套用　Esc：關閉" } else { "Esc：關閉" };
    p.text(Pos2::new(cx, r.bottom() + 36.0), Align2::CENTER_CENTER, hint, FontId::proportional(FONT_KEYS), DIM);
    act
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
        let mut s = Screen::open(ViewMode::Merged, &two);
        assert!(s.choice);
        assert_eq!(s.key(Key::Right), None);
        assert_eq!(s.key(Key::Enter), Some(Action::Choose(ViewMode::Split)));
        assert_eq!(s.key(Key::Left), None);
        assert_eq!(s.key(Key::Enter), Some(Action::Choose(ViewMode::Merged)));
        assert_eq!(s.key(Key::Esc), Some(Action::Close));
        let mut one = Screen::open(ViewMode::Merged, &two[..1]);
        assert!(!one.choice);
        assert_eq!(one.key(Key::Right), None);
        assert_eq!(one.key(Key::Enter), Some(Action::Close));
        assert_eq!(one.key(Key::Accounts), Some(Action::OpenAccounts));
        // The update switch: only when the screen has the row.
        assert_eq!(one.key(Key::Update), None);
        one.update_on = Some(true);
        assert_eq!(one.key(Key::Update), Some(Action::ToggleUpdate));
    }
}
