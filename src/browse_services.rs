//! Remove and add back a service (M6, REQ-MSV-050 to 054).
//!
//! - The services of the browse window are the services that `omniplay browse` made, minus the
//!   removed ones. A removed service has `"enabled": false` in `services.json` (`svcconfig`).
//!   No file, or no `enabled` field: the service is in (REQ-MSV-054).
//! - Remove and add only change the `enabled` field (`svcconfig` keeps the other fields and
//!   writes a 0600 temporary file, then renames it). The login data files are not read or
//!   written (REQ-MSV-051).
//! - Screens (plain text and greys only, no service logo or colours):
//!   - The confirm screen of a removal says that the login data stays (REQ-MSV-051). `↑` `↓`
//!     pick another service, `Enter` removes, `Esc` cancels.
//!   - The add screen lists the removed services. `↑` `↓` move, `Enter` adds, `Esc` closes.
//!   - With every service removed, the home page shows a message and the add button
//!     (REQ-MSV-053); no error.
//! - A file that cannot be read or written: the screen stays open with a message, and nothing
//!   changes. The log names the error kind only.
//! - Logs: `service=<id> removed`, `service=<id> added`. No file content.

use crate::service::ServiceId;
use crate::svcconfig::ServicesConfig;
use crate::theme::services::{
    ACCENT, ADD_BUTTON_SIZE, BG, DIALOG_BUTTON_SIZE, DIM, FG, FOCUS_STROKE_W, FONT_BODY, FONT_BUTTON, FONT_EMPTY_HINT,
    FONT_EMPTY_TITLE, FONT_ERROR, FONT_ITEM, FONT_KEEP_LOGIN, FONT_KEYS, FONT_TITLE, ITEM_BG, ITEM_GAP, ITEM_H, ITEM_RADIUS,
    ITEM_W, REMOVE_BUTTON_W,
};
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// The message of a file that cannot be read or written.
pub const WRITE_FAILED: &str = "無法寫入服務設定檔，服務沒有改變。";
/// The sentence of the confirm screen (REQ-MSV-051).
pub const KEEP_LOGIN: &str = "登入資料保留，加回時不用重新登入。";
/// The label of the add button.
pub const ADD_LABEL: &str = "加入服務（A）";
/// The label of the remove button of a section.
pub const REMOVE_LABEL: &str = "移除這個服務（Del）";

/// The open screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dialog {
    /// Confirm the removal of `service`.
    Remove { service: ServiceId },
    /// The removed services; `focus` is an index into `ServiceSet::removed`.
    Add { focus: usize },
}

/// A change that the app applies to the page, the requests and the profile state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Removed(ServiceId),
    Added(ServiceId),
}

/// A key of the screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetKey {
    Up,
    Down,
    Enter,
    Esc,
}

/// What a click on a screen asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Confirm,
    Close,
    /// Add removed service `i`.
    Add(usize),
}

/// The services of the window and the open screen. The app prints `logs` (drained).
pub struct ServiceSet {
    /// Every service that `omniplay browse` made, in `ServiceId` order.
    all: Vec<ServiceId>,
    removed: BTreeSet<ServiceId>,
    /// `services.json`.
    path: PathBuf,
    pub dialog: Option<Dialog>,
    /// The message of a failed write, shown on the open screen.
    pub error: Option<&'static str>,
    pub logs: Vec<String>,
}

impl ServiceSet {
    /// The services of `all` with the `enabled` fields of `path`. A file that cannot be read:
    /// every service is in (the file is not written until a change).
    pub fn load(all: &[ServiceId], path: PathBuf) -> ServiceSet {
        let mut all = all.to_vec();
        all.sort();
        all.dedup();
        let mut logs = Vec::new();
        let cfg = ServicesConfig::load(&path).unwrap_or_else(|e| {
            logs.push(format!("services.json not read ({:?}); every service is in", e.kind()));
            ServicesConfig::default()
        });
        let removed: BTreeSet<ServiceId> = all.iter().copied().filter(|s| !cfg.enabled(*s)).collect();
        let names = |v: Vec<ServiceId>| if v.is_empty() { "-".to_string() } else { v.iter().map(|s| s.name()).collect::<Vec<_>>().join(",") };
        let enabled: Vec<ServiceId> = all.iter().copied().filter(|s| !removed.contains(s)).collect();
        logs.push(format!("services enabled={} removed={}", names(enabled), names(removed.iter().copied().collect())));
        ServiceSet { all, removed, path, dialog: None, error: None, logs }
    }

    /// The services in the window, in `ServiceId` order.
    pub fn enabled(&self) -> Vec<ServiceId> {
        self.all.iter().copied().filter(|s| !self.removed.contains(s)).collect()
    }

    /// The removed services, in `ServiceId` order.
    pub fn removed(&self) -> Vec<ServiceId> {
        self.removed.iter().copied().collect()
    }

    /// Open the confirm screen for `service`. False when a screen is open or the service is not
    /// in the window.
    pub fn open_remove(&mut self, service: ServiceId) -> bool {
        if self.dialog.is_some() || !self.enabled().contains(&service) {
            return false;
        }
        self.dialog = Some(Dialog::Remove { service });
        self.error = None;
        self.logs.push(format!("service={} remove confirm", service.name()));
        true
    }

    /// Open the add screen. False when a screen is open or no service is removed.
    pub fn open_add(&mut self) -> bool {
        if self.dialog.is_some() || self.removed.is_empty() {
            return false;
        }
        self.dialog = Some(Dialog::Add { focus: 0 });
        self.error = None;
        self.logs.push(format!("services add open count={}", self.removed.len()));
        true
    }

    pub fn close(&mut self) {
        if self.dialog.take().is_some() {
            self.error = None;
            self.logs.push("services screen closed".into());
        }
    }

    pub fn key(&mut self, k: SetKey) -> Option<Change> {
        let d = self.dialog.clone()?;
        match (d, k) {
            (_, SetKey::Esc) => {
                self.close();
                None
            }
            (Dialog::Remove { service }, SetKey::Up | SetKey::Down) => {
                let list = self.enabled();
                let i = list.iter().position(|s| *s == service).unwrap_or(0);
                let n = list.len().max(1);
                let j = if k == SetKey::Up { (i + n - 1) % n } else { (i + 1) % n };
                if let Some(&s) = list.get(j) {
                    self.dialog = Some(Dialog::Remove { service: s });
                }
                None
            }
            (Dialog::Add { focus }, SetKey::Up) => {
                self.dialog = Some(Dialog::Add { focus: focus.saturating_sub(1) });
                None
            }
            (Dialog::Add { focus }, SetKey::Down) => {
                self.dialog = Some(Dialog::Add { focus: (focus + 1).min(self.removed.len().saturating_sub(1)) });
                None
            }
            (Dialog::Remove { service }, SetKey::Enter) => self.set(service, false),
            (Dialog::Add { focus }, SetKey::Enter) => self.add(focus),
        }
    }

    pub fn click(&mut self, c: Click) -> Option<Change> {
        match (self.dialog.clone()?, c) {
            (_, Click::Close) => {
                self.close();
                None
            }
            (Dialog::Remove { service }, Click::Confirm) => self.set(service, false),
            (Dialog::Add { .. }, Click::Add(i)) => self.add(i),
            _ => None,
        }
    }

    fn add(&mut self, i: usize) -> Option<Change> {
        let service = self.removed().get(i).copied()?;
        self.set(service, true)
    }

    /// Write `enabled` of `service`. On success the screen closes and the change is returned.
    fn set(&mut self, service: ServiceId, on: bool) -> Option<Change> {
        let r = ServicesConfig::load(&self.path).and_then(|mut c| {
            c.set_enabled(service, on);
            c.save(&self.path)
        });
        let verb = if on { "added" } else { "removed" };
        if let Err(e) = r {
            self.error = Some(WRITE_FAILED);
            self.logs.push(format!("service={} not {verb}: services.json not written ({:?})", service.name(), e.kind()));
            return None;
        }
        if on {
            self.removed.remove(&service);
        } else {
            self.removed.insert(service);
        }
        self.dialog = None;
        self.error = None;
        self.logs.push(format!("service={} {verb}", service.name()));
        Some(if on { Change::Added(service) } else { Change::Removed(service) })
    }
}

// ---------------------------------------------------------------------------------------------
// Drawing (plain text and greys)

fn button(ui: &mut egui::Ui, r: Rect, text: &str) -> bool {
    ui.put(r, egui::Button::new(egui::RichText::new(text).size(FONT_BUTTON))).clicked()
}

/// The remove button of a home section, `x` from the left at line top `y`.
pub fn remove_button(ui: &mut egui::Ui, x: f32, y: f32, h: f32) -> egui::Response {
    ui.put(Rect::from_min_size(Pos2::new(x, y), Vec2::new(REMOVE_BUTTON_W, h)), egui::Button::new(REMOVE_LABEL))
}

/// The add button of the top bar. True when clicked.
pub fn add_button(ui: &mut egui::Ui, r: Rect) -> bool {
    ui.put(r, egui::Button::new(ADD_LABEL)).clicked()
}

/// The home page with every service removed (REQ-MSV-053): a message and the add button. True
/// when the button was clicked.
pub fn draw_empty(ui: &mut egui::Ui, area: Rect) -> bool {
    let p = ui.painter_at(area);
    let c = area.center();
    p.text(Pos2::new(c.x, c.y - 60.0), Align2::CENTER_CENTER, "沒有加入的服務。", FontId::proportional(FONT_EMPTY_TITLE), FG);
    p.text(Pos2::new(c.x, c.y - 24.0), Align2::CENTER_CENTER, "按 A 或下面的按鈕，把服務加回來。", FontId::proportional(FONT_EMPTY_HINT), DIM);
    button(ui, Rect::from_center_size(Pos2::new(c.x, c.y + 30.0), ADD_BUTTON_SIZE), ADD_LABEL)
}

/// Draw the open screen over `area` (full screen, like the profile menu).
pub fn draw(ui: &mut egui::Ui, area: Rect, set: &ServiceSet) -> Option<Click> {
    let d = set.dialog.as_ref()?;
    let p = ui.painter_at(area);
    p.rect_filled(area, 0.0, BG);
    let c = area.center();
    let mut click = None;
    let msg_at = |y: f32| Pos2::new(c.x, y);
    let below = match d {
        Dialog::Remove { service } => {
            p.text(msg_at(c.y - 110.0), Align2::CENTER_CENTER, format!("移除「{}」？", service.label()), FontId::proportional(FONT_TITLE), FG);
            p.text(msg_at(c.y - 60.0), Align2::CENTER_CENTER, "這個服務的分區與搜尋結果會消失。", FontId::proportional(FONT_BODY), DIM);
            p.text(msg_at(c.y - 28.0), Align2::CENTER_CENTER, KEEP_LOGIN, FontId::proportional(FONT_KEEP_LOGIN), FG);
            let keys = if set.enabled().len() > 1 { "Enter：移除　Esc：取消　↑ ↓：換服務" } else { "Enter：移除　Esc：取消" };
            p.text(msg_at(c.y + 6.0), Align2::CENTER_CENTER, keys, FontId::proportional(FONT_KEYS), DIM);
            if button(ui, Rect::from_center_size(Pos2::new(c.x - 90.0, c.y + 64.0), DIALOG_BUTTON_SIZE), "移除（Enter）") {
                click = Some(Click::Confirm);
            }
            if button(ui, Rect::from_center_size(Pos2::new(c.x + 90.0, c.y + 64.0), DIALOG_BUTTON_SIZE), "取消（Esc）") {
                click = Some(Click::Close);
            }
            c.y + 120.0
        }
        Dialog::Add { focus } => {
            let list = set.removed();
            let top = c.y - (list.len() as f32 * (ITEM_H + ITEM_GAP)) / 2.0;
            p.text(msg_at(top - 90.0), Align2::CENTER_CENTER, "加入服務", FontId::proportional(FONT_TITLE), FG);
            p.text(msg_at(top - 50.0), Align2::CENTER_CENTER, "↑ ↓：選擇　Enter：加入　Esc：關閉", FontId::proportional(FONT_KEYS), DIM);
            let mut y = top;
            for (i, s) in list.iter().enumerate() {
                let r = Rect::from_center_size(Pos2::new(c.x, y + ITEM_H / 2.0), Vec2::new(ITEM_W, ITEM_H));
                p.rect_filled(r, ITEM_RADIUS, ITEM_BG);
                p.text(r.center(), Align2::CENTER_CENTER, s.label(), FontId::proportional(FONT_ITEM), FG);
                if i == *focus {
                    p.rect_stroke(r, ITEM_RADIUS, Stroke::new(FOCUS_STROKE_W, ACCENT), StrokeKind::Outside);
                }
                if ui.interact(r, egui::Id::unique(("service-add", i)), Sense::click()).clicked() {
                    click = Some(Click::Add(i));
                }
                y += ITEM_H + ITEM_GAP;
            }
            if button(ui, Rect::from_center_size(Pos2::new(c.x, y + 30.0), DIALOG_BUTTON_SIZE), "關閉（Esc）") {
                click = Some(Click::Close);
            }
            y + 80.0
        }
    };
    if let Some(e) = set.error {
        p.text(msg_at(below), Align2::CENTER_CENTER, e, FontId::proportional(FONT_ERROR), FG);
    }
    click
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use serde_json::Value;
    use std::os::unix::fs::PermissionsExt;

    const NF: ServiceId = ServiceId::Netflix;
    const DS: ServiceId = ServiceId::Disney;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("browse-services-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d.join("omniplay/services.json")
    }

    fn json(p: &PathBuf) -> Value {
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    }

    /// REQ-MSV-054: no file, every service is in, and nothing is written at start.
    #[test]
    fn no_file_every_service_in() {
        let path = tmp("none");
        let s = ServiceSet::load(&[DS, NF], path.clone());
        assert_eq!(s.enabled(), vec![NF, DS]);
        assert!(s.removed().is_empty());
        assert!(!path.exists());
        assert_eq!(s.logs, vec!["services enabled=netflix,disney removed=-".to_string()]);
    }

    /// REQ-MSV-050, 051, 052, 054: remove writes `enabled: false` only (the profile stays), 0600;
    /// the next start has the service removed; add writes `enabled: true`.
    #[test]
    fn remove_then_add() {
        let path = tmp("rt");
        let mut cfg = ServicesConfig::default();
        cfg.set_profile(NF, "FAKEPRF-AAAA-0001");
        cfg.save(&path).unwrap();
        let mut s = ServiceSet::load(&[NF, DS], path.clone());
        assert!(!s.open_add(), "nothing removed");
        assert!(s.open_remove(DS));
        assert!(!s.open_remove(NF), "a screen is open");
        assert_eq!(s.key(SetKey::Enter), Some(Change::Removed(DS)));
        assert!(s.dialog.is_none());
        assert_eq!(s.enabled(), vec![NF]);
        assert_eq!(json(&path), serde_json::json!({"netflix": {"profile": "FAKEPRF-AAAA-0001"}, "disney": {"enabled": false}}));
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(s.logs.iter().any(|l| l == "service=disney removed"));
        // Next start.
        let mut s = ServiceSet::load(&[NF, DS], path.clone());
        assert_eq!(s.enabled(), vec![NF]);
        assert_eq!(s.removed(), vec![DS]);
        assert!(s.open_add());
        assert_eq!(s.key(SetKey::Enter), Some(Change::Added(DS)));
        assert_eq!(s.enabled(), vec![NF, DS]);
        assert_eq!(json(&path), serde_json::json!({"netflix": {"profile": "FAKEPRF-AAAA-0001"}, "disney": {"enabled": true}}));
        assert!(s.logs.iter().any(|l| l == "service=disney added"));
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    /// REQ-MSV-053: remove both, then the add screen lists both; Esc closes without a change.
    #[test]
    fn remove_all_and_keys() {
        let path = tmp("all");
        let mut s = ServiceSet::load(&[NF, DS], path.clone());
        assert!(s.open_remove(NF));
        s.key(SetKey::Down);
        assert_eq!(s.dialog, Some(Dialog::Remove { service: DS }));
        s.key(SetKey::Down);
        assert_eq!(s.dialog, Some(Dialog::Remove { service: NF }));
        s.key(SetKey::Up);
        assert_eq!(s.dialog, Some(Dialog::Remove { service: DS }));
        assert_eq!(s.key(SetKey::Esc), None);
        assert!(s.dialog.is_none() && !path.exists(), "cancel writes nothing");
        assert!(s.open_remove(NF));
        assert_eq!(s.click(Click::Confirm), Some(Change::Removed(NF)));
        assert!(s.open_remove(DS));
        assert_eq!(s.key(SetKey::Enter), Some(Change::Removed(DS)));
        assert!(s.enabled().is_empty());
        assert!(!s.open_remove(NF));
        assert!(s.open_add());
        assert_eq!(s.removed(), vec![NF, DS]);
        s.key(SetKey::Down);
        s.key(SetKey::Down);
        assert_eq!(s.dialog, Some(Dialog::Add { focus: 1 }));
        assert_eq!(s.key(SetKey::Enter), Some(Change::Added(DS)));
        assert!(s.open_add());
        assert_eq!(s.click(Click::Add(0)), Some(Change::Added(NF)));
        assert_eq!(s.enabled(), vec![NF, DS]);
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    /// A file that is not JSON is not overwritten: the screen stays with the message.
    #[test]
    fn bad_file_not_overwritten() {
        let path = tmp("bad");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "not json").unwrap();
        let mut s = ServiceSet::load(&[NF, DS], path.clone());
        assert_eq!(s.enabled(), vec![NF, DS]);
        assert!(s.open_remove(DS));
        assert_eq!(s.key(SetKey::Enter), None);
        assert_eq!(s.error, Some(WRITE_FAILED));
        assert_eq!(s.dialog, Some(Dialog::Remove { service: DS }));
        assert_eq!(s.enabled(), vec![NF, DS]);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not json");
        assert!(s.logs.iter().all(|l| !l.contains("not json")));
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }
}
