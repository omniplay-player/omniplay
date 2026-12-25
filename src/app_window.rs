//! Window identity shared by every omniplay window (REQ-CLI-065): app id `omniplay`, the
//! Orbit icon (REQ-CLI-064), the title and the start size.
//!
//! The icon PNG is built into the executable. The program never converts SVG at run time.

use std::sync::Arc;

use eframe::egui;

use crate::window_state::{Screen, State};

/// Wayland app id and X11 WM class. The installed `omniplay.desktop` has the same name
/// (`StartupWMClass`, REQ-CLI-066), so the desktop finds the icon from the app id.
pub const APP_ID: &str = "omniplay";

/// The window icon: 128 px, one of the 6 sizes of `tools/brand_icons.sh`.
const ICON_PNG: &[u8] = include_bytes!("../assets/icons/omniplay-128.png");

/// The icon as RGBA. `None` (with one log line) when the PNG does not decode.
fn icon() -> Option<Arc<egui::IconData>> {
    match image::load_from_memory_with_format(ICON_PNG, image::ImageFormat::Png) {
        Ok(img) => {
            let img = img.into_rgba8();
            let (width, height) = img.dimensions();
            Some(Arc::new(egui::IconData { rgba: img.into_raw(), width, height }))
        }
        Err(e) => {
            eprintln!("[ui] window icon: {e}");
            None
        }
    }
}

/// The viewport of a new omniplay window: app id, icon, `title`. Size from `saved` (the
/// remembered screen, REQ-UX-096), or from `theme::window_size` when `saved` is None. With `NFVIEW_UI_LAYOUT=1`: one line `[ui] window app_id=omniplay icon=<w>x<h>`.
pub fn viewport(title: impl Into<String>, saved: Option<&Screen>) -> egui::ViewportBuilder {
    let vp = egui::ViewportBuilder::default().with_app_id(APP_ID).with_title(title);
    let vp = match saved {
        None => vp.with_inner_size(crate::theme::window_size()),
        Some(s) => {
            let mut vp = vp.with_inner_size([s.w as f32, s.h as f32]);
            if let (Some(x), Some(y)) = (s.x, s.y) {
                vp = vp.with_position([x as f32, y as f32]);
            }
            match s.state {
                State::Normal => vp,
                State::Maximized => vp.with_maximized(true),
                State::Fullscreen => vp.with_fullscreen(true),
            }
        }
    };
    let icon = icon();
    if std::env::var("NFVIEW_UI_LAYOUT").is_ok_and(|v| v == "1") {
        let size = icon.as_ref().map_or_else(|| "none".to_string(), |i| format!("{}x{}", i.width, i.height));
        eprintln!("[ui] window app_id={APP_ID} icon={size}");
    }
    match icon {
        Some(icon) => vp.with_icon(icon),
        None => vp,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_decodes_square_rgba() {
        let i = icon().expect("icon decodes");
        assert_eq!((i.width, i.height), (128, 128));
        assert_eq!(i.rgba.len(), 128 * 128 * 4);
    }

    #[test]
    fn viewport_sets_app_id_and_icon() {
        let vp = viewport("t", None);
        assert_eq!(vp.app_id.as_deref(), Some(APP_ID));
        assert_eq!(vp.title.as_deref(), Some("t"));
        assert!(vp.icon.is_some());
    }
}
