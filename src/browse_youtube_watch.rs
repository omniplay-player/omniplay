//! The YouTube watch page of the browse window, laid out as the web page (Y-WATCH-WEB-LAYOUT,
//! REQ-YT-066 to 069, `docs/design/Y-WATCH-WEB-LAYOUT.md`).
//!
//! - The page covers the main area of the YouTube tab. Left column: the player box, the title,
//!   the channel, the description box (chapters in it when it is open), the comments. Right
//!   column: the recommended videos. Read only: 已訂閱 is a mark, there is no input field,
//!   nothing is written.
//! - Data: `YtSource::watch_full` once when the page opens and `YtSource::comments` when the
//!   comments come near the view, at the end of the list for the next page, and once for another
//!   sort order. A request runs on a thread of its own; its reply is `poll`ed. A reply of an
//!   older request, or of a page that was left, is dropped.
//! - The page owns what it loaded. Leaving the page (or opening another video) drops it all,
//!   comments included.
//! - Playing: the page only asks (`Watch::take_play`: video id and start second). The window
//!   starts the player. The position that the chapters follow comes from `Yt::stopped`.
//!   A chapter or a timestamp of the video that plays is a jump in it (`take_jump`).
//! - A #tag only leaves its search term (`Watch::take_search`) and a log line.
//! - While an ad plays before or in the video (`set_ad`, told by the window) the description is
//!   folded, the comments are only their heading, and no timestamp is a link (REQ-YT-070).
//! - Logs: `youtube watch ...` and `youtube comments ...` lines; never a cookie or an address.
//! - `NFVIEW_UI_LAYOUT=1`: the `[ui] layout youtube watch` line has `focus=<item>` (`-`: the top
//!   bar has the focus), and each 更多, sort order, chapter card and timestamp has a line
//!   `[ui] layout youtube watch item=<item> rect=<x>,<y>,<w>,<h> visible=<yes|no>`. The places
//!   are the ones in the window when the scrolling is over. `desc_drawn=` (rows),
//!   `chapters_drawn=`, `comments_drawn=`, `ad_suffix=` (the title has `AFTER_AD`) and
//!   `stamps_active=` (a timestamp is a link) are what the draw painted (`Drawn`), so they change
//!   in an ad; `shown=`, `chapters=` and `listed=` do not tell that. Only names (`Item::log_name`) and
//!   numbers: no title, text, channel or video id.

use crate::browse_home;
use crate::browse_pagekeys::PageKey;
use crate::browse_youtube::{yscroll::Scroll, skel, badge, card_colors, length_text, name_link, picture, progress_bar, shade, shown_cards, stats_line, Fail, Key, Res, YtCard, YtSource, LOADING};
use crate::settings::MembersOnly;
use crate::theme::youtube as st;
use crate::youtube_catalog::{text_parts, Chapter, Comment, PlaylistItem, PlaylistPos, TextPart, WatchMeta};
use crate::youtube_resume::Positions;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextureId, Vec2};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Instant;

/// The mark of a channel that the account has subscribed to.
pub const SUBSCRIBED: &str = "已訂閱";
/// The text of the comment section when the video has no comment section.
pub const NO_COMMENTS: &str = "沒有留言";
/// The text of the related column when the answer has no video.
pub const NO_RELATED: &str = "沒有推薦影片";
/// The line of a comment page that failed after the first one.
pub const MORE_FAILED: &str = "無法載入更多留言，按 F5 重試";
/// After the title while an ad plays (REQ-YT-070).
pub const AFTER_AD: &str = "（廣告後開始）";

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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    Player,
    /// The picture and the name of the channel, when its page is known (REQ-YT-170 (a)).
    Channel,
    /// A #tag of the description box.
    Tag(usize),
    /// A timestamp of the description: its index in `WatchMeta::description`.
    Time(usize),
    /// A chapter card of the open description box.
    Chapter(usize),
    /// 更多 / 收起 of the description box.
    More,
    /// The heading of the comments.
    Comments,
    /// An entry of the sort menu of the comments.
    Sort(usize),
    /// A timestamp of a comment: the comment and the index in its `text_parts`.
    CommentTime(usize, usize),
    /// 更多 / 收起 of a comment.
    CommentMore(usize),
    /// A recommended video.
    Related(usize),
    /// The channel name of a recommended video: for the pointer only, it never has the focus.
    RelatedChannel(usize),
}

impl Item {
    /// The name in the layout log, with the index of the item: `more`, `chapter#2`.
    fn log_name(self) -> String {
        match self {
            Item::Player => "player".into(),
            Item::Channel => "channel".into(),
            Item::Tag(i) => format!("tag#{i}"),
            Item::Time(k) => format!("timestamp#{k}"),
            Item::Chapter(i) => format!("chapter#{i}"),
            Item::More => "more".into(),
            Item::Comments => "comment".into(),
            Item::Sort(i) => format!("sort#{i}"),
            Item::CommentTime(i, k) => format!("comment-timestamp#{i}.{k}"),
            Item::CommentMore(i) => format!("comment-more#{i}"),
            Item::Related(i) => format!("related#{i}"),
            Item::RelatedChannel(i) => format!("related-channel#{i}"),
        }
    }

    /// The layout log has a line with its rectangle.
    fn logs_rect(self) -> bool {
        matches!(self, Item::More | Item::Sort(_) | Item::Chapter(_) | Item::Time(_) | Item::CommentTime(..) | Item::CommentMore(_))
    }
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
    /// The page of a channel: its id and name.
    Channel(String, String),
}

enum Reply {
    Info { rev: u64, res: Box<Res<(WatchData, WatchMeta)>> },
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
    /// The texts of the web layout, from the same answer. Empty before it.
    pub meta: WatchMeta,
    /// Every recommended video of the answer; `data` has the ones that are shown.
    related_all: Vec<YtCard>,
    /// How the members-only videos are shown (REQ-YT-191).
    members_only: MembersOnly,
    info_rev: u64,
    /// 更多 was pressed.
    pub desc_open: bool,
    /// The rows of the description at the last draw, and the rows that were shown.
    pub desc_rows: usize,
    pub desc_shown: usize,
    /// The playing position in seconds, as the window told (`Yt::stopped`) or a chapter set it.
    pub pos: f64,
    /// The stop positions of this run (REQ-YT-163).
    positions: Positions,
    pub c_state: CState,
    pub c_list: Vec<Comment>,
    c_next: Option<String>,
    /// The sort order that was picked. None: the one of the answer.
    c_sort: Option<usize>,
    /// The other orders that were loaded: the comments, the next token, `c_more_failed`. What
    /// came is not asked for again; a failed next page still waits for F5.
    c_kept: HashMap<usize, (Vec<Comment>, Option<String>, bool)>,
    /// The long comments that are open.
    c_full: HashSet<usize>,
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
    /// `↓` in the comments: points to scroll the left column at the next draw.
    key_dy: f32,
    /// The page keys for the next draw, and whether the focus ring was shown (`page_key`).
    page_keys: Vec<(PageKey, bool)>,
    /// Each item with its top and height in its column, from the last draw.
    places: Vec<(Item, f32, f32)>,
    reveal: bool,
    play: Option<(String, u32)>,
    /// `play` came from a chapter or a timestamp, not from the play button: `pos` before it.
    jump: Option<f64>,
    /// An ad of this video plays (`set_ad`).
    ad: bool,
    search: Option<String>,
    pub logs: Vec<String>,
    /// The layout log of the last draw: the line of the page, then the ones of the items.
    pub layout_line: Option<String>,
    /// `NFVIEW_UI_LAYOUT=1`: `layout_line` has the lines of the items.
    layout_log: bool,
}

/// Second `s` is in a video of `length` seconds (0: not known).
fn in_video(length: u64, s: u64) -> bool {
    length == 0 || s <= length
}

impl Watch {
    /// Open the watch page of `card`: asks for the page data at once, for no comment.
    pub fn open(source: Arc<dyn YtSource>, wake: Arc<dyn Fn() + Send + Sync>, threads: bool, card: YtCard) -> Watch {
        Watch::open_in(source, wake, threads, card, None, None, Positions::default())
    }

    /// `open` of a video of the playlist `list`. `plist`: the panel of the video before, kept
    /// until this video's own answer comes (REQ-YT-092). `positions`: the ones of this run.
    pub fn open_in(source: Arc<dyn YtSource>, wake: Arc<dyn Fn() + Send + Sync>, threads: bool, card: YtCard, list: Option<String>, plist: Option<PlaylistPos>, positions: Positions) -> Watch {
        let (tx, rx) = channel();
        let members_only = source.members_only();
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
            meta: WatchMeta::default(),
            related_all: Vec::new(),
            members_only,
            info_rev: 0,
            desc_open: false,
            desc_rows: 0,
            desc_shown: 0,
            pos: 0.0,
            positions,
            c_state: CState::Idle,
            c_list: Vec::new(),
            c_next: None,
            c_sort: None,
            c_kept: HashMap::new(),
            c_full: HashSet::new(),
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
            jump: None,
            ad: false,
            search: None,
            logs: Vec::new(),
            layout_line: None,
            layout_log: std::env::var("NFVIEW_UI_LAYOUT").is_ok_and(|v| v == "1"),
        };
        w.logs.push(format!("youtube open video={}", w.card.video_id));
        w.pos = w.positions.start_secs(&w.card.video_id, w.card.served());
        if w.pos >= 1.0 {
            w.logs.push(format!("youtube resume start={}", w.pos as u64));
        }
        w.request_info();
        w
    }

    /// The choice changed (REQ-YT-191): the recommended videos are shown again, with no request.
    pub fn set_members_only(&mut self, mode: MembersOnly) {
        self.members_only = mode;
        if let Some(d) = self.data.as_mut() {
            d.related = shown_cards(&self.related_all, mode);
        }
        if matches!(self.focus, Item::Related(_) | Item::RelatedChannel(_)) {
            self.focus = self.last_left;
        }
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
            let res = source.watch_full(&id, list.as_deref());
            let _ = tx.send(Reply::Info { rev, res: Box::new(res) });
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
                    match *res {
                        Ok((mut d, mut meta)) => {
                            self.logs.push(format!("youtube watch reply chapters={} related={} comments={}", d.chapters.len(), d.related.len(), d.comments.is_some()));
                            if d.playlist.is_some() {
                                self.plist = d.playlist.clone();
                            }
                            if meta.description.is_empty() {
                                meta.description = text_parts(&d.description);
                            }
                            self.related_all = std::mem::take(&mut d.related);
                            d.related = shown_cards(&self.related_all, self.members_only);
                            self.data = Some(d);
                            self.meta = meta;
                            self.info = Info::Ready;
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

    /// The index of the shown sort order. None: no sort menu.
    fn sort(&self) -> Option<usize> {
        self.c_sort.or_else(|| self.meta.comment_sorts.iter().position(|s| s.selected))
    }

    /// The token of the first comment page of the shown order.
    fn first_token(&self) -> Option<String> {
        match self.c_sort {
            Some(i) => self.meta.comment_sorts.get(i).map(|s| s.token.clone()),
            None => self.data.as_ref()?.comments.clone(),
        }
    }

    /// Nothing was asked for and the token is there: the first comment request.
    fn ask_first_comments(&mut self) {
        if self.c_state == CState::Idle
            && let Some(t) = self.first_token()
        {
            self.request_comments(t, true);
        }
    }

    /// Sort order `i` was picked: its first page is asked for with its own token. An order that
    /// was loaded before is shown again without a request (REQ-YT-069 (b)).
    fn pick_sort(&mut self, i: usize) {
        let old = self.sort();
        if old == Some(i) || i >= self.meta.comment_sorts.len() {
            return;
        }
        self.logs.push(format!("youtube comments sort={i}"));
        let list = std::mem::take(&mut self.c_list);
        if let Some(old) = old
            && self.c_state == CState::Ready
        {
            self.c_kept.insert(old, (list, self.c_next.take(), self.c_more_failed));
        }
        // A reply that is on its way belongs to the old order.
        self.c_rev += 1;
        (self.c_more, self.c_more_failed, self.c_next) = (false, false, None);
        self.c_full.clear();
        self.c_sort = Some(i);
        self.c_state = CState::Idle;
        if let Some((list, next, failed)) = self.c_kept.remove(&i) {
            (self.c_list, self.c_next, self.c_more_failed, self.c_state) = (list, next, failed, CState::Ready);
        } else {
            self.ask_first_comments();
        }
    }

    /// The description box has more to show: rows, or the chapters. It stays folded in an ad.
    fn can_fold(&self) -> bool {
        !self.ad && (self.desc_rows > st::WATCH_DESC_ROWS || self.data.as_ref().is_some_and(|d| !d.chapters.is_empty()))
    }

    /// The description box shows all it has.
    fn desc_full(&self) -> bool {
        self.desc_open && !self.ad
    }

    /// An ad of this video plays, or is over, as the window told (REQ-YT-070). What was open
    /// before the ad is open again after it.
    pub fn set_ad(&mut self, on: bool) {
        if self.ad == on {
            return;
        }
        self.ad = on;
        self.logs.push(format!("youtube watch ad={on}"));
        let hidden = |it: Item| matches!(it, Item::Time(_) | Item::Chapter(_) | Item::More | Item::Sort(_) | Item::CommentTime(..) | Item::CommentMore(_));
        if on && hidden(self.last_left) {
            self.last_left = Item::Player;
        }
        if on && hidden(self.focus) {
            self.focus = Item::Player;
        }
    }

    /// 更多 / 收起.
    pub fn toggle_desc(&mut self) {
        if self.can_fold() {
            self.desc_open = !self.desc_open;
            // 收起 can be far down: 更多 comes into view. An opened box stays where it is read.
            self.reveal = !self.desc_open;
        }
    }

    /// The chapter that the position is in: the last one that started. The first one at 0.
    pub fn current_chapter(&self) -> Option<usize> {
        let ch = &self.data.as_ref()?.chapters;
        if ch.is_empty() {
            return None;
        }
        Some(ch.iter().rposition(|c| c.start_secs as f64 <= self.pos).unwrap_or(0))
    }

    /// A chapter was pressed: the player starts at its start. In an ad: nothing.
    pub fn jump_chapter(&mut self, i: usize) {
        if self.ad {
            return;
        }
        let Some(s) = self.data.as_ref().and_then(|d| d.chapters.get(i)).map(|c| c.start_secs) else { return };
        self.logs.push(format!("youtube chapter jump i={i} start={s}"));
        self.play_from(s);
    }

    /// A timestamp was pressed (REQ-YT-068 (e)). After the end of the video, or in an
    /// ad: nothing.
    fn jump_time(&mut self, part: Option<TextPart>) {
        if let Some(TextPart::Time { secs, .. }) = part
            && !self.ad
            && in_video(self.card.length_secs, secs)
        {
            self.logs.push(format!("youtube time jump start={secs}"));
            self.play_from(secs);
        }
    }

    /// The position is `s`, and the player has to start there.
    fn play_from(&mut self, s: u64) {
        self.jump = Some(self.pos);
        self.pos = s as f64;
        self.play = Some((self.card.video_id.clone(), s.min(u64::from(u32::MAX)) as u32));
    }

    /// The player box was pressed: play from the position, or from 0 when that is at the end.
    pub fn play_now(&mut self) {
        let s = self.positions.play_from(&self.card.video_id, self.pos.max(0.0), self.card.length_secs) as u32;
        self.logs.push(format!("youtube play request start={s}"));
        self.play = Some((self.card.video_id.clone(), s));
        self.jump = None;
    }

    /// The page of the next video of the playlist, to play at once when this one ended
    /// (REQ-YT-092), past the members-only ones (REQ-YT-193 (b)). None: no playlist, no such video,
    /// or a list without it. The new page keeps the playlist and the panel, with the index moved to
    /// the next video.
    pub fn next_in_playlist(&self) -> Option<Watch> {
        self.in_playlist(true)
    }

    /// `next_in_playlist` has a video. Asks for nothing.
    pub fn has_next_in_playlist(&self) -> bool {
        self.playlist_neighbor(true).is_some()
    }

    /// The video and its index in the playlist.
    fn playlist_neighbor(&self, next: bool) -> Option<(usize, &PlaylistItem)> {
        let p = self.list.as_ref().and(self.plist.as_ref())?;
        if next { p.next_after(&self.card.video_id) } else { p.prev_before(&self.card.video_id) }
    }

    /// `Shift`+`N` (`next`) or `Shift`+`P` has a video to play (REQ-PLAY-075): the neighbor in
    /// the playlist; outside a playlist only the next one, the first related video.
    pub fn can_step(&self, next: bool) -> bool {
        self.playlist_neighbor(next).is_some() || (next && self.list.is_none() && self.next_related().is_some())
    }

    /// The first recommended video that everyone can play (REQ-YT-193 (b)).
    fn next_related(&self) -> Option<&YtCard> {
        self.data.as_ref()?.related.iter().find(|c| !c.members_only)
    }

    /// The page of that video, which asks to play it at once.
    pub fn step(&self, next: bool) -> Option<Watch> {
        if self.list.is_some() || !next {
            return self.in_playlist(next);
        }
        let card = self.next_related()?.clone();
        let mut w = Watch::open_in(self.source.clone(), self.wake.clone(), self.threads, card, None, None, self.positions.clone());
        w.play_now();
        Some(w)
    }

    fn in_playlist(&self, next: bool) -> Option<Watch> {
        let (list, p) = (self.list.as_ref()?, self.plist.as_ref()?);
        let (index, n) = self.playlist_neighbor(next)?;
        let card = YtCard { video_id: n.video_id.clone(), title: n.title.clone(), channel: n.channel.clone(), channel_id: None, length_secs: 0, thumbnail: String::new(), views: None, published: None, summary: None, resume_secs: None, progress_pct: None, avatar: None, members_only: n.members_only };
        let moved = PlaylistPos { current_index: index, ..p.clone() };
        let mut w = Watch::open_in(self.source.clone(), self.wake.clone(), self.threads, card, Some(list.clone()), Some(moved), self.positions.clone());
        w.logs.push(format!("youtube playlist {} video={} index={index}", if next { "next" } else { "prev" }, w.card.video_id));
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

    /// The second of the chapter or timestamp that was pressed, once, when this is the page of
    /// `playing`, the video that plays. Else the request stays for `take_play`.
    pub fn take_jump(&mut self, playing: &str) -> Option<u32> {
        self.play.take_if(|(id, _)| self.jump.is_some() && id == playing).map(|(_, s)| s)
    }

    /// The second to start at when the play that was asked for replaced one of the same video: where
    /// that one stopped. None: a chapter or timestamp was pressed, or it had not played.
    pub fn start_again(&self) -> Option<u32> {
        let id = &self.card.video_id;
        (self.jump.is_none() && self.positions.length(id).is_some()).then(|| self.positions.start_secs(id, self.card.served()) as u32)
    }

    /// The jump of `take_jump` was refused: the position is the one before it.
    pub fn undo_jump(&mut self) {
        if let Some(pos) = self.jump.take() {
            self.pos = pos;
        }
    }

    /// The term of the #tag that was pressed, to search for, once (REQ-YT-068 (c)).
    pub fn take_search(&mut self) -> Option<String> {
        self.search.take()
    }

    /// F5: the request that failed again.
    pub fn retry(&mut self) {
        if matches!(self.info, Info::Failed(_)) {
            self.request_info();
        } else if matches!(self.c_state, CState::Failed(_)) {
            if let Some(t) = self.first_token() {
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

    /// The items of the left column at the last draw, by line: the ones side by side together.
    fn left_rows(&self) -> Vec<Vec<(Item, f32)>> {
        let mut rows: Vec<Vec<(Item, f32)>> = Vec::new();
        let mut mid = f32::NEG_INFINITY;
        for (it, top, h) in self.places.iter().filter(|p| !matches!(p.0, Item::Related(_))) {
            let m = top + h / 2.0;
            match rows.last_mut() {
                Some(r) if (m - mid).abs() < 2.0 => r.push((*it, *top)),
                _ => rows.push(vec![(*it, *top)]),
            }
            mid = m;
        }
        rows
    }

    /// The name of the channel: the card's, else the answer's (a Shorts card has none). Empty: none.
    fn channel_name(&self) -> &str {
        if self.card.channel.is_empty() { self.meta.channel.as_deref().unwrap_or_default() } else { &self.card.channel }
    }

    /// The channel of the video: its id and name. None: the id is not known (yet).
    pub fn channel(&self) -> Option<(String, String)> {
        let id = self.card.channel_id.as_ref().or(self.meta.channel_id.as_ref())?;
        (!self.channel_name().is_empty()).then(|| (id.clone(), self.channel_name().to_string()))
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
                    let back = if self.places.iter().any(|p| p.0 == self.last_left) { self.last_left } else { Item::Player };
                    self.set_focus(back);
                }
                _ => {}
            },
            cur => {
                let rows = self.left_rows();
                let (r, c) = rows.iter().enumerate().find_map(|(r, row)| Some((r, row.iter().position(|x| x.0 == cur)?))).unwrap_or((0, 0));
                // The item of another line, in the same column when it has one.
                let to = |row: &Vec<(Item, f32)>| row[c.min(row.len() - 1)];
                let side = |c: usize| rows.get(r).and_then(|row| row.get(c)).map(|x| x.0);
                match k {
                    Key::Up if r == 0 => return Out::Bar,
                    Key::Up => self.set_focus(to(&rows[r - 1]).0),
                    Key::Down => {
                        let next = rows.get(r + 1).map(to);
                        let reading = matches!(cur, Item::Comments | Item::Sort(_) | Item::CommentTime(..) | Item::CommentMore(_));
                        let end = self.scroll.target(LEFT) + self.scroll.view(LEFT);
                        match next {
                            Some((it, top)) if !reading || top < end => self.set_focus(it),
                            // In the comments the page itself scrolls up to the next item: the
                            // comments between have none. The end asks for the next page.
                            _ if reading => self.key_dy += st::WATCH_KEY_SCROLL,
                            _ => {}
                        }
                    }
                    Key::Left if c > 0 => {
                        if let Some(it) = side(c - 1) {
                            self.set_focus(it);
                        }
                    }
                    Key::Right => {
                        if let Some(it) = side(c + 1) {
                            self.set_focus(it);
                        } else if self.related_len() > 0 {
                            self.set_focus(Item::Related(0));
                        }
                    }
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
            Item::Channel => {
                if let Some((id, name)) = self.channel() {
                    return Out::Channel(id, name);
                }
            }
            Item::RelatedChannel(i) => {
                if let Some(c) = self.data.as_ref().and_then(|d| d.related.get(i))
                    && let Some(id) = &c.channel_id
                {
                    return Out::Channel(id.clone(), c.channel.clone());
                }
            }
            Item::More => self.toggle_desc(),
            Item::Chapter(i) => self.jump_chapter(i),
            Item::Tag(i) => {
                if let Some(t) = self.meta.tags.get(i) {
                    self.logs.push(format!("youtube tag search={}", t.query));
                    self.search = Some(t.query.clone());
                }
            }
            Item::Time(k) => self.jump_time(self.meta.description.get(k).cloned()),
            Item::Comments if self.ad => {}
            Item::Comments => self.ask_first_comments(),
            Item::Sort(i) => self.pick_sort(i),
            Item::CommentTime(i, k) => {
                let part = self.c_list.get(i).and_then(|c| text_parts(&c.text).into_iter().nth(k));
                self.jump_time(part);
            }
            Item::CommentMore(i) => {
                self.reveal = self.c_full.remove(&i);
                if !self.reveal {
                    self.c_full.insert(i);
                }
            }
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

/// The bold family of the UI font when it is installed, else the regular one.
fn bold(ctx: &egui::Context, size: f32) -> FontId {
    let name = egui::FontFamily::Name(crate::subs_render::FAMILY_BOLD.into());
    if ctx.fonts(|f| f.definitions().families.contains_key(&name)) { FontId::new(size, name) } else { FontId::proportional(size) }
}

/// Paint `text` as `paint_text` does, with `font`. Returns the height.
fn paint_font(p: &egui::Painter, pos: Pos2, text: &str, font: FontId, color: Color32, width: f32, rows: usize) -> f32 {
    let mut job = LayoutJob::simple(text.to_string(), font, color, width);
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = true;
    let g = p.layout_job(job);
    let h = g.size().y;
    p.galley(pos, g, color);
    h
}

/// `title` with `AFTER_AD` after it. A title too long for `rows` rows loses its end, not the mark.
fn title_in_ad(p: &egui::Painter, title: &str, font: &FontId, width: f32, rows: usize) -> String {
    let mut end = title.len();
    loop {
        let text = format!("{}{}{AFTER_AD}", &title[..end], if end < title.len() { "…" } else { "" });
        let mut job = LayoutJob::simple(text.clone(), font.clone(), Color32::WHITE, width);
        job.wrap.max_rows = rows;
        job.wrap.break_anywhere = true;
        let cut = p.layout_job(job).elided;
        match title[..end].char_indices().next_back() {
            Some((i, _)) if cut => end = i,
            _ => return text,
        }
    }
}

/// The layout of a description or a comment. A timestamp that `live` accepts looks like a link.
fn rich_job(parts: &[TextPart], width: f32, rows: usize, live: &dyn Fn(u64) -> bool) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = true;
    let base = |color| TextFormat { line_height: Some(st::WATCH_TEXT_LINE_H), ..TextFormat::simple(FontId::proportional(st::WATCH_TEXT_FONT), color) };
    for part in parts {
        match part {
            TextPart::Time { text, secs } if live(*secs) => {
                let link = TextFormat { underline: Stroke::new(1.0, st::WATCH_LINK), ..base(st::WATCH_LINK) };
                job.append(text, 0.0, link);
            }
            TextPart::Time { text, .. } | TextPart::Text(text) => job.append(text, 0.0, base(st::WATCH_TEXT)),
        }
    }
    job
}

/// Where the live timestamps of `parts` are in `g`, one box for each row that has a part of it:
/// the index in `parts` and the box from the corner of the galley.
fn time_boxes(g: &egui::Galley, parts: &[TextPart], live: &dyn Fn(u64) -> bool) -> Vec<(usize, Rect)> {
    // The characters of the galley are the ones of the parts; a row does not keep its `\n`.
    let mut owner = parts.iter().enumerate().flat_map(|(i, part)| {
        let (text, link) = match part {
            TextPart::Text(t) => (t, false),
            TextPart::Time { text, secs } => (text, live(*secs)),
        };
        text.chars().map(move |_| link.then_some(i))
    });
    let mut out: Vec<(usize, Rect)> = Vec::new();
    for row in &g.rows {
        let first = out.len();
        for glyph in &row.row.glyphs {
            let Some(i) = owner.next().flatten().filter(|_| glyph.chr != '…') else { continue };
            let r = Rect::from_min_size(row.pos + Vec2::new(glyph.pos.x, 0.0), Vec2::new(glyph.advance_width, row.row.size.y));
            match out[first..].last_mut() {
                Some((k, all)) if *k == i => *all = all.union(r),
                _ => out.push((i, r)),
            }
        }
        if row.ends_with_newline {
            owner.next();
        }
    }
    out
}

/// What a draw painted, for the layout log (REQ-YT-070).
#[derive(Default)]
struct Drawn {
    desc: usize,
    chapters: usize,
    comments: usize,
    ad_suffix: bool,
    stamps: bool,
}

/// One column while it is drawn: its items, for the clicks, the focus ring and the keys.
struct Col<'a> {
    ui: &'a egui::Ui,
    p: egui::Painter,
    clip: Rect,
    /// The top of the content (above the view when the column is scrolled).
    top: f32,
    /// The item with the focus ring.
    ring: Option<Item>,
    places: Vec<(Item, f32, f32)>,
    /// The boxes for the layout log (`Item::logs_rect`), y from the top of the content. Empty
    /// without `log`.
    boxes: Vec<(Item, Rect)>,
    log: bool,
    drawn: Drawn,
    hits: Vec<Item>,
}

impl<'a> Col<'a> {
    fn new(ui: &'a egui::Ui, clip: Rect, scroll: f32, ring: Option<Item>, log: bool) -> Col<'a> {
        Col { ui, p: ui.painter_at(clip), clip, top: clip.top() - scroll, ring, places: Vec::new(), boxes: Vec::new(), log, drawn: Drawn::default(), hits: Vec::new() }
    }

    fn visible(&self, r: Rect) -> bool {
        r.intersects(self.clip)
    }

    /// Item `it` takes the clicks in `r` (`n`: the number of its box). True: the pointer is on it.
    fn press(&mut self, it: Item, n: usize, r: Rect) -> bool {
        let v = r.intersect(self.clip);
        if !v.is_positive() {
            return false;
        }
        let resp = self.ui.interact(v, egui::Id::unique(("yt-watch", it, n)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            self.hits.push(it);
        }
        resp.hovered()
    }

    /// Item `it` is at `r`: a place for the keys, and the focus ring when it has it.
    fn place(&mut self, it: Item, r: Rect, radius: f32) {
        self.places.push((it, r.top() - self.top, r.height()));
        self.drawn.stamps |= matches!(it, Item::Time(_) | Item::CommentTime(..));
        if self.log && it.logs_rect() {
            self.boxes.push((it, r.translate(Vec2::new(0.0, -self.top))));
        }
        if self.ring == Some(it) {
            browse_home::focus_ring(&self.p, r, radius);
        }
    }

    /// A text button at `pos` (更多, 收起). Returns the y under it.
    fn text_button(&mut self, it: Item, pos: Pos2, label: &str) -> f32 {
        let g = self.p.layout_no_wrap(label.to_string(), bold(self.ui.ctx(), st::WATCH_TEXT_FONT), Color32::WHITE);
        let r = Rect::from_min_size(pos, g.size());
        let hit = r.expand2(Vec2::new(8.0, 3.0));
        if self.press(it, 0, hit) {
            self.p.rect_filled(hit, 6.0, st::NAV_HOVER);
        }
        self.p.galley(pos, g, Color32::WHITE);
        self.place(it, hit, 6.0);
        r.bottom()
    }

    /// A text with timestamps at `pos`, at most `rows` rows. `item`: the item of a part. Returns
    /// the height.
    fn rich(&mut self, pos: Pos2, parts: &[TextPart], width: f32, rows: usize, live: &dyn Fn(u64) -> bool, item: &dyn Fn(usize) -> Item) -> f32 {
        let g = self.p.layout_job(rich_job(parts, width, rows, live));
        let h = g.size().y;
        let mut last = None;
        for (n, (i, r)) in time_boxes(&g, parts, live).into_iter().enumerate() {
            let r = r.translate(pos.to_vec2());
            if self.press(item(i), n, r) {
                self.p.rect_filled(r, 3.0, st::NAV_HOVER);
            }
            // A timestamp on 2 rows is one item, at its first row.
            if last != Some(i) {
                self.place(item(i), r, 3.0);
            }
            last = Some(i);
        }
        self.p.galley(pos, g, st::WATCH_TEXT);
        h
    }

    /// A round picture of diameter `d` at `pos`: grey while it loads.
    fn avatar(&self, tex: &mut dyn FnMut(&egui::Context, &str, &str) -> Option<TextureId>, pos: Pos2, d: f32, url: &str) {
        let r = Rect::from_min_size(pos, Vec2::splat(d));
        if !self.visible(r) {
            return;
        }
        match tex(self.ui.ctx(), &format!("avatar {url}"), url) {
            Some(t) => browse_home::rounded_image(&self.p, t, r, d / 2.0),
            None => {
                self.p.circle_filled(r.center(), d / 2.0, st::THUMB_BG);
            }
        }
    }
}

/// The rows that `parts` take in `width`.
fn rich_rows(ui: &egui::Ui, parts: &[TextPart], width: f32) -> usize {
    ui.painter().layout_job(rich_job(parts, width, usize::MAX, &|_| true)).rows.len()
}

type Tex<'a> = &'a mut dyn FnMut(&egui::Context, &str, &str) -> Option<TextureId>;

impl Watch {
    /// Draw the page in `area` (the main area of the YouTube tab) and apply the clicks.
    pub fn draw(&mut self, ui: &mut egui::Ui, area: Rect, now: Instant, tex: Tex) -> Out {
        self.view = area.size();
        let ctx = ui.ctx().clone();
        let p = ui.painter_at(area);
        let mut out = Out::None;

        // The same space at the sides as the home page and the top bar.
        let side = browse_home::bar_pad(area.width());
        // The line with 返回.
        let back = Rect::from_min_size(Pos2::new(area.left() + side, area.top()), Vec2::new(96.0, st::WATCH_BACK_H));
        p.text(Pos2::new(back.left(), back.center().y), Align2::LEFT_CENTER, "‹ 返回", FontId::proportional(st::FONT_NAV - 2.0), st::NAV_TEXT);
        if ui.interact(back, egui::Id::unique("yt-watch-back"), Sense::click()).clicked() {
            return Out::Close;
        }
        let body = Rect::from_min_max(Pos2::new(area.left() + side, area.top() + st::WATCH_BACK_H), Pos2::new(area.right() - side, area.bottom()));
        let wide = (area.width() * st::WATCH_RIGHT_FRAC).clamp(st::WATCH_RIGHT_W, st::WATCH_RIGHT_MAX_W);
        let right_w = if body.width() - wide - st::WATCH_COL_GAP < 360.0 { st::WATCH_RIGHT_NARROW } else { wide };
        let left = Rect::from_min_max(body.min, Pos2::new((body.right() - right_w - st::WATCH_COL_GAP).max(body.left() + 120.0), body.bottom()));
        let right = Rect::from_min_max(Pos2::new(left.right() + st::WATCH_COL_GAP, body.top()), body.max);

        self.scroll.place(LEFT, left, self.left_h, now);
        self.scroll.place(RIGHT, right, self.right_h, now);
        let key_dy = std::mem::take(&mut self.key_dy);
        if key_dy != 0.0 {
            self.scroll.key_to(LEFT, self.scroll.target(LEFT) + key_dy, now);
        }
        for (k, ring) in std::mem::take(&mut self.page_keys) {
            self.page_key(k, ring, &ctx, now);
        }
        let ring = (self.keyed && !self.bar_focus).then_some(self.focus);

        // ---- the left column ----
        let scroll = self.scroll.pos(LEFT);
        let mut col = Col::new(ui, left, scroll, ring, self.layout_log);
        let mut y = self.draw_video(&mut col, tex);
        y = self.draw_box(&mut col, y, tex);
        let comments_top = y - col.top;
        y = self.draw_comments(&mut col, y, tex);
        self.left_h = y - col.top + st::BOTTOM_PAD;
        let Col { mut places, boxes, drawn, mut hits, .. } = col;

        // The comments are asked for when they come near: in view, or the user scrolled and they
        // are less than one view away (REQ-YT-069 (b)). Opening the page alone asks for nothing.
        // Not in an ad: the comments are folded (REQ-YT-070).
        let view = left.height();
        if !self.ad && (comments_top < scroll + view || (scroll > 0.0 && comments_top < scroll + 2.0 * view)) {
            self.ask_first_comments();
        }
        if !self.ad && self.c_state == CState::Ready && !self.c_more && !self.c_more_failed && self.left_h > view + 1.0 && scroll + view + st::WATCH_COMMENT_MORE >= self.left_h
            && let Some(t) = self.c_next.clone()
        {
            self.request_comments(t, false);
        }

        // ---- the right column ----
        let mut col = Col::new(ui, right, self.scroll.pos(RIGHT), ring, self.layout_log);
        let y = self.draw_related(&mut col, tex);
        self.right_h = y - col.top + st::BOTTOM_PAD;
        places.append(&mut col.places);
        hits.append(&mut col.hits);
        self.places = places;

        // The focus moved, or its box did: the item, laid out above, comes into view (REQ-YT-111).
        if std::mem::take(&mut self.reveal)
            && let Some((_, top, h)) = self.places.iter().find(|p| p.0 == self.focus).copied()
        {
            self.scroll.reveal(if matches!(self.focus, Item::Related(_)) { RIGHT } else { LEFT }, top, top + h, now);
        }
        self.scroll.end_frame(&ctx, now);
        if self.scroll.no_click() {
            hits.clear();
        }
        let mut line = format!(
            "[ui] layout youtube watch info={} pad={side:.0} left={:.0} right={:.0} desc_rows={} shown={} chapters={} comments={} listed={} scroll={:.0}/{:.0} desc_drawn={} chapters_drawn={} comments_drawn={} ad_suffix={} stamps_active={} focus={}",
            match self.info {
                Info::Loading => "loading",
                Info::Ready => "ready",
                Info::Failed(f) => f.name(),
            },
            left.width(),
            right.width(),
            self.desc_rows,
            self.desc_shown,
            self.data.as_ref().map_or(0, |d| d.chapters.len()),
            match self.c_state {
                CState::Idle => "idle",
                CState::Loading => "loading",
                CState::Ready => "ready",
                CState::Failed(f) => f.name(),
            },
            self.c_list.len(),
            self.scroll.target(LEFT),
            self.scroll.target(RIGHT),
            drawn.desc,
            drawn.chapters,
            drawn.comments,
            u8::from(drawn.ad_suffix),
            u8::from(drawn.stamps),
            if self.bar_focus { "-".into() } else { self.focus.log_name() }
        );
        if self.layout_log {
            // Where the scrolling ends, so that an animation does not print a line for each frame.
            let top = left.top() - self.scroll.target(LEFT);
            for (it, r) in boxes {
                let r = r.translate(Vec2::new(0.0, top));
                let visible = if r.intersects(left) { "yes" } else { "no" };
                line.push_str(&format!("\n[ui] layout youtube watch item={} rect={:.0},{:.0},{:.0},{:.0} visible={visible}", it.log_name(), r.left(), r.top(), r.width(), r.height()));
            }
        }
        self.layout_line = Some(line);
        for it in hits {
            self.keyed = false;
            self.focus = if let Item::RelatedChannel(i) = it { Item::Related(i) } else { it };
            if !matches!(it, Item::Related(_) | Item::RelatedChannel(_)) {
                self.last_left = it;
            }
            let o = self.activate(it);
            if o != Out::None {
                out = o;
            }
        }
        out
    }

    /// The player box, the title and the channel line. Returns the y under them.
    fn draw_video(&self, col: &mut Col, tex: Tex) -> f32 {
        let (ctx, left) = (col.ui.ctx().clone(), col.clip);
        let small = FontId::proportional(st::WATCH_SMALL_FONT);
        let mut y = col.top;

        // The player box (16:9), as wide as the column when the height allows it.
        let ph = (left.width() * 9.0 / 16.0).round().min((left.height() * st::WATCH_PLAYER_MAX_FRAC).round());
        let player = Rect::from_min_size(Pos2::new(left.left(), y), Vec2::new((ph * 16.0 / 9.0).round().min(left.width()), ph));
        picture(&col.p, player, tex(&ctx, &self.card.video_id, &self.card.thumbnail));
        if self.card.length_secs > 0 {
            badge(&col.p, player, &length_text(self.card.length_secs));
        }
        if matches!(self.info, Info::Loading) {
            // The page is still loading: the mark sits in the corner, the play button stays.
            col.p.text(Pos2::new(player.left() + 12.0, player.bottom() - 12.0), Align2::LEFT_BOTTOM, LOADING, small.clone(), Color32::WHITE);
        }
        let c = player.center();
        col.p.circle_filled(c, 34.0, st::BADGE_BG);
        let tri = vec![Pos2::new(c.x - 11.0, c.y - 16.0), Pos2::new(c.x - 11.0, c.y + 16.0), Pos2::new(c.x + 19.0, c.y)];
        col.p.add(Shape::convex_polygon(tri, Color32::WHITE, Stroke::NONE));
        col.press(Item::Player, 0, player);
        col.place(Item::Player, player, st::RADIUS);
        y += ph + 14.0;

        let font = bold(&ctx, st::WATCH_TITLE_FONT);
        let title = if self.ad { title_in_ad(&col.p, &self.card.title, &font, left.width(), 2) } else { self.card.title.clone() };
        col.drawn.ad_suffix = self.ad;
        y += paint_font(&col.p, Pos2::new(left.left(), y), &title, font, Color32::WHITE, left.width(), 2) + 10.0;

        // The channel: picture, name, subscribers under the name, the 已訂閱 mark (REQ-YT-066 (f),
        // (g)). The mark is a text, not a button.
        let row_h = st::WATCH_AVATAR;
        let mut x = left.left();
        if let Some(url) = &self.meta.channel_avatar {
            col.avatar(tex, Pos2::new(x, y), row_h, url);
            x += row_h + 12.0;
        }
        let mark = self.meta.subscribed.then(|| col.p.layout_no_wrap(SUBSCRIBED.to_string(), small.clone(), st::NAV_TEXT));
        // A long name ends with an ellipsis: the mark (20 before it, 10 of frame after it) stays
        // in the column.
        let room = (left.right() - x - mark.as_ref().map_or(0.0, |g| g.size().x + 30.0)).max(40.0);
        let one_line = |text: &str, font: FontId, color: Color32| {
            let mut job = LayoutJob::simple(text.to_string(), font, color, room);
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            col.p.layout_job(job)
        };
        let name = one_line(self.channel_name(), bold(&ctx, st::WATCH_CHANNEL_FONT), Color32::WHITE);
        let subs = one_line(self.meta.subscribers.as_deref().unwrap_or_default(), small, st::TEXT_DIM);
        let subs_h = if self.meta.subscribers.is_some() { subs.size().y + 1.0 } else { 0.0 };
        let top = y + (row_h - name.size().y - subs_h) / 2.0;
        let (name_h, end) = (name.size().y, x + name.size().x.max(subs.size().x));
        if self.channel().is_some() {
            // The picture and the name, as one link.
            let r = Rect::from_min_max(Pos2::new(left.left(), y), Pos2::new(x + name.size().x, y + row_h));
            if col.press(Item::Channel, 0, r) {
                col.p.hline(x..=x + name.size().x, top + name_h - 1.0, Stroke::new(1.0, Color32::WHITE));
            }
            // Not past the left edge of the column, which would cut the ring.
            col.place(Item::Channel, Rect::from_min_max(r.min, Pos2::new(r.right() + 8.0, r.bottom())), 6.0);
        }
        col.p.galley(Pos2::new(x, top), name, Color32::WHITE);
        col.p.galley(Pos2::new(x, top + name_h + 1.0), subs, st::TEXT_DIM);
        if let Some(g) = mark {
            let r = Rect::from_min_size(Pos2::new(end + 20.0, y + (row_h - g.size().y) / 2.0), g.size());
            col.p.rect_stroke(r.expand2(Vec2::new(10.0, 4.0)), 6.0, Stroke::new(1.0, st::CHIP_HOVER), StrokeKind::Inside);
            col.p.galley(r.min, g, st::NAV_TEXT);
        }
        y + row_h + st::WATCH_SECTION_GAP
    }

    /// The description box from `y`: views, date and #tags, the text, the chapter cards, 更多 or
    /// 收起 (REQ-YT-067, 068). Returns the y under it.
    fn draw_box(&mut self, col: &mut Col, y: f32, tex: Tex) -> f32 {
        let left = col.clip;
        let pad = st::WATCH_BOX_PAD;
        let (ix, w) = (left.left() + pad, (left.width() - 2.0 * pad).max(40.0));
        let bg = col.p.add(Shape::Noop);
        let start = y + pad;
        let mut iy = start;
        match self.info {
            Info::Loading => iy = skel_lines(col.ui, &col.p, ix, iy, w, 3) - skel::BAR_GAP,
            Info::Failed(f) => {
                let (t, hint) = f.text();
                iy += paint_font(&col.p, Pos2::new(ix, iy), t, FontId::proportional(st::WATCH_CHANNEL_FONT), Color32::WHITE, w, 2) + 4.0;
                if !hint.is_empty() {
                    iy += paint_font(&col.p, Pos2::new(ix, iy), hint, FontId::proportional(st::WATCH_TEXT_FONT), st::TEXT_DIM, w, 2);
                }
            }
            Info::Ready => {
                iy = self.draw_facts(col, Pos2::new(ix, iy), w);
                let parts = &self.meta.description;
                let empty = parts.iter().all(|p| matches!(p, TextPart::Text(t) if t.trim().is_empty()));
                self.desc_rows = if empty { 0 } else { rich_rows(col.ui, parts, w) };
                self.desc_shown = if self.desc_full() { self.desc_rows } else { self.desc_rows.min(st::WATCH_DESC_ROWS) };
                if !empty {
                    col.drawn.desc = self.desc_shown;
                    let (length, ad) = (self.card.length_secs, self.ad);
                    iy += col.rich(Pos2::new(ix, iy), parts, w, self.desc_shown, &|s| !ad && in_video(length, s), &Item::Time) + 8.0;
                }
                if self.desc_full() {
                    iy = self.draw_chapters(col, Pos2::new(ix, iy), w, tex);
                }
                if self.can_fold() {
                    iy = col.text_button(Item::More, Pos2::new(ix, iy), if self.desc_open { "收起" } else { "更多" });
                }
            }
        }
        if iy <= start {
            // Nothing to show: no box.
            return y;
        }
        let end = iy + pad;
        col.p.set(bg, Shape::rect_filled(Rect::from_min_max(Pos2::new(left.left(), y), Pos2::new(left.right(), end)), st::WATCH_BOX_RADIUS, st::WATCH_BOX_BG));
        end + st::WATCH_SECTION_GAP
    }

    /// The first line of the box: the views, the full date, the #tags. A piece that does not fit
    /// goes to the next line. Returns the y under it.
    fn draw_facts(&self, col: &mut Col, pos: Pos2, w: f32) -> f32 {
        let font = bold(col.ui.ctx(), st::WATCH_TEXT_FONT);
        // The card has the views and the age when the answer does not.
        let views = self.meta.views.as_ref().or(self.card.views.as_ref());
        let date = self.meta.date.as_ref().or(self.meta.relative_date.as_ref()).or(self.card.published.as_ref());
        let facts = [views, date].into_iter().flatten().map(|t| (t, None));
        let tags = self.meta.tags.iter().enumerate().map(|(i, t)| (&t.text, Some(Item::Tag(i))));
        let (mut at, mut under) = (pos, pos.y);
        for (text, item) in facts.chain(tags) {
            let color = if item.is_some() { st::WATCH_LINK } else { Color32::WHITE };
            let mut job = LayoutJob::simple_singleline(text.clone(), font.clone(), color);
            if item.is_some() {
                job.sections[0].format.underline = Stroke::new(1.0, color);
            }
            let g = col.p.layout_job(job);
            if at.x > pos.x && at.x + g.size().x > pos.x + w {
                at = Pos2::new(pos.x, under);
            }
            let r = Rect::from_min_size(at, g.size());
            if let Some(it) = item {
                if col.press(it, 0, r.expand(3.0)) {
                    col.p.rect_filled(r.expand2(Vec2::new(4.0, 1.0)), 4.0, st::NAV_HOVER);
                }
                col.place(it, r.expand2(Vec2::new(4.0, 1.0)), 4.0);
            }
            col.p.galley(at, g, color);
            at.x = r.right() + 12.0;
            under = r.bottom() + 6.0;
        }
        under
    }

    /// The 章節 block of the open box: one card for each chapter. Returns the y under it.
    fn draw_chapters(&self, col: &mut Col, pos: Pos2, w: f32, tex: Tex) -> f32 {
        let Some(chapters) = self.data.as_ref().map(|d| &d.chapters).filter(|c| !c.is_empty()) else { return pos.y };
        let ctx = col.ui.ctx().clone();
        let mut y = pos.y + 8.0;
        y += paint_font(&col.p, Pos2::new(pos.x, y), "章節", bold(&ctx, st::WATCH_CHANNEL_FONT), Color32::WHITE, w, 1) + 10.0;
        let (gap, inset) = (st::WATCH_CHAPTER_GAP, st::WATCH_CHAPTER_PAD);
        let cols = ((w + gap) / (st::WATCH_CHAPTER_MIN_W + gap)).floor().max(1.0);
        let cw = (w - gap * (cols - 1.0)) / cols;
        // No picture in the answer: the cards have only the time and the title.
        let pic_h = if chapters.iter().any(|c| c.thumbnail.is_some()) { ((cw - 2.0 * inset) * 9.0 / 16.0).round() } else { 0.0 };
        let ch = inset + pic_h + st::WATCH_CHAPTER_TEXT_H;
        let cur = self.current_chapter();
        for (i, c) in chapters.iter().enumerate() {
            let at = Vec2::new((i % cols as usize) as f32 * (cw + gap), (i / cols as usize) as f32 * (ch + gap));
            let r = Rect::from_min_size(Pos2::new(pos.x, y) + at, Vec2::new(cw, ch));
            // The background goes under the picture and the texts, also on hover.
            let hover = col.press(Item::Chapter(i), 0, r);
            let bg = if cur == Some(i) { st::NAV_SELECTED } else if hover { st::CHIP_HOVER } else { st::CHIP_BG };
            col.p.rect_filled(r, st::WATCH_REL_RADIUS, bg);
            if pic_h > 0.0 && col.visible(r) {
                let pic = Rect::from_min_size(r.min + Vec2::splat(inset), Vec2::new(cw - 2.0 * inset, pic_h));
                picture(&col.p, pic, c.thumbnail.as_ref().and_then(|t| tex(&ctx, &format!("{} chapter {}", self.card.video_id, c.start_secs), t)));
            }
            let (tx, tw) = (r.left() + inset + 2.0, cw - 2.0 * inset - 4.0);
            let mut ty = r.top() + inset + pic_h + 6.0;
            ty += paint_font(&col.p, Pos2::new(tx, ty), &length_text(c.start_secs), FontId::proportional(st::WATCH_SMALL_FONT), st::NAV_TEXT, tw, 1) + 2.0;
            paint_font(&col.p, Pos2::new(tx, ty), &c.title, FontId::proportional(st::FONT_META), Color32::WHITE, tw, 2);
            col.place(Item::Chapter(i), r, st::WATCH_REL_RADIUS);
            col.drawn.chapters += 1;
        }
        y + chapters.len().div_ceil(cols as usize) as f32 * (ch + gap) + 4.0
    }

    /// The comment section from `y` (REQ-YT-069). Returns the y under it.
    fn draw_comments(&self, col: &mut Col, mut y: f32, tex: Tex) -> f32 {
        let (left, ctx) = (col.clip, col.ui.ctx().clone());
        let (x, w) = (left.left(), left.width());
        let font = FontId::proportional(st::WATCH_TEXT_FONT);
        let line = |p: &egui::Painter, y: f32, t: &str, color: Color32| y + paint_font(p, Pos2::new(x, y), t, font.clone(), color, w, 2) + 8.0;

        // The heading with the sort menu.
        let head = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, st::WATCH_COMMENTS_H));
        let title = self.meta.comment_count.as_ref().map_or_else(|| "留言".to_string(), |n| format!("{n} 則留言"));
        let t = col.p.text(Pos2::new(x, head.center().y), Align2::LEFT_CENTER, title, bold(&ctx, st::FONT_TITLE + 2.0), Color32::WHITE);
        col.place(Item::Comments, Rect::from_center_size(Pos2::new(t.center().x, head.center().y), Vec2::new(t.width() + 12.0, st::WATCH_SORT_H)), 6.0);
        if self.ad {
            return head.bottom();
        }
        let mut sx = t.right() + 24.0;
        for (i, s) in self.meta.comment_sorts.iter().enumerate() {
            let on = self.sort() == Some(i);
            let g = col.p.layout_no_wrap(s.title.clone(), FontId::proportional(st::FONT_META), Color32::PLACEHOLDER);
            let r = Rect::from_min_size(Pos2::new(sx, head.center().y - st::WATCH_SORT_H / 2.0), Vec2::new(g.size().x + 2.0 * st::CHIP_PAD_X, st::WATCH_SORT_H));
            let hover = col.press(Item::Sort(i), 0, r);
            let (bg, fg) = if on { (st::CHIP_SELECTED, st::CHIP_SELECTED_TEXT) } else { (if hover { st::CHIP_HOVER } else { st::CHIP_BG }, Color32::WHITE) };
            col.p.rect_filled(r, st::WATCH_REL_RADIUS, bg);
            col.p.galley(r.center() - g.size() / 2.0, g, fg);
            col.place(Item::Sort(i), r, st::WATCH_REL_RADIUS);
            sx = r.right() + 8.0;
        }
        y = head.bottom() + 12.0;

        match self.c_state {
            CState::Idle if self.data.as_ref().is_some_and(|d| d.comments.is_none()) => return line(&col.p, y, NO_COMMENTS, st::TEXT_DIM),
            // Not asked for yet. No moving skeleton: the page would never rest.
            CState::Idle => return y,
            CState::Loading => {
                for _ in 0..SKEL_COMMENTS {
                    y = skel_lines(col.ui, &col.p, x, y, w, 3) + st::WATCH_COMMENT_GAP - skel::BAR_GAP;
                }
                return y;
            }
            CState::Failed(f) => {
                let (t, hint) = f.text();
                y = line(&col.p, y, t, Color32::WHITE);
                return if hint.is_empty() { y } else { line(&col.p, y, hint, st::TEXT_DIM) };
            }
            CState::Ready if self.c_list.is_empty() => return line(&col.p, y, NO_COMMENTS, st::TEXT_DIM),
            CState::Ready => {}
        }
        for (i, c) in self.c_list.iter().enumerate() {
            y = self.draw_comment(col, y, i, c, tex) + st::WATCH_COMMENT_GAP;
            col.drawn.comments += 1;
        }
        if self.c_more {
            y = line(&col.p, y, LOADING, st::TEXT_DIM);
        } else if self.c_more_failed {
            y = line(&col.p, y, MORE_FAILED, st::TEXT_DIM);
        }
        y
    }

    /// Comment `i` from `y`. Returns the y under it.
    fn draw_comment(&self, col: &mut Col, mut y: f32, i: usize, c: &Comment, tex: Tex) -> f32 {
        let (left, top) = (col.clip, y);
        let meta = FontId::proportional(st::FONT_META);
        let small = FontId::proportional(st::WATCH_SMALL_FONT);
        let mut x = left.left();
        let mut least = y;
        if let Some(url) = &c.avatar {
            col.avatar(tex, Pos2::new(x, y), st::WATCH_COMMENT_AVATAR, url);
            x += st::WATCH_COMMENT_AVATAR + 12.0;
            least = top + st::WATCH_COMMENT_AVATAR;
        }
        let w = (left.right() - x).max(40.0);
        if let Some(t) = &c.pinned {
            y += paint_font(&col.p, Pos2::new(x, y), t, small.clone(), st::TEXT_DIM, w, 1) + 3.0;
        }
        // The channel of the video has its name on a label.
        let inset = if c.by_channel { 8.0 } else { 0.0 };
        let name = col.p.layout_no_wrap(c.author.clone(), meta.clone(), Color32::WHITE);
        let r = Rect::from_min_size(Pos2::new(x + inset, y), name.size());
        if c.by_channel {
            col.p.rect_filled(r.expand2(Vec2::new(inset, 1.0)), 9.0, st::CHIP_HOVER);
        }
        col.p.galley(r.min, name, Color32::WHITE);
        col.p.text(Pos2::new(r.right() + inset + 10.0, y), Align2::LEFT_TOP, &c.published, meta, st::TEXT_DIM);
        y = r.bottom() + 5.0;

        let parts = text_parts(&c.text);
        let rows = rich_rows(col.ui, &parts, w);
        let (long, open) = (rows > st::WATCH_COMMENT_ROWS, self.c_full.contains(&i));
        let length = self.card.length_secs;
        y += col.rich(Pos2::new(x, y), &parts, w, if long && !open { st::WATCH_COMMENT_ROWS } else { rows }, &|s| in_video(length, s), &|k| Item::CommentTime(i, k)) + 4.0;
        if long {
            y = col.text_button(Item::CommentMore(i), Pos2::new(x, y), if open { "收起" } else { "更多" }) + 4.0;
        }
        if !c.likes.is_empty() {
            y += paint_font(&col.p, Pos2::new(x, y), &format!("讚 {}", c.likes), small, st::TEXT_DIM, w, 1);
        }
        y.max(least)
    }

    /// The recommended videos. Returns the y under them.
    fn draw_related(&self, col: &mut Col, tex: Tex) -> f32 {
        let (right, ctx) = (col.clip, col.ui.ctx().clone());
        let (x, w) = (right.left(), right.width());
        let text = FontId::proportional(st::WATCH_TEXT_FONT);
        let small = FontId::proportional(st::WATCH_SMALL_FONT);
        // The picture grows with the column.
        let k = (w / st::WATCH_RIGHT_W).max(1.0);
        let pic = Vec2::new(st::WATCH_REL_W * k, st::WATCH_REL_H * k);
        let step = pic.y + st::WATCH_REL_GAP;
        let (tx, tw) = (x + pic.x + 12.0, (w - pic.x - 12.0).max(40.0));
        let mut y = col.top;
        col.p.text(Pos2::new(x, y), Align2::LEFT_TOP, "推薦影片", bold(&ctx, st::FONT_TITLE + 2.0), Color32::WHITE);
        y += 36.0;
        match (&self.info, self.data.as_ref()) {
            (Info::Loading, _) => {
                for i in 0..SKEL_RELATED {
                    let r = Rect::from_min_size(Pos2::new(x, y + i as f32 * step), pic);
                    if col.visible(r) {
                        skel_box(col.ui, &col.p, r, st::WATCH_REL_RADIUS);
                        skel_lines(col.ui, &col.p, tx, r.top(), tw, 3);
                    }
                }
                y += SKEL_RELATED as f32 * step;
            }
            (Info::Failed(f), _) => {
                let (t, hint) = f.text();
                y += paint_font(&col.p, Pos2::new(x, y), t, text, Color32::WHITE, w, 2) + 4.0;
                y += paint_font(&col.p, Pos2::new(x, y), hint, small, st::TEXT_DIM, w, 2);
            }
            (Info::Ready, Some(d)) if d.related.is_empty() => {
                y += paint_font(&col.p, Pos2::new(x, y), NO_RELATED, text, st::TEXT_DIM, w, 1);
            }
            (Info::Ready, Some(d)) => {
                for (i, c) in d.related.iter().enumerate() {
                    let thumb = Rect::from_min_size(Pos2::new(x, y + i as f32 * step), pic);
                    // Also out of view: a key can move the focus to it.
                    col.place(Item::Related(i), thumb, st::WATCH_REL_RADIUS);
                    if !col.visible(thumb) {
                        continue;
                    }
                    picture(&col.p, thumb, tex(&ctx, &c.video_id, &c.thumbnail));
                    if c.length_secs > 0 {
                        badge(&col.p, thumb, &length_text(c.length_secs));
                    }
                    progress_bar(&col.p, thumb, self.positions.progress(&c.video_id, c.served()));
                    shade(&col.p, c, thumb, st::WATCH_REL_RADIUS);
                    let (title, dim) = card_colors(c, st::TEXT_DIM);
                    let mut ty = thumb.top();
                    ty += paint_font(&col.p, Pos2::new(tx, ty), &c.title, bold(&ctx, st::WATCH_TEXT_FONT), title, tw, 2).max(20.0) + 3.0;
                    if !c.channel.is_empty() {
                        paint_font(&col.p, Pos2::new(tx, ty), &c.channel, small.clone(), dim, tw, 1);
                    }
                    let name = Pos2::new(tx, ty);
                    ty += 18.0;
                    stats_line(&col.p, Pos2::new(tx, ty), c, small.clone(), dim, tw);
                    if col.press(Item::Related(i), 0, Rect::from_min_size(thumb.min, Vec2::new(w, pic.y))) {
                        col.p.rect_stroke(thumb, st::WATCH_REL_RADIUS, Stroke::new(1.0, st::TEXT_DIM), StrokeKind::Inside);
                    }
                    if c.channel_id.is_some() && !c.channel.is_empty() && name_link(col.ui, &col.p, right, name, &c.channel, small.clone(), tw, egui::Id::unique(("yt-related-channel", i))) {
                        col.hits.push(Item::RelatedChannel(i));
                    }
                }
                y += d.related.len() as f32 * step;
            }
            (Info::Ready, None) => {}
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
        YtCard { video_id: id.into(), title: format!("標題 {id}"), channel: "頻道甲".into(), channel_id: None, length_secs: 600, thumbnail: "x.png".into(), views: Some("3 萬次觀看".into()), published: Some("2 天前".into()), summary: None, resume_secs: None, progress_pct: None, avatar: None, members_only: false }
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
        w.activate(Item::Comments);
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
    fn layout_has_the_areas_and_no_subscribe_or_playlist_button() {
        let (mut w, _) = open("vid-001", None);
        let t = settle(&mut w);
        for want in ["標題 vid-001", "頻道甲", "更多", "留言", "推薦影片"] {
            assert!(has(&t, want), "{want} in {t:?}");
        }
        assert!(t.iter().any(|x| x.starts_with("說明第 1 行")), "the description");
        // The related column has the cards of the answer.
        assert!(has(&t, "在山城用柴火煮一鍋湯") || has(&t, "三十分鐘做完的夜市小吃"), "related titles: {t:?}");
        for no in ["訂閱", "加入清單", "加入播放清單"] {
            assert!(!t.iter().any(|x| x.contains(no)), "no {no}");
        }
        // No chapter list, no input field.
        assert!(!has(&t, "章節") && !has(&t, "準備材料"));
        assert!(!t.iter().any(|x| x.contains("留言…") || x.contains("新增留言")));
    }

    #[test]
    fn pressing_a_related_video_opens_its_page() {
        let spy = Spy::new(None);
        let mut y = Yt::new(spy.clone(), Arc::new(|| {})).sync();
        y.enter();
        y.poll();
        y.open_page(0);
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
        settle(&mut w);
        w.activate(Item::More);
        let t = settle(&mut w);
        assert_eq!(chapter_texts(&t), ["開場", "準備材料", "開始動手", "完成與心得"]);
        assert!(has(&t, "2:10") && has(&t, "21:00"), "the start times: {t:?}");
        // The first one at the start; the position inside the second one marks the second.
        assert_eq!(w.current_chapter(), Some(0));
        w.pos = 200.0;
        assert_eq!(w.current_chapter(), Some(1));
        w.pos = 420.0;
        assert_eq!(w.current_chapter(), Some(2));
        w.pos = 5000.0;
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
        assert!(!w.places.iter().any(|p| matches!(p.0, Item::Chapter(_))));
    }

    #[test]
    fn a_long_description_folds_after_3_rows() {
        let (mut w, _) = open("vid-001", None);
        let t = settle(&mut w);
        assert_eq!((w.desc_rows, w.desc_shown), (10, 3));
        assert!(has(&t, "更多") && !has(&t, "收起"));
        assert!(w.places.iter().any(|p| p.0 == Item::More));
        w.activate(Item::More);
        let t = settle(&mut w);
        assert_eq!((w.desc_rows, w.desc_shown), (10, 10));
        assert_eq!(w.scroll_at(LEFT).1, 0.0, "the text stays where it is read");
        assert!(has(&t, "收起") && !has(&t, "更多"));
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
        assert!(!w.places.iter().any(|p| p.0 == Item::More));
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
        w.scroll.jump_end(LEFT);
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
        y.open_page(0);
        y.poll();
        y.watch.as_mut().unwrap().activate(Item::Comments);
        y.poll();
        assert_eq!(y.watch.as_ref().unwrap().c_list.len(), 8);
        y.key(Key::Esc);
        assert!(y.watch.is_none());
        // The same video again: nothing is kept, the comments are asked for again when opened.
        y.open_page(0);
        let w = y.watch.as_ref().unwrap();
        assert!(w.c_list.is_empty() && w.c_requests == 0);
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
        for want in [Item::More, Item::Comments] {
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

    // ---- Y-WATCH-WEB-LAYOUT ----

    fn some(t: &str) -> Option<String> {
        Some(t.to_string())
    }

    fn a_comment(author: &str, text: &str) -> Comment {
        Comment { author: author.into(), text: text.into(), published: "20 小時前".into(), likes: String::new(), avatar: None, by_channel: false, pinned: None }
    }

    /// A video of 160 s with every text of the web layout; the calls it got.
    struct Web {
        data: WatchData,
        meta: WatchMeta,
        calls: Mutex<Vec<String>>,
    }

    impl Web {
        fn new() -> Web {
            let chapter = |title: &str, start_secs| Chapter { title: title.into(), start_secs, thumbnail: None };
            let tag = |t: &str| crate::youtube_catalog::Tag { text: t.into(), query: t.into() };
            let sort = |title: &str, token: &str, selected| crate::youtube_catalog::CommentSort { title: title.into(), token: token.into(), selected };
            let description = format!("第 1 行 00:39 開始\n第 2 行 02:24 說明\n第 3 行 09:59 太晚{}", (4..=10).map(|n| format!("\n第 {n} 行")).collect::<String>());
            Web {
                data: WatchData { description, chapters: vec![chapter("開場", 0), chapter("中段", 40), chapter("結尾", 100)], related: vec![card("rel-a"), card("rel-b")], comments: some("top"), playlist: None },
                meta: WatchMeta {
                    views: some("觀看次數：1,397次"),
                    date: some("2026年12月25日"),
                    relative_date: some("22 小時前"),
                    tags: vec![tag("#JavaScript"), tag("#Bun")],
                    description: Vec::new(),
                    channel: None,
                    channel_avatar: some("https://x.test/a.png"),
                    channel_id: None,
                    subscribers: some("105位訂閱者"),
                    subscribed: true,
                    comment_count: some("5288"),
                    comment_sorts: vec![sort("熱門", "top-menu", true), sort("最新", "new", false)],
                },
                calls: Mutex::new(Vec::new()),
            }
        }

        fn open(self) -> (Watch, Arc<Web>) {
            let web = Arc::new(self);
            let mut w = Watch::open(web.clone(), Arc::new(|| {}), false, YtCard { length_secs: 160, ..card("web") });
            w.poll();
            (w, web)
        }

        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl YtSource for Web {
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
        fn watch_full(&self, id: &str, _: Option<&str>) -> Res<(WatchData, WatchMeta)> {
            self.calls.lock().unwrap().push(format!("watch:{id}"));
            Ok((self.data.clone(), self.meta.clone()))
        }
        fn comments(&self, token: &str) -> Res<CommentsData> {
            self.calls.lock().unwrap().push(format!("comments:{token}"));
            let owner = Comment { by_channel: true, pinned: some("已由「@頻道甲」設為置頂"), ..a_comment("@頻道甲", "00:39 甲\n01:46 乙\n03:24 丙\n02:00 丁") };
            let list = if token == "new" { vec![a_comment("@新", "最新的")] } else { vec![owner, a_comment("@觀眾", "短留言")] };
            Ok(CommentsData { comments: list, next: None })
        }
    }

    /// One frame of `w` in 1280 x `height` with `events`: every text with its place and its font.
    fn frame(ctx: &egui::Context, w: &mut Watch, height: f32, events: Vec<egui::Event>) -> Vec<(String, Rect, FontId)> {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, height));
        let mut full = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
            w.scroll_input(ui.ctx(), Instant::now(), true, None);
            w.draw(ui, screen, Instant::now(), &mut |_, _, _| None);
        });
        full.textures_delta.clear();
        full.shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Text(t) if !t.galley.text().is_empty() => Some((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()), t.galley.job.sections[0].format.font_id.clone())),
                _ => None,
            })
            .collect()
    }

    fn find<'a>(t: &'a [(String, Rect, FontId)], text: &str) -> &'a (String, Rect, FontId) {
        t.iter().find(|x| x.0.starts_with(text)).unwrap_or_else(|| panic!("no {text} in {t:?}"))
    }

    /// A click at `at`: the pointer comes, the button goes down and up.
    fn click(ctx: &egui::Context, w: &mut Watch, height: f32, at: Pos2) {
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        frame(ctx, w, height, vec![egui::Event::PointerMoved(at)]);
        frame(ctx, w, height, vec![button(true)]);
        frame(ctx, w, height, vec![button(false)]);
    }

    /// A window high enough for the whole page.
    const TALL: f32 = 2400.0;

    #[test]
    fn two_columns_in_the_order_of_the_web_with_the_side_space_of_the_home() {
        // REQ-YT-066 (1), (3), (4).
        let (mut w, _) = Web::new().open();
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        let any = fonts.families[&egui::FontFamily::Proportional].clone();
        let strong = egui::FontFamily::Name(crate::subs_render::FAMILY_BOLD.into());
        fonts.families.insert(strong.clone(), any);
        ctx.set_fonts(fonts);
        frame(&ctx, &mut w, TALL, vec![]);
        w.poll();
        let t = frame(&ctx, &mut w, TALL, vec![]);
        let left = ["標題 web", "頻道甲", "105位訂閱者", "觀看次數：1,397次", "第 1 行", "更多", "5288 則留言", "已由「@頻道甲」", "@觀眾"];
        let tops: Vec<f32> = left.iter().map(|x| find(&t, x).1.top()).collect();
        assert!(tops.windows(2).all(|p| p[0] < p[1]), "{tops:?}");
        let side = browse_home::bar_pad(1280.0);
        assert_eq!(side, 48.0);
        assert_eq!(find(&t, "標題 web").1.left(), side);
        let rel = find(&t, "推薦影片").1.left();
        assert!(left.iter().all(|x| find(&t, x).1.right() < rel));
        assert_eq!(rel, 1280.0 - side - st::WATCH_RIGHT_W);
        // Title: larger than the text and bold; the related titles are bold too.
        let (title, text) = (&find(&t, "標題 web").2, &find(&t, "第 1 行").2);
        assert!(title.size > text.size && title.family == strong && text.family != strong);
        assert_eq!(find(&t, "標題 rel-a").2.family, strong);
        // Right column: the picture is left of its text, one row after the other, no gap.
        let (a, b) = (find(&t, "標題 rel-a").1, find(&t, "標題 rel-b").1);
        assert!(a.left() > rel + st::WATCH_REL_W);
        assert_eq!(b.top() - a.top(), st::WATCH_REL_H + st::WATCH_REL_GAP);
        for no in ["喜歡", "分享", "存到", "加入", "回覆", "章節"] {
            assert!(!t.iter().any(|x| x.0.contains(no)), "no {no}");
        }
    }

    #[test]
    fn subscribed_is_a_mark_and_the_channel_line_needs_no_more_than_the_name() {
        // REQ-YT-066 (5), (7).
        let (mut w, web) = Web::new().open();
        let ctx = egui::Context::default();
        frame(&ctx, &mut w, 720.0, vec![]);
        let t = frame(&ctx, &mut w, 720.0, vec![]);
        click(&ctx, &mut w, 720.0, find(&t, SUBSCRIBED).1.center());
        assert_eq!(web.calls(), ["watch:web"]);
        assert!(w.take_play().is_none() && w.take_search().is_none());
        assert!(!w.places.iter().any(|p| p.0 != Item::Player && p.1 < find(&t, SUBSCRIBED).1.bottom() - st::WATCH_BACK_H && !matches!(p.0, Item::Related(_))), "no item in the channel line");

        let mut plain = Web::new();
        plain.meta = WatchMeta::default();
        let (mut w, web) = plain.open();
        let t = settle(&mut w);
        assert!(has(&t, "頻道甲") && !has(&t, SUBSCRIBED) && !t.iter().any(|x| x.contains("訂閱")));
        // No menu, no count: only the heading. The card has the views and the age.
        assert!(has(&t, "留言") && !has(&t, "熱門") && has(&t, "3 萬次觀看") && has(&t, "2 天前"));
        assert_eq!(web.calls(), ["watch:web"]);
    }

    #[test]
    fn a_card_without_a_channel_name_takes_the_answers_name() {
        // REQ-YT-066 (f); REQ-YT-200 (Shorts cards have no channel name).
        let mut web = Web::new();
        web.meta.channel = some("頻道乙");
        web.meta.channel_id = some("UCb");
        let web = Arc::new(web);
        let mut w = Watch::open(web.clone(), Arc::new(|| {}), false, YtCard { channel: String::new(), length_secs: 160, ..card("web") });
        w.poll();
        let t = settle(&mut w);
        assert!(has(&t, "頻道乙"), "{t:?}");
        assert_eq!(w.channel(), Some(("UCb".into(), "頻道乙".into())), "the name is the link too");
    }

    #[test]
    fn the_card_name_wins_over_the_answers() {
        let mut web = Web::new();
        web.meta.channel = some("頻道乙");
        web.meta.channel_id = some("UCb");
        let (w, _) = web.open();
        assert_eq!(w.channel(), Some(("UCb".into(), "頻道甲".into())));
    }

    #[test]
    fn chapter_cards_only_in_the_open_box() {
        // REQ-YT-067 (3), (4).
        let (mut w, _) = Web::new().open();
        let t = settle(&mut w);
        assert!(!has(&t, "章節") && !has(&t, "中段"));
        w.activate(Item::More);
        let t = settle(&mut w);
        assert!(has(&t, "章節"));
        assert_eq!(t.iter().filter(|x| ["0:00", "0:40", "1:40"].contains(&x.as_str())).count(), 3, "{t:?}");
        w.activate(Item::Chapter(2));
        assert_eq!(w.take_play(), Some(("web".into(), 100)));
        // A short text with chapters can be opened too: the cards are only there.
        let mut short = Web::new();
        short.data.description = "一行".into();
        let (mut w, _) = short.open();
        assert!(has(&settle(&mut w), "更多"));
        w.activate(Item::More);
        assert!(has(&settle(&mut w), "中段"));
    }

    #[test]
    fn the_hovered_chapter_has_its_background_under_its_texts() {
        // Acceptance 8 of #980.
        let (mut w, _) = Web::new().open();
        let ctx = egui::Context::default();
        frame(&ctx, &mut w, TALL, vec![]);
        w.activate(Item::More);
        frame(&ctx, &mut w, TALL, vec![]);
        let t = frame(&ctx, &mut w, TALL, vec![]);
        let at = find(&t, "中段").1.center();
        frame(&ctx, &mut w, TALL, vec![egui::Event::PointerMoved(at)]);
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, TALL));
        let mut full = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            w.draw(ui, screen, Instant::now(), &mut |_, _, _| None);
        });
        full.textures_delta.clear();
        let shapes: Vec<&Shape> = full.shapes.iter().map(|c| &c.shape).collect();
        let bg = shapes.iter().position(|s| matches!(s, Shape::Rect(r) if r.fill == st::CHIP_HOVER && r.rect.contains(at))).expect("the hover background");
        for text in ["0:40", "中段"] {
            let i = shapes.iter().position(|s| matches!(s, Shape::Text(t) if t.galley.text() == text)).unwrap();
            assert!(i > bg, "{text} is painted over the background");
        }
        assert!(!shapes[bg + 1..].iter().any(|s| matches!(s, Shape::Rect(r) if r.fill.a() > 0 && r.rect.contains(at))), "nothing covers them");
    }

    #[test]
    fn the_first_line_has_views_date_and_tags_and_a_tag_leaves_its_term() {
        // REQ-YT-068 (3), (4).
        let (mut w, web) = Web::new().open();
        let ctx = egui::Context::default();
        frame(&ctx, &mut w, 720.0, vec![]);
        let t = frame(&ctx, &mut w, 720.0, vec![]);
        let line: Vec<Rect> = ["觀看次數：1,397次", "2026年12月25日", "#JavaScript", "#Bun"].iter().map(|x| find(&t, x).1).collect();
        assert!(line.windows(2).all(|p| p[0].right() < p[1].left() && p[0].top() == p[1].top()), "{line:?}");
        click(&ctx, &mut w, 720.0, line[3].center());
        assert_eq!(w.take_search(), some("#Bun"));
        assert_eq!(w.take_search(), None, "once");
        assert!(w.logs.iter().any(|l| l == "youtube tag search=#Bun"));
        assert_eq!(web.calls(), ["watch:web"]);
    }

    #[test]
    fn timestamps_of_the_description_start_the_play() {
        // REQ-YT-068 (5), (6).
        let (mut w, _) = Web::new().open();
        let ctx = egui::Context::default();
        frame(&ctx, &mut w, 720.0, vec![]);
        frame(&ctx, &mut w, 720.0, vec![]);
        // The page has 2 links; 09:59 is after the end (160 s) and is plain text.
        let links: Vec<Item> = w.places.iter().map(|p| p.0).filter(|i| matches!(i, Item::Time(_))).collect();
        assert_eq!(links, [Item::Time(1), Item::Time(3)]);
        w.activate(Item::Time(3));
        assert_eq!(w.take_play(), Some(("web".into(), 144)));
        w.activate(Item::Time(5));
        assert_eq!((w.take_play(), w.pos), (None, 144.0), "after the end");
        w.activate(Item::Time(0));
        assert_eq!(w.take_play(), None, "a text part");
        // A click on the first one: its box is where its characters are.
        let (_, top, h) = *w.places.iter().find(|p| p.0 == Item::Time(1)).unwrap();
        let t = frame(&ctx, &mut w, 720.0, vec![]);
        let g = find(&t, "第 1 行").1;
        let before = ctx.fonts_mut(|f| f.layout_no_wrap("第 1 行 ".into(), FontId::proportional(st::WATCH_TEXT_FONT), Color32::WHITE)).size().x;
        let y = st::WATCH_BACK_H + top + h / 2.0;
        click(&ctx, &mut w, 720.0, Pos2::new(g.left() + before - 8.0, y));
        assert_eq!(w.take_play(), None, "left of it");
        click(&ctx, &mut w, 720.0, Pos2::new(g.left() + before + 8.0, y));
        assert_eq!(w.take_play(), Some(("web".into(), 39)));
    }

    #[test]
    fn a_jump_is_only_for_the_video_that_plays_and_not_for_the_play_button() {
        // REQ-YT-068 (e).
        let (mut w, _) = Web::new().open();
        w.activate(Item::Time(3));
        assert_eq!(w.take_jump("other"), None);
        assert!(w.wants_play(), "it starts this video");
        assert_eq!((w.take_jump("web"), w.take_play()), (Some(144), None), "once");
        w.activate(Item::Chapter(2));
        assert_eq!((w.take_jump("web"), w.pos), (Some(100), 100.0));
        w.undo_jump();
        assert_eq!(w.pos, 144.0, "refused");
        w.activate(Item::Time(1));
        w.activate(Item::Player);
        assert_eq!((w.take_jump("web"), w.take_play()), (None, Some(("web".into(), 39))));
    }

    #[test]
    fn an_ad_folds_the_description_and_the_comments_until_it_is_over() {
        // REQ-YT-070.
        let (mut w, web) = Web::new().open();
        let ctx = egui::Context::default();
        w.activate(Item::Comments);
        w.poll();
        w.activate(Item::CommentMore(0));
        let draw = |w: &mut Watch| {
            frame(&ctx, w, 2000.0, vec![]);
            let t: Vec<String> = frame(&ctx, w, 2000.0, vec![]).into_iter().map(|x| x.0).collect();
            (t, w.places.iter().map(|p| p.0).collect::<Vec<_>>())
        };
        draw(&mut w);
        w.toggle_desc();
        let before = draw(&mut w);
        assert!(has(&before.0, "章節") && has(&before.0, "短留言") && has(&before.0, "收起"), "{:?}", before.0);
        w.focus = Item::Chapter(1);
        w.last_left = Item::Chapter(1);

        w.set_ad(true);
        let (t, items) = draw(&mut w);
        assert!(has(&t, "標題 web（廣告後開始）"), "{t:?}");
        assert_eq!(w.desc_shown, 3);
        for gone in ["章節", "短留言", "更多", "收起", "熱門", "最新"] {
            assert!(!has(&t, gone), "{gone}");
        }
        assert!(has(&t, "5288 則留言") && has(&t, "推薦影片"));
        assert_eq!(items, [Item::Player, Item::Tag(0), Item::Tag(1), Item::Comments, Item::Related(0), Item::Related(1)]);
        assert_eq!((w.focus, w.last_left), (Item::Player, Item::Player));
        // No timestamp, chapter or fold works, and no comment is asked for.
        for it in [Item::Time(1), Item::CommentTime(0, 0), Item::Chapter(1), Item::More, Item::Comments] {
            w.activate(it);
        }
        assert_eq!((w.take_play(), w.pos), (None, 0.0));
        assert_eq!(web.calls(), ["watch:web", "comments:top"]);

        w.set_ad(false);
        assert_eq!(draw(&mut w), before);
    }

    #[test]
    fn comments_that_were_not_loaded_are_not_asked_for_in_an_ad() {
        let (mut w, web) = Web::new().open();
        let ctx = egui::Context::default();
        w.set_ad(true);
        frame(&ctx, &mut w, 2000.0, vec![]);
        assert_eq!(web.calls(), ["watch:web"]);
        w.set_ad(false);
        frame(&ctx, &mut w, 2000.0, vec![]);
        assert_eq!(web.calls(), ["watch:web", "comments:top"]);
    }

    #[test]
    fn a_long_title_keeps_the_ad_mark() {
        let (mut w, _) = Web::new().open();
        w.card.title = "很長的標題".repeat(40);
        w.set_ad(true);
        let t = frame(&egui::Context::default(), &mut w, 720.0, vec![]);
        assert!(t.iter().any(|x| x.0.starts_with("很長的標題") && x.0.ends_with("…（廣告後開始）")), "{t:?}");
    }

    #[test]
    fn a_timestamp_on_2_rows_and_after_a_line_break_keeps_its_characters() {
        let ctx = egui::Context::default();
        let mut full = ctx.run_ui(egui::RawInput::default(), |ui| {
            let parts = text_parts("甲\n\n乙 1:02:03\n0:39");
            for width in [400.0, 40.0] {
                let g = ui.painter().layout_job(rich_job(&parts, width, usize::MAX, &|_| true));
                let boxes = time_boxes(&g, &parts, &|_| true);
                let wide = |i: usize| boxes.iter().filter(|b| b.0 == i).map(|b| b.1.width()).sum::<f32>();
                let want = |t: &str| ui.painter().layout_no_wrap(t.into(), FontId::proportional(st::WATCH_TEXT_FONT), Color32::WHITE).size().x;
                assert!((wide(1) - want("1:02:03")).abs() < 2.0 && (wide(3) - want("0:39")).abs() < 2.0, "{width}: {boxes:?}");
                assert_eq!(boxes.iter().filter(|b| b.0 == 1).count() > 1, width < 100.0, "{width}: {boxes:?}");
            }
        });
        full.textures_delta.clear();
    }

    #[test]
    fn comments_have_the_label_the_pinned_mark_and_timestamps() {
        // REQ-YT-069 (4), (5), (6).
        let (mut w, _) = Web::new().open();
        w.activate(Item::Comments);
        w.poll();
        let ctx = egui::Context::default();
        frame(&ctx, &mut w, TALL, vec![]);
        let t = frame(&ctx, &mut w, TALL, vec![]);
        assert!(t.iter().any(|x| x.0 == "5288 則留言") && t.iter().any(|x| x.0 == "20 小時前"));
        assert_eq!(t.iter().filter(|x| x.0.contains("置頂")).count(), 1);
        // 4 rows: 3 are shown, with 更多.
        assert!(w.places.iter().any(|p| p.0 == Item::CommentMore(0)) && !w.places.iter().any(|p| p.0 == Item::CommentMore(1)));
        w.activate(Item::CommentMore(0));
        frame(&ctx, &mut w, TALL, vec![]);
        // 03:24 is after the end of the video.
        let links: Vec<Item> = w.places.iter().map(|p| p.0).filter(|i| matches!(i, Item::CommentTime(..))).collect();
        assert_eq!(links, [Item::CommentTime(0, 0), Item::CommentTime(0, 2), Item::CommentTime(0, 6)]);
        w.activate(Item::CommentTime(0, 2));
        assert_eq!(w.take_play(), Some(("web".into(), 106)));
        // The label: only the name of the channel has a background.
        let labels = |name: &str, w: &mut Watch| {
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, TALL));
            let mut full = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                w.draw(ui, screen, Instant::now(), &mut |_, _, _| None);
            });
            full.textures_delta.clear();
            let at = full.shapes.iter().find_map(|c| if let Shape::Text(t) = &c.shape { (t.galley.text() == name).then(|| t.pos + t.galley.size() / 2.0) } else { None }).unwrap();
            full.shapes.iter().filter(|c| matches!(&c.shape, Shape::Rect(r) if r.fill == st::CHIP_HOVER && r.rect.contains(at))).count()
        };
        assert_eq!((labels("@頻道甲", &mut w), labels("@觀眾", &mut w)), (1, 0));
    }

    #[test]
    fn another_sort_order_asks_once_with_its_token() {
        // REQ-YT-069 (c): the order of the answer is the first; an order that was loaded is kept.
        let (mut w, web) = Web::new().open();
        w.activate(Item::Comments);
        w.poll();
        assert_eq!((w.sort(), w.c_list.len()), (Some(0), 2));
        w.activate(Item::Sort(0));
        w.activate(Item::Sort(1));
        assert_eq!(w.c_state, CState::Loading);
        w.poll();
        assert_eq!((w.sort(), w.c_list.len(), w.c_list[0].author.as_str()), (Some(1), 1, "@新"));
        w.activate(Item::Sort(0));
        assert_eq!((w.c_state, w.c_list.len()), (CState::Ready, 2));
        w.activate(Item::Sort(1));
        assert_eq!((w.c_state, w.c_list.len()), (CState::Ready, 1));
        assert_eq!(web.calls(), ["watch:web", "comments:top", "comments:new"]);
        // A reply of the order that was left is dropped.
        let (mut w, _) = Web::new().open();
        w.activate(Item::Comments);
        w.activate(Item::Sort(1));
        w.poll();
        assert_eq!((w.c_list.len(), w.c_list[0].author.as_str()), (1, "@新"));
    }

    #[test]
    fn a_failed_next_page_waits_for_f5_also_after_another_order() {
        let (mut w, web) = Web::new().open();
        w.activate(Item::Comments);
        w.poll();
        (w.c_next, w.c_more_failed) = (some("page2"), true);
        w.activate(Item::Sort(1));
        w.poll();
        assert!(!w.c_more_failed);
        w.activate(Item::Sort(0));
        settle(&mut w);
        w.scroll.jump_end(LEFT);
        settle(&mut w);
        assert_eq!(web.calls(), ["watch:web", "comments:top", "comments:new"], "no request by itself");
        w.key(Key::Retry);
        assert_eq!(web.calls().last().map(String::as_str), Some("comments:page2"));
    }

    #[test]
    fn a_long_channel_name_leaves_room_for_the_mark() {
        let (mut w, _) = Web::new().open();
        w.card.channel = "很長的頻道名稱".repeat(20);
        let ctx = egui::Context::default();
        frame(&ctx, &mut w, 720.0, vec![]);
        let t = frame(&ctx, &mut w, 720.0, vec![]);
        let (name, mark) = (find(&t, "很長的頻道名稱").1, find(&t, SUBSCRIBED).1);
        let column = 1280.0 - 48.0 - st::WATCH_RIGHT_W - st::WATCH_COL_GAP;
        assert!(name.right() < mark.left() && mark.right() + 10.0 <= column + 0.5, "{name:?} {mark:?}");
    }

    #[test]
    fn keys_go_along_a_line_and_from_line_to_line() {
        let (mut w, _) = Web::new().open();
        settle(&mut w);
        let go = |w: &mut Watch, k, want| {
            w.key(k);
            assert_eq!(w.focus, want);
        };
        go(&mut w, Key::Down, Item::Tag(0));
        go(&mut w, Key::Right, Item::Tag(1));
        go(&mut w, Key::Right, Item::Related(0));
        go(&mut w, Key::Left, Item::Tag(1));
        go(&mut w, Key::Left, Item::Tag(0));
        go(&mut w, Key::Down, Item::Time(1));
        go(&mut w, Key::Down, Item::Time(3));
        go(&mut w, Key::Down, Item::More);
        w.key(Key::Enter);
        settle(&mut w);
        go(&mut w, Key::Up, Item::Chapter(0));
        go(&mut w, Key::Right, Item::Chapter(1));
        go(&mut w, Key::Down, Item::More);
        go(&mut w, Key::Down, Item::Comments);
        go(&mut w, Key::Right, Item::Sort(0));
        go(&mut w, Key::Right, Item::Sort(1));
    }

    #[test]
    fn the_comments_load_when_the_user_scrolls_near_them() {
        // REQ-YT-069 (1), (2): out of view at the start: no request; near after a scroll: one.
        let (mut w, spy) = open("vid-001", None);
        for _ in 0..3 {
            draw(&mut w, 1280.0, 600.0);
        }
        assert_eq!(spy.calls(), ["watch:vid-001"]);
        w.scroll.jump_end(LEFT);
        draw(&mut w, 1280.0, 600.0);
        w.poll();
        assert_eq!(w.c_list.len(), 8);
        // Up and back: the same comments.
        for up in [true, false, true, false] {
            let now = Instant::now();
            w.scroll.key_to(LEFT, if up { 0.0 } else { 300.0 }, now);
            draw(&mut w, 1280.0, 600.0);
        }
        assert_eq!(spy.calls().iter().filter(|c| *c == "comments:c1").count(), 1);
        // In view without a scroll (a high window): asked for at once.
        let (mut w, spy) = open("vid-001", None);
        draw(&mut w, 1280.0, TALL);
        assert_eq!(spy.calls(), ["watch:vid-001", "comments:c1"]);
        w.poll();
    }

    #[test]
    fn the_layout_log_has_the_focus_and_the_boxes_and_no_text_of_the_video() {
        let (mut w, _) = Web::new().open();
        w.layout_log = true;
        w.activate(Item::Comments);
        w.poll();
        let ctx = egui::Context::default();
        let log = |w: &mut Watch, height| {
            frame(&ctx, w, height, vec![]);
            let t = frame(&ctx, w, height, vec![]);
            (t, w.layout_line.clone().unwrap())
        };
        let names = |log: &str| -> Vec<String> { log.lines().filter_map(|l| Some(l.split_once("item=")?.1.split(' ').next()?.to_string())).collect() };
        let focus = |log: &str| log.lines().next().unwrap().rsplit_once(" focus=").unwrap().1.to_string();

        // Folded: no chapter card. The keys go to 更多.
        let (_, l) = log(&mut w, TALL);
        assert_eq!(focus(&l), "player");
        let comments = ["sort#0", "sort#1", "comment-timestamp#0.0", "comment-timestamp#0.2", "comment-more#0"];
        assert_eq!(names(&l), [&["timestamp#1", "timestamp#3", "more"][..], &comments].concat());
        for _ in 0..4 {
            w.key(Key::Down);
        }
        assert_eq!(focus(&log(&mut w, TALL).1), "more");
        w.key(Key::Enter);
        let (t, l) = log(&mut w, TALL);
        assert_eq!(names(&l), [&["timestamp#1", "timestamp#3", "chapter#0", "chapter#1", "chapter#2", "more"][..], &comments].concat());

        // Each box is around its text.
        let rect = |log: &str, name: &str| {
            let line = log.lines().find(|x| x.contains(&format!("item={name} "))).unwrap();
            let v: Vec<f32> = line.split_once("rect=").unwrap().1.split(' ').next().unwrap().split(',').map(|n| n.parse().unwrap()).collect();
            Rect::from_min_size(Pos2::new(v[0], v[1]), Vec2::new(v[2], v[3]))
        };
        for (name, text) in [("more", "收起"), ("sort#1", "最新"), ("chapter#1", "中段")] {
            assert!(rect(&l, name).contains(find(&t, text).1.center()), "{name}: {l}");
        }
        assert!(l.lines().skip(1).all(|x| x.ends_with(" visible=yes")), "{l}");

        // The top bar has the focus.
        w.bar_focus = true;
        assert_eq!(focus(&log(&mut w, TALL).1), "-");
        w.bar_focus = false;

        // In a low window: the places after the scroll, also in the frame that starts it.
        w.set_focus(Item::Sort(1));
        frame(&ctx, &mut w, 720.0, vec![]);
        let l = w.layout_line.clone().unwrap();
        assert!(w.scroll.target(LEFT) > 0.0 && w.scroll.pos(LEFT) < w.scroll.target(LEFT));
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        assert!(screen.contains_rect(rect(&l, "sort#1")) && l.contains("item=timestamp#1 ") && l.contains(" visible=no"), "{l}");

        // Names and numbers only.
        let c = &w.card;
        for text in [c.title.as_str(), &c.channel, &c.video_id, "第 1 行", "00:39", "開場", "中段", "最新", "@頻道甲", "@觀眾", "短留言", "#Bun"] {
            assert!(!text.is_empty() && !l.contains(text), "{text}: {l}");
        }

        // Without `NFVIEW_UI_LAYOUT=1` no line of an item is made.
        w.layout_log = false;
        assert_eq!(log(&mut w, 720.0).1.lines().count(), 1);
    }

    #[test]
    fn the_layout_log_has_what_an_ad_hides() {
        // REQ-YT-070.
        let (mut w, _) = Web::new().open();
        w.layout_log = true;
        w.activate(Item::Comments);
        w.poll();
        let ctx = egui::Context::default();
        let drawn = |w: &mut Watch| {
            frame(&ctx, w, TALL, vec![]);
            frame(&ctx, w, TALL, vec![]);
            let l = w.layout_line.clone().unwrap();
            let line = l.lines().next().unwrap();
            line[line.find("desc_drawn=").unwrap()..line.find(" focus=").unwrap()].to_string()
        };
        let folded = "desc_drawn=3 chapters_drawn=0 comments_drawn=2 ad_suffix=0 stamps_active=1";
        assert_eq!(drawn(&mut w), folded);
        w.toggle_desc();
        let open = "desc_drawn=10 chapters_drawn=3 comments_drawn=2 ad_suffix=0 stamps_active=1";
        assert_eq!(drawn(&mut w), open);
        w.set_ad(true);
        assert_eq!(drawn(&mut w), "desc_drawn=3 chapters_drawn=0 comments_drawn=0 ad_suffix=1 stamps_active=0");
        assert_eq!(w.layout_line.as_ref().unwrap().lines().count(), 1, "no item line");
        w.set_ad(false);
        assert_eq!(drawn(&mut w), open);
    }
}
