//! Window identity shared by every omniplay window (REQ-CLI-065): app id `omniplay`, the
//! Orbit icon (REQ-CLI-064), the title and the start size.
//!
//! The icon PNG is built into the executable. The program never converts SVG at run time.
//!
//! The browse window has no system title bar (UX-CSD-TITLEBAR, REQ-UX-100 to 102,
//! docs/design/UX-CSD-TITLEBAR.md): `browse_viewport` asks for none, `Chrome` has the edges that
//! resize the window and the drag of the top bar, `draw_buttons` the 3 window buttons.

use std::sync::Arc;

use eframe::egui::{self, CursorIcon, Event, PointerButton, Pos2, Rect, ResizeDirection, Sense, Stroke, StrokeKind, Vec2};

use crate::theme::home::{BAR_BG_HOVER, BAR_GAP, BAR_ITEM_H, BAR_TEXT, BAR_TEXT_SELECTED, RADIUS_BAR_ITEM, WIN_BUTTON_W, WIN_EDGE, WIN_CORNER, WIN_LEAD};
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

/// `viewport` of the browse window: without the system title bar (REQ-UX-100). Wayland: winit
/// asks for client-side decorations and draws none. X11: a window without a frame. Windows: the
/// client area is the whole window, the styles for snapping stay. macOS: as before.
pub fn browse_viewport(title: impl Into<String>, saved: Option<&Screen>) -> egui::ViewportBuilder {
    viewport(title, saved).with_decorations(cfg!(target_os = "macos"))
}

// ---- the edges and the drag of the top bar ----

/// A mouse press on the top bar that moves farther than this moves the window (REQ-UX-101 (a),
/// as REQ-PLAY-044). The same as egui's click limit: a press is a click or a drag, never both.
const DRAG_START: f32 = 6.0;

/// An edge or corner of the window (REQ-UX-102).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge(ResizeDirection);

impl Edge {
    /// The edge or corner of `window` under `p`: `WIN_EDGE` wide, a corner `WIN_CORNER` long on
    /// both of its sides.
    pub fn at(window: Rect, p: Pos2) -> Option<Edge> {
        use ResizeDirection as D;
        if !window.contains(p) {
            return None;
        }
        let (l, r, t, b) = (p.x - window.left(), window.right() - p.x, p.y - window.top(), window.bottom() - p.y);
        if l.min(r).min(t).min(b) >= WIN_EDGE {
            return None;
        }
        let (left, right, top, bottom) = (l < WIN_CORNER, r < WIN_CORNER, t < WIN_CORNER, b < WIN_CORNER);
        Some(Edge(match (left, right, top, bottom) {
            (true, _, true, _) => D::NorthWest,
            (_, true, true, _) => D::NorthEast,
            (true, _, _, true) => D::SouthWest,
            (_, true, _, true) => D::SouthEast,
            (true, ..) => D::West,
            (_, true, ..) => D::East,
            (_, _, true, _) => D::North,
            _ => D::South,
        }))
    }

    pub fn name(self) -> &'static str {
        match self.0 {
            ResizeDirection::North => "top",
            ResizeDirection::South => "bottom",
            ResizeDirection::West => "left",
            ResizeDirection::East => "right",
            ResizeDirection::NorthWest => "top-left",
            ResizeDirection::NorthEast => "top-right",
            ResizeDirection::SouthWest => "bottom-left",
            ResizeDirection::SouthEast => "bottom-right",
        }
    }

    pub fn cursor(self) -> CursorIcon {
        match self.0 {
            ResizeDirection::North | ResizeDirection::South => CursorIcon::ResizeVertical,
            ResizeDirection::West | ResizeDirection::East => CursorIcon::ResizeHorizontal,
            ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::ResizeNwSe,
            ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::ResizeNeSw,
        }
    }

    pub fn direction(self) -> ResizeDirection {
        self.0
    }
}

/// What the mouse did on the free part of the top bar in one frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct BarFrame {
    /// The primary button went down there: the place.
    pub pressed: Option<Pos2>,
    /// The mouse while the primary button is held.
    pub held: Option<Pos2>,
    /// The mouse left the window.
    pub gone: bool,
    /// The free part took a click.
    pub clicked: bool,
    /// A click anywhere in the window, on an item of the bar or a page too.
    pub any_click: bool,
    /// The free part took a click that egui counts as the second one. egui counts for the whole
    /// window: the first one may have been on something else.
    pub double_clicked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarAct {
    /// The window system moves the window from here on.
    Move,
    ToggleMaximize,
}

/// The parts of a title bar the app has itself.
#[derive(Debug, Default)]
pub struct Chrome {
    /// True: the window has no system title bar. None: not known (tests without a window); as
    /// with a system title bar, the app has no buttons, no drag and no edges then.
    client: Option<bool>,
    /// The mouse, from the raw events.
    pos: Option<Pos2>,
    /// The press on an edge was taken: its release too.
    edge_press: bool,
    /// The press on the top bar that did not move far enough yet.
    bar_press: Option<Pos2>,
    /// The free part of the top bar took the last click.
    bar_clicked: bool,
}

impl Chrome {
    /// The window system draws a title bar (`decorated`), or not. True when this is new.
    pub fn set_decorated(&mut self, decorated: bool) -> bool {
        self.client.replace(!decorated) != Some(!decorated)
    }

    /// `set_decorated` ran.
    pub fn known(&self) -> bool {
        self.client.is_some()
    }

    /// The app draws the window buttons and moves and resizes the window.
    pub fn client(&self) -> bool {
        self.client == Some(true)
    }

    /// Take a primary press on an edge of `window` out of `events`, before any widget sees it
    /// (the edges go before the top bar, REQ-UX-102), and its release. `normal`: not maximized,
    /// not fullscreen. Returns the edge pressed.
    pub fn edge_input(&mut self, events: &mut Vec<Event>, window: Rect, normal: bool) -> Option<Edge> {
        let on = self.client() && normal;
        let mut hit = None;
        events.retain(|e| match e {
            Event::PointerMoved(p) => {
                self.pos = Some(*p);
                true
            }
            Event::PointerGone => {
                self.pos = None;
                true
            }
            Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, .. } => {
                self.pos = Some(*pos);
                let edge = Edge::at(window, *pos).filter(|_| on);
                self.edge_press = edge.is_some();
                hit = hit.or(edge);
                edge.is_none()
            }
            Event::PointerButton { button: PointerButton::Primary, pressed: false, .. } => !std::mem::take(&mut self.edge_press),
            _ => true,
        });
        hit
    }

    /// The edge under the mouse, for the cursor.
    pub fn hover_edge(&self, window: Rect, normal: bool) -> Option<Edge> {
        Edge::at(window, self.pos?).filter(|_| self.client() && normal)
    }

    /// The free part of the top bar in one frame.
    pub fn bar_input(&mut self, f: BarFrame) -> Option<BarAct> {
        if !self.client() || f.gone {
            self.bar_press = None;
            self.bar_clicked = false;
            return None;
        }
        // Both clicks on the free part (DEF-CSD-BAR-DOUBLE): the first one on the profile button
        // opens a page without a bar, and the second one is then on the free part.
        let pair = f.double_clicked && self.bar_clicked;
        if f.any_click {
            self.bar_clicked = f.clicked;
        }
        if f.pressed.is_some() {
            self.bar_press = f.pressed;
        }
        let Some(at) = f.held else {
            self.bar_press = None;
            return pair.then_some(BarAct::ToggleMaximize);
        };
        if self.bar_press.is_some_and(|o| o.distance(at) > DRAG_START) {
            self.bar_press = None;
            return Some(BarAct::Move);
        }
        None
    }
}

// ---- the window buttons ----

/// A window button at the right end of the top bar, left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinButton {
    Minimize,
    /// Restore while the window is maximized.
    Maximize,
    Close,
}

impl WinButton {
    pub const ALL: [WinButton; 3] = [WinButton::Minimize, WinButton::Maximize, WinButton::Close];

    pub fn name(self) -> &'static str {
        match self {
            WinButton::Minimize => "minimize",
            WinButton::Maximize => "maximize",
            WinButton::Close => "close",
        }
    }

    pub fn label(self, maximized: bool) -> &'static str {
        match self {
            WinButton::Minimize => "最小化",
            WinButton::Maximize if maximized => "還原",
            WinButton::Maximize => "最大化",
            WinButton::Close => "關閉",
        }
    }
}

/// The room the buttons take from the top bar items, with the space before them.
pub const BUTTONS_W: f32 = WIN_LEAD + 3.0 * WIN_BUTTON_W + 2.0 * BAR_GAP;

/// The rectangle of `b` in top bar `bar`: the last one ends `pad` before the right edge.
pub fn button_rect(bar: Rect, pad: f32, b: WinButton) -> Rect {
    let from_right = (WinButton::ALL.len() - b as usize) as f32 * (WIN_BUTTON_W + BAR_GAP) - BAR_GAP;
    Rect::from_min_size(Pos2::new(bar.right() - pad - from_right, bar.center().y - BAR_ITEM_H / 2.0), Vec2::new(WIN_BUTTON_W, BAR_ITEM_H))
}

/// Draw the 3 buttons over everything else, so no page and no menu covers them. `focus`: the
/// keyboard focus. `over`: a button under the mouse that egui does not see (Windows, the
/// maximize button). Returns the click.
pub fn draw_buttons(ctx: &egui::Context, bar: Rect, pad: f32, maximized: bool, focus: Option<WinButton>, over: Option<WinButton>) -> Option<WinButton> {
    let mut hit = None;
    let area = button_rect(bar, pad, WinButton::Minimize).union(button_rect(bar, pad, WinButton::Close));
    egui::Area::new(egui::Id::unique("window-buttons")).order(egui::Order::Tooltip).fixed_pos(area.min).constrain(false).show(ctx, |ui| {
        for b in WinButton::ALL {
            let r = button_rect(bar, pad, b);
            let resp = ui.interact(r, egui::Id::unique(("window-button", b.name())), Sense::click()).on_hover_text(b.label(maximized));
            let on = resp.hovered() || over == Some(b);
            let p = ui.painter();
            if on {
                p.rect_filled(r, RADIUS_BAR_ITEM, BAR_BG_HOVER);
            }
            icon_of(p, r.center(), b, maximized, if on { BAR_TEXT_SELECTED } else { BAR_TEXT });
            if focus == Some(b) {
                crate::browse_home::focus_ring(p, r, RADIUS_BAR_ITEM);
            }
            if resp.clicked() {
                hit = Some(b);
            }
        }
    });
    hit
}

/// The icon of `b`, 12 points wide, lines only.
fn icon_of(p: &egui::Painter, c: Pos2, b: WinButton, maximized: bool, colour: egui::Color32) {
    let line = Stroke::new(1.5, colour);
    let at = |x: f32, y: f32| Pos2::new(c.x + x, c.y + y);
    match b {
        WinButton::Minimize => {
            p.line_segment([at(-6.0, 0.0), at(6.0, 0.0)], line);
        }
        WinButton::Maximize if maximized => {
            p.rect_stroke(Rect::from_min_max(at(-6.0, -3.0), at(3.0, 6.0)), 1.0, line, StrokeKind::Middle);
            // The window behind it: the part that shows.
            p.line(vec![at(-3.0, -3.0), at(-3.0, -6.0), at(6.0, -6.0), at(6.0, 3.0), at(3.0, 3.0)], line);
        }
        WinButton::Maximize => {
            p.rect_stroke(Rect::from_min_max(at(-6.0, -6.0), at(6.0, 6.0)), 1.0, line, StrokeKind::Middle);
        }
        WinButton::Close => {
            p.line_segment([at(-6.0, -6.0), at(6.0, 6.0)], line);
            p.line_segment([at(-6.0, 6.0), at(6.0, -6.0)], line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIN: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(1000.0, 700.0));

    fn chrome(decorated: bool) -> Chrome {
        let mut c = Chrome::default();
        assert!(c.set_decorated(decorated));
        assert!(!c.set_decorated(decorated), "not new");
        c
    }

    fn button(x: f32, y: f32, pressed: bool) -> Event {
        Event::PointerButton { pos: Pos2::new(x, y), button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }
    }

    /// REQ-UX-100: the browse window asks for no system title bar, the other windows as before.
    #[test]
    fn browse_window_has_no_system_title_bar() {
        assert_eq!(browse_viewport("t", None).decorations, Some(cfg!(target_os = "macos")));
        assert_eq!(viewport("t", None).decorations, None);
    }

    /// REQ-UX-102: each edge and corner, and nothing inside.
    #[test]
    fn edges_and_corners() {
        for (x, y, want) in [
            (500.0, 2.0, "top"),
            (500.0, 698.0, "bottom"),
            (2.0, 350.0, "left"),
            (998.0, 350.0, "right"),
            (2.0, 2.0, "top-left"),
            (WIN_CORNER - 1.0, 2.0, "top-left"),
            (998.0, 10.0, "top-right"),
            (2.0, 690.0, "bottom-left"),
            (998.0, 698.0, "bottom-right"),
        ] {
            assert_eq!(Edge::at(WIN, Pos2::new(x, y)).map(Edge::name), Some(want), "{x},{y}");
        }
        for (x, y) in [(500.0, 350.0), (WIN_EDGE, 350.0), (500.0, WIN_EDGE), (10.0, 10.0), (-1.0, 350.0)] {
            assert_eq!(Edge::at(WIN, Pos2::new(x, y)), None, "{x},{y}");
        }
    }

    /// REQ-UX-102: a press on an edge is taken before the top bar and the widgets see it, with its
    /// release. Not while maximized or fullscreen, not with a system title bar.
    #[test]
    fn edge_press_goes_before_the_bar() {
        let press = || vec![Event::PointerMoved(Pos2::new(500.0, 2.0)), button(500.0, 2.0, true)];
        let mut c = chrome(false);
        let mut ev = press();
        assert_eq!(c.edge_input(&mut ev, WIN, true).map(Edge::name), Some("top"));
        assert_eq!(ev.len(), 1, "only the move is left");
        assert_eq!(c.hover_edge(WIN, true).map(Edge::name), Some("top"));
        let mut ev = vec![button(500.0, 40.0, false)];
        assert_eq!(c.edge_input(&mut ev, WIN, true), None);
        assert!(ev.is_empty(), "the release of the edge press");
        let mut ev = vec![button(500.0, 40.0, true), button(500.0, 40.0, false)];
        assert_eq!(c.edge_input(&mut ev, WIN, true), None);
        assert_eq!(ev.len(), 2, "inside: the press and the release stay");
        for (mut c, normal) in [(chrome(false), false), (chrome(true), true), (Chrome::default(), true)] {
            let mut ev = press();
            assert_eq!(c.edge_input(&mut ev, WIN, normal), None);
            assert_eq!(ev.len(), 2);
            assert_eq!(c.hover_edge(WIN, normal), None);
        }
    }

    /// REQ-UX-101 (a): more than 6 points start the move, once per press.
    #[test]
    fn bar_drag_starts_after_6_points() {
        let o = Pos2::new(500.0, 40.0);
        let held = |x: f32| BarFrame { held: Some(o + Vec2::new(x, 0.0)), ..Default::default() };
        let mut c = chrome(false);
        assert_eq!(c.bar_input(BarFrame { pressed: Some(o), ..held(0.0) }), None);
        for x in [4.0, 6.0] {
            assert_eq!(c.bar_input(held(x)), None, "{x}");
        }
        assert_eq!(c.bar_input(held(6.5)), Some(BarAct::Move));
        assert_eq!(c.bar_input(held(20.0)), None, "once");
        // Released before 6 points, then moved: nothing.
        assert_eq!(c.bar_input(BarFrame { pressed: Some(o), ..held(0.0) }), None);
        assert_eq!(c.bar_input(BarFrame::default()), None);
        assert_eq!(c.bar_input(held(20.0)), None, "a press somewhere else");
    }

    /// REQ-UX-100 (7): with a system title bar no drag and no double click.
    #[test]
    fn system_title_bar_no_bar_actions() {
        let o = Pos2::new(500.0, 40.0);
        for mut c in [chrome(true), Chrome::default()] {
            assert!(!c.client());
            c.bar_input(BarFrame { pressed: Some(o), held: Some(o), ..Default::default() });
            assert_eq!(c.bar_input(BarFrame { held: Some(o + Vec2::splat(20.0)), ..Default::default() }), None);
            assert_eq!(c.bar_input(BarFrame { double_clicked: true, ..Default::default() }), None);
        }
        let mut c = chrome(false);
        assert_eq!(c.bar_input(BarFrame { clicked: true, any_click: true, ..Default::default() }), None);
        assert_eq!(c.bar_input(BarFrame { double_clicked: true, ..Default::default() }), Some(BarAct::ToggleMaximize));
    }

    /// DEF-CSD-BAR-DOUBLE: a double click is 2 clicks on the free part of the bar.
    #[test]
    fn double_click_needs_both_on_the_bar() {
        let elsewhere = BarFrame { any_click: true, ..Default::default() };
        let first = BarFrame { clicked: true, ..elsewhere };
        let second = BarFrame { double_clicked: true, ..first };
        let gone = BarFrame { gone: true, ..Default::default() };
        // The last answer; the frames before it give none.
        let last = |frames: &[BarFrame]| {
            let mut c = chrome(false);
            let (end, before) = frames.split_last().unwrap();
            for f in before {
                assert_eq!(c.bar_input(*f), None);
            }
            c.bar_input(*end)
        };
        assert_eq!(last(&[elsewhere, second]), None, "the first click on an item");
        assert_eq!(last(&[first, second]), Some(BarAct::ToggleMaximize));
        assert_eq!(last(&[first, BarFrame::default(), second]), Some(BarAct::ToggleMaximize), "frames without a click between");
        assert_eq!(last(&[first, elsewhere, second]), None, "a click on an item between");
        assert_eq!(last(&[first, gone, second]), None, "the mouse left the window");
    }

    /// The buttons are in the bar, in order, off the edges that resize the window.
    #[test]
    fn button_rects() {
        let bar = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 80.0));
        let r = WinButton::ALL.map(|b| button_rect(bar, 36.0, b));
        assert_eq!(r[2].right(), 964.0);
        assert!(r[0].right() < r[1].left() && r[1].right() < r[2].left());
        assert_eq!(964.0 - r[0].left() + WIN_LEAD, BUTTONS_W);
        for r in r {
            assert!(bar.shrink(WIN_CORNER).contains_rect(r), "{r:?}");
        }
        assert_eq!((WinButton::Maximize.label(false), WinButton::Maximize.label(true)), ("最大化", "還原"));
    }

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
