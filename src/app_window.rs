//! Window identity shared by every omniplay window (REQ-CLI-065): app id `omniplay`, the
//! Orbit icon (REQ-CLI-064), the title and the start size.
//!
//! The icon PNG is built into the executable. The program never converts SVG at run time.

use std::sync::Arc;

use eframe::egui;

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

/// The viewport of a new omniplay window: app id, icon, `title`, size from `theme::window_size`.
/// With `NFVIEW_UI_LAYOUT=1`: one line `[ui] window app_id=omniplay icon=<w>x<h>`.
pub fn viewport(title: impl Into<String>) -> egui::ViewportBuilder {
    let vp = egui::ViewportBuilder::default().with_app_id(APP_ID).with_title(title).with_inner_size(crate::theme::window_size());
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
        let vp = viewport("t");
        assert_eq!(vp.app_id.as_deref(), Some(APP_ID));
        assert_eq!(vp.title.as_deref(), Some("t"));
        assert!(vp.icon.is_some());
    }
}
