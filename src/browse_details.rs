//! Details page over the page it came from, play label, episode list (UX-DETAILS, REQ-UX-010,
//! 011, 013), button row, progress and info lines (UX-DETAIL-FILL, REQ-UX-067, 077 to 079).
//! Layout and values: `docs/design/UX-DETAIL-FILL.md`, `docs/design/UX-DETAIL-EPROWS.md`.
//!
//! - Over the page it was opened from (REQ-UX-010): the home page (or the search page) is drawn
//!   as it is, under a dark layer, and takes no input. The details page is a panel on top. The
//!   page under it keeps its state (focus, scroll, search text and results). `Esc`, 關閉, a click
//!   on the dark layer or 返回 go back to it. After a play the details page is still open.
//! - Play button (REQ-UX-011, UX-DETAIL-WEBTEXT). Movie: "接續播放" when the play starts at the
//!   bookmark (`playreport::start_position_s` > 0), else "播放". Show: the same two words as the
//!   web client, without season and number; it plays the episode of `pick_episode`. It is picked
//!   once, when the details and the episodes are loaded (`Model::settle_pick`); the episode focus
//!   goes to it, so `Enter` plays it too. No bookmark data (Disney+): "播放", episode 1.
//! - Button row (REQ-UX-079): play, 我的清單, 評分, left to right. A button the service does not
//!   have is not drawn and the next one moves left (`row_buttons`, `row_rects`). No service has
//!   a rating yet (REQ-UX-008): no 評分 button.
//! - Progress line under the title (REQ-UX-077): the movie's own bookmark, or the current
//!   episode of a show (the card cache `Model::cur`, lead decision 112). None: no line, no space.
//! - Info area, left column (REQ-UX-067, 078): year, kind text, quality mark; rating box and
//!   rating reason; for a show with a current episode "第 N 季第 M 集：集名" and its synopsis,
//!   else the title's synopsis. A part without data is not drawn.
//! - Episodes (REQ-UX-013, REQ-STY-007, UX-DETAIL-EPROWS): heading "集數", the season name at
//!   the right (a drop-down list with 2 seasons or more; `season_name`: the service's name, else
//!   the title for one season, else "第 N 季", lead decision 152). Lines of 136 with no space between
//!   them, a line under each (and over the first); only the current episode's line has a
//!   background. Each line: number, still (dark corner, progress bar), title, length and
//!   synopsis. Under the mouse or the keyboard focus a round play mark on the still. The stills
//!   load as the posters do (`Art`). `←` `→` still switch the season (REQ-BRW-021) while the
//!   focus is on play. No key hints on the page (REQ-UX-083).
//! - The page scrolls as a whole (UX-DETAIL-EPROWS, design 4): header, info area, episodes and
//!   the sections under them, in episode lines (`PageFit`). The close button is a part of the
//!   picture area and scrolls out of view with it (UX-DETAIL-CLOSE-SCROLL); `Esc` still closes.
//! - Picture area (UX-DETAIL-HERO, REQ-STY-006, 011, `docs/design/UX-DETAIL-HERO.md`): the panel
//!   is 850 or 917 wide (by width band), 32 under the content top; the picture area is 16:9 at
//!   its top, with a shade over its lower part. The title, the progress line and the button row
//!   are on the picture, 48 from the panel's left; the info area starts at its bottom. The title
//!   is the title logo when the details have one (REQ-UX-084, `DetailsExtra::logo`), else text.
//!   The close button is a round X at the top right (no text).
//! - 我的清單 button (UX-MYLIST, REQ-UX-007): a round button right of the play button, "+" or a
//!   check (`browse_home::ListButton`), only for a service with a my list. `Tab` moves the
//!   keyboard focus between the buttons (a ring on the focused one); so do `←` `→` on a movie, a
//!   show of one season, or from 我的清單. `Enter` presses the focused one.
//! - 預告及更多資訊 (UX-TRAILER-BTN, REQ-UX-072): when the details have a trailer id, a section
//!   with one item (a 242x137 thumbnail and its title) under the synopsis of a movie, or under the
//!   episode list of a show. A click, or `Tab` to it and `Enter`, plays the trailer
//!   (`Model::trailer_press`, `crate::trailer`). No trailer id: no section, no space.
//! - 更多 and 關於 (UX-DETAIL-COLLECTION, REQ-UX-080): the right column lists the first 3 of
//!   the cast, then a 更多 link when there are more. A click, or `Tab` to it and `Enter`,
//!   scrolls the page smoothly to the "關於《片名》" section, the last one, which lists the whole
//!   cast. No request, no new page.
//! - 選集 (UX-DETAIL-COLLECTION, REQ-UX-081): a movie in a series has a "《系列名》選集" section
//!   above "類似影片", with the same cards. A card click plays that title at once (the direct
//!   play path, the loading screen, REQ-UX-070); the play ends back on this page.
//! - Neutral colours and text only (REQ-UX-050).

use crate::browse::{error_box, status, Cur, DetailsState, Dir, Load, Model};
use crate::browse_home::{episode_text, minutes_text, ListButton, ThumbButton};
use crate::browse_remind::RemindButton;
use crate::browse_links::{LinkKind, PageLink};
use crate::catalog::{CurrentEp, Details, Episode, Image, Kind, Linked};
use crate::playreport::start_position_s;
use crate::browse_similar::Section;
use crate::service::TitleKey;
use crate::theme::about::{FONT_HEADING as ABOUT_FONT_HEADING, FONT_LINE as ABOUT_FONT_LINE, GAP_TOP as ABOUT_GAP_TOP, HEADING_GAP as ABOUT_HEADING_GAP, HEADING_H as ABOUT_HEADING_H, LABEL as ABOUT_LABEL, MORE_RING_RADIUS, LINE_GAP as ABOUT_LINE_GAP};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::time::Instant;

// Style constants (colours, font sizes, margins, radii, sizes) live in `theme::detail`.
use crate::theme::detail::{
    ep_band, hero_band, EpBand, Hero, ACCENT, BADGE_PAD, BADGE_RING, BUTTON_GAP, BUTTON_H, CLOSE_BG, CLOSE_BG_HOVER, CLOSE_D, CLOSE_H, CLOSE_ICON, CLOSE_MARGIN, CLOSE_STROKE, CLOSE_W, CLOSE_X, COL_GAP, DIM, FOCUS, FOCUS_GAP, FOCUS_W, EP_BAR_H, EP_BG_CURRENT, EP_ERROR_H, EP_H, EP_HEAD_BOTTOM, EP_HEAD_H, EP_HEAD_TOP, EP_LINE, EP_PAD, EP_PLAY, EP_PLAY_BG, EP_PLAY_FG, EP_PLAY_ICON,
    EP_STATUS_H, EP_SUB, EP_SYNOPSIS_LINE, EP_SYNOPSIS_TOP, EP_TEXT_GAP, EP_TEXT_RIGHT, EP_TITLE_TOP, EP_TRACK, EP_WATCHED, FACT, FACT_GAP, FACT_LINE_GAP, FONT_BADGE, FONT_EP_HEAD, FONT_EP_LEN, FONT_EP_NUM, FONT_EP_SYNOPSIS, FONT_EP_TITLE, FONT_FACT, FONT_HEADING, FONT_PLAY,
    FONT_PROGRESS, FONT_RIGHT, FONT_SEASON, FONT_STATUS, FONT_SYNOPSIS, FONT_TITLE, HERO_BG, HERO_LEFT, HERO_SHADE, LEFT_COL, LOGO_MAX_H, LOGO_W, MARGIN, PAGE_BOTTOM, PANEL_BG, PANEL_TOP, PLAY_BG, PLAY_BG_HOVER, PLAY_FG, PLAY_ICON, PLAY_MIN_W, PLAY_PAD, PROGRESS_GAP, PROGRESS_H,
    PROGRESS_TEXT, PROGRESS_TEXT_GAP, PROGRESS_W, RADIUS_BADGE, RADIUS_BUTTON_FOCUS, RADIUS_EP, RADIUS_PANEL, RADIUS_SEASON_FOCUS, RADIUS_STILL, RIGHT_LINE_GAP, ROUND, ROUND_BG, ROUND_BG_HOVER, ROUND_ICON, ROUND_RING, SCRIM, STILL_BG, STILL_SHADE, TITLE_GAP, TRACK,
    FONT_TRAILER_HEADING, FONT_TRAILER_TITLE, TRAILER_COLS, TRAILER_COL_GAP, TRAILER_GAP, TRAILER_H, TRAILER_HEADING_H, TRAILER_ITEM_H, TRAILER_ROW_GAP, TRAILER_SECTION_H, TRAILER_TITLE_GAP, TRAILER_W, SEASON_ITEM_H, SEASON_LIST_PAD, SEASON_MENU_GAP,
};
use crate::theme::similar::RADIUS_CARD_FOCUS;

/// The geometry of the scrolled details page (UX-DETAIL-EPROWS, design 4.3), kept from the last
/// drawn frame (`DetailsState::fit`). Places from the content top, in points. The scroll unit is
/// one episode line (`EP_H`); the content moves up by the position × `EP_H`, at most to its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageFit {
    /// Top of the first episode line (a movie: the bottom of the info area).
    pub head: f32,
    /// Height of the panel.
    pub view: f32,
    /// The sections under the last episode line, with the bottom space.
    pub tail: f32,
    /// Top and bottom of the trailer item, when there is one.
    pub trailer: Option<(f32, f32)>,
    /// Top and bottom of the 更多 link of the right column, when there is one (REQ-UX-080).
    pub more: Option<(f32, f32)>,
    /// Top of the "關於" section (its heading line), when there is one (REQ-UX-080).
    pub about: Option<f32>,
    /// Top and bottom of the season drop-down list, when there is one (REQ-UX-085 (5)).
    pub season: Option<(f32, f32)>,
    /// The top and width of the 選集 and the 類似影片 section, when drawn (REQ-UX-085 (5)): the
    /// place of a card is `browse_similar::card_rect` from them.
    pub collection: Option<(f32, f32)>,
    pub similar: Option<(f32, f32)>,
}

impl Default for PageFit {
    /// Before the first frame: 6 lines in view, nothing above or under them.
    fn default() -> Self {
        PageFit { head: 0.0, view: 6.0 * EP_H, tail: 0.0, trailer: None, more: None, about: None, season: None, collection: None, similar: None }
    }
}

impl PageFit {
    /// The content height with `n` episode lines.
    pub fn content(&self, n: usize) -> f32 {
        self.head + n as f32 * EP_H + self.tail
    }

    /// The most the content moves up.
    pub fn max_off(&self, n: usize) -> f32 {
        (self.content(n) - self.view).max(0.0)
    }

    /// The last scroll position (lines) that is needed to see the content end.
    pub fn max_line(&self, n: usize) -> usize {
        (self.max_off(n) / EP_H - 1e-3).ceil().max(0.0) as usize
    }

    /// The content move for the scroll position `pos` (lines, animated).
    pub fn off(&self, pos: f32, n: usize) -> f32 {
        (pos * EP_H).clamp(0.0, self.max_off(n))
    }

    /// The scroll position nearest to `cur` that shows `y0` to `y1` whole; the top of it when
    /// it is higher than the view.
    pub fn line_showing(&self, y0: f32, y1: f32, cur: usize, n: usize) -> usize {
        let hi = (y0 / EP_H + 1e-3).floor().max(0.0) as usize;
        let lo = ((y1 - self.view) / EP_H - 1e-3).ceil().max(0.0) as usize;
        let line = if lo > hi { hi } else { cur.clamp(lo, hi) };
        line.min(self.max_line(n))
    }

    /// `line_showing` for the episode line `i`.
    pub fn line_for_row(&self, i: usize, cur: usize, n: usize) -> usize {
        let y0 = self.head + i as f32 * EP_H;
        self.line_showing(y0, y0 + EP_H, cur, n)
    }

    /// The first and last episode lines wholly in view at the scroll position `line`. None:
    /// no line is.
    pub fn rows_in_view(&self, line: usize, n: usize) -> Option<(usize, usize)> {
        if n == 0 {
            return None;
        }
        let off = self.off(line as f32, n);
        let first = ((off - self.head) / EP_H - 1e-3).ceil().max(0.0) as usize;
        let end = ((off + self.view - self.head) / EP_H + 1e-3).floor();
        if end < 1.0 {
            return None;
        }
        let last = (end as usize - 1).min(n - 1);
        (first <= last).then_some((first, last))
    }

    /// The scroll position of 更多 (REQ-UX-080, lead in #419): the "關於" section's top at the top
    /// of the view (0 to `EP_H` under it), at most the last position. The section is the last
    /// one, so at the last position it is wholly in view (the web client does the same,
    /// NF-OBS-1219 item 41). No room is added under it.
    pub fn about_line(&self, n: usize) -> Option<usize> {
        self.about.map(|y| ((y / EP_H + 1e-3).floor().max(0.0) as usize).min(self.max_line(n)))
    }

    /// The highest scroll position that still shows the "集數" heading line (a season switch).
    pub fn heading_line(&self) -> usize {
        ((self.head - EP_HEAD_H - EP_HEAD_BOTTOM).max(0.0) / EP_H + 1e-3).floor() as usize
    }
}

/// The episode of the play button (REQ-UX-011), from the episodes of one season.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpPick {
    /// Episode `index` of the list. `resume`: the play starts at its bookmark.
    At { index: usize, resume: bool },
    /// The first episode of the next season: the last episode of the list is watched.
    NextSeason,
}

/// The play button's episode of a show, kept on the details page (`DetailsState::pick`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick {
    /// Season index (`DetailsState::seasons`) and episode index in that season.
    pub season: usize,
    pub index: usize,
    /// Season and episode numbers for the log line (`play pick`).
    pub season_no: u32,
    pub number: u32,
    pub resume: bool,
    /// Made from the details' current episode (DEF-EPISODE-ROW-STALE): it follows a new read of
    /// the details or the episodes, and the episode line shows it (`own_current_update`).
    pub auto: bool,
}

/// The play starts at the bookmark (REQ-BRW-023 rule).
fn resumes(e: &Episode) -> bool {
    start_position_s(e.bookmark_s, e.credits_offset_s, e.runtime_s) > 0
}

/// Watched: a bookmark, and the play starts from 0 (at or after the credits).
pub fn watched(e: &Episode) -> bool {
    e.bookmark_s.is_some_and(|b| b > 0) && !resumes(e)
}

/// **[不確定]** The episode the play button plays (REQ-UX-011), from the loaded episodes of one
/// season. Rule: the service's current episode (`current`, Netflix Falcor `current`) when it is
/// in the list, else the last episode with a bookmark. When that one is watched, the episode
/// after it (the next season after the last one). No such episode: the first one. None: no
/// episodes. The rule is not checked against a real account yet (qa). An unreleased episode
/// (REQ-UX-071) is never the pick: a pick on one becomes the last episode that can be played
/// (it again, from its own bookmark, when it is the watched one before). Nothing can be
/// played: None.
pub fn pick_episode(eps: &[Episode], current: Option<&str>) -> Option<EpPick> {
    let last_playable = eps.iter().rposition(|e| !e.unreleased)?;
    let at = |i: usize| EpPick::At { index: i, resume: resumes(&eps[i]) };
    let found = current.and_then(|c| eps.iter().position(|e| e.id == c)).or_else(|| eps.iter().rposition(|e| e.bookmark_s.is_some_and(|b| b > 0)));
    let Some(i) = found else { return Some(EpPick::At { index: eps.iter().position(|e| !e.unreleased).unwrap_or(0), resume: false }) };
    let i = if watched(&eps[i]) { i + 1 } else { i };
    Some(match eps.get(i) {
        Some(e) if e.unreleased => at(last_playable),
        Some(_) => at(i),
        // The last episode is watched: the next season, unless the episodes after it are not out.
        None if last_playable + 1 < eps.len() => at(last_playable),
        None => EpPick::NextSeason,
    })
}

/// The index of the season that comes after the shown one. None: the last season, or season 0
/// (特別篇, REQ-ATV-041) on either side: only a pick in the season list opens that one.
pub fn next_season(d: &DetailsState) -> Option<usize> {
    let next = d.season + 1;
    let special = |i: usize| d.seasons.get(i).is_some_and(|s| s.number == 0);
    (next < d.seasons.len() && !special(d.season) && !special(next)).then_some(next)
}

/// The play button's episode of `found` (`pick_episode` on the shown season). `auto`: it comes
/// from the details' current episode (`Pick::auto`). None: no episodes.
fn pick_of(d: &DetailsState, found: Option<EpPick>, auto: bool) -> Option<Pick> {
    let at = |index: usize, resume: bool| {
        let e = &d.episodes[index];
        Pick { season: d.season, index, season_no: d.seasons.get(d.season).map_or(e.season, |s| s.number), number: e.number, resume, auto }
    };
    Some(match found? {
        EpPick::At { index, resume } => at(index, resume),
        EpPick::NextSeason => match next_season(d) {
            Some(s) => Pick { season: s, index: 0, season_no: d.seasons[s].number, number: 1, resume: false, auto },
            // The last episode of the show is watched: it again, from 0 (an unreleased one is
            // not played, REQ-UX-071).
            None => at(d.episodes.iter().rposition(|e| !e.unreleased).unwrap_or(d.episodes.len() - 1), false),
        },
    })
}

/// The episode line's own episode (`DetailsState::own_current`, DEF-DSN-EPISODE-ROW,
/// DEF-EPISODE-ROW-STALE): the episode of the pick when the pick comes from the details' current
/// episode (`Pick::auto`) and the details still have one (`current`), with its own bookmark.
/// The pick in another season than the shown one: the one found before is kept when it is the
/// pick's episode (a season change), else none. No such pick: none.
fn own_current_update(d: &mut DetailsState, current: bool) {
    let Some(p) = d.pick.filter(|p| p.auto && current) else {
        d.own_current = None;
        return;
    };
    if p.season != d.season {
        if !d.own_current.as_ref().is_some_and(|e| e.season == Some(p.season_no) && e.number == Some(p.number)) {
            d.own_current = None;
        }
        return;
    }
    let Some(e) = d.episodes.get(p.index) else { return };
    let ep = CurrentEp { id: e.id.clone(), season: Some(p.season_no).filter(|&n| n > 0), number: Some(e.number).filter(|&n| n > 0), title: e.title.clone(), runtime_s: e.runtime_s, bookmark_s: e.bookmark_s };
    d.own_current = Some(ep);
}

/// Text of the play button: "播放" or "接續播放" (the web client's words, REQ-UX-011). A show's
/// button has no season and number either (UX-DETAIL-WEBTEXT).
pub fn play_label(resume: bool) -> String {
    if resume { "接續播放" } else { "播放" }.to_string()
}

/// The play button of `d`: its text, and whether it can play now (a show waits for its pick).
pub fn button(d: &DetailsState) -> (String, bool) {
    if d.item.kind != Kind::Show {
        return (play_label(d.movie_start_s() > 0), true);
    }
    match d.pick {
        Some(p) => (play_label(p.resume), true),
        None => (play_label(false), false),
    }
}

/// The line of a show with nothing to play (DEF-PLAY-DIRECT-EDGES N1), where its episodes go.
pub const NO_EPISODES: &str = "沒有可以播放的集數";

/// A show with nothing to play: no season, or the shown season has no episode (both loaded).
pub fn no_episodes(d: &DetailsState) -> bool {
    let seasons = d.seasons_load == Some(Load::Ready) && d.seasons.is_empty();
    d.item.kind == Kind::Show && d.episodes.is_empty() && (d.ep_load == Some(Load::Ready) || seasons)
}

/// The season drop-down list is shown (REQ-UX-013): more than one season.
pub fn season_menu(d: &DetailsState) -> bool {
    d.seasons.len() > 1
}

/// Name of season `i` of the page (REQ-UX-013, lead decision 152): the service's name
/// (`short_name`); without it the title when the show has one season (the web page shows the
/// title), else "第 N 季". None: no season `i`.
pub fn season_name(d: &DetailsState, i: usize) -> Option<String> {
    let s = d.seasons.get(i)?;
    let title = d.data.as_ref().map_or(d.item.title.as_str(), |x| x.title.as_str());
    Some(match () {
        _ if !s.short_name.is_empty() => s.short_name.clone(),
        _ if d.seasons.len() == 1 && !title.is_empty() => title.to_string(),
        _ => format!("第 {} 季", s.number),
    })
}

/// A button of the button row (REQ-UX-079).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowButton {
    Play,
    /// 提醒我 (UX-REMIND, REQ-UX-082): only on a title that is not out yet.
    Remind,
    MyList,
    Rate,
}

impl RowButton {
    fn name(self) -> &'static str {
        match self {
            RowButton::Play => "play",
            RowButton::Remind => "remind",
            RowButton::MyList => "mylist",
            RowButton::Rate => "rate",
        }
    }
}

/// The buttons of the row, left to right: play, then the 提醒我 bell (`remind`, a title not out
/// yet, REQ-UX-082), 我的清單 (`list`) and 評分 (`rate`) when the service has them. The trailer
/// sound button is not made (REQ-UX-079, 009).
pub fn row_buttons(remind: bool, list: bool, rate: bool) -> Vec<RowButton> {
    let mut v = vec![RowButton::Play];
    if remind {
        v.push(RowButton::Remind);
    }
    if list {
        v.push(RowButton::MyList);
    }
    if rate {
        v.push(RowButton::Rate);
    }
    v
}

/// The rectangles of `buttons` on the row from (`left`, `top`): the play button `play_w` wide and
/// `BUTTON_H` high, the round ones after it, `BUTTON_GAP` apart, centred on the same line. A
/// button that is not in `buttons` takes no space.
pub fn row_rects(left: f32, top: f32, play_w: f32, buttons: &[RowButton]) -> Vec<Rect> {
    let mut x = left;
    buttons
        .iter()
        .map(|b| {
            let r = match b {
                RowButton::Play => Rect::from_min_size(Pos2::new(x, top), Vec2::new(play_w, BUTTON_H)),
                _ => Rect::from_min_size(Pos2::new(x, top + (BUTTON_H - ROUND) / 2.0), Vec2::splat(ROUND)),
            };
            x = r.right() + BUTTON_GAP;
            r
        })
        .collect()
}

/// The button next to `from` on the row (`right`: to the right). The ends stay.
pub fn row_step(buttons: &[RowButton], from: RowButton, right: bool) -> RowButton {
    let i = buttons.iter().position(|b| *b == from).unwrap_or(0);
    let j = if right { (i + 1).min(buttons.len().saturating_sub(1)) } else { i.saturating_sub(1) };
    buttons.get(j).copied().unwrap_or(from)
}

/// The progress line (REQ-UX-077): the watched fraction and "N 分鐘/M 分鐘" (the card format,
/// REQ-UX-006). None without a bookmark above 0 or a length: no line.
pub fn progress_line(bookmark_s: Option<u32>, runtime_s: Option<u32>) -> Option<(f32, String)> {
    crate::browse::watched(bookmark_s.filter(|&b| b > 0), runtime_s).map(|(f, w, t)| (f, minutes_text(w, t)))
}

/// A part of an info line (REQ-UX-078): plain text, or text in a frame (quality mark, rating).
#[derive(Clone, Debug, PartialEq)]
pub enum Fact {
    Text(String),
    Badge(String),
}

impl Fact {
    fn name(&self) -> &'static str {
        match self {
            Fact::Text(_) => "text",
            Fact::Badge(_) => "badge",
        }
    }
}

/// A length as on the web client: "1 小時 41 分鐘", "2 小時", "45 分鐘" (whole minutes, rounded).
pub fn length_text(s: u32) -> String {
    let m = (s + 30) / 60;
    match (m / 60, m % 60) {
        (0, m) => format!("{m} 分鐘"),
        (h, 0) => format!("{h} 小時"),
        (h, m) => format!("{h} 小時 {m} 分鐘"),
    }
}

/// The 2 info lines of the left column (REQ-UX-078). Line 1: year, the length of a movie or the
/// kind text of a show (lead, issue #379), quality mark. Line 2: rating box, rating reason. A
/// part without data is left out; a line without parts is not drawn and takes no space.
pub fn info_lines(x: &Details) -> [Vec<Fact>; 2] {
    let e = &x.extra;
    let text = |s: &Option<String>| s.as_deref().filter(|s| !s.is_empty()).map(|s| Fact::Text(s.to_string()));
    let badge = |s: &Option<String>| s.as_deref().filter(|s| !s.is_empty()).map(|s| Fact::Badge(s.to_string()));
    let kind = match x.kind {
        Kind::Show => text(&e.kind_text),
        _ => x.runtime_s.filter(|&s| s > 0).map(|s| Fact::Text(length_text(s))),
    };
    let one = [x.year.map(|y| Fact::Text(y.to_string())), kind, badge(&e.quality)];
    let two = [badge(&x.maturity), text(&e.maturity_reason)];
    [one.into_iter().flatten().collect(), two.into_iter().flatten().collect()]
}

/// The lines of the right column (REQ-UX-012): label and the values joined with ", ". The traits
/// label is "電影性質" for a movie and "節目性質" for a show (lead, issue #379). A line without
/// values is left out.
/// The cast line lists only the first `CAST_SHOWN` (REQ-UX-080), then 更多 (`cast_more`).
pub fn right_lines(d: &DetailsState) -> Vec<(&'static str, String)> {
    let Some(x) = d.data.as_ref() else { return Vec::new() };
    let traits = if x.kind == Kind::Show { "節目性質" } else { "電影性質" };
    let [cast, genres, tr] = right_lists(d);
    let cast = &cast[..cast.len().min(CAST_SHOWN)];
    [("演員", cast), ("類型", genres), (traits, tr)].into_iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k, v.join(", "))).collect()
}

/// Cast, genres and traits of the page (REQ-UX-012, DEF-DETAIL-RIGHTCOL-NF): each list of the
/// details (the fake), else the one of the `DetailModal` kept on the page (Netflix). The modal is
/// kept apart from the details, so a new read of the details after a play keeps them and sends
/// nothing (review B1 of PR #421).
pub fn right_lists(d: &DetailsState) -> [&[String]; 3] {
    let e = d.data.as_ref().map(|x| &*x.extra);
    let m = d.modal.as_ref();
    fn pick<'a>(a: Option<&'a Vec<String>>, b: Option<&'a Vec<String>>) -> &'a [String] {
        a.filter(|v| !v.is_empty()).or(b).map_or(&[], |v| &v[..])
    }
    [pick(e.map(|e| &e.cast), m.map(|m| &m.cast)), pick(e.map(|e| &e.genres), m.map(|m| &m.genres)), pick(e.map(|e| &e.traits), m.map(|m| &m.traits))]
}

/// The right column lists this many of the cast (REQ-UX-080).
pub const CAST_SHOWN: usize = 3;

/// A line of the right column has 更多: there are more than `CAST_SHOWN` names in the cast
/// (REQ-UX-080) or in a shown credit group (UX-DETAIL-DSN).
pub fn cast_more(d: &DetailsState) -> bool {
    right_lists(d)[0].len() > CAST_SHOWN || credit_groups(d).iter().take(GROUPS_SHOWN).any(|g| g.names.len() > CAST_SHOWN)
}

/// The right column has at most this many credit groups (UX-DETAIL-DSN, lead decision 196).
pub const GROUPS_SHOWN: usize = 2;

/// The credit groups of the page (Disney+). Empty: the page uses the cast.
fn credit_groups(d: &DetailsState) -> &[crate::catalog::CreditGroup] {
    d.data.as_ref().map_or(&[], |x| &x.extra.credit_groups[..])
}

/// A line of names of the right column or of "關於": `head` with its colon, the names, and
/// whether 更多 follows them.
struct NameLine {
    /// For the layout log: `head` without the colon.
    label: String,
    head: String,
    names: Vec<Linked>,
    kind: LinkKind,
    more: bool,
}

impl NameLine {
    fn new(label: &str, names: &[Linked], kind: LinkKind) -> NameLine {
        NameLine { label: label.to_string(), head: format!("{label}："), names: names.to_vec(), kind, more: false }
    }

    /// The first `shown` names of a credit group, not links.
    fn group(g: &crate::catalog::CreditGroup, shown: usize) -> NameLine {
        let names = g.names.iter().take(shown).map(|n| Linked { name: n.clone(), id: None }).collect();
        let label = g.heading.trim_end_matches([':', '：']).to_string();
        NameLine { label, head: g.heading.clone(), names, kind: LinkKind::Person, more: g.names.len() > shown }
    }
}

/// The lines of the right column as drawn: the credit groups, then the lines of `right_lines`.
fn right_column(d: &DetailsState) -> Vec<NameLine> {
    let sets = link_sets(d);
    let mut out: Vec<NameLine> = credit_groups(d).iter().take(GROUPS_SHOWN).map(|g| NameLine::group(g, CAST_SHOWN)).collect();
    for (label, _) in right_lines(d) {
        // The names of the line as links (UX-DETAIL-LINKS, REQ-UX-087): the first `CAST_SHOWN`
        // of the cast, all genres, all traits.
        out.push(match label {
            "演員" => NameLine { more: sets.cast.len() > CAST_SHOWN, ..NameLine::new(label, &sets.cast[..sets.cast.len().min(CAST_SHOWN)], LinkKind::Person) },
            "類型" => NameLine::new(label, &sets.genres, LinkKind::Genre),
            _ => NameLine::new(label, &sets.traits, LinkKind::Mood),
        });
    }
    out
}

/// The names of the page with their ids (UX-DETAIL-LINKS, REQ-UX-087): the names of
/// `right_lists`, each with the id the same source gives it (the details, else the
/// `DetailModal`), and the directors and writers of a movie. A name without an id is text.
#[derive(Debug, Default, PartialEq)]
pub struct LinkSets {
    pub cast: Vec<Linked>,
    pub genres: Vec<Linked>,
    pub traits: Vec<Linked>,
    pub directors: Vec<Linked>,
    pub writers: Vec<Linked>,
}

/// `LinkSets` of the page. A show has no directors and writers (REQ-UX-080).
pub fn link_sets(d: &DetailsState) -> LinkSets {
    let Some(x) = d.data.as_ref() else { return LinkSets::default() };
    let [cast, genres, traits] = right_lists(d);
    let (e, m) = (&x.extra, d.modal.as_ref().map(|m| &m.links));
    // The ids of the source the names came from: the details' own lists when they have names.
    let pick = |names: &[String], own: &[Linked], modal: Option<&[Linked]>| -> Vec<Linked> {
        let ids = if own.is_empty() { modal.unwrap_or(&[]) } else { own };
        names.iter().enumerate().map(|(i, n)| Linked { name: n.clone(), id: ids.get(i).filter(|l| l.name == *n).and_then(|l| l.id) }).collect()
    };
    let own = &e.links;
    let movie = x.kind != Kind::Show;
    let credits = |own: &[Linked], modal: Option<&[Linked]>| if !movie { Vec::new() } else if own.is_empty() { modal.unwrap_or(&[]).to_vec() } else { own.to_vec() };
    LinkSets {
        cast: pick(cast, &own.cast, m.map(|l| &l.cast[..])),
        genres: pick(genres, &own.genres, m.map(|l| &l.genres[..])),
        traits: pick(traits, &own.traits, m.map(|l| &l.traits[..])),
        directors: credits(&own.directors, m.map(|l| &l.directors[..])),
        writers: credits(&own.writers, m.map(|l| &l.writers[..])),
    }
}

/// The links of the page in the order of the keyboard focus and of `DetailsState::link_rects`
/// (REQ-UX-087 (5)): the right column (the first `CAST_SHOWN` of the cast, the genres, the
/// traits), then the 關於 section (directors, writers, the whole cast, genres, traits). Only the
/// names with an id.
pub fn page_links(d: &DetailsState) -> Vec<PageLink> {
    page_link_names(d).into_iter().map(|(l, _)| l).collect()
}

/// `page_links` with the name of each link (the heading of the page it opens, never logged).
pub fn page_link_names(d: &DetailsState) -> Vec<(PageLink, String)> {
    let s = link_sets(d);
    let list = |v: &[Linked], kind: LinkKind| -> Vec<(PageLink, String)> { v.iter().filter_map(|l| Some((PageLink { kind, id: l.id? }, l.name.clone()))).collect() };
    let mut out = list(&s.cast[..s.cast.len().min(CAST_SHOWN)], LinkKind::Person);
    out.extend(list(&s.genres, LinkKind::Genre));
    out.extend(list(&s.traits, LinkKind::Mood));
    out.extend(list(&s.directors, LinkKind::Person));
    out.extend(list(&s.writers, LinkKind::Person));
    out.extend(list(&s.cast, LinkKind::Person));
    out.extend(list(&s.genres, LinkKind::Genre));
    out.extend(list(&s.traits, LinkKind::Mood));
    out
}

/// The `Tab` stops of the links (UX-DETAIL-LINKS): the links of the cast in the right column, the
/// links of the right column in all, and all links of the page (`page_links` order).
fn link_stops(d: &DetailsState) -> (usize, usize, usize) {
    let s = link_sets(d);
    let n = |v: &[Linked]| v.iter().filter(|l| l.id.is_some()).count();
    let cast = n(&s.cast[..s.cast.len().min(CAST_SHOWN)]);
    (cast, cast + n(&s.genres) + n(&s.traits), page_links(d).len())
}

/// The 選集 of the details page (REQ-UX-081): a movie's series with at least one card, from the
/// `DetailModal` kept on the page (UX-DETAIL-COLLECTION-NF: not in the details, so a new read of
/// the details after a play keeps it). A show's is not drawn, even with data; a failed request
/// is not drawn.
pub fn collection(d: &DetailsState) -> Option<&crate::catalog::Collection> {
    let kind = d.data.as_ref()?.kind;
    d.modal.as_ref()?.collection.as_ref()?.as_ref().ok().filter(|c| kind != Kind::Show && !c.cards.is_empty())
}

/// A card section of the details page that takes the keyboard focus (REQ-UX-085).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cards {
    /// "《系列名》選集" (REQ-UX-081): `Enter` plays the card.
    Collection,
    /// "類似影片" (REQ-UX-012): `Enter` opens the card's details page.
    Similar,
}

impl Cards {
    /// The name in the log (`details focus=<name> index=<i>`) and in `ring_at=`.
    pub fn name(self) -> &'static str {
        match self {
            Cards::Collection => "collection",
            Cards::Similar => "similar",
        }
    }
}

/// The number of cards of section `c` on the page.
pub fn card_count(d: &DetailsState, c: Cards) -> usize {
    match c {
        Cards::Collection => collection(d).map_or(0, |x| x.cards.len()),
        Cards::Similar => d.similar.cards().len(),
    }
}

/// The card next to card `i` of `n` in a grid of `COLS` per row (REQ-UX-085 (2)). `←` `→`: the
/// one before or after it in its row; the row ends stay. `↑` `↓`: the same column of the row
/// above or below, else the last card of that row; the first and the last row stay.
pub fn grid_step(i: usize, n: usize, dir: Dir) -> usize {
    let cols = crate::theme::similar::COLS;
    let last_row = n.saturating_sub(1) / cols;
    match dir {
        Dir::Left if !i.is_multiple_of(cols) => i - 1,
        Dir::Right if i % cols + 1 < cols && i + 1 < n => i + 1,
        Dir::Up if i >= cols => i - cols,
        Dir::Down if i / cols < last_row => (i + cols).min(n - 1),
        _ => i,
    }
}

/// The height of the open season list of `n` seasons under the drop-down button, with the space
/// above it and its frame line (UX-DETAIL-KEYNAV design 4).
pub fn season_list_h(n: usize) -> f32 {
    SEASON_MENU_GAP + 2.0 * SEASON_LIST_PAD + n as f32 * SEASON_ITEM_H + 2.0
}

/// The button of the row that has the keyboard focus (`DetailsState::list_focus`, `remind_focus`).
fn row_current(d: &DetailsState) -> RowButton {
    if d.remind_focus {
        RowButton::Remind
    } else if d.list_focus {
        RowButton::MyList
    } else {
        RowButton::Play
    }
}

/// A stop of `Tab` on the details page (REQ-UX-085 (1)), in page order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    Play,
    Remind,
    List,
    More,
    Season,
    Trailer(usize),
    Card(Cards),
    /// Link `i` of `page_links` (UX-DETAIL-LINKS, REQ-UX-087 (5)).
    Link(usize),
}

// ---------------------------------------------------------------------------------------------
// Page state (no egui: unit tested)

impl Model {
    /// The current episode of the show of the details page, from the card cache (`cur`, lead
    /// decision 112), else the one the page found itself (`DetailsState::own_current`,
    /// DEF-DSN-EPISODE-ROW). None: a movie, not read yet, none, or the read failed.
    fn details_current(&self) -> Option<&CurrentEp> {
        let d = self.details.as_ref().filter(|d| d.item.kind == Kind::Show)?;
        match self.cur.get(&d.key) {
            Some(Cur::Ready(Some(e))) => Some(e),
            _ => d.own_current.as_ref(),
        }
    }

    /// The progress line of the details page (REQ-UX-077). A movie: its bookmark and length (the
    /// details, else the home item). A show: its current episode (`details_current`).
    pub fn details_progress(&self) -> Option<(f32, String)> {
        let d = self.details.as_ref()?;
        if d.item.kind != Kind::Show {
            let x = d.data.as_ref();
            return progress_line(x.and_then(|x| x.bookmark_s).or(d.item.bookmark_s), x.and_then(|x| x.runtime_s).or(d.item.runtime_s));
        }
        let e = self.details_current()?;
        progress_line(e.bookmark_s, e.runtime_s)
    }

    /// The current episode of a show for the left column (REQ-UX-067): "第 N 季第 M 集：集名", and
    /// its synopsis when its season is loaded. None: no current episode (the title's synopsis).
    pub fn details_episode(&self) -> Option<(String, Option<String>)> {
        let e = self.details_current()?;
        let d = self.details.as_ref()?;
        let synopsis = d.episodes.iter().find(|x| x.id == e.id).and_then(|x| x.synopsis.clone()).filter(|s| !s.is_empty());
        Some((episode_text(e), synopsis))
    }

    /// 更多 (REQ-UX-080), a click or `Enter` on it: the keyboard focus on it, the page to the
    /// "關於" section (`PageFit::about_line`). No request. Log `details more id=<id> top=<line>`.
    pub fn more_press(&mut self, now: Instant) {
        let Some(d) = self.details.as_mut().filter(|d| cast_more(d)) else { return };
        d.more_focus = true;
        d.link_focus = None;
        d.list_focus = false;
        d.remind_focus = false;
        d.trailer_focus = false;
        if let Some(top) = d.fit.about_line(d.episodes.len()) {
            d.ep_top = top;
        }
        let line = format!("details more id={} top={}", d.key.id, d.ep_top);
        self.log(now, line);
    }

    /// `Tab` on the details page (REQ-UX-085 (1), UX-DETAIL-KEYNAV design 1): play, 我的清單,
    /// 更多, the season list, each trailer item, the first 選集 card, the first 類似影片 card, then
    /// play again. A part the page does not have is left out. An open season list closes first.
    /// Log `details focus=<part>`; the page shows the part (`details_reveal`).
    pub fn details_tab_next(&mut self, now: Instant) {
        let Some(key) = self.details.as_ref().map(|d| d.key.clone()) else { return };
        let has_list = self.list_button(&key).is_some();
        let has_remind = self.remind_button(&key).is_some();
        self.season_menu_close(now);
        let Some(d) = self.details.as_mut() else { return };
        // The links of the right column come in reading order, 更多 after those of the cast; the
        // links of the 關於 section are the last stops (UX-DETAIL-LINKS).
        let (cast_links, right_links, all_links) = link_stops(d);
        let mut stops = vec![Stop::Play];
        stops.extend(has_remind.then_some(Stop::Remind));
        stops.extend(has_list.then_some(Stop::List));
        stops.extend((0..cast_links).map(Stop::Link));
        stops.extend(cast_more(d).then_some(Stop::More));
        stops.extend((cast_links..right_links).map(Stop::Link));
        stops.extend(season_menu(d).then_some(Stop::Season));
        let cards = [Cards::Collection, Cards::Similar].into_iter().filter(|&c| card_count(d, c) > 0).map(Stop::Card);
        let trailers = (0..d.trailers.len()).map(Stop::Trailer);
        // Reading order: Disney+ has the cards above the trailers (`similar_first`).
        if similar_first(d) {
            stops.extend(cards.chain(trailers));
        } else {
            stops.extend(trailers.chain(cards));
        }
        stops.extend((right_links..all_links).map(Stop::Link));
        let from = match d.card_focus {
            Some((c, _)) => Stop::Card(c),
            None if d.link_focus.is_some() => Stop::Link(d.link_focus.unwrap_or(0)),
            None if d.season_focus => Stop::Season,
            None if d.more_focus => Stop::More,
            None if d.trailer_focus => Stop::Trailer(d.trailer_at),
            None if d.remind_focus => Stop::Remind,
            None if d.list_focus => Stop::List,
            None => Stop::Play,
        };
        let to = stops.iter().position(|s| *s == from).map_or(Stop::Play, |i| stops[(i + 1) % stops.len()]);
        d.list_focus = to == Stop::List;
        d.remind_focus = to == Stop::Remind;
        d.more_focus = to == Stop::More;
        d.season_focus = to == Stop::Season;
        d.trailer_focus = false;
        d.card_focus = None;
        d.link_focus = if let Stop::Link(i) = to { Some(i) } else { None };
        let line = match to {
            Stop::Link(i) => format!("details focus=link index={i}"),
            Stop::Play => "details focus=play".to_string(),
            Stop::List => "details focus=mylist".to_string(),
            Stop::Remind => "details focus=remind".to_string(),
            Stop::More => "details focus=more".to_string(),
            Stop::Season => "details focus=season".to_string(),
            // The first item as UX-TRAILER-BTN (`details focus=trailer`), the others with their index.
            Stop::Trailer(0) => {
                self.trailer_focus_first(now);
                self.details_reveal(now);
                return;
            }
            Stop::Trailer(i) => {
                d.trailer_focus = true;
                d.trailer_at = i;
                format!("details focus=trailer index={i}")
            }
            Stop::Card(c) => {
                d.card_focus = Some((c, 0));
                format!("details focus={} index=0", c.name())
            }
        };
        self.log(now, line);
        self.details_reveal(now);
    }

    /// `Enter` on the season list (REQ-UX-085 (4)): it opens, the shown season highlighted. Log
    /// `details season menu open`.
    pub fn season_menu_open(&mut self, now: Instant) {
        let Some(d) = self.details.as_mut().filter(|d| season_menu(d) && d.season_menu.is_none()) else { return };
        d.season_menu = Some(d.season);
        let keys = d.season_focus;
        self.log(now, "details season menu open");
        // From the keyboard: the list shows whole. A click leaves the page where it is.
        if keys {
            self.details_reveal(now);
        }
    }

    /// Close the open season list (`Esc`, `Tab`, a click outside it), no season switch. Log
    /// `details season menu close`. Returns whether it was open.
    pub fn season_menu_close(&mut self, now: Instant) -> bool {
        let Some(d) = self.details.as_mut().filter(|d| d.season_menu.is_some()) else { return false };
        d.season_menu = None;
        self.log(now, "details season menu close");
        true
    }

    /// `↑` `↓` in the open season list: the highlight moves; the ends stay. `←` `→`: nothing.
    pub(crate) fn season_menu_step(&mut self, dir: Dir) {
        let Some(d) = self.details.as_mut() else { return };
        let Some(i) = d.season_menu else { return };
        d.season_menu = Some(match dir {
            Dir::Up => i.saturating_sub(1),
            Dir::Down => (i + 1).min(d.seasons.len().saturating_sub(1)),
            _ => i,
        });
    }

    /// `Enter` in the open season list: it closes and the highlighted season is shown
    /// (`select_season`, REQ-BRW-021). The keyboard focus stays on the list.
    pub fn season_menu_enter(&mut self, now: Instant) {
        let Some(i) = self.details.as_ref().and_then(|d| d.season_menu) else { return };
        self.season_pick(i, now);
    }

    /// Season `i` from the season list (`Enter` or a click on it): the list closes, the season
    /// switches when it is another one.
    fn season_pick(&mut self, i: usize, now: Instant) {
        self.season_menu_close(now);
        if self.details.as_ref().is_some_and(|d| d.season != i) {
            self.select_season(i, now);
        }
        if self.details.as_ref().is_some_and(|d| d.season_focus) {
            self.details_reveal(now);
        }
    }

    /// An arrow key on a card (REQ-UX-085 (2)): the card next to it in its grid (`grid_step`).
    /// Log `details focus=<section> index=<i>` when it moves; the page shows the card.
    pub(crate) fn card_step(&mut self, dir: Dir, now: Instant) {
        let Some(d) = self.details.as_mut() else { return };
        let Some((c, i)) = d.card_focus else { return };
        let n = card_count(d, c);
        if n == 0 {
            return;
        }
        let to = grid_step(i.min(n - 1), n, dir);
        if to == i {
            return;
        }
        d.card_focus = Some((c, to));
        self.log(now, format!("details focus={} index={to}", c.name()));
        self.details_reveal(now);
    }

    /// `Enter` on a card (REQ-UX-085 (3)): a 類似影片 card opens its details page
    /// (`similar_open`), a 選集 card plays its title (`collection_play`). The focus stays on the
    /// card of this page for when it comes back.
    pub fn card_enter(&mut self, now: Instant) {
        match self.details.as_ref().and_then(|d| d.card_focus) {
            Some((Cards::Similar, i)) => self.similar_open(i, now),
            Some((Cards::Collection, i)) => self.collection_play(i, now),
            None => {}
        }
    }

    /// A card of the 選集 section (REQ-UX-081): play that title at once, without its details page
    /// (the direct play of DEF-PLAY-OPENS-DETAIL, the loading screen of REQ-UX-070). This page
    /// waits under it (`details_prev`); the play ends back on it (`Model::after_play`).
    pub fn collection_play(&mut self, i: usize, now: Instant) {
        let Some(d) = self.details.as_ref() else { return };
        let Some(item) = collection(d).and_then(|c| c.cards.get(i)).map(|s| s.item.clone()) else { return };
        let service = d.key.service;
        self.log(now, format!("page=details collection play index={i} id={}", item.id));
        if let Some(d) = self.details.take() {
            self.details_prev.push(d);
        }
        let (key, show) = self.load_details(service, item, true, now);
        self.log(now, format!("play direct load id={} kind={}", key.id, if show { "show" } else { "movie" }));
        self.home.head.play_pending = Some((key, "collection"));
        self.billboard_play_check(now);
    }

    /// `←` `→` on the button row (REQ-UX-079): the keyboard focus moves to the next button. The
    /// ends stay. Log `details focus=<button>` as `Tab` does.
    pub(crate) fn details_side(&mut self, dir: Dir, now: Instant) {
        let Some(key) = self.details.as_ref().map(|d| d.key.clone()) else { return };
        // The 讚 button takes the mouse only (UX-RATING-NF): `←` `→` stay on the other buttons.
        let buttons = row_buttons(self.remind_button(&key).is_some(), self.list_button(&key).is_some(), false);
        let Some(d) = self.details.as_mut() else { return };
        // The trailer item and 更多 are not on the row (UX-TRAILER-BTN, REQ-UX-080): `Tab` leaves
        // them.
        if !d.row_focus() {
            return;
        }
        let from = row_current(d);
        let to = row_step(&buttons, from, dir == Dir::Right);
        if to == from {
            return;
        }
        d.list_focus = to == RowButton::MyList;
        d.remind_focus = to == RowButton::Remind;
        self.log(now, format!("details focus={}", to.name()));
        self.details_reveal(now);
    }

    /// After `Tab` or `←` `→` on the buttons (design 4.4), or a move on the cards (REQ-UX-085
    /// (5)): scroll the page so the focused part shows (the trailer item, 更多, the season list
    /// or the card), else the top (the buttons are on the picture). Log
    /// `details reveal top=<line>` when it moves.
    pub(crate) fn details_reveal(&mut self, now: Instant) {
        let Some(d) = self.details.as_mut() else { return };
        let n = d.episodes.len();
        let card = d.card_focus.and_then(|(c, i)| {
            let (top, width) = match c {
                Cards::Collection => d.fit.collection,
                Cards::Similar => d.fit.similar,
            }?;
            let r = crate::browse_similar::card_rect(i, 0.0, top, width);
            Some((r.top(), r.bottom()))
        });
        // The open season list under the button shows too.
        let list = d.season_menu.map_or(0.0, |_| season_list_h(d.seasons.len()));
        let season = d.fit.season.filter(|_| d.season_focus).map(|(y0, y1)| (y0, y1 + list));
        let link = d.link_focus.and_then(|i| d.link_rects.get(i)).copied().filter(|r| *r != (0.0, 0.0));
        let (y0, y1) = match (link, d.fit.trailer.filter(|_| d.trailer_focus), d.fit.more.filter(|_| d.more_focus), season, card) {
            (Some(t), ..) | (None, Some(t), ..) | (None, None, Some(t), ..) | (None, None, None, Some(t), _) | (None, None, None, None, Some(t)) => t,
            // The buttons are on the picture: the top.
            _ => (0.0, 0.0),
        };
        let top = d.fit.line_showing(y0, y1, d.ep_top, n);
        if top != d.ep_top {
            d.ep_top = top;
            self.log(now, format!("details reveal top={top}"));
        }
    }

    /// The play button's episode of a show (REQ-UX-011), once the details and the episodes of
    /// the shown season are loaded. The first time only, the page may switch to another season
    /// first: the season of the service's current episode, then the next season when the last
    /// episode of that one is watched. The pick is made when that season is loaded. The episode
    /// focus goes to the pick, so `Enter` plays it. A pick from the current episode
    /// (`Pick::auto`) is made again after each new read of the details or the episodes while
    /// the current episode is in the shown season (DEF-EPISODE-ROW-STALE): the same rule, on the
    /// episodes as loaded (no new request), no focus change. Log `play pick ...` when it changes.
    pub(crate) fn settle_pick(&mut self, now: Instant) {
        let Some(d) = self.details.as_mut() else { return };
        if d.item.kind != Kind::Show || d.load != Load::Ready || d.ep_load != Some(Load::Ready) {
            return;
        }
        let current = d.data.as_ref().and_then(|x| x.current_episode.clone());
        let found = pick_episode(&d.episodes, current.as_ref().map(|c| c.id.as_str()));
        let here = current.as_ref().is_some_and(|c| d.episodes.iter().any(|e| e.id == c.id));
        if let Some(old) = d.pick {
            let new = pick_of(d, found, true).filter(|p| old.auto && here && *p != old);
            if let Some(p) = new {
                d.pick = Some(p);
            }
            own_current_update(d, current.is_some());
            if let Some(p) = new {
                self.log_pick(p, now);
            }
            return;
        }
        if d.auto_season {
            let to = current
                .as_ref()
                .and_then(|c| c.season)
                .and_then(|n| d.seasons.iter().position(|s| s.number == n))
                .filter(|&si| si != d.season && !here)
                .map(|si| (si, "current episode"))
                .or_else(|| next_season(d).filter(|_| found == Some(EpPick::NextSeason)).map(|si| (si, "next season")));
            // After the season of the current episode, its next season may still come.
            d.auto_season = to.is_some_and(|(_, why)| why == "current episode");
            if let Some((si, why)) = to {
                d.auto_next = why == "next season" && here;
                self.log(now, format!("play pick: season index={si} ({why})"));
                self.select_season(si, now);
                return;
            }
        }
        let auto = current.is_some() && (here || std::mem::take(&mut d.auto_next));
        let Some(pick) = pick_of(d, found, auto) else { return };
        d.pick = Some(pick);
        own_current_update(d, current.is_some());
        // The page opens at its top (design 4.4): the focus goes to the pick, no scroll.
        if pick.season == d.season {
            d.ep_focus = pick.index;
        }
        self.log_pick(pick, now);
    }

    /// Log `play pick season=<n> episode=<n> id=<id> resume=<bool>` (id `-`: another season).
    fn log_pick(&mut self, pick: Pick, now: Instant) {
        let Some(d) = self.details.as_ref() else { return };
        let id = d.episodes.get(pick.index).filter(|_| pick.season == d.season).map_or("-".to_string(), |e| e.id.clone());
        let line = format!("play pick season={} episode={} id={id} resume={}", pick.season_no, pick.number, pick.resume);
        self.log(now, line);
    }

    /// The play button: the movie, or the pick of the show. The pick in another season than
    /// the one shown: that season loads first, then the pick plays (as the next season of
    /// UX-NEXT does).
    pub fn play_button(&mut self, now: Instant) {
        let Some(d) = self.details.as_ref() else { return };
        if d.item.kind != Kind::Show {
            self.request_play(None, now);
            return;
        }
        let Some(p) = d.pick else {
            self.log(now, "play: no episode to play yet");
            return;
        };
        if p.season == d.season {
            self.request_play(Some(p.index), now);
        } else {
            self.log(now, format!("play button: season index={} first", p.season));
            self.select_season(p.season, now);
            self.play_first = Some((p.season, p.index, 0));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Drawing

/// What the user did on the details page in this frame.
enum Hit {
    Close,
    Retry,
    Play,
    /// The picture at the top: as the play button (UX-CLICK-PLAY, NF-OBS-1220 item 52).
    Picture,
    List,
    /// The 提醒我 bell (UX-REMIND).
    Remind,
    /// The 讚 button (UX-RATING-NF).
    Thumb,
    /// A season of the open season list (REQ-UX-085 (4)).
    Season(usize),
    /// The season drop-down button: the list opens or closes.
    SeasonMenu,
    /// A click outside the open season list: it closes.
    SeasonMenuClose,
    Episode(usize),
    /// Trailer item `i` (UX-TRAILER-LIST).
    Trailer(usize),
    /// A card of the "類似影片" section (UX-DETAIL-SIMILAR).
    Similar(usize),
    /// A card of the "選集" section (UX-DETAIL-COLLECTION): play it.
    Collection(usize),
    /// The 更多 link of the right column (REQ-UX-080).
    More,
    /// Link `i` of the names of the page (`page_links`, UX-DETAIL-LINKS, REQ-UX-087).
    Link(usize),
}

/// The 16:9 `uv` that covers `r` (cut at the top and bottom, or at the sides).
fn cover_uv(r: Rect) -> Rect {
    let (ra, ia) = (r.width() / r.height().max(1.0), 16.0 / 9.0);
    if ra > ia {
        let h = ia / ra;
        Rect::from_min_max(Pos2::new(0.0, (1.0 - h) / 2.0), Pos2::new(1.0, (1.0 + h) / 2.0))
    } else {
        let w = ra / ia;
        Rect::from_min_max(Pos2::new((1.0 - w) / 2.0, 0.0), Pos2::new((1.0 + w) / 2.0, 1.0))
    }
}

fn layer_id() -> egui::Id {
    egui::Id::unique("details-layer")
}

fn panel_id() -> egui::Id {
    egui::Id::unique("details-panel")
}

/// The dark layer and the panel of the details page take clicks only so the page under them
/// gets none: no hand pointer on them (REQ-UX-065, `App::cursor`).
pub fn no_hand(id: egui::Id) -> bool {
    id == layer_id() || id == panel_id()
}

/// The 我的清單 button of a drawn details page, for the `NFVIEW_UI_LAYOUT` line.
pub struct ListShown {
    pub rect: Rect,
    pub button: ListButton,
    pub focused: bool,
}

/// The 提醒我 bell of a drawn details page, for the `NFVIEW_UI_LAYOUT` line (UX-REMIND).
pub struct RemindShown {
    pub rect: Rect,
    pub button: RemindButton,
    pub focused: bool,
}

/// The episode list and drags (UX-FLICK-SCROLL): `clicks` false drops the clicks of this frame
/// (a drag ended, or the press stopped a fling); `list` is set to the episode list's rectangle.
/// Right-click menu (UX-CONTEXT-MENU-BROWSE, REQ-UX-075): `focus` is set to the focused episode
/// and its line when it is in view and has the keyboard focus (not the 我的清單 button);
/// `right` to the episode right-clicked in this frame and the pointer.
#[derive(Default)]
pub struct EpDrag {
    pub clicks: bool,
    pub list: Option<Rect>,
    pub focus: Option<(usize, Rect)>,
    pub right: Option<(usize, Pos2)>,
    /// Set to the current trailer item's rectangle when it is drawn (UX-TRAILER-BTN,
    /// UX-TRAILER-LIST, the layout line).
    pub trailer: Option<Rect>,
    /// Top and bottom of each link of the page's names, from the content top, in the order of
    /// `page_links` (UX-DETAIL-LINKS): `place_links` fills it; `draw_details` moves it to
    /// `DetailsState::link_rects`.
    pub links: Vec<(f32, f32)>,
}

/// Columns of the trailer items in a section `width` wide (`docs/design/UX-TRAILER-LIST.md`
/// 1.1): as many 242 wide items as fit, at most `TRAILER_COLS`, at least 1.
pub fn trailer_cols(width: f32) -> usize {
    (((width + TRAILER_COL_GAP) / (TRAILER_W + TRAILER_COL_GAP)).floor() as usize).clamp(1, TRAILER_COLS)
}

/// Height of the trailer section with `n` items, `width` wide (design 1.3). One row:
/// `TRAILER_SECTION_H`, as UX-TRAILER-BTN. 0 with no item.
pub fn trailer_section_h(n: usize, width: f32) -> f32 {
    if n == 0 {
        return 0.0;
    }
    let rows = n.div_ceil(trailer_cols(width)) as f32;
    TRAILER_SECTION_H + (rows - 1.0) * (TRAILER_ITEM_H + TRAILER_ROW_GAP)
}

/// The rectangle of trailer item `i` (thumbnail and title) of a section drawn from (`left`,
/// `top`), `width` wide (design 1.1).
pub fn trailer_rect(i: usize, left: f32, top: f32, width: f32) -> Rect {
    let cols = trailer_cols(width);
    let (row, col) = ((i / cols) as f32, (i % cols) as f32);
    let min = Pos2::new(left + col * (TRAILER_W + TRAILER_COL_GAP), top + TRAILER_GAP + TRAILER_HEADING_H + TRAILER_GAP + row * (TRAILER_ITEM_H + TRAILER_ROW_GAP));
    Rect::from_min_size(min, Vec2::new(TRAILER_W, TRAILER_ITEM_H))
}

/// The length at the top right of a trailer thumbnail (design 1.2): `length_text`, at least
/// "1 分鐘". None without a length.
pub fn trailer_length_text(t: &crate::catalog::Trailer) -> Option<String> {
    t.runtime_s.filter(|&s| s > 0).map(|s| length_text(s.max(30)))
}

/// The picture cache key of a trailer item: the page's when its picture is the page's backdrop
/// (UX-TRAILER-DSN: the Disney+ thumbnail, no second download), else the trailer's own.
fn trailer_image_key(d: &DetailsState, t: &crate::catalog::Trailer) -> TitleKey {
    let backdrop = d.data.as_ref().and_then(|x| x.backdrop.as_ref());
    if t.image.is_some() && t.image.as_ref() == backdrop { d.key.clone() } else { TitleKey::new(d.key.service, t.id.clone()) }
}

/// The "預告及更多資訊" section from `top` (UX-TRAILER-BTN, UX-TRAILER-LIST): heading, then the
/// items in rows (`trailer_rect`). Each item: a thumbnail (the picture, else the placeholder) with
/// a play mark and the length, then its title ("預告片" without one). `focus`: the item with the
/// keyboard focus ring. Returns each item's rectangle and the item clicked.
#[allow(clippy::too_many_arguments)]
fn draw_trailers(
    ui: &mut egui::Ui,
    clip: Rect,
    left: f32,
    top: f32,
    width: f32,
    d: &DetailsState,
    focus: Option<usize>,
    tex: &mut dyn FnMut(&egui::Context, &TitleKey, &Image) -> Option<egui::TextureId>,
) -> (Vec<Rect>, Option<usize>) {
    use crate::theme::similar::{CORNER_BG, CORNER_MARGIN, CORNER_PAD, FONT_CORNER, RADIUS_CORNER};
    let p = ui.painter().clone();
    let y = top + TRAILER_GAP;
    p.text(Pos2::new(left, y + TRAILER_HEADING_H / 2.0), Align2::LEFT_CENTER, "預告及更多資訊", FontId::proportional(FONT_TRAILER_HEADING), Color32::WHITE);
    let mut rects = Vec::with_capacity(d.trailers.len());
    let mut clicked = None;
    for (i, t) in d.trailers.iter().enumerate() {
        let item = trailer_rect(i, left, top, width);
        rects.push(item);
        if !clip.intersects(item.expand(6.0)) {
            continue;
        }
        let thumb = Rect::from_min_size(item.min, Vec2::new(TRAILER_W, TRAILER_H));
        // The first item keeps the id of UX-TRAILER-BTN.
        let id = if i == 0 { egui::Id::unique("details-trailer") } else { egui::Id::unique(("details-trailer", i)) };
        if ui.interact(item, id, Sense::click()).clicked() {
            clicked = Some(i);
        }
        match t.image.as_ref().and_then(|img| tex(ui.ctx(), &trailer_image_key(d, t), img)) {
            Some(tx) => {
                p.image(tx, thumb, cover_uv(thumb), Color32::WHITE);
            }
            None => {
                p.rect_filled(thumb, RADIUS_STILL, STILL_BG);
            }
        }
        // A play mark in the middle (neutral colours, no logo).
        let c = thumb.center();
        p.add(egui::Shape::convex_polygon(vec![Pos2::new(c.x - 12.0, c.y - 16.0), Pos2::new(c.x + 16.0, c.y), Pos2::new(c.x - 12.0, c.y + 16.0)], Color32::WHITE, Stroke::NONE));
        if let Some(text) = trailer_length_text(t) {
            let g = p.layout_no_wrap(text, FontId::proportional(FONT_CORNER), Color32::WHITE);
            let size = g.size() + Vec2::new(2.0 * CORNER_PAD, 4.0);
            let b = Rect::from_min_size(Pos2::new(thumb.right() - CORNER_MARGIN - size.x, thumb.top() + CORNER_MARGIN), size);
            p.rect_filled(b, RADIUS_CORNER, CORNER_BG);
            p.galley(b.center() - g.size() / 2.0, g, Color32::WHITE);
        }
        let title = t.title.as_deref().map(str::trim).filter(|x| !x.is_empty()).unwrap_or("預告片");
        let mut job = egui::text::LayoutJob::simple_singleline(title.to_string(), FontId::proportional(FONT_TRAILER_TITLE), Color32::WHITE);
        job.wrap = egui::text::TextWrapping::truncate_at_width(TRAILER_W);
        let g = ui.fonts_mut(|f| f.layout_job(job));
        p.galley(Pos2::new(item.left(), thumb.bottom() + TRAILER_TITLE_GAP), g, Color32::WHITE);
        if focus == Some(i) {
            p.rect_stroke(item.expand(FOCUS_GAP), RADIUS_STILL + FOCUS_GAP, Stroke::new(FOCUS_W, FOCUS), StrokeKind::Outside);
        }
    }
    (rects, clicked)
}

/// What `draw_details` drew: the 我的清單 button, and the `[ui] layout details` line (no title
/// or episode name, REQ-UX-077 to 079 checks, REQ-STY-007).
pub struct Shown {
    pub list: Option<ListShown>,
    pub remind: Option<RemindShown>,
    pub layout: Option<String>,
    /// The kind of title on the picture once the details are loaded (REQ-UX-084): `logo` or
    /// `text`, for the `[ui] detail title` line.
    pub title: Option<&'static str>,
    /// A click in this frame moved the page's target (更多): the caller animates to it
    /// (UX-SMOOTH-SCROLL) instead of the jump of a change made outside the input.
    pub smooth: bool,
}

/// One info line (`info_lines`) from (`x`, `y`): its parts `FACT_GAP` apart, centred on the line.
/// Returns its height.
pub(crate) fn draw_facts(p: &egui::Painter, x: f32, y: f32, facts: &[Fact]) -> f32 {
    let galleys: Vec<_> = facts
        .iter()
        .map(|f| match f {
            Fact::Text(t) => (false, p.layout_no_wrap(t.clone(), FontId::proportional(FONT_FACT), FACT)),
            Fact::Badge(t) => (true, p.layout_no_wrap(t.clone(), FontId::proportional(FONT_BADGE), Color32::WHITE)),
        })
        .collect();
    let h = galleys.iter().map(|(b, g)| g.size().y + if *b { 4.0 } else { 0.0 }).fold(0.0, f32::max);
    let cy = y + h / 2.0;
    let mut x = x;
    for (badge, g) in galleys {
        let size = g.size();
        if badge {
            let r = Rect::from_min_size(Pos2::new(x, cy - size.y / 2.0 - 2.0), Vec2::new(size.x + 2.0 * BADGE_PAD, size.y + 4.0));
            p.rect_stroke(r, RADIUS_BADGE, Stroke::new(1.0, BADGE_RING), StrokeKind::Inside);
            p.galley(Pos2::new(x + BADGE_PAD, cy - size.y / 2.0), g, Color32::WHITE);
            x = r.right() + FACT_GAP;
        } else {
            p.galley(Pos2::new(x, cy - size.y / 2.0), g, FACT);
            x += size.x + FACT_GAP;
        }
    }
    h
}

/// A round button of the row (REQ-UX-079): fill, ring and icon (`+`, or a check for "移除").
fn draw_round(p: &egui::Painter, r: Rect, hovered: bool, check: bool) {
    let c = r.center();
    p.circle_filled(c, ROUND / 2.0, if hovered { ROUND_BG_HOVER } else { ROUND_BG });
    p.circle_stroke(c, ROUND / 2.0 - 1.0, Stroke::new(2.0, ROUND_RING));
    let s = Stroke::new(2.0, ROUND_ICON);
    if check {
        p.line(vec![c + Vec2::new(-7.0, 0.0), c + Vec2::new(-2.0, 5.0), c + Vec2::new(7.0, -5.0)], s);
    } else {
        p.line_segment([c + Vec2::new(-7.0, 0.0), c + Vec2::new(7.0, 0.0)], s);
        p.line_segment([c + Vec2::new(0.0, -7.0), c + Vec2::new(0.0, 7.0)], s);
    }
}

/// The 提醒我 bell in `r` (UX-REMIND, REQ-UX-082): a round button as the others, a plain bell
/// (neutral, not the icon of a service, REQ-UX-050): a dome with a rim and a clapper. `on`: the
/// reminder is set, the bell is filled in the icon colour with a small dot at its top right.
fn draw_bell(p: &egui::Painter, r: Rect, hovered: bool, on: bool) {
    let c = r.center();
    p.circle_filled(c, ROUND / 2.0, if hovered { ROUND_BG_HOVER } else { ROUND_BG });
    p.circle_stroke(c, ROUND / 2.0 - 1.0, Stroke::new(2.0, ROUND_RING));
    let s = Stroke::new(2.0, ROUND_ICON);
    // The dome: a half circle on the rim, with the sides down to it.
    let (top, rim) = (c.y - 6.0, c.y + 5.0);
    let rad = 6.0;
    let mut pts = vec![Pos2::new(c.x - rad, rim)];
    pts.push(Pos2::new(c.x - rad, top + rad));
    for i in 0..=8 {
        let a = std::f32::consts::PI * (1.0 + i as f32 / 8.0);
        pts.push(Pos2::new(c.x + rad * a.cos(), top + rad + rad * a.sin()));
    }
    pts.push(Pos2::new(c.x + rad, rim));
    if on {
        p.add(egui::Shape::convex_polygon(pts.clone(), ROUND_ICON, s));
    } else {
        p.add(egui::Shape::line(pts, s));
    }
    // The rim and the clapper.
    p.line_segment([Pos2::new(c.x - rad - 2.0, rim), Pos2::new(c.x + rad + 2.0, rim)], s);
    p.circle_filled(Pos2::new(c.x, rim + 4.0), 1.8, ROUND_ICON);
    if on {
        p.circle_filled(c + Vec2::new(rad + 2.0, -rad - 1.0), 3.0, ROUND_ICON);
    }
}

/// The 讚 button of the row: the round button with the text 讚; rated, the ring is filled and the
/// text is dark (UX-RATING-NF). Dimmed while a change is in flight.
fn draw_thumb(p: &egui::Painter, r: Rect, hovered: bool, b: ThumbButton) {
    let c = r.center();
    p.circle_filled(c, ROUND / 2.0, if hovered { ROUND_BG_HOVER } else { ROUND_BG });
    p.circle_stroke(c, ROUND / 2.0 - 1.0, Stroke::new(2.0, ROUND_RING));
    let ink = if b.up { ROUND_BG } else { ROUND_ICON };
    if b.up {
        p.circle_filled(c, ROUND / 2.0 - 4.0, ROUND_ICON);
    }
    let ink = if b.busy { ROUND_RING } else { ink };
    p.text(c, egui::Align2::CENTER_CENTER, crate::browse_home::THUMB_UP_TEXT, FontId::proportional(ROUND * 0.45), ink);
}

/// The round close button in `r` (REQ-STY-011 (5), design 1.5): a circle and an X.
fn draw_close(p: &egui::Painter, r: Rect, hovered: bool) {
    let c = r.center();
    p.circle_filled(c, CLOSE_D / 2.0, if hovered { CLOSE_BG_HOVER } else { CLOSE_BG });
    let s = Stroke::new(CLOSE_STROKE, CLOSE_ICON);
    p.line_segment([c + Vec2::new(-CLOSE_X, -CLOSE_X), c + Vec2::new(CLOSE_X, CLOSE_X)], s);
    p.line_segment([c + Vec2::new(-CLOSE_X, CLOSE_X), c + Vec2::new(CLOSE_X, -CLOSE_X)], s);
}

/// The shade over the lower part of the picture area (design 1.2): the `HERO_SHADE` stops from
/// its bottom up.
fn draw_hero_shade(p: &egui::Painter, hero: Rect) {
    let mut mesh = egui::Mesh::default();
    for (i, (f, c)) in HERO_SHADE.iter().enumerate() {
        let y = hero.bottom() - f * hero.height();
        mesh.colored_vertex(Pos2::new(hero.left(), y), *c);
        mesh.colored_vertex(Pos2::new(hero.right(), y), *c);
        if i > 0 {
            let b = 2 * i as u32;
            mesh.add_triangle(b - 2, b - 1, b);
            mesh.add_triangle(b - 1, b + 1, b);
        }
    }
    p.add(mesh);
}

/// The box of the title logo `img` (REQ-STY-006, design 1.4): from `left`, its bottom at
/// `bottom`; `LOGO_W` of the panel width wide, as high as the logo's ratio gives, at most
/// `LOGO_MAX_H` of the picture height (then narrower, same ratio).
pub fn logo_rect(img: &Image, left: f32, bottom: f32, panel_w: f32, hero_h: f32) -> Rect {
    let mut w = panel_w * LOGO_W;
    let mut h = w * img.height.max(1) as f32 / img.width.max(1) as f32;
    let max_h = hero_h * LOGO_MAX_H;
    if h > max_h {
        w *= max_h / h;
        h = max_h;
    }
    Rect::from_min_size(Pos2::new(left, bottom - h), Vec2::new(w, h))
}

/// The part of `r` an image of `size` takes at its ratio, at the bottom left (a logo whose
/// picture has another ratio than its data says: not cut, not stretched).
fn contain(r: Rect, size: [usize; 2]) -> Rect {
    let (w, h) = (size[0] as f32, size[1] as f32);
    if w <= 0.0 || h <= 0.0 {
        return r;
    }
    let k = (r.width() / w).min(r.height() / h);
    Rect::from_min_size(Pos2::new(r.left(), r.bottom() - h * k), Vec2::new(w * k, h * k))
}

fn rect_text(r: Rect) -> String {
    format!("{:.0},{:.0},{:.0},{:.0}", r.left(), r.top(), r.width(), r.height())
}

/// The rectangle of the last `n` characters of a laid-out text (the 更多 link), from the galley's
/// origin. None: they are not shown (cut by the row limit).
fn tail_rect(g: &egui::Galley, n: usize, font: f32) -> Option<Rect> {
    let total = g.text().chars().count();
    if g.elided || total < n {
        return None;
    }
    let at = |i: usize| g.pos_from_cursor(egui::text::CCursor::new(i));
    let mut r: Option<Rect> = None;
    for i in total - n..total {
        let (a, b) = (at(i), at(i + 1));
        let right = if (b.top() - a.top()).abs() < 0.5 && b.left() > a.left() { b.left() } else { a.left() + font };
        let c = Rect::from_min_max(Pos2::new(a.left(), a.top()), Pos2::new(right, a.bottom()));
        r = Some(r.map_or(c, |x| x.union(c)));
    }
    r
}

/// A line of names of the page, `head` (the label with its colon) then `a, b, c`
/// (UX-DETAIL-LINKS, REQ-UX-087): the layout job, and for each name with an id its place in the
/// text (character range) and its link. The label is grey, the names white, `, ` between them, as the right column always was.
fn names_job(head: &str, names: &[Linked], kind: LinkKind, font: f32, label_color: Color32) -> (egui::text::LayoutJob, Vec<LinkSpot>) {
    let mut job = egui::text::LayoutJob::default();
    let mut at = head.chars().count();
    job.append(head, 0.0, egui::TextFormat::simple(FontId::proportional(font), label_color));
    let mut spots = Vec::new();
    for (i, n) in names.iter().enumerate() {
        if i > 0 {
            job.append(", ", 0.0, egui::TextFormat::simple(FontId::proportional(font), Color32::WHITE));
            at += 2;
        }
        let len = n.name.chars().count();
        job.append(&n.name, 0.0, egui::TextFormat::simple(FontId::proportional(font), Color32::WHITE));
        if let Some(id) = n.id {
            spots.push(LinkSpot { range: (at, at + len), link: PageLink { kind, id } });
        }
        at += len;
    }
    (job, spots)
}

/// A link in a line of names: its characters `range` of the laid-out text.
struct LinkSpot {
    range: (usize, usize),
    link: PageLink,
}

/// The rectangles of characters `a..b` of a laid-out text from the galley's origin, one for each
/// row the range is on. None: the range is not wholly shown (cut by the row limit; the last
/// shown character of a cut text is its ellipsis).
fn range_rects(g: &egui::Galley, a: usize, b: usize) -> Option<Vec<Rect>> {
    let total: usize = g.rows.iter().map(|r| r.row.glyphs.len()).sum();
    if b > total.saturating_sub(g.elided as usize) {
        return None;
    }
    let mut out = Vec::new();
    let mut start = 0;
    for placed in &g.rows {
        let n = placed.row.glyphs.len();
        let (lo, hi) = (a.max(start), b.min(start + n));
        if lo < hi {
            let r = placed.row.glyphs[lo - start..hi - start].iter().map(|gl| gl.logical_rect()).reduce(|x, y| x.union(y)).map(|r| r.translate(placed.pos.to_vec2()));
            out.extend(r);
        }
        start += n + placed.ends_with_newline as usize;
    }
    (!out.is_empty()).then_some(out)
}

/// The links of a laid-out line of names (`names_job`) placed at `origin` (UX-DETAIL-LINKS): one
/// widget for each row of a link, the underline under the mouse, the focus ring of the keyboard
/// focus (`DetailsState::link_focus`). Each link takes the next index (`EpDrag::links`: the
/// order of `page_links`); a link that is cut by the row limit has (0, 0). `area`: `right` or
/// `about`, for the layout line. A click is `Hit::Link`.
#[allow(clippy::too_many_arguments)]
fn place_links(ui: &mut egui::Ui, origin: Pos2, g: &egui::Galley, spots: &[LinkSpot], d: &DetailsState, top: f32, area: &str, drag: &mut EpDrag, hit: &mut Option<Hit>, rings: &mut Vec<FocusRing>, shown: &mut Vec<String>) {
    let p = ui.painter().clone();
    for spot in spots {
        let i = drag.links.len();
        let Some(rects) = range_rects(g, spot.range.0, spot.range.1) else {
            drag.links.push((0.0, 0.0));
            continue;
        };
        let rects: Vec<Rect> = rects.into_iter().map(|r| r.translate(origin.to_vec2())).collect();
        let mut hovered = false;
        for (k, r) in rects.iter().enumerate() {
            let resp = ui.interact(*r, egui::Id::unique(("details-link", i, k)), Sense::click());
            hovered |= resp.hovered();
            if resp.clicked() {
                *hit = Some(Hit::Link(i));
            }
        }
        let all = rects.iter().skip(1).fold(rects[0], |a, r| a.union(*r));
        let focused = d.link_focus == Some(i);
        if hovered {
            for r in &rects {
                p.hline(r.x_range(), r.bottom() - 1.0, Stroke::new(1.0, Color32::WHITE));
            }
        }
        if focused {
            p.rect_stroke(all.expand(FOCUS_GAP), MORE_RING_RADIUS, Stroke::new(FOCUS_W, FOCUS), StrokeKind::Outside);
            rings.push(FocusRing { element: "link", outer: all.expand(FOCUS_GAP + FOCUS_W), radius: Some(MORE_RING_RADIUS) });
        }
        drag.links.push((all.top() - top, all.bottom() - top));
        shown.push(format!("{area}:{}:{}@{}:{}", spot.link.kind.name(), spot.link.id, rect_text(all), if focused { "focus" } else if hovered { "hover" } else { "-" }));
    }
}

/// A keyboard focus ring drawn in a frame (`docs/design/UX-DETAIL-FOCUS.md` 4): the element,
/// the ring's outer edge, its corner radius (None: a circle).
struct FocusRing {
    element: &'static str,
    outer: Rect,
    radius: Option<f32>,
}

/// The `ring_at=` and `ring=` fields of the `[ui] layout details` line: each ring drawn
/// (`<element>:<outer edge>:<radius or round>`, `;` between them; play and the focused episode
/// line have one together, UX-DETAIL-EPROWS 2), then as the home page's `ring=<width>:<rrggbbaa>`.
/// `-` without a ring.
fn ring_text(rings: &[FocusRing]) -> String {
    if rings.is_empty() {
        return "ring_at=- ring=-".to_string();
    }
    let at: Vec<String> = rings.iter().map(|f| format!("{}:{}:{}", f.element, rect_text(f.outer), f.radius.map_or("round".to_string(), |x| format!("{x:.0}")))).collect();
    let [r, g, b, a] = FOCUS.to_srgba_unmultiplied();
    format!("ring_at={} ring={FOCUS_W:.0}:{r:02x}{g:02x}{b:02x}{a:02x}", at.join(";"))
}

fn rgb(c: Color32) -> String {
    format!("{},{},{}", c.r(), c.g(), c.b())
}

/// The dark corner of a still (REQ-STY-007): top to bottom, the `STILL_SHADE` stops along the
/// web client's gradient line length (w × sin 15° + h × cos 15°). Not slanted (design 2.2).
fn draw_still_shade(p: &egui::Painter, still: Rect) {
    let len = still.width() * 0.259 + still.height() * 0.966;
    let mut mesh = egui::Mesh::default();
    for (i, (f, c)) in STILL_SHADE.iter().enumerate() {
        let y = (still.top() + f * len).min(still.bottom());
        mesh.colored_vertex(Pos2::new(still.left(), y), *c);
        mesh.colored_vertex(Pos2::new(still.right(), y), *c);
        if i > 0 {
            let b = 2 * i as u32;
            mesh.add_triangle(b - 2, b - 1, b);
            mesh.add_triangle(b - 1, b + 1, b);
        }
    }
    p.add(mesh);
}

/// The round play mark in the middle of a still (mouse over the line, or its keyboard focus).
fn draw_still_play(p: &egui::Painter, still: Rect) {
    let c = still.center();
    p.circle_filled(c, EP_PLAY / 2.0, EP_PLAY_BG);
    p.circle_stroke(c, EP_PLAY / 2.0 - 0.5, Stroke::new(1.0, EP_PLAY_FG));
    let h = EP_PLAY_ICON / 2.0;
    p.add(egui::Shape::convex_polygon(vec![Pos2::new(c.x - h * 0.6, c.y - h), Pos2::new(c.x + h * 1.1, c.y), Pos2::new(c.x - h * 0.6, c.y + h)], EP_PLAY_FG, Stroke::NONE));
}

/// How one episode line is drawn (REQ-STY-007, design 2.3).
#[derive(Clone, Copy)]
struct RowState {
    first: bool,
    current: bool,
    hovered: bool,
    focused: bool,
}

/// One episode line in `r` (design 2): the current episode's background, the lines above
/// (first only) and below, number, still with its dark corner and progress bar, title,
/// length, synopsis; the play mark under the mouse or the keyboard focus. Returns whether a
/// progress bar was drawn.
fn draw_episode(ui: &egui::Ui, r: Rect, e: &Episode, img: Option<egui::TextureId>, band: EpBand, s: RowState) -> bool {
    let p = ui.painter();
    if s.current {
        p.rect_filled(r, RADIUS_EP, EP_BG_CURRENT);
    }
    let line = Stroke::new(1.0, EP_LINE);
    if s.first {
        p.hline(r.x_range(), r.top() + 0.5, line);
    }
    p.hline(r.x_range(), r.bottom() - 0.5, line);
    let cy = r.center().y;
    p.text(Pos2::new(r.left() + EP_PAD + band.num_w / 2.0, cy), Align2::CENTER_CENTER, e.number.to_string(), FontId::proportional(FONT_EP_NUM), EP_SUB);
    let still = Rect::from_min_size(Pos2::new(r.left() + EP_PAD + band.num_w, cy - band.still_h / 2.0), Vec2::new(band.still_w, band.still_h));
    match img {
        Some(t) => p.add(egui::epaint::RectShape::filled(still, RADIUS_STILL, Color32::WHITE).with_texture(t, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)))),
        None => p.add(egui::epaint::RectShape::filled(still, RADIUS_STILL, STILL_BG)),
    };
    draw_still_shade(p, still);
    // Progress (REQ-UX-013): a bookmark and a length; full when watched.
    let label = e.unreleased_label();
    let bar = match (e.bookmark_s.filter(|&b| b > 0), e.runtime_s.filter(|&r| r > 0)) {
        // An unreleased episode has no progress bar (REQ-UX-071).
        _ if label.is_some() => false,
        (Some(b), Some(rt)) => {
            let f = if watched(e) { 1.0 } else { (b as f32 / rt as f32).clamp(0.0, 1.0) };
            let track = Rect::from_min_size(Pos2::new(still.left(), still.bottom() - EP_BAR_H), Vec2::new(still.width(), EP_BAR_H));
            p.rect_filled(track, 0.0, EP_TRACK);
            p.rect_filled(Rect::from_min_size(track.min, Vec2::new(track.width() * f, EP_BAR_H)), 0.0, EP_WATCHED);
            true
        }
        _ => false,
    };
    if s.hovered || s.focused {
        draw_still_play(p, still);
    }
    let tx = still.right() + EP_TEXT_GAP;
    let right = r.right() - EP_TEXT_RIGHT;
    let top = r.top() + EP_TITLE_TOP;
    // An unreleased episode (REQ-UX-071): the text of the service, or 即將上線, where the length
    // is, in its size and colour; no synopsis. The line is drawn as the others (not dimmed).
    let len = label.clone().unwrap_or_else(|| e.runtime_s.map_or(String::new(), |s| format!("{} 分鐘", s.div_ceil(60))));
    let lg = p.layout_no_wrap(len, FontId::proportional(FONT_EP_LEN), Color32::WHITE);
    p.galley(Pos2::new(right - lg.size().x, top), lg.clone(), Color32::WHITE);
    let mut tj = egui::text::LayoutJob::simple_singleline(e.title.clone(), FontId::proportional(FONT_EP_TITLE), Color32::WHITE);
    tj.wrap = egui::text::TextWrapping::truncate_at_width((right - lg.size().x - 12.0 - tx).max(40.0));
    let tg = ui.fonts_mut(|f| f.layout_job(tj));
    p.galley(Pos2::new(tx, top), tg, Color32::WHITE);
    if let Some(syn) = e.synopsis.as_deref().filter(|s| !s.is_empty()).filter(|_| label.is_none()) {
        let mut sj = egui::text::LayoutJob::default();
        sj.append(syn, 0.0, egui::TextFormat { font_id: FontId::proportional(FONT_EP_SYNOPSIS), color: EP_SUB, line_height: Some(EP_SYNOPSIS_LINE), ..Default::default() });
        sj.wrap.max_width = (right - tx).max(80.0);
        sj.wrap.max_rows = 2;
        let sg = ui.fonts_mut(|f| f.layout_job(sj));
        p.galley(Pos2::new(tx, r.top() + EP_SYNOPSIS_TOP), sg, EP_SUB);
    }
    if s.focused {
        // Inside: the lines touch, a ring outside would cover the next line.
        p.rect_stroke(r, RADIUS_EP, Stroke::new(FOCUS_W, FOCUS), StrokeKind::Inside);
    }
    bar
}

/// The data of the page that `draw_details` takes from the model before it draws.
struct Page<'a> {
    d: &'a DetailsState,
    list: Option<ListButton>,
    thumb: Option<ThumbButton>,
    remind: Option<RemindButton>,
    progress: Option<(f32, String)>,
    episode: Option<(String, Option<String>)>,
    /// The id of the current episode (REQ-UX-067): its line has a background (REQ-STY-007).
    current: Option<String>,
    band: EpBand,
    /// Panel and picture area values of the width band (UX-DETAIL-HERO).
    hero: Hero,
}

/// The details page as a panel over the page under it (drawn before, in `area`). `tex`: the
/// texture of an image of a title or an episode (the poster loader of `browse.rs`).
/// `ep_pos`: the animated scroll position of the page in episode lines (UX-SMOOTH-SCROLL,
/// UX-DETAIL-EPROWS; `DetailsState::ep_top` is the target). The panel content scrolls, the
/// close button with it (UX-DETAIL-CLOSE-SCROLL).
pub fn draw_details(ui: &mut egui::Ui, area: Rect, m: &mut Model, tex: &mut dyn FnMut(&egui::Context, &TitleKey, &Image) -> Option<egui::TextureId>, ep_pos: f32, drag: &mut EpDrag, now: Instant) -> Shown {
    let mut shown = Shown { list: None, remind: None, layout: None, title: None, smooth: false };
    drag.links.clear();
    let Some(d) = m.details.as_ref() else { return shown };
    let page = Page {
        d,
        thumb: m.thumb_button(&d.key),
        list: m.list_button(&d.key),
        remind: m.remind_button(&d.key),
        progress: m.details_progress(),
        episode: m.details_episode(),
        current: m.details_current().map(|e| e.id.clone()),
        band: ep_band(ui.ctx().content_rect().width()),
        hero: hero_band(ui.ctx().content_rect().width()),
    };
    // The panel (REQ-STY-006): the band's width, centred, `PANEL_TOP` under the content top.
    let w = (area.width() - 2.0 * MARGIN).clamp(320.0, page.hero.panel_w);
    // Whole pixels: the picture shade (a mesh) and the picture then cover the same columns.
    let left = (area.center().x - w / 2.0).round();
    let panel = Rect::from_min_max(Pos2::new(left, area.top() + PANEL_TOP), Pos2::new(left + w, area.bottom()));
    // The open or close transition (UX-DETAIL-ANIM): the panel and its content on a layer of their
    // own, scaled to the rectangle of the frame and clipped to it.
    let run = m.anim.step(now, panel);
    // The dark layer: a click on it closes the page. The panel takes the clicks on it.
    let mut hit = None;
    ui.painter().rect_filled(area, 0.0, SCRIM.gamma_multiply(run.map_or(1.0, |f| f.scrim)));
    if ui.interact(area, layer_id(), Sense::click()).clicked() {
        hit = Some(Hit::Close);
    }
    let anim_layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("details-anim"));
    let mut anim_ui;
    let (pui, view, scale): (&mut egui::Ui, Rect, f32) = match run {
        Some(f) => {
            let s = f.rect.width() / panel.width();
            anim_ui = ui.new_child(egui::UiBuilder::new().layer_id(anim_layer).max_rect(area));
            anim_ui.set_opacity(f.alpha);
            // The rectangle of the frame, seen from the panel (before the scale).
            (&mut anim_ui, Rect::from_min_size(panel.min, Vec2::new(panel.width(), f.rect.height() / s)).intersect(panel), s)
        }
        None => (ui, panel, 1.0),
    };
    pui.interact(panel, panel_id(), Sense::click());
    pui.painter_at(view).rect_filled(panel, RADIUS_PANEL, PANEL_BG);
    if d.load == Load::Ready && run.is_none() {
        drag.list = Some(panel);
    }
    let off = d.fit.off(ep_pos, d.episodes.len());
    // The content: drawn and clicked only inside the panel.
    let mut cui = pui.new_child(egui::UiBuilder::new().max_rect(panel));
    cui.set_clip_rect(view.intersect(pui.clip_rect()));
    let (body_hit, fit) = content(&mut cui, panel, panel.top() - off, &page, tex, drag, &mut shown);
    // A drag of the page (UX-FLICK-SCROLL) drops the clicks of its content.
    hit = body_hit.filter(|_| drag.clicks).or(hit);
    // The close button (REQ-STY-011 (5), UX-DETAIL-CLOSE-SCROLL): a part of the content, at the
    // picture area's top right; it scrolls with it and out of view. Last, so it takes the click
    // before the picture under it; drawn and clicked only inside the panel (`cui`'s clip).
    let close = Rect::from_min_size(Pos2::new(panel.right() - CLOSE_MARGIN - CLOSE_W, panel.top() - off + CLOSE_MARGIN), Vec2::new(CLOSE_W, CLOSE_H));
    let resp = cui.interact(close, egui::Id::unique("details-close"), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "關閉"));
    draw_close(cui.painter(), close, resp.hovered());
    if resp.clicked() {
        hit = Some(Hit::Close);
    }
    resp.on_hover_text("關閉");
    if let Some(l) = shown.layout.as_mut() {
        l.push_str(&format!(" page off={off:.0} max={:.0} content={:.0} view={:.0}", fit.max_off(d.episodes.len()), fit.content(d.episodes.len()), fit.view));
        l.push_str(&format!(" panel={} close={}:{CLOSE_D:.0}", rect_text(panel), rect_text(close)));
    }
    if let Some(d) = m.details.as_mut() {
        d.fit = fit;
        d.link_rects = std::mem::take(&mut drag.links);
    }
    if let Some(f) = run {
        // No click in a run; the frame after this one comes at once.
        hit = None;
        let at = f.rect.min.to_vec2() - panel.min.to_vec2() * scale;
        ui.ctx().transform_layer_shapes(anim_layer, egui::emath::TSTransform::new(at, scale));
        ui.ctx().request_repaint();
    }
    apply(m, hit, now, shown)
}

/// The scrolled content of the panel from `top` (the content top, above the panel top when
/// scrolled): header, info area, episodes, the sections under them. Returns what was hit, the
/// page geometry (design 4.3).
fn content(ui: &mut egui::Ui, panel: Rect, top: f32, pg: &Page, tex: &mut dyn FnMut(&egui::Context, &TitleKey, &Image) -> Option<egui::TextureId>, drag: &mut EpDrag, shown: &mut Shown) -> (Option<Hit>, PageFit) {
    let d = pg.d;
    let mut hit = None;
    let hero_h = pg.hero.height(panel.width());
    let mut fit = PageFit { head: hero_h, view: panel.height(), ..PageFit::default() };
    let p = ui.painter().clone();
    // Picture area (REQ-STY-011, design 1.2): black, the backdrop over it (cover, no tint), the
    // shade; then the title, the progress line and the button row on it.
    let header = Rect::from_min_size(Pos2::new(panel.left(), top), Vec2::new(panel.width(), hero_h));
    let corners = egui::CornerRadius { nw: RADIUS_PANEL as u8, ne: RADIUS_PANEL as u8, sw: 0, se: 0 };
    p.rect_filled(header, corners, HERO_BG);
    if let Some(t) = d.data.as_ref().and_then(|x| x.backdrop.as_ref()).and_then(|bd| tex(ui.ctx(), &d.key, bd)) {
        p.add(egui::epaint::RectShape::filled(header, corners, Color32::WHITE).with_texture(t, cover_uv(header)));
    }
    draw_hero_shade(&p, header);
    let left = panel.left() + MARGIN;
    let wrap = (panel.width() - 2.0 * MARGIN).max(200.0);
    // On the picture: 48 from the panel's left, the button row `row_bottom` above its bottom.
    let hl = panel.left() + HERO_LEFT;
    let row_top = header.bottom() - pg.hero.row_bottom - BUTTON_H;
    // Progress line (REQ-UX-077): bar and minutes, centred on one line above the buttons.
    let mut title_bottom = row_top - TITLE_GAP;
    let mut layout = vec![format!("[ui] layout details id={}", d.key.id)];
    let mut rings = Vec::new();
    match &pg.progress {
        Some((f, text)) => {
            let g = p.layout_no_wrap(text.clone(), FontId::proportional(FONT_PROGRESS), PROGRESS_TEXT);
            let cy = row_top - PROGRESS_GAP - g.size().y / 2.0;
            let track = Rect::from_min_size(Pos2::new(hl, cy - PROGRESS_H / 2.0), Vec2::new(PROGRESS_W, PROGRESS_H));
            p.rect_filled(track, PROGRESS_H / 2.0, TRACK);
            p.rect_filled(Rect::from_min_size(track.min, Vec2::new(PROGRESS_W * f, PROGRESS_H)), PROGRESS_H / 2.0, ACCENT);
            layout.push(format!("progress={f:.3}:{text} bar={} text_x={:.0}", rect_text(track), track.right() + PROGRESS_TEXT_GAP));
            p.galley(Pos2::new(track.right() + PROGRESS_TEXT_GAP, cy - g.size().y / 2.0), g.clone(), PROGRESS_TEXT);
            title_bottom = cy - g.size().y / 2.0 - TITLE_GAP;
        }
        None => layout.push("progress=-".to_string()),
    }
    // The title (REQ-UX-084, design 1.4): the logo when the details have one, else text.
    let logo = d.data.as_ref().and_then(|x| x.extra.logo.as_ref());
    let title_rect = match logo {
        Some(img) => {
            let r = logo_rect(img, hl, title_bottom, panel.width(), hero_h);
            if let Some(t) = tex(ui.ctx(), &d.key, img) {
                let size = ui.ctx().tex_manager().read().meta(t).map(|m| m.resolution);
                p.image(t, size.map_or(r, |s| contain(r, s)), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            r
        }
        None => {
            let title = d.data.as_ref().map_or(d.item.title.clone(), |x| x.title.clone());
            let g = p.layout(title, FontId::proportional(FONT_TITLE), Color32::WHITE, (panel.width() - 2.0 * HERO_LEFT).max(200.0));
            let r = Rect::from_min_size(Pos2::new(hl, title_bottom - g.size().y), g.size());
            p.galley(r.min, g, Color32::WHITE);
            r
        }
    };
    let kind = if logo.is_some() { "logo" } else { "text" };
    if d.load == Load::Ready && d.data.is_some() {
        shown.title = Some(kind);
    }
    layout.push(format!("hero={} hero_band={} hero_title={kind}:{}", rect_text(header), if pg.hero.wide { "wide" } else { "narrow" }, rect_text(title_rect)));
    if d.load == Load::Ready {
        // Button row (REQ-UX-079): play, then the round buttons the service has. No key hints
        // (REQ-UX-083): the keys are in `docs/usage.md` 4.13.
        let (label, can) = button(d);
        // The picture takes a click where the buttons on it do not (they come after it).
        if can && ui.interact(header, egui::Id::unique("details-picture"), Sense::click()).clicked() {
            hit = Some(Hit::Picture);
        }
        let lg = p.layout_no_wrap(label, FontId::proportional(FONT_PLAY), PLAY_FG);
        let play_w = (PLAY_PAD + PLAY_ICON + BUTTON_GAP + lg.size().x + PLAY_PAD).max(PLAY_MIN_W);
        let kinds = row_buttons(pg.remind.is_some(), pg.list.is_some(), pg.thumb.is_some());
        let rects = row_rects(hl, row_top, play_w, &kinds);
        let focus = row_current(d);
        let mut parts = Vec::new();
        for (k, r) in kinds.iter().zip(&rects) {
            let resp = ui.interact(*r, egui::Id::unique(("details-button", k.name())), Sense::click());
            let (hovered, clicked) = (resp.hovered(), resp.clicked());
            match k {
                RowButton::Play => {
                    p.rect_filled(*r, RADIUS_BUTTON_FOCUS, if hovered { PLAY_BG_HOVER } else { PLAY_BG });
                    let (x, cy) = (r.left() + PLAY_PAD, r.center().y);
                    let h = PLAY_ICON / 2.0;
                    p.add(egui::Shape::convex_polygon(vec![Pos2::new(x, cy - h), Pos2::new(x + PLAY_ICON * 0.87, cy), Pos2::new(x, cy + h)], PLAY_FG, Stroke::NONE));
                    p.galley(Pos2::new(x + PLAY_ICON + BUTTON_GAP, cy - lg.size().y / 2.0), lg.clone(), PLAY_FG);
                    if clicked && can {
                        hit = Some(Hit::Play);
                    }
                }
                RowButton::Remind => {
                    let Some(rb) = pg.remind else { continue };
                    draw_bell(&p, *r, hovered, rb.on);
                    resp.on_hover_text(rb.label());
                    if clicked {
                        hit = Some(Hit::Remind);
                    }
                    shown.remind = Some(RemindShown { rect: *r, button: rb, focused: focus == RowButton::Remind });
                }
                RowButton::MyList => {
                    let Some(lb) = pg.list else { continue };
                    draw_round(&p, *r, hovered, lb.in_list);
                    resp.on_hover_text(lb.label());
                    if clicked {
                        hit = Some(Hit::List);
                    }
                    shown.list = Some(ListShown { rect: *r, button: lb, focused: d.list_focus });
                }
                // REQ-UX-008: 讚, only for a service with a rating (UX-RATING-NF).
                RowButton::Rate => {
                    let Some(tb) = pg.thumb else { continue };
                    draw_thumb(&p, *r, hovered, tb);
                    resp.on_hover_text(tb.label());
                    if clicked && !tb.busy {
                        hit = Some(Hit::Thumb);
                    }
                }
            }
            parts.push(format!("{}:{}", k.name(), rect_text(*r)));
        }
        // The keyboard focus (`Tab`, `←` `→`): a ring on the focused button (none while the
        // trailer item has it, UX-TRAILER-BTN).
        // `FOCUS_GAP` between the button and the ring: the play button is white (design 2).
        if let Some(r) = kinds.iter().position(|k| *k == focus).filter(|_| d.row_focus()).map(|i| rects[i]) {
            let stroke = Stroke::new(FOCUS_W, FOCUS);
            rings.push(match focus {
                RowButton::Play => {
                    let radius = RADIUS_BUTTON_FOCUS + FOCUS_GAP;
                    p.rect_stroke(r.expand(FOCUS_GAP), radius, stroke, StrokeKind::Outside);
                    FocusRing { element: focus.name(), outer: r.expand(FOCUS_GAP + FOCUS_W), radius: Some(radius) }
                }
                _ => {
                    let rad = ROUND / 2.0 + FOCUS_GAP + FOCUS_W / 2.0;
                    p.circle_stroke(r.center(), rad, stroke);
                    FocusRing { element: focus.name(), outer: Rect::from_center_size(r.center(), Vec2::splat(2.0 * (rad + FOCUS_W / 2.0))), radius: None }
                }
            });
        }
        layout.push(format!("buttons={} focus={}", parts.join(";"), focus.name()));
    }

    let body = Rect::from_min_max(Pos2::new(panel.left(), header.bottom()), Pos2::new(panel.right(), panel.bottom().max(header.bottom())));
    let mut y = body.top() + 16.0;
    match &d.load {
        Load::Failed(msg) => {
            if error_box(ui, body, msg) {
                hit = Some(Hit::Retry);
            }
            return (hit, fit);
        }
        Load::Loading => {
            status(ui, body, "載入中…");
            return (hit, fit);
        }
        Load::Ready => {}
    }
    let Some(x) = d.data.as_ref() else { return (hit, fit) };
    // Info area: left column (REQ-UX-067, 078), right column (REQ-UX-012).
    let left_w = (wrap * LEFT_COL).max(200.0);
    let lines = info_lines(x);
    let mut names = Vec::new();
    for (i, line) in lines.iter().enumerate().filter(|(_, l)| !l.is_empty()) {
        y += draw_facts(&p, left, y, line) + FACT_LINE_GAP;
        names.push(format!("line{}={}", i + 1, line.iter().map(Fact::name).collect::<Vec<_>>().join(",")));
    }
    if !names.is_empty() {
        y += 10.0 - FACT_LINE_GAP;
    }
    let synopsis = match &pg.episode {
        Some((head, syn)) => {
            let mut job = egui::text::LayoutJob::simple_singleline(head.clone(), FontId::proportional(FONT_EP_HEAD), Color32::WHITE);
            job.wrap = egui::text::TextWrapping::truncate_at_width(left_w);
            let g = ui.fonts_mut(|f| f.layout_job(job));
            p.galley(Pos2::new(left, y), g.clone(), Color32::WHITE);
            y += g.size().y + 8.0;
            syn.clone().unwrap_or_else(|| x.synopsis.clone())
        }
        None => x.synopsis.clone(),
    };
    let mut job = egui::text::LayoutJob::simple(synopsis, FontId::proportional(FONT_SYNOPSIS), Color32::WHITE, left_w);
    job.wrap.max_rows = 3;
    let g = ui.fonts_mut(|f| f.layout_job(job));
    p.galley(Pos2::new(left, y), g.clone(), Color32::WHITE);
    let left_bottom = y + g.size().y;
    let rx = left + left_w + COL_GAP;
    let rw = (panel.right() - MARGIN - rx).max(80.0);
    let mut ry = body.top() + 16.0;
    let right = right_column(d);
    let mut more = "-".to_string();
    let mut link_parts = Vec::new();
    let mut more_lines = 0usize;
    for line in &right {
        let (mut job, spots) = names_job(&line.head, &line.names, line.kind, FONT_RIGHT, DIM);
        // 更多 after the first 3 names (REQ-UX-080): white, italic, a link.
        let link = line.more;
        if link {
            job.append(", ", 0.0, egui::TextFormat::simple(FontId::proportional(FONT_RIGHT), Color32::WHITE));
            job.append("更多", 0.0, egui::TextFormat { font_id: FontId::proportional(FONT_RIGHT), color: Color32::WHITE, italics: true, ..Default::default() });
        }
        job.wrap.max_width = rw;
        job.wrap.max_rows = 2;
        let g = ui.fonts_mut(|f| f.layout_job(job));
        let origin = Pos2::new(rx, ry);
        p.galley(origin, g.clone(), Color32::WHITE);
        place_links(ui, origin, &g, &spots, d, top, "right", drag, &mut hit, &mut rings, &mut link_parts);
        if let Some(r) = link.then(|| tail_rect(&g, 2, FONT_RIGHT)).flatten().map(|r| r.translate(origin.to_vec2())) {
            let first = more_lines == 0;
            more_lines += 1;
            let id = if first { egui::Id::unique("details-more") } else { egui::Id::unique(("details-more", more_lines)) };
            let resp = ui.interact(r, id, Sense::click());
            if resp.clicked() {
                hit = Some(Hit::More);
            }
            if resp.hovered() {
                p.hline(r.x_range(), r.bottom() - 1.0, Stroke::new(1.0, Color32::WHITE));
            }
            if d.more_focus && first {
                p.rect_stroke(r.expand(FOCUS_GAP), MORE_RING_RADIUS, Stroke::new(FOCUS_W, FOCUS), StrokeKind::Outside);
                rings.push(FocusRing { element: "more", outer: r.expand(FOCUS_GAP + FOCUS_W), radius: Some(MORE_RING_RADIUS) });
            }
            if first {
                fit.more = Some((r.top() - top, r.bottom() - top));
                more = format!("{}:{}", rect_text(r), if d.more_focus { "focus" } else if resp.hovered() { "hover" } else { "-" });
            }
        }
        ry += g.size().y + RIGHT_LINE_GAP;
    }
    let info_bottom = left_bottom.max(ry - RIGHT_LINE_GAP);
    names.push(format!("episode={} right={}", if pg.episode.is_some() { "yes" } else { "no" }, if right.is_empty() { "-".to_string() } else { right.iter().map(|l| l.label.as_str()).collect::<Vec<_>>().join(",") }));
    layout.extend(names);
    layout.push(format!("more={more}"));
    layout.push(format!("links_right={}", if link_parts.is_empty() { "-".to_string() } else { link_parts.join(";") }));
    let n = d.episodes.len();
    let content_right = panel.right() - MARGIN;
    // The sections under the episodes (design 4.3): each from `y`, its height added. New
    // sections (similar titles, ...) go here, in the same scroll range.
    if d.item.kind != Kind::Show {
        fit.head = info_bottom - top;
        let end = below(ui, panel, left, top, info_bottom, d, tex, drag, &mut fit, &mut hit, &mut rings, &mut layout);
        fit.tail = end - info_bottom - n as f32 * EP_H;
        layout.push(ring_text(&rings));
        shown.layout = Some(layout.join(" "));
        return (hit, fit);
    }

    // Episodes (REQ-UX-013, REQ-STY-007): heading "集數", the season name or drop-down list
    // at the right, then the lines.
    let head_top = info_bottom + EP_HEAD_TOP;
    let hc = head_top + EP_HEAD_H / 2.0;
    let heading = p.text(Pos2::new(left, hc), Align2::LEFT_CENTER, "集數", FontId::proportional(FONT_HEADING), Color32::WHITE);
    let list_top = head_top + EP_HEAD_H + EP_HEAD_BOTTOM;
    fit.head = list_top - top;
    let season = match &d.seasons_load {
        Some(Load::Loading) => {
            p.text(Pos2::new(left + 80.0, hc), Align2::LEFT_CENTER, "載入季清單…", FontId::proportional(FONT_STATUS), DIM);
            "-"
        }
        Some(Load::Failed(msg)) => {
            if error_box(ui, Rect::from_min_size(Pos2::new(panel.left(), list_top), Vec2::new(panel.width(), EP_ERROR_H)), msg) {
                hit = Some(Hit::Retry);
            }
            fit.tail = EP_ERROR_H + PAGE_BOTTOM - n as f32 * EP_H;
            return (hit, fit);
        }
        _ if season_menu(d) => {
            let r = Rect::from_min_size(Pos2::new(content_right - 200.0, hc - 16.0), Vec2::new(200.0, 32.0));
            let (h, ring) = draw_season_menu(ui, r, d);
            hit = h.or(hit);
            rings.extend(ring);
            fit.season = Some((r.top() - top, r.bottom() - top));
            "menu"
        }
        // One season: its name, not a menu (REQ-UX-013).
        _ => match season_name(d, d.season) {
            Some(name) => {
                p.text(Pos2::new(content_right, hc), Align2::RIGHT_CENTER, name, FontId::proportional(FONT_SEASON), Color32::WHITE);
                "name"
            }
            None => "-",
        },
    };
    layout.push(format!("season={season}"));
    layout.push(format!("heading={:.0}:{} season_font={:.0}", FONT_HEADING, rect_text(heading), FONT_SEASON));
    let band = pg.band;
    layout.push(format!(
        "eps band={} h={EP_H:.0} gap=0 pad={EP_PAD:.0} r={RADIUS_EP:.0} line={} current_bg={} num={:.0}:{} title={:.0} len={:.0} syn={:.0}/{:.0}:{} bar={EP_BAR_H:.0}:{}:{} still={:.0}x{:.0}:r{RADIUS_STILL:.0}",
        if band.wide { "wide" } else { "narrow" },
        rgb(EP_LINE),
        rgb(EP_BG_CURRENT),
        FONT_EP_NUM,
        rgb(EP_SUB),
        FONT_EP_TITLE,
        FONT_EP_LEN,
        FONT_EP_SYNOPSIS,
        EP_SYNOPSIS_LINE,
        rgb(EP_SUB),
        rgb(EP_TRACK),
        rgb(EP_WATCHED),
        band.still_w,
        band.still_h,
    ));
    let end = match &d.ep_load {
        Some(Load::Loading) => {
            p.text(Pos2::new(left, list_top), Align2::LEFT_TOP, "載入集數…", FontId::proportional(FONT_STATUS), DIM);
            list_top + EP_STATUS_H
        }
        Some(Load::Failed(msg)) => {
            if error_box(ui, Rect::from_min_size(Pos2::new(panel.left(), list_top), Vec2::new(panel.width(), EP_ERROR_H)), msg) {
                hit = Some(Hit::Retry);
            }
            list_top + EP_ERROR_H
        }
        _ if no_episodes(d) => {
            p.text(Pos2::new(left, list_top), Align2::LEFT_TOP, NO_EPISODES, FontId::proportional(FONT_STATUS), DIM);
            list_top + EP_STATUS_H
        }
        _ => {
            let mut rows = Vec::new();
            for (i, e) in d.episodes.iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(left, list_top + i as f32 * EP_H), Vec2::new(content_right - left, EP_H));
                if !panel.intersects(r) {
                    continue;
                }
                let resp = ui.interact(r, egui::Id::unique(("episode", i)), Sense::click());
                if resp.clicked() {
                    hit = Some(Hit::Episode(i));
                }
                // The right-click menu of the episode (REQ-UX-075); not a click.
                // An unreleased episode has no menu (REQ-UX-075 (3)).
                if resp.secondary_clicked()
                    && !e.unreleased
                    && let Some(p) = resp.interact_pointer_pos()
                {
                    drag.right = Some((i, p));
                }
                // The keyboard focus is in the list: not on 我的清單 or another part of the page.
                let focused = i == d.ep_focus && !d.list_focus && !d.remind_focus && d.row_focus();
                if focused {
                    if !e.unreleased {
                        drag.focus = Some((i, r.intersect(panel)));
                    }
                    rings.push(FocusRing { element: "episode", outer: r, radius: Some(RADIUS_EP) });
                }
                let key = TitleKey::new(d.key.service, e.id.clone());
                let img = e.still.as_ref().and_then(|img| tex(ui.ctx(), &key, img));
                let current = pg.current.as_deref() == Some(e.id.as_str());
                let s = RowState { first: i == 0, current, hovered: resp.hovered(), focused };
                let bar = draw_episode(ui, r, e, img, band, s);
                let state = if focused { "focus" } else if s.hovered { "hover" } else { "-" };
                rows.push(format!("{i}:{}:{}:{}:{state}", rect_text(r), if current { "cur" } else { "-" }, if bar { "bar" } else { "-" }));
            }
            layout.push(format!("rows={}", if rows.is_empty() { "-".to_string() } else { rows.join(";") }));
            list_top + n as f32 * EP_H
        }
    };
    let end = below(ui, panel, left, top, end, d, tex, drag, &mut fit, &mut hit, &mut rings, &mut layout);
    fit.tail = end - list_top - n as f32 * EP_H;
    layout.push(ring_text(&rings));
    shown.layout = Some(layout.join(" "));
    (hit, fit)
}

/// The season drop-down list in `r` (REQ-UX-013, REQ-UX-085 (4), UX-DETAIL-KEYNAV design 4): a
/// button with the shown season and a down arrow (the look of the egui drop-down list it
/// replaces), the list under it while `DetailsState::season_menu` is open, the highlighted season
/// selected. The app opens and closes the list (not egui: `Tab` does not reach egui on this
/// page). Returns the click and the focus ring.
fn draw_season_menu(ui: &mut egui::Ui, r: Rect, d: &DetailsState) -> (Option<Hit>, Option<FocusRing>) {
    let mut hit = None;
    let resp = ui.interact(r, egui::Id::unique("details-season"), Sense::click());
    let cur = season_name(d, d.season).unwrap_or_default();
    resp.widget_info(|| {
        let mut info = egui::WidgetInfo::new(egui::Role::ComboBox);
        info.current_text_value = Some(cur.clone());
        info
    });
    let v = if d.season_menu.is_some() { ui.visuals().widgets.open } else { *ui.style().interact(&resp) };
    let p = ui.painter();
    p.rect(r, v.corner_radius, v.weak_bg_fill, v.bg_stroke, StrokeKind::Inside);
    let pad = ui.spacing().button_padding.x;
    let icon = ui.spacing().icon_width;
    let mut job = egui::text::LayoutJob::simple_singleline(cur, FontId::proportional(FONT_SEASON), v.text_color());
    job.wrap = egui::text::TextWrapping::truncate_at_width((r.width() - 3.0 * pad - icon).max(20.0));
    let g = ui.fonts_mut(|f| f.layout_job(job));
    p.galley(Pos2::new(r.left() + pad, r.center().y - g.size().y / 2.0), g, v.text_color());
    let ir = Rect::from_center_size(Pos2::new(r.right() - pad - icon / 2.0, r.center().y), Vec2::new(icon * 0.7, icon * 0.45));
    p.add(egui::Shape::rotated_triangle(ir, 0.0, v.fg_stroke.color));
    if resp.clicked() {
        hit = Some(Hit::SeasonMenu);
    }
    // The focus ring: on the edge, the egui button radius (UX-DETAIL-FOCUS section 3).
    let ring = d.season_focus.then(|| {
        p.rect_stroke(r, RADIUS_SEASON_FOCUS, Stroke::new(FOCUS_W, FOCUS), StrokeKind::Outside);
        FocusRing { element: "season", outer: r.expand(FOCUS_W), radius: Some(RADIUS_SEASON_FOCUS) }
    });
    if let Some(sel) = d.season_menu {
        let at = r.left_bottom() + Vec2::new(0.0, SEASON_MENU_GAP);
        let area = egui::Area::new(egui::Id::unique("details-season-list")).order(egui::Order::Foreground).fixed_pos(at).constrain(false).show(ui.ctx(), |ui| {
            egui::Frame::menu(ui.style()).inner_margin(egui::Margin::same(SEASON_LIST_PAD as i8)).show(ui, |ui| {
                ui.set_width(r.width() - 2.0 * SEASON_LIST_PAD);
                ui.spacing_mut().item_spacing.y = 0.0;
                for i in 0..d.seasons.len() {
                    let item = ui.add_sized([ui.available_width(), SEASON_ITEM_H], egui::Button::selectable(i == sel, egui::RichText::new(season_name(d, i).unwrap_or_default()).size(FONT_SEASON)));
                    if item.clicked() {
                        hit = Some(Hit::Season(i));
                    }
                }
            });
        });
        let list = area.response.rect;
        let outside = ui.ctx().input(|i| i.pointer.primary_released() && i.pointer.interact_pos().is_some_and(|p| !list.contains(p) && !r.contains(p)));
        if hit.is_none() && outside {
            hit = Some(Hit::SeasonMenuClose);
        }
    }
    (hit, ring)
}

/// 類似影片 is above "預告及更多資訊": the Disney+ order (UX-DETAIL-DSN).
fn similar_first(d: &DetailsState) -> bool {
    d.key.service == crate::service::ServiceId::Disney
}

/// The "預告及更多資訊" section from `y`; returns its height, 0 without trailers.
#[allow(clippy::too_many_arguments)]
fn trailer_section(
    ui: &mut egui::Ui,
    panel: Rect,
    left: f32,
    top: f32,
    y: f32,
    width: f32,
    d: &DetailsState,
    tex: &mut dyn FnMut(&egui::Context, &TitleKey, &Image) -> Option<egui::TextureId>,
    drag: &mut EpDrag,
    fit: &mut PageFit,
    hit: &mut Option<Hit>,
    rings: &mut Vec<FocusRing>,
) -> f32 {
    if d.trailers.is_empty() {
        return 0.0;
    }
    let at = d.trailer_at.min(d.trailers.len() - 1);
    let (rects, clicked) = draw_trailers(ui, panel, left, y, width, d, d.trailer_focus.then_some(at), tex);
    let r = rects[at];
    if d.trailer_focus {
        rings.push(FocusRing { element: "trailer", outer: r.expand(FOCUS_GAP + FOCUS_W), radius: Some(RADIUS_STILL + FOCUS_GAP) });
    }
    drag.trailer = Some(r);
    fit.trailer = Some((r.top() - top, r.bottom() - top));
    if let Some(i) = clicked {
        *hit = Some(Hit::Trailer(i));
    }
    trailer_section_h(d.trailers.len(), width)
}

/// The sections under the episodes (under the info area of a movie) from `y`, the content top
/// at `top` (design 4.3). Returns the content bottom. A new section (similar titles, ...) goes
/// here: it adds its height, in the same scroll range.
#[allow(clippy::too_many_arguments)]
fn below(
    ui: &mut egui::Ui,
    panel: Rect,
    left: f32,
    top: f32,
    mut y: f32,
    d: &DetailsState,
    tex: &mut dyn FnMut(&egui::Context, &TitleKey, &Image) -> Option<egui::TextureId>,
    drag: &mut EpDrag,
    fit: &mut PageFit,
    hit: &mut Option<Hit>,
    rings: &mut Vec<FocusRing>,
    layout: &mut Vec<String>,
) -> f32 {
    let width = panel.right() - MARGIN - left;
    // Disney+ has 類似影片 above the trailers (UX-DETAIL-DSN, REQ-UX-094); Netflix below them.
    let similar_first = similar_first(d);
    if !similar_first {
        y += trailer_section(ui, panel, left, top, y, width, d, tex, drag, fit, hit, rings);
    }
    // 選集 (UX-DETAIL-COLLECTION, REQ-UX-081): a movie's series, the cards of 類似影片.
    let (series, cards) = collection(d).map_or(("", &[][..]), |c| (c.name.as_str(), &c.cards[..]));
    let focus = |c: Cards| d.card_focus.filter(|f| f.0 == c).map(|f| f.1);
    let c = crate::browse_similar::draw_section(ui, panel, left, y, width, d.key.service, Section::Collection(series), cards, focus(Cards::Collection), tex);
    if let Some(i) = c.clicked {
        *hit = Some(Hit::Collection(i));
    }
    if c.height > 0.0 {
        fit.collection = Some((y - top, width));
    }
    rings.extend(c.ring.map(|outer| FocusRing { element: Cards::Collection.name(), outer, radius: Some(RADIUS_CARD_FOCUS) }));
    layout.push(c.layout);
    y += c.height;
    // 類似影片 (UX-DETAIL-SIMILAR, REQ-UX-081 order: after the collection, before 關於): its
    // height is `browse_similar::section_height`, 0 without cards.
    let s = crate::browse_similar::draw_section(ui, panel, left, y, width, d.key.service, Section::Similar, d.similar.cards(), focus(Cards::Similar), tex);
    if let Some(i) = s.clicked {
        *hit = Some(Hit::Similar(i));
    }
    if s.height > 0.0 {
        fit.similar = Some((y - top, width));
    }
    rings.extend(s.ring.map(|outer| FocusRing { element: Cards::Similar.name(), outer, radius: Some(RADIUS_CARD_FOCUS) }));
    layout.push(s.layout);
    y += s.height;
    if similar_first {
        y += trailer_section(ui, panel, left, top, y, width, d, tex, drag, fit, hit, rings);
    }
    // 關於《片名》 (REQ-UX-080): the last section, the whole cast.
    y += draw_about(ui, panel, left, top, y, width, d, drag, hit, rings, fit, layout);
    y + PAGE_BOTTOM
}

/// The "關於《片名》" section from `y` (REQ-UX-080, UX-DETAIL-LINKS design 4): heading, then the
/// lines "導演：", "編劇：" (a movie), "演員：" (the whole cast), "類型：" and "節目性質：" (a movie:
/// "電影性質："), each with its names as links (REQ-UX-087), wrapped. A line without names is not
/// drawn. `top`: the content top. Returns its height; 0 without a line (no section). Sets
/// `fit.about`.
#[allow(clippy::too_many_arguments)]
fn draw_about(ui: &mut egui::Ui, panel: Rect, left: f32, top: f32, y: f32, width: f32, d: &DetailsState, drag: &mut EpDrag, hit: &mut Option<Hit>, rings: &mut Vec<FocusRing>, fit: &mut PageFit, layout: &mut Vec<String>) -> f32 {
    let sets = link_sets(d);
    let traits = if d.data.as_ref().is_some_and(|x| x.kind == Kind::Show) { "節目性質" } else { "電影性質" };
    // UX-DETAIL-DSN: every credit group first (Disney+, which has no 導演, 編劇 or 演員 list).
    let mut lines: Vec<NameLine> = credit_groups(d).iter().map(|g| NameLine::group(g, g.names.len())).collect();
    let lists = [("導演", &sets.directors[..], LinkKind::Person), ("編劇", &sets.writers[..], LinkKind::Person), ("演員", &sets.cast[..], LinkKind::Person), ("類型", &sets.genres[..], LinkKind::Genre), (traits, &sets.traits[..], LinkKind::Mood)];
    lines.extend(lists.into_iter().filter(|(_, v, _)| !v.is_empty()).map(|(l, v, k)| NameLine::new(l, v, k)));
    let Some(x) = d.data.as_ref().filter(|_| !lines.is_empty()) else {
        layout.push("about=-".into());
        return 0.0;
    };
    let p = ui.painter_at(panel);
    let head = y + ABOUT_GAP_TOP;
    let mut job = egui::text::LayoutJob::simple_singleline(format!("關於《{}》", x.title), FontId::proportional(ABOUT_FONT_HEADING), Color32::WHITE);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(40.0));
    let g = ui.fonts_mut(|f| f.layout_job(job));
    p.galley(Pos2::new(left, head + (ABOUT_HEADING_H - g.size().y) / 2.0), g, Color32::WHITE);
    let mut ly = head + ABOUT_HEADING_H + ABOUT_HEADING_GAP;
    let mut parts = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let (mut job, spots) = names_job(&line.head, &line.names, line.kind, ABOUT_FONT_LINE, ABOUT_LABEL);
        job.wrap.max_width = width.max(80.0);
        let g = ui.fonts_mut(|f| f.layout_job(job));
        let origin = Pos2::new(left, ly);
        p.galley(origin, g.clone(), Color32::WHITE);
        place_links(ui, origin, &g, &spots, d, top, "about", drag, hit, rings, &mut parts);
        ly += g.size().y + if i + 1 < lines.len() { ABOUT_LINE_GAP } else { 0.0 };
    }
    let section = Rect::from_min_max(Pos2::new(left, head), Pos2::new(left + width, ly));
    fit.about = Some(head - top);
    layout.push(format!("about={}:cast={}", rect_text(section), sets.cast.len()));
    layout.push(format!("about_lines={}", lines.iter().map(|l| format!("{}:{}", l.label, l.names.len())).collect::<Vec<_>>().join(",")));
    layout.push(format!("links_about={}", if parts.is_empty() { "-".to_string() } else { parts.join(";") }));
    ly - y
}

/// Act on `hit` after the drawing. Returns `shown`.
fn apply(m: &mut Model, hit: Option<Hit>, now: Instant, shown: Shown) -> Shown {
    // A click on another part of the page takes the keyboard focus off 更多, the season list and
    // the cards (REQ-UX-085 (6): the mouse as before), and closes the season list.
    if !matches!(hit, None | Some(Hit::More) | Some(Hit::Close) | Some(Hit::SeasonMenuClose)) && let Some(d) = m.details.as_mut() {
        d.more_focus = false;
        d.link_focus = None;
        if !matches!(hit, Some(Hit::Season(_)) | Some(Hit::SeasonMenu)) {
            d.season_focus = false;
        }
        d.card_focus = None;
    }
    if !matches!(hit, None | Some(Hit::Season(_)) | Some(Hit::SeasonMenu)) {
        m.season_menu_close(now);
    }
    match hit {
        Some(Hit::Close) => m.back(now),
        Some(Hit::Retry) => m.retry("click", now),
        Some(Hit::Play) => m.play_button(now),
        Some(Hit::Picture) => {
            let id = m.details.as_ref().map_or(String::new(), |d| d.key.id.clone());
            m.log(now, format!("details picture id={id}"));
            m.play_button(now);
        }
        Some(Hit::List) => m.details_list_press(now),
        Some(Hit::Thumb) => m.details_thumb_press(now),
        Some(Hit::Remind) => m.details_remind_press(now),
        Some(Hit::Season(i)) => m.season_pick(i, now),
        Some(Hit::SeasonMenu) => {
            if !m.season_menu_close(now) {
                m.season_menu_open(now);
            }
        }
        Some(Hit::SeasonMenuClose) => {}
        Some(Hit::Episode(i)) => m.request_play(Some(i), now),
        Some(Hit::Trailer(i)) => {
            if let Some(d) = m.details.as_mut() {
                d.more_focus = false;
            }
            m.trailer_press_at(i, now);
        }
        Some(Hit::Similar(i)) => m.similar_open(i, now),
        Some(Hit::Collection(i)) => m.collection_play(i, now),
        Some(Hit::Link(i)) => m.link_press(i, now),
        Some(Hit::More) => {
            m.more_press(now);
            return Shown { smooth: true, ..shown };
        }
        None => {}
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browse::{run_job, Dir, Done, FakeSource, PageKind, Source};
    use crate::catalog::TitleRef;
    use crate::service::ServiceId;
    use std::path::PathBuf;
    use std::time::Duration;

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse")
    }

    fn no_delay(mut f: FakeSource) -> FakeSource {
        f.delay = Duration::ZERO;
        f.fail.clear();
        f
    }

    fn fake() -> FakeSource {
        no_delay(FakeSource::load(&fixtures()).unwrap())
    }

    fn settle(m: &mut Model, src: &dyn Source, now: Instant) {
        while !m.out.is_empty() {
            for (job, pgen) in std::mem::take(&mut m.out) {
                let reply = run_job(src, &job);
                m.apply(Done { job, pgen, reply }, now);
            }
        }
    }

    fn ready(src: &dyn Source, service: ServiceId) -> (Model, Instant) {
        let t = Instant::now();
        let mut m = Model::new(&[service], t);
        m.home.vis_cols = 5;
        m.home.view_h = crate::browse::VIEW_H;
        settle(&mut m, src, t);
        (m, t)
    }

    fn ep(id: &str, bookmark: Option<u32>) -> Episode {
        Episode { id: id.into(), season: 1, number: 1, title: String::new(), runtime_s: Some(2700), bookmark_s: bookmark, credits_offset_s: Some(2580), intro_s: None, recap_s: None, still: None, synopsis: None, unreleased: false, avail_text: None }
    }

    /// The test title `id` of `titles-ux-details.json`, found by search.
    fn test_title(f: &FakeSource, id: &str) -> TitleRef {
        f.search("詳細頁", 0).unwrap().items.into_iter().find(|t| t.id == id).unwrap()
    }

    /// Open `id` and load everything: the button text and whether it can play.
    fn open(m: &mut Model, f: &FakeSource, id: &str, t: Instant) -> (String, bool) {
        m.open_details(ServiceId::Netflix, test_title(f, id), t);
        settle(m, f, t);
        button(m.details.as_ref().unwrap())
    }

    /// Open the title `id` of `f` (found by searching `預告測試`) on `service` and load it all.
    fn open_trailer_title(f: &FakeSource, service: ServiceId, id: &str) -> Model {
        let (mut m, t) = ready(f, service);
        let item = f.search("預告測試", 0).unwrap().items.into_iter().find(|x| x.id == id).unwrap();
        m.open_details(service, item, t);
        settle(&mut m, f, t);
        m
    }

    /// UX-TRAILER-DSN: the Disney+ trailer thumbnail is the page's backdrop, under the page's
    /// picture key (no second download). A Netflix item keeps its own key (its picture is not the
    /// backdrop), so its thumbnails do not change.
    #[test]
    fn trailer_image_keys() {
        let d = no_delay(FakeSource::load_disney(&fixtures()).unwrap().unwrap());
        let m = open_trailer_title(&d, ServiceId::Disney, "entity-00000000-0000-4000-8000-000000009101");
        let s = m.details.as_ref().unwrap();
        assert_eq!(s.trailers.len(), 1);
        assert_eq!((s.trailers[0].id.as_str(), s.trailers[0].title.as_deref()), ("fake-trailer-resource-9101", Some("預告")));
        assert_eq!(s.trailers[0].image.as_ref(), s.data.as_ref().unwrap().backdrop.as_ref());
        assert_eq!(trailer_image_key(s, &s.trailers[0]), s.key);
        let m = open_trailer_title(&d, ServiceId::Disney, "entity-00000000-0000-4000-8000-000000009102");
        assert!(m.details.as_ref().unwrap().trailers.is_empty());
        let f = fake();
        let m = open_trailer_title(&f, ServiceId::Netflix, "89405");
        let s = m.details.as_ref().unwrap();
        assert_eq!(s.trailers.len(), 4);
        for t in &s.trailers {
            assert_eq!(trailer_image_key(s, t), TitleKey::new(ServiceId::Netflix, t.id.clone()));
        }
    }

    #[test]
    fn pick_rule() {
        const W: u32 = 2650; // watched: runtime 2700, credits 2580
        assert_eq!(pick_episode(&[], None), None);
        let none = [ep("1", None), ep("2", Some(0)), ep("3", None)];
        assert_eq!(pick_episode(&none, None), Some(EpPick::At { index: 0, resume: false }), "no progress: the first");
        // The last episode with a bookmark, in progress: resume it.
        let eps = [ep("1", Some(W)), ep("2", Some(100)), ep("3", Some(900)), ep("4", None)];
        assert_eq!(pick_episode(&eps, None), Some(EpPick::At { index: 2, resume: true }));
        // Watched: the next one.
        let eps = [ep("1", Some(W)), ep("2", Some(W)), ep("3", None)];
        assert_eq!(pick_episode(&eps, None), Some(EpPick::At { index: 2, resume: false }));
        assert!(watched(&eps[0]) && !watched(&eps[2]) && !watched(&ep("x", Some(2534))) && watched(&ep("x", Some(2535))));
        // The last one watched: the next season.
        let eps = [ep("1", Some(W)), ep("2", Some(W))];
        assert_eq!(pick_episode(&eps, None), Some(EpPick::NextSeason));
        // The service's current episode wins over the bookmarks; watched: the next one.
        let eps = [ep("1", Some(W)), ep("2", None), ep("3", Some(600))];
        assert_eq!(pick_episode(&eps, Some("2")), Some(EpPick::At { index: 1, resume: false }));
        assert_eq!(pick_episode(&eps, Some("1")), Some(EpPick::At { index: 1, resume: false }));
        assert_eq!(pick_episode(&eps, Some("not-here")), Some(EpPick::At { index: 2, resume: true }));
        // No progress data (Disney+: all None): the first episode, no error.
        let eps: Vec<Episode> = (1..4).map(|i| Episode { bookmark_s: None, credits_offset_s: None, ..ep(&i.to_string(), None) }).collect();
        assert_eq!(pick_episode(&eps, None), Some(EpPick::At { index: 0, resume: false }));
    }

    /// UX-DETAIL-ANIM: `back` keeps the page for its close animation; the app pops it at the end of
    /// the last frame. Without the animation (the other tests) `back` pops at once.
    #[test]
    fn close_waits_for_the_animation() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        m.anim.enable(false);
        open(&mut m, &f, "89201", t);
        assert_eq!(m.page(), PageKind::Details);
        // The open runs; Esc in it turns into the close.
        let panel = Rect::from_min_size(Pos2::new(100.0, 32.0), Vec2::new(800.0, 600.0));
        assert!(m.anim.step(t, panel).is_some());
        m.escape(t);
        assert_eq!(m.page(), PageKind::Details, "the page stays for the close");
        assert!(m.anim.busy());
        let mut at = t;
        let mut popped = false;
        for _ in 0..100 {
            assert!(m.anim.step(at, panel).is_some());
            at += Duration::from_millis(16);
            if m.anim.frame_end() {
                popped = true;
                break;
            }
            assert_eq!(m.page(), PageKind::Details);
        }
        assert!(popped, "the close ends after its last frame");
        m.back_now(at);
        assert_eq!(m.page(), PageKind::Home);
        assert!(m.details.is_none());
    }

    #[test]
    fn labels() {
        assert_eq!(play_label(false), "播放");
        assert_eq!(play_label(true), "接續播放");
    }

    /// REQ-UX-011 with the 3 fixtures of the requirement, and the play of the show's button.
    #[test]
    fn button_text_and_play() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        assert_eq!(open(&mut m, &f, "89201", t), ("播放".to_string(), true));
        m.enter(t);
        assert_eq!(m.play.take().map(|p| p.id.id), Some("89201".to_string()));
        m.back(t);
        assert_eq!(open(&mut m, &f, "89202", t).0, "接續播放");
        // Watched movie: from 0, so "播放".
        m.details.as_mut().unwrap().data.as_mut().unwrap().bookmark_s = Some(5200);
        assert_eq!(button(m.details.as_ref().unwrap()).0, "播放");
        m.back(t);
        assert_eq!(open(&mut m, &f, "89203", t), ("接續播放".to_string(), true));
        let d = m.details.as_ref().unwrap();
        assert_eq!((d.season, d.ep_focus), (0, 2), "the focus on the pick");
        assert!(m.logs.iter().any(|l| l.contains("play pick season=1 episode=3 id=89203103 resume=true")));
        // Enter and the button play episode 3.
        m.enter(t);
        assert_eq!(m.play.take().map(|p| p.id.id), Some("89203103".to_string()));
        m.move_focus(Dir::Down, t);
        m.play_button(t);
        assert_eq!(m.play.take().map(|p| p.id.id), Some("89203103".to_string()));
        // The button from another season: that season loads first, then the pick plays.
        m.move_focus(Dir::Right, t);
        settle(&mut m, &f, t);
        assert_eq!(m.details.as_ref().unwrap().season, 1);
        assert_eq!(button(m.details.as_ref().unwrap()).0, "接續播放", "the pick stays");
        m.play_button(t);
        assert_eq!(m.play, None);
        settle(&mut m, &f, t);
        assert_eq!((m.details.as_ref().unwrap().season, m.play.take().map(|p| p.id.id)), (0, Some("89203103".to_string())));
    }

    /// The service's current episode in season 2 (Falcor `current`): the page shows season 2.
    #[test]
    fn current_episode_season() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        assert_eq!(open(&mut m, &f, "89205", t).0, "接續播放");
        let d = m.details.as_ref().unwrap();
        assert_eq!((d.season, d.ep_focus, d.episodes[d.ep_focus].id.as_str()), (1, 1, "89205202"));
        // Details after the seasons: the page switches once, then picks.
        let item = test_title(&f, "89205");
        m.back(t);
        m.open_details(ServiceId::Netflix, item, t);
        let mut jobs = std::mem::take(&mut m.out);
        jobs.reverse(); // seasons first, details last
        for (job, pgen) in jobs {
            let reply = run_job(&f, &job);
            m.apply(Done { job, pgen, reply }, t);
        }
        settle(&mut m, &f, t);
        assert_eq!(button(m.details.as_ref().unwrap()).0, "接續播放");
        // All of season 1 watched, no current: the next season's first episode.
        let mut d = m.details.take().unwrap();
        d.data.as_mut().unwrap().current_episode = None;
        d.pick = None;
        d.auto_season = true;
        d.season = 0;
        d.episodes = f.episodes("89351", 0).unwrap().items;
        m.details = Some(d);
        m.stack.push(PageKind::Details);
        m.settle_pick(t);
        settle(&mut m, &f, t);
        let d = m.details.as_ref().unwrap();
        assert_eq!((d.season, button(d).0.as_str()), (1, "接續播放"), "season 2: its own bookmark");
    }

    /// REQ-UX-013: the season list only with 2 seasons or more; still and synopsis per episode.
    #[test]
    fn season_menu_and_episodes() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        open(&mut m, &f, "89203", t);
        let d = m.details.as_ref().unwrap();
        assert!(season_menu(d));
        assert!(d.episodes.iter().all(|e| e.still.is_some() && e.synopsis.as_deref().is_some_and(|s| !s.is_empty())));
        m.back(t);
        assert_eq!(open(&mut m, &f, "89204", t).0, "播放");
        assert!(!season_menu(m.details.as_ref().unwrap()));
    }

    /// REQ-UX-013 (UX-DETAIL-WEBTEXT, lead decision 152): the season name at the right of
    /// "集數" is the service's name when the season has one. One season without a name: the
    /// title (as the web page), not "第 1 季". One season: plain text, no menu.
    #[test]
    fn season_name_from_data() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        let ctx = egui::Context::default();
        open(&mut m, &f, "89204", t);
        let has = |texts: &[(String, Rect)], s: &str| texts.iter().any(|(x, _)| x == s);
        // The text on the line of "集數" (the season name at the right).
        let on_heading = |texts: &[(String, Rect)], s: &str| {
            let h = texts.iter().find(|(x, _)| x == "集數").map(|(_, r)| r.center().y).expect("集數");
            texts.iter().any(|(x, r)| x == s && (r.center().y - h).abs() < 20.0)
        };
        let texts = frame(&ctx, &mut m, Vec::new(), t);
        assert!(on_heading(&texts, "範例影集") && !has(&texts, "第 1 季"), "{texts:?}");
        // No name in the data, one season: the title.
        m.details.as_mut().unwrap().seasons[0].short_name.clear();
        let title = "詳細頁測試影集 只有 1 季";
        let texts = frame(&ctx, &mut m, Vec::new(), t);
        assert!(on_heading(&texts, title) && !has(&texts, "第 1 季") && !has(&texts, "範例影集"), "{texts:?}");
        let d = m.details.as_ref().unwrap();
        assert_eq!(season_name(d, 0).as_deref(), Some(title));
        assert_eq!(season_name(d, 1), None);
        // No name and an empty title (the details' title): "第 1 季", not an empty text.
        m.details.as_mut().unwrap().data.as_mut().unwrap().title.clear();
        assert_eq!(season_name(m.details.as_ref().unwrap(), 0).as_deref(), Some("第 1 季"));
    }

    /// REQ-UX-013 (lead decision 152): the episodes panel of the playing screen uses the same
    /// season name: one season without a name, the title; no next season.
    #[test]
    fn play_episodes_single_season_title() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        open(&mut m, &f, "89204", t);
        m.details.as_mut().unwrap().seasons[0].short_name.clear();
        let d = m.details.as_ref().unwrap();
        let req = crate::browse::PlayReq { id: crate::service::TitleKey::new(d.key.service, &d.episodes[0].id), title: d.key.clone(), trailer: false };
        let e = m.play_episodes(&req, 0).expect("episodes");
        assert_eq!(e.season, "詳細頁測試影集 只有 1 季");
        assert_eq!(e.next_season, None);
    }

    /// REQ-UX-013 (lead decision 152): a show of 2 seasons or more uses the service's names; a
    /// season without a name is "第 N 季" (in the menu), the other seasons keep their names.
    #[test]
    fn season_name_many_seasons() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        open(&mut m, &f, "89203", t);
        let d = m.details.as_mut().unwrap();
        d.seasons[0].short_name = "範例第一部".into();
        d.seasons[1].short_name.clear();
        let d = m.details.as_ref().unwrap();
        assert!(season_menu(d));
        assert_eq!(season_name(d, 0).as_deref(), Some("範例第一部"));
        assert_eq!(season_name(d, 1).as_deref(), Some("第 2 季"));
        // The menu button shows the same names.
        let ctx = egui::Context::default();
        let texts = frame(&ctx, &mut m, Vec::new(), t);
        assert!(texts.iter().any(|(x, _)| x == "範例第一部"), "{texts:?}");
        m.details.as_mut().unwrap().season = 1;
        let texts = frame(&ctx, &mut m, Vec::new(), t);
        assert!(texts.iter().any(|(x, _)| x == "第 2 季"), "{texts:?}");
    }

    /// Disney+ has no progress data: "播放", the first episode, no error.
    #[test]
    fn disney_no_progress() {
        let d = FakeSource::load_disney(&fixtures()).unwrap().unwrap();
        let (mut m, t) = ready(&d, ServiceId::Disney);
        // The "繼續觀看" row of the fake has progress (UX-MERGED-HOME); this test is about titles without.
        let rows: Vec<TitleRef> = m.home.rows.iter().filter(|r| r.row.context != "continueWatching").flat_map(|r| r.row.items.clone()).collect();
        for kind in [Kind::Movie, Kind::Show] {
            let item = rows.iter().find(|i| i.kind == kind).unwrap().clone();
            m.open_details(ServiceId::Disney, item, t);
            settle(&mut m, &d, t);
            let (label, can) = button(m.details.as_ref().unwrap());
            assert_eq!((label.as_str(), can), ("播放", true));
            if kind == Kind::Show {
                let p = m.details.as_ref().unwrap().pick.unwrap();
                assert_eq!((p.season_no, p.number), (1, 1), "the first episode");
            }
            m.back(t);
        }
        assert!(!m.logs.iter().any(|l| l.contains("error")), "{:?}", m.logs);
    }

    /// REQ-UX-010: closing the details page (also after a play) keeps the home focus and scroll;
    /// from the search page, back to it with its text and results.
    #[test]
    fn close_keeps_page_under() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        for _ in 0..5 {
            m.move_focus(Dir::Down, t);
        }
        m.move_focus(Dir::Right, t);
        m.move_focus(Dir::Right, t);
        let before = (m.home.focus, m.home.top, m.home.rows[5].col, m.home.rows[5].left);
        assert_eq!((before.0, before.2), (5, 2));
        assert!(before.1 > 0, "scrolled");
        m.enter(t);
        settle(&mut m, &f, t);
        assert_eq!(m.page(), PageKind::Details);
        m.back(t);
        assert_eq!((m.home.focus, m.home.top, m.home.rows[5].col, m.home.rows[5].left), before);
        assert!(m.logs.iter().any(|l| l.ends_with(&format!("page=home back top={}", before.1))));
        // Play, back from the play: the details page; Esc: the same home place.
        m.enter(t);
        settle(&mut m, &f, t);
        m.enter(t);
        assert!(m.play.take().is_some());
        m.after_play(t);
        settle(&mut m, &f, t);
        assert_eq!(m.page(), PageKind::Details);
        m.back(t);
        assert_eq!((m.page(), m.home.focus, m.home.top, m.home.rows[5].col, m.home.rows[5].left), (PageKind::Home, before.0, before.1, before.2, before.3));
        // From search.
        m.open_search(t);
        m.search_edit("詳細頁".into(), t);
        m.tick(t + crate::browse::DEBOUNCE);
        settle(&mut m, &f, t);
        m.move_focus(Dir::Down, t);
        m.enter(t);
        settle(&mut m, &f, t);
        assert_eq!(m.stack, vec![PageKind::Home, PageKind::Search, PageKind::Details]);
        m.back(t);
        assert_eq!((m.page(), m.search.text.as_str(), m.search.groups[0].results.len(), m.search.focus), (PageKind::Search, "詳細頁", 5, Some((0, 0))));
    }

    /// REQ-BRW-020, REQ-UX-006 (UX-PLAYFLOW): a click or `Enter` on a "continue watching" card
    /// opens its details page, as on the other rows; nothing plays. The play button of that
    /// page plays from the bookmark (REQ-BRW-023).
    #[test]
    fn continue_watching_opens_details() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        assert_eq!(m.home.rows[0].row.context, "continueWatching");
        // Column 3: a movie with a bookmark of 1140 s on the item.
        let item = m.home.rows[0].row.items[3].clone();
        assert_eq!((item.kind, item.bookmark_s), (Kind::Movie, Some(1140)));
        m.click_home(0, 3, t);
        settle(&mut m, &f, t);
        assert_eq!((m.page(), m.details.as_ref().map(|d| d.item.id.clone())), (PageKind::Details, Some(item.id.clone())), "click");
        assert_eq!(m.play, None, "click: no play");
        m.back(t);
        assert_eq!((m.page(), m.home.focus, m.home.rows[0].col), (PageKind::Home, 0, 3));
        m.enter(t);
        settle(&mut m, &f, t);
        assert_eq!((m.page(), m.details.as_ref().map(|d| d.item.id.clone())), (PageKind::Details, Some(item.id.clone())), "Enter");
        assert_eq!(m.play, None, "Enter: no play");
        assert!(!m.logs.iter().any(|l| l.contains("play start")), "{:?}", m.logs);
        assert_eq!(button(m.details.as_ref().unwrap()), ("接續播放".to_string(), true));
        m.play_button(t);
        let req = m.play.take().expect("the play button plays");
        assert_eq!((req.id.id.as_str(), m.play_title(&req).start_s), (item.id.as_str(), 1140));
    }

    /// One frame of the details page on a 1280x720 screen, with `events`. Returns the drawn
    /// texts and their rectangles.
    fn frame(ctx: &egui::Context, m: &mut Model, events: Vec<egui::Event>, t: Instant) -> Vec<(String, Rect)> {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
            let ep = m.details.as_ref().map_or(0.0, |d| d.ep_top as f32);
            draw_details(ui, screen, m, &mut |_, _, _| None, ep, &mut EpDrag { clicks: true, ..Default::default() }, t);
        });
        // The first pass uploads the font atlas. No renderer applies it here; epaint's debug
        // assert fails when an unapplied TexturesDelta is dropped.
        out.textures_delta.clear();
        fn walk(s: &egui::Shape, out: &mut Vec<(String, Rect)>) {
            match s {
                egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                _ => {}
            }
        }
        let mut texts = Vec::new();
        out.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
        texts
    }

    /// One frame of the details page on a `size` screen: the drawn texts, the drag data and
    /// the `[ui] layout details` line.
    fn frame_at(ctx: &egui::Context, m: &mut Model, size: Vec2, t: Instant) -> (Vec<(String, Rect)>, EpDrag, String) {
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let mut drag = EpDrag { clicks: true, ..Default::default() };
        let mut layout = String::new();
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            let ep = m.details.as_ref().map_or(0.0, |d| d.ep_top as f32);
            layout = draw_details(ui, screen, m, &mut |_, _, _| None, ep, &mut drag, t).layout.unwrap_or_default();
        });
        out.textures_delta.clear();
        fn walk(s: &egui::Shape, out: &mut Vec<(String, Rect)>) {
            match s {
                egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                _ => {}
            }
        }
        let mut texts = Vec::new();
        out.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
        (texts, drag, layout)
    }

    /// The fixture of UX-DETAIL-EPROWS (`titles-ux-eprows.json`): 89601 a show of 1 season, 3
    /// episodes, episode 2 with a bookmark and current; 89602 a movie. Both have a trailer.
    fn eprows_title(f: &FakeSource, id: &str) -> TitleRef {
        f.search("集清單測試", 0).unwrap().items.into_iter().find(|t| t.id == id).unwrap()
    }

    /// The value of `key=` in a layout line.
    fn field<'a>(line: &'a str, key: &str) -> &'a str {
        line.split(' ').find_map(|w| w.strip_prefix(key)).unwrap_or_else(|| panic!("no {key} in {line}"))
    }

    /// The rectangle of a layout value `x,y,w,h` (anything after a `:` is dropped).
    fn layout_rect(v: &str) -> Rect {
        let n: Vec<f32> = v.split(':').next().unwrap().split(',').map(|x| x.parse().unwrap()).collect();
        Rect::from_min_size(Pos2::new(n[0], n[1]), Vec2::new(n[2], n[3]))
    }

    /// The centre of the close button (UX-DETAIL-HERO) on a 1280x720 screen.
    fn close_at(ctx: &egui::Context, m: &mut Model, t: Instant) -> Pos2 {
        let (_, _, line) = frame_at(ctx, m, Vec2::new(1280.0, 720.0), t);
        layout_rect(field(&line, "close=")).center()
    }

    /// The fixture of UX-DETAIL-HERO (`titles-ux-hero.json`): 89901 a movie with a title logo,
    /// no progress; 89902 a show with a title logo and a current episode at 15 of 45 minutes;
    /// 89903 a movie without a logo, 30 of 90 minutes.
    fn hero_title(f: &FakeSource, id: &str) -> TitleRef {
        f.search("上方大圖", 0).unwrap().items.into_iter().find(|t| t.id == id).unwrap()
    }

    /// One frame of the details page on a `size` screen: the layout line and the title kind.
    fn hero_frame(ctx: &egui::Context, m: &mut Model, size: Vec2, t: Instant) -> (String, Option<&'static str>) {
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let (mut layout, mut kind) = (String::new(), None);
        for _ in 0..2 {
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                let shown = draw_details(ui, screen, m, &mut |_, _, _| None, 0.0, &mut EpDrag { clicks: true, ..Default::default() }, t);
                (layout, kind) = (shown.layout.unwrap_or_default(), shown.title);
            });
            out.textures_delta.clear();
        }
        (layout, kind)
    }

    /// REQ-STY-006 (1) to (3), REQ-STY-011 (1) to (5), REQ-UX-084 (1), (2) (UX-DETAIL-HERO): the
    /// panel, the picture area, the title logo or text, the buttons and the close button, narrow
    /// and wide. Within ±2 px of the web client's values.
    #[test]
    fn hero_layout() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        let ctx = egui::Context::default();
        let near = |a: f32, b: f32| (a - b).abs() <= 2.0;
        // (window, panel width, picture height, logo width, row bottom)
        for (size, band, pw, ph, lw, rb) in [(Vec2::new(1248.0, 720.0), "narrow", 850.0, 479.0, 340.0, 64.0), (Vec2::new(1280.0, 720.0), "wide", 917.0, 517.0, 366.8, 66.0), (Vec2::new(1888.0, 951.0), "wide", 917.0, 517.0, 366.8, 66.0)] {
            let mut play_bottom = Vec::new();
            for (id, kind, progress) in [("89901", "logo", false), ("89902", "logo", true), ("89903", "text", true)] {
                m.open_details(ServiceId::Netflix, hero_title(&f, id), t);
                settle(&mut m, &f, t);
                let (line, shown) = hero_frame(&ctx, &mut m, size, t);
                let ctx_line = format!("{id} {size:?}: {line}");
                assert_eq!(shown, Some(kind), "{ctx_line}");
                assert_eq!(field(&line, "hero_band="), band, "{ctx_line}");
                // REQ-STY-006 (1): the panel width, centred, 32 under the top.
                let panel = layout_rect(field(&line, "panel="));
                assert!(near(panel.width(), pw) && near(panel.left(), size.x - panel.right()) && near(panel.top(), 32.0), "panel {ctx_line}");
                // REQ-STY-011 (1), (3): the picture area at the panel top, its size.
                let hero = layout_rect(field(&line, "hero="));
                assert!(near(hero.width(), pw) && near(hero.height(), ph) && near(hero.top(), panel.top()), "hero {ctx_line}");
                // REQ-STY-006 (3), REQ-STY-011 (2): the title on the picture, 48 from the left; a
                // logo 40 % of the panel width.
                let title = field(&line, "hero_title=");
                assert!(title.starts_with(&format!("{kind}:")), "{ctx_line}");
                let tr = layout_rect(title.split_once(':').unwrap().1);
                assert!(near(tr.left(), panel.left() + 48.0) && hero.contains_rect(tr), "title {ctx_line}");
                if kind == "logo" {
                    assert!(near(tr.width(), lw) && near(tr.height(), lw * 160.0 / 600.0), "logo {ctx_line}");
                }
                // REQ-STY-011 (2): play 48 from the left, its bottom 64 or 66 above the picture's.
                let play = layout_rect(field(&line, "buttons=").split(';').next().unwrap().strip_prefix("play:").unwrap());
                assert!(near(play.left(), panel.left() + 48.0) && near(hero.bottom() - play.bottom(), rb) && hero.contains_rect(play), "play {ctx_line}");
                // REQ-UX-077: the progress bar on the picture, between the title and the buttons.
                if progress {
                    let bar = layout_rect(field(&line, "bar="));
                    assert!(hero.contains_rect(bar) && bar.top() > tr.bottom() && bar.bottom() < play.top(), "bar {ctx_line}");
                } else {
                    assert_eq!(field(&line, "progress="), "-", "{ctx_line}");
                    assert!(near(play.top() - tr.bottom(), 24.0), "title 24 above the buttons: {ctx_line}");
                }
                play_bottom.push(play.bottom());
                // REQ-STY-011 (5): the close button 36x40, 16 from the panel's top and right.
                let close = layout_rect(field(&line, "close="));
                assert!(near(close.width(), 36.0) && near(close.height(), 40.0) && near(close.top() - panel.top(), 16.0) && near(panel.right() - close.right(), 16.0), "close {ctx_line}");
                m.back(t);
            }
            // REQ-STY-011 (4): the same button place with and without progress.
            assert!(play_bottom.windows(2).all(|w| near(w[0], w[1])), "{play_bottom:?}");
        }
    }

    /// REQ-STY-011 (5), REQ-UX-083: no 關閉 or Esc text on the page; a click on the round close
    /// button and `Esc` both close it.
    #[test]
    fn hero_close_button() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        let ctx = egui::Context::default();
        m.open_details(ServiceId::Netflix, hero_title(&f, "89902"), t);
        settle(&mut m, &f, t);
        let (texts, _, _) = frame_at(&ctx, &mut m, Vec2::new(1280.0, 720.0), t);
        assert!(!texts.iter().any(|(s, _)| s.contains("關閉") || s.contains("Esc")), "{texts:?}");
        let close = close_at(&ctx, &mut m, t);
        click(&ctx, &mut m, close, t);
        assert_eq!((m.page(), m.play.as_ref()), (PageKind::Home, None));
        m.open_details(ServiceId::Netflix, hero_title(&f, "89902"), t);
        settle(&mut m, &f, t);
        m.back(t);
        assert_eq!(m.page(), PageKind::Home, "Esc");
    }

    /// REQ-UX-084 (design 1.4): the logo box is 40 % of the panel wide at the logo's ratio; a tall
    /// logo is at most 40 % of the picture high, narrower at the same ratio. The fake reads the
    /// logo field; a title without one has none.
    #[test]
    fn hero_logo_box() {
        use crate::theme::detail::{hero_band, HERO_NARROW, HERO_WIDE};
        assert_eq!((HERO_NARROW.height(HERO_NARROW.panel_w), HERO_WIDE.height(HERO_WIDE.panel_w)), (HERO_NARROW.h, HERO_WIDE.h));
        assert_eq!((hero_band(1279.0), hero_band(1280.0), hero_band(1600.0)), (HERO_NARROW, HERO_WIDE, HERO_WIDE));
        let img = |w, h| Image { url: String::new(), width: w, height: h };
        let r = logo_rect(&img(600, 160), 48.0, 300.0, 850.0, 479.0);
        assert_eq!((r.left(), r.bottom(), r.width()), (48.0, 300.0, 340.0));
        assert!((r.height() - 340.0 * 160.0 / 600.0).abs() < 0.01, "{r:?}");
        let r = logo_rect(&img(400, 400), 48.0, 300.0, 850.0, 479.0);
        assert!((r.height() - 479.0 * 0.4).abs() < 0.01 && (r.width() - r.height()).abs() < 0.01, "{r:?}");
        let f = fake();
        let logo = |id: &str| f.details(&hero_title(&f, id).id).unwrap().extra.logo;
        // The url is a local path: compare components, not text (`\` on Windows).
        assert!(logo("89901").is_some_and(|l| std::path::Path::new(&l.url).ends_with("logos/l0.png") && (l.width, l.height) == (600, 160)));
        assert!(logo("89902").is_some() && logo("89903").is_none());
    }

    /// REQ-STY-007 (2), (4): lines of 136 with no space, only the current episode's line has a
    /// background, the bar on the episode with a bookmark; the narrow and wide values.
    /// REQ-UX-083 (1): no key hint text on the page.
    #[test]
    fn episode_rows() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        m.open_details(ServiceId::Netflix, eprows_title(&f, "89601"), t);
        settle(&mut m, &f, t);
        let ctx = egui::Context::default();
        // The picture is 16:9 (UX-DETAIL-HERO): a taller window shows the lines at the page top.
        for (size, band, still) in [(Vec2::new(1888.0, 1200.0), "wide", "142x80"), (Vec2::new(1248.0, 1000.0), "narrow", "130x73")] {
            frame_at(&ctx, &mut m, size, t);
            let (texts, _, line) = frame_at(&ctx, &mut m, size, t);
            assert_eq!(field(&line, "band="), band);
            assert!(field(&line, "still=").starts_with(still), "{line}");
            assert_eq!((field(&line, "h="), field(&line, "gap="), field(&line, "line="), field(&line, "current_bg=")), ("136", "0", "64,64,64", "51,51,51"));
            assert_eq!((field(&line, "heading="), field(&line, "season_font=")).0.split(':').next(), Some("24"));
            assert_eq!(field(&line, "season="), "name");
            let rows: Vec<Vec<&str>> = field(&line, "rows=").split(';').map(|r| r.split(':').collect()).collect();
            assert!(!rows.is_empty(), "{line}");
            let rect = |r: &Vec<&str>| r[1].split(',').map(|v| v.parse::<f32>().unwrap()).collect::<Vec<_>>();
            for w in rows.windows(2) {
                let (a, b) = (rect(&w[0]), rect(&w[1]));
                assert_eq!((a[3], b[1] - a[1]), (136.0, 136.0), "no space between lines: {line}");
            }
            for r in &rows {
                let cur = r[0] == "1";
                assert_eq!((r[2] == "cur", r[3] == "bar"), (cur, cur), "{line}");
            }
            assert!(!texts.iter().any(|(s, _)| s.contains("Enter：") || s.contains("Esc：")), "no key hints: {texts:?}");
        }
    }

    /// REQ-UX-083 (1): the movie page and a show of 2 seasons have no key hint text either.
    #[test]
    fn no_key_hints() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        m.lists.supported.insert(ServiceId::Netflix);
        let ctx = egui::Context::default();
        for id in ["89202", "89203", "89204"] {
            open(&mut m, &f, id, t);
            let texts = frame(&ctx, &mut m, Vec::new(), t);
            assert!(!texts.iter().any(|(s, _)| s.contains('：') && (s.contains("Esc") || s.contains("Tab"))), "{id}: {texts:?}");
            m.back(t);
        }
    }

    /// The page geometry (design 4.3, 4.4): range, focus line, lines in view.
    #[test]
    fn page_fit() {
        let fit = PageFit { head: 450.0, view: 708.0, tail: 246.0, trailer: Some((480.0 + 3.0 * EP_H, 645.0 + 3.0 * EP_H)), ..PageFit::default() };
        let n = 3;
        assert_eq!(fit.content(n), 450.0 + 408.0 + 246.0);
        assert_eq!(fit.max_off(n), 1104.0 - 708.0);
        assert_eq!(fit.max_line(n), 3);
        assert_eq!(fit.off(3.0, n), 396.0, "the last line stops at the content end");
        // Line 0 is wholly in view at the top; line 1 needs one step.
        assert_eq!(fit.rows_in_view(0, n), Some((0, 0)));
        assert_eq!(fit.line_for_row(0, 0, n), 0);
        assert_eq!(fit.line_for_row(1, 0, n), 1);
        assert_eq!(fit.line_for_row(2, 0, n), 2);
        assert_eq!(fit.line_for_row(0, 3, n), 3, "line 0 is still in view at line 3");
        assert_eq!(fit.rows_in_view(3, n), Some((0, 2)));
        // A view lower than a line: no line in view at the top.
        let small = PageFit { view: 100.0, ..fit };
        assert_eq!(small.rows_in_view(0, n), None);
        assert_eq!(fit.heading_line(), 2);
        assert_eq!(PageFit::default().rows_in_view(0, 0), None);
    }

    /// UX-TRAILER-LIST design 1: 3 columns of 242 with 20 between them in 936; one row is
    /// the section of UX-TRAILER-BTN; 4 items are 3 and 1, the last row left; a narrow
    /// section has fewer columns; the length text.
    #[test]
    fn trailer_grid() {
        assert_eq!((trailer_cols(936.0), trailer_cols(766.0), trailer_cols(765.0), trailer_cols(100.0)), (3, 3, 2, 1));
        assert_eq!(trailer_section_h(0, 936.0), 0.0);
        assert_eq!(trailer_section_h(1, 936.0), TRAILER_SECTION_H);
        assert_eq!(trailer_section_h(3, 936.0), TRAILER_SECTION_H);
        assert_eq!(trailer_section_h(4, 936.0), TRAILER_SECTION_H + TRAILER_ITEM_H + TRAILER_ROW_GAP);
        assert_eq!(TRAILER_SECTION_H, 224.0);
        let r: Vec<Rect> = (0..4).map(|i| trailer_rect(i, 32.0, 100.0, 936.0)).collect();
        assert_eq!((r[0].left(), r[0].top(), r[0].width(), r[0].height()), (32.0, 100.0 + 12.0 + 35.0 + 12.0, 242.0, 165.0));
        assert_eq!((r[1].left(), r[2].left()), (32.0 + 262.0, 32.0 + 524.0));
        assert_eq!((r[3].left(), r[3].top()), (32.0, r[0].top() + 165.0 + 16.0));
        let t = |s: Option<u32>| trailer_length_text(&crate::catalog::Trailer { runtime_s: s, ..Default::default() });
        assert_eq!((t(Some(108)), t(Some(25)), t(Some(3725)), t(None), t(Some(0))), (Some("2 分鐘".into()), Some("1 分鐘".into()), Some("1 小時 2 分鐘".into()), None, None));
    }

    /// 720 high (PR #388 review N4): the trailer item of a show and of a movie can be seen or
    /// scrolled to: `Tab` to it scrolls the page, the wheel goes to the content end.
    #[test]
    fn trailer_in_view_720() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        let ctx = egui::Context::default();
        let size = Vec2::new(1280.0, 720.0);
        for id in ["89601", "89602"] {
            m.open_details(ServiceId::Netflix, eprows_title(&f, id), t);
            settle(&mut m, &f, t);
            frame_at(&ctx, &mut m, size, t);
            m.details_tab_trailer(t);
            m.details_reveal(t);
            let (_, drag, line) = frame_at(&ctx, &mut m, size, t);
            let item = drag.trailer.expect("a trailer item");
            assert!(item.top() >= 12.0 && item.bottom() <= 720.0, "{id}: {item:?} {line}");
            // Back to play: the page goes to its top.
            m.details_tab_trailer(t);
            m.details_reveal(t);
            assert_eq!(m.details.as_ref().unwrap().ep_top, 0);
            // The wheel to the end shows the trailer too.
            let max = m.wheel_ep(99.0, t);
            let (_, drag, line) = frame_at(&ctx, &mut m, size, t);
            let item = drag.trailer.unwrap();
            assert!(item.bottom() <= 720.0, "{id} wheel {max}: {item:?} {line}");
            assert_eq!(field(&line, "off="), field(&line, "max="), "{line}");
            m.back(t);
        }
    }

    /// PR #388 review N8: with the focus on the trailer item, the keyboard menu does not open
    /// (`drag.focus` is None); with the focus on play, it is the focused episode.
    #[test]
    fn trailer_focus_no_menu() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        m.open_details(ServiceId::Netflix, eprows_title(&f, "89601"), t);
        settle(&mut m, &f, t);
        let ctx = egui::Context::default();
        let size = Vec2::new(1280.0, 1080.0);
        frame_at(&ctx, &mut m, size, t);
        let (_, drag, _) = frame_at(&ctx, &mut m, size, t);
        assert_eq!(drag.focus.map(|f| f.0), Some(1), "the pick (current episode 2) has the focus");
        m.details_tab_trailer(t);
        assert!(m.details.as_ref().unwrap().trailer_focus);
        let (_, drag, line) = frame_at(&ctx, &mut m, size, t);
        assert_eq!(drag.focus, None, "{line}");
        assert!(!field(&line, "rows=").contains("focus"), "no focus ring: {line}");
    }

    /// Design 4.4: `↓` scrolls the page the least to show the focused line; the wheel moves the
    /// focus into view; a season switch keeps the heading in view.
    #[test]
    fn focus_scrolls_page() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        open(&mut m, &f, "89203", t);
        let ctx = egui::Context::default();
        let size = Vec2::new(1280.0, 1080.0);
        frame_at(&ctx, &mut m, size, t);
        assert_eq!(m.details.as_ref().unwrap().ep_top, 0, "the page opens at its top");
        for _ in 0..2 {
            m.move_focus(Dir::Down, t);
        }
        let d = m.details.as_ref().unwrap();
        assert_eq!(d.ep_focus, 4);
        let (a, b) = d.fit.rows_in_view(d.ep_top, d.episodes.len()).unwrap();
        assert!(a <= 4 && 4 <= b, "{a} {b} top={}", d.ep_top);
        m.wheel_ep(0.0, t);
        let d = m.details.as_ref().unwrap();
        assert_eq!(d.ep_top, 0);
        assert!(d.fit.rows_in_view(0, d.episodes.len()).is_some_and(|(a, b)| a <= d.ep_focus && d.ep_focus <= b), "the focus into view");
        m.wheel_ep(4.0, t);
        m.move_focus(Dir::Right, t);
        let d = m.details.as_ref().unwrap();
        assert!(d.ep_top <= d.fit.heading_line(), "{} {}", d.ep_top, d.fit.heading_line());
    }

    /// Design 4.4 at 720 high (PR #432 review N1): the picture fills the top, no whole episode
    /// line shows at the page top; `↓` twice scrolls the page so that the focused line is in
    /// view. 608 is the app's page height at 720 (720 less the top bar of 80, less 32).
    #[test]
    fn focus_scrolls_page_720() {
        for h in [720.0, 608.0] {
            let f = fake();
            let (mut m, t) = ready(&f, ServiceId::Netflix);
            open(&mut m, &f, "89203", t);
            let ctx = egui::Context::default();
            let size = Vec2::new(1280.0, h);
            frame_at(&ctx, &mut m, size, t);
            let d = m.details.as_ref().unwrap();
            assert_eq!(d.ep_top, 0, "{h}: the page opens at its top");
            for _ in 0..2 {
                m.move_focus(Dir::Down, t);
            }
            let d = m.details.as_ref().unwrap();
            assert_eq!(d.ep_focus, 4, "{h}");
            let view = d.fit.rows_in_view(d.ep_top, d.episodes.len());
            assert!(view.is_some_and(|(a, b)| a <= 4 && 4 <= b), "{h}: {view:?} top={}", d.ep_top);
            // The drawn page agrees: the focused line is on the screen.
            frame_at(&ctx, &mut m, size, t);
            let (_, drag, line) = frame_at(&ctx, &mut m, size, t);
            let focus = drag.focus.unwrap_or_else(|| panic!("{h}: a focused line: {line}"));
            assert!(focus.0 == 4 && focus.1.top() >= 0.0 && focus.1.bottom() <= h, "{h}: {focus:?} {line}");
        }
    }

    /// The center of the round 我的清單 button of one frame (it has an icon, no text; UX-DETAIL-FILL).
    fn list_at(ctx: &egui::Context, m: &mut Model, t: Instant) -> Pos2 {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let mut at = None;
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            let ep = m.details.as_ref().map_or(0.0, |d| d.ep_top as f32);
            at = draw_details(ui, screen, m, &mut |_, _, _| None, ep, &mut EpDrag { clicks: true, ..Default::default() }, t).list.map(|l| l.rect.center());
        });
        out.textures_delta.clear();
        at.expect("a 我的清單 button")
    }

    /// A mouse click at `pos`: move, press, release (one frame each).
    fn click(ctx: &egui::Context, m: &mut Model, pos: Pos2, t: Instant) {
        frame(ctx, m, vec![egui::Event::PointerMoved(pos)], t);
        for pressed in [true, false] {
            frame(ctx, m, vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }], t);
        }
    }

    /// REQ-BRW-020, REQ-UX-010 (UX-PLAYFLOW): a click outside the details panel closes the page;
    /// the home focus and scroll are as before. A click on the panel itself does not close it.
    #[test]
    fn click_outside_closes() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        for _ in 0..5 {
            m.move_focus(Dir::Down, t);
        }
        m.move_focus(Dir::Right, t);
        m.move_focus(Dir::Right, t);
        let before = (m.home.focus, m.home.top, m.home.rows[5].col, m.home.rows[5].left);
        assert!(before.1 > 0, "scrolled");
        m.enter(t);
        settle(&mut m, &f, t);
        assert_eq!(m.page(), PageKind::Details);
        let ctx = egui::Context::default();
        frame(&ctx, &mut m, Vec::new(), t);
        // The panel is 917 wide, in the middle: x 182 to 1099, from y 32; the picture (it
        // plays) ends at y 549. Its right padding under the picture: a click on the panel, not on
        // the picture, a button or an episode.
        click(&ctx, &mut m, Pos2::new(1090.0, 600.0), t);
        assert_eq!(m.page(), PageKind::Details, "a click on the panel keeps the page");
        assert_eq!(m.play, None);
        // Left of the panel: the dark layer.
        click(&ctx, &mut m, Pos2::new(60.0, 400.0), t);
        assert_eq!(m.page(), PageKind::Home, "a click outside closes the page");
        assert_eq!((m.home.focus, m.home.top, m.home.rows[5].col, m.home.rows[5].left), before);
        assert!(m.logs.iter().any(|l| l.ends_with(&format!("page=home back top={}", before.1))));
        assert_eq!(m.play, None);
    }

    /// UX-CLICK-PLAY (NF-OBS-1220 item 52): a click on the picture at the top plays as the
    /// play button (the same episode).
    #[test]
    fn picture_plays() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        m.enter(t);
        settle(&mut m, &f, t);
        assert_eq!(m.page(), PageKind::Details);
        let ctx = egui::Context::default();
        frame(&ctx, &mut m, Vec::new(), t);
        m.play_button(t);
        let button = m.play.take().expect("the play button plays");
        click(&ctx, &mut m, Pos2::new(640.0, 60.0), t);
        assert_eq!(m.play.take(), Some(button), "the picture plays the same");
        assert!(m.logs.iter().any(|l| l.contains("details picture id=")));
        assert_eq!(m.page(), PageKind::Details);
    }

    /// UX-RATING-NF: the details page has a 讚 button after 我的清單 only for a service with a rating;
    /// a press sends one request and the button says 已按讚; `←` `→` do not reach it.
    #[test]
    fn thumb_button_on_details() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        let item = m.home.rows.iter().flat_map(|r| &r.row.items).find(|t| t.kind == crate::catalog::Kind::Movie).unwrap().clone();
        m.open_details(ServiceId::Netflix, item, t);
        settle(&mut m, &f, t);
        let key = m.details.as_ref().unwrap().key.clone();
        assert_eq!(m.thumb_button(&key), None, "no rating: no button");
        m.thumbs.supported.insert(ServiceId::Netflix);
        m.lists.supported.insert(ServiceId::Netflix);
        let ctx = egui::Context::default();
        frame(&ctx, &mut m, Vec::new(), t);
        assert_eq!(row_buttons(false, true, true), vec![RowButton::Play, RowButton::MyList, RowButton::Rate]);
        m.details_thumb_press(t);
        assert!(matches!(m.out.as_slice(), [(crate::browse::Job::Thumb { up: true, .. }, _)]), "{:?}", m.out);
        m.details_thumb_press(t);
        assert_eq!(m.out.len(), 1, "busy: no second request");
        settle(&mut m, &f, t);
        assert_eq!(m.thumb_button(&key).map(|b| b.label()), Some("已按讚"));
        m.details_side(Dir::Right, t);
        m.details_side(Dir::Right, t);
        assert!(m.details.as_ref().unwrap().list_focus, "the keys stop at 我的清單");
    }

    /// REQ-UX-007, 051: `Tab` puts the focus on the 我的清單 button, `Enter` presses it (one
    /// request, no play), `Tab` goes back to play. Without a my list `Tab` stays on play.
    #[test]
    fn list_button_keys() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        let queue: Vec<String> = m.home.rows.iter().filter(|r| r.row.context == crate::browse::LIST_CONTEXT).flat_map(|r| r.row.items.iter().map(|t| t.id.clone())).collect();
        let item = m.home.rows.iter().flat_map(|r| &r.row.items).find(|t| t.kind == crate::catalog::Kind::Movie && !queue.contains(&t.id)).unwrap().clone();
        m.open_details(ServiceId::Netflix, item.clone(), t);
        settle(&mut m, &f, t);
        m.details_tab(t);
        assert!(!m.details.as_ref().unwrap().list_focus, "no my list: the focus stays");
        m.lists.supported.insert(ServiceId::Netflix);
        let key = m.details.as_ref().unwrap().key.clone();
        assert_eq!(m.list_button(&key).map(|b| b.label()), Some(crate::browse_home::LIST_ADD));
        m.details_tab(t);
        assert!(m.details.as_ref().unwrap().list_focus);
        m.enter(t);
        assert!(m.play.is_none());
        assert!(matches!(m.out.as_slice(), [(crate::browse::Job::List { add: true, .. }, _)]), "{:?}", m.out);
        settle(&mut m, &f, t);
        assert_eq!(m.list_button(&key).map(|b| b.label()), Some(crate::browse_home::LIST_REMOVE));
        assert_eq!(m.page(), PageKind::Details);
        m.details_tab(t);
        assert!(!m.details.as_ref().unwrap().list_focus);
        m.enter(t);
        assert!(m.play.is_some(), "Enter on play plays");
    }

    /// REQ-UX-077: the progress line text and fraction.
    #[test]
    fn progress_text() {
        assert_eq!(progress_line(Some(1800), Some(6060)), Some((1800.0 / 6060.0, "30 分鐘/101 分鐘".to_string())));
        assert_eq!(progress_line(Some(300), Some(2700)).map(|p| p.1), Some("5 分鐘/45 分鐘".to_string()));
        assert_eq!(progress_line(Some(9000), Some(2700)), Some((1.0, "45 分鐘/45 分鐘".to_string())), "past the end: full");
        for (b, r) in [(None, Some(2700)), (Some(0), Some(2700)), (Some(300), None), (Some(300), Some(0))] {
            assert_eq!(progress_line(b, r), None, "{b:?} {r:?}");
        }
        assert_eq!((length_text(6060), length_text(7200), length_text(2700), length_text(89)), ("1 小時 41 分鐘".into(), "2 小時".into(), "45 分鐘".into(), "1 分鐘".into()));
    }

    /// REQ-UX-077 with the fixtures: the movie's bookmark, the show's current episode (the card
    /// cache: a card read first, then no new request), none for the others.
    #[test]
    fn details_progress_fixtures() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        let want = [("89201", None), ("89202", Some("30 分鐘/90 分鐘")), ("89203", None), ("89205", Some("5 分鐘/45 分鐘"))];
        for (id, text) in want {
            open(&mut m, &f, id, t);
            assert_eq!(m.details_progress().map(|p| p.1), text.map(str::to_string), "{id}");
            m.back(t);
        }
        // The card asked first: the details page sends no current episode request.
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        m.want_current(ServiceId::Netflix, vec!["89205".into()], "card", t);
        settle(&mut m, &f, t);
        let n = m.logs.iter().filter(|l| l.contains("card current request")).count();
        m.open_details(ServiceId::Netflix, test_title(&f, "89205"), t);
        assert!(!m.out.iter().any(|(j, _)| matches!(j, crate::browse::Job::Current { .. })), "{:?}", m.out);
        settle(&mut m, &f, t);
        assert_eq!(m.logs.iter().filter(|l| l.contains("card current request")).count(), n);
        assert_eq!(m.details_progress().map(|p| p.1).as_deref(), Some("5 分鐘/45 分鐘"));
        // REQ-UX-067: the current episode and its synopsis.
        let (head, syn) = m.details_episode().unwrap();
        assert_eq!(head, "第 2 季第 2 集：第 2 集：細節 2-2");
        assert!(syn.unwrap().starts_with("虛構的第 2 季第 2 集簡介"));
    }

    /// A Disney+-like source over the fake (DEF-DSN-EPISODE-ROW): no `Source::current` (the
    /// trait's empty list), and the details' `current_episode` set to `current` when given.
    struct NoCurrent<'a> {
        f: &'a FakeSource,
        current: Option<crate::catalog::EpisodeRef>,
    }

    impl Source for NoCurrent<'_> {
        fn home(&self, rows: usize, per_row: usize) -> crate::service::Res<crate::catalog::Home> {
            self.f.home(rows, per_row)
        }
        fn row_op(&self, old: &crate::catalog::Row, from: u32, rows: usize, per_row: usize) -> crate::service::Res<crate::catalog::RowOutcome> {
            self.f.row_op(old, from, rows, per_row)
        }
        fn details(&self, id: &str) -> crate::service::Res<Details> {
            let mut d = self.f.details(id)?;
            if self.current.is_some() {
                d.current_episode = self.current.clone();
            }
            Ok(d)
        }
        fn seasons(&self, show_id: &str) -> crate::service::Res<Vec<crate::catalog::Season>> {
            self.f.seasons(show_id)
        }
        fn episodes(&self, season_id: &str, from: u32) -> crate::service::Res<crate::catalog::Page<Episode>> {
            self.f.episodes(season_id, from)
        }
        fn search(&self, term: &str, from: u32) -> crate::service::Res<crate::catalog::Page<TitleRef>> {
            self.f.search(term, from)
        }
        fn continue_watching(&self) -> crate::service::Res<Option<crate::catalog::Row>> {
            self.f.continue_watching()
        }
    }

    /// Open `id` of the fake on the Disney+-like source `src` and load everything.
    fn open_no_current(f: &FakeSource, src: &NoCurrent, id: &str) -> (Model, Instant) {
        let (mut m, t) = ready(src, ServiceId::Disney);
        m.open_details(ServiceId::Disney, test_title(f, id), t);
        settle(&mut m, src, t);
        (m, t)
    }

    /// DEF-DSN-EPISODE-ROW (a): no card current (Disney+), the details' current episode is
    /// season 1 episode 3: the left column and the progress line show it, from the episodes.
    #[test]
    fn details_own_current() {
        let f = fake();
        let cur = crate::catalog::EpisodeRef { id: "89203103".into(), season: Some(1) };
        let src = NoCurrent { f: &f, current: Some(cur) };
        let (m, _) = open_no_current(&f, &src, "89203");
        let d = m.details.as_ref().unwrap();
        assert!(matches!(m.cur.get(&d.key), Some(Cur::Ready(None))), "card current found nothing");
        let (head, syn) = m.details_episode().unwrap();
        assert_eq!(head, "第 1 季第 3 集：第 3 集：細節 1-3");
        assert!(syn.unwrap().starts_with("虛構的第 1 季第 3 集簡介"));
        let e = &d.episodes[2];
        assert_eq!((e.bookmark_s, e.runtime_s), (Some(900), Some(2700)));
        assert_eq!(m.details_progress(), progress_line(e.bookmark_s, e.runtime_s));
        assert!(m.details_progress().is_some());
        assert!(m.logs.iter().any(|l| l.contains("play pick season=1 episode=3 id=89203103 resume=true")));
    }

    /// DEF-DSN-EPISODE-ROW (b): the current episode in season 2: the page switches to it and
    /// shows it; back on season 1 it stays.
    #[test]
    fn details_own_current_other_season() {
        let f = fake();
        let cur = crate::catalog::EpisodeRef { id: "89203202".into(), season: Some(2) };
        let src = NoCurrent { f: &f, current: Some(cur) };
        let (mut m, t) = open_no_current(&f, &src, "89203");
        let want = "第 2 季第 2 集：第 2 集：細節 2-2".to_string();
        assert_eq!(m.details.as_ref().unwrap().season, 1);
        assert_eq!(m.details_episode().map(|e| e.0), Some(want.clone()));
        let progress = m.details_progress();
        m.select_season(0, t);
        settle(&mut m, &src, t);
        let d = m.details.as_ref().unwrap();
        assert_eq!((d.season, d.episodes[0].id.as_str()), (0, "89203101"));
        assert_eq!(m.details_episode().map(|e| e.0), Some(want), "the same after a season change");
        assert_eq!(m.details_progress(), progress);
        // A new read of the details and the episodes (after a play) keeps it too.
        m.after_play(t);
        settle(&mut m, &src, t);
        assert_eq!(m.details.as_ref().unwrap().own_current.as_ref().map(|e| e.id.as_str()), Some("89203202"));
    }

    /// DEF-DSN-EPISODE-ROW (c): no current episode (not watched): no episode line, the play
    /// button picks episode 1 as before.
    #[test]
    fn details_own_current_none() {
        let f = fake();
        let src = NoCurrent { f: &f, current: None };
        let (m, _) = open_no_current(&f, &src, "89204");
        let d = m.details.as_ref().unwrap();
        assert_eq!(d.own_current, None);
        assert_eq!(m.details_episode(), None);
        assert_eq!(m.details_progress(), None);
        let p = d.pick.unwrap();
        assert_eq!((p.season, p.index, p.number, p.resume), (0, 0, 1, false));
    }

    /// DEF-EPISODE-ROW-STALE: the episode line shows the play button's episode (`d.pick`), with
    /// the id `id`.
    fn assert_pick_is_own(m: &Model, id: &str) {
        let d = m.details.as_ref().unwrap();
        let (p, e) = (d.pick.unwrap(), d.own_current.as_ref().unwrap());
        assert!(p.auto);
        assert_eq!((Some(p.season_no), Some(p.number)), (e.season, e.number));
        assert_eq!(e.id, id);
        if p.season == d.season {
            assert_eq!(d.episodes[p.index].id, id);
        }
    }

    /// DEF-EPISODE-ROW-STALE (a): the current episode (season 1 episode 2) is watched: the episode
    /// line and the progress line show the next one, the play button's episode.
    #[test]
    fn details_own_current_watched() {
        let f = fake();
        let cur = crate::catalog::EpisodeRef { id: "89203102".into(), season: Some(1) };
        let src = NoCurrent { f: &f, current: Some(cur) };
        let (m, _) = open_no_current(&f, &src, "89203");
        let d = m.details.as_ref().unwrap();
        assert!(watched(&d.episodes[1]));
        let p = d.pick.unwrap();
        assert_eq!((p.season, p.index, p.number, p.resume), (0, 2, 3, true));
        assert_pick_is_own(&m, "89203103");
        assert_eq!(m.details_episode().map(|e| e.0), Some("第 1 季第 3 集：第 3 集：細節 1-3".to_string()));
        let e = &d.episodes[2];
        assert_eq!(m.details_progress(), progress_line(e.bookmark_s, e.runtime_s));
    }

    /// DEF-EPISODE-ROW-STALE (b): the current episode (season 1 episode 3) is watched on the same
    /// page: after a new read of the episodes, the next one and its own bookmark. The details
    /// without a current episode after that: no episode line.
    #[test]
    fn details_own_current_watched_here() {
        let f = fake();
        let cur = crate::catalog::EpisodeRef { id: "89203103".into(), season: Some(1) };
        let src = NoCurrent { f: &f, current: Some(cur) };
        let (mut m, t) = open_no_current(&f, &src, "89203");
        assert_pick_is_own(&m, "89203103");
        // The new read: episode 3 watched, episode 4 started (`episodes_done` then `settle_pick`).
        let d = m.details.as_mut().unwrap();
        d.episodes[2].bookmark_s = Some(2650);
        d.episodes[3].bookmark_s = Some(600);
        m.settle_pick(t);
        let d = m.details.as_ref().unwrap();
        let p = d.pick.unwrap();
        assert_eq!((p.season, p.index, p.number, p.resume), (0, 3, 4, true), "the play button follows");
        assert_pick_is_own(&m, "89203104");
        assert!(m.logs.iter().any(|l| l.contains("play pick season=1 episode=4 id=89203104 resume=true")));
        assert_eq!(d.own_current.as_ref().map(|e| (e.id.as_str(), e.bookmark_s)), Some(("89203104", Some(600))));
        assert_eq!(m.details_episode().map(|e| e.0), Some("第 1 季第 4 集：第 4 集：細節 1-4".to_string()));
        assert_eq!(m.details_progress(), progress_line(Some(600), Some(2700)));
        assert!(m.details_progress().is_some());
        // The details read again without a current episode: none.
        m.details.as_mut().unwrap().data.as_mut().unwrap().current_episode = None;
        m.settle_pick(t);
        assert_eq!(m.details.as_ref().unwrap().own_current, None);
        assert_eq!(m.details_episode(), None);
        assert_eq!(m.details_progress(), None);
    }

    /// DEF-EPISODE-ROW-STALE (c): the current episode is the last one of season 1 and watched:
    /// the page goes to season 2 and the episode line shows its first episode, the play button's.
    #[test]
    fn details_own_current_next_season() {
        let f = fake();
        let cur = crate::catalog::EpisodeRef { id: "89203105".into(), season: Some(1) };
        let src = NoCurrent { f: &f, current: Some(cur) };
        let (mut m, t) = open_no_current(&f, &src, "89203");
        // As opened with episode 5 watched (the fake has no bookmark for it).
        let d = m.details.as_mut().unwrap();
        assert_eq!((d.season, d.own_current.as_ref().map(|e| e.id.as_str())), (0, Some("89203105")));
        d.episodes[4].bookmark_s = Some(2650);
        d.pick = None;
        d.auto_season = true;
        m.settle_pick(t);
        settle(&mut m, &src, t);
        let d = m.details.as_ref().unwrap();
        let p = d.pick.unwrap();
        assert_eq!((d.season, p.season, p.index, p.number, p.resume), (1, 1, 0, 1, false));
        assert_pick_is_own(&m, "89203201");
        let want = "第 2 季第 1 集：第 1 集：細節 2-1".to_string();
        assert_eq!(m.details_episode().map(|e| e.0), Some(want));
        assert_eq!(m.details_progress(), None, "no bookmark yet");
    }

    /// The fake with season 0 (特別篇) after the 2 seasons of the show 89203, as the Apple TV
    /// catalog lists it. The last episode of each season is watched, the others are not started.
    struct Specials<'a>(NoCurrent<'a>);

    impl Source for Specials<'_> {
        fn home(&self, rows: usize, per_row: usize) -> crate::service::Res<crate::catalog::Home> {
            self.0.home(rows, per_row)
        }
        fn row_op(&self, old: &crate::catalog::Row, from: u32, rows: usize, per_row: usize) -> crate::service::Res<crate::catalog::RowOutcome> {
            self.0.row_op(old, from, rows, per_row)
        }
        fn details(&self, id: &str) -> crate::service::Res<Details> {
            let mut d = self.0.details(id)?;
            d.current_episode = self.0.current.clone();
            Ok(d)
        }
        fn seasons(&self, show_id: &str) -> crate::service::Res<Vec<crate::catalog::Season>> {
            let mut all = self.0.seasons(show_id)?;
            all.push(crate::catalog::Season { id: "specials".into(), number: 0, short_name: String::new(), episode_count: 2 });
            Ok(all)
        }
        fn episodes(&self, season_id: &str, from: u32) -> crate::service::Res<crate::catalog::Page<Episode>> {
            let mut page = if season_id == "specials" {
                let items = (1..=2).map(|n| Episode { season: 0, number: n, ..ep(&format!("special{n}"), None) }).collect();
                crate::catalog::Page { items, next: None }
            } else {
                self.0.episodes(season_id, from)?
            };
            assert_eq!(page.next, None);
            for e in &mut page.items {
                e.bookmark_s = None;
            }
            let last = page.items.last_mut().unwrap();
            last.bookmark_s = last.runtime_s;
            Ok(page)
        }
        fn search(&self, term: &str, from: u32) -> crate::service::Res<crate::catalog::Page<TitleRef>> {
            self.0.search(term, from)
        }
        fn continue_watching(&self) -> crate::service::Res<Option<crate::catalog::Row>> {
            self.0.continue_watching()
        }
    }

    /// DEF-SPECIALS-NEXT (REQ-ATV-041 (6)): seasons 1, 2, 0 with season 2 watched. The page, the
    /// play button and the next episode of the player do not go to season 0; a pick in the
    /// season list opens and plays it.
    #[test]
    fn specials_are_not_the_next_season() {
        use crate::player_next::NextPick;
        let f = fake();
        // The service's current episode is the last one of season 2, or there is none (the page
        // then comes to season 2 as the next season of season 1).
        let last = f.seasons("89203").and_then(|s| f.episodes(&s[1].id, 0)).unwrap().items.pop().unwrap();
        for current in [Some(crate::catalog::EpisodeRef { id: last.id.clone(), season: Some(2) }), None] {
            let src = Specials(NoCurrent { f: &f, current });
            let (mut m, t) = ready(&src, ServiceId::Disney);
            m.open_details(ServiceId::Disney, test_title(&f, "89203"), t);
            settle(&mut m, &src, t);
            let d = m.details.as_ref().unwrap();
            assert_eq!(d.seasons.iter().map(|s| s.number).collect::<Vec<_>>(), [1, 2, 0]);
            // The page stays on season 2, the play button plays its last episode again.
            let end = d.episodes.len() - 1;
            assert_eq!((d.season, d.episodes[end].id.as_str()), (1, last.id.as_str()));
            assert_eq!(d.pick.map(|p| (p.season, p.index, p.resume)), Some((1, end, false)));
            // The player: no next season, so no countdown.
            let req = |m: &Model, i: usize| {
                let d = m.details.as_ref().unwrap();
                crate::browse::PlayReq { id: TitleKey::new(d.key.service, &d.episodes[i].id), title: d.key.clone(), trailer: false }
            };
            let e = m.play_episodes(&req(&m, end), 0).unwrap();
            assert_eq!((e.next_season.clone(), e.next()), (None, None));
            m.play_next(NextPick::NextSeason, 0, t);
            assert_eq!((m.details.as_ref().unwrap().season, m.play_first), (1, None));
            // Season 0 picked by hand: it opens and plays; nothing comes after it.
            m.select_season(2, t);
            settle(&mut m, &src, t);
            assert_eq!(m.details.as_ref().unwrap().season, 2);
            m.request_play(Some(0), t);
            assert_eq!(m.play.take().map(|r| r.id.id), Some("special1".to_string()));
            assert_eq!(m.play_episodes(&req(&m, 0), 0).unwrap().next(), Some(NextPick::Episode(1)));
            let e = m.play_episodes(&req(&m, 1), 0).unwrap();
            assert_eq!((e.next_season.clone(), e.next()), (None, None));
            // Also when the service lists season 0 first.
            let d = m.details.as_mut().unwrap();
            d.seasons.rotate_right(1);
            d.season = 0;
            assert_eq!(next_season(d), None);
            d.season = 1;
            assert_eq!(next_season(d), Some(2));
        }
    }

    /// DEF-EPISODE-ROW-STALE N1: back from a play only the details are read again; their current
    /// episode moves from season 1 episode 3 to episode 4. With the episodes as loaded (no new
    /// request), the play button and the episode line are episode 4.
    #[test]
    fn details_own_current_after_play() {
        let f = fake();
        let cur = |id: &str| crate::catalog::EpisodeRef { id: id.into(), season: Some(1) };
        let src = NoCurrent { f: &f, current: Some(cur("89203103")) };
        let (mut m, t) = open_no_current(&f, &src, "89203");
        assert_pick_is_own(&m, "89203103");
        m.after_play(t);
        assert!(m.out.iter().all(|(j, _)| matches!(j, crate::browse::Job::Details(_))), "only the details: {:?}", m.out);
        let src = NoCurrent { f: &f, current: Some(cur("89203104")) };
        settle(&mut m, &src, t);
        let d = m.details.as_ref().unwrap();
        let p = d.pick.unwrap();
        assert_eq!((p.season, p.index, p.number, p.resume), (0, 3, 4, false));
        assert_pick_is_own(&m, "89203104");
        assert_eq!(m.details_episode().map(|e| e.0), Some("第 1 季第 4 集：第 4 集：細節 1-4".to_string()));
        assert_eq!(m.details_progress(), None, "episode 4 has no bookmark in the loaded episodes");
        assert!(m.logs.iter().any(|l| l.contains("play pick season=1 episode=4 id=89203104 resume=false")));
    }

    /// REQ-UX-078, 012: the info lines and the right column; no data, no part (no space).
    #[test]
    fn info_and_right_lines() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        let lines = |m: &Model| {
            let d = m.details.as_ref().unwrap();
            (info_lines(d.data.as_ref().unwrap()), right_lines(d))
        };
        let text = |s: &str| Fact::Text(s.into());
        let badge = |s: &str| Fact::Badge(s.into());
        open(&mut m, &f, "89202", t);
        let (info, right) = lines(&m);
        assert_eq!(info, [vec![text("2026"), text("1 小時 30 分鐘"), badge("高畫質")], vec![badge("保護級"), text("虛構的分級原因")]]);
        assert_eq!(right, vec![("演員", "演員甲, 演員乙, 演員丙".to_string()), ("類型", "測試類型一, 測試類型二".to_string()), ("電影性質", "測試性質".to_string())]);
        m.back(t);
        open(&mut m, &f, "89205", t);
        let (info, right) = lines(&m);
        assert_eq!(info, [vec![text("2026"), text("迷你影集"), badge("高畫質")], vec![badge("普遍級"), text("虛構的分級原因")]]);
        assert_eq!(right.iter().map(|r| r.0).collect::<Vec<_>>(), ["演員", "類型", "節目性質"]);
        m.back(t);
        // No kind text, quality, reason or right column data: only the year and the rating.
        open(&mut m, &f, "89203", t);
        let (info, right) = lines(&m);
        assert_eq!(info, [vec![text("2026")], vec![badge("普遍級")]]);
        assert!(right.is_empty());
        assert_eq!(m.details_episode(), None, "no current episode: the title's synopsis");
        // Nothing at all: no line.
        let x = Details { year: None, maturity: None, runtime_s: None, ..m.details.as_ref().unwrap().data.clone().unwrap() };
        assert_eq!(info_lines(&x), [vec![], vec![]]);
    }

    /// UX-DETAIL-DSN (REQ-UX-092, 095): the Disney+ right column is one line for each of the
    /// first 2 credit groups, then the genres; 更多 only after a group with more than 3 names; no
    /// credits and no genres: no right column. No 我的清單.
    #[test]
    fn disney_credit_groups() {
        let f = no_delay(FakeSource::load_disney(&fixtures()).unwrap().unwrap());
        let (mut m, t) = ready(&f, ServiceId::Disney);
        // Movie `n` of the Disney+ fake, from its home rows.
        let open_on = |m: &mut Model, f: &FakeSource, n: u32, t: Instant| {
            let id = format!("entity-00000000-0000-4000-8000-{n:012}");
            let item = m.home.rows.iter().flat_map(|r| &r.row.items).find(|x| x.id == id).unwrap().clone();
            m.open_details(ServiceId::Disney, item, t);
            settle(m, f, t);
        };
        let lines = |m: &Model| right_column(m.details.as_ref().unwrap()).into_iter().map(|l| (l.head, l.names.len(), l.more)).collect::<Vec<_>>();
        let line = |head: &str, n: usize, more: bool| (head.to_string(), n, more);
        open_on(&mut m, &f, 1, t);
        assert_eq!(lines(&m), [line("主演：", 3, true), line("導演：", 1, false), line("類型：", 2, false)]);
        let d = m.details.as_ref().unwrap();
        assert!(cast_more(d) && page_links(d).is_empty(), "the names are not links");
        let key = d.key.clone();
        assert!(m.list_button(&key).is_none());
        // A third group: still 2 lines in the right column.
        let x = m.details.as_mut().unwrap().data.as_mut().unwrap();
        x.extra.credit_groups.push(crate::catalog::CreditGroup { heading: "製作：".into(), names: vec!["甲".into()] });
        assert_eq!(lines(&m).len(), 3);
        assert_eq!(credit_groups(m.details.as_ref().unwrap()).len(), 3);
        m.back(t);
        open_on(&mut m, &f, 2, t);
        assert_eq!(lines(&m), [line("主演：", 2, false)]);
        assert!(!cast_more(m.details.as_ref().unwrap()));
        m.back(t);
        open_on(&mut m, &f, 4, t);
        assert!(lines(&m).is_empty());
        assert_eq!(m.details.as_ref().unwrap().data.as_ref().unwrap().year, None);
    }

    /// UX-DETAIL-DSN (REQ-UX-094): on Disney+, 類似影片 is above the trailer section.
    #[test]
    fn disney_similar_above_trailers() {
        let f = no_delay(FakeSource::load_disney(&fixtures()).unwrap().unwrap());
        let (mut m, t) = ready(&f, ServiceId::Disney);
        let id = "entity-00000000-0000-4000-8000-000000000003";
        let item = m.home.rows.iter().flat_map(|r| &r.row.items).find(|x| x.id == id).unwrap().clone();
        m.open_details(ServiceId::Disney, item, t);
        settle(&mut m, &f, t);
        let ctx = egui::Context::default();
        frame(&ctx, &mut m, Vec::new(), t);
        let texts = frame(&ctx, &mut m, Vec::new(), t);
        let y = |s: &str| texts.iter().find(|(x, _)| x == s).map(|(_, r)| r.top()).unwrap_or_else(|| panic!("no {s}"));
        assert!(y("類似影片") < y("預告及更多資訊"));
    }

    /// REQ-UX-079: the row order, a button the service lacks leaves no space, the focus order.
    #[test]
    fn button_row() {
        use RowButton::*;
        assert_eq!(row_buttons(false, true, true), vec![Play, MyList, Rate]);
        assert_eq!(row_buttons(false, false, true), vec![Play, Rate]);
        assert_eq!(row_buttons(false, true, false), vec![Play, MyList]);
        assert_eq!(row_buttons(false, false, false), vec![Play]);
        let all = row_rects(100.0, 50.0, 124.0, &[Play, MyList, Rate]);
        assert_eq!(all[0], Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(124.0, BUTTON_H)));
        assert_eq!((all[1].left(), all[1].width(), all[1].center().y), (124.0 + 100.0 + BUTTON_GAP, ROUND, all[0].center().y));
        assert_eq!(all[2].left(), all[1].right() + BUTTON_GAP);
        // No my list: 評分 moves left into its place.
        let no_list = row_rects(100.0, 50.0, 124.0, &[Play, Rate]);
        assert_eq!(no_list[1], all[1]);
        let row = [Play, MyList, Rate];
        assert_eq!((row_step(&row, Play, true), row_step(&row, MyList, true), row_step(&row, Rate, true)), (MyList, Rate, Rate));
        assert_eq!((row_step(&row, Rate, false), row_step(&row, MyList, false), row_step(&row, Play, false)), (MyList, Play, Play));
        assert_eq!(row_step(&[Play], Play, true), Play);
    }

    /// REQ-UX-079 (4): `→` from play goes to 我的清單 on a movie and a show of one season; on a
    /// show of 2 seasons it switches the season (REQ-BRW-021), and from 我的清單 `←` goes back.
    #[test]
    fn button_row_keys() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        m.lists.supported.insert(ServiceId::Netflix);
        for id in ["89202", "89204"] {
            open(&mut m, &f, id, t);
            m.move_focus(Dir::Right, t);
            assert!(m.details.as_ref().unwrap().list_focus, "{id}");
            m.move_focus(Dir::Right, t);
            assert!(m.details.as_ref().unwrap().list_focus, "the end stays");
            m.move_focus(Dir::Left, t);
            assert!(!m.details.as_ref().unwrap().list_focus);
            m.back(t);
        }
        assert!(m.logs.iter().any(|l| l.ends_with("details focus=mylist")));
        open(&mut m, &f, "89203", t);
        m.move_focus(Dir::Right, t);
        settle(&mut m, &f, t);
        let d = m.details.as_ref().unwrap();
        assert_eq!((d.season, d.list_focus), (1, false), "2 seasons: → switches the season");
        m.details_tab(t);
        m.move_focus(Dir::Left, t);
        let d = m.details.as_ref().unwrap();
        assert_eq!((d.season, d.list_focus), (1, false), "from 我的清單: ← to play");
        // No my list: the focus stays on play.
        m.lists.supported.clear();
        m.back(t);
        open(&mut m, &f, "89202", t);
        m.move_focus(Dir::Right, t);
        assert!(!m.details.as_ref().unwrap().list_focus);
    }

    /// DEF-PLAY-DIRECT-EDGES N2: the close button and 我的清單 are on the picture at the top (it plays,
    /// UX-CLICK-PLAY). A click on them does what the button does, and nothing plays.
    #[test]
    fn buttons_on_picture_do_not_play() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        m.lists.supported.insert(ServiceId::Netflix);
        let queue: Vec<String> = m.home.rows.iter().filter(|r| r.row.context == crate::browse::LIST_CONTEXT).flat_map(|r| r.row.items.iter().map(|t| t.id.clone())).collect();
        let item = m.home.rows.iter().flat_map(|r| &r.row.items).find(|t| t.kind == Kind::Movie && !queue.contains(&t.id)).unwrap().clone();
        m.open_details(ServiceId::Netflix, item.clone(), t);
        settle(&mut m, &f, t);
        assert!(button(m.details.as_ref().unwrap()).1, "the picture takes clicks");
        let ctx = egui::Context::default();
        let (_, _, line) = frame_at(&ctx, &mut m, Vec2::new(1280.0, 720.0), t);
        let header = layout_rect(field(&line, "hero="));
        let (list, close) = (list_at(&ctx, &mut m, t), close_at(&ctx, &mut m, t));
        assert!(header.contains(list) && header.contains(close), "both on the picture: {list:?} {close:?}");
        // 我的清單: one list request, the page stays.
        click(&ctx, &mut m, list, t);
        assert!(matches!(m.out.as_slice(), [(crate::browse::Job::List { add: true, .. }, _)]), "{:?}", m.out);
        assert_eq!((m.page(), m.play.as_ref()), (PageKind::Details, None));
        settle(&mut m, &f, t);
        // The close button: back on the home page.
        let close = close_at(&ctx, &mut m, t);
        click(&ctx, &mut m, close, t);
        assert_eq!((m.page(), m.play.as_ref()), (PageKind::Home, None));
        assert!(!m.logs.iter().any(|l| l.contains("play request") || l.contains("details picture")), "{:?}", m.logs);
    }

    /// The test title `id` of `titles-ux-remind.json`, found by search.
    fn remind_title(f: &FakeSource, id: &str) -> TitleRef {
        f.search("提醒測試", 0).unwrap().items.into_iter().find(|t| t.id == id).unwrap()
    }

    fn remind_page(f: &FakeSource, id: &str, t: Instant) -> Model {
        let (mut m, _) = ready(f, ServiceId::Netflix);
        m.lists.supported.insert(ServiceId::Netflix);
        m.reminders.supported.insert(ServiceId::Netflix);
        m.open_details(ServiceId::Netflix, remind_title(f, id), t);
        settle(&mut m, f, t);
        m
    }

    fn row_names(line: &str) -> Vec<String> {
        field(line, "buttons=").split(';').map(|p| p.split(':').next().unwrap_or("").to_string()).collect()
    }

    fn logged_all(m: &Model, needle: &str) -> usize {
        m.logs.iter().filter(|l| l.contains(needle)).count()
    }

    /// REQ-UX-082 (1): a title not out yet has the bell between play and 我的清單; a title that is
    /// out has none (also no value of `isPlayable`, and a service without reminders).
    #[test]
    fn remind_bell_only_when_not_out() {
        let f = fake();
        let t = Instant::now();
        let ctx = egui::Context::default();
        let mut m = remind_page(&f, "89971", t);
        let (_, _, line) = frame_at(&ctx, &mut m, Vec2::new(1280.0, 720.0), t);
        assert_eq!(row_names(&line), ["play", "remind", "mylist"], "{line}");
        assert_eq!(m.remind_button(&m.details.as_ref().unwrap().key.clone()), Some(RemindButton { on: false, busy: false }));
        let mut m = remind_page(&f, "89973", t);
        let (_, _, line) = frame_at(&ctx, &mut m, Vec2::new(1280.0, 720.0), t);
        assert_eq!(row_names(&line), ["play", "mylist"], "out: no bell {line}");
        // No `isPlayable` (the title of another fixture): out, no bell.
        let (mut m, _) = ready(&f, ServiceId::Netflix);
        m.reminders.supported.insert(ServiceId::Netflix);
        let item = m.home.rows.iter().flat_map(|r| &r.row.items).find(|x| x.kind == Kind::Movie).unwrap().clone();
        m.open_details(ServiceId::Netflix, item, t);
        settle(&mut m, &f, t);
        assert!(m.remind_button(&m.details.as_ref().unwrap().key.clone()).is_none());
        // A service without reminders (REQ-UX-082 (4)): no bell on a title not out yet.
        let mut m = remind_page(&f, "89971", t);
        m.reminders.supported.clear();
        let (_, _, line) = frame_at(&ctx, &mut m, Vec2::new(1280.0, 720.0), t);
        assert_eq!(row_names(&line), ["play", "mylist"], "{line}");
        assert!(!FakeSource::load_disney(&fixtures()).unwrap().unwrap().remind_supported());
    }

    /// REQ-UX-082 (2): a press sets the reminder (text 已設定提醒), a second press takes it off; one
    /// request each, none while one is in flight; the log has no id and no title.
    #[test]
    fn remind_press_toggles() {
        let f = fake();
        let t = Instant::now();
        let mut m = remind_page(&f, "89971", t);
        let key = m.details.as_ref().unwrap().key.clone();
        assert_eq!(m.remind_button(&key).unwrap().label(), crate::browse_remind::REMIND_ADD);
        m.details_remind_press(t);
        m.details_remind_press(t);
        assert!(matches!(m.out.as_slice(), [(crate::browse::Job::Remind { add: true, .. }, _)]), "{:?}", m.out);
        assert!(m.remind_button(&key).unwrap().busy);
        settle(&mut m, &f, t);
        assert_eq!(m.remind_button(&key), Some(RemindButton { on: true, busy: false }));
        assert_eq!(m.remind_button(&key).unwrap().label(), crate::browse_remind::REMIND_ON);
        m.details_remind_press(t);
        assert!(matches!(m.out.as_slice(), [(crate::browse::Job::Remind { add: false, .. }, _)]), "{:?}", m.out);
        settle(&mut m, &f, t);
        assert_eq!(m.remind_button(&key).unwrap().label(), crate::browse_remind::REMIND_ADD);
        assert_eq!((logged_all(&m, "remind send add=true"), logged_all(&m, "remind done add=true on=true"), logged_all(&m, "remind send add=false")), (1, 1, 1));
        assert!(!m.logs.iter().any(|l| l.contains("remind") && (l.contains("89971") || l.contains("提醒測試"))), "{:?}", m.logs);
        // The details read again (the fake keeps the state): the same state.
        m.details_remind_press(t);
        settle(&mut m, &f, t);
        assert_eq!(f.details("89971").unwrap().extra.in_remind_list, Some(true));
        // A title already set: the first state is set.
        let m = remind_page(&f, "89972", t);
        assert_eq!(m.remind_button(&m.details.as_ref().unwrap().key.clone()).unwrap().label(), crate::browse_remind::REMIND_ON);
    }

    /// REQ-UX-082 (3): a failed request leaves the state, shows one line, logs one line without id.
    #[test]
    fn remind_failure_restores() {
        let mut f = fake();
        f.fail.push(crate::browse::FakeFail { op: "remind".into(), from: Duration::ZERO, to: Duration::from_secs(3600) });
        let t = Instant::now();
        let mut m = remind_page(&f, "89971", t);
        let key = m.details.as_ref().unwrap().key.clone();
        m.details_remind_press(t);
        settle(&mut m, &f, t);
        assert_eq!(m.remind_button(&key), Some(RemindButton { on: false, busy: false }));
        assert_eq!(logged_all(&m, "error remind add=true"), 1, "{:?}", m.logs);
        assert!(m.notice.as_ref().is_some_and(|(s, _)| s.starts_with("提醒沒有更新")));
        assert!(!m.logs.iter().any(|l| l.contains("remind") && (l.contains("89971") || l.contains("提醒測試"))), "{:?}", m.logs);
        // The next press is taken (not busy).
        m.details_remind_press(t);
        assert_eq!(m.out.len(), 1);
    }

    /// REQ-UX-082 (5): `Tab` goes play, the bell, 我的清單; `←` `→` move on the row; `Enter` on the
    /// bell presses it, as a click does.
    #[test]
    fn remind_bell_keys_and_click() {
        let f = fake();
        let t = Instant::now();
        let mut m = remind_page(&f, "89971", t);
        m.details_tab_next(t);
        assert!(m.details.as_ref().unwrap().remind_focus && !m.details.as_ref().unwrap().list_focus);
        assert!(logged_all(&m, "details focus=remind") == 1);
        m.details_tab_next(t);
        assert!(!m.details.as_ref().unwrap().remind_focus && m.details.as_ref().unwrap().list_focus);
        m.move_focus(Dir::Left, t);
        assert!(m.details.as_ref().unwrap().remind_focus, "← from 我的清單 to the bell");
        m.move_focus(Dir::Left, t);
        assert!(!m.details.as_ref().unwrap().remind_focus, "← to play");
        m.move_focus(Dir::Right, t);
        assert!(m.details.as_ref().unwrap().remind_focus);
        m.enter(t);
        assert!(matches!(m.out.as_slice(), [(crate::browse::Job::Remind { add: true, .. }, _)]), "{:?}", m.out);
        settle(&mut m, &f, t);
        assert_eq!(m.page(), PageKind::Details);
        assert!(m.play.is_none());
        // A click on the bell: the same request.
        let ctx = egui::Context::default();
        let (_, _, line) = frame_at(&ctx, &mut m, Vec2::new(1280.0, 720.0), t);
        let bell = layout_rect(field(&line, "buttons=").split(';').find(|p| p.starts_with("remind:")).unwrap().trim_start_matches("remind:"));
        click(&ctx, &mut m, bell.center(), t);
        assert!(matches!(m.out.as_slice(), [(crate::browse::Job::Remind { add: false, .. }, _)]), "{:?}", m.out);
        assert!(m.play.is_none());
    }

    fn noep() -> FakeSource {
        no_delay(FakeSource::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse-noep")).unwrap())
    }

    /// DEF-PLAY-DIRECT-EDGES N1: a direct play (card 播放 or the picture, billboard 播放) of a
    /// show with nothing to play (a season with no episode, or no season): as a failed load,
    /// the details page with the reason, no play request.
    #[test]
    fn direct_play_no_episode() {
        let f = noep();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        let items = m.home.rows[0].row.items.clone();
        let ctx = egui::Context::default();
        for (i, how) in [(0, "card"), (1, "card"), (0, "billboard")] {
            let item = &items[i];
            match how {
                "card" => m.card_press(ServiceId::Netflix, item.clone(), crate::browse_home::CardHit::Play, t),
                _ => m.billboard_press(crate::browse_home::BbButton::Play, t),
            }
            assert!(m.direct_wait(), "{how} {}", item.id);
            settle(&mut m, &f, t);
            assert_eq!((m.page(), m.home.head.play_pending.as_ref(), m.play.as_ref(), m.direct_wait()), (PageKind::Details, None, None, false), "{how} {}", item.id);
            let d = m.details.as_ref().unwrap();
            assert!(!d.direct && no_episodes(d) && d.key.id == item.id);
            assert!(m.logs.iter().any(|l| l.ends_with(&format!("{how} play dropped id={}: no episode to play", item.id))), "{:?}", m.logs);
            assert!(m.logs.iter().any(|l| l.ends_with(&format!("page=details open id={} (direct play failed)", item.id))));
            let texts = frame(&ctx, &mut m, Vec::new(), t);
            assert!(texts.iter().any(|(s, _)| s == NO_EPISODES), "the reason on the page: {texts:?}");
            m.back(t);
            assert_eq!(m.page(), PageKind::Home);
        }
        assert!(!m.logs.iter().any(|l| l.contains("play request")), "{:?}", m.logs);
        // The movie of the same fake plays.
        m.card_press(ServiceId::Netflix, items[2].clone(), crate::browse_home::CardHit::Play, t);
        settle(&mut m, &f, t);
        assert_eq!((m.page(), m.play.take().map(|p| p.id.id)), (PageKind::Home, Some(items[2].id.clone())));
    }

    /// N1: the details page of a show with nothing to play, opened as usual: the same reason;
    /// the play button does not play.
    #[test]
    fn no_episodes_on_page() {
        let f = noep();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        let ctx = egui::Context::default();
        for i in 0..2 {
            let item = m.home.rows[0].row.items[i].clone();
            m.open_details(ServiceId::Netflix, item, t);
            settle(&mut m, &f, t);
            assert!(no_episodes(m.details.as_ref().unwrap()));
            assert_eq!(button(m.details.as_ref().unwrap()), ("播放".to_string(), false));
            assert!(frame(&ctx, &mut m, Vec::new(), t).iter().any(|(s, _)| s == NO_EPISODES));
            m.play_button(t);
            assert_eq!(m.play, None);
            m.back(t);
        }
        // A show with episodes is not "no episodes", nor a loading one.
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        m.open_details(ServiceId::Netflix, test_title(&f, "89203"), t);
        assert!(!no_episodes(m.details.as_ref().unwrap()), "loading");
        settle(&mut m, &f, t);
        assert!(!no_episodes(m.details.as_ref().unwrap()));
    }

    // UX-DETAIL-COLLECTION (REQ-UX-080, 081): `titles-ux-collection.json`.

    fn coll_title(f: &FakeSource, id: &str) -> TitleRef {
        f.search("選集", 0).unwrap().items.into_iter().find(|t| t.id == id).unwrap()
    }

    fn coll_open(f: &FakeSource, id: &str) -> (Model, Instant) {
        let (mut m, t) = ready(f, ServiceId::Netflix);
        m.open_details(ServiceId::Netflix, coll_title(f, id), t);
        settle(&mut m, f, t);
        (m, t)
    }

    /// REQ-UX-081 (1), (3): 7 cards of a movie's series in the fake's order, shows with their kind
    /// text and movies with their length; a show with series data and a movie in no series: none.
    #[test]
    fn collection_cards() {
        let f = fake();
        let (m, _) = coll_open(&f, "89801");
        let c = collection(m.details.as_ref().unwrap()).unwrap();
        assert_eq!(c.name, "選集測試系列");
        let ids: Vec<&str> = c.cards.iter().map(|s| s.item.id.as_str()).collect();
        assert_eq!(ids, ["89811", "89812", "89813", "89814", "89815", "89816", "89817"]);
        let corners: Vec<String> = c.cards.iter().map(|s| crate::browse_similar::corner_text(s).unwrap()).collect();
        assert_eq!(corners, ["共 26 集", "1 小時 27 分鐘", "1 小時 9 分鐘", "2 季", "1 小時 48 分鐘", "共 12 集", "2 小時 35 分鐘"]);
        assert!(m.logs.iter().any(|l| l.contains("page=details collection ready count=7")));
        let (m, _) = coll_open(&f, "89803");
        assert!(collection(m.details.as_ref().unwrap()).is_none(), "a show: no section");
        let (m, _) = coll_open(&f, "89802");
        assert!(collection(m.details.as_ref().unwrap()).is_none());
        assert!(!m.logs.iter().any(|l| l.contains("collection ready")));
    }

    /// `settle`, returning the jobs run.
    fn settle_ran(m: &mut Model, src: &dyn Source, now: Instant) -> Vec<crate::browse::Job> {
        let mut ran = Vec::new();
        while !m.out.is_empty() {
            for (job, pgen) in std::mem::take(&mut m.out) {
                let reply = run_job(src, &job);
                ran.push(job.clone());
                m.apply(Done { job, pgen, reply }, now);
            }
        }
        ran
    }

    /// The `detail_more` jobs of `ran` (one is the `DetailModal` and its follow-up requests).
    fn more_jobs(ran: &[crate::browse::Job]) -> usize {
        ran.iter().filter(|j| matches!(j, crate::browse::Job::Similars(_))).count()
    }

    /// REQ-UX-081 (6), issue #422 AC 2, 3: the series cards come with the one `detail_more` of the
    /// page; a show with series data and a movie in no series get no title group answer.
    #[test]
    fn collection_one_request() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        m.open_details(ServiceId::Netflix, coll_title(&f, "89801"), t);
        let ran = settle_ran(&mut m, &f, t);
        assert_eq!(more_jobs(&ran), 1);
        let d = m.details.as_ref().unwrap();
        let g = d.modal.as_ref().and_then(|x| x.title_group.as_ref()).unwrap();
        assert_eq!(g.ids, ["89811", "89812", "89813", "89814", "89815", "89816", "89817"]);
        for id in ["89803", "89802"] {
            let (m, _) = coll_open(&f, id);
            assert!(m.details.as_ref().unwrap().modal.as_ref().and_then(|x| x.collection.as_ref()).is_none(), "{id}: not sent");
        }
    }

    /// REQ-UX-081 (5), issue #422 AC 1: the title group request fails: the page opens, no 選集
    /// section, the other sections stay, one log line without a title.
    #[test]
    fn collection_failure_no_section() {
        let mut f = fake();
        f.fail = vec![crate::browse::FakeFail { op: "titlegroup".into(), from: std::time::Duration::ZERO, to: std::time::Duration::from_secs(600) }];
        let (m, _) = coll_open(&f, "89801");
        let d = m.details.as_ref().unwrap();
        assert_eq!(d.load, Load::Ready);
        assert!(collection(d).is_none());
        assert_eq!(d.similar.cards().len(), 3, "類似影片 stays");
        let errs: Vec<&String> = m.logs.iter().filter(|l| l.contains("error")).collect();
        assert_eq!(errs.len(), 1, "{:?}", m.logs);
        assert!(errs[0].contains("page=details collection"), "{errs:?}");
        assert!(!m.logs.iter().any(|l| l.contains("選集測試")), "no title in the log");
    }

    /// Issue #422 AC 3 (review B1 of PR #421): the details are read again after a play; the
    /// series stays and no second request goes out.
    #[test]
    fn collection_kept_after_play() {
        let f = fake();
        let (mut m, t) = coll_open(&f, "89801");
        m.after_play(t);
        let ran = settle_ran(&mut m, &f, t);
        assert!(ran.iter().any(|j| matches!(j, crate::browse::Job::Details(_))), "{ran:?}");
        assert_eq!(more_jobs(&ran), 0);
        assert_eq!(collection(m.details.as_ref().unwrap()).unwrap().cards.len(), 7);
        // A card play and back: the same.
        m.collection_play(1, t);
        settle(&mut m, &f, t);
        m.after_play(t);
        let ran = settle_ran(&mut m, &f, t);
        assert_eq!(more_jobs(&ran), 0);
        assert_eq!(collection(m.details.as_ref().unwrap()).unwrap().cards.len(), 7);
    }

    /// DEF-DETAIL-RIGHTCOL-NF (fix AC 3, 4): a page whose details have no right column data
    /// (Netflix) shows the cast (first 3, then 更多), genres and traits of its `DetailModal`; after
    /// a play the details are read again, the right column stays and no `DetailModal` is sent.
    #[test]
    fn right_lines_from_detail_modal() {
        use crate::browse::{Job, Reply};
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        m.open_details(ServiceId::Netflix, test_title(&f, "89203"), t);
        let names = |p: &str, n: usize| (1..=n).map(|i| format!("{p}{i}")).collect::<Vec<_>>();
        let mut sent = 0;
        while !m.out.is_empty() {
            for (job, pgen) in std::mem::take(&mut m.out) {
                let mut reply = run_job(&f, &job);
                if let Reply::Similars(Ok(x)) = &mut reply {
                    sent += 1;
                    let md = x.modal.get_or_insert_with(Default::default);
                    (md.cast, md.genres, md.traits) = (names("演員", 13), names("類型", 3), names("性質", 1));
                }
                m.apply(Done { job, pgen, reply }, t);
            }
        }
        assert_eq!(sent, 1);
        let d = m.details.as_ref().unwrap();
        let x = d.data.as_ref().unwrap();
        assert!(x.extra.cast.is_empty() && x.extra.genres.is_empty() && x.extra.traits.is_empty(), "nothing in the details");
        let traits = if x.kind == Kind::Show { "節目性質" } else { "電影性質" };
        let want = vec![("演員", "演員1, 演員2, 演員3".to_string()), ("類型", "類型1, 類型2, 類型3".to_string()), (traits, "性質1".to_string())];
        assert_eq!(right_lines(d), want);
        assert!(cast_more(d));
        assert_eq!(right_lists(d)[0].len(), 13, "the 關於 section has the whole cast");
        m.after_play(t);
        let ran = settle_ran(&mut m, &f, t);
        assert!(ran.iter().any(|j| matches!(j, Job::Details(_))), "the details are read again");
        assert_eq!(more_jobs(&ran), 0, "no DetailModal again");
        let d = m.details.as_ref().unwrap();
        assert_eq!(right_lines(d), want);
        assert!(cast_more(d));
    }

    /// REQ-UX-080 (1), (3): the right column lists the first 3 of the cast, then 更多 when there
    /// are more.
    #[test]
    fn cast_three_and_more() {
        let f = fake();
        let (m, _) = coll_open(&f, "89801");
        let d = m.details.as_ref().unwrap();
        assert_eq!(d.data.as_ref().unwrap().extra.cast.len(), 13);
        assert_eq!(right_lines(d)[0], ("演員", "林測試, 陳範例, 王假名".to_string()));
        assert!(cast_more(d));
        let (m, _) = coll_open(&f, "89802");
        let d = m.details.as_ref().unwrap();
        assert_eq!(right_lines(d)[0], ("演員", "林測試, 陳範例, 王假名".to_string()));
        assert!(!cast_more(d));
    }

    /// REQ-UX-080 (2), (4): 更多 scrolls to the 關於 section, at most to the end; no request.
    #[test]
    fn more_scrolls_to_about() {
        let f = fake();
        let (mut m, t) = coll_open(&f, "89801");
        let d = m.details.as_mut().unwrap();
        d.fit = PageFit { head: 450.0, view: 708.0, tail: 3000.0, trailer: None, more: Some((300.0, 320.0)), about: Some(2400.0), ..PageFit::default() };
        m.more_press(t);
        assert!(m.out.is_empty(), "no request: {:?}", m.out);
        let d = m.details.as_ref().unwrap();
        assert_eq!((d.ep_top, d.more_focus), (17, true), "2400 / 136 = 17.6: the top in view");
        let off = d.fit.off(d.ep_top as f32, 0);
        assert!(off <= 2400.0 && 2400.0 - off < EP_H);
        assert!(m.logs.iter().any(|l| l.contains("details more id=89801 top=17")));
        // The section near the end: at most the last position, the section wholly in view.
        let d = m.details.as_mut().unwrap();
        d.fit.about = Some(3200.0);
        let about_h = 64.0;
        d.fit.tail = 3200.0 + about_h + PAGE_BOTTOM - d.fit.head;
        m.more_press(t);
        let d = m.details.as_ref().unwrap();
        assert!(d.ep_top <= d.fit.max_line(0), "{} > {}", d.ep_top, d.fit.max_line(0));
        assert_eq!(d.ep_top, d.fit.max_line(0));
        let off = d.fit.off(d.ep_top as f32, 0);
        assert!(3200.0 >= off && 3200.0 + about_h <= off + d.fit.view, "關於 wholly in view: off {off}");
        assert_eq!(d.fit.content(0), 3200.0 + about_h + PAGE_BOTTOM, "no room added");
        // 3 cast: no 更多, nothing happens.
        let (mut m, t) = coll_open(&f, "89802");
        m.details.as_mut().unwrap().fit.about = Some(2400.0);
        m.more_press(t);
        assert_eq!((m.details.as_ref().unwrap().ep_top, m.details.as_ref().unwrap().more_focus), (0, false));
    }

    /// Design 2.2: `Tab` goes play, 我的清單, 更多, play; `Enter` on 更多 presses it. REQ-UX-085 (1)
    /// (UX-DETAIL-KEYNAV): the 選集 and 類似影片 cards of the page come before play.
    #[test]
    fn tab_to_more_and_enter() {
        let f = fake();
        let (mut m, t) = coll_open(&f, "89801");
        let has_list = m.list_button(&m.details.as_ref().unwrap().key.clone()).is_some();
        let mut seen = Vec::new();
        for _ in 0..if has_list { 5 } else { 4 } {
            m.details_tab_next(t);
            let d = m.details.as_ref().unwrap();
            seen.push(if d.more_focus { "more" } else if d.list_focus { "mylist" } else if let Some((c, _)) = d.card_focus { c.name() } else { "play" });
        }
        let want: &[&str] = if has_list { &["mylist", "more", "collection", "similar", "play"] } else { &["more", "collection", "similar", "play"] };
        assert_eq!(seen, want);
        m.details_tab_next(t);
        if has_list {
            m.details_tab_next(t);
        }
        assert!(m.details.as_ref().unwrap().more_focus);
        m.details.as_mut().unwrap().fit.about = Some(2400.0);
        m.details.as_mut().unwrap().fit.tail = 3000.0;
        m.enter(t);
        assert!(m.play.is_none(), "Enter on 更多 does not play");
        assert!(m.logs.iter().any(|l| l.contains("details more id=89801")));
        // A movie with 3 cast: no 更多 on the way.
        let (mut m, t) = coll_open(&f, "89802");
        for _ in 0..3 {
            m.details_tab_next(t);
            assert!(!m.details.as_ref().unwrap().more_focus);
        }
    }

    /// REQ-UX-081 (4): a card plays its title at once (no details page); the play ends back on
    /// the movie's page.
    #[test]
    fn collection_card_plays_and_back() {
        let f = fake();
        let (mut m, t) = coll_open(&f, "89801");
        m.details.as_mut().unwrap().ep_top = 2;
        let stack = m.stack.len();
        m.collection_play(1, t);
        assert!(m.direct_wait(), "the loading screen");
        settle(&mut m, &f, t);
        let p = m.play.as_ref().expect("a play request");
        assert_eq!(p.id.id, "89812");
        assert_eq!(m.stack.len(), stack, "no details page opened");
        assert!(m.logs.iter().any(|l| l.contains("page=details collection play index=1 id=89812")));
        assert!(!m.logs.iter().any(|l| l.contains("page=details open id=89812")));
        m.after_play(t);
        settle(&mut m, &f, t);
        let d = m.details.as_ref().unwrap();
        assert_eq!((m.page(), d.key.id.as_str(), d.ep_top, d.direct, m.details_prev.len()), (PageKind::Details, "89801", 2, false, 0));
        assert!(m.logs.iter().any(|l| l.contains("page=details back from play id=89812")));
        // A show card: its first episode; `Esc` while it loads: back on the movie's page.
        m.collection_play(0, t);
        settle(&mut m, &f, t);
        assert_eq!(m.play.as_ref().unwrap().id.id, "89811101");
        m.after_play(t);
        m.collection_play(3, t);
        m.direct_cancel(t);
        assert_eq!((m.page(), m.details.as_ref().unwrap().key.id.as_str(), m.play.is_none()), (PageKind::Details, "89801", true));
    }

    /// UX-DETAIL-FOCUS (REQ-STY-010 (3)): each focusable element gets a white ring, 2 wide, in its
    /// shape; the layout line names it (`ring_at=`) and its colour as the home page does.
    #[test]
    fn focus_rings_white_in_shape() {
        let f = fake();
        let ring = |line: &str, el: &str| -> (Rect, String) {
            let at = field(line, "ring_at=");
            let one = at.split(';').find_map(|x| x.strip_prefix(&format!("{el}:"))).unwrap_or_else(|| panic!("no {el} ring: {line}"));
            (layout_rect(one), one.rsplit(':').next().unwrap().to_string())
        };
        let button = |line: &str, k: &str| layout_rect(field(line, "buttons=").split(';').find_map(|x| x.strip_prefix(&format!("{k}:"))).unwrap());
        for size in [Vec2::new(1248.0, 591.0), Vec2::new(1888.0, 951.0)] {
            // A movie with 我的清單 and 更多: Tab goes play, 我的清單, 更多.
            let (mut m, t) = coll_open(&f, "89801");
            m.lists.supported.insert(ServiceId::Netflix);
            let ctx = egui::Context::default();
            frame_at(&ctx, &mut m, size, t);
            let (_, _, line) = frame_at(&ctx, &mut m, size, t);
            assert_eq!(field(&line, "ring="), "2:ffffffff", "{line}");
            assert_eq!(ring(&line, "play"), (button(&line, "play").expand(FOCUS_GAP + FOCUS_W), "7".to_string()), "3 off the white button, its corners");
            m.details_tab_next(t);
            let (_, _, line) = frame_at(&ctx, &mut m, size, t);
            let b = button(&line, "mylist");
            assert_eq!(ring(&line, "mylist"), (Rect::from_center_size(b.center(), Vec2::splat(ROUND + 2.0 * (FOCUS_GAP + FOCUS_W))), "round".to_string()));
            assert_eq!((field(&line, "ring_at=").split(';').count(), field(&line, "ring=")), (1, "2:ffffffff"), "{line}");
            m.details_tab_next(t);
            let (_, _, line) = frame_at(&ctx, &mut m, size, t);
            let more = layout_rect(field(&line, "more="));
            assert_eq!(ring(&line, "more"), (more.expand(FOCUS_GAP + FOCUS_W), "2".to_string()), "a link: radius 2");
            assert_eq!(field(&line, "ring="), "2:ffffffff");
            // A show: play and the focused episode line together, then the trailer item alone.
            let (mut m, t) = ready(&f, ServiceId::Netflix);
            m.open_details(ServiceId::Netflix, eprows_title(&f, "89601"), t);
            settle(&mut m, &f, t);
            let ctx = egui::Context::default();
            let tall = Vec2::new(size.x, 1080.0);
            frame_at(&ctx, &mut m, tall, t);
            let (_, _, line) = frame_at(&ctx, &mut m, tall, t);
            let row = field(&line, "rows=").split(';').find(|x| x.ends_with(":focus")).map(|x| layout_rect(x.split_once(':').unwrap().1)).unwrap();
            assert_eq!(ring(&line, "episode"), (row, "4".to_string()), "inside the line");
            assert!(field(&line, "ring_at=").starts_with("play:"), "{line}");
            m.details_tab_trailer(t);
            let (_, _, line) = frame_at(&ctx, &mut m, tall, t);
            assert_eq!(ring(&line, "trailer").1, "7", "{line}");
            assert_eq!((field(&line, "ring_at=").split(';').count(), field(&line, "ring=")), (1, "2:ffffffff"), "{line}");
        }
        // No ring: the field says so.
        assert_eq!(ring_text(&[]), "ring_at=- ring=-");
    }

    // ---- DEF-EP-UNRELEASED (REQ-UX-071): the episodes that are not out ----

    /// The episodes with an availability state: 1 and 2 can be played, 3 is not out.
    fn eps_with_unreleased(n_out: usize, n: usize) -> Vec<Episode> {
        (0..n).map(|i| Episode { id: (i + 1).to_string(), number: i as u32 + 1, unreleased: i >= n_out, ..ep("", None) }).collect()
    }

    /// REQ-UX-071: the play button never picks an episode that is not out: a pick on one becomes the
    /// last episode that can be played; the watched last episode before them is that one again.
    #[test]
    fn pick_skips_unreleased() {
        let mut eps = eps_with_unreleased(4, 6);
        // The bookmark is on episode 5 (not out): the last one that can be played, 4, from 0.
        eps[4].bookmark_s = Some(300);
        assert_eq!(pick_episode(&eps, None), Some(EpPick::At { index: 3, resume: false }));
        // The service's current episode is 5: the same.
        assert_eq!(pick_episode(&eps, Some("5")), Some(EpPick::At { index: 3, resume: false }));
        // Episode 4 is started: it resumes.
        eps[3].bookmark_s = Some(600);
        eps[4].bookmark_s = None;
        assert_eq!(pick_episode(&eps, None), Some(EpPick::At { index: 3, resume: true }));
        // Episode 4 is watched (the next one is not out): 4 again, from 0, not the next season.
        eps[3].bookmark_s = Some(2650);
        assert_eq!(pick_episode(&eps, None), Some(EpPick::At { index: 3, resume: false }));
        // All out and the last watched: the next season, as before.
        let mut all = eps_with_unreleased(3, 3);
        all[2].bookmark_s = Some(2650);
        assert_eq!(pick_episode(&all, None), Some(EpPick::NextSeason));
        // No bookmark: the first one. All not out: no pick.
        assert_eq!(pick_episode(&eps_with_unreleased(2, 4), None), Some(EpPick::At { index: 0, resume: false }));
        assert_eq!(pick_episode(&eps_with_unreleased(0, 3), None), None);
    }

    /// REQ-UX-071 (1), (2), (3), (6) with `titles-ux-unreleased.json`: 6 episodes, 5 and 6 not
    /// out; the log of the season; a click or Enter on them plays nothing and logs; the play
    /// button's episode is 4; the right-click menu is not for them (`draw` in the browse test).
    #[test]
    fn unreleased_episodes_page() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        let item = f.search("未上線測試", 0).unwrap().items.into_iter().find(|x| x.id == "89951").unwrap();
        m.open_details(ServiceId::Netflix, item, t);
        settle(&mut m, &f, t);
        let d = m.details.as_ref().unwrap();
        assert_eq!(d.episodes.len(), 6, "all listed, in order");
        assert_eq!(d.episodes.iter().map(|e| e.unreleased).collect::<Vec<_>>(), [false, false, false, false, true, true]);
        assert_eq!(d.episodes[4].unreleased_label().as_deref(), Some("於 12 月 31 日上線"));
        assert_eq!(d.episodes[5].unreleased_label().as_deref(), Some("即將上線"));
        assert!(m.logs.iter().any(|l| l.ends_with("episodes season=89961 unavailable=2")), "{:?}", m.logs);
        // (3) The progress is on episode 5: the play button's episode is 4.
        assert_eq!(d.pick.map(|p| (p.index, p.number)), Some((3, 4)));
        assert_eq!(button(d), ("播放".to_string(), true));
        // (2) Click on 5, Enter on 6.
        let before = m.logs.len();
        m.request_play(Some(4), t);
        m.details.as_mut().unwrap().ep_focus = 5;
        m.request_play(None, t);
        assert_eq!(m.play, None);
        let lines: Vec<&String> = m.logs[before..].iter().collect();
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[0].ends_with("episode unavailable id=89950105") && lines[1].ends_with("episode unavailable id=89950106"), "{lines:?}");
        assert!(!m.logs.iter().any(|l| l.contains("play request")));
        // The play button plays 4.
        m.request_play(Some(3), t);
        assert_eq!(m.play.take().map(|r| r.id.id), Some("89950104".to_string()));
        // (4) On the playing screen: episode 4's next episode is not out: no next, the panel marks 5, 6.
        let req = crate::browse::PlayReq { id: TitleKey::new(ServiceId::Netflix, "89950104"), title: m.details.as_ref().unwrap().key.clone(), trailer: false };
        let e = m.play_episodes(&req, 0).unwrap();
        assert_eq!((e.current, e.next_season.clone(), e.next()), (3, None, None));
        assert_eq!(e.list[4].unreleased.as_deref(), Some("於 12 月 31 日上線"));
        assert_eq!(e.list[3].unreleased, None);
    }

    /// REQ-UX-071 (6): a season without availability fields: nothing is out of reach, `unavailable=0`.
    #[test]
    fn no_availability_fields_all_playable() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        m.open_details(ServiceId::Netflix, test_title_any(&f, "接力測試"), t);
        settle(&mut m, &f, t);
        assert!(m.details.as_ref().unwrap().episodes.iter().all(|e| !e.unreleased));
        assert!(m.logs.iter().any(|l| l.ends_with("unavailable=0")), "{:?}", m.logs);
    }

    fn test_title_any(f: &FakeSource, term: &str) -> TitleRef {
        f.search(term, 0).unwrap().items.into_iter().next().unwrap()
    }

    // ---- UX-DETAIL-KEYNAV (REQ-UX-085): the cards and the season list with the keyboard ----

    /// The test title `id` of `titles-ux-keynav.json`, found by search, opened with 我的清單.
    fn keynav_open(f: &FakeSource, id: &str) -> (Model, Instant) {
        let (mut m, t) = ready(f, ServiceId::Netflix);
        m.lists.supported.insert(ServiceId::Netflix);
        let item = f.search("鍵盤測試", 0).unwrap().items.into_iter().find(|t| t.id == id).unwrap();
        m.open_details(ServiceId::Netflix, item, t);
        settle(&mut m, f, t);
        (m, t)
    }

    /// The `details focus=` values logged from log line `from` on.
    fn focus_logs(m: &Model, from: usize) -> Vec<String> {
        m.logs[from..].iter().filter_map(|l| l.split_once("details focus=").map(|(_, v)| v.to_string())).collect()
    }

    /// REQ-UX-085 (2): the grid of 3 per row.
    #[test]
    fn grid_step_rules() {
        let walk = |n: usize, from: usize, dirs: &[Dir]| dirs.iter().scan(from, |i, d| {
            *i = grid_step(*i, n, *d);
            Some(*i)
        }).collect::<Vec<_>>();
        use Dir::*;
        assert_eq!(walk(7, 0, &[Right, Right, Right, Down, Down, Down, Up]), [1, 2, 2, 5, 6, 6, 3]);
        assert_eq!(walk(7, 3, &[Left, Up, Up, Left, Left]), [3, 0, 0, 0, 0]);
        assert_eq!(walk(7, 6, &[Right, Left]), [6, 6], "the last row has one card");
        assert_eq!(walk(3, 1, &[Down, Up, Right, Right]), [1, 1, 2, 2], "one row");
        assert_eq!(walk(5, 2, &[Down]), [4], "no card in the column: the row's last");
    }

    /// REQ-UX-085 (1): the `Tab` order, the parts the page has only.
    #[test]
    fn keynav_tab_order() {
        let f = fake();
        for (id, want) in [
            ("89851", &["mylist", "more", "season", "trailer", "trailer index=1", "similar index=0", "play"][..]),
            ("89852", &["mylist", "trailer", "similar index=0", "play"][..]),
            ("89853", &["mylist", "trailer", "collection index=0", "similar index=0", "play"][..]),
        ] {
            let (mut m, t) = keynav_open(&f, id);
            let from = m.logs.len();
            for _ in 0..want.len() {
                m.details_tab_next(t);
            }
            assert_eq!(focus_logs(&m, from), want, "{id}");
        }
        // 89801 (選集 7, 類似影片 3, 更多, no trailer): 更多, then the cards.
        let (mut m, t) = coll_open(&f, "89801");
        let from = m.logs.len();
        for _ in 0..4 {
            m.details_tab_next(t);
        }
        assert_eq!(focus_logs(&m, from), ["more", "collection index=0", "similar index=0", "play"]);
    }

    /// Tab to the focus `name` (a `details focus=` value).
    fn tab_to(m: &mut Model, name: &str, t: Instant) {
        for _ in 0..12 {
            let from = m.logs.len();
            m.details_tab_next(t);
            if focus_logs(m, from).last().is_some_and(|v| v == name) {
                return;
            }
        }
        panic!("no Tab stop {name}");
    }

    /// REQ-UX-085 (2): the arrows in the card grid; no episode or season change.
    #[test]
    fn keynav_card_grid() {
        let f = fake();
        let (mut m, t) = keynav_open(&f, "89851");
        tab_to(&mut m, "similar index=0", t);
        let from = m.logs.len();
        for d in [Dir::Right, Dir::Right, Dir::Right, Dir::Down, Dir::Down, Dir::Down, Dir::Up] {
            m.move_focus(d, t);
        }
        assert_eq!(focus_logs(&m, from), ["similar index=1", "similar index=2", "similar index=5", "similar index=6", "similar index=3"]);
        assert!(!m.logs[from..].iter().any(|l| l.contains("focus page=details episode=") || l.contains("season index=")), "{:?}", &m.logs[from..]);
        let d = m.details.as_ref().unwrap();
        assert_eq!((d.season, d.ep_focus, d.card_focus), (0, 0, Some((Cards::Similar, 3))));
    }

    /// REQ-UX-085 (3): `Enter` on a 類似影片 card opens it, on a 選集 card plays it; back on the
    /// page the focus is on the same card.
    #[test]
    fn keynav_enter_cards() {
        let f = fake();
        let (mut m, t) = keynav_open(&f, "89851");
        tab_to(&mut m, "similar index=0", t);
        m.move_focus(Dir::Right, t);
        m.enter(t);
        assert!(m.logs.iter().any(|l| l.contains("page=details open id=89712")), "{:?}", m.logs);
        settle(&mut m, &f, t);
        let from = m.logs.len();
        m.escape(t);
        settle(&mut m, &f, t);
        assert_eq!(m.details.as_ref().unwrap().key.id, "89851");
        assert_eq!(focus_logs(&m, from), ["similar index=1"]);
        // A 選集 card: the play, no details page, then back on the same card.
        let (mut m, t) = keynav_open(&f, "89853");
        tab_to(&mut m, "collection index=0", t);
        m.move_focus(Dir::Right, t);
        m.enter(t);
        settle(&mut m, &f, t);
        assert_eq!(m.play.as_ref().map(|p| p.id.id.as_str()), Some("89812"));
        assert!(!m.logs.iter().any(|l| l.contains("page=details open id=89812")));
        let from = m.logs.len();
        m.after_play(t);
        settle(&mut m, &f, t);
        let d = m.details.as_ref().unwrap();
        assert_eq!((d.key.id.as_str(), d.card_focus), ("89853", Some((Cards::Collection, 1))));
        assert_eq!(focus_logs(&m, from), ["collection index=1"]);
    }

    /// REQ-UX-085 (4): the season list with `Enter`, `↑` `↓`, `Esc`; `←` `→` on it switch the season.
    #[test]
    fn keynav_season_menu() {
        let f = fake();
        let (mut m, t) = keynav_open(&f, "89851");
        tab_to(&mut m, "season", t);
        m.enter(t);
        assert!(m.logs.last().unwrap().ends_with("details season menu open"));
        assert_eq!(m.details.as_ref().unwrap().season_menu, Some(0));
        m.move_focus(Dir::Up, t);
        m.move_focus(Dir::Down, t);
        m.move_focus(Dir::Down, t);
        m.move_focus(Dir::Right, t);
        assert_eq!(m.details.as_ref().unwrap().season_menu, Some(1), "the ends stay, ← → do nothing");
        let from = m.logs.len();
        m.enter(t);
        settle(&mut m, &f, t);
        let tail: Vec<&str> = m.logs[from..].iter().map(String::as_str).collect();
        assert!(tail.iter().any(|l| l.ends_with("details season menu close")) && tail.iter().any(|l| l.ends_with("season index=1 number=2")), "{tail:?}");
        let d = m.details.as_ref().unwrap();
        assert_eq!((d.season, d.season_focus, d.season_menu, d.episodes[0].id.as_str()), (1, true, None, "89851201"));
        // Open, then Esc: closed, no switch, the page stays.
        m.enter(t);
        let from = m.logs.len();
        m.move_focus(Dir::Up, t);
        assert!(m.season_menu_close(t));
        assert!(m.logs[from..].iter().any(|l| l.ends_with("details season menu close")));
        assert!(!m.logs[from..].iter().any(|l| l.contains("season index=")));
        assert_eq!((m.page(), m.details.as_ref().unwrap().season), (PageKind::Details, 1));
        // ← on the closed list: the season before (REQ-BRW-021).
        m.move_focus(Dir::Left, t);
        assert!(m.logs.last().unwrap().ends_with("season index=0 number=1"));
        // ↑ ↓ on the closed list: no episode pick.
        let from = m.logs.len();
        m.move_focus(Dir::Down, t);
        assert_eq!(m.logs.len(), from);
    }

    /// REQ-UX-085 (5), (6): the page shows the focused card whole, with its ring (on the edge,
    /// the card's radius); the season list's ring has radius 2.
    #[test]
    fn keynav_reveal_and_rings() {
        let f = fake();
        let (mut m, t) = keynav_open(&f, "89851");
        let ctx = egui::Context::default();
        let size = Vec2::new(1280.0, 720.0);
        frame_at(&ctx, &mut m, size, t);
        tab_to(&mut m, "season", t);
        let (_, _, line) = frame_at(&ctx, &mut m, size, t);
        let at = field(&line, "ring_at=");
        assert!(at.starts_with("season:") && at.ends_with(":2"), "{line}");
        tab_to(&mut m, "similar index=0", t);
        for d in [Dir::Down, Dir::Down] {
            m.move_focus(d, t);
        }
        assert!(m.logs.iter().any(|l| l.contains("details reveal top=")));
        let (_, _, line) = frame_at(&ctx, &mut m, size, t);
        let panel = layout_rect(field(&line, "panel="));
        let at = field(&line, "ring_at=");
        let one = at.strip_prefix("similar:").unwrap_or_else(|| panic!("{line}"));
        assert!(one.ends_with(":4"), "{line}");
        let ring = layout_rect(one);
        assert!(panel.contains_rect(ring), "the whole card and its ring in view: {ring:?} in {panel:?}");
        assert_eq!(field(&line, "ring="), "2:ffffffff");
        // A 選集 card: the same ring.
        let (mut m, t) = keynav_open(&f, "89853");
        let ctx = egui::Context::default();
        frame_at(&ctx, &mut m, size, t);
        tab_to(&mut m, "collection index=0", t);
        let (_, _, line) = frame_at(&ctx, &mut m, size, t);
        let one = field(&line, "ring_at=").strip_prefix("collection:").unwrap_or_else(|| panic!("{line}")).to_string();
        assert!(panel.contains_rect(layout_rect(&one)) && one.ends_with(":4"), "{line}");
    }


    /// UX-DETAIL-KEYNAV design 4 (review N1): the season list with the mouse, through `apply`.
    #[test]
    fn season_menu_mouse() {
        let f = fake();
        let (mut m, t) = keynav_open(&f, "89851");
        let click = |m: &mut Model, h: Hit| {
            apply(m, Some(h), t, Shown { list: None, remind: None, layout: None, title: None, smooth: false });
        };
        let menu = |m: &Model| m.details.as_ref().unwrap().season_menu;
        // The button opens the list (the shown season highlighted), and closes it again.
        click(&mut m, Hit::SeasonMenu);
        assert_eq!(menu(&m), Some(0));
        assert!(m.logs.last().unwrap().ends_with("details season menu open"));
        click(&mut m, Hit::SeasonMenu);
        assert_eq!(menu(&m), None);
        assert!(m.logs.last().unwrap().ends_with("details season menu close"));
        // A season of the list: the list closes, the season switches, its episodes come.
        click(&mut m, Hit::SeasonMenu);
        let from = m.logs.len();
        click(&mut m, Hit::Season(1));
        settle(&mut m, &f, t);
        let tail = &m.logs[from..];
        assert!(tail.iter().any(|l| l.ends_with("details season menu close")) && tail.iter().any(|l| l.ends_with("season index=1 number=2")), "{tail:?}");
        let d = m.details.as_ref().unwrap();
        assert_eq!((d.season, d.season_menu, d.episodes[0].id.as_str()), (1, None, "89851201"));
        // A click outside the list (the dark layer too): only the list closes; no season switch,
        // the page stays.
        click(&mut m, Hit::SeasonMenu);
        let from = m.logs.len();
        click(&mut m, Hit::SeasonMenuClose);
        assert_eq!(menu(&m), None);
        assert!(!m.logs[from..].iter().any(|l| l.contains("season index=")));
        assert_eq!((m.page(), m.details.as_ref().unwrap().season), (PageKind::Details, 1));
        // A click on an episode while the list is open: the list closes and the episode plays.
        click(&mut m, Hit::SeasonMenu);
        click(&mut m, Hit::Episode(1));
        assert_eq!(menu(&m), None);
        assert_eq!(m.play.as_ref().map(|p| p.id.id.as_str()), Some("89851202"));
        // A click on a 類似影片 card while the list is open: the list closes and the card opens.
        m.play = None;
        click(&mut m, Hit::SeasonMenu);
        let from = m.logs.len();
        click(&mut m, Hit::Similar(0));
        assert!(m.logs[from..].iter().any(|l| l.ends_with("details season menu close")));
        assert!(m.logs[from..].iter().any(|l| l.contains("page=details open id=89711")), "{:?}", &m.logs[from..]);
        assert!(m.details_prev.last().is_some_and(|d| d.season_menu.is_none()), "the page under it has no open list");
    }

    // ---- UX-DETAIL-CLOSE-SCROLL (REQ-STY-011 (5), (5b)): the close button scrolls ----

    /// The close button circles drawn in one frame at scroll position `top` (lines) on a `size`
    /// screen: each circle's centre and the part of it the clip lets show (None: wholly
    /// clipped). Also the layout line.
    fn close_shapes(ctx: &egui::Context, m: &mut Model, size: Vec2, top: usize, t: Instant) -> (Vec<(Pos2, Option<Rect>)>, String) {
        m.details.as_mut().unwrap().ep_top = top;
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let mut layout = String::new();
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            layout = draw_details(ui, screen, m, &mut |_, _, _| None, top as f32, &mut EpDrag { clicks: true, ..Default::default() }, t).layout.unwrap_or_default();
        });
        out.textures_delta.clear();
        let circles = out.shapes.iter().filter_map(|c| match &c.shape {
            egui::Shape::Circle(s) if s.fill == CLOSE_BG || s.fill == CLOSE_BG_HOVER => {
                let r = s.visual_bounding_rect().intersect(c.clip_rect);
                Some((s.center, (r.is_positive()).then_some(r)))
            }
            _ => None,
        });
        (circles.collect(), layout)
    }

    /// REQ-STY-011 (5), (5b): scrolled down N, the close button is N higher, with the picture
    /// area, until it is out of view; nothing of it is drawn over the content then (the cards
    /// and their marks show); back at the top it is in its place. `Esc` still closes the page.
    #[test]
    fn close_scrolls_with_content() {
        let f = fake();
        let near = |a: f32, b: f32| (a - b).abs() <= 2.0;
        for size in [Vec2::new(1248.0, 720.0), Vec2::new(1280.0, 720.0)] {
            // 89801: a movie with 7 選集 and 3 類似影片 cards, a long page.
            let (mut m, t) = coll_open(&f, "89801");
            let ctx = egui::Context::default();
            for _ in 0..2 {
                close_shapes(&ctx, &mut m, size, 0, t);
                settle(&mut m, &f, t);
            }
            let (c0, line0) = close_shapes(&ctx, &mut m, size, 0, t);
            let panel = layout_rect(field(&line0, "panel="));
            let close0 = layout_rect(field(&line0, "close="));
            // Scroll 0: the place of REQ-STY-011 (5), one circle, wholly drawn.
            assert!(near(close0.top() - panel.top(), 16.0) && near(panel.right() - close0.right(), 16.0) && near(close0.width(), 36.0) && near(close0.height(), 40.0), "{size:?} {line0}");
            assert_eq!(c0.len(), 1, "{c0:?}");
            assert!(c0[0].1.is_some_and(|r| near(r.height(), CLOSE_D)), "{c0:?}");
            let d = m.details.as_ref().unwrap();
            let (n, last) = (d.episodes.len(), d.fit.max_line(d.episodes.len()));
            assert!(d.fit.off(last as f32, n) > close0.bottom() - panel.top(), "{size:?}: the page scrolls past the button: {line0}");
            let mut gone = false;
            for top in 1..=last {
                let (c, line) = close_shapes(&ctx, &mut m, size, top, t);
                let off = m.details.as_ref().unwrap().fit.off(top as f32, n);
                let close = layout_rect(field(&line, "close="));
                let hero = layout_rect(field(&line, "hero="));
                // The y less by the scroll, the x the same; on the picture area, which moves too.
                assert!(near(close.top(), close0.top() - off) && near(close.left(), close0.left()), "{size:?} top={top} off={off}: {line}");
                assert!(hero.contains_rect(close) && near(hero.top(), panel.top() - off), "{size:?} top={top}: {line}");
                // Drawn only inside the panel: the shown part is the part of it in the panel.
                for (_, shown) in &c {
                    assert!(shown.is_none_or(|r| panel.contains_rect(r) && hero.contains_rect(r)), "{size:?} top={top}: {c:?}");
                }
                if close.bottom() <= panel.top() {
                    // Out of view: nothing of it shows (no fixed button over the cards).
                    assert!(c.iter().all(|(_, s)| s.is_none()), "{size:?} top={top}: {c:?}");
                    gone = true;
                }
            }
            assert!(gone, "{size:?}: scrolled out of view");
            // Out of view, `Esc` closes the page (REQ-UX-083).
            m.back(t);
            assert_eq!(m.page(), PageKind::Home, "{size:?}: Esc");
            // Back at the top: in its place again.
            let (mut m, t) = coll_open(&f, "89801");
            close_shapes(&ctx, &mut m, size, last, t);
            let (_, line) = close_shapes(&ctx, &mut m, size, 0, t);
            assert_eq!(field(&line, "close="), field(&line0, "close="), "{size:?}");
        }
    }

    /// REQ-STY-011 (5): scrolled out of view, a click where the button was at scroll 0 does not
    /// close the page (the button scrolled away with the picture area).
    #[test]
    fn close_click_scrolled() {
        let f = fake();
        let (mut m, t) = coll_open(&f, "89801");
        let ctx = egui::Context::default();
        let at = close_at(&ctx, &mut m, t);
        let d = m.details.as_ref().unwrap();
        let last = d.fit.max_line(d.episodes.len());
        // Scrolled far: at the old place is the page content, not the button.
        m.details.as_mut().unwrap().ep_top = last;
        frame(&ctx, &mut m, vec![], t);
        let from = m.logs.len();
        frame(&ctx, &mut m, vec![egui::Event::PointerMoved(at)], t);
        for pressed in [true, false] {
            frame(&ctx, &mut m, vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }], t);
        }
        assert_eq!(m.page(), PageKind::Details, "not closed by the old place: {:?}", &m.logs[from..]);
    }


    // ---- UX-DETAIL-LINKS (REQ-UX-087, docs/design/UX-DETAIL-LINKS.md) ----

    fn linked(name: &str, id: Option<u64>) -> Linked {
        Linked { name: name.into(), id }
    }

    /// `job` laid out by egui (the places of its characters; the glyphs are those of the default
    /// fonts, so only the geometry is checked).
    fn lay_out(job: egui::text::LayoutJob) -> std::sync::Arc<egui::Galley> {
        let ctx = egui::Context::default();
        ctx.begin_pass(egui::RawInput::default());
        let g = ctx.root_ui(|ui| ui.fonts_mut(|f| f.layout_job(job)));
        ctx.end_pass().textures_delta.clear();
        g
    }

    /// The text and the places of a line of names: a label, then `a, b, c`; only the names with
    /// an id have a place (a link), `, ` is not a part of a link.
    #[test]
    fn names_line_spots() {
        let names = [linked("甲乙丙", Some(11)), linked("丁戊", None), linked("己庚辛壬", Some(13))];
        let (job, spots) = names_job("演員：", &names, LinkKind::Person, 15.0, DIM);
        assert_eq!(job.text, "演員：甲乙丙, 丁戊, 己庚辛壬");
        let chars: Vec<char> = job.text.chars().collect();
        let spans: Vec<(String, PageLink)> = spots.iter().map(|s| (chars[s.range.0..s.range.1].iter().collect(), s.link)).collect();
        assert_eq!(spans, [("甲乙丙".to_string(), PageLink { kind: LinkKind::Person, id: 11 }), ("己庚辛壬".to_string(), PageLink { kind: LinkKind::Person, id: 13 })]);
        // One row: each link has one rectangle, in order, apart from the other.
        let mut wide = job.clone();
        wide.wrap.max_width = 600.0;
        let g = lay_out(wide);
        let a = range_rects(&g, spots[0].range.0, spots[0].range.1).unwrap();
        let b = range_rects(&g, spots[1].range.0, spots[1].range.1).unwrap();
        assert_eq!((a.len(), b.len()), (1, 1));
        assert!(a[0].right() < b[0].left() && (a[0].top() - b[0].top()).abs() < 0.5 && a[0].width() > 20.0);
        // Narrow: the last name wraps to a second row: 2 rectangles on 2 rows.
        let mut narrow = job.clone();
        narrow.wrap.max_width = 60.0;
        let g = lay_out(narrow);
        assert!(g.rows.len() >= 2);
        let b = range_rects(&g, spots[1].range.0, spots[1].range.1).unwrap();
        assert!(b.iter().all(|r| r.width() > 0.0) && b.iter().map(|r| r.top() as i32).collect::<std::collections::BTreeSet<_>>().len() == b.len());
        // A row limit cuts the text: the names under the cut have no place.
        let mut cut = job;
        cut.wrap.max_width = 60.0;
        cut.wrap.max_rows = 1;
        let g = lay_out(cut);
        assert!(g.elided);
        assert!(range_rects(&g, spots[1].range.0, spots[1].range.1).is_none());
        assert!(range_rects(&g, 0, 3).is_some(), "the label is shown");
    }

    /// The page's link rectangles (`DetailsState::link_rects`) after a frame: one for each
    /// `page_links` entry, in the order of the page, none outside the page.
    #[test]
    fn link_rects_follow_page_links() {
        let f = fake();
        let t = Instant::now();
        let (mut m, _) = ready(&f, ServiceId::Netflix);
        let item = f.search("連結測試", 0).unwrap().items.into_iter().find(|x| x.id == "90101").unwrap();
        m.open_details(ServiceId::Netflix, item, t);
        settle(&mut m, &f, t);
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let area = Rect::from_min_max(Pos2::new(0.0, 80.0), screen.max);
        let frame = |m: &mut Model, events: Vec<egui::Event>| {
            ctx.begin_pass(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() });
            let mut layout = None;
            ctx.root_ui(|ui| {
                let mut drag = EpDrag { clicks: true, ..Default::default() };
                layout = draw_details(ui, area, m, &mut |_, _, _| None, 0.0, &mut drag, t).layout;
            });
            ctx.end_pass().textures_delta.clear();
            layout.unwrap_or_default()
        };
        let layout = frame(&mut m, vec![]);
        let d = m.details.as_ref().unwrap();
        let n = page_links(d).len();
        assert_eq!((n, d.link_rects.len()), (28, 28), "{layout}");
        let right = &d.link_rects[..8];
        assert!(right.iter().all(|r| r.1 > r.0 && r.0 > 0.0), "the right column is in view: {right:?}");
        // The cast of the right column, the genres and the traits are on 3 lines, top to bottom.
        assert!(right[0].0 < right[3].0 && right[3].0 < right[6].0, "{right:?}");
        // 關於 comes under the right column; the director first.
        let about = &d.link_rects[8..];
        assert!(about.iter().all(|r| r.0 > right[7].1), "{about:?}");
        assert!(about.windows(2).all(|w| w[0].0 <= w[1].0), "in page order");
        assert!(layout.contains("links_right=right:person:7001@") && layout.contains("links_about=about:person:7101@"), "{layout}");
        assert!(layout.contains("about_lines=導演:1,編劇:1,演員:13,類型:3,電影性質:2"), "{layout}");
        // The keyboard focus draws a ring on the link.
        m.details.as_mut().unwrap().link_focus = Some(1);
        let layout = frame(&mut m, vec![]);
        assert!(layout.contains("ring_at=link:"), "{layout}");
        assert!(layout.contains(":focus") && layout.matches(":focus").count() == 1, "{layout}");
        // A title with names without an id: no links, the lines are still there as text.
        let item = f.search("連結測試", 0).unwrap().items.into_iter().find(|x| x.id == "90103").unwrap();
        m.back(t);
        m.open_details(ServiceId::Netflix, item, t);
        settle(&mut m, &f, t);
        let layout = frame(&mut m, vec![]);
        assert!(m.details.as_ref().unwrap().link_rects.is_empty());
        assert!(layout.contains("links_right=- ") && layout.contains("links_about=-"), "{layout}");
        assert!(layout.contains("about_lines=演員:3,類型:1,電影性質:1"), "{layout}");
    }

    /// REQ-UX-087 (6): the ids of the `DetailModal` of Netflix make links too, and the names
    /// stay those of the details when it has none.
    #[test]
    fn link_sets_from_detail_modal() {
        let f = fake();
        let (mut m, t) = ready(&f, ServiceId::Netflix);
        let item = f.search("連結測試", 0).unwrap().items.into_iter().find(|x| x.id == "90101").unwrap();
        m.open_details(ServiceId::Netflix, item, t);
        settle(&mut m, &f, t);
        let d = m.details.as_mut().unwrap();
        // As Netflix: the details have no lists, the `DetailModal` has them with ids.
        let own = std::mem::take(&mut d.data.as_mut().unwrap().extra);
        let links = own.links.clone();
        d.modal = Some(crate::catalog::DetailModal { cast: own.cast.clone(), genres: own.genres.clone(), traits: own.traits.clone(), links, ..Default::default() });
        let s = link_sets(d);
        assert_eq!((s.cast.len(), s.genres.len(), s.traits.len()), (13, 3, 2));
        assert!(s.cast.iter().chain(&s.genres).chain(&s.traits).all(|l| l.id.is_some()));
        assert_eq!(page_links(d).len(), 8 + 20, "the director and the writer of the modal too");
    }
}
