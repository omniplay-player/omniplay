//! The YouTube watch page of the browse window (Y-UI-WATCH, REQ-YT-066 to 069, lead decision
//! 199, `docs/design/Y-UI-WATCH.md`).
//!
//! - The page covers the main area of the YouTube tab. Left column: the player box, the title,
//!   the channel, the description with the chapters, the comments. Right column: the recommended
//!   videos. Read only: no 訂閱 or 加入清單 button, no input field, nothing is written.
//! - Data: `YtSource::watch` once when the page opens (description, chapters, related cards, the
//!   comment token) and `YtSource::comments` only after the user opens the comments, then at the
//!   end of the list for the next page. A request runs on a thread of its own; its reply is
//!   `poll`ed. A reply of an older request, or of a page that was left, is dropped.
//! - The page owns what it loaded. Leaving the page (or opening another video) drops it all,
//!   comments included.
//! - Playing: the page only asks (`Watch::take_play`: video id and start second). The window
//!   starts the player. The position that the chapters follow comes from `set_position`.
//! - Logs: `youtube watch ...` and `youtube comments ...` lines; never a cookie or an address.

use crate::browse_home;
use crate::browse_pagekeys::PageKey;
use crate::browse_youtube::{yscroll::Scroll, skel, badge, length_text, paint_text, picture, stats_text, Fail, Key, Res, YtCard, YtSource, LOADING};
use crate::theme::youtube as st;
use crate::youtube_catalog::{Chapter, Comment, PlaylistItem, PlaylistPos};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextureId, Vec2};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Instant;

/// The text of the comment row when the video has no comment section.
pub const NO_COMMENTS: &str = "沒有留言";
/// The text of the related column when the answer has no video.
pub const NO_RELATED: &str = "沒有推薦影片";
/// The line of a comment page that failed after the first one.
pub const MORE_FAILED: &str = "無法載入更多留言，按 F5 重試";

/// The panes of `Watch::scroll`.
const LEFT: usize = 0;
const RIGHT: usize = 1;
/// Skeleton rows of the related column and of the comments while their answer is on its way
/// (REQ-YT-104).
const SKEL_RELATED: usize = 6;
const SKEL_COMMENTS: usize = 3;
/// A skeleton box: the grey, the pulse and the redraw rhythm are the ones of the grid pages
/// (`browse_youtube::skel`, `docs/design/Y-PROGRESSIVE-LOAD-GRID.md` section 2).
fn skel_box(ui: &egui::Ui, p: &egui::Painter, r: Rect, radius: f32) {
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(skel::FRAME_MS));
    p.rect_filled(r, radius, skel::color(ui.input(|i| i.time)));
}

/// `n` (at most 4) text bars from `(x, y)` in a width `w`, with the widths of `skel::BARS`.
/// Returns the y under them, after the last gap.
fn skel_lines(ui: &egui::Ui, p: &egui::Painter, x: f32, mut y: f32, w: f32, n: usize) -> f32 {
    for k in skel::BARS.iter().take(n) {
        skel_box(ui, p, Rect::from_min_size(Pos2::new(x, y), Vec2::new((w * k).max(8.0), skel::BAR_H)), skel::BAR_RADIUS);
        y += skel::BAR_H + skel::BAR_GAP;
    }
    y
}

/// What `YtSource::watch` gives (REQ-YT-071).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatchData {
    /// Plain text. A link is its text.
    pub description: String,
    /// Empty: the video has no chapters.
    pub chapters: Vec<Chapter>,
    /// The first page of the recommended videos.
    pub related: Vec<YtCard>,
    /// The token of the first comment page. None: no comment section.
    pub comments: Option<String>,
    /// The playlist panel (REQ-YT-092). None: the video was not opened from a playlist.
    pub playlist: Option<PlaylistPos>,
}

/// One page of comments (REQ-YT-072).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentsData {
    pub comments: Vec<Comment>,
    /// None: the last page.
    pub next: Option<String>,
}

/// An item that can have the keyboard focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Player,
    /// 更多 / 收合 of the description.
    More,
    Chapter(usize),
    /// The comment row.
    Comments,
    /// A recommended video.
    Related(usize),
}

/// The state of the `watch` request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Info {
    Loading,
    Ready,
    Failed(Fail),
}

/// The state of the comment requests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CState {
    /// Nothing was asked for.
    Idle,
    Loading,
    Ready,
    Failed(Fail),
}

/// What a key or a click did that the YouTube pages have to act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    None,
    /// `↑` from the first item: the focus goes to the top bar.
    Bar,
    /// Leave the watch page.
    Close,
    /// Another video: a new watch page.
    Open(YtCard),
}

enum Reply {
    Info { rev: u64, res: Res<WatchData> },
    Comments { rev: u64, first: bool, res: Res<CommentsData> },
}

/// One watch page.
pub struct Watch {
    source: Arc<dyn YtSource>,
    wake: Arc<dyn Fn() + Send + Sync>,
    threads: bool,
    tx: Sender<Reply>,
    rx: Receiver<Reply>,
    /// The card that was opened: title, channel, picture and length show before the answer.
    pub card: YtCard,
    /// The playlist that the video was opened from (REQ-YT-092). None: home, search, related.
    list: Option<String>,
    /// Where the video is in `list`: the last answer's panel, or the one of the video before.
    plist: Option<PlaylistPos>,
    pub info: Info,
    pub data: Option<WatchData>,
    info_rev: u64,
    /// 更多 was pressed.
    pub desc_open: bool,
    /// The rows of the description at the last draw, and the rows that were shown.
    pub desc_rows: usize,
    pub desc_shown: usize,
    /// The playing position in seconds, as the window told (`set_position`) or a chapter set it.
    pub pos: f64,
    pub c_open: bool,
    pub c_state: CState,
    pub c_list: Vec<Comment>,
    c_next: Option<String>,
    /// The next page is on its way.
    c_more: bool,
    /// The next page failed: asked for again with F5 only.
    c_more_failed: bool,
    c_rev: u64,
    /// Requests sent since the page opened (tests, log).
    pub c_requests: u32,
    pub focus: Item,
    /// The last focus in the left column (`←` from the right one comes back to it).
    last_left: Item,
    /// A key moved the focus (no ring before it, as the other pages, REQ-STY-010).
    pub keyed: bool,
    pub bar_focus: bool,
    /// The left column (`LEFT`) and the recommended videos (`RIGHT`) scroll on their own
    /// (Y-SCROLL-PARITY).
    scroll: Scroll<2>,
    /// The height of each column's content at the last draw.
    left_h: f32,
    right_h: f32,
    view: Vec2,
    /// `↓` on the open comments: points to scroll the left column at the next draw.
    key_dy: f32,
    /// The page keys for the next draw, and whether the focus ring was shown (`page_key`).
    page_keys: Vec<(PageKey, bool)>,
    /// Each item with its top and height in its column, from the last draw.
    places: Vec<(Item, f32, f32)>,
    reveal: bool,
    play: Option<(String, u32)>,
    pub logs: Vec<String>,
    pub layout_line: Option<String>,
}

/// The second a card resumes at (REQ-YT-093). None: from 0, because the card has no position,
/// the length is unknown, or the position is within 5 s of the end.
pub fn resume_start(c: &YtCard) -> Option<u64> {
    let s = c.resume_secs?;
    (c.length_secs > 0 && s > 0 && s + 5 <= c.length_secs).then_some(s)
}

impl Watch {
    /// Open the watch page of `card`: asks for the page data at once, for no comment.
    pub fn open(source: Arc<dyn YtSource>, wake: Arc<dyn Fn() + Send + Sync>, threads: bool, card: YtCard) -> Watch {
        Watch::open_in(source, wake, threads, card, None, None)
    }

    /// `open` of a video of the playlist `list`. `plist`: the panel of the video before, kept
    /// until this video's own answer comes (REQ-YT-092).
    pub fn open_in(source: Arc<dyn YtSource>, wake: Arc<dyn Fn() + Send + Sync>, threads: bool, card: YtCard, list: Option<String>, plist: Option<PlaylistPos>) -> Watch {
        let (tx, rx) = channel();
        let mut w = Watch {
            source,
            wake,
            threads,
            tx,
            rx,
            card,
            list,
            plist,
            info: Info::Loading,
            data: None,
            info_rev: 0,
            desc_open: false,
            desc_rows: 0,
            desc_shown: 0,
            pos: 0.0,
            c_open: false,
            c_state: CState::Idle,
            c_list: Vec::new(),
            c_next: None,
            c_more: false,
            c_more_failed: false,
            c_rev: 0,
            c_requests: 0,
            focus: Item::Player,
            last_left: Item::Player,
            keyed: false,
            bar_focus: false,
            scroll: Scroll::new(["watch", "related"]),
            left_h: 0.0,
            right_h: 0.0,
            view: Vec2::new(1000.0, 600.0),
            key_dy: 0.0,
            page_keys: Vec::new(),
            places: Vec::new(),
            reveal: false,
            play: None,
            logs: Vec::new(),
            layout_line: None,
        };
        w.logs.push(format!("youtube open video={}", w.card.video_id));
        if let Some(s) = resume_start(&w.card) {
            w.pos = s as f64;
            w.logs.push(format!("youtube resume start={s}"));
        }
        w.request_info();
        w
    }

    fn run(&self, work: impl FnOnce() + Send + 'static) {
        if self.threads {
            std::thread::spawn(work);
        } else {
            work();
        }
    }

    fn request_info(&mut self) {
        self.info_rev += 1;
        self.info = Info::Loading;
        self.logs.push("youtube watch request".into());
        let (source, tx, wake, rev, id, list) = (self.source.clone(), self.tx.clone(), self.wake.clone(), self.info_rev, self.card.video_id.clone(), self.list.clone());
        self.run(move || {
            let res = source.watch_in(&id, list.as_deref());
            let _ = tx.send(Reply::Info { rev, res });
            wake();
        });
    }

    /// The first page of the comments, or the next one (`token`). Only the comment request.
    fn request_comments(&mut self, token: String, first: bool) {
        self.c_rev += 1;
        self.c_requests += 1;
        if first {
            self.c_state = CState::Loading;
        } else {
            self.c_more = true;
            self.c_more_failed = false;
        }
        self.logs.push(format!("youtube comments request first={first}"));
        let (source, tx, wake, rev) = (self.source.clone(), self.tx.clone(), self.wake.clone(), self.c_rev);
        self.run(move || {
            let res = source.comments(&token);
            let _ = tx.send(Reply::Comments { rev, first, res });
            wake();
        });
    }

    /// Take the replies that came. True: something changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok(r) = self.rx.try_recv() {
            match r {
                Reply::Info { rev, res } if rev == self.info_rev => {
                    changed = true;
                    match res {
                        Ok(d) => {
                            self.logs.push(format!("youtube watch reply chapters={} related={} comments={}", d.chapters.len(), d.related.len(), d.comments.is_some()));
                            if d.playlist.is_some() {
                                self.plist = d.playlist.clone();
                            }
                            self.data = Some(d);
                            self.info = Info::Ready;
                            self.ask_first_comments();
                        }
                        Err(e) => {
                            let f = Fail::of(&e);
                            self.logs.push(format!("youtube watch reply failed={}", f.name()));
                            self.info = Info::Failed(f);
                        }
                    }
                }
                Reply::Comments { rev, first, res } if rev == self.c_rev => {
                    changed = true;
                    match res {
                        Ok(p) => {
                            self.logs.push(format!("youtube comments reply first={first} n={} next={}", p.comments.len(), p.next.is_some()));
                            // A page with no comment ends the list: that token is not asked again.
                            self.c_next = if p.comments.is_empty() { None } else { p.next };
                            self.c_list.extend(p.comments);
                            self.c_state = CState::Ready;
                            self.c_more = false;
                        }
                        Err(e) => {
                            let f = Fail::of(&e);
                            self.logs.push(format!("youtube comments reply first={first} failed={}", f.name()));
                            if first {
                                self.c_state = CState::Failed(f);
                            } else {
                                self.c_more = false;
                                self.c_more_failed = true;
                            }
                        }
                    }
                }
                _ => self.logs.push("youtube watch reply dropped".into()),
            }
        }
        changed
    }

    /// The comments are open, nothing was asked for and the token is there: the first request.
    fn ask_first_comments(&mut self) {
        if !self.c_open || self.c_state != CState::Idle {
            return;
        }
        if let Some(t) = self.data.as_ref().and_then(|d| d.comments.clone()) {
            self.request_comments(t, true);
        }
    }

    /// The comment row: open or close. The first opening asks for the first page; a later one
    /// does not ask again (REQ-YT-069).
    pub fn toggle_comments(&mut self) {
        self.c_open = !self.c_open;
        self.logs.push(format!("youtube comments {}", if self.c_open { "open" } else { "close" }));
        self.ask_first_comments();
    }

    /// 更多 / 收合.
    pub fn toggle_desc(&mut self) {
        if self.desc_rows > st::WATCH_DESC_ROWS {
            self.desc_open = !self.desc_open;
        }
    }

    /// The playing position, from the window.
    pub fn set_position(&mut self, secs: f64) {
        self.pos = secs.max(0.0);
    }

    /// The chapter that the position is in: the last one that started. The first one at 0.
    pub fn current_chapter(&self) -> Option<usize> {
        let ch = &self.data.as_ref()?.chapters;
        if ch.is_empty() {
            return None;
        }
        Some(ch.iter().rposition(|c| c.start_secs as f64 <= self.pos).unwrap_or(0))
    }

    /// A chapter was pressed: the position is its start, the player starts there.
    pub fn jump_chapter(&mut self, i: usize) {
        let Some(c) = self.data.as_ref().and_then(|d| d.chapters.get(i)) else { return };
        let s = c.start_secs;
        self.pos = s as f64;
        self.logs.push(format!("youtube chapter jump i={i} start={s}"));
        self.play = Some((self.card.video_id.clone(), s.min(u64::from(u32::MAX)) as u32));
    }

    /// The player box was pressed: play from the position.
    pub fn play_now(&mut self) {
        let s = self.pos.max(0.0) as u32;
        self.logs.push(format!("youtube play request start={s}"));
        self.play = Some((self.card.video_id.clone(), s));
    }

    /// The page of the next video of the playlist, to play at once when this one ended
    /// (REQ-YT-092). None: no playlist, the last video, or a list without the next one. The new
    /// page keeps the playlist and the panel, with the index moved to the next video.
    pub fn next_in_playlist(&self) -> Option<Watch> {
        self.in_playlist(true)
    }

    /// `next_in_playlist` has a video. Asks for nothing.
    pub fn has_next_in_playlist(&self) -> bool {
        self.playlist_neighbor(true).is_some()
    }

    fn playlist_neighbor(&self, next: bool) -> Option<&PlaylistItem> {
        let p = self.list.as_ref().and(self.plist.as_ref())?;
        if next { p.next_after(&self.card.video_id) } else { p.prev_before(&self.card.video_id) }
    }

    /// `Shift`+`N` (`next`) or `Shift`+`P` has a video to play (REQ-PLAY-075): the neighbor in
    /// the playlist; outside a playlist only the next one, the first related video.
    pub fn can_step(&self, next: bool) -> bool {
        self.playlist_neighbor(next).is_some() || (next && self.list.is_none() && self.related_len() > 0)
    }

    /// The page of that video, which asks to play it at once.
    pub fn step(&self, next: bool) -> Option<Watch> {
        if self.list.is_some() || !next {
            return self.in_playlist(next);
        }
        let card = self.data.as_ref()?.related.first()?.clone();
        let mut w = Watch::open(self.source.clone(), self.wake.clone(), self.threads, card);
        w.play_now();
        Some(w)
    }

    fn in_playlist(&self, next: bool) -> Option<Watch> {
        let (list, p) = (self.list.as_ref()?, self.plist.as_ref()?);
        let n = self.playlist_neighbor(next)?;
        let index = if next { p.current_index + 1 } else { p.current_index - 1 };
        let card = YtCard { video_id: n.video_id.clone(), title: n.title.clone(), channel: n.channel.clone(), length_secs: 0, thumbnail: String::new(), views: None, published: None, summary: None, resume_secs: None, progress_pct: None };
        let moved = PlaylistPos { current_index: index, ..p.clone() };
        let mut w = Watch::open_in(self.source.clone(), self.wake.clone(), self.threads, card, Some(list.clone()), Some(moved));
        w.logs.push(format!("youtube playlist {} video={} index={index}", if next { "next" } else { "prev" }, w.card.video_id));
        w.pos = 0.0;
        w.play_now();
        Some(w)
    }

    /// A play request waits for the window.
    pub fn wants_play(&self) -> bool {
        self.play.is_some()
    }

    /// The video and the second that the player has to start at, once.
    pub fn take_play(&mut self) -> Option<(String, u32)> {
        self.play.take()
    }

    /// F5: the request that failed again.
    pub fn retry(&mut self) {
        if matches!(self.info, Info::Failed(_)) {
            self.request_info();
        } else if matches!(self.c_state, CState::Failed(_)) {
            if let Some(t) = self.data.as_ref().and_then(|d| d.comments.clone()) {
                self.c_list.clear();
                self.request_comments(t, true);
            }
        } else if self.c_more_failed
            && let Some(t) = self.c_next.clone()
        {
            self.request_comments(t, false);
        }
    }

    // ---- the text of the page ----

    /// The text and the line under it when the description area shows a state, else None.
    pub fn status(&self) -> Option<(&'static str, &'static str)> {
        match self.info {
            Info::Loading => Some((LOADING, "")),
            Info::Failed(f) => Some(f.text()),
            Info::Ready => None,
        }
    }

    /// The items of the left column in order.
    pub fn left_items(&self) -> Vec<Item> {
        let mut v = vec![Item::Player];
        if self.desc_rows > st::WATCH_DESC_ROWS {
            v.push(Item::More);
        }
        if let Some(d) = &self.data {
            v.extend((0..d.chapters.len()).map(Item::Chapter));
        }
        v.push(Item::Comments);
        v
    }

    fn related_len(&self) -> usize {
        self.data.as_ref().map_or(0, |d| d.related.len())
    }

    // ---- keys ----

    fn set_focus(&mut self, it: Item) {
        self.focus = it;
        if !matches!(it, Item::Related(_)) {
            self.last_left = it;
        }
        self.reveal = true;
    }

    /// One key of the page.
    pub fn key(&mut self, k: Key) -> Out {
        let ring = self.keyed && !self.bar_focus;
        self.keyed = true;
        match k {
            Key::Page(p) => {
                self.page_keys.push((p, ring));
                return Out::None;
            }
            Key::Esc => return Out::Close,
            Key::Retry => {
                self.retry();
                return Out::None;
            }
            Key::Enter => return self.activate(self.focus),
            _ => {}
        }
        match self.focus {
            Item::Related(i) => match k {
                Key::Up if i == 0 => return Out::Bar,
                Key::Up => self.set_focus(Item::Related(i - 1)),
                Key::Down if i + 1 < self.related_len() => self.set_focus(Item::Related(i + 1)),
                Key::Left => {
                    let back = if self.left_items().contains(&self.last_left) { self.last_left } else { Item::Player };
                    self.set_focus(back);
                }
                _ => {}
            },
            cur => {
                let items = self.left_items();
                let at = items.iter().position(|x| *x == cur).unwrap_or(0);
                match k {
                    Key::Up if at == 0 => return Out::Bar,
                    Key::Up => self.set_focus(items[at - 1]),
                    Key::Down if at + 1 < items.len() => self.set_focus(items[at + 1]),
                    // On the open comments row the page itself scrolls: the end asks for the next page.
                    Key::Down if cur == Item::Comments && self.c_open => self.key_dy += st::WATCH_KEY_SCROLL,
                    Key::Right if self.related_len() > 0 => self.set_focus(Item::Related(0)),
                    _ => {}
                }
            }
        }
        Out::None
    }

    /// Page key `k` (REQ-PLAY-079): it scrolls the column of the focus when the ring was shown,
    /// else the one under the pointer. The focus goes to an item in view of that column.
    fn page_key(&mut self, k: PageKey, ring: bool, ctx: &egui::Context, now: Instant) {
        let col = |it: &Item| if matches!(it, Item::Related(_)) { RIGHT } else { LEFT };
        let focus = col(&self.focus);
        let i = if ring { focus } else { self.scroll.hovered(ctx).unwrap_or(focus) };
        let (old, at) = self.scroll.page_key(i, k, f32::MAX, now);
        let places: Vec<(Item, f32, f32)> = self.places.iter().filter(|p| col(&p.0) == i).copied().collect();
        let y = places.iter().find(|p| p.0 == self.focus).map_or(0.0, |p| p.1 - old);
        let items: Vec<(f32, f32)> = places.iter().map(|p| (p.1, p.2)).collect();
        if let Some(n) = k.focus(&items, y, at, self.scroll.view(i)) {
            self.set_focus(places[n].0);
            // The key placed the page: no scrolling to the item.
            self.reveal = false;
        }
    }

    /// `Enter` or a click on `it`.
    pub fn activate(&mut self, it: Item) -> Out {
        match it {
            Item::Player => self.play_now(),
            Item::More => self.toggle_desc(),
            Item::Chapter(i) => self.jump_chapter(i),
            Item::Comments => self.toggle_comments(),
            Item::Related(i) => {
                if let Some(c) = self.data.as_ref().and_then(|d| d.related.get(i)) {
                    return Out::Open(c.clone());
                }
            }
        }
        Out::None
    }

    /// `Yt::scroll_input` of this page. Returns the log lines.
    pub fn scroll_input(&mut self, ctx: &egui::Context, now: Instant, on: bool, t0: Option<Instant>) -> Vec<String> {
        self.scroll.input(ctx, now, on, t0)
    }

    /// Tests: the position and the target of column `i`.
    #[cfg(test)]
    pub fn scroll_at(&self, i: usize) -> (f32, f32) {
        (self.scroll.pos(i), self.scroll.target(i))
    }

    /// The scrolling stops where it is.
    pub fn halt(&mut self) {
        self.scroll.halt();
    }

    /// The page is scrolled down (the top bar is black, REQ-STY-002).
    pub fn scrolled(&self) -> bool {
        self.scroll.pos(LEFT) > 0.0
    }
}

/// A click in `r` (clipped to the column).
fn clicked(ui: &egui::Ui, r: Rect, clip: Rect, salt: (&'static str, usize)) -> Option<egui::Response> {
    let v = r.intersect(clip);
    if !v.is_positive() {
        return None;
    }
    Some(ui.interact(v, egui::Id::unique(("yt-watch", salt.0, salt.1)), Sense::click()))
}

/// The height and row count of `text` wrapped at `width`.
fn text_rows(ui: &egui::Ui, text: &str, size: f32, width: f32) -> usize {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), FontId::proportional(size), Color32::WHITE, width);
    job.wrap.break_anywhere = true;
    ui.fonts_mut(|f| f.layout_job(job)).rows.len()
}

type Tex<'a> = &'a mut dyn FnMut(&egui::Context, &str, &str) -> Option<TextureId>;

impl Watch {
    /// Draw the page in `area` (the main area of the YouTube tab) and apply the clicks.
    pub fn draw(&mut self, ui: &mut egui::Ui, area: Rect, now: Instant, tex: Tex) -> Out {
        self.view = area.size();
        let ctx = ui.ctx().clone();
        let p = ui.painter_at(area);
        let mut out = Out::None;
        let ring = self.keyed && !self.bar_focus;

        // The line with 返回.
        let back = Rect::from_min_size(Pos2::new(area.left() + st::PAD, area.top()), Vec2::new(96.0, st::WATCH_BACK_H));
        p.text(Pos2::new(back.left(), back.center().y), Align2::LEFT_CENTER, "‹ 返回", FontId::proportional(st::FONT_NAV - 2.0), st::NAV_TEXT);
        if clicked(ui, back, area, ("back", 0)).is_some_and(|r| r.clicked()) {
            return Out::Close;
        }
        let body = Rect::from_min_max(Pos2::new(area.left(), area.top() + st::WATCH_BACK_H), area.max);
        let right_w = if area.width() - 2.0 * st::PAD - st::WATCH_RIGHT_W - st::WATCH_COL_GAP < 360.0 { st::WATCH_RIGHT_NARROW } else { st::WATCH_RIGHT_W };
        let left = Rect::from_min_max(Pos2::new(area.left() + st::PAD, body.top()), Pos2::new((area.right() - st::PAD - right_w - st::WATCH_COL_GAP).max(area.left() + st::PAD + 120.0), body.bottom()));
        let right = Rect::from_min_max(Pos2::new(left.right() + st::WATCH_COL_GAP, body.top()), Pos2::new(area.right() - st::PAD, body.bottom()));

        self.scroll.place(LEFT, left, self.left_h, now);
        self.scroll.place(RIGHT, right, self.right_h, now);
        let key_dy = std::mem::take(&mut self.key_dy);
        if key_dy != 0.0 {
            self.scroll.key_to(LEFT, self.scroll.target(LEFT) + key_dy, now);
        }
        for (k, ring) in std::mem::take(&mut self.page_keys) {
            self.page_key(k, ring, &ctx, now);
        }
        self.places.clear();
        let (scroll, rscroll) = (self.scroll.pos(LEFT), self.scroll.pos(RIGHT));

        let mut hits: Vec<Item> = Vec::new();
        let mut focus_y = None;
        let mut want_more = None;

        // ---- the left column ----
        {
            let lp = ui.painter_at(left);
            let top0 = left.top() - scroll;
            let mut y = top0;
            let rel = |y: f32| y - top0;
            let font = |s: f32| FontId::proportional(s);

            // The player box (16:9).
            let ph = (left.width() * 9.0 / 16.0).round().min(st::WATCH_PLAYER_MAX_H).min((left.height() * st::WATCH_PLAYER_MAX_FRAC).round());
            let pw = (ph * 16.0 / 9.0).round().min(left.width());
            let player = Rect::from_min_size(Pos2::new(left.left(), y), Vec2::new(pw, ph));
            picture(&lp, player, tex(&ctx, &self.card.video_id, &self.card.thumbnail));
            if self.card.length_secs > 0 {
                badge(&lp, player, &length_text(self.card.length_secs));
            }
            if matches!(self.info, Info::Loading) {
                // The page is still loading: the mark sits in the corner, the play button stays.
                lp.text(Pos2::new(player.left() + 12.0, player.bottom() - 12.0), Align2::LEFT_BOTTOM, LOADING, font(st::WATCH_SMALL_FONT), Color32::WHITE);
            }
            let c = player.center();
            lp.circle_filled(c, 34.0, st::BADGE_BG);
            let tri = vec![Pos2::new(c.x - 11.0, c.y - 16.0), Pos2::new(c.x - 11.0, c.y + 16.0), Pos2::new(c.x + 19.0, c.y)];
            lp.add(Shape::convex_polygon(tri, Color32::WHITE, Stroke::NONE));
            if clicked(ui, player, left, ("player", 0)).is_some_and(|r| r.clicked()) {
                hits.push(Item::Player);
            }
            self.places.push((Item::Player, rel(player.top()), player.height()));
            if ring && self.focus == Item::Player {
                browse_home::focus_ring(&lp, player, st::RADIUS);
                focus_y = Some((rel(player.top()), rel(player.bottom())));
            }
            y += ph + 14.0;

            // Title, channel, views and age.
            y += paint_text(ui, &lp, Pos2::new(left.left(), y), &self.card.title, st::WATCH_TITLE_FONT, Color32::WHITE, left.width(), 2) + 6.0;
            let mut x = left.left();
            if !self.card.channel.is_empty() {
                let r = lp.text(Pos2::new(x, y), Align2::LEFT_TOP, &self.card.channel, font(st::WATCH_CHANNEL_FONT), Color32::WHITE);
                x = r.right() + 12.0;
            }
            if let Some(t) = stats_text(&self.card) {
                lp.text(Pos2::new(x, y), Align2::LEFT_TOP, t, font(st::FONT_META), st::TEXT_DIM);
            }
            y += 24.0 + st::WATCH_SECTION_GAP;

            // The description and the chapters.
            let pad = st::WATCH_BOX_PAD;
            let inner_w = (left.width() - 2.0 * pad).max(40.0);
            let box_top = y;
            let bg = lp.add(Shape::Noop);
            let mut iy = y + pad;
            let ix = left.left() + pad;
            let mut has_box = true;
            match self.info {
                Info::Loading => {
                    iy = skel_lines(ui, &lp, ix, iy, inner_w, 3) - skel::BAR_GAP;
                }
                Info::Failed(f) => {
                    let (t, hint) = f.text();
                    lp.text(Pos2::new(ix, iy), Align2::LEFT_TOP, t, font(st::WATCH_CHANNEL_FONT), Color32::WHITE);
                    iy += 24.0;
                    if !hint.is_empty() {
                        lp.text(Pos2::new(ix, iy), Align2::LEFT_TOP, hint, font(st::WATCH_TEXT_FONT), st::TEXT_DIM);
                        iy += 22.0;
                    }
                }
                Info::Ready => {
                    let (desc, chapters) = self.data.as_ref().map(|d| (d.description.clone(), d.chapters.clone())).unwrap_or_default();
                    has_box = !desc.trim().is_empty() || !chapters.is_empty();
                    if !desc.trim().is_empty() {
                        let rows = text_rows(ui, &desc, st::WATCH_TEXT_FONT, inner_w);
                        self.desc_rows = rows;
                        let show = if rows > st::WATCH_DESC_ROWS && !self.desc_open { st::WATCH_DESC_ROWS } else { rows };
                        self.desc_shown = show;
                        iy += paint_text(ui, &lp, Pos2::new(ix, iy), &desc, st::WATCH_TEXT_FONT, Color32::from_gray(225), inner_w, show) + 8.0;
                        if rows > st::WATCH_DESC_ROWS {
                            let label = if self.desc_open { "收合" } else { "更多" };
                            let r = lp.text(Pos2::new(ix, iy), Align2::LEFT_TOP, label, font(st::WATCH_TEXT_FONT), Color32::WHITE);
                            let hit = r.expand2(Vec2::new(10.0, 4.0));
                            if clicked(ui, hit, left, ("more", 0)).is_some_and(|r| r.clicked()) {
                                hits.push(Item::More);
                            }
                            self.places.push((Item::More, rel(hit.top()), hit.height()));
                            if ring && self.focus == Item::More {
                                browse_home::focus_ring(&lp, hit, 6.0);
                                focus_y = Some((rel(hit.top()), rel(hit.bottom())));
                            }
                            iy += 26.0;
                        }
                    } else {
                        self.desc_rows = 0;
                        self.desc_shown = 0;
                    }
                    if !chapters.is_empty() {
                        if !desc.trim().is_empty() {
                            iy += 10.0;
                        }
                        lp.text(Pos2::new(ix, iy), Align2::LEFT_TOP, "章節", font(st::WATCH_CHANNEL_FONT), Color32::WHITE);
                        iy += 28.0;
                        let cur = self.current_chapter();
                        for (i, c) in chapters.iter().enumerate() {
                            let r = Rect::from_min_size(Pos2::new(ix - 8.0, iy), Vec2::new(inner_w + 16.0, st::WATCH_CHAPTER_H));
                            let on = cur == Some(i);
                            if on {
                                lp.rect_filled(r, 8.0, st::NAV_SELECTED);
                            }
                            let col = if on { Color32::WHITE } else { st::NAV_TEXT };
                            lp.text(Pos2::new(ix, r.center().y), Align2::LEFT_CENTER, length_text(c.start_secs), font(st::FONT_META), col);
                            paint_text(ui, &lp, Pos2::new(ix + st::WATCH_CHAPTER_TIME_W, r.center().y - 9.0), &c.title, st::WATCH_TEXT_FONT, col, inner_w - st::WATCH_CHAPTER_TIME_W, 1);
                            if let Some(resp) = clicked(ui, r, left, ("chapter", i)) {
                                if resp.hovered() && !on {
                                    lp.rect_filled(r, 8.0, st::NAV_HOVER);
                                    lp.text(Pos2::new(ix, r.center().y), Align2::LEFT_CENTER, length_text(c.start_secs), font(st::FONT_META), Color32::WHITE);
                                }
                                if resp.clicked() {
                                    hits.push(Item::Chapter(i));
                                }
                            }
                            self.places.push((Item::Chapter(i), rel(r.top()), r.height()));
                            if ring && self.focus == Item::Chapter(i) {
                                browse_home::focus_ring(&lp, r, 8.0);
                                focus_y = Some((rel(r.top()), rel(r.bottom())));
                            }
                            iy += st::WATCH_CHAPTER_H;
                        }
                    }
                }
            }
            if has_box {
                iy += pad;
                lp.set(bg, Shape::rect_filled(Rect::from_min_max(Pos2::new(left.left(), box_top), Pos2::new(left.right(), iy)), st::WATCH_BOX_RADIUS, st::WATCH_BOX_BG));
                y = iy + st::WATCH_SECTION_GAP;
            } else {
                y = box_top;
            }

            // The comment row.
            let row = Rect::from_min_size(Pos2::new(left.left(), y), Vec2::new(left.width(), st::WATCH_COMMENTS_H));
            lp.rect_filled(row, st::WATCH_BOX_RADIUS, st::WATCH_BOX_BG);
            lp.text(Pos2::new(row.left() + pad, row.center().y), Align2::LEFT_CENTER, "留言", font(st::FONT_TITLE + 2.0), Color32::WHITE);
            lp.text(Pos2::new(row.right() - pad, row.center().y), Align2::RIGHT_CENTER, if self.c_open { "收合" } else { "展開" }, font(st::FONT_META), st::TEXT_DIM);
            if clicked(ui, row, left, ("comments", 0)).is_some_and(|r| r.clicked()) {
                hits.push(Item::Comments);
            }
            self.places.push((Item::Comments, rel(row.top()), row.height()));
            if ring && self.focus == Item::Comments {
                browse_home::focus_ring(&lp, row, st::WATCH_BOX_RADIUS);
                focus_y = Some((rel(row.top()), rel(row.bottom())));
            }
            y = row.bottom() + 14.0;
            if self.c_open {
                y = self.draw_comments(ui, &lp, left, y);
            }
            self.left_h = rel(y) + st::BOTTOM_PAD;
            if self.c_open
                && self.c_state == CState::Ready
                && !self.c_more
                && !self.c_more_failed
                && self.left_h > left.height() + 1.0
                && scroll + left.height() + st::WATCH_COMMENT_MORE >= self.left_h
            {
                want_more = self.c_next.clone();
            }
        }

        // ---- the right column ----
        {
            let rp = ui.painter_at(right);
            let top0 = right.top() - rscroll;
            let mut y = top0;
            rp.text(Pos2::new(right.left(), y), Align2::LEFT_TOP, "推薦影片", FontId::proportional(st::FONT_TITLE + 2.0), Color32::WHITE);
            y += 36.0;
            match (&self.info, self.data.as_ref()) {
                (Info::Loading, _) => {
                    let step = st::WATCH_REL_H + st::WATCH_REL_GAP;
                    for i in 0..SKEL_RELATED {
                        let top = y + i as f32 * step;
                        if top + step < right.top() || top > right.bottom() {
                            continue;
                        }
                        skel_box(ui, &rp, Rect::from_min_size(Pos2::new(right.left(), top), Vec2::new(st::WATCH_REL_W, st::WATCH_REL_H)), st::WATCH_REL_RADIUS);
                        let tx = right.left() + st::WATCH_REL_W + 12.0;
                        skel_lines(ui, &rp, tx, top, (right.right() - tx).max(40.0), 3);
                    }
                    y += SKEL_RELATED as f32 * step;
                }
                (Info::Failed(f), _) => {
                    let (t, hint) = f.text();
                    rp.text(Pos2::new(right.left(), y), Align2::LEFT_TOP, t, FontId::proportional(st::WATCH_TEXT_FONT), Color32::WHITE);
                    y += 22.0;
                    if !hint.is_empty() {
                        rp.text(Pos2::new(right.left(), y), Align2::LEFT_TOP, hint, FontId::proportional(st::FONT_META), st::TEXT_DIM);
                        y += 22.0;
                    }
                }
                (Info::Ready, Some(d)) if d.related.is_empty() => {
                    rp.text(Pos2::new(right.left(), y), Align2::LEFT_TOP, NO_RELATED, FontId::proportional(st::WATCH_TEXT_FONT), st::TEXT_DIM);
                    y += 24.0;
                }
                (Info::Ready, Some(d)) => {
                    let step = st::WATCH_REL_H + st::WATCH_REL_GAP;
                    for (i, c) in d.related.iter().enumerate() {
                        let top = y + i as f32 * step;
                        self.places.push((Item::Related(i), top - top0, st::WATCH_REL_H));
                        if ring && self.focus == Item::Related(i) {
                            // Also out of view: the reveal below brings it in.
                            focus_y = Some((top - top0, top - top0 + st::WATCH_REL_H));
                        }
                        if top + step < right.top() || top > right.bottom() {
                            continue;
                        }
                        let thumb = Rect::from_min_size(Pos2::new(right.left(), top), Vec2::new(st::WATCH_REL_W, st::WATCH_REL_H));
                        picture(&rp, thumb, tex(&ctx, &c.video_id, &c.thumbnail));
                        if c.length_secs > 0 {
                            badge(&rp, thumb, &length_text(c.length_secs));
                        }
                        let tx = thumb.right() + 12.0;
                        let tw = (right.right() - tx).max(40.0);
                        let mut ty = top;
                        ty += paint_text(ui, &rp, Pos2::new(tx, ty), &c.title, st::WATCH_TEXT_FONT, Color32::WHITE, tw, 2).max(20.0) + 3.0;
                        if !c.channel.is_empty() {
                            paint_text(ui, &rp, Pos2::new(tx, ty), &c.channel, st::WATCH_SMALL_FONT, st::TEXT_DIM, tw, 1);
                        }
                        ty += 18.0;
                        if let Some(t) = stats_text(c) {
                            paint_text(ui, &rp, Pos2::new(tx, ty), &t, st::WATCH_SMALL_FONT, st::TEXT_DIM, tw, 1);
                        }
                        let hit = Rect::from_min_size(Pos2::new(right.left(), top), Vec2::new(right.width(), st::WATCH_REL_H));
                        if let Some(resp) = clicked(ui, hit, right, ("related", i)) {
                            if resp.hovered() {
                                rp.rect_stroke(thumb, st::WATCH_REL_RADIUS, Stroke::new(1.0, st::TEXT_DIM), StrokeKind::Inside);
                            }
                            if resp.clicked() {
                                hits.push(Item::Related(i));
                            }
                        }
                        if ring && self.focus == Item::Related(i) {
                            browse_home::focus_ring(&rp, thumb, st::WATCH_REL_RADIUS);
                        }
                    }
                    y += d.related.len() as f32 * step;
                }
                (Info::Ready, None) => {}
            }
            self.right_h = (y - top0) + st::BOTTOM_PAD;
        }

        // A key moved the focus: its item, laid out above, comes into view (REQ-YT-111).
        if std::mem::take(&mut self.reveal)
            && let Some((top, bottom)) = focus_y
        {
            self.scroll.reveal(if matches!(self.focus, Item::Related(_)) { RIGHT } else { LEFT }, top, bottom, now);
        }
        self.scroll.end_frame(&ctx, now);
        if self.scroll.no_click() {
            hits.clear();
        }
        self.layout_line = Some(format!(
            "[ui] layout youtube watch info={} desc_rows={} shown={} chapters={} comments={} listed={} scroll={:.0}/{:.0}",
            match self.info {
                Info::Loading => "loading",
                Info::Ready => "ready",
                Info::Failed(f) => f.name(),
            },
            self.desc_rows,
            self.desc_shown,
            self.data.as_ref().map_or(0, |d| d.chapters.len()),
            if self.c_open { "open" } else { "closed" },
            self.c_list.len(),
            self.scroll.target(LEFT),
            self.scroll.target(RIGHT)
        ));
        if let Some(t) = want_more {
            self.request_comments(t, false);
        }
        for it in hits {
            self.keyed = false;
            self.focus = it;
            if !matches!(it, Item::Related(_)) {
                self.last_left = it;
            }
            let o = self.activate(it);
            if o != Out::None {
                out = o;
            }
        }
        out
    }

    /// The comments under the comment row, from `y`. Returns the y under them.
    fn draw_comments(&self, ui: &egui::Ui, lp: &egui::Painter, left: Rect, mut y: f32) -> f32 {
        let dim = |p: &egui::Painter, y: f32, t: &str| {
            p.text(Pos2::new(left.left() + 4.0, y), Align2::LEFT_TOP, t, FontId::proportional(st::WATCH_TEXT_FONT), st::TEXT_DIM);
        };
        let no_section = self.data.as_ref().is_some_and(|d| d.comments.is_none());
        match self.c_state {
            CState::Idle if no_section => {
                dim(lp, y, NO_COMMENTS);
                return y + 28.0;
            }
            CState::Idle | CState::Loading => {
                // Idle with the page data not here yet: the first request is on its way.
                if !matches!(self.info, Info::Failed(_)) {
                    for _ in 0..SKEL_COMMENTS {
                        y = skel_lines(ui, lp, left.left() + 4.0, y, left.width() - 8.0, 3);
                        y += st::WATCH_COMMENT_GAP - skel::BAR_GAP;
                    }
                }
                return y;
            }
            CState::Failed(f) => {
                let (t, hint) = f.text();
                lp.text(Pos2::new(left.left() + 4.0, y), Align2::LEFT_TOP, t, FontId::proportional(st::WATCH_TEXT_FONT), Color32::WHITE);
                y += 22.0;
                if !hint.is_empty() {
                    dim(lp, y, hint);
                    y += 22.0;
                }
                return y;
            }
            CState::Ready => {}
        }
        if self.c_list.is_empty() {
            dim(lp, y, NO_COMMENTS);
            return y + 28.0;
        }
        for c in &self.c_list {
            let r = lp.text(Pos2::new(left.left() + 4.0, y), Align2::LEFT_TOP, &c.author, FontId::proportional(st::FONT_META), Color32::WHITE);
            if !c.published.is_empty() {
                lp.text(Pos2::new(r.right() + 10.0, y), Align2::LEFT_TOP, &c.published, FontId::proportional(st::FONT_META), st::TEXT_DIM);
            }
            y += 22.0;
            y += paint_text(ui, lp, Pos2::new(left.left() + 4.0, y), &c.text, st::WATCH_TEXT_FONT, Color32::from_gray(225), left.width() - 8.0, usize::MAX) + 4.0;
            if !c.likes.is_empty() {
                lp.text(Pos2::new(left.left() + 4.0, y), Align2::LEFT_TOP, format!("讚 {}", c.likes), FontId::proportional(st::WATCH_SMALL_FONT), st::TEXT_DIM);
                y += 18.0;
            }
            y += st::WATCH_COMMENT_GAP;
        }
        if self.c_more {
            dim(lp, y, LOADING);
            y += 28.0;
        } else if self.c_more_failed {
            dim(lp, y, MORE_FAILED);
            y += 28.0;
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browse_youtube::{FakeYt, Page, Yt, YtPlaylist};
    use crate::youtube_catalog::{Continuation, Error};
    use std::path::PathBuf;
    use std::sync::Mutex;

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse")
    }

    /// The fake with a list of the calls it got.
    struct Spy {
        inner: FakeYt,
        calls: Mutex<Vec<String>>,
    }

    impl Spy {
        fn new(state: Option<&str>) -> Arc<Spy> {
            Arc::new(Spy { inner: FakeYt::load(&fixtures()).expect("fixture has the YouTube fake").with_state(state), calls: Mutex::new(Vec::new()) })
        }
        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
        fn note(&self, s: impl Into<String>) {
            self.calls.lock().unwrap().push(s.into());
        }
    }

    impl YtSource for Spy {
        fn home(&self) -> Res<Page> {
            self.note("home");
            self.inner.home()
        }
        fn subscriptions(&self) -> Res<Page> {
            self.note("subscriptions");
            self.inner.subscriptions()
        }
        fn playlists(&self) -> Res<Vec<YtPlaylist>> {
            self.note("playlists");
            self.inner.playlists()
        }
        fn playlist(&self, id: &str) -> Res<Page> {
            self.note(format!("playlist:{id}"));
            self.inner.playlist(id)
        }
        fn search(&self, term: &str) -> Res<Page> {
            self.note("search");
            self.inner.search(term)
        }
        fn more(&self, next: &Continuation) -> Res<Page> {
            self.note(format!("more:{}", next.token));
            self.inner.more(next)
        }
        fn watch(&self, id: &str) -> Res<WatchData> {
            self.note(format!("watch:{id}"));
            self.inner.watch(id)
        }
        fn comments(&self, token: &str) -> Res<CommentsData> {
            self.note(format!("comments:{token}"));
            self.inner.comments(token)
        }
    }

    fn card(id: &str) -> YtCard {
        YtCard { video_id: id.into(), title: format!("標題 {id}"), channel: "頻道甲".into(), length_secs: 600, thumbnail: "x.png".into(), views: Some("3 萬次觀看".into()), published: Some("2 天前".into()), summary: None, resume_secs: None, progress_pct: None }
    }

    fn open(id: &str, state: Option<&str>) -> (Watch, Arc<Spy>) {
        open_card_in(card(id), state)
    }

    fn open_card(c: YtCard) -> (Watch, Arc<Spy>) {
        open_card_in(c, None)
    }

    fn open_card_in(c: YtCard, state: Option<&str>) -> (Watch, Arc<Spy>) {
        let spy = Spy::new(state);
        let mut w = Watch::open(spy.clone(), Arc::new(|| {}), false, c);
        w.poll();
        (w, spy)
    }

    /// Draw the page in a window of `w` x `h`; the text of the frame and what the page returned.
    fn draw(w: &mut Watch, width: f32, height: f32) -> (Vec<String>, Out) {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height));
        let mut out = Out::None;
        let mut full = egui::Context::default().run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            out = w.draw(ui, screen, Instant::now(), &mut |_, _, _| None);
        });
        full.textures_delta.clear();
        fn texts(s: &Shape, v: &mut Vec<String>) {
            match s {
                Shape::Text(t) => v.push(t.galley.text().to_string()),
                Shape::Vec(l) => l.iter().for_each(|x| texts(x, v)),
                _ => {}
            }
        }
        let mut v = Vec::new();
        full.shapes.iter().for_each(|c| texts(&c.shape, &mut v));
        (v, out)
    }

    /// Two frames: the first one measures the page.
    fn settle(w: &mut Watch) -> Vec<String> {
        draw(w, 1280.0, 720.0);
        draw(w, 1280.0, 720.0).0
    }

    fn has(texts: &[String], t: &str) -> bool {
        texts.iter().any(|x| x == t)
    }

    /// A source whose `watch` waits for a go (the reply is held), to see the loading frames.
    struct Gate {
        inner: FakeYt,
        calls: Mutex<Vec<String>>,
        go: Mutex<Receiver<()>>,
    }

    impl YtSource for Gate {
        fn home(&self) -> Res<Page> {
            self.inner.home()
        }
        fn subscriptions(&self) -> Res<Page> {
            self.inner.subscriptions()
        }
        fn playlists(&self) -> Res<Vec<YtPlaylist>> {
            self.inner.playlists()
        }
        fn playlist(&self, id: &str) -> Res<Page> {
            self.inner.playlist(id)
        }
        fn search(&self, term: &str) -> Res<Page> {
            self.inner.search(term)
        }
        fn more(&self, next: &Continuation) -> Res<Page> {
            self.inner.more(next)
        }
        fn watch(&self, id: &str) -> Res<WatchData> {
            self.calls.lock().unwrap().push(format!("watch:{id}"));
            let _ = self.go.lock().unwrap().recv();
            self.inner.watch(id)
        }
        fn comments(&self, token: &str) -> Res<CommentsData> {
            self.calls.lock().unwrap().push(format!("comments:{token}"));
            let _ = self.go.lock().unwrap().recv();
            self.inner.comments(token)
        }
    }

    #[test]
    fn the_first_frame_has_title_and_channel_with_skeletons_then_the_answer_replaces_them() {
        // REQ-YT-104: the `watch` reply is held; the first frame still has the card's text.
        let (go_tx, go_rx) = channel();
        let gate = Arc::new(Gate { inner: FakeYt::load(&fixtures()).expect("fixture has the YouTube fake"), calls: Mutex::new(Vec::new()), go: Mutex::new(go_rx) });
        let mut w = Watch::open(gate.clone(), Arc::new(|| {}), true, card("vid-001"));
        let t = settle(&mut w);
        assert_eq!(w.info, Info::Loading);
        for want in ["標題 vid-001", "頻道甲", "推薦影片", "留言"] {
            assert!(has(&t, want), "{want} in {t:?}");
        }
        assert!(has(&t, LOADING), "the loading mark of the player box");
        assert!(!t.iter().any(|x| x.starts_with("說明第 1 行")), "no description yet");
        // No related card yet.
        assert!(!has(&t, "在山城用柴火煮一鍋湯") && !has(&t, "三十分鐘做完的夜市小吃"));
        // The load thread sends the request: on a busy machine it can be later than the first frame.
        for _ in 0..200 {
            if !gate.calls.lock().unwrap().is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        // Only the watch request was sent (REQ-YT-105); the player was not asked for.
        assert_eq!(gate.calls.lock().unwrap().clone(), ["watch:vid-001"]);
        assert!(!w.wants_play());
        // The answer comes: the page is filled without the player.
        go_tx.send(()).unwrap();
        for _ in 0..200 {
            if w.poll() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(w.info, Info::Ready);
        let t = settle(&mut w);
        assert!(t.iter().any(|x| x.starts_with("說明第 1 行")), "the description: {t:?}");
        assert!(!has(&t, LOADING));
    }

    #[test]
    fn the_comments_show_three_skeleton_rows_while_they_load() {
        let (go_tx, go_rx) = channel();
        let gate = Arc::new(Gate { inner: FakeYt::load(&fixtures()).expect("fixture has the YouTube fake"), calls: Mutex::new(Vec::new()), go: Mutex::new(go_rx) });
        let mut w = Watch::open(gate.clone(), Arc::new(|| {}), true, card("vid-001"));
        go_tx.send(()).unwrap();
        for _ in 0..200 {
            if w.poll() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        w.toggle_comments();
        assert_eq!(w.c_state, CState::Loading);
        // The reply is held: no "載入中…" text and no comment, only the bars.
        let t = settle(&mut w);
        assert!(!has(&t, LOADING));
        assert!(!has(&t, NO_COMMENTS));
        assert_eq!(w.c_requests, 1);
        go_tx.send(()).unwrap();
        for _ in 0..200 {
            if w.poll() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(w.c_state, CState::Ready);
        assert!(!w.c_list.is_empty());
    }

    #[test]
    fn opening_asks_for_the_page_data_and_for_no_comment() {
        let (w, spy) = open("vid-001", None);
        assert_eq!(spy.calls(), ["watch:vid-001"]);
        assert_eq!(w.info, Info::Ready);
        assert_eq!(w.c_requests, 0);
        assert_eq!(w.c_state, CState::Idle);
    }

    #[test]
    fn layout_has_the_six_areas_and_no_subscribe_or_playlist_button() {
        let (mut w, _) = open("vid-001", None);
        let t = settle(&mut w);
        for want in ["標題 vid-001", "頻道甲", "章節", "留言", "推薦影片"] {
            assert!(has(&t, want), "{want} in {t:?}");
        }
        assert!(t.iter().any(|x| x.starts_with("說明第 1 行")), "the description");
        // The related column has the cards of the answer.
        assert!(has(&t, "在山城用柴火煮一鍋湯") || has(&t, "三十分鐘做完的夜市小吃"), "related titles: {t:?}");
        for no in ["訂閱", "加入清單", "加入播放清單"] {
            assert!(!t.iter().any(|x| x.contains(no)), "no {no}");
        }
        // No input field: no text edit in the frame, and the comment row only toggles.
        assert!(!t.iter().any(|x| x.contains("留言…") || x.contains("新增留言")));
    }

    #[test]
    fn pressing_a_related_video_opens_its_page() {
        let spy = Spy::new(None);
        let mut y = Yt::new(spy.clone(), Arc::new(|| {})).sync();
        y.enter();
        y.poll();
        y.activate(0);
        y.poll();
        let w = y.watch.as_ref().expect("the watch page");
        assert_eq!(w.card.video_id, "vid-001");
        assert_eq!(y.opened.as_deref(), Some("vid-001"));
        let first = w.data.as_ref().unwrap().related[0].video_id.clone();
        // `→` to the right column, `Enter` on the first video.
        y.key(Key::Right);
        y.key(Key::Enter);
        y.poll();
        let w = y.watch.as_ref().expect("the page of the other video");
        assert_eq!(w.card.video_id, first);
        assert!(spy.calls().contains(&format!("watch:{first}")));
        // `Esc` leaves the page: the cards are shown again.
        y.key(Key::Esc);
        assert!(y.watch.is_none());
    }

    fn chapter_texts(t: &[String]) -> Vec<String> {
        t.iter().filter(|x| ["開場", "準備材料", "開始動手", "完成與心得"].contains(&x.as_str())).cloned().collect()
    }

    #[test]
    fn chapters_follow_the_answer_and_the_position() {
        let (mut w, _) = open("vid-001", None);
        let ch = w.data.as_ref().unwrap().chapters.clone();
        assert_eq!(ch.iter().map(|c| (c.start_secs, c.title.as_str())).collect::<Vec<_>>(), [(0, "開場"), (130, "準備材料"), (420, "開始動手"), (1260, "完成與心得")]);
        let t = settle(&mut w);
        assert_eq!(chapter_texts(&t), ["開場", "準備材料", "開始動手", "完成與心得"]);
        assert!(has(&t, "2:10") && has(&t, "21:00"), "the start times: {t:?}");
        // The first one at the start; the position inside the second one marks the second.
        assert_eq!(w.current_chapter(), Some(0));
        w.set_position(200.0);
        assert_eq!(w.current_chapter(), Some(1));
        w.set_position(420.0);
        assert_eq!(w.current_chapter(), Some(2));
        w.set_position(5000.0);
        assert_eq!(w.current_chapter(), Some(3));
    }

    #[test]
    fn a_card_position_sets_the_start_and_the_end_zone_does_not() {
        let at = |resume: Option<u64>| {
            let c = YtCard { length_secs: 797, resume_secs: resume, ..card("vid-001") };
            let (mut w, _) = open_card(c);
            w.activate(Item::Player);
            w.take_play()
        };
        assert_eq!(at(Some(430)), Some(("vid-001".to_string(), 430)));
        assert_eq!(at(None), Some(("vid-001".to_string(), 0)));
        assert_eq!(at(Some(794)), Some(("vid-001".to_string(), 0)));
        assert_eq!(at(Some(792)), Some(("vid-001".to_string(), 792)));
    }

    #[test]
    fn pressing_a_chapter_sets_the_position_and_asks_the_player() {
        let (mut w, _) = open("vid-001", None);
        settle(&mut w);
        w.activate(Item::Chapter(2));
        assert_eq!(w.pos, 420.0);
        assert_eq!(w.current_chapter(), Some(2));
        assert_eq!(w.take_play(), Some(("vid-001".to_string(), 420)));
        assert_eq!(w.take_play(), None, "once");
        // The play button starts from the position.
        w.activate(Item::Player);
        assert_eq!(w.take_play(), Some(("vid-001".to_string(), 420)));
    }

    #[test]
    fn a_video_without_chapters_has_no_chapter_area() {
        let (mut w, _) = open("vid-002", None);
        assert!(w.data.as_ref().unwrap().chapters.is_empty());
        let t = settle(&mut w);
        assert!(!has(&t, "章節"));
        assert_eq!(w.current_chapter(), None);
        assert!(w.left_items().iter().all(|i| !matches!(i, Item::Chapter(_))));
    }

    #[test]
    fn a_long_description_folds_after_3_rows() {
        let (mut w, _) = open("vid-001", None);
        let t = settle(&mut w);
        assert_eq!((w.desc_rows, w.desc_shown), (10, 3));
        assert!(has(&t, "更多") && !has(&t, "收合"));
        assert!(w.left_items().contains(&Item::More));
        w.activate(Item::More);
        let t = settle(&mut w);
        assert_eq!((w.desc_rows, w.desc_shown), (10, 10));
        assert!(has(&t, "收合") && !has(&t, "更多"));
        w.activate(Item::More);
        settle(&mut w);
        assert_eq!(w.desc_shown, 3);
    }

    #[test]
    fn a_short_description_has_no_more_button() {
        let (mut w, _) = open("vid-002", None);
        let t = settle(&mut w);
        assert_eq!((w.desc_rows, w.desc_shown), (2, 2));
        assert!(!has(&t, "更多"));
        assert!(!w.left_items().contains(&Item::More));
        // The key does nothing.
        w.activate(Item::More);
        assert!(!w.desc_open);
    }

    #[test]
    fn a_link_is_only_text() {
        // The default answer has a link in its description: the text is drawn, nothing opens.
        let (mut w, spy) = open("vid-077", None);
        let t = settle(&mut w);
        assert!(t.iter().any(|x| x.contains("https://example.com/a")));
        let before = spy.calls().len();
        // A click or `Enter` on the description sends no request and returns nothing to open.
        assert_eq!(w.activate(Item::More), Out::None);
        assert_eq!(spy.calls().len(), before);
    }

    #[test]
    fn comments_are_asked_for_when_opened_once() {
        let (mut w, spy) = open("vid-001", None);
        let t = settle(&mut w);
        assert!(has(&t, "留言") && has(&t, "展開"));
        assert_eq!(w.c_requests, 0, "closed: no request");
        assert_eq!(spy.calls(), ["watch:vid-001"]);
        // Open: one request with the token of the answer.
        w.activate(Item::Comments);
        assert_eq!(spy.calls(), ["watch:vid-001", "comments:c1"]);
        w.poll();
        assert_eq!(w.c_state, CState::Ready);
        assert_eq!(w.c_list.len(), 8);
        let t = settle(&mut w);
        assert!(has(&t, "@觀眾01") && has(&t, "收合"));
        // Close and open again: the same comments, no request.
        w.activate(Item::Comments);
        assert!(!w.c_open);
        let t = settle(&mut w);
        assert!(!has(&t, "@觀眾01"));
        w.activate(Item::Comments);
        assert_eq!(w.c_requests, 1);
        assert_eq!(spy.calls().iter().filter(|c| c.starts_with("comments:")).count(), 1);
        assert_eq!(w.c_list.len(), 8);
    }

    #[test]
    fn the_end_of_the_comments_asks_for_the_next_page_with_its_token() {
        let (mut w, spy) = open("vid-001", None);
        w.activate(Item::Comments);
        w.poll();
        // A small window: the comments are taller than it.
        draw(&mut w, 1000.0, 400.0);
        draw(&mut w, 1000.0, 400.0);
        assert_eq!(w.c_requests, 1, "not at the end: no request");
        w.scroll.jump_end(LEFT);
        draw(&mut w, 1000.0, 400.0);
        assert_eq!(spy.calls().last().map(String::as_str), Some("comments:c2"));
        assert_eq!(w.c_requests, 2);
        w.poll();
        assert_eq!(w.c_list.len(), 13);
        // The last page has no token: nothing more is sent at the end.
        draw(&mut w, 1000.0, 400.0);
        w.scroll.jump_end(LEFT);
        draw(&mut w, 1000.0, 400.0);
        draw(&mut w, 1000.0, 400.0);
        assert_eq!(w.c_requests, 2);
        assert!(w.c_next.is_none());
        // Only the watch and comment calls were made (the `next` path of the catalog).
        assert!(spy.calls().iter().all(|c| c.starts_with("watch:") || c.starts_with("comments:")), "{:?}", spy.calls());
    }

    #[test]
    fn no_comment_token_means_no_request() {
        let (mut w, spy) = open("vid-002", None);
        w.activate(Item::Comments);
        let t = settle(&mut w);
        assert!(has(&t, NO_COMMENTS));
        assert_eq!(w.c_requests, 0);
        assert_eq!(spy.calls(), ["watch:vid-002"]);
    }

    #[test]
    fn leaving_the_page_drops_the_comments() {
        let spy = Spy::new(None);
        let mut y = Yt::new(spy.clone(), Arc::new(|| {})).sync();
        y.enter();
        y.poll();
        y.activate(0);
        y.watch.as_mut().unwrap().activate(Item::Comments);
        y.poll();
        assert_eq!(y.watch.as_ref().unwrap().c_list.len(), 8);
        y.key(Key::Esc);
        assert!(y.watch.is_none());
        // The same video again: nothing is kept, the comments are asked for again when opened.
        y.activate(0);
        let w = y.watch.as_ref().unwrap();
        assert!(w.c_list.is_empty() && !w.c_open && w.c_requests == 0);
        // Leaving the tab drops the page too.
        y.leave();
        assert!(y.watch.is_none());
    }

    #[test]
    fn the_states_of_a_failed_page() {
        for (state, text) in [("notlogged", "登入後可用"), ("notinstalled", "YouTube 元件沒有安裝"), ("protocol", "服務協定改變"), ("network", "無法連線 YouTube")] {
            let (mut w, spy) = open("vid-001", Some(state));
            assert!(matches!(w.info, Info::Failed(_)), "{state}");
            let t = settle(&mut w);
            assert!(has(&t, text), "{state}: {t:?}");
            // The title, the channel and the comment row are still there; nothing panics.
            assert!(has(&t, "標題 vid-001") && has(&t, "留言"));
            w.activate(Item::Comments);
            settle(&mut w);
            assert_eq!(spy.calls(), ["watch:vid-001"], "no comment request without the page data");
        }
    }

    #[test]
    fn f5_asks_the_page_again() {
        let spy = Spy::new(Some("network"));
        let mut w = Watch::open(spy.clone(), Arc::new(|| {}), false, card("vid-001"));
        w.poll();
        assert!(matches!(w.info, Info::Failed(_)));
        w.key(Key::Retry);
        w.poll();
        assert_eq!(spy.calls(), ["watch:vid-001", "watch:vid-001"]);
    }

    /// A source with no related video and one comment page that fails.
    struct Odd {
        comments: Res<CommentsData>,
    }

    impl YtSource for Odd {
        fn home(&self) -> Res<Page> {
            Err(Error::Network)
        }
        fn subscriptions(&self) -> Res<Page> {
            Err(Error::Network)
        }
        fn playlists(&self) -> Res<Vec<YtPlaylist>> {
            Err(Error::Network)
        }
        fn playlist(&self, _: &str) -> Res<Page> {
            Err(Error::Network)
        }
        fn search(&self, _: &str) -> Res<Page> {
            Err(Error::Network)
        }
        fn more(&self, _: &Continuation) -> Res<Page> {
            Err(Error::Network)
        }
        fn watch(&self, _: &str) -> Res<WatchData> {
            Ok(WatchData { description: String::new(), chapters: Vec::new(), related: Vec::new(), comments: Some("t".into()), playlist: None })
        }
        fn comments(&self, _: &str) -> Res<CommentsData> {
            match &self.comments {
                Ok(c) => Ok(c.clone()),
                Err(Error::Network) => Err(Error::Network),
                Err(_) => Err(Error::ProtocolChanged("comment".into())),
            }
        }
    }

    #[test]
    fn no_related_video_and_a_failed_comment_page() {
        let mut w = Watch::open(Arc::new(Odd { comments: Err(Error::ProtocolChanged("x".into())) }), Arc::new(|| {}), false, card("v"));
        w.poll();
        let t = settle(&mut w);
        assert!(has(&t, NO_RELATED), "{t:?}");
        // No description and no chapter: no box, no 更多.
        assert!(!has(&t, "更多") && !has(&t, "章節"));
        w.activate(Item::Comments);
        w.poll();
        assert_eq!(w.c_state, CState::Failed(Fail::Protocol));
        let t = settle(&mut w);
        assert!(has(&t, "服務協定改變"), "{t:?}");
        // F5 asks for the first page again.
        w.key(Key::Retry);
        assert_eq!(w.c_requests, 2);
    }

    #[test]
    fn keys_walk_the_left_column_then_the_right_one() {
        let (mut w, _) = open("vid-001", None);
        settle(&mut w);
        assert_eq!(w.focus, Item::Player);
        for want in [Item::More, Item::Chapter(0), Item::Chapter(1), Item::Chapter(2), Item::Chapter(3), Item::Comments] {
            assert_eq!(w.key(Key::Down), Out::None);
            assert_eq!(w.focus, want);
        }
        assert_eq!(w.key(Key::Right), Out::None);
        assert_eq!(w.focus, Item::Related(0));
        w.key(Key::Down);
        assert_eq!(w.focus, Item::Related(1));
        w.key(Key::Left);
        assert_eq!(w.focus, Item::Comments, "back to the last item of the left column");
        w.key(Key::Right);
        w.key(Key::Up);
        assert_eq!(w.key(Key::Up), Out::Bar, "up from the first item goes to the top bar");
        assert_eq!(w.key(Key::Esc), Out::Close);
    }

    #[test]
    fn related_cards_show_views_and_age_when_the_answer_has_them() {
        let (w, _) = open("vid-001", None);
        let rel = &w.data.as_ref().unwrap().related;
        assert_eq!(rel.len(), 20);
        assert_eq!(rel[0].video_id, "vid-020");
        assert!(rel.iter().any(|c| c.views.is_some()) && rel.iter().any(|c| c.views.is_none()));
    }
}
