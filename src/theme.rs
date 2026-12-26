//! Style constants of every screen (REQ-STY-001, design: `docs/design/TD-UI-THEME.md`).
//!
//! One submodule per screen. Each submodule groups its constants as colors (顏色), font sizes
//! (字級), spacing (間距), corner radii (圓角) and fixed dimensions (尺寸). Names say the use,
//! not the value. The same value with two uses is two constants, so a later style task can change
//! one screen without changing another. Screens import the names they use; no screen defines its
//! own colors.
//!
//! The window size of every window comes from [`window_size`] (`OMNIPLAY_WINDOW_SIZE`, lead
//! decision 113).

use eframe::egui;

/// Default inner size of every window, in logical points.
pub const WINDOW_SIZE_DEFAULT: [f32; 2] = [1280.0, 720.0];

/// Inner size for a new window, in logical points: `OMNIPLAY_WINDOW_SIZE=<w>x<h>`, else 1280×720.
/// A value that does not parse is not used; stderr gets `window size: invalid <value>`.
pub fn window_size() -> [f32; 2] {
    match std::env::var("OMNIPLAY_WINDOW_SIZE") {
        Ok(v) => parse_window_size(&v).unwrap_or_else(|| {
            eprintln!("[ui] window size: invalid {v}");
            WINDOW_SIZE_DEFAULT
        }),
        Err(_) => WINDOW_SIZE_DEFAULT,
    }
}

/// `<w>x<h>` with positive integer sides, e.g. `1248x591`.
fn parse_window_size(v: &str) -> Option<[f32; 2]> {
    let (w, h) = v.trim().split_once(['x', 'X'])?;
    let w: u32 = w.parse().ok()?;
    let h: u32 = h.parse().ok()?;
    (w > 0 && h > 0 && w <= 16384 && h <= 16384).then_some([w as f32, h as f32])
}

/// On the first frame only: one stderr line `window inner=<w>x<h> ppp=<ppp>` (logical points), so
/// tests check the size the compositor gave, not the requested one.
pub fn log_window_inner(ctx: &egui::Context) {
    if ctx.cumulative_pass_nr() != 0 {
        return;
    }
    let s = ctx.content_rect().size();
    eprintln!("[ui] window inner={}x{} ppp={}", s.x.round(), s.y.round(), ctx.pixels_per_point());
}

/// Lowest window inner width of band 2 (REQ-STY 區間表).
pub const BAND_2_MIN: f32 = 1280.0;
/// Lowest window inner width of band 3.
pub const BAND_3_MIN: f32 = 1600.0;

/// Width band of a window inner width `w` in logical points: 1 (below 1280), 2 (1280 to 1599),
/// 3 (1600 and more). Each screen picks its values by band (lead decision 113, UX-STYLE-PLAYER).
pub const fn band(w: f32) -> u8 {
    if w < BAND_2_MIN {
        1
    } else if w < BAND_3_MIN {
        2
    } else {
        3
    }
}

#[cfg(test)]
mod tests {
    use super::{band, home, parse_window_size, player};

    #[test]
    fn window_size_parse() {
        assert_eq!(parse_window_size("1248x591"), Some([1248.0, 591.0]));
        assert_eq!(parse_window_size("1888X951"), Some([1888.0, 951.0]));
        for bad in ["abc", "", "1248", "1248x", "x591", "0x591", "1248x0", "-1x5", "12.5x9", "1248x591x2"] {
            assert_eq!(parse_window_size(bad), None, "{bad}");
        }
    }

    #[test]
    fn width_band() {
        for (w, b) in [(800.0, 1), (1248.0, 1), (1279.0, 1), (1279.9, 1), (1280.0, 2), (1366.0, 2), (1599.0, 2), (1600.0, 3), (1888.0, 3)] {
            assert_eq!(band(w), b, "{w}");
        }
    }

    /// REQ-STY-008: narrow values for band 1, wide for bands 2 and 3.
    #[test]
    fn player_bar_style() {
        let n = player::bar_style(1248.0);
        assert_eq!((n.button, n.edge_x, n.edge_bottom, n.gap, n.gap_panel), (35.0, 16.0, 24.0, 30.0, 54.0));
        assert_eq!((n.track_h, n.knob, n.font_time, n.font_title, n.back_edge), (3.0, 12.0, 12.8, 16.0, 24.0));
        for w in [1280.0, 1888.0] {
            let b = player::bar_style(w);
            assert_eq!((b.button, b.edge_x, b.edge_bottom, b.gap, b.gap_panel), (44.0, 20.0, 30.0, 38.0, 68.0));
            assert_eq!((b.track_h, b.knob, b.font_time, b.font_title, b.back_edge), (4.0, 15.0, 16.0, 20.0, 30.0));
        }
        assert_eq!(player::BAR_WIDE.height(), 114.0);
        assert_eq!(player::BAR_NARROW.height(), 91.0);
    }

    /// REQ-STY-007: narrow episode line values for band 1, wide for bands 2 and 3.
    #[test]
    fn detail_episode_band() {
        use super::detail::{ep_band, EP_NARROW, EP_WIDE};
        for (w, want) in [(1248.0, EP_NARROW), (1279.0, EP_NARROW), (1280.0, EP_WIDE), (1888.0, EP_WIDE)] {
            assert_eq!(ep_band(w), want, "{w}");
        }
        assert_eq!((EP_NARROW.still_w, EP_NARROW.still_h, EP_WIDE.still_w, EP_WIDE.still_h), (130.0, 73.0, 142.0, 80.0));
    }

    /// REQ-STY 區間表: cards n, left edge L, row title font and card radius per band; the card
    /// width formula; 16:9 cards; the row height.
    #[test]
    fn home_band_table() {
        for (w, n, l, font, radius) in [(1248.0, 4, 36.0, 18.0, 8.0), (1279.0, 4, 36.0, 18.0, 8.0), (1280.0, 5, 48.0, 24.0, 12.0), (1599.0, 5, 48.0, 24.0, 12.0), (1600.0, 6, 60.0, 24.0, 12.0), (1888.0, 6, 60.0, 24.0, 12.0)] {
            let b = home::band_style(w);
            assert_eq!((b.band, b.cards, b.left, b.font_row, b.radius_card), (band(w), n, l, font, radius), "{w}");
        }
        assert!((home::card_w(1248.0) - 284.25).abs() < 1e-3);
        assert!((home::card_w(1440.0) - 259.4).abs() < 1e-3);
        assert!((home::card_w(1888.0) - 285.5).abs() < 1e-3);
        assert!((home::row_h(1888.0) - (28.0 + 10.0 + 285.5 * 9.0 / 16.0 + 32.0)).abs() < 1e-3);
        assert!((home::row_h(1248.0) - (21.0 + 10.0 + 284.25 * 9.0 / 16.0 + 32.0)).abs() < 1e-3);
    }
}

pub mod browse {
    use eframe::egui::{self, Color32};

    // --- 顏色 ---
    // Neutral colours only (REQ-BRW-072). ACCENT is the same light grey as `ui.rs`.
    /// Focus rings, progress fill, selection stroke and text cursor (browse pages).
    pub const ACCENT: Color32 = Color32::from_gray(225);
    /// Page background (browse pages, panel fill, clear colour).
    pub const BG: Color32 = Color32::from_gray(18);
    /// Poster tile background while its image is not loaded.
    pub const TILE_BG: Color32 = Color32::from_gray(70);
    /// Secondary text (status lines, notes, hints).
    pub const DIM: Color32 = Color32::from_gray(160);
    /// Progress track under a poster tile.
    pub const TRACK: Color32 = Color32::from_gray(90);
    /// `set_style`: text selection background.
    pub const SELECTION_BG: Color32 = Color32::from_gray(90);
    /// `set_style`: inactive widget fill.
    pub const WIDGET_INACTIVE: Color32 = Color32::from_gray(55);
    /// `set_style`: hovered widget fill.
    pub const WIDGET_HOVERED: Color32 = Color32::from_gray(80);
    /// `set_style`: active (pressed) widget fill.
    pub const WIDGET_ACTIVE: Color32 = Color32::from_gray(105);
    /// `set_style`: window fill.
    pub const WINDOW_FILL: Color32 = Color32::from_gray(32);
    /// Next-episode transition screen: "重試"/"返回" button fill.
    pub const TRANSIT_BUTTON: Color32 = Color32::from_gray(55);
    /// Next-episode transition screen: hovered button fill.
    pub const TRANSIT_BUTTON_HOVER: Color32 = Color32::from_gray(80);
    /// Title band at the bottom of a poster tile.
    pub const TILE_BAND: Color32 = Color32::from_black_alpha(150);
    /// Placeholder tile of a row that is loading or failed.
    pub const ROW_PLACEHOLDER_BG: Color32 = Color32::from_gray(40);
    /// Notice box at the bottom of the page.
    pub const NOTICE_BG: Color32 = Color32::from_gray(45);

    // --- 字級 ---
    /// `status`: page status message (shared with `browse_details`).
    pub const FONT_STATUS: f32 = 20.0;
    /// `error_box`: load error message.
    pub const FONT_ERROR: f32 = 20.0;
    /// `error_box`: "重試（F5）" button label.
    pub const FONT_RETRY_BUTTON: f32 = 18.0;
    /// Transition screen: next episode name.
    pub const FONT_TRANSIT_TITLE: f32 = 26.0;
    /// Transition screen: play error message.
    pub const FONT_TRANSIT_ERROR: f32 = 18.0;
    /// Transition screen: "重試"/"返回" button labels.
    pub const FONT_TRANSIT_BUTTON: f32 = 17.0;
    /// Transition screen: key hint line.
    pub const FONT_TRANSIT_HINT: f32 = 14.0;
    /// Title text in the band of a poster tile.
    pub const FONT_TILE_TITLE: f32 = 15.0;
    /// Home section title (service name).
    pub const FONT_SECTION_TITLE: f32 = 22.0;
    /// Expired-login bar: the "登入已失效" text (UX-RELOGIN-VISIBLE).
    pub const FONT_EXPIRED_TITLE: f32 = 18.0;
    /// Expired-login bar: the cache fetch time and the service prompt, beside the title.
    pub const FONT_EXPIRED_NOTE: f32 = 15.0;
    /// Home section status line (loading, empty, error, login prompt).
    pub const FONT_SECTION_STATUS: f32 = 18.0;
    /// Expired-login bar "重新登入（L）" button label.
    pub const FONT_RELOGIN_BUTTON: f32 = 16.0;
    /// Home row rank and item count (debug line at the right).
    pub const FONT_ROW_COUNT: f32 = 13.0;
    /// Placeholder tile text of a row ("載入中…", "載入失敗").
    pub const FONT_ROW_PLACEHOLDER: f32 = 15.0;
    /// Search text field.
    pub const FONT_SEARCH_FIELD: f32 = 20.0;
    /// Search result group title (service name).
    pub const FONT_SEARCH_GROUP_TITLE: f32 = 22.0;
    /// Search group status line ("搜尋中…", "沒有結果", error).
    pub const FONT_SEARCH_STATUS: f32 = 18.0;
    /// Notice box text.
    pub const FONT_NOTICE: f32 = 17.0;

    // --- 間距 ---
    /// Left and right page margin (home rows, search).
    pub const MARGIN: f32 = 32.0;
    /// Gap between tiles.
    pub const GAP: f32 = 12.0;
    /// Space above the first home line (under the billboard) and below the last one.
    pub const PAGE_PAD: f32 = 12.0;

    // --- 圓角 ---
    /// Poster tile, its focus ring and row placeholder tile.
    pub const RADIUS_TILE: f32 = 4.0;
    /// Progress track and fill under a poster tile.
    pub const RADIUS_PROGRESS: f32 = 2.0;
    /// Transition screen buttons and their focus ring.
    pub const RADIUS_TRANSIT_BUTTON: f32 = 4.0;
    /// Notice box.
    pub const RADIUS_NOTICE: f32 = 6.0;

    // --- 尺寸 ---
    /// Top bar height, the same in every band (REQ-STY-002).
    pub const TOP_BAR: f32 = 80.0;
    /// Poster tile width (search results).
    pub const TILE_W: f32 = 240.0;
    /// Poster tile height (search results).
    pub const TILE_H: f32 = 135.0;
    /// Home section title line, and the status box of a section that is loading or failed.
    pub const SECTION_H: f32 = 36.0;
    /// Status box height of a home section that is loading or failed.
    pub const SECTION_BOX_H: f32 = 150.0;
    /// Search (M2): the status line of a group with no results.
    pub const SEARCH_STATUS_H: f32 = 48.0;
    /// `error_box`: retry button size.
    pub const RETRY_BUTTON: egui::Vec2 = egui::Vec2::new(140.0, 40.0);
    /// Transition screen: width of the "重試"/"返回" buttons.
    pub const TRANSIT_BUTTON_W: f32 = 150.0;
    /// Transition screen: height of the "重試"/"返回" buttons.
    pub const TRANSIT_BUTTON_H: f32 = 40.0;
    /// Home section title: width of the profile switch button.
    pub const PROFILE_BUTTON_W: f32 = 220.0;
    /// Expired-login bar (UX-RELOGIN-VISIBLE): the line under a section title, its height; the bar
    /// is 8 points lower, 4 above and 4 below.
    pub const EXPIRED_BAR_H: f32 = 52.0;
    /// Expired-login bar: the height of the bar itself.
    pub const EXPIRED_BAR_BOX_H: f32 = 44.0;
    /// Expired-login bar: "重新登入（L）" button size, at the right end of the bar.
    pub const EXPIRED_BUTTON: egui::Vec2 = egui::Vec2::new(144.0, 32.0);
    /// Expired-login bar: left and right padding inside the bar.
    pub const EXPIRED_PAD: f32 = 16.0;
    /// Expired-login bar: fill, plain grey (no service colour).
    pub const EXPIRED_BG: Color32 = Color32::from_gray(48);
    /// Expired-login bar: outline.
    pub const EXPIRED_EDGE: Color32 = Color32::from_gray(96);
    /// Expired-login bar: radius.
    pub const EXPIRED_RADIUS: f32 = 6.0;
    /// Search text field maximum width.
    pub const SEARCH_FIELD_MAX_W: f32 = 640.0;
    /// Search text field height.
    pub const SEARCH_FIELD_H: f32 = 36.0;
}

/// The loading screen while a title starts (REQ-UX-070, lead decision 132, design:
/// `docs/design/UX-LOADING.md`): opaque black, one neutral spinner in the centre, no text.
pub mod loading {
    use eframe::egui::Color32;
    use std::time::Duration;

    // --- 顏色 ---
    /// Screen background: black, opaque.
    pub const BG: Color32 = Color32::BLACK;
    /// Spinner arc: white (the service's brand red replaced by a neutral colour, REQ-UX-050).
    pub const SPINNER: Color32 = Color32::WHITE;

    // --- 尺寸 ---
    /// Spinner outer diameter, in points.
    pub const SPINNER_D: f32 = 56.0;
    /// Spinner line width, in points.
    pub const SPINNER_STROKE: f32 = 5.0;
    /// Length of the spinner arc, in degrees.
    pub const SPINNER_SWEEP: f32 = 270.0;

    // --- 動畫 ---
    /// One clockwise turn of the spinner, at a constant speed.
    pub const SPINNER_TURN: Duration = Duration::from_secs(1);
    /// Repaint interval while the loading screen shows.
    pub const FRAME: Duration = Duration::from_millis(16);
}

pub mod home {
    use eframe::egui::Color32;

    // --- 區間表 ---
    /// The values of one width band of the home page (REQ-STY 區間表, lead decision 113 point 7,
    /// design: `docs/design/UX-STYLE-HOME.md` 2). `cards`, `left`, `font_row` and `radius_card`
    /// come from the band table. `row_title_h` and `card_info_h` are "other values": narrow in
    /// band 1, wide in bands 2 and 3 (band 2 **[不確定]**, REQ-STY-003).
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Band {
        /// 1, 2 or 3 (`theme::band`).
        pub band: u8,
        /// Fully visible cards in a row (n).
        pub cards: usize,
        /// Left edge L: top bar padding left and right, row and section titles, first card.
        /// Band 2: **[不確定]**, REQ-STY-002.
        pub left: f32,
        /// Row title font size.
        pub font_row: f32,
        /// Card corner radius (also its focus ring). Band 2: **[不確定]**, REQ-STY-003.
        pub radius_card: f32,
        /// Row title line: the text is centred in it. Design value: the text height of the
        /// interface font at `font_row` (18: 21, 24: 28), so the gap to the cards is 10.
        pub row_title_h: f32,
        /// Open card: height under the picture (REQ-STY-005: narrow card 399 high, wide 407,
        /// less the 16:9 picture).
        pub card_info_h: f32,
    }

    /// Band 1 (below 1280), 2 (1280 to 1599), 3 (1600 and more).
    pub const BANDS: [Band; 3] = [
        Band { band: 1, cards: 4, left: 36.0, font_row: 18.0, radius_card: 8.0, row_title_h: 21.0, card_info_h: 159.0 },
        Band { band: 2, cards: 5, left: 48.0, font_row: 24.0, radius_card: 12.0, row_title_h: 28.0, card_info_h: 166.0 },
        Band { band: 3, cards: 6, left: 60.0, font_row: 24.0, radius_card: 12.0, row_title_h: 28.0, card_info_h: 166.0 },
    ];

    /// The band values for a window inner width `w`.
    pub const fn band_style(w: f32) -> Band {
        BANDS[super::band(w) as usize - 1]
    }

    /// Card width for a window inner width `w` (REQ-STY 卡片寬度的公式):
    /// (w − 2 L − gap (n − 1) − scrollbar) ÷ n. The height is 9/16 of it.
    pub const fn card_w(w: f32) -> f32 {
        let b = band_style(w);
        let n = b.cards as f32;
        let cw = (w - 2.0 * b.left - CARD_GAP * (n - 1.0) - SCROLLBAR_W) / n;
        if cw < 16.0 { 16.0 } else { cw }
    }

    /// Height of one home row for a window inner width `w`: the title line, the gap under it,
    /// the cards and the gap to the next row.
    pub const fn row_h(w: f32) -> f32 {
        band_style(w).row_title_h + ROW_TITLE_GAP + card_w(w) * 9.0 / 16.0 + ROW_GAP
    }

    // --- 顏色 ---
    // Neutral colours only (REQ-STY-001, REQ-UX-050). Brand colours of the web are white or grey here.
    /// Keyboard focus ring (bar items, billboard buttons, cards, card buttons): rgb(255, 255, 255).
    pub const FOCUS: Color32 = Color32::WHITE;
    /// Top bar before the page scrolls: top of the shade, rgba(0, 0, 0, 0.8), to clear at the bottom.
    pub const BAR_SHADE: Color32 = Color32::from_black_alpha(204);
    /// Top bar once the page scrolled down: rgb(0, 0, 0).
    pub const BAR_SCROLLED: Color32 = Color32::BLACK;
    /// Text of the top bar item of the page shown: rgb(255, 255, 255).
    pub const BAR_TEXT_SELECTED: Color32 = Color32::WHITE;
    /// Background of the top bar item of the page shown: rgba(255, 255, 255, 0.2).
    pub const BAR_BG_SELECTED: Color32 = Color32::from_rgba_premultiplied(51, 51, 51, 51);
    /// Text of the other top bar items: rgba(255, 255, 255, 0.7).
    pub const BAR_TEXT: Color32 = Color32::from_rgba_premultiplied(179, 179, 179, 179);
    /// Background of a top bar item under the mouse (design): rgba(255, 255, 255, 0.1).
    pub const BAR_BG_HOVER: Color32 = Color32::from_rgba_premultiplied(26, 26, 26, 26);
    /// Text of a disabled top bar or 瀏覽 menu item (design): rgba(255, 255, 255, 0.4).
    pub const BAR_TEXT_DISABLED: Color32 = Color32::from_rgba_premultiplied(102, 102, 102, 102);
    /// Background of the 瀏覽 menu.
    pub const MENU_BG: Color32 = Color32::from_gray(30);
    /// Tint of the billboard backdrop image.
    pub const BILLBOARD_TINT: Color32 = Color32::from_gray(170);
    /// Billboard background while the backdrop is not ready.
    pub const BILLBOARD_EMPTY: Color32 = Color32::from_gray(40);
    /// Dark shade at the left of the billboard (start of the gradient), so the text stays readable.
    pub const BILLBOARD_SHADE: Color32 = Color32::from_black_alpha(200);
    /// Background of a row arrow.
    pub const ARROW_BG: Color32 = Color32::from_black_alpha(170);
    /// Chevron of a row arrow that cannot scroll.
    pub const ARROW_DISABLED: Color32 = Color32::from_gray(90);
    /// Box behind a rank number.
    pub const RANK_BG: Color32 = Color32::from_black_alpha(190);
    /// Progress bar track, on the card and on the open card: rgb(128, 128, 128) (REQ-STY-004).
    pub const TRACK: Color32 = Color32::from_gray(128);
    /// Progress bar watched part: rgb(255, 255, 255) (REQ-STY-004, a brand colour on the web).
    pub const WATCHED: Color32 = Color32::WHITE;
    /// Background of the open card.
    pub const CARD_BG: Color32 = Color32::from_gray(24);
    /// Facts, episode line and progress text of the open card: rgb(188, 188, 188).
    pub const CARD_TEXT: Color32 = Color32::from_gray(188);
    /// Shadow of the open card: rgba(0, 0, 0, 0.75).
    pub const CARD_SHADOW: Color32 = Color32::from_black_alpha(191);
    /// Card picture background while the texture is not ready.
    pub const CARD_PIC_EMPTY: Color32 = Color32::from_gray(70);
    /// Fill of the round card buttons other than play: rgba(42, 42, 42, 0.6).
    pub const CARD_BTN_BG: Color32 = Color32::from_rgba_premultiplied(25, 25, 25, 153);
    /// Ring of the round card buttons other than play, not hovered.
    pub const CARD_BTN_RING: Color32 = Color32::from_gray(140);
    /// Icon of the round card buttons: rgb(255, 255, 255).
    pub const CARD_BTN_ICON: Color32 = Color32::WHITE;
    /// Play button of the open card: rgb(255, 255, 255), its icon rgb(0, 0, 0).
    pub const CARD_PLAY_BG: Color32 = Color32::WHITE;
    /// Play button of the open card under the mouse (design).
    pub const CARD_PLAY_HOVER: Color32 = Color32::from_gray(225);
    /// Icon of the play button.
    pub const CARD_PLAY_ICON: Color32 = Color32::BLACK;

    // --- 字級 ---
    /// Top bar items (REQ-STY-002).
    pub const FONT_BAR: f32 = 16.0;
    /// Billboard title.
    pub const FONT_BILLBOARD_TITLE: f32 = 34.0;
    /// Billboard synopsis.
    pub const FONT_BILLBOARD_SYNOPSIS: f32 = 17.0;
    /// Billboard buttons (播放, 更多資訊).
    pub const FONT_BILLBOARD_BUTTON: f32 = 18.0;
    /// Rank number on a card.
    pub const FONT_RANK: f32 = 30.0;
    /// Title on the card picture while the texture is not ready.
    pub const FONT_CARD_PIC_TITLE: f32 = 18.0;
    /// Facts, episode and progress lines of the open card (REQ-STY-005 資訊文字).
    pub const FONT_CARD_LINE: f32 = 16.0;

    // --- 間距 ---
    /// Left margin of the billboard text (REQ-UX-001 layout, unchanged).
    pub const MARGIN: f32 = 32.0;
    /// Space between two top bar items (REQ-STY-002).
    pub const BAR_GAP: f32 = 6.0;
    /// Top bar item padding left and right (REQ-STY-002).
    pub const BAR_ITEM_PAD_X: f32 = 16.0;
    /// Space between two cards of a row (REQ-STY-003).
    pub const CARD_GAP: f32 = 8.0;
    /// Web scrollbar width, kept in the card width formula (REQ-STY 卡片寬度的公式).
    pub const SCROLLBAR_W: f32 = 15.0;
    /// Space between the cards of a row and the title of the next row (REQ-STY-003).
    pub const ROW_GAP: f32 = 32.0;
    /// Space between a row title and its cards (REQ-STY-003).
    pub const ROW_TITLE_GAP: f32 = 10.0;
    /// Progress bar on a card: its bottom this far above the card bottom (REQ-STY-004: 0 to 3).
    pub const PROGRESS_BOTTOM: f32 = 2.0;
    /// Inner padding of the open card (design).
    pub const CARD_PAD: f32 = 16.0;
    /// Space between the buttons of the open card (REQ-STY-005).
    pub const CARD_BTN_GAP: f32 = 8.0;
    /// Inner padding of a round card button: the icon is 38 − 2 × 8 wide (REQ-STY-005).
    pub const CARD_BTN_PAD: f32 = 8.0;
    /// Space between the buttons and the first text line of the open card (design).
    pub const CARD_TEXT_GAP: f32 = 12.0;
    /// Line pitch of the open card text: 20.8 (REQ-STY-005 類型文字), rounded.
    pub const CARD_LINE_H: f32 = 21.0;
    /// Space between a round card button and its keyboard focus ring (UX-MYLIST).
    pub const CARD_FOCUS_GAP: f32 = 3.0;

    // --- 圓角 ---
    /// Top bar item, its background and its focus ring (REQ-STY-002).
    pub const RADIUS_BAR_ITEM: f32 = 24.0;
    /// Background of the 瀏覽 menu.
    pub const RADIUS_MENU: f32 = 4.0;
    /// Focus ring of a 瀏覽 menu item.
    pub const RADIUS_MENU_FOCUS: f32 = 4.0;
    /// Focus ring of a billboard button: the egui button radius (REQ-STY-010).
    pub const RADIUS_BILLBOARD_FOCUS: f32 = 2.0;
    /// Background of a row arrow.
    pub const RADIUS_ARROW: f32 = 4.0;
    /// Box behind a rank number.
    pub const RADIUS_RANK: f32 = 4.0;
    /// The open card, its shadow and the top corners of its picture (REQ-STY-005).
    pub const RADIUS_CARD: f32 = 6.0;

    // --- 尺寸 ---
    /// Top bar item height (REQ-STY-002: padding 10, line 24, padding 10).
    pub const BAR_ITEM_H: f32 = 44.0;
    /// Window buttons at the right end of the top bar (UX-CSD-TITLEBAR): width of one button.
    pub const WIN_BUTTON_W: f32 = 40.0;
    /// Space between the top bar items and the window buttons.
    pub const WIN_LEAD: f32 = 16.0;
    /// Width of the window edge that resizes the window (REQ-UX-102).
    pub const WIN_EDGE: f32 = 6.0;
    /// Length of a window corner that resizes both sides.
    pub const WIN_CORNER: f32 = 16.0;
    /// Width of one top bar text character that is not CJK, over the font size (design: the
    /// measured average of the item labels).
    pub const BAR_NARROW_CHAR: f32 = 0.35;
    /// Focus ring line width (REQ-STY-010).
    pub const FOCUS_W: f32 = 2.0;
    /// Height of the billboard on the home page.
    pub const BILLBOARD_H: f32 = 320.0;
    /// Height of an item of the 瀏覽 menu.
    pub const MENU_ITEM_H: f32 = 36.0;
    /// Width of the add button of M6 at the right end of the top bar.
    pub const ADD_BUTTON_W: f32 = 148.0;
    /// The add button with its gap (`add_rect`, the room it takes from the items).
    pub const ADD_W: f32 = ADD_BUTTON_W + BAR_GAP;
    /// Progress bar on a card: width over the card width (REQ-STY-004).
    pub const PROGRESS_W: f32 = 0.6;
    /// Progress bar height, on the card and on the open card (REQ-STY-004).
    pub const PROGRESS_H: f32 = 3.0;
    /// The round buttons of the open card (REQ-STY-005).
    pub const CARD_BTN: f32 = 38.0;
    /// The play button of the open card (REQ-STY-005).
    pub const CARD_PLAY: f32 = 34.0;
    /// Shadow of the open card: down this far (REQ-STY-005).
    pub const CARD_SHADOW_Y: i8 = 3;
    /// Shadow of the open card: blur width (REQ-STY-005).
    pub const CARD_SHADOW_BLUR: u8 = 10;
}

/// The play overlay of YouTube (`docs/design/Y-OVERLAY-PLAY.md` section 2). Its colours, buttons
/// and text lines are the ones of the open card (`home::CARD_*`).
pub mod overlay {
    /// The video width over the window width, and its limits.
    pub const VIDEO_W: f32 = 0.6;
    pub const VIDEO_MIN_W: f32 = 640.0;
    pub const VIDEO_MAX_W: f32 = 1152.0;
    /// The part under the video: the buttons and 3 text lines.
    pub const INFO_H: f32 = 145.0;
    /// The least space between the card and the edges of the content area.
    pub const MARGIN: f32 = 24.0;
    /// The buttons on the maximized overlay: the space to its top right corner.
    pub const MAX_BTN_EDGE: f32 = 16.0;
}

pub mod detail {
    use eframe::egui::Color32;

    // --- 顏色 ---
    // Neutral colours, the same values as in `browse.rs` (REQ-BRW-072).
    /// The watched part of the details progress bar.
    pub const ACCENT: Color32 = Color32::from_gray(225);
    /// Keyboard focus ring of every focusable element of the page (REQ-STY-010,
    /// `docs/design/UX-DETAIL-FOCUS.md`): the home page's white and line width, one rule for both
    /// pages.
    pub const FOCUS: Color32 = super::home::FOCUS;
    /// Secondary text: key hints, meta line, episode number, length, synopsis.
    pub const DIM: Color32 = Color32::from_gray(160);
    /// Unwatched part of the episode progress bar.
    pub const TRACK: Color32 = Color32::from_gray(90);
    /// Background of the details panel.
    pub const PANEL_BG: Color32 = Color32::from_gray(24);
    /// Dark layer over the page under the details panel.
    pub const SCRIM: Color32 = Color32::from_black_alpha(190);
    // Picture area at the top (UX-DETAIL-HERO, REQ-STY-006, 011, `docs/design/UX-DETAIL-HERO.md`).
    /// Fill of the picture area, seen when there is no backdrop image: rgb(0, 0, 0).
    pub const HERO_BG: Color32 = Color32::BLACK;
    /// The shade over the lower part of the picture (design 1.2): from its bottom up, a part of
    /// its height and the colour there. Opaque `PANEL_BG` at the bottom, so the picture and the
    /// info area meet without a line.
    pub const HERO_SHADE: [(f32, Color32); 3] = [
        (0.0, PANEL_BG),
        (0.25, Color32::from_rgba_unmultiplied_const(24, 24, 24, 153)),
        (0.60, Color32::TRANSPARENT),
    ];
    /// Round close button (REQ-STY-011 (5), design 1.5): fill, and under the mouse; the X.
    pub const CLOSE_BG: Color32 = PANEL_BG;
    pub const CLOSE_BG_HOVER: Color32 = Color32::from_gray(64);
    pub const CLOSE_ICON: Color32 = Color32::WHITE;
    // Episode lines (UX-DETAIL-EPROWS, REQ-STY-007, `docs/design/UX-DETAIL-EPROWS.md` 2).
    /// Background of the line of the current episode (REQ-UX-067); the other lines have none.
    pub const EP_BG_CURRENT: Color32 = Color32::from_gray(51);
    /// The 1-point line under every episode line, and over the first one.
    pub const EP_LINE: Color32 = Color32::from_gray(64);
    /// Episode number and synopsis text.
    pub const EP_SUB: Color32 = Color32::from_gray(210);
    /// Progress bar of a still: track and watched part (REQ-STY-007 (4)).
    pub const EP_TRACK: Color32 = Color32::from_gray(128);
    pub const EP_WATCHED: Color32 = Color32::WHITE;
    /// Dark corner of a still: rgba(23, 23, 23, 0.7), 0.5 at 10 %, clear at 25 %.
    pub const STILL_SHADE: [(f32, Color32); 3] = [
        (0.0, Color32::from_rgba_unmultiplied_const(23, 23, 23, 179)),
        (0.10, Color32::from_rgba_unmultiplied_const(23, 23, 23, 128)),
        (0.25, Color32::TRANSPARENT),
    ];
    /// Round play mark on a still under the mouse or the keyboard focus: rgba(30, 30, 20, 0.5).
    pub const EP_PLAY_BG: Color32 = Color32::from_rgba_unmultiplied_const(30, 30, 20, 128);
    pub const EP_PLAY_FG: Color32 = Color32::WHITE;
    /// Episode still placeholder when there is no image.
    pub const STILL_BG: Color32 = Color32::from_gray(70);
    // Button row, progress and info lines (UX-DETAIL-FILL, `docs/design/UX-DETAIL-FILL.md`).
    // Button values: `docs/qa/NF-OBS-TRAILER.md` item 23 (white play button, grey round buttons).
    /// Play button: fill and its text and triangle.
    pub const PLAY_BG: Color32 = Color32::WHITE;
    pub const PLAY_FG: Color32 = Color32::BLACK;
    /// Play button under the mouse.
    pub const PLAY_BG_HOVER: Color32 = Color32::from_gray(205);
    /// Round button (我的清單): fill rgba(42, 42, 42, 0.6), and under the mouse.
    pub const ROUND_BG: Color32 = Color32::from_rgba_unmultiplied_const(42, 42, 42, 153);
    pub const ROUND_BG_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(80, 80, 80, 200);
    /// Ring and icon of a round button.
    pub const ROUND_RING: Color32 = Color32::from_gray(170);
    pub const ROUND_ICON: Color32 = Color32::WHITE;
    /// Minutes text right of the details progress bar (REQ-UX-077).
    pub const PROGRESS_TEXT: Color32 = Color32::from_gray(210);
    /// Info lines (REQ-UX-078): year and kind text, the rating reason.
    pub const FACT: Color32 = Color32::from_gray(190);
    /// Frame of the quality mark and of the rating box.
    pub const BADGE_RING: Color32 = Color32::from_gray(150);

    // --- 字級 ---
    /// Title in the header.
    pub const FONT_TITLE: f32 = 32.0;
    /// Label of the play button (16px, NF-OBS-TRAILER item 23).
    pub const FONT_PLAY: f32 = 16.0;
    /// Minutes text of the progress line (REQ-UX-077).
    pub const FONT_PROGRESS: f32 = 16.0;
    /// Info lines: year, kind text, rating reason (REQ-UX-078).
    pub const FONT_FACT: f32 = 16.0;
    /// Quality mark and rating in their frames.
    pub const FONT_BADGE: f32 = 13.0;
    /// "第 N 季第 M 集：集名" over the synopsis (REQ-UX-067).
    pub const FONT_EP_HEAD: f32 = 18.0;
    /// Synopsis of the title.
    pub const FONT_SYNOPSIS: f32 = 16.0;
    /// "集數" heading (REQ-UX-013, REQ-STY-007).
    pub const FONT_HEADING: f32 = 24.0;
    /// Loading text of the season list and the episode list.
    pub const FONT_STATUS: f32 = 16.0;
    /// Season name (one season) and the season drop-down list (REQ-STY-007).
    pub const FONT_SEASON: f32 = 18.0;
    /// Episode number in an episode line.
    pub const FONT_EP_NUM: f32 = 24.0;
    /// Episode length in an episode line.
    pub const FONT_EP_LEN: f32 = 16.0;
    /// Episode title in an episode line.
    pub const FONT_EP_TITLE: f32 = 16.0;
    /// Episode synopsis in an episode line, and its line height.
    pub const FONT_EP_SYNOPSIS: f32 = 14.0;
    pub const EP_SYNOPSIS_LINE: f32 = 20.0;

    // --- 間距 ---
    /// Side margin of the panel content (and around the panel).
    pub const MARGIN: f32 = 32.0;
    /// Space between the buttons of the button row (REQ-UX-079).
    pub const BUTTON_GAP: f32 = 8.0;
    /// Space between the progress line and the button row, and between the title and the
    /// progress line (or the button row without one).
    pub const PROGRESS_GAP: f32 = 12.0;
    /// Space between the progress bar and its minutes text.
    pub const PROGRESS_TEXT_GAP: f32 = 12.0;
    /// Space between the parts of an info line, and between the 2 lines.
    pub const FACT_GAP: f32 = 8.0;
    pub const FACT_LINE_GAP: f32 = 6.0;
    /// Inner side space of the quality mark and of the rating box.
    pub const BADGE_PAD: f32 = 6.0;

    // --- 圓角 ---
    /// Details panel background, and the top corners of its picture area (REQ-STY-006).
    pub const RADIUS_PANEL: f32 = 6.0;
    /// Episode line background (current episode) and focus ring.
    pub const RADIUS_EP: f32 = 4.0;
    /// Play button (4px, NF-OBS-TRAILER item 23). Its focus ring: this plus `FOCUS_GAP`.
    pub const RADIUS_BUTTON_FOCUS: f32 = 4.0;
    /// Quality mark and rating box.
    pub const RADIUS_BADGE: f32 = 3.0;
    /// Episode still and its placeholder; the trailer thumbnail.
    pub const RADIUS_STILL: f32 = 4.0;
    /// Focus ring of the season drop-down list (UX-DETAIL-KEYNAV, `docs/design/UX-DETAIL-FOCUS.md`
    /// section 3): the egui button radius, as the billboard buttons; on its edge (no gap).
    pub const RADIUS_SEASON_FOCUS: f32 = 2.0;

    // --- 尺寸 ---
    /// Focus ring line width (REQ-STY-010): the home page's.
    pub const FOCUS_W: f32 = super::home::FOCUS_W;
    /// Space between the play button, a round button, a trailer item or 更多 and its focus ring:
    /// the home page's card buttons' (the white play button needs it to show the ring).
    pub const FOCUS_GAP: f32 = super::home::CARD_FOCUS_GAP;
    /// Space between the content area top and the panel (REQ-STY-006).
    pub const PANEL_TOP: f32 = 32.0;
    /// Left of the title, the progress line and the button row on the picture, from the panel's
    /// left (REQ-STY-011 (2)).
    pub const HERO_LEFT: f32 = 48.0;
    /// Title logo width, a part of the panel width (REQ-STY-006: 40 %); its height at most, a
    /// part of the picture height (design 1.4).
    pub const LOGO_W: f32 = 0.40;
    pub const LOGO_MAX_H: f32 = 0.40;
    /// Space under the title (logo or text) on the picture (REQ-STY-006).
    pub const TITLE_GAP: f32 = 24.0;
    /// Close button (REQ-STY-011 (5)): the outer box, its space from the panel's top and right,
    /// the circle diameter, the X (half its arm length, line width).
    pub const CLOSE_W: f32 = 36.0;
    pub const CLOSE_H: f32 = 40.0;
    pub const CLOSE_MARGIN: f32 = 16.0;
    pub const CLOSE_D: f32 = 36.0;
    pub const CLOSE_X: f32 = 7.0;
    pub const CLOSE_STROKE: f32 = 2.0;
    /// Play button: height and least width (124x40, NF-OBS-TRAILER item 23); the triangle and
    /// the side spaces.
    pub const BUTTON_H: f32 = 40.0;
    pub const PLAY_MIN_W: f32 = 124.0;
    pub const PLAY_ICON: f32 = 14.0;
    pub const PLAY_PAD: f32 = 18.0;
    /// Round button diameter (38, NF-OBS-TRAILER item 23).
    pub const ROUND: f32 = 38.0;
    /// Details progress bar (REQ-UX-077): width and height.
    pub const PROGRESS_W: f32 = 240.0;
    pub const PROGRESS_H: f32 = 4.0;
    /// Left column of the info area (REQ-UX-067): part of the content width. The right column
    /// (REQ-UX-012) starts `COL_GAP` right of it.
    pub const LEFT_COL: f32 = 0.62;
    pub const COL_GAP: f32 = 32.0;
    /// Right column lines: font, the space between them.
    pub const FONT_RIGHT: f32 = 15.0;
    pub const RIGHT_LINE_GAP: f32 = 10.0;
    /// One episode line (no space between 2 lines); it is also the scroll unit of the page.
    pub const EP_H: f32 = 136.0;
    /// Side padding of an episode line.
    pub const EP_PAD: f32 = 16.0;
    /// Space between the still and the title and synopsis.
    pub const EP_TEXT_GAP: f32 = 16.0;
    /// Title line top and synopsis top, from the line top.
    pub const EP_TITLE_TOP: f32 = 33.0;
    pub const EP_SYNOPSIS_TOP: f32 = 65.0;
    /// Right end of the length and of the synopsis, left of the line's right edge.
    pub const EP_TEXT_RIGHT: f32 = 69.0;
    /// Progress bar height at the bottom of a still.
    pub const EP_BAR_H: f32 = 4.0;
    /// Round play mark on a still: diameter, triangle height.
    pub const EP_PLAY: f32 = 40.0;
    pub const EP_PLAY_ICON: f32 = 16.0;
    /// "集數" heading line: space above it (from the info area), its height, space under it.
    pub const EP_HEAD_TOP: f32 = 32.0;
    pub const EP_HEAD_H: f32 = 35.0;
    pub const EP_HEAD_BOTTOM: f32 = 16.0;
    /// Space at the bottom of the scrolled page (the web client's 32 padding).
    pub const PAGE_BOTTOM: f32 = 32.0;
    /// Height of a status line in place of the episodes (loading, none).
    pub const EP_STATUS_H: f32 = 40.0;
    /// Height of the area of a load error and its retry button in place of the episodes.
    pub const EP_ERROR_H: f32 = 160.0;

    /// Episode line values that change with the width band (REQ-STY-007): band 1 narrow,
    /// bands 2 and 3 wide.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct EpBand {
        pub wide: bool,
        /// Number column width (the number centred in it).
        pub num_w: f32,
        /// Still width and height.
        pub still_w: f32,
        pub still_h: f32,
    }

    pub const EP_NARROW: EpBand = EpBand { wide: false, num_w: 50.0, still_w: 130.0, still_h: 73.0 };
    pub const EP_WIDE: EpBand = EpBand { wide: true, num_w: 55.0, still_w: 142.0, still_h: 80.0 };

    /// The episode line values for a window inner width `w`.
    pub const fn ep_band(w: f32) -> EpBand {
        if super::band(w) == 1 { EP_NARROW } else { EP_WIDE }
    }

    /// Panel and picture area values that change with the width band (REQ-STY-006, 011): band 1
    /// narrow, bands 2 and 3 wide.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Hero {
        pub wide: bool,
        /// Panel width (the web client's 850 and 917).
        pub panel_w: f32,
        /// Picture area height at that width (479 and 517).
        pub h: f32,
        /// Space between the button row bottom and the picture bottom.
        pub row_bottom: f32,
    }

    pub const HERO_NARROW: Hero = Hero { wide: false, panel_w: 850.0, h: 479.0, row_bottom: 64.0 };
    pub const HERO_WIDE: Hero = Hero { wide: true, panel_w: 917.0, h: 517.0, row_bottom: 66.0 };

    /// The panel and picture values for a window inner width `w`.
    pub const fn hero_band(w: f32) -> Hero {
        if super::band(w) == 1 { HERO_NARROW } else { HERO_WIDE }
    }

    impl Hero {
        /// The picture area height for a panel `w` wide: the web client's ratio (479 / 850, which
        /// gives 517 at 917), rounded.
        pub fn height(&self, w: f32) -> f32 {
            (w * HERO_NARROW.h / HERO_NARROW.panel_w).round()
        }
    }

    // --- 預告及更多資訊（UX-TRAILER-BTN, REQ-UX-072; web client values, `docs/qa/NF-OBS-TRAILER.md` item 23） ---
    /// Heading of the section.
    pub const FONT_TRAILER_HEADING: f32 = 24.0;
    /// Title under the thumbnail of an item.
    pub const FONT_TRAILER_TITLE: f32 = 16.0;
    /// Thumbnail of an item: 242x137.
    pub const TRAILER_W: f32 = 242.0;
    pub const TRAILER_H: f32 = 137.0;
    /// Heading line height (35 on the web client).
    pub const TRAILER_HEADING_H: f32 = 35.0;
    /// Space above the section, and between the heading and the item.
    pub const TRAILER_GAP: f32 = 12.0;
    /// Space between the thumbnail and its title, and the title line.
    pub const TRAILER_TITLE_GAP: f32 = 6.0;
    pub const TRAILER_TITLE_H: f32 = 22.0;
    /// One item: thumbnail, gap, title.
    pub const TRAILER_ITEM_H: f32 = TRAILER_H + TRAILER_TITLE_GAP + TRAILER_TITLE_H;
    /// The whole section with one row of items: gap, heading, gap, item.
    pub const TRAILER_SECTION_H: f32 = TRAILER_GAP + TRAILER_HEADING_H + TRAILER_GAP + TRAILER_ITEM_H;
    /// Items per row at most (UX-TRAILER-LIST, `docs/design/UX-TRAILER-LIST.md` 1.1: 3 × 242 + 2 ×
    /// 20 = 766, the web client's section is 769 wide), the space between columns, and between
    /// rows ([待觀察]: not recorded).
    pub const TRAILER_COLS: usize = 3;
    pub const TRAILER_COL_GAP: f32 = 20.0;
    pub const TRAILER_ROW_GAP: f32 = 16.0;
    /// The open season list (UX-DETAIL-KEYNAV): space between the drop-down button and the list,
    /// the list's inner space, the height of one season in it.
    pub const SEASON_MENU_GAP: f32 = 4.0;
    pub const SEASON_LIST_PAD: f32 = 6.0;
    pub const SEASON_ITEM_H: f32 = 32.0;
}

/// The "類似影片" section of the details page (UX-DETAIL-SIMILAR, `browse_similar`). Values:
/// `docs/design/UX-DETAIL-SIMILAR.md` section 1. Logical pixels.
pub mod similar {
    use eframe::egui::Color32;

    /// Space above the section (under the episode list, or the synopsis and trailer of a movie).
    pub const GAP_TOP: f32 = 32.0;
    /// Heading line ("類似影片", 22px) and the space under it: 32 + 12.
    pub const HEADING_LINE: f32 = 32.0;
    pub const HEADING_H: f32 = 44.0;
    pub const FONT_HEADING: f32 = 22.0;
    /// Cards per row, and the space between cards (across and down).
    pub const COLS: usize = 3;
    pub const CARD_GAP: f32 = 16.0;
    /// Card fill, and under the mouse.
    pub const CARD_BG: Color32 = Color32::from_gray(47);
    pub const CARD_BG_HOVER: Color32 = Color32::from_gray(64);
    pub const RADIUS_CARD: f32 = 4.0;
    /// Keyboard focus ring of a card (UX-DETAIL-KEYNAV, `docs/design/UX-DETAIL-FOCUS.md` section
    /// 3): the card's radius, on its edge (no gap; the cards are `CARD_GAP` apart). Colour and
    /// width: `detail::FOCUS`, `detail::FOCUS_W`.
    pub const RADIUS_CARD_FOCUS: f32 = RADIUS_CARD;
    /// Picture placeholder (as an episode still), and the title on it (16px).
    pub const THUMB_BG: Color32 = Color32::from_gray(70);
    pub const FONT_THUMB_TITLE: f32 = 16.0;
    /// Text at the top right of the picture: kind text or length (13px, white on a dark box).
    pub const FONT_CORNER: f32 = 13.0;
    pub const CORNER_BG: Color32 = Color32::from_black_alpha(170);
    pub const CORNER_MARGIN: f32 = 6.0;
    pub const CORNER_PAD: f32 = 6.0;
    pub const RADIUS_CORNER: f32 = 3.0;
    /// Inner side padding of the info line and synopsis.
    pub const SIDE_PAD: f32 = 12.0;
    /// Info line (rating box, quality box, year): space above it, its height.
    pub const INFO_PAD: f32 = 12.0;
    pub const FACT_ROW_H: f32 = 26.0;
    /// Synopsis: space above it, font, colour, rows kept (each `SYN_LINE_H` high).
    pub const SYN_GAP: f32 = 8.0;
    pub const FONT_SYNOPSIS: f32 = 14.0;
    pub const SYNOPSIS: Color32 = Color32::from_gray(210);
    pub const SYN_ROWS: usize = 4;
    pub const SYN_LINE_H: f32 = 20.0;
    /// Space under the synopsis rows.
    pub const CARD_PAD_BOTTOM: f32 = 12.0;
}

/// The "《系列名》選集" section of a movie's details page (UX-DETAIL-COLLECTION, REQ-UX-081,
/// `docs/design/UX-DETAIL-COLLECTION.md` section 3). The cards and the heading line are those of
/// `similar`; only the icon left of the heading is added.
pub mod collection {
    /// The neutral icon (2 stacked card outlines, not a service icon, REQ-UX-050): its box, the
    /// front card, the offset of the back card, the line and corner radius.
    pub const ICON_W: f32 = 24.0;
    pub const ICON_H: f32 = 20.0;
    pub const ICON_CARD_W: f32 = 20.0;
    pub const ICON_CARD_H: f32 = 14.0;
    pub const ICON_SHIFT: f32 = 4.0;
    pub const ICON_LINE: f32 = 1.5;
    pub const ICON_RADIUS: f32 = 2.0;
    /// Space between the icon and the heading text.
    pub const ICON_GAP: f32 = 10.0;
}

/// The "關於《片名》" section, the last of the details page, and the 更多 link of the right column
/// (UX-DETAIL-COLLECTION, REQ-UX-080, `docs/design/UX-DETAIL-COLLECTION.md` sections 2 and 4).
pub mod about {
    use eframe::egui::Color32;

    /// Space above the section, the heading line (24px, 35 high) and the space under it.
    pub const GAP_TOP: f32 = 32.0;
    pub const FONT_HEADING: f32 = 24.0;
    pub const HEADING_H: f32 = 35.0;
    pub const HEADING_GAP: f32 = 12.0;
    /// Space between the lines of the section (UX-DETAIL-LINKS): directors, writers, cast,
    /// genres, traits.
    pub const LINE_GAP: f32 = 10.0;
    /// The cast line: label grey 160 (`detail::DIM`), names white, wrapped, no row limit.
    pub const FONT_LINE: f32 = 15.0;
    pub const LABEL: Color32 = Color32::from_gray(160);
    /// The keyboard focus ring of 更多: its corner radius (a link, REQ-STY-010). Its space around
    /// the text is `detail::FOCUS_GAP`.
    pub const MORE_RING_RADIUS: f32 = 2.0;
}

/// The 類型 menu of the 節目 and 電影 pages (UX-NAV-GENRE, `docs/design/UX-NAV-GENRE.md` 3).
pub mod genre_menu {
    /// The button: its size, and the space between the heading and the button.
    pub const BTN_W: f32 = 104.0;
    pub const BTN_H: f32 = 32.0;
    pub const BTN_GAP: f32 = 24.0;
    /// The label of the button, in the font of the top bar.
    pub const FONT: f32 = 16.0;
    /// The menu: the space under the button, the size of an item, the items in a column. More
    /// items start a new column to the right.
    pub const MENU_GAP: f32 = 6.0;
    pub const ITEM_W: f32 = 200.0;
    pub const ITEM_H: f32 = 36.0;
    pub const COL_ITEMS: usize = 12;
    /// The space between the menu panel and its items.
    pub const PAD: f32 = 4.0;
}

/// The service switch of the 節目, 電影 and 我的清單 pages (UX-NAV-SVC-SWITCH,
/// `docs/design/UX-NAV-SVC-SWITCH.md` section 2). Logical points.
pub mod switch {
    use eframe::egui::Color32;

    /// The strip of the switch above the page: its height. The page starts under it.
    pub const STRIP_H: f32 = 56.0;
    /// The pill that holds the items: its height, corner radius, and the space round the items.
    pub const H: f32 = 40.0;
    pub const RADIUS: f32 = 20.0;
    pub const INSET: f32 = 4.0;
    /// An item: space left and right of its label, space between two items, label font.
    pub const PAD_X: f32 = 22.0;
    pub const GAP: f32 = 4.0;
    pub const FONT: f32 = 16.0;
    /// The line under the strip (the page edge): none, a plain colour for the separation.
    pub const LINE: Color32 = Color32::from_rgba_premultiplied(26, 26, 26, 26);
}

/// The YouTube pages (Y-UI, `docs/design/Y-UI.md` 3, 4): the left list, the card grid, the search
/// rows and the status text. Neutral greys only: no service colour, logo or font.
pub mod youtube {
    use eframe::egui::Color32;

    // --- 顏色 ---
    /// The left list panel.
    pub const NAV_BG: Color32 = Color32::from_gray(20);
    /// The open item of the left list, and the item under the mouse.
    pub const NAV_SELECTED: Color32 = Color32::from_gray(56);
    pub const NAV_HOVER: Color32 = Color32::from_gray(36);
    /// Label of an item of the left list.
    pub const NAV_TEXT: Color32 = Color32::from_gray(190);
    /// Picture box while the thumbnail is not there.
    pub const THUMB_BG: Color32 = Color32::from_gray(38);
    /// The length and count badge on a thumbnail.
    pub const BADGE_BG: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 200);
    /// The progress bar of a card picture: the watched part (neutral, REQ-BRW-072), the rest and the height.
    pub const PROGRESS_DONE: Color32 = Color32::from_gray(225);
    pub const PROGRESS_REST: Color32 = Color32::from_black_alpha(140);
    pub const PROGRESS_H: f32 = 3.0;
    /// Channel, views and age lines, the summary, and the status text.
    pub const TEXT_DIM: Color32 = Color32::from_gray(160);
    /// The line under the heading of a page (none: the colour of the page).
    pub const SEARCH_BG: Color32 = Color32::from_gray(30);

    // --- 字級 ---
    pub const FONT_NAV: f32 = 17.0;
    pub const FONT_HEAD: f32 = 26.0;
    pub const FONT_TITLE: f32 = 16.0;
    pub const FONT_META: f32 = 14.0;
    pub const FONT_BADGE: f32 = 13.0;
    pub const FONT_STATUS: f32 = 22.0;
    pub const FONT_HINT: f32 = 17.0;
    pub const FONT_SEARCH: f32 = 18.0;

    // --- 間距與尺寸 ---
    /// The left list: width, item height, the space round the items, corner radius.
    pub const NAV_W: f32 = 220.0;
    pub const NAV_ITEM_H: f32 = 48.0;
    pub const NAV_PAD: f32 = 12.0;
    pub const NAV_RADIUS: f32 = 10.0;
    /// The space at the left and the right of the page, between two cards, under a line of cards.
    pub const PAD: f32 = 32.0;
    pub const GAP: f32 = 20.0;
    pub const ROW_GAP: f32 = 24.0;
    /// The least card width: the column count is as many as fit.
    pub const CARD_MIN_W: f32 = 260.0;
    /// The heading line of a page, and of the search page (the field is in it).
    pub const HEAD_H: f32 = 64.0;
    /// Under the picture: 2 title lines, the channel line, the views and age line, and the gaps.
    pub const TEXT_H: f32 = 104.0;
    pub const TITLE_LINE_H: f32 = 21.0;
    pub const META_LINE_H: f32 = 19.0;
    pub const TEXT_TOP: f32 = 10.0;
    /// The corner radius of a picture and its focus ring.
    pub const RADIUS: f32 = 10.0;
    /// A search row: the picture width (16:9), the space between the picture and the text, the
    /// space under a row.
    pub const SEARCH_THUMB_W: f32 = 280.0;
    pub const SEARCH_GAP: f32 = 18.0;
    pub const SEARCH_ROW_GAP: f32 = 20.0;
    /// The search field: height, widest width.
    pub const SEARCH_H: f32 = 42.0;
    pub const SEARCH_MAX_W: f32 = 620.0;
    /// The length badge: the space inside it, the space to the picture edge, corner radius.
    pub const BADGE_PAD_X: f32 = 6.0;
    pub const BADGE_PAD_Y: f32 = 2.0;
    pub const BADGE_EDGE: f32 = 8.0;
    pub const BADGE_RADIUS: f32 = 4.0;
    /// The next page is asked for when the end of the page is less than this many card rows away.
    pub const MORE_ROWS: f32 = 1.5;
    /// One wheel notch scrolls this many points.
    pub const WHEEL_STEP: f32 = 80.0;
    /// A key press that moves the focus off screen scrolls by the card row.
    pub const BOTTOM_PAD: f32 = 32.0;

    // --- 首頁的標籤列（Y-HOME-CHIPS，`docs/design/Y-HOME-CHIPS.md`） ---
    /// The bar above the cards, a chip in it: height, corner radius, the space inside a chip and
    /// between two, the text. The space above the chips; the rest is under them.
    pub const CHIP_BAR_H: f32 = 60.0;
    pub const CHIP_TOP: f32 = 8.0;
    pub const CHIP_H: f32 = 36.0;
    pub const CHIP_RADIUS: f32 = 10.0;
    pub const CHIP_PAD_X: f32 = 14.0;
    pub const CHIP_GAP: f32 = 10.0;
    pub const FONT_CHIP: f32 = 15.0;
    /// The buttons at both ends of the bar.
    pub const CHIP_ARROW_W: f32 = 56.0;
    pub const CHIP_BG: Color32 = Color32::from_gray(44);
    pub const CHIP_HOVER: Color32 = Color32::from_gray(62);
    /// The selected chip and its text.
    pub const CHIP_SELECTED: Color32 = Color32::from_gray(235);
    pub const CHIP_SELECTED_TEXT: Color32 = Color32::from_gray(15);

    // --- 觀看頁（Y-WATCH-WEB-LAYOUT，`docs/design/Y-WATCH-WEB-LAYOUT.md` 第 2 節） ---
    /// The line with 返回 above the page.
    pub const WATCH_BACK_H: f32 = 48.0;
    /// The right column (the recommended videos): this part of the page width, between the least
    /// and the widest width; the width in a narrow window; the space between the columns.
    pub const WATCH_RIGHT_FRAC: f32 = 0.27;
    pub const WATCH_RIGHT_W: f32 = 380.0;
    pub const WATCH_RIGHT_MAX_W: f32 = 520.0;
    pub const WATCH_RIGHT_NARROW: f32 = 300.0;
    pub const WATCH_COL_GAP: f32 = 32.0;
    /// The player box is 16:9, at most this part of the column height, so the title shows.
    pub const WATCH_PLAYER_MAX_FRAC: f32 = 0.76;
    /// The picture of the channel.
    pub const WATCH_AVATAR: f32 = 40.0;
    /// The text of the description and the comments, and a link in it (#tag, timestamp): lighter
    /// and underlined.
    pub const WATCH_TEXT: Color32 = Color32::from_gray(215);
    pub const WATCH_LINK: Color32 = Color32::WHITE;
    /// The description box.
    pub const WATCH_BOX_BG: Color32 = Color32::from_gray(28);
    pub const WATCH_BOX_PAD: f32 = 16.0;
    pub const WATCH_BOX_RADIUS: f32 = 12.0;
    pub const WATCH_SECTION_GAP: f32 = 18.0;
    pub const WATCH_TITLE_FONT: f32 = 22.0;
    pub const WATCH_CHANNEL_FONT: f32 = 16.0;
    pub const WATCH_TEXT_FONT: f32 = 15.0;
    pub const WATCH_SMALL_FONT: f32 = 13.0;
    /// The line height of the description and the comments.
    pub const WATCH_TEXT_LINE_H: f32 = 22.0;
    /// The rows of the description before 更多.
    pub const WATCH_DESC_ROWS: usize = 3;
    /// A chapter card: the least width (as many as fit in a line), the space between two, the
    /// space inside, the height under the picture (time and 2 title lines).
    pub const WATCH_CHAPTER_MIN_W: f32 = 156.0;
    pub const WATCH_CHAPTER_GAP: f32 = 10.0;
    pub const WATCH_CHAPTER_PAD: f32 = 6.0;
    pub const WATCH_CHAPTER_TEXT_H: f32 = 70.0;
    /// The heading of the comments, and an entry of the sort menu in it.
    pub const WATCH_COMMENTS_H: f32 = 40.0;
    pub const WATCH_SORT_H: f32 = 30.0;
    pub const WATCH_COMMENT_GAP: f32 = 20.0;
    pub const WATCH_COMMENT_AVATAR: f32 = 36.0;
    /// The rows of a comment before 更多.
    pub const WATCH_COMMENT_ROWS: usize = 3;
    /// The next page of the comments is asked for when the end is less than this far away.
    pub const WATCH_COMMENT_MORE: f32 = 200.0;
    /// A related row: the picture, the space to the text, the space under the row.
    pub const WATCH_REL_W: f32 = 168.0;
    pub const WATCH_REL_H: f32 = 94.0;
    pub const WATCH_REL_GAP: f32 = 12.0;
    pub const WATCH_REL_RADIUS: f32 = 8.0;
    /// `↓` in the comments scrolls by this much.
    pub const WATCH_KEY_SCROLL: f32 = 120.0;
}

/// The 按照語言瀏覽 page (UX-NAV-LANG, `docs/design/UX-NAV-LANG.md` 2, 3): 2 menu buttons after
/// the heading (the first has the size of the 類型 button, `genre_menu`), and a grid of cards.
pub mod lang_grid {
    /// The space between the 2 buttons.
    pub const BTN_SPACE: f32 = 12.0;
    /// The width of the language button (the names are up to 6 characters).
    pub const LANGUAGE_BTN_W: f32 = 168.0;
}

/// The grid pages of Disney+ (UX-NAV-DSN-GRID, `docs/design/UX-NAV-DSN-GRID.md` section 3): the
/// tab bar over the cards, and the space between the card lines.
pub mod grid {
    /// The line of the tab bar: the tabs, and the space under them.
    pub const TABS_H: f32 = 56.0;
    /// A tab: height, space left and right of its label, space between two tabs, label font.
    pub const TAB_H: f32 = 36.0;
    pub const TAB_PAD_X: f32 = 18.0;
    pub const TAB_GAP: f32 = 8.0;
    pub const FONT_TAB: f32 = 16.0;
    /// The scroll buttons at the two ends of the bar when the tabs do not fit.
    pub const ARROW_W: f32 = 32.0;
    /// A click on a scroll button moves the tabs by this much.
    pub const ARROW_STEP: f32 = 240.0;
    /// The space under a line of cards (a home row has `ROW_GAP`, the title and its gap).
    pub const ROW_GAP: f32 = 16.0;
}

/// The person page (UX-DETAIL-LINKS, `docs/design/UX-DETAIL-LINKS.md` 3).
pub mod person {
    /// The heading (the person's name): space above, font, line height, space under.
    pub const HEAD_TOP: f32 = 16.0;
    pub const FONT_HEAD: f32 = 28.0;
    pub const HEAD_H: f32 = 44.0;
    pub const HEAD_GAP: f32 = 8.0;
}

pub mod profile {
    use eframe::egui::Color32;

    // Layout and values: `docs/design/UX-STYLE-PROFILE.md` (REQ-STY-009, 010). Every window size
    // uses the same values, the group centred: **[不確定]**, REQ-STY-009 (only 913×901 measured).

    // --- 顏色 ---
    /// Primary text: title, initials, badges, hovered or focused name, close label, error, PIN dialog.
    pub const FG: Color32 = Color32::WHITE;
    /// Profile name not hovered or focused, hint and busy text: rgba(255, 255, 255, 0.7).
    pub const NAME: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 179);
    /// PIN dialog hint text.
    pub const DIM: Color32 = Color32::from_gray(160);
    /// Border of the PIN field.
    pub const ACCENT: Color32 = Color32::from_gray(225);
    /// Full-screen background of the profile menu: rgb(0, 0, 0), no gradient.
    pub const BG: Color32 = Color32::BLACK;
    /// Profile button background under the mouse: rgba(255, 255, 255, 0.1).
    pub const BTN_HOVER_BG: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 26);
    /// Close button background (the 管理設定檔 style): rgba(0, 0, 0, 0.7).
    pub const CLOSE_BG: Color32 = Color32::from_black_alpha(179);
    /// Close button background under the mouse (design: visible on the black background).
    pub const CLOSE_HOVER_BG: Color32 = BTN_HOVER_BG;
    /// Avatar fill when there is no profile picture.
    pub const TILE_BG: Color32 = Color32::from_gray(70);
    /// Background of an avatar badge ("PIN 鎖", "兒童", "使用中"): rgba(0, 0, 0, 0.7).
    pub const BADGE_BG: Color32 = Color32::from_black_alpha(179);
    /// Dark layer behind the PIN dialog.
    pub const PIN_SCRIM: Color32 = Color32::from_black_alpha(160);
    /// Background of the PIN dialog.
    pub const PIN_PANEL_BG: Color32 = Color32::from_gray(36);
    /// Background of the PIN input field.
    pub const PIN_FIELD_BG: Color32 = Color32::from_gray(20);

    // --- 字級 ---
    /// Menu title (weight 700: the bold face when there is one).
    pub const FONT_TITLE: f32 = 32.0;
    /// First character of the name on an avatar without a picture.
    pub const FONT_INITIAL: f32 = 32.0;
    /// Avatar badge text.
    pub const FONT_BADGE: f32 = 11.0;
    /// Profile name under an avatar (weight 500: the regular face).
    pub const FONT_NAME: f32 = 14.0;
    /// Close button label (weight 500: the regular face).
    pub const FONT_CLOSE: f32 = 16.0;
    /// Key hint under the close row.
    pub const FONT_HINT: f32 = 14.0;
    /// Busy and error text under the hint.
    pub const FONT_STATUS: f32 = 16.0;
    /// Labels of the PIN dialog OK and cancel buttons.
    pub const FONT_BUTTON: f32 = 17.0;
    /// Title of the PIN dialog.
    pub const FONT_PIN_TITLE: f32 = 22.0;
    /// Mask characters in the PIN field.
    pub const FONT_PIN_MASK: f32 = 26.0;
    /// Hint or error message in the PIN dialog.
    pub const FONT_PIN_MSG: f32 = 17.0;

    // --- 間距 ---
    /// Gap between profile buttons, across and down.
    pub const GAP: f32 = 8.0;
    /// Padding inside a profile button (the avatar is at its top left + this).
    pub const BTN_PAD: f32 = 12.0;
    /// Avatar bottom to the name box (observed 913×901).
    pub const AVATAR_NAME_GAP: f32 = 11.0;
    /// Title bottom to the profile buttons (observed).
    pub const TITLE_GAP: f32 = 16.0;
    /// Profile buttons bottom to the close row (observed).
    pub const CLOSE_GAP: f32 = 36.0;
    /// Close button padding: top and bottom, left and right.
    pub const CLOSE_PAD: [f32; 2] = [6.0, 16.0];
    /// The group sits this much below the vertical centre (title y 363 at 913×901, observed).
    pub const GROUP_DROP: f32 = 40.0;
    /// Least space at the window sides and top.
    pub const EDGE: f32 = 24.0;
    /// Close row bottom to the hint centre, and hint centre to the status centre.
    pub const LINE_STEP: f32 = 28.0;
    /// Badge padding: left and right, top and bottom; inset from the avatar edge.
    pub const BADGE_PAD: [f32; 2] = [4.0, 1.0];
    pub const BADGE_INSET: f32 = 3.0;

    // --- 圓角 ---
    /// Profile button background and its focus ring.
    pub const RADIUS_BTN: f32 = 16.0;
    /// Avatar picture or fill.
    pub const RADIUS_AVATAR: f32 = 12.0;
    /// Close button (half its height: a pill).
    pub const RADIUS_CLOSE: f32 = 20.0;
    /// Avatar badge.
    pub const RADIUS_BADGE: f32 = 3.0;
    /// PIN dialog panel.
    pub const RADIUS_PIN_PANEL: f32 = 10.0;
    /// PIN input field fill and border.
    pub const RADIUS_PIN_FIELD: f32 = 6.0;

    // --- 尺寸 ---
    /// Profile button (width, height).
    pub const BTN: [f32; 2] = [96.0, 125.0];
    /// Side of the square avatar.
    pub const AVATAR: f32 = 72.0;
    /// Height of the name box.
    pub const NAME_H: f32 = 18.0;
    /// Height of the title box (line height 38.4).
    pub const TITLE_H: f32 = 38.0;
    /// Height of the close button.
    pub const CLOSE_H: f32 = 40.0;
    // The keyboard focus ring: `browse_home::focus_ring` with `home::FOCUS` and `home::FOCUS_W`.
}

pub mod services {
    use eframe::egui::{self, Color32};

    // --- 顏色 ---
    /// Text color of titles, item labels and errors on the services screens.
    pub const FG: Color32 = Color32::WHITE;
    /// Hint text color (key hints, secondary lines) on the services screens.
    pub const DIM: Color32 = Color32::from_gray(160);
    /// Focus ring color of the selected item in the add-service list.
    pub const ACCENT: Color32 = Color32::from_gray(225);
    /// Full-screen background of the remove/add service dialogs.
    pub const BG: Color32 = Color32::from_gray(18);
    /// Fill of one item in the add-service list.
    pub const ITEM_BG: Color32 = Color32::from_gray(45);

    // --- 字級 ---
    /// Label size of the buttons drawn by `browse_services::button`.
    pub const FONT_BUTTON: f32 = 17.0;
    /// First line of the empty home page ("沒有加入的服務。").
    pub const FONT_EMPTY_TITLE: f32 = 24.0;
    /// Second line of the empty home page (how to add a service back).
    pub const FONT_EMPTY_HINT: f32 = 18.0;
    /// Title of the remove and add dialogs.
    pub const FONT_TITLE: f32 = 30.0;
    /// Body line of the remove dialog (what disappears).
    pub const FONT_BODY: f32 = 18.0;
    /// KEEP_LOGIN line of the remove dialog.
    pub const FONT_KEEP_LOGIN: f32 = 20.0;
    /// Key hint line of the remove and add dialogs.
    pub const FONT_KEYS: f32 = 16.0;
    /// Service label in one add-service list item.
    pub const FONT_ITEM: f32 = 20.0;
    /// Error line under the dialogs (write failed).
    pub const FONT_ERROR: f32 = 18.0;

    // --- 間距 ---
    /// Vertical gap between items in the add-service list.
    pub const ITEM_GAP: f32 = 12.0;

    // --- 圓角 ---
    /// Corner radius of an add-service list item (fill and focus ring).
    pub const ITEM_RADIUS: f32 = 6.0;

    // --- 尺寸 ---
    /// Width of one item in the add-service list.
    pub const ITEM_W: f32 = 320.0;
    /// Height of one item in the add-service list.
    pub const ITEM_H: f32 = 48.0;
    /// Focus ring stroke width of the selected add-service item.
    pub const FOCUS_STROKE_W: f32 = 3.0;
    /// Width of the remove button of a home section (height comes from the caller).
    pub const REMOVE_BUTTON_W: f32 = 170.0;
    /// Size of the add button on the empty home page.
    pub const ADD_BUTTON_SIZE: egui::Vec2 = egui::Vec2::new(180.0, 44.0);
    /// Size of the dialog buttons (移除, 取消, 關閉).
    pub const DIALOG_BUTTON_SIZE: egui::Vec2 = egui::Vec2::new(150.0, 42.0);
}

pub mod relogin {
    use eframe::egui::{self, Color32};

    // --- 顏色 ---
    /// Dim overlay behind the re-login panel.
    pub const OVERLAY_BG: Color32 = Color32::from_black_alpha(200);
    /// Fill of the re-login panel.
    pub const PANEL_BG: Color32 = Color32::from_gray(32);
    /// Instruction line ("在終端機執行下面的指令…") of the re-login panel.
    pub const TEXT_BODY: Color32 = Color32::from_gray(200);
    /// Status line (checking, still not logged in) of the re-login panel.
    pub const TEXT_STATUS: Color32 = Color32::from_gray(160);

    // --- 字級 ---
    /// Title line ("請重新登入 <service>") of the re-login panel.
    pub const FONT_TITLE: f32 = 24.0;
    /// Instruction line of the re-login panel.
    pub const FONT_BODY: f32 = 17.0;
    /// Login command line (monospace) of the re-login panel.
    pub const FONT_COMMAND: f32 = 20.0;
    /// Status line of the re-login panel.
    pub const FONT_STATUS: f32 = 16.0;
    /// Label size of the 重新檢查 and 取消 buttons.
    pub const FONT_BUTTON: f32 = 17.0;

    // --- 間距 ---
    /// Left padding of the text and buttons inside the re-login panel.
    pub const PANEL_PAD_X: f32 = 32.0;
    /// Distance from the panel top to the center of the first text line.
    pub const PANEL_PAD_TOP: f32 = 36.0;
    /// Extra gap added after each text line (line pitch = font size + this).
    pub const LINE_GAP: f32 = 18.0;

    // --- 圓角 ---
    /// Corner radius of the re-login panel.
    pub const PANEL_RADIUS: f32 = 8.0;

    // --- 尺寸 ---
    /// Maximum width of the re-login panel.
    pub const PANEL_MAX_W: f32 = 640.0;
    /// Height of the re-login panel.
    pub const PANEL_H: f32 = 300.0;
    /// Line pitch of a step or note line (16 pt text) of a login method; the panel grows by it.
    pub const STEP_PITCH: f32 = 34.0;
    /// Size of the 重新檢查（Enter） button.
    pub const CHECK_BUTTON_SIZE: egui::Vec2 = egui::Vec2::new(180.0, 40.0);
    /// Size of the 取消（Esc） button.
    pub const CANCEL_BUTTON_SIZE: egui::Vec2 = egui::Vec2::new(140.0, 40.0);
}

pub mod player {
    use eframe::egui::{self, Color32};

    // --- 顏色 ---
    /// Neutral colours only (REQ-PLAY-115): dark grey bar, white text, light grey accent.
    /// Control bar background (`player_bar::draw_bar`) and the back button at rest (`draw_back`).
    pub const BAR_BG: Color32 = Color32::from_rgba_premultiplied(20, 20, 20, 225);
    /// Selection colour (`set_style`, the volume slider fill), outline and fill of the
    /// next-episode widgets.
    pub const ACCENT: Color32 = Color32::from_gray(225);
    /// Control bar icons and the back button arrow (REQ-STY-008).
    pub const ICON: Color32 = Color32::WHITE;
    /// Round fill of a control bar button under the mouse: rgba(255, 255, 255, 0.15).
    pub const BUTTON_HOVER_BG: Color32 = Color32::from_rgba_premultiplied(38, 38, 38, 38);
    /// Round fill of a control bar button while pressed: rgba(255, 255, 255, 0.3).
    pub const BUTTON_PRESS_BG: Color32 = Color32::from_rgba_premultiplied(77, 77, 77, 77);
    /// Progress track: the part not played (REQ-STY-008), rgb(128, 128, 128).
    pub const TRACK_BG: Color32 = Color32::from_gray(128);
    /// Progress track: the buffered part, rgb(211, 211, 211), from 0 to `View::buffered_end`
    /// (PLAY-BUFFER-BAR).
    pub const TRACK_BUFFERED: Color32 = Color32::from_gray(211);
    /// Progress track: the played part (a brand colour on the web, neutral here).
    pub const TRACK_PLAYED: Color32 = Color32::WHITE;
    /// Progress knob.
    pub const KNOB: Color32 = Color32::WHITE;
    /// Remaining time and title text.
    pub const BAR_TEXT: Color32 = Color32::WHITE;
    /// Back button under the mouse.
    pub const BACK_HOVER: Color32 = Color32::from_rgba_premultiplied(60, 60, 60, 235);
    /// `ui::set_style`: rail of the volume slider (inactive widget fill).
    pub const SLIDER_RAIL: Color32 = Color32::from_gray(90);
    /// `ui::set_style`: inactive widget fill (`bg_fill` overridden by `SLIDER_RAIL` afterwards).
    pub const WIDGET_INACTIVE_BG: Color32 = Color32::from_gray(55);
    /// `ui::set_style`: widget fill under the mouse.
    pub const WIDGET_HOVERED_BG: Color32 = Color32::from_gray(80);
    /// `ui::set_style`: widget fill while pressed.
    pub const WIDGET_ACTIVE_BG: Color32 = Color32::from_gray(105);
    /// `ui::set_style`: window fill.
    pub const WINDOW_FILL: Color32 = Color32::from_gray(32);
    /// `ui::draw_notice`: box behind the short message at the top of the video.
    pub const NOTICE_BG: Color32 = Color32::from_black_alpha(200);
    /// `ui::draw_e123`: box behind the E123 message and its buttons.
    pub const E123_BG: Color32 = Color32::from_black_alpha(200);
    /// `ui::draw_message`: box behind an error message on the video.
    pub const MESSAGE_BG: Color32 = Color32::from_black_alpha(200);
    /// `ui::wait_screen`: box behind the start-wait message.
    pub const WAIT_BG: Color32 = Color32::from_black_alpha(220);
    /// `ui::post_play_pass`: back button at rest.
    pub const POST_PLAY_BG: Color32 = Color32::from_gray(40);
    /// `ui::post_play_pass`: back button under the mouse.
    pub const POST_PLAY_HOVER: Color32 = Color32::from_gray(70);

    // --- 字級 ---
    /// `ui::draw_notice` message text.
    pub const FONT_NOTICE: f32 = 20.0;
    /// `player_keys::draw_speed_note`: the new speed in the middle of the video.
    pub const FONT_SPEED_NOTE: f32 = 28.0;
    /// `ui::draw_e123` message text.
    pub const FONT_E123: f32 = 22.0;
    /// `ui::draw_e123` retry and close button labels.
    pub const FONT_E123_BUTTON: f32 = 18.0;
    /// `ui::post_play_pass` back button text.
    pub const FONT_POST_PLAY: f32 = 18.0;
    /// `ui::draw_message` message text.
    pub const FONT_MESSAGE: f32 = 22.0;
    /// `ui::wait_screen` message text.
    pub const FONT_WAIT: f32 = 20.0;

    // --- 間距 ---
    /// Room between the lowest subtitle row and the top of the shown control bar (REQ-UX-026).
    pub const SUB_BAR_GAP: f32 = 8.0;
    /// Post-play back button: margin from the top left corner.
    pub const POST_PLAY_MARGIN: f32 = 16.0;
    /// Post-play back button: padding left and right of the arrow and text.
    pub const POST_PLAY_PAD: f32 = 12.0;
    /// `player_keys::draw_speed_note`: inner padding of the box (x, y).
    pub const SPEED_NOTE_PAD: egui::Vec2 = egui::Vec2::new(20.0, 12.0);
    /// `ui::draw_e123`: gap between the message and the buttons, and between the 2 buttons.
    pub const E123_GAP: f32 = 16.0;
    /// `ui::draw_e123`: inner padding of the box (x, y).
    pub const E123_PAD: egui::Vec2 = egui::Vec2::new(16.0, 12.0);

    // --- 圓角 ---
    /// Back button of the embedded player.
    pub const RADIUS_BACK: f32 = 6.0;
    /// The 2 bars of the pause icon.
    pub const RADIUS_PAUSE_ICON: f32 = 1.0;
    /// Front card outline of the episodes icon.
    pub const RADIUS_EPISODES_ICON: f32 = 1.0;
    /// `ui::draw_notice` box.
    pub const RADIUS_NOTICE: f32 = 6.0;
    /// `ui::draw_e123` box.
    pub const RADIUS_E123: f32 = 8.0;
    /// `ui::post_play_pass` back button.
    pub const RADIUS_POST_PLAY: f32 = 6.0;
    /// `ui::draw_message` box.
    pub const RADIUS_MESSAGE: f32 = 8.0;
    /// `ui::wait_screen` box.
    pub const RADIUS_WAIT: f32 = 8.0;

    // --- 尺寸 ---
    /// Post-play back button height.
    pub const POST_PLAY_HEIGHT: f32 = 40.0;
    /// Post-play back button: room for the arrow.
    pub const POST_PLAY_ARROW: f32 = 22.0;
    /// `ui::draw_e123`: size of the retry and close buttons.
    pub const E123_BUTTON: egui::Vec2 = egui::Vec2::new(170.0, 40.0);

    /// Control bar, progress bar and back button sizes of one width band (REQ-STY-008, design:
    /// `docs/design/UX-STYLE-PLAYER.md` 2). All in logical points.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct BarStyle {
        /// Button width and height (square). The back button has the same size.
        pub button: f32,
        /// Button row: distance from the window left and right.
        pub edge_x: f32,
        /// Button row: distance from its bottom to the window bottom.
        pub edge_bottom: f32,
        /// Gap between 2 buttons on the same side.
        pub gap: f32,
        /// Gap left of the audio and subtitle button.
        pub gap_panel: f32,
        /// Volume slider width.
        pub slider_w: f32,
        /// Gap between the mute button and the volume slider.
        pub slider_gap: f32,
        /// Progress track height.
        pub track_h: f32,
        /// Progress track and played fill corner radius (round ends).
        pub track_radius: f32,
        /// From the progress track centre down to the button row top.
        pub track_gap: f32,
        /// From the control bar top down to the progress track centre.
        pub bar_top_pad: f32,
        /// Extra click room above and below the progress track.
        pub track_hit: f32,
        /// Progress knob diameter.
        pub knob: f32,
        /// Remaining time font size.
        pub font_time: f32,
        /// Gap between the track right end and the remaining time.
        pub time_gap: f32,
        /// Title font size.
        pub font_title: f32,
        /// Back button: distance from the window left and top.
        pub back_edge: f32,
        /// Icon half width: icon shapes are drawn in units of this.
        pub icon: f32,
        /// Icon line width.
        pub icon_stroke: f32,
        /// "10" inside the back and forward 10 s icons.
        pub font_icon_10: f32,
        /// Corner radius of the speech bubble of the audio and subtitle icon.
        pub radius_bubble: f32,
    }

    impl BarStyle {
        /// Control bar height: bottom margin, buttons, track gap, room above the track.
        pub fn height(&self) -> f32 {
            self.edge_bottom + self.button + self.track_gap + self.bar_top_pad
        }
    }

    /// Narrow values (band 1, web 1248×591).
    pub const BAR_NARROW: BarStyle = BarStyle {
        button: 35.0,
        edge_x: 16.0,
        edge_bottom: 24.0,
        gap: 30.0,
        gap_panel: 54.0,
        slider_w: 88.0,
        slider_gap: 6.0,
        track_h: 3.0,
        track_radius: 1.5,
        track_gap: 19.0,
        bar_top_pad: 13.0,
        track_hit: 6.0,
        knob: 12.0,
        font_time: 12.8,
        time_gap: 13.0,
        font_title: 16.0,
        back_edge: 24.0,
        icon: 11.0,
        icon_stroke: 1.8,
        font_icon_10: 8.0,
        radius_bubble: 1.65,
    };

    /// Wide values (bands 2 and 3, web 1888×951).
    pub const BAR_WIDE: BarStyle = BarStyle {
        button: 44.0,
        edge_x: 20.0,
        edge_bottom: 30.0,
        gap: 38.0,
        gap_panel: 68.0,
        slider_w: 110.0,
        slider_gap: 8.0,
        track_h: 4.0,
        track_radius: 2.0,
        track_gap: 24.0,
        bar_top_pad: 16.0,
        track_hit: 8.0,
        knob: 15.0,
        font_time: 16.0,
        time_gap: 16.0,
        font_title: 20.0,
        back_edge: 30.0,
        icon: 14.0,
        icon_stroke: 2.2,
        font_icon_10: 10.0,
        radius_bubble: 2.1,
    };

    /// The control bar values for a window inner width `w`: narrow in band 1, wide in bands 2
    /// and 3 (lead decision, UX-STYLE-PLAYER 2).
    pub fn bar_style(w: f32) -> &'static BarStyle {
        if super::band(w) == 1 { &BAR_NARROW } else { &BAR_WIDE }
    }
}

pub mod player_menu {
    use eframe::egui::Color32;

    // --- 顏色 ---
    /// Audio and subtitle panel background.
    pub const PANEL_BG: Color32 = Color32::from_gray(32);
    /// Panel frame stroke.
    pub const FRAME_LINE: Color32 = Color32::from_gray(70);
    /// Highlighted (focused or hovered) item background.
    pub const HIGHLIGHT: Color32 = Color32::from_gray(70);
    /// Column head text ("音軌", "字幕").
    pub const HEAD_TEXT: Color32 = Color32::from_gray(170);
    /// "載入中…" row text while the subtitle list loads.
    pub const LOADING_TEXT: Color32 = Color32::from_gray(160);
    /// "台灣用語" switch text when it cannot be used.
    pub const DISABLED_TEXT: Color32 = Color32::from_gray(120);

    // --- 字級 ---
    /// Column head text.
    pub const FONT_HEAD: f32 = 14.0;
    /// Item text (track names).
    pub const FONT_ITEM: f32 = 16.0;
    /// "載入中…" row text.
    pub const FONT_LOADING: f32 = 16.0;
    /// "台灣用語" switch text.
    pub const FONT_SWITCH: f32 = 15.0;

    // --- 間距 ---
    /// Panel bottom: this far above the panel button.
    pub const ANCHOR_GAP: f32 = 6.0;
    /// Inner margin and stroke of the panel frame.
    /// Inner margin of the panel frame (also in the list height limit).
    pub const PAD: f32 = 8.0;
    /// Free space between the window top and a full-height panel.
    pub const TOP_GAP: f32 = 16.0;
    /// Space after each column (between the audio and subtitle columns).
    pub const COLUMN_GAP: f32 = 8.0;

    // --- 圓角 ---
    /// Panel frame.
    pub const RADIUS_PANEL: f32 = 4.0;
    /// Highlighted item background.
    pub const RADIUS_HIGHLIGHT: f32 = 3.0;

    // --- 尺寸 ---
    /// Width of one column item.
    pub const ITEM_W: f32 = 180.0;
    /// Width of one speed menu item (UX-SPEED): `✓ 1.25 倍` and its margins.
    pub const SPEED_ITEM_W: f32 = 120.0;
    /// Width of one quality menu item (Y-QUALITY-MENU): `✓ 1080p` and its margins.
    pub const QUALITY_ITEM_W: f32 = 120.0;
    /// Height of one column item (also the column head and the "台灣用語" switch).
    pub const ITEM_H: f32 = 28.0;
    /// Stroke width of the panel frame (also in the list height limit).
    pub const STROKE: f32 = 1.0;
}

/// Right-click menus (REQ-UX-073, design: `docs/design/UX-CONTEXT-MENU-BROWSE.md` 3). The
/// same look as the 瀏覽 menu (`home::MENU_*`) and the player panel frame
/// (`player_menu::FRAME_LINE`); neutral colours only.
pub mod context_menu {
    use eframe::egui::Color32;

    // --- 顏色 ---
    /// Menu background: rgb(30, 30, 30), as the 瀏覽 menu.
    pub const BG: Color32 = Color32::from_gray(30);
    /// Menu frame: rgb(70, 70, 70), as the player panel frame.
    pub const FRAME_LINE: Color32 = Color32::from_gray(70);
    /// Item text: rgb(255, 255, 255).
    pub const TEXT: Color32 = Color32::WHITE;
    /// Background of the item under the mouse: rgba(255, 255, 255, 0.1), as a top bar item.
    pub const HOVER_BG: Color32 = Color32::from_rgba_premultiplied(26, 26, 26, 26);
    /// Keyboard focus ring of an item: rgb(255, 255, 255) (REQ-STY-010).
    pub const FOCUS: Color32 = Color32::WHITE;

    // --- 字級 ---
    /// Item text, as the top bar items.
    pub const FONT_ITEM: f32 = 16.0;

    // --- 間距 ---
    /// Frame to the items, as the 瀏覽 menu background.
    pub const PAD: f32 = 4.0;
    /// Item text padding left and right, as a top bar item.
    pub const PAD_X: f32 = 16.0;

    // --- 圓角 ---
    /// Menu background and frame, as the 瀏覽 menu.
    pub const RADIUS: f32 = 4.0;
    /// Item hover background and focus ring, as a 瀏覽 menu item.
    pub const RADIUS_ITEM: f32 = 4.0;

    // --- 尺寸 ---
    /// Item height, as a 瀏覽 menu item.
    pub const ITEM_H: f32 = 36.0;
    /// Least item width, as a 瀏覽 menu item.
    pub const MIN_W: f32 = 180.0;
    /// Focus ring line width (REQ-STY-010).
    pub const FOCUS_W: f32 = 2.0;
    /// Frame line width.
    pub const STROKE: f32 = 1.0;
}

pub mod player_next {
    use eframe::egui::{self, Color32};

    // --- 顏色 ---
    /// Episode panel background.
    pub const PANEL_BG: Color32 = Color32::from_gray(32);
    /// Panel and prompt stroke, highlighted episode row.
    pub const LINE: Color32 = Color32::from_gray(70);
    /// Secondary text: next season, runtimes, key hint, prompt detail.
    pub const DIM: Color32 = Color32::from_gray(160);
    /// `flat_button` at rest (countdown and prompt buttons).
    pub const BUTTON_BG: Color32 = Color32::from_gray(55);
    /// `flat_button` under the mouse.
    pub const BUTTON_HOVER: Color32 = Color32::from_gray(80);
    /// Still-watching prompt background.
    pub const PROMPT_BG: Color32 = Color32::from_black_alpha(230);

    // --- 字級 ---
    /// `flat_button` label.
    pub const FONT_FLAT_BUTTON: f32 = 17.0;
    /// Episode panel head ("選集　<season>").
    pub const FONT_PANEL_HEAD: f32 = 18.0;
    /// Episode panel head note ("之後：<next season>").
    pub const FONT_PANEL_NOTE: f32 = 14.0;
    /// Episode row number and title.
    pub const FONT_EPISODE: f32 = 16.0;
    /// Episode row runtime.
    pub const FONT_RUNTIME: f32 = 14.0;
    /// Key hint below the episode list.
    pub const FONT_HINT: f32 = 13.0;
    /// Still-watching prompt title.
    pub const FONT_PROMPT_TITLE: f32 = 24.0;
    /// Still-watching prompt detail line.
    pub const FONT_PROMPT_TEXT: f32 = 15.0;

    // --- 間距 ---
    /// Episode panel inner margin.
    pub const PANEL_PAD: f32 = 8.0;
    /// Space between the episode list and the key hint.
    pub const HINT_GAP: f32 = 4.0;
    /// Countdown: gap between the "觀看片尾" and "下一集" buttons.
    pub const COUNTDOWN_GAP: f32 = 12.0;

    // --- 圓角 ---
    /// `flat_button` fill and outline.
    pub const RADIUS_BUTTON: f32 = 4.0;
    /// Episode panel frame.
    pub const RADIUS_PANEL: f32 = 4.0;
    /// Highlighted episode row.
    pub const RADIUS_ITEM: f32 = 3.0;
    /// Countdown fill inside the "下一集" button (`CornerRadius::same`).
    pub const RADIUS_COUNTDOWN_FILL: u8 = 1;
    /// Still-watching prompt box and outline.
    pub const RADIUS_PROMPT: f32 = 8.0;

    // --- 尺寸 ---
    /// Episode panel head row size.
    pub const PANEL_HEAD: egui::Vec2 = egui::Vec2::new(380.0, 30.0);
    /// Episode panel row size.
    pub const PANEL_ITEM: egui::Vec2 = egui::Vec2::new(380.0, 32.0);
    /// Countdown: width of the "觀看片尾" button.
    pub const COUNTDOWN_WATCH_W: f32 = 150.0;
    /// Countdown: width of the "下一集" button.
    pub const COUNTDOWN_NEXT_W: f32 = 170.0;
    /// Countdown: height of both buttons.
    pub const COUNTDOWN_H: f32 = 40.0;
    /// Still-watching prompt box size.
    pub const PROMPT_SIZE: egui::Vec2 = egui::Vec2::new(420.0, 170.0);
    /// Still-watching prompt: width of each button.
    pub const PROMPT_BUTTON_W: f32 = 150.0;
    /// Still-watching prompt: height of each button.
    pub const PROMPT_BUTTON_H: f32 = 40.0;
}

/// 「跳過片頭」按鈕（UX-SKIP，REQ-UX-030）。只用中性色（REQ-UX-050），和 `player_next` 的按鈕同一組灰階。
pub mod player_skip {
    use eframe::egui::{self, Color32};

    // --- 顏色 ---
    /// Button at rest (`player_next::BUTTON_BG`).
    pub const BG: Color32 = Color32::from_gray(55);
    /// Button under the mouse (`player_next::BUTTON_HOVER`).
    pub const HOVER: Color32 = Color32::from_gray(80);
    /// Outline: the button takes `Enter` (`player::ACCENT`).
    pub const ACCENT: Color32 = Color32::from_gray(225);
    /// Label.
    pub const TEXT: Color32 = Color32::WHITE;

    // --- 字級 ---
    pub const FONT: f32 = 17.0;

    // --- 尺寸與間距 ---
    /// Button size.
    pub const SIZE: egui::Vec2 = egui::Vec2::new(180.0, 40.0);
    /// Size of the recap button (UX-SKIP-RECAP-NF): the same height, wide enough for its label.
    pub const SIZE_RECAP: egui::Vec2 = egui::Vec2::new(228.0, 40.0);
    /// Size of the ad skip button and of its countdown (Y-ADS-PLAY, design section 4).
    pub const SIZE_AD: egui::Vec2 = egui::Vec2::new(180.0, 40.0);
    /// Label of the ad countdown: `BAR_TEXT` without alpha.
    pub const COUNTDOWN_TEXT: Color32 = Color32::from_gray(179);
    /// Padding of the ad badge on the control bar: left and right, top and bottom.
    pub const AD_BADGE_PAD: egui::Vec2 = egui::Vec2::new(8.0, 2.0);
    /// Gap between the parts of the ad label on the control bar.
    pub const AD_GAP: f32 = 12.0;
    /// Outline width.
    pub const STROKE: f32 = 2.0;
    /// Corner radius.
    pub const RADIUS: f32 = 4.0;
    /// Right edge of the button from the right edge of the video (as the countdown).
    pub const MARGIN_RIGHT: f32 = 24.0;
    /// Bottom edge of the button above the top of the control bar (as the countdown).
    pub const MARGIN_BOTTOM: f32 = 16.0;
}

pub mod subs {
    use eframe::egui::Color32;

    // --- 顏色 ---
    /// Drop shadow of subtitle text (rows whose box opacity is below `SHADOW_BELOW`).
    pub const SHADOW: Color32 = Color32::from_black_alpha(200);

    /// Subtitle row box: black at `alpha`, which comes from the box opacity setting at run time.
    pub const fn box_bg(alpha: u8) -> Color32 {
        Color32::from_black_alpha(alpha)
    }
}

/// Smooth scrolling of the browse screens and the long player menus (UX-SMOOTH-SCROLL,
/// REQ-UX-068, `docs/design/UX-SMOOTH-SCROLL.md` section 2). The web values are [待觀察]: only
/// these change after the observation.
pub mod scroll {
    use std::time::Duration;

    // --- 時間 ---
    /// One wheel step, a key move, the details page and the long menus.
    pub const STEP: Duration = Duration::from_millis(200);
    /// One page of a row (the row arrows, REQ-UX-003).
    pub const PAGE: Duration = Duration::from_millis(400);
}

/// Drag and fling scrolling (UX-FLICK-SCROLL, REQ-UX-069, `docs/design/UX-FLICK-SCROLL.md`).
pub mod flick {
    use std::time::Duration;

    // --- 距離 ---
    /// A press that moves more than this (logical pixels) is a drag, not a click. Same as the
    /// window drag of the player (REQ-PLAY-044, `ui.rs` `DRAG_START`) and egui's click limit
    /// (`max_click_dist`).
    pub const DRAG_START: f32 = 6.0;

    // --- 速度 ---
    /// Below this speed (logical pixels per second) a release does not fling.
    pub const MIN_SPEED: f32 = 200.0;
    /// Speeds above this count as this (a fling of at most `MAX_SPEED` x `FLING` / 3 points).
    pub const MAX_SPEED: f32 = 8000.0;

    // --- 時間 ---
    /// The speed of a release: the average over this time before it.
    pub const SPEED_WINDOW: Duration = Duration::from_millis(100);
    /// The longest fling (it stops sooner at an end of the page or row).
    pub const FLING: Duration = Duration::from_millis(1500);
    /// No touchpad `End` this long after its last move: the fingers left (lead decision 115).
    pub const PAN_TIMEOUT: Duration = Duration::from_millis(100);
}

pub mod test_window {
    use eframe::egui::Color32;

    // --- 顏色 ---
    /// Stand-in video area fill of the test-subs-render window.
    pub const VIDEO_BG: Color32 = Color32::from_gray(40);
}
